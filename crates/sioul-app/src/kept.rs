// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Java's own files on a phone (docs/android.md, "Java's files"), reached
//! from Rust: what the phone's Java reads or writes where Rust is not loaded
//! or must not be waited for (the home screen's card, the call screening
//! during a ringing call, the texts' results as Android hands them). Java
//! keeps them out of Sioul's four folders, in the app's device-protected
//! storage, each sealed with a key Android's KeyStore keeps
//! (android/…/Kept.java), but the call screening's table, which stays in
//! clear there (decision B49). Rust writes them, and reads what Java wrote,
//! through Java (`steps::java`, verb "kept"), by their names: "home-card.json",
//! "calls/held.jsonl", "texts/results.jsonl".
//!
//! On a computer (and in the tests) the same names are files of the state
//! folder, read and written through the door as before, at the places the
//! phone used before this version: nothing changes there.

use std::time::SystemTime;

/// The call screening's names (Calls.java's folder): `calls/<name>`.
pub(crate) fn calls(name: &str) -> String {
    format!("calls/{name}")
}

/// The texts' results (TextSend.java): "texts/results.jsonl".
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) const RESULTS: &str = "texts/results.jsonl";

#[cfg(not(target_os = "android"))]
fn path(name: &str) -> std::path::PathBuf {
    sioul_core::config::state_dir().join(name)
}

#[cfg(target_os = "android")]
fn ask(verb: &str, name: &str, more: serde_json::Value) -> serde_json::Value {
    let mut asked = serde_json::json!({ "verb": verb, "name": name });
    if let (Some(asked), serde_json::Value::Object(more)) = (asked.as_object_mut(), more) {
        asked.extend(more);
    }
    crate::steps::java("kept", &asked.to_string())
}

/// A file's text; none when there is none, or it does not open.
pub(crate) fn read(name: &str) -> Option<String> {
    #[cfg(target_os = "android")]
    {
        ask("read", name, serde_json::Value::Null)["text"].as_str().map(str::to_string)
    }
    #[cfg(not(target_os = "android"))]
    {
        crate::files::read_to_string(path(name)).ok()
    }
}

/// A file's text, for who writes it again whole: none when there is none, an error when it is
/// there and does not open (its key gone, the disk failing).
pub(crate) fn read_checked(name: &str) -> Result<Option<String>, String> {
    #[cfg(target_os = "android")]
    {
        let answer = ask("read", name, serde_json::Value::Null);
        if let Some(text) = answer["text"].as_str() {
            return Ok(Some(text.to_string()));
        }
        let stamp = ask("stamp", name, serde_json::Value::Null);
        if answer.is_object() && stamp.is_object() && stamp["at"].is_null() { Ok(None) } else { Err(format!("{name}: not read by Java")) }
    }
    #[cfg(not(target_os = "android"))]
    {
        match crate::files::read_to_string(path(name)) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{name}: {e}")),
        }
    }
}

/// A file that does not open put aside, as it is, under its name and ".unread": the last one so.
pub(crate) fn set_aside(name: &str) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        match ask("aside", name, serde_json::Value::Null)["ok"].as_bool() {
            Some(true) => Ok(()),
            _ => Err(format!("{name}: not put aside by Java")),
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        crate::files::rename(path(name), path(&format!("{name}.unread"))).map_err(|e| format!("{name}: {e}"))
    }
}

/// A file written whole (sealed by Java on a phone): beside, then in place.
pub(crate) fn write(name: &str, text: &str) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        match ask("write", name, serde_json::json!({ "text": text }))["ok"].as_bool() {
            Some(true) => Ok(()),
            _ => Err(format!("{name}: not kept by Java")),
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let path = path(name);
        let file = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        crate::files::write_whole(&path, &path.with_file_name(format!(".{file}.{}.new", std::process::id())), text).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// A file gone (none there counts).
pub(crate) fn remove(name: &str) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        match ask("remove", name, serde_json::Value::Null)["ok"].as_bool() {
            Some(true) => Ok(()),
            _ => Err(format!("{name}: not removed by Java")),
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        match crate::files::remove_file(path(name)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        }
    }
}

