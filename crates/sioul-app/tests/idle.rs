// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A minute of the window left alone costs few calls of what Sioul keeps:
//! the window starts on a demo profile (tools/demo/make-demo.py, SIOUL_DEMO:
//! nothing fetched nor sent), sealed at its start under the tests' key, offscreen,
//! with the step list "idle" (main.qml: the Porch shown, a minute for the
//! start's work to end, the minute's work run once more and half a minute
//! for it, then a minute between "sioul-idle: begin" and "sioul-idle: end"),
//! and the store's counts (`SIOUL_STORE_COUNTS`: each
//! second's calls by kind) are summed over that minute and held to bounds.
//!
//! Why: at rest the window re-listed and re-asked the same folders and files
//! every few seconds; free on Linux, the same calls cost about 1.6 cores on
//! Windows, where each one opens a file that the antivirus looks at (issue
//! #5, 11 December 2026). This test runs on each system of the CI (the
//! window tests' job), so that the pattern cannot come back unseen. Its
//! counts are printed whether it passes or not: compare them between runs.
//!
//! Needs the window built with the tests' key (`sioul-sync/test-store-key`,
//! a dev-dependency's feature: `cargo test` builds the window with it) and
//! Python 3 for the demo profile. Run it alone:
//! `cargo test --release -p sioul-app --test idle -- --nocapture`.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The most calls of each kind in the minute measured, on the demo profile
/// (its mail, calendars and address books; no sharing). Measured
/// on CI on 12 December 2026 with the code before perf-idle: Linux route
/// 2204, stat 1128, list 151, read opened 3, write 3; Windows route 5826,
/// stat 2574, list 514, read opened 14, write 14. The bounds are about one
/// and a half times Windows'. A bound passed is a pattern of repeated work
/// come back: find it with the threads the test prints as calling most.
const MOST: [(&str, u64); 5] = [("route", 9000), ("stat", 4000), ("list", 800), ("read opened", 40), ("write", 40)];

/// The four profile folders under `profile`, as make-demo.py writes them.
const FOLDERS: [(&str, &str); 4] = [("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"), ("XDG_STATE_HOME", "state"), ("XDG_CACHE_HOME", "cache")];

/// Each second's line of the store's counts (`sealed::counts`): its calls by kind.
fn counted(line: &str) -> Option<BTreeMap<String, u64>> {
    let calls = line.strip_prefix("sioul-store: ")?.split("; parts:").next()?;
    let mut out = BTreeMap::new();
    for call in calls.split(", ") {
        // "read opened 66 in 1282 ms": the kind, its count, its time.
        let words: Vec<&str> = call.split(' ').collect();
        let at = words.iter().position(|w| *w == "in")?;
        let count: u64 = words.get(at.checked_sub(1)?)?.parse().ok()?;
        *out.entry(words[..at - 1].join(" ")).or_default() += count;
    }
    Some(out)
}

/// The calls of the minute between the two marks, summed by kind; None when
/// the log does not hold both marks.
fn minute(log: &str) -> Option<BTreeMap<String, u64>> {
    let begin = log.find("sioul-idle: begin")?;
    let end = begin + log[begin..].find("sioul-idle: end")?;
    let mut sum = BTreeMap::new();
    for line in log[begin..end].lines() {
        for (kind, count) in counted(line.trim()).unwrap_or_default() {
            *sum.entry(kind).or_default() += count;
        }
    }
    Some(sum)
}

/// The threads that called most in the minute between the two marks, by
/// their calls (each second's `busiest threads:`, four at most a second),
/// the busiest first: who keeps calling at rest.
fn busiest(log: &str) -> Vec<(String, u64)> {
    let Some(begin) = log.find("sioul-idle: begin") else { return Vec::new() };
    let end = log[begin..].find("sioul-idle: end").map_or(log.len(), |end| begin + end);
    let mut sum: BTreeMap<String, u64> = BTreeMap::new();
    for line in log[begin..end].lines() {
        let Some((_, threads)) = line.split_once("; busiest threads: ") else { continue };
        // The second's writes follow its threads (`; writes: …`).
        let threads = threads.split("; writes: ").next().unwrap_or(threads);
        for thread in threads.trim().split(", ") {
            // "pool minute 600": the name may hold spaces, the count is last.
            if let Some((name, count)) = thread.rsplit_once(' ')
                && let Ok(count) = count.parse::<u64>()
            {
                *sum.entry(name.to_string()).or_default() += count;
            }
        }
    }
    let mut all: Vec<(String, u64)> = sum.into_iter().collect();
    all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    all
}

/// The writes of the minute between the two marks, by folder and writer
/// (each second's `writes:`), the most first: who writes at rest.
fn writers(log: &str) -> Vec<(String, u64)> {
    let Some(begin) = log.find("sioul-idle: begin") else { return Vec::new() };
    let end = log[begin..].find("sioul-idle: end").map_or(log.len(), |end| begin + end);
    let mut sum: BTreeMap<String, u64> = BTreeMap::new();
    for line in log[begin..end].lines() {
        let Some((_, writes)) = line.split_once("; writes: ") else { continue };
        for write in writes.trim().split(", ") {
            // "data/notes 2 by work-show": the folder, its count, then its writer.
            if let Some((folder, rest)) = write.split_once(' ')
                && let Some((count, thread)) = rest.split_once(" by ")
                && let Ok(count) = count.parse::<u64>()
            {
                *sum.entry(format!("{folder} by {thread}")).or_default() += count;
            }
        }
    }
    let mut all: Vec<(String, u64)> = sum.into_iter().collect();
    all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    all
}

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

