// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `sioul-app remind …` runs the `sioul` beside it with the same arguments:
//! the AppImage's entry for the reminders' watcher names the AppImage, whose
//! AppRun starts `sioul-app` alone (docs/reminders.md). The real program, in
//! a scratch folder of the build's own (a hard link, so that it finds the
//! stand-in `sioul` beside it, which writes down what it was given).

#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn sioul_app_remind_hands_over_to_sioul() {
    use std::os::unix::fs::PermissionsExt;
    let built = std::path::Path::new(env!("CARGO_BIN_EXE_sioul-app"));
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("remind-handover-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let window = dir.join("sioul-app");
    // A symbolic link would be followed back to the build's folder (`current_exe`): a hard link, else a copy.
    if std::fs::hard_link(built, &window).is_err() {
        std::fs::copy(built, &window).unwrap();
    }
    let said = dir.join("said");
    let stand_in = dir.join("sioul");
    std::fs::write(&stand_in, format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\n", said.display())).unwrap();
    std::fs::set_permissions(&stand_in, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut child = std::process::Command::new(&window).args(["remind", "--watch", "--session"]).env("QT_QPA_PLATFORM", "minimal").stdin(std::process::Stdio::null()).spawn().unwrap();
    // A window that started instead never ends by itself: waited a minute at most, then stopped.
    let started = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break Some(status);
        }
        if started.elapsed() > std::time::Duration::from_secs(60) {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    let given = std::fs::read_to_string(&said).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(status.is_some_and(|s| s.success()), "the window started in its place: {status:?}");
    assert_eq!(given, "remind\n--watch\n--session\n");
}
