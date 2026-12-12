// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `sioul mail icons`, run by the real program on a home made in the
//! system's temporary folder: names that are no public site's (a device of
//! the network, an address written as numbers) are refused before anything
//! is asked, so no server is reached; each is said, then the count.

use std::path::{Path, PathBuf};
use std::process::Command;

const FOLDERS: [(&str, &str); 5] = [("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"), ("XDG_STATE_HOME", "state"), ("XDG_CACHE_HOME", "cache"), ("HOME", "home")];

fn home() -> PathBuf {
    let root = std::env::temp_dir().join(format!("sioul-mail-icons-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (_, folder) in FOLDERS {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    let config = root.join("config/sioul/config.toml");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(&config, "language = \"en\"\n").unwrap();
    root
}

fn sioul(root: &Path, language: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sioul"));
    command.arg("--config").arg(root.join("config/sioul/config.toml")).args(["--language", language]);
    for (variable, folder) in FOLDERS {
        command.env(variable, root.join(folder));
    }
    command
}

#[test]
fn names_of_no_public_site_are_said_without_asking() {
    let root = home();
    let into = root.join("icons");
    for (language, none, total) in [("en", "router.lan: no icon", "0 icons for 2 domains, in "), ("fr", "router.lan\u{202f}: pas d’icône", "Aucune icône pour 2 domaines, en ")] {
        let out = sioul(&root, language).args(["mail", "icons", "--steps", "--into"]).arg(&into).args(["router.lan", "192.168.1.1"]).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success(), "{text}\n{}", String::from_utf8_lossy(&out.stderr));
        assert!(text.contains(none), "{text}");
        assert!(text.lines().any(|l| l.ends_with("192.168.1.1: no icon") || l.ends_with("192.168.1.1\u{202f}: pas d’icône")), "{text}");
        assert!(text.contains(total), "{text}");
        assert!(!text.contains("    http"), "nothing asked: {text}");
    }
    assert!(!into.join("router.lan.png").exists());
    let _ = std::fs::remove_dir_all(&root);
}
