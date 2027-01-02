// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The window's crash log (sioul-core's `crashlog`, docs/crash-log.md): begun
//! at the start, its handlers armed (a panic, Qt's messages through
//! cpp/crashlog.cpp, a signal, Windows' unhandled exception), told the step
//! of the start and the page in view, finished at a clean close. A report of
//! the last time Sioul stopped is named once on the Porch (CrashCard.qml),
//! with Copy and Open: nobody needs the system's event viewer or logcat.
//!
//! Process-wide on purpose, as the handlers it serves: Qt's handler and the
//! system's reach the recorder with no way to be handed it.

use sioul_core::crashlog::Recorder;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

// SAFETY: declared as cpp/crashlog.cpp defines it: extern "C", no arguments.
unsafe extern "C" {
    /// Qt's messages handed to `sioul_crash_qt`, then to the handler before (cpp/crashlog.cpp).
    fn sioul_crash_follow_qt();
}

/// This window's recorder, once begun.
static RECORDER: OnceLock<Arc<Recorder>> = OnceLock::new();

/// The report of the last stop, until the person has seen it on the Porch.
static NAMED: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The crash log begun in the state folder's `log`, the last stop's report
/// kept to be named, the handlers armed. Once, at the window's start, after
/// the hand-over to a Sioul already open (a second start leaves at once and
/// keeps nothing).
pub(crate) fn begin() {
    if RECORDER.get().is_some() {
        return;
    }
    let (recorder, last) = Recorder::begin(&sioul_core::crashlog::folder(), sioul_core::crashlog::scrubber(), sioul_core::build::DESCRIBED);
    if let Some(path) = &last {
        // Said in the log too, for a start that never reaches the window.
        eprintln!("Sioul: Sioul stopped last time; its report is {}", sioul_core::logline::file(&path));
    }
    *NAMED.lock().unwrap_or_else(PoisonError::into_inner) = last;
    sioul_core::crashlog::hook_panics(Arc::clone(&recorder));
    sioul_core::crashlog::arm(&recorder);
    let _ = RECORDER.set(recorder);
    // SAFETY: cpp/crashlog.cpp installs Qt's handler, which `sioul_crash_qt` serves; before any Qt object.
    unsafe { sioul_crash_follow_qt() };
    step("start");
}

/// The step the start or the work is at, by its id: "start", "store", "gate",
/// "application", "window", "running", "closing".
pub(crate) fn step(id: &str) {
    if let Some(recorder) = RECORDER.get() {
        recorder.step(id);
    }
}

/// The page in view, by its id (main.qml's `pageNames`: "ui-mail"), never what it shows.
pub(crate) fn page(id: &str) {
    if let Some(recorder) = RECORDER.get() {
        recorder.page(id);
    }
}

/// An error that does not stop Sioul, by its words (no message, address or name: the
/// recorder clears them anyway): kept in the report a clean close keeps, never named.
pub(crate) fn error(words: &str) {
    if let Some(recorder) = RECORDER.get() {
        recorder.error(words);
    }
}

/// Sioul closes as it should: nothing to name at the next start.
pub(crate) fn finish() {
    if let Some(recorder) = RECORDER.get() {
        recorder.finish();
    }
}

/// A message of Qt's, from cpp/crashlog.cpp: its level (QtMsgType), its
/// category and its words, cleared by the recorder before they are kept.
///
/// # Safety
///
/// `category` and `text` are null or C strings alive for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioul_crash_qt(level: i32, category: *const std::ffi::c_char, text: *const std::ffi::c_char) {
    let Some(recorder) = RECORDER.get() else { return };
    // SAFETY: as the caller promises.
    let (category, text) = unsafe { (words(category), words(text)) };
    recorder.qt(level, &category, &text);
}

/// A message on its way to the system's own log, from cpp/crashlog.cpp:
/// `text` cleared (`sioul_core::logline`) into `out`, which has room for
/// `room` bytes, the ending zero among them.
///
/// # Safety
///
/// `text` is null or a C string, `out` points to `room` bytes, both alive for
/// the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioul_log_clear(text: *const std::ffi::c_char, out: *mut std::ffi::c_char, room: usize) {
    if out.is_null() || room == 0 {
        return;
    }
    // SAFETY: as the caller promises.
    let line = sioul_core::logline::cleared(&unsafe { words(text) });
    let mut end = line.len().min(room - 1);
    while !line.is_char_boundary(end) {
        end -= 1;
    }
    // SAFETY: `end` + 1 bytes at most `room`, which `out` holds; the two never overlap.
    unsafe {
        std::ptr::copy_nonoverlapping(line.as_ptr().cast(), out, end);
        *out.add(end) = 0;
    }
}