/// The demo's doses (07:30, 12:30 and 20:00, `make-demo.py`) moved ten to
/// twelve hours away from now, before the window first opens the profile.
/// A dose's reminder due while the minute is measured is no idle minute: on a
/// runner with no notification server it is tried again and again, its record
/// written at each try (CI run 49359678508 at 20:05 UTC: 19 writes by the
/// thread `notify`, 44 in all), so that the count depended on the hour the
/// test ran. Its times as quoted strings (`times`, `amounts`'s keys).
fn doses_away_from_now(profile: &Path) {
    let path = profile.join("data").join("sioul").join("health.toml");
    let text = std::fs::read_to_string(&path).expect("the demo's health.toml");
    assert!(text.contains("\"20:00\""), "the demo's doses as this test knows them: {text}");
    let now = jiff::Zoned::now();
    let times = ["07:30", "12:30", "20:00"];
    // Each marked first, then each written: a time moved never stands for another one still to move.
    let marked = times.iter().enumerate().fold(text, |text, (n, at)| text.replace(&format!("\"{at}\""), &format!("\"@dose-{n}@\"")));
    let moved = (0..times.len()).fold(marked, |text, n| {
        let hour = (i64::from(now.hour()) + 10 + n as i64) % 24;
        text.replace(&format!("\"@dose-{n}@\""), &format!("\"{hour:02}:{:02}\"", now.minute()))
    });
    std::fs::write(&path, moved).expect("the demo's health.toml, its doses moved");
}

#[test]
fn an_idle_minute_costs_few_calls_of_what_sioul_keeps() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let base = std::env::temp_dir().join(format!("sioul-idle-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (profile, shots) = (base.join("profile"), base.join("shots"));
    std::fs::create_dir_all(&shots).expect("the pictures' folder");
    make_demo(&repo, &profile);
    doses_away_from_now(&profile);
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
            ("SIOUL_GRAB_STEPS", "idle"),
            ("SIOUL_TEST_STORE_KEY", "1"),
            ("SIOUL_STORE_COUNTS", "1"),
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
    // A minute to settle, the minute's work once and half a minute, a minute measured, the start and the close: six minutes at most.
    let ended = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if began.elapsed() < Duration::from_secs(360) => std::thread::sleep(Duration::from_millis(500)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let text = std::fs::read_to_string(&log_path).unwrap_or_default();
    let tail: String = text.lines().rev().take(40).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
    let Some(sum) = minute(&text) else {
        panic!("the window never said both marks of its idle minute (ended: {ended:?}, after {} s); its log's end:\n{tail}", began.elapsed().as_secs());
    };
    // Written past the test harness's capture, so that a passing run's log says them too.
    let _ = writeln!(std::io::stderr(), "sioul-idle-test: an idle minute's calls of what Sioul keeps, by kind: {sum:?}; the threads that called most: {:?}; its writes: {:?} (window ended: {ended:?})", busiest(&text).into_iter().take(10).collect::<Vec<_>>(), writers(&text));
    let config = profile.join("config").join("sioul");
    assert!(config.join("store.toml").exists(), "the demo profile was not sealed at the start (a window built without sioul-sync/test-store-key?); its log's end:\n{tail}");
    let over: Vec<String> = MOST.iter().filter(|(kind, most)| sum.get(*kind).copied().unwrap_or(0) > *most).map(|(kind, most)| format!("{kind} {} (at most {most})", sum.get(*kind).copied().unwrap_or(0))).collect();
    assert!(over.is_empty(), "an idle minute called what Sioul keeps more than its bounds: {}; all: {sum:?}; its writes: {:?}", over.join(", "), writers(&text));
    let _ = std::fs::remove_dir_all(&base);
}

/// The counts' lines are read as `sealed::counts` writes them, and only
/// those between the marks are summed.
#[test]
fn a_minute_s_counts_are_read_between_its_marks() {
    let line = "sioul-store: route 2814 in 817 ms, stat 2276 in 1202 ms, read opened 66 in 1282 ms; parts: look 2790 in 1516 ms; slowest reads: data/mail/a/cur 60 in 1231 ms by mail-watch";
    let one = counted(line).unwrap();
    assert_eq!((one["route"], one["stat"], one["read opened"]), (2814, 2276, 66));
    assert!(!one.contains_key("look"), "the parts are not calls");
    let log = format!("{line}\nqml: sioul-idle: begin\n{line}\nqt: something else\n{line}\nqml: sioul-idle: end\n{line}\n");
    let sum = minute(&log).unwrap();
    assert_eq!((sum["route"], sum["stat"]), (2 * 2814, 2 * 2276), "the two lines between the marks alone");
    assert_eq!(minute("qml: sioul-idle: begin\n"), None, "no end: nothing measured");
    let threads = format!("{line}; busiest threads: minute 1200, pool minute 600\nqml: sioul-idle: begin\n{line}; busiest threads: pool minute 30, minute 20, share-watcher 211\nqml: sioul-idle: end\n");
    assert_eq!(busiest(&threads), [("share-watcher".to_string(), 211), ("pool minute".to_string(), 30), ("minute".to_string(), 20)], "between the marks alone, a name with a space kept whole");
    // The writes follow the threads: each named by its folder and writer, summed over the minute.
    let written = format!("qml: sioul-idle: begin\n{line}; busiest threads: backend 40, notify 12; writes: data/notices 2 by notify, state/sioul 1 by backend\n{line}; busiest threads: notify 3; writes: data/notices 1 by notify\nqml: sioul-idle: end\n");
    assert_eq!(busiest(&written), [("backend".to_string(), 40), ("notify".to_string(), 15)], "the writes are no thread");
    assert_eq!(writers(&written), [("data/notices by notify".to_string(), 3), ("state/sioul by backend".to_string(), 1)]);
}