/// When a file last changed, and its size on the disk: what tells a change
/// without reading it. None when there is none.
pub(crate) fn stamp(name: &str) -> Option<(u64, SystemTime)> {
    #[cfg(target_os = "android")]
    {
        let answer = ask("stamp", name, serde_json::Value::Null);
        let at = answer["at"].as_u64()?;
        Some((answer["size"].as_u64().unwrap_or(0), SystemTime::UNIX_EPOCH + std::time::Duration::from_millis(at)))
    }
    #[cfg(not(target_os = "android"))]
    {
        let meta = crate::files::metadata(path(name)).ok()?;
        Some((meta.len(), meta.modified().ok()?))
    }
}

/// Whether there is such a file.
pub(crate) fn exists(name: &str) -> bool {
    stamp(name).is_some()
}

/// A file of lines (a journal Java appends to): every line that opens, and
/// how many lines it held then (`keep`'s `seen`).
pub(crate) fn lines(name: &str) -> (Vec<String>, usize) {
    #[cfg(target_os = "android")]
    {
        let answer = ask("lines", name, serde_json::Value::Null);
        let lines: Vec<String> = answer["lines"].as_array().map(|a| a.iter().filter_map(|l| l.as_str().map(str::to_string)).collect()).unwrap_or_default();
        (lines, answer["seen"].as_u64().unwrap_or(0) as usize)
    }
    #[cfg(not(target_os = "android"))]
    {
        let text = crate::files::read_to_string(path(name)).unwrap_or_default();
        let seen = text.matches('\n').count();
        (text.lines().filter(|l| !l.trim().is_empty()).map(str::to_string).collect(), seen)
    }
}

/// A file of lines replaced by `kept`, then the lines Java added after the
/// `seen` the reader read (`lines`): never one lost.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn keep(name: &str, seen: usize, kept: &[String]) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        match ask("keep", name, serde_json::json!({ "seen": seen, "lines": kept }))["ok"].as_bool() {
            Some(true) => Ok(()),
            _ => Err(format!("{name}: not kept by Java")),
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let path = path(name);
        let now = crate::files::read_to_string(&path).unwrap_or_default();
        let after: Vec<&str> = now.split_inclusive('\n').filter(|l| l.ends_with('\n')).skip(seen).collect();
        let mut text: String = kept.iter().map(|l| format!("{l}\n")).collect();
        text.extend(after);
        let file = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        crate::files::write_whole(&path, &path.with_file_name(format!(".{file}.{}.new", std::process::id())), text).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_journal_kept_never_loses_a_line_added_meanwhile() {
        // Writes Sioul's files where it reads them: never the person's own.
        sioul_core::config::stand_ins_only();
        let name = "texts/kept-test.jsonl";
        let _ = remove(name);
        crate::files::create_dir_all(sioul_core::config::state_dir().join("texts")).unwrap();
        crate::files::write(sioul_core::config::state_dir().join(name), "a\nb\n").unwrap();
        let (lines, seen) = lines(name);
        assert_eq!((lines.clone(), seen), (vec!["a".to_string(), "b".to_string()], 2));
        // Java appends meanwhile.
        crate::files::write(sioul_core::config::state_dir().join(name), "a\nb\nc\n").unwrap();
        keep(name, seen, &["b".to_string()]).unwrap();
        assert_eq!(super::lines(name).0, vec!["b".to_string(), "c".to_string()]);
        write("kept-test.json", "{}").unwrap();
        assert_eq!(read("kept-test.json").as_deref(), Some("{}"));
        assert!(exists("kept-test.json"));
        remove("kept-test.json").unwrap();
        assert!(!exists("kept-test.json") && read("kept-test.json").is_none());
        remove(name).unwrap();
    }
}
