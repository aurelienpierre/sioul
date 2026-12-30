// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The last view this device showed (docs/android.md, "Starting";
//! docs/architecture.md, "The start"): the Porch, its overlaps and the
//! tasks' lists as the window last had them, kept in one small file of the
//! cache, so that the next start shows them with its first frame instead of
//! an empty page while everything is read and the plan made (seconds on a
//! phone). The fresh views replace them in place as they come; until then
//! the pages wait to act (each kept view says `"kept": true`, PorchPage.qml
//! and TasksPage.qml), since a message may have moved and a task changed
//! meanwhile. Never at once shown stale:
//!
//! - **Sealed** like everything Sioul keeps on this device (the cache folder
//!   is the store's, `sealed::files`), and **never shared**: the sharing
//!   carries the configuration, data and state folders alone, never the cache.
//! - **Shown only where it was written**: the same store (by its identity:
//!   another store, or none, and it is not read; a store opened with
//!   another key cannot open it), the same build (another may read its views
//!   otherwise), the same language and the same day (the tasks' Now and the
//!   overlaps are a day's).
//! - **Never the codes**: the Porch's codes (`right_now`) are left out, an
//!   expired code never shows; the doses are not in these views at all
//!   (`missedView`, made apart).
//! - **Stale for a moment only**: a view is set from it only while the
//!   window has none, and the first fresh one replaces it.
//!
//! Written off the window's thread, `GATHER` after the views changed (one
//! write for a burst of publishes), and at once when the phone puts Sioul away.
//! Read from the moment QML makes the window's Rust object (`read_early`),
//! while the engine makes the rest of the window, and set by the window's
//! `start`, before its first frame.

use crate::backend::{QtThread, Shared};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// The file's shape: another, and it is not read.
pub(crate) const VERSION: u32 = 1;

/// How long after a view changed it is written, so that a burst of changes makes one write.
pub(crate) const GATHER: std::time::Duration = std::time::Duration::from_secs(10);

/// The views kept, and where they were shown.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LastView {
    pub version: u32,
    #[serde(flatten)]
    pub here: Here,
    /// The Porch (`Sioul::porch`), as the window had it.
    pub porch: String,
    /// The tasks' lists (`Sioul::tasks`).
    pub tasks: String,
    /// The agenda's overlaps of the next two weeks, on the Porch (`Sioul::overlaps`).
    pub overlaps: String,
    /// In memory only: a view changed since the last write (a phone put away
    /// often writes nothing new).
    #[serde(skip)]
    pub changed: bool,
}

/// Where a view was shown: what must be the same for it to show again.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Here {
    /// Sioul's build (`build::DESCRIBED`).
    pub build: String,
    /// The store's identity (`Store::store_id`); "" for a profile in clear.
    pub store: String,
    /// The language of its words.
    pub language: String,
    /// The local day, `YYYY-MM-DD`.
    pub day: String,
}

impl Here {
    /// This process, now.
    pub(crate) fn now() -> Here {
        Here {
            build: sioul_core::build::DESCRIBED.to_string(),
            store: sioul_core::sealed::opened().map(|store| store.store_id().to_string()).unwrap_or_default(),
            language: crate::backend::tr().language().to_string(),
            day: sioul_core::zone::now().date().to_string(),
        }
    }
}

/// The views to set at the start, each only where the window has none yet.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Shown {
    pub porch: Option<String>,
    pub tasks: Option<String>,
    pub overlaps: Option<String>,
}

impl LastView {
    /// Whether it may show here: written by this file's shape, build, store, language and day.
    pub(crate) fn fits(&self, here: &Here) -> bool {
        self.version == VERSION && self.here == *here
    }

    /// The views to show at the start, as the pages read them, each marked
    /// `kept`; the Porch without its codes. None where nothing was kept or
    /// it does not read as a view.
    pub(crate) fn shown(&self) -> Shown {
        Shown {
            porch: marked(&self.porch, true),
            tasks: marked(&self.tasks, false),
            overlaps: Some(self.overlaps.clone()).filter(|o| serde_json::from_str::<serde_json::Value>(o).is_ok_and(|v| v.is_array())),
        }
    }
}

