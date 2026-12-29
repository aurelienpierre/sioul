// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The window lets its pages go as people get them (qml/PageKeeper.qml,
//! docs/qt-quick.md, "How pages live"), on the real window rather than on
//! stand-in pages: the window starts on a demo profile (tools/demo/make-demo.py,
//! SIOUL_DEMO: nothing fetched nor sent), offscreen, with the step list
//! "release" (main.qml: the keeper's delay made three seconds for the run, six
//! pages shown in turn, the delay waited, then the page shown and the one
//! before it alone made, Mail asked again through `withPage` and reached), and
//! the log must say "sioul-release: OK". Each page is let go as on a phone, its
//! parts destroyed while Sioul runs (a map, a PDF, a sound, a list of rows):
//! a crash there ends the window before the verdict.
//!
//! Why: a page let go was first let go on the installed build (review of the
//! page release, 29 December 2026): the documentation's pictures keep every
//! page, so no run of the real window ever let one go before.
//!
//! Needs the window built with the tests' key (`sioul-sync/test-store-key`,
//! a dev-dependency's feature: `cargo test` builds the window with it) and
//! Python 3 for the demo profile. Run it alone:
//! `cargo test --release -p sioul-app --test page_release -- --nocapture`.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The four profile folders under `profile`, as make-demo.py writes them.
const FOLDERS: [(&str, &str); 4] = [("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"), ("XDG_STATE_HOME", "state"), ("XDG_CACHE_HOME", "cache")];

/// The demo profile made anew in `profile` by make-demo.py, with Python 3
/// (`python` first on Windows, where `python3` may be the store's stand-in).
fn make_demo(repo: &Path, profile: &Path) {
    let script = repo.join("tools").join("demo").join("make-demo.py");
    let pythons = if cfg!(windows) { ["python", "python3"] } else { ["python3", "python"] };
    let mut tried = Vec::new();
    for python in pythons {
        match Command::new(python).arg(&script).arg("--into").arg(profile).args(["--language", "en"]).stdout(Stdio::null()).status() {
            Ok(status) if status.success() => return,
            Ok(status) => tried.push(format!("{python}: {status}")),
            Err(e) => tried.push(format!("{python}: {e}")),
        }
    }
    panic!("make-demo.py did not make the demo profile ({})", tried.join("; "));
}

/// The step list's verdict, as main.qml says it: `Some(Ok(..))` for "OK",
/// `Some(Err(why))` for "FAILED", `None` when the log holds neither.
fn verdict(log: &str) -> Option<Result<String, String>> {
    let line = log.lines().find(|line| line.contains("sioul-release: "))?;
    let said = line.split_once("sioul-release: ")?.1.trim().to_string();
    Some(if said.starts_with("OK") { Ok(said) } else { Err(said) })
}

/// The lines saying a page was let go (`sioul-perf: <page> let go`).
fn let_go(log: &str) -> Vec<&str> {
    log.lines().filter(|line| line.contains("sioul-perf: ") && line.trim_end().ends_with(" let go")).collect()
}

#[test]
fn the_window_lets_its_pages_go_and_makes_them_again() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let base = std::env::temp_dir().join(format!("sioul-release-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (profile, shots) = (base.join("profile"), base.join("shots"));
    std::fs::create_dir_all(&shots).expect("the pictures' folder");
    make_demo(&repo, &profile);
    let mut window = Command::new(env!("CARGO_BIN_EXE_sioul-app"));
    for (variable, folder) in FOLDERS {
        let path: PathBuf = profile.join(folder);
        std::fs::create_dir_all(&path).expect("a profile folder");
        // Made for tests: the guard of the tests' folders lets the window write there.
        std::fs::write(path.join(sioul_core::config::STAND_IN_MARK), "A folder made for Sioul's tests.\n").expect("the stand-in's mark");
        window.env(variable, &path);
    }
    let log_path = base.join("log");
    let log = std::fs::File::create(&log_path).expect("the window's log");
    window
        .envs([
            ("SIOUL_DEMO", "1"),
            ("SIOUL_GRAB_STEPS", "release"),
            ("SIOUL_TEST_STORE_KEY", "1"),
            ("SIOUL_TEST_PASSWORD", "x"),
            ("SIOUL_THEME", "light"),
            ("QT_QPA_PLATFORM", "offscreen"),
            ("QT_QUICK_BACKEND", "software"),
            ("QT_FORCE_STDERR_LOGGING", "1"),
            ("QT_LOGGING_RULES", "js.info=true;qml.info=true"),
            // A runner may refuse Chromium's own sandbox; no page is shown here.
            ("QTWEBENGINE_DISABLE_SANDBOX", "1"),
            ("LANG", "en_US.UTF-8"),
        ])
        .env("SIOUL_GRAB", &shots)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdin(Stdio::null())
        .stdout(log.try_clone().expect("the log, twice"))
        .stderr(log);
    let began = Instant::now();
    let mut child = window.spawn().expect("the window started");
    // About 30 steps of a second and a half, after the start: three minutes at most.
    let ended = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if began.elapsed() < Duration::from_secs(180) => std::thread::sleep(Duration::from_millis(500)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let text = std::fs::read_to_string(&log_path).unwrap_or_default();
    let tail: String = text.lines().rev().take(60).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
    let gone = let_go(&text);
    // Written past the test harness's capture, so that a passing run's log says them too.
    let _ = writeln!(std::io::stderr(), "sioul-release-test: {} pages let go: {:?} (window ended: {ended:?}, after {} s)", gone.len(), gone, began.elapsed().as_secs());
    match verdict(&text) {
        Some(Ok(_)) => {}
        Some(Err(why)) => panic!("the pages were not let go as people get them: {why}; its log's end:\n{tail}"),
        None => panic!("the window never said its verdict (ended: {ended:?}, after {} s): a crash as a page went? its log's end:\n{tail}", began.elapsed().as_secs()),
    }
    assert!(!gone.is_empty(), "no page said it was let go; its log's end:\n{tail}");
    let _ = std::fs::remove_dir_all(&base);
}

/// The verdict and the pages let go are read as main.qml and PageKeeper.qml say them.
#[test]
fn the_verdict_and_the_pages_let_go_are_read_from_the_log() {
    let log = "qml: sioul-perf: PorchPage.qml made in 210 ms\nqml: sioul-perf: TasksPage.qml let go\nqml: sioul-perf: MailPage.qml kept: typed words\nqml: sioul-release: OK, 4 pages let go\n";
    assert_eq!(verdict(log), Some(Ok("OK, 4 pages let go".to_string())));
    assert_eq!(let_go(log), ["qml: sioul-perf: TasksPage.qml let go"]);
    assert_eq!(verdict("qml: sioul-release: FAILED: MailPage.qml still made (typed words)\n"), Some(Err("FAILED: MailPage.qml still made (typed words)".to_string())));
    assert_eq!(verdict("qml: sioul-perf: TasksPage.qml let go\n"), None);
}