/// A C string's words, "" for none.
///
/// # Safety
///
/// `pointer` is null or a C string alive for the call.
unsafe fn words(pointer: *const std::ffi::c_char) -> String {
    if pointer.is_null() {
        return String::new();
    }
    // SAFETY: as the caller promises.
    let text = unsafe { std::ffi::CStr::from_ptr(pointer) };
    text.to_string_lossy().into_owned()
}

/// The report of the last stop for the Porch's card, while not seen:
/// `{"path", "url", "text"}` (`text` for Copy, `url` for Open), else "null".
pub(crate) fn report_json() -> String {
    let named = NAMED.lock().unwrap_or_else(PoisonError::into_inner).clone();
    report_of(named)
}

fn report_of(named: Option<PathBuf>) -> String {
    let Some(path) = named else { return "null".to_string() };
    // In clear by rule (`log/`): read as the system's file.
    let Ok(text) = crate::files::read_to_string(&path) else { return "null".to_string() };
    serde_json::json!({ "path": path.display().to_string(), "url": crate::backend::file_url(&path), "text": text }).to_string()
}

/// The report seen (its card's ✕): not named again.
pub(crate) fn seen() {
    *NAMED.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

#[cfg(test)]
mod tests {
    /// The report the card shows: its path, a link to open it and its words
    /// for Copy; nothing when none is named or it is gone.
    #[test]
    fn the_card_gets_the_report_s_path_link_and_words() {
        let folder = std::env::temp_dir().join(format!("sioul-crash-card-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("crash-20261213-094200.txt");
        std::fs::write(&path, "Sioul stopped.\nPage: ui-mail\n").unwrap();
        let shown: serde_json::Value = serde_json::from_str(&super::report_of(Some(path.clone()))).unwrap();
        assert_eq!(shown["path"], path.display().to_string());
        assert_eq!(shown["text"], "Sioul stopped.\nPage: ui-mail\n");
        assert!(shown["url"].as_str().is_some_and(|u| u.starts_with("file:") && u.ends_with("crash-20261213-094200.txt")), "{shown}");
        assert_eq!(super::report_of(None), "null");
        std::fs::remove_file(&path).unwrap();
        assert_eq!(super::report_of(Some(path)), "null", "a report taken away is not named");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Qt's handler (cpp/crashlog.cpp) keeps the window's own console lines
    /// and web pages' out of the log, hands every message but a web page's on
    /// to the handler before, and is installed once; read in the sources.
    #[test]
    fn qt_s_handler_keeps_the_window_s_and_web_pages_lines_out() {
        let cpp = include_str!("../cpp/crashlog.cpp");
        let kept = &cpp[cpp.find("bool kept(").expect("the filter")..];
        let kept = &kept[..kept.find("\n}\n").expect("its end")];
        for refused in ["QtDebugMsg", "\"qml\"", "\"js\""] {
            assert!(kept.contains(refused), "{refused} left out:\n{kept}");
        }
        let heard = &cpp[cpp.find("void heard(").expect("the handler")..];
        assert!(heard.find("if (kept(").unwrap() < heard.find("before(type, context, message)").unwrap(), "kept, then handed on");
        // Outside the window's checks, a web page's line goes no further.
        let after_checks = &heard[heard.find("before(type, context, message)").unwrap()..];
        let page = after_checks.find("if (std::strcmp(category, \"js\") == 0)\n        return;").expect("a web page's line stops there");
        assert!(after_checks.rfind("before(type, context, QString").is_some_and(|on| page < on), "before any other is handed on");
        assert!(cpp.contains("before = qInstallMessageHandler(heard)"));
        // Begun after the Windows log's handler, which it hands on to; after the hand-over to a Sioul open.
        let lib = include_str!("lib.rs");
        let run = &lib[lib.find("pub fn run() -> i32").expect("run")..];
        let begun = run.find("crash::begin()").expect("begun in run");
        assert!(run.find("windows_log();").is_some_and(|w| w < begun), "after the Windows log");
        assert!(run.find("outside::listen()").is_some_and(|l| l < begun), "after the hand-over");
        assert!(run.rfind("crash::finish()").is_some_and(|f| f > run.find("app.exec()").unwrap()), "finished after the window closed");
    }

    /// Each process Android starts clears a panic's words before any log, the one that only reads
    /// for another app too.
    #[test]
    fn every_android_process_clears_a_panic_s_words_first() {
        for (source, name) in [(include_str!("lib.rs"), "fn sioul_android_init("), (include_str!("door.rs"), "fn sioul_android_init_reader(")] {
            let body = &source[source.find(name).expect(name)..];
            let hook = body.find("crashlog::hook_panics_said();").expect("the hook");
            assert!(body.find("sioul_sync::android::init").is_some_and(|init| hook < init), "{name}: before all else");
        }
    }
}