/// A view (a JSON object) marked `"kept": true`; the Porch's codes taken out.
fn marked(view: &str, porch: bool) -> Option<String> {
    let mut value: serde_json::Value = serde_json::from_str(view).ok()?;
    let object = value.as_object_mut()?;
    object.insert("kept".into(), serde_json::Value::Bool(true));
    if porch {
        object.insert("right_now".into(), serde_json::Value::Array(Vec::new()));
    }
    serde_json::to_string(&value).ok()
}

/// The file, in this profile's cache folder (sealed with the store, never shared).
pub(crate) fn path() -> PathBuf {
    sioul_core::config::cache_dir().join("last-view.json")
}

/// The views kept, if they may show `here`.
pub(crate) fn read(here: &Here) -> Option<LastView> {
    let text = crate::files::read_to_string(path()).ok()?;
    let kept: LastView = serde_json::from_str(&text).ok()?;
    kept.fits(here).then_some(kept)
}

/// Which view of the window changed, for `fresh`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Porch,
    Tasks,
    Overlaps,
}

/// A fresh view set on the window (on its thread, as it is set): kept in
/// memory, and written `GATHER` later off the window's thread, one write a burst.
pub(crate) fn fresh(shared: &Arc<Shared>, part: Part, view: &str) {
    let changed = shared.last_view.lock().is_ok_and(|mut last| {
        let slot = match part {
            Part::Porch => &mut last.porch,
            Part::Tasks => &mut last.tasks,
            Part::Overlaps => &mut last.overlaps,
        };
        if slot.as_str() == view {
            return false;
        }
        view.clone_into(slot);
        last.changed = true;
        true
    });
    if changed && !shared.last_view_writing.swap(true, Ordering::SeqCst) {
        let shared = Arc::clone(shared);
        crate::spawn_named("lastview", move || {
            std::thread::sleep(GATHER);
            write_now(&shared);
        });
    }
}

/// The views in memory written now, as this process shows them (`Here::now`),
/// when one changed since the last write; nothing kept, nothing written.
pub(crate) fn write_now(shared: &Shared) {
    shared.last_view_writing.store(false, Ordering::SeqCst);
    let Ok(mut last) = shared.last_view.lock().map(|mut last| {
        let taken = last.clone();
        last.changed = false;
        taken
    }) else {
        return;
    };
    if !last.changed || (last.porch.is_empty() && last.tasks.is_empty() && last.overlaps.is_empty()) {
        return;
    }
    last.version = VERSION;
    last.here = Here::now();
    let Ok(text) = serde_json::to_string(&last) else { return };
    let path = path();
    let made = path.parent().map_or(Ok(()), |parent| crate::files::create_dir_all(parent));
    if let Err(e) = made.and_then(|()| crate::files::write(&path, text)) {
        eprintln!("Sioul: the last view could not be kept: {e}");
    }
}

/// How long a view of the last view may show at most: one whose fresh view
/// never came (its job failed) is taken away then, and the page shows what
/// it showed before there was a last view, rather than wait for ever.
pub(crate) const STALE_AT_MOST: std::time::Duration = std::time::Duration::from_secs(120);

/// How long the window's `start` waits for the early read before its first
/// frame, at most; past it, the views are set when the read ends, after the frame.
pub(crate) const EARLY_WAIT: std::time::Duration = std::time::Duration::from_millis(200);

/// The last view read, checked and marked (`shown`) on a thread of its
/// own, begun as QML makes the window's Rust object (`WindowShared`, which
/// main.qml declares first) so that it runs while the engine makes the rest
/// of the window, some hundreds of ms on a phone; its receiving end goes to
/// that object alone (`Shared::last_view_early`), which `start` takes. No
/// state outside the object: until 16 December 2026 it was read from `start`
/// itself and set 600 ms after the first frame.
pub(crate) fn read_early() -> std::sync::mpsc::Receiver<Option<Shown>> {
    let (sent, taken) = std::sync::mpsc::channel();
    let began = std::time::Instant::now();
    crate::spawn_named("lastview", move || {
        let shown = read(&Here::now()).map(|kept| kept.shown());
        eprintln!("sioul-perf: the last view read in {} ms, ended {} ms after the start", began.elapsed().as_millis(), crate::since_start().as_millis());
        let _ = sent.send(shown);
    });
    taken
}

