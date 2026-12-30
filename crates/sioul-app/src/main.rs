// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `sioul-app`: Sioul's window, as a desktop program; the window itself is
//! the library beside it (lib.rs).

// A window, not a terminal program: no console opens beside it on Windows.
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    // `sioul-app remind …`, as the AppImage's entry for the reminders' watcher starts it, and
    // `sioul-app mcp`, as an AI agent connected to the AppImage does: the
    // `sioul` beside this program runs in its place (`sioul_app::remind_handover`).
    #[cfg(all(unix, not(target_os = "android")))]
    {
        let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
        if let Some((sioul, args)) = std::env::current_exe().ok().and_then(|exe| sioul_app::remind_handover(&exe, &args)) {
            let error = std::os::unix::process::CommandExt::exec(std::process::Command::new(&sioul).args(&args));
            eprintln!("Sioul: its command line, beside this program, did not start: {error}");
            std::process::exit(127);
        }
    }
    sioul_app::run();
}
