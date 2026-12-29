// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Every test-only feature of Sioul's crates leaves a `SIOUL_TEST_BUILD_`
//! mark in a binary built with it, so that the shipping check
//! (tools/check-test-marks.sh, which looks for that prefix alone) refuses
//! such a binary (review of 8 December 2026, B9: `insecure-test-tls`, which
//! accepts any certificate, had lost its mark).

use std::path::Path;

/// Each crate's own test-only feature and the mark its sources keep.
const MARKS: &[(&str, &str, &str)] = &[
    ("sioul-core", "test-hooks", "SIOUL_TEST_BUILD_HOOKS"),
    ("sioul-core", "test-store-key", "SIOUL_TEST_BUILD_STORE_KEY"),
    ("sioul-core", "stand-in-guard", "SIOUL_TEST_BUILD_STAND_IN_GUARD"),
    ("sioul-sync", "insecure-test-tls", "SIOUL_TEST_BUILD_INSECURE_TLS"),
    ("sioul-sync", "no-keyring", "SIOUL_TEST_BUILD_NO_KEYRING"),
    ("sioul-app", "qml-from-folder", "SIOUL_TEST_BUILD_QML_FROM_FOLDER"),
];

fn sources(dir: &Path, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(std::fs::read_to_string(&path).unwrap_or_default());
        }
    }
}

/// Every feature of every crate is either another crate's feature passed
/// on (`"sioul-sync/insecure-test-tls"`) or one of `MARKS`, whose mark sits
/// in a source file of its crate that names the feature.
#[test]
fn every_test_feature_leaves_a_mark_the_shipping_check_finds() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut seen = 0;
    for entry in std::fs::read_dir(&crates).unwrap().filter_map(Result::ok) {
        let manifest = entry.path().join("Cargo.toml");
        let Ok(text) = std::fs::read_to_string(&manifest) else { continue };
        let name = entry.file_name().to_string_lossy().to_string();
        let parsed: toml::Table = text.parse().unwrap_or_else(|e| panic!("{}: {e}", manifest.display()));
        let Some(features) = parsed.get("features").and_then(toml::Value::as_table) else { continue };
        let mut files = Vec::new();
        sources(&entry.path().join("src"), &mut files);
        for (feature, enables) in features {
            let passed_on = enables.as_array().is_some_and(|list| !list.is_empty() && list.iter().all(|v| v.as_str().is_some_and(|v| v.contains('/'))));
            if passed_on {
                continue;
            }
            let Some((_, _, mark)) = MARKS.iter().find(|(c, f, _)| *c == name && f == feature) else {
                panic!("{name}'s feature “{feature}” has no SIOUL_TEST_BUILD_ mark: give it one in the code it turns on (as `no_keyring` does) and add it to MARKS");
            };
            let named = format!("feature = \"{feature}\"");
            assert!(files.iter().any(|f| f.contains(&named) && f.contains(&format!("\"{mark}: this build"))), "{name}'s feature “{feature}”: no source file of the crate both names it and keeps the mark \"{mark}: this build …\", which the shipping check looks for");
            seen += 1;
        }
    }
    assert_eq!(seen, MARKS.len(), "every feature of MARKS is still declared");
}

/// The shipping check looks for the whole mark, its words after the name
/// included: the prefix alone is written in the developers' notes, which
/// `sioul` bundles for agents, and stopped the 0.2.5 release.
#[test]
fn the_shipping_check_looks_for_the_whole_marks() {
    let script = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/check-test-marks.sh")).unwrap();
    assert!(script.contains("grep -a -o 'SIOUL_TEST_BUILD_[A-Z_]*: this build'"), "tools/check-test-marks.sh looks for whole SIOUL_TEST_BUILD_ marks");
    for (_, _, mark) in MARKS {
        assert!(mark.starts_with("SIOUL_TEST_BUILD_") && mark[17..].chars().all(|c| c.is_ascii_uppercase() || c == '_'), "{mark}");
    }
}