/// The window's `start`: the last view's views set where the window has none
/// yet, said as filled from the last view (`perf`). Before the first frame
/// when the early read is done within `EARLY_WAIT` (it began as QML made
/// the window's object); else as soon as it ends. Any view still from the last view
/// `STALE_AT_MOST` later is taken away. Whether the views were set now, before the first frame.
pub(crate) fn show_at_start(sioul: std::pin::Pin<&mut crate::backend::qobject::Sioul>, qt: &QtThread, early: Option<std::sync::mpsc::Receiver<Option<Shown>>>) -> bool {
    let Some(taken) = early else { return false };
    let set_now = match taken.recv_timeout(EARLY_WAIT) {
        Ok(Some(shown)) => {
            apply(sioul, shown);
            true
        }
        Ok(None) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return false,
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            let qt = qt.clone();
            crate::spawn_named("lastview", move || {
                if let Ok(Some(shown)) = taken.recv() {
                    let _ = qt.queue(move |sioul| apply(sioul, shown));
                }
            });
            false
        }
    };
    let qt = qt.clone();
    crate::spawn_named("lastview", move || {
        std::thread::sleep(STALE_AT_MOST);
        let _ = qt.queue(|mut sioul| {
            let shared = sioul.shared();
            let empty = cxx_qt_lib::QString::default();
            for view in [crate::perf::View::Porch, crate::perf::View::Tasks, crate::perf::View::Overlaps] {
                if !shared.start.shows_kept(view) {
                    continue;
                }
                eprintln!("Sioul: {:?} from the last view had no fresh view in {} s: taken away", view, STALE_AT_MOST.as_secs());
                match view {
                    crate::perf::View::Porch => sioul.as_mut().set_porch(empty.clone()),
                    crate::perf::View::Tasks => sioul.as_mut().set_tasks(empty.clone()),
                    _ => sioul.as_mut().set_overlaps(empty.clone()),
                }
                shared.start.forget_kept(view);
            }
        });
    });
    set_now
}

