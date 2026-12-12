// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The optional features' keys between devices (docs/features.md,
//! docs/database.md): `[features]` travels with the settings one entry per
//! key, the later written kept, as every setting; `[offers]` the same, each
//! feature with its day. A device whose Sioul does not know the table (0.1.0, whose sharing
//! and configuration writers are these, unchanged) carries it, keeps it
//! through its own saves and sends it on. Fiction only.

use super::tests::{Computer, MINUTE, NOW, quick_key, scratch};
use super::*;
use sioul_core::features::{self, Feature};

/// Each key of `[features]` is an entry of its own, and each offer.
#[test]
fn each_feature_key_is_an_entry_of_its_own() {
    let text = "language = \"en\"\n\n[features]\nbudgets = true\ninvoices = false\n\n[offers]\nbudgets = 2026-11-24\nai = 2026-12-02\n";
    let entries = toml_entries(text, &CONFIG_RULES).unwrap();
    let names: Vec<&str> = entries.iter().map(|(k, _)| k.as_str()).collect();
    assert!(names.contains(&"features\u{1f}budgets") && names.contains(&"features\u{1f}invoices"), "{names:?}");
    assert!(names.contains(&"offers\u{1f}budgets") && names.contains(&"offers\u{1f}ai"), "each offer its own entry, with its day: {names:?}");
    // Received by a file without the table: written in place, the rest kept.
    let mine = "# mine\nlanguage = \"fr\"\n";
    let budgets = entries.iter().find(|(k, _)| k == "features\u{1f}budgets").unwrap();
    let new = toml_write(mine, &CONFIG_RULES, &[(budgets.0.as_str(), Some(budgets.1.as_str()))], false).unwrap();
    assert!(new.starts_with("# mine\nlanguage = \"fr\"\n") && new.contains("[features]") && new.contains("budgets = true"), "{new}");
}

/// Two devices that disagree on a feature's key: the later written is kept
/// on both, the other keys as each said them. A device that never wrote
/// the table (as a 0.1.0 one) receives it, keeps it through a save of its
/// own (`config::set_value`, unchanged since 0.1.0), and sends nothing that
/// takes it away.
#[test]
fn a_features_key_travels_and_the_later_one_holds() {
    let base = scratch("features-keys");
    let folder = base.join("Nextcloud").join("sioul-shared");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let (desk_config, phone_config) = (desk.path("config/config.toml"), phone.path("config/config.toml"));
    let read = |c: &Computer| Config::load(&c.path("config/config.toml")).unwrap();
    let profile = |c: &Computer| features::Profile { data: c.roots.data.clone(), state: c.roots.state.clone(), records: None, lost: false };
    desk.write("config/config.toml", "language = \"en\"\n");
    phone.write("config/config.toml", "language = \"en\"\n");
    desk.exchange(&folder, &key, NOW);
    phone.exchange(&folder, &key, NOW + MINUTE);

    // The desk turns Budgets and Invoices on (with Clients); the phone, which never knew the table, hears it.
    features::set(&desk_config, &profile(&desk), Feature::Budgets, true).unwrap();
    features::set(&desk_config, &profile(&desk), Feature::Invoices, true).unwrap();
    let day: jiff::civil::Date = "2026-11-24".parse().unwrap();
    features::offer(&desk_config, Feature::Papers, day).unwrap();
    features::offer(&phone_config, Feature::Ai, day).unwrap();
    desk.exchange(&folder, &key, NOW + 2 * MINUTE);
    phone.exchange(&folder, &key, NOW + 3 * MINUTE);
    let config = read(&phone);
    assert_eq!((features::key(&config, Feature::Budgets), features::key(&config, Feature::Invoices), features::key(&config, Feature::Clients)), (Some(true), Some(true), Some(true)), "{}", phone.read("config/config.toml"));
    assert_eq!(features::offers_made(&config), [(Feature::Papers, day), (Feature::Ai, day)], "two offers made on two devices, both kept");

    // A save of the phone's own, as 0.1.0 writes it: the table stays as it is, and nothing goes that removes it.
    sioul_core::config::set_value(&phone_config, "theme", &sioul_core::config::SettingValue::Text("dark".into())).unwrap();
    let text = phone.read("config/config.toml");
    assert!(text.contains("[features]") && text.contains("budgets = true") && text.contains("theme = \"dark\""), "{text}");
    phone.exchange(&folder, &key, NOW + 4 * MINUTE);
    desk.exchange(&folder, &key, NOW + 5 * MINUTE);
    assert_eq!(features::key(&read(&desk), Feature::Budgets), Some(true), "{}", desk.read("config/config.toml"));
    assert!(desk.read("config/config.toml").contains("theme = \"dark\""));

    // The desk turns Budgets off; the phone hears it, then turns it on again, later: the later word holds.
    features::set(&desk_config, &profile(&desk), Feature::Budgets, false).unwrap();
    desk.exchange(&folder, &key, NOW + 6 * MINUTE);
    phone.exchange(&folder, &key, NOW + 6 * MINUTE + 1_000);
    assert_eq!(features::key(&read(&phone), Feature::Budgets), Some(false), "the desk's off heard: {}", phone.read("config/config.toml"));
    features::set(&phone_config, &profile(&phone), Feature::Budgets, true).unwrap();
    features::set(&phone_config, &profile(&phone), Feature::Time, true).unwrap();
    phone.exchange(&folder, &key, NOW + 7 * MINUTE);
    desk.exchange(&folder, &key, NOW + 8 * MINUTE);
    for computer in [&desk, &phone] {
        let config = read(computer);
        let text = computer.read("config/config.toml");
        assert_eq!(features::key(&config, Feature::Budgets), Some(true), "the later word holds: {text}");
        assert_eq!((features::key(&config, Feature::Time), features::key(&config, Feature::Invoices)), (Some(true), Some(true)), "{text}");
    }
    assert_eq!(desk.exchange(&folder, &key, NOW + 9 * MINUTE).sent, 0, "nothing changed: nothing goes out");
    assert_eq!(phone.exchange(&folder, &key, NOW + 10 * MINUTE).sent, 0);

    // Undo on the phone takes Time's key out again: gone on the desk too, the feature read by its data.
    features::restore(&phone_config, &[(Feature::Time, None)]).unwrap();
    phone.exchange(&folder, &key, NOW + 11 * MINUTE);
    desk.exchange(&folder, &key, NOW + 12 * MINUTE);
    for computer in [&desk, &phone] {
        let config = read(computer);
        assert_eq!((features::key(&config, Feature::Time), features::key(&config, Feature::Budgets)), (None, Some(true)), "{}", computer.read("config/config.toml"));
    }
    let _ = std::fs::remove_dir_all(&base);
}
