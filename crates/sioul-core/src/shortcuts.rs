// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The keys of the window's commands as the person set them (`[keys]` of the
//! configuration, docs/qt-quick.md): one line for each command changed, by
//! its name in Commands.qml, `refresh = "F7"`; `"none"` for a command left
//! without a key. A command not named here has its usual key. It travels with
//! the settings, one entry per command.
//!
//! What a key may be is checked here as it is written, and again as it is
//! read: a line this Sioul does not read is passed over, and the command has
//! its usual key.

use crate::config::{Config, SettingValue};
use std::collections::BTreeMap;
use std::path::Path;

/// A command left without a key.
pub const NONE: &str = "none";

/// A key as Qt writes it ("Ctrl+Shift+K", "F7"), its modifiers in one order,
/// or None when no command of the window may have it: a key that types, or
/// that the fields and the lists need alone.
pub fn checked(text: &str) -> Option<String> {
    let mut parts: Vec<&str> = text.trim().split('+').collect();
    let key = parts.pop()?;
    let order = ["Ctrl", "Alt", "Shift", "Meta"];
    if parts.iter().any(|part| !order.contains(part)) || order.iter().any(|m| parts.iter().filter(|part| *part == m).count() > 1) {
        return None;
    }
    let held = |modifier: &str| parts.contains(&modifier);
    let function = key.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (1..=24).contains(&n) && key == format!("F{n}"));
    let typed = key.len() == 1 && key.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
    let fits = match key {
        _ if function => true,
        "Pause" => true,
        "PgUp" | "PgDown" | "Tab" => held("Ctrl"),
        "Home" | "End" | "Insert" => held("Ctrl") && held("Alt"),
        _ => typed && (held("Ctrl") || held("Alt") || held("Meta")),
    };
    fits.then(|| order.iter().copied().filter(|m| held(m)).chain([key]).collect::<Vec<_>>().join("+"))
}

/// Whether `id` can name a command: small letters, digits and dashes.
fn names_a_command(id: &str) -> bool {
    !id.is_empty() && id.len() <= 40 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// The commands whose key was changed, each with its key or `NONE`.
pub fn changed(config: &Config) -> BTreeMap<String, String> {
    config
        .keys
        .iter()
        .filter(|(id, _)| names_a_command(id))
        .filter_map(|(id, key)| {
            let key = key.as_str()?;
            Some((id.clone(), if key == NONE { NONE.to_string() } else { checked(key)? }))
        })
        .collect()
}

/// Writes the key of one command (`keys.<id>`): "" gives back its usual one.
pub fn set(config_path: &Path, setting: &str, value: &SettingValue) -> Result<(), String> {
    let id = setting.strip_prefix("keys.").filter(|id| names_a_command(id)).ok_or_else(|| format!("{setting}: no command has this name"))?;
    let SettingValue::Text(text) = value else { return Err(format!("{setting}: a key expected, as \"Ctrl+K\"")) };
    let key = match text.trim() {
        "" => String::new(),
        NONE => NONE.to_string(),
        text => checked(text).ok_or_else(|| format!("{text}: this key cannot be given to a command"))?,
    };
    crate::config::set_value(config_path, &format!("keys.{id}"), &SettingValue::Text(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_that_types_is_no_command_s() {
        for (text, read) in [("Ctrl+K", Some("Ctrl+K")), ("Shift+Ctrl+K", Some("Ctrl+Shift+K")), (" F7 ", Some("F7")), ("Shift+F6", Some("Shift+F6")), ("F24", Some("F24")), ("Alt+3", Some("Alt+3")), ("Ctrl+Tab", Some("Ctrl+Tab")), ("Ctrl+PgUp", Some("Ctrl+PgUp")), ("Pause", Some("Pause"))] {
            assert_eq!(checked(text).as_deref(), read, "{text}");
        }
        for text in ["", "K", "k", "Ctrl+k", "Shift+K", "7", "F0", "F25", "F07", "Tab", "Shift+Tab", "Alt+Tab", "Return", "Ctrl+Return", "Space", "Escape", "Ctrl+Escape", "Up", "Alt+Up", "Delete", "PgUp", "Ctrl", "Ctrl+", "Ctrl+Ctrl+K", "Hyper+K", "Ctrl+É", "Ctrl+K, Ctrl+K"] {
            assert_eq!(checked(text), None, "{text}");
        }
    }

    /// Written, read, left without a key, given back; what does not read is
    /// passed over and hides nothing.
    #[test]
    fn a_command_s_key_is_changed_and_given_back() {
        let dir = std::env::temp_dir().join(format!("sioul-shortcuts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "theme = \"dark\"\n").unwrap();
        let read = || toml::from_str::<Config>(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let text = |t: &str| SettingValue::Text(t.to_string());
        let set = |key: &str, value: &SettingValue| crate::settings::apply(&path, &read(), key, value);
        set("keys.refresh", &text("Shift+Ctrl+F7")).unwrap();
        set("keys.region-next", &text(NONE)).unwrap();
        assert_eq!(changed(&read()), BTreeMap::from([("refresh".to_string(), "Ctrl+Shift+F7".to_string()), ("region-next".to_string(), NONE.to_string())]));
        assert!(set("keys.refresh", &text("R")).is_err() && set("keys.", &text("F7")).is_err() && set("keys.a.b", &text("F7")).is_err() && set("keys.refresh", &SettingValue::Bool(true)).is_err());
        set("keys.refresh", &text("")).unwrap();
        assert_eq!(changed(&read()).keys().collect::<Vec<_>>(), ["region-next"]);
        assert_eq!(read().theme.as_deref(), Some("dark"));
        std::fs::write(&path, "theme = \"dark\"\n[keys]\nrefresh = 5\nnames = \"Q\"\nnew = \"F7\"\nlater = [\"F8\"]\n").unwrap();
        assert_eq!(changed(&read()), BTreeMap::from([("new".to_string(), "F7".to_string())]));
        std::fs::write(&path, "keys = \"mine\"\ntheme = \"dark\"\n").unwrap();
        assert!(changed(&read()).is_empty() && read().theme.is_some(), "the configuration still loads");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