/// The last view's views set on the window, each only where it has none yet
/// (a fresh view that came first is never covered).
fn apply(mut sioul: std::pin::Pin<&mut crate::backend::qobject::Sioul>, shown: Shown) {
    let shared = sioul.shared();
    let empty = (sioul.porch().is_empty(), sioul.tasks().is_empty(), sioul.overlaps().is_empty());
    if let Some(porch) = shown.porch.filter(|_| empty.0) {
        sioul.as_mut().set_porch(cxx_qt_lib::QString::from(&porch));
        crate::perf::filled(&shared.start, crate::perf::View::Porch, true);
    }
    if let Some(tasks) = shown.tasks.filter(|_| empty.1) {
        sioul.as_mut().set_tasks(cxx_qt_lib::QString::from(&tasks));
        crate::perf::filled(&shared.start, crate::perf::View::Tasks, true);
    }
    if let Some(overlaps) = shown.overlaps.filter(|_| empty.2) {
        sioul.as_mut().set_overlaps(cxx_qt_lib::QString::from(&overlaps));
        crate::perf::filled(&shared.start, crate::perf::View::Overlaps, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn here() -> Here {
        Here { build: "0.6.0 (abc)".into(), store: "store-1".into(), language: "fr".into(), day: "2096-12-15".into() }
    }

    fn kept() -> LastView {
        LastView {
            version: VERSION,
            here: here(),
            porch: r#"{"open":true,"right_now":[{"code":"123456"}],"lanes":[{"key":"people","items":[]}]}"#.into(),
            tasks: r#"{"now":{"picked":"t1"},"list":{"groups":[]}}"#.into(),
            overlaps: r#"[{"key":"a"}]"#.into(),
            changed: false,
        }
    }

    /// Shown only where it was written: another store (or none: a profile
    /// made again), another build, language or day, another shape of the
    /// file, and nothing shows; the same, and it shows.
    #[test]
    fn the_last_view_shows_only_where_it_was_written() {
        let kept = kept();
        assert!(kept.fits(&here()));
        for other in [
            Here { store: "store-2".into(), ..here() },
            Here { store: String::new(), ..here() },
            Here { build: "0.6.1 (def)".into(), ..here() },
            Here { language: "en".into(), ..here() },
            Here { day: "2096-12-16".into(), ..here() },
        ] {
            assert!(!kept.fits(&other), "{other:?}");
        }
        assert!(!LastView { version: VERSION + 1, ..kept.clone() }.fits(&here()), "another shape");
        // The file's text, read back the same, with its places flat beside the views.
        let text = serde_json::to_string(&kept).unwrap();
        assert!(text.contains(r#""store":"store-1""#), "{text}");
        assert_eq!(serde_json::from_str::<LastView>(&text).unwrap(), kept);
        assert!(serde_json::from_str::<LastView>("{\"porch\":\"{}\"}").is_err(), "a file without its shape and places is not read");
    }

    /// Each view marked `kept`, as the pages read it; the Porch's codes
    /// never shown from it; what does not read as a view is not shown.
    #[test]
    fn the_views_shown_are_marked_and_the_codes_left_out() {
        let shown = kept().shown();
        let porch: serde_json::Value = serde_json::from_str(shown.porch.as_deref().unwrap()).unwrap();
        assert_eq!(porch["kept"], true);
        assert_eq!(porch["right_now"], serde_json::json!([]), "no code shown from the last view");
        assert_eq!(porch["lanes"][0]["key"], "people", "the rest as it was");
        let tasks: serde_json::Value = serde_json::from_str(shown.tasks.as_deref().unwrap()).unwrap();
        assert_eq!((tasks["kept"].as_bool(), tasks["now"]["picked"].as_str()), (Some(true), Some("t1")));
        assert_eq!(shown.overlaps.as_deref(), Some(r#"[{"key":"a"}]"#));
        let empty = LastView { porch: String::new(), tasks: "not a view".into(), overlaps: "{}".into(), ..kept() }.shown();
        assert_eq!(empty, Shown::default(), "nothing kept, or not a view: nothing shown");
    }

    /// The fresh views are kept in memory as they are set, a burst written
    /// once; an equal view changes nothing and starts no write.
    #[test]
    fn fresh_views_are_kept_and_a_burst_written_once() {
        let shared = Arc::new(Shared::default());
        // A write is pending already: this test's views stay in memory, the file untouched.
        shared.last_view_writing.store(true, Ordering::SeqCst);
        fresh(&shared, Part::Porch, "{\"open\":true}");
        fresh(&shared, Part::Tasks, "{\"list\":{}}");
        fresh(&shared, Part::Overlaps, "[]");
        let last = shared.last_view.lock().unwrap().clone();
        assert_eq!((last.porch.as_str(), last.tasks.as_str(), last.overlaps.as_str()), ("{\"open\":true}", "{\"list\":{}}", "[]"));
        shared.last_view_writing.store(false, Ordering::SeqCst);
        fresh(&shared, Part::Porch, "{\"open\":true}");
        assert!(!shared.last_view_writing.load(Ordering::SeqCst), "the same view: no write asked");
    }

    /// Written and read back on this profile's cache folder (stand-ins):
    /// it shows here, and a file of another store, or not a view file, never does.
    #[test]
    fn the_last_view_is_written_and_read_back_here_alone() {
        sioul_core::config::stand_ins_only();
        let shared = Shared::default();
        *shared.last_view.lock().unwrap() = LastView { porch: "{\"open\":true}".into(), ..LastView::default() };
        write_now(&shared);
        assert!(read(&Here::now()).is_none_or(|v| v.porch != "{\"open\":true}"), "nothing changed since the last write: nothing written");
        shared.last_view.lock().unwrap().changed = true;
        write_now(&shared);
        assert!(!shared.last_view.lock().unwrap().changed, "written: nothing left to write");
        let here = Here::now();
        let back = read(&here).expect("written and read back");
        assert_eq!((back.porch.as_str(), back.here.clone()), ("{\"open\":true}", here.clone()));
        assert!(read(&Here { store: format!("{}-other", here.store), ..here.clone() }).is_none(), "another store: not shown");
        crate::files::write(path(), "not a view").unwrap();
        assert!(read(&here).is_none());
        let _ = crate::files::remove_file(path());
    }
}
