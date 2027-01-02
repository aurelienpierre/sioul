// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! No line of Sioul's in the system's own log names a person, an account, a
//! file or a thing of theirs (docs/crash-log.md, "The system's own log"):
//! every line of the window, of the sharing and of the phone's Java read from
//! the sources, and the clearing on made-up strings.

use crate::source_scan::lines_of;
use std::path::{Path, PathBuf};

/// Values a line may not write, as Rust hands them.
const VALUES: &[&str] = &[
    "account.id", "account_id", ".display()", ".name", ".title", ".subject", ".summary", ".address", ".email", ".login", ".username", ".host", ".url", ".package", ".number", ".body", ".to_string_lossy()", ".sent()",
];
/// The same named inside the words.
const NAMED: &[&str] = &[
    "account", "path", "file", "folder", "name", "title", "subject", "summary", "address", "email", "login", "user", "host", "url", "package", "number", "place", "label", "person", "contact", "collection", "calendar", "key", "uid", "view", "text", "body",
];
/// The ways to the error output that go around `eprintln!`: in `logline`, and
/// the window's first line on Windows (its version, the time, its process).
const AROUND: &[&str] = &["std::eprintln!(", "std::eprint!(", "eprint!(", "dbg!(", "io::stderr()"];
/// What a line of Java may not hand to Log: an error itself or its words, a dose's or an event's key, an answer of Rust's.
const JAVA: &[&str] = &[", e)", ", error)", "+ e)", "+ e +", "+ error", "getMessage", "+ key", "+ answer", "+ title", "+ name)", "+ sound", "+ number", "+ address", "+ text"];

fn sources(folder: &Path, ending: &str, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, ending, found);
        } else if path.to_string_lossy().ends_with(ending) {
            found.push(path);
        }
    }
}

/// What stands between the parenthesis open at `at` and the one that closes
/// it, words in quotes passed over.
fn inside(code: &str, at: usize) -> &str {
    let (mut depth, mut quoted, mut escaped) = (0usize, false, false);
    for (i, c) in code[at..].char_indices() {
        if escaped {
            escaped = false;
        } else if quoted {
            match c {
                '\\' => escaped = true,
                '"' => quoted = false,
                _ => {}
            }
        } else {
            match c {
                '"' => quoted = true,
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return &code[at + 1..at + i];
                    }
                }
                _ => {}
            }
        }
    }
    &code[at..]
}

/// `text` with what is handed to `logline::file(` taken out: said by its place alone.
fn without_files(text: &str) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(at) = rest.find("logline::file(") {
        let open = at + "logline::file".len();
        out.push_str(&rest[..at]);
        rest = &rest[open + inside(rest, open).len() + 2..];
    }
    out + rest
}

/// What the `eprintln!` of a Rust source name that they should not, each with its words.
fn rust_leaks(text: &str) -> Vec<String> {
    let code = lines_of(text).into_iter().map(|(_, _, line)| line).collect::<Vec<_>>().join("\n");
    let mut leaks = Vec::new();
    for (at, _) in code.match_indices("eprintln!(") {
        // Quoted by a test's own words, or the standard one (`AROUND`).
        if code[..at].ends_with(['"', ':']) {
            continue;
        }
        let said = without_files(inside(&code, at + "eprintln!".len()));
        let value = VALUES.iter().find(|v| said.match_indices(**v).any(|(i, _)| !said[i + v.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')));
        let named = NAMED.iter().find(|n| said.contains(&format!("{{{n}}}")) || said.contains(&format!("{{{n}:")));
        if let Some(what) = value.or(named) {
            leaks.push(format!("{what}: {}", said.split_whitespace().collect::<Vec<_>>().join(" ")));
        }
    }
    leaks
}

/// What the `Log` calls of a Java source hand that they should not.
fn java_leaks(text: &str) -> Vec<String> {
    let code: String = text.lines().filter(|l| !l.trim_start().starts_with(['*', '/'])).collect::<Vec<_>>().join("\n");
    let mut leaks = Vec::new();
    for (at, _) in code.match_indices("Log.") {
        let Some(open) = code[at..].find('(').filter(|n| *n <= 7) else { continue };
        let said = format!("{})", inside(&code, at + open));
        let bare = said.replace("Plain.of(e)", "").replace("Plain.of(error)", "").replace("Plain.kind(e)", "").replace("Plain.kind(error)", "");
        if let Some(what) = JAVA.iter().find(|w| bare.contains(**w)) {
            leaks.push(format!("{what}: {}", said.split_whitespace().collect::<Vec<_>>().join(" ")));
        }
    }
    leaks
}

#[test]
fn no_line_of_the_system_s_log_names_anything() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let (mut astray, mut read) = (Vec::new(), 0);
    for name in ["sioul-core", "sioul-sync", "sioul-learn", "sioul-app"] {
        let src = root.join("crates").join(name).join("src");
        let lib = std::fs::read_to_string(src.join("lib.rs")).unwrap();
        let (door, first) = (lib.find("macro_rules! eprintln {"), lib.find("\nmod ").into_iter().chain(lib.find("\npub mod ")).min());
        assert!(door.is_some() && door < first, "{name}: its `eprintln!` is `logline::said`, before its first module");
        let mut files = Vec::new();
        sources(&src, ".rs", &mut files);
        for path in files {
            let shown = path.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");
            // The tests' files and the measures run by hand.
            if shown.contains("tests") || shown.contains("bench") || shown == "logline.rs" {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            read += text.matches("eprintln!(").count();
            astray.extend(rust_leaks(&text).into_iter().map(|leak| format!("{name}/{shown}: {leak}")));
            for (_, function, line) in lines_of(&text) {
                let known = shown == "lib.rs" && name == "sioul-app" && (line.contains("Sioul {} started at {}") || line.contains("io::stderr().as_raw_handle()"));
                if !known && AROUND.iter().any(|way| line.contains(way)) {
                    astray.push(format!("{name}/{shown}: {function}: around `eprintln!`: {}", line.trim()));
                }
            }
        }
    }
    let mut files = Vec::new();
    sources(&root.join("android/package/src"), ".java", &mut files);
    for path in files {
        let text = std::fs::read_to_string(&path).unwrap();
        read += text.matches("Log.").count();
        astray.extend(java_leaks(&text).into_iter().map(|leak| format!("{}: {leak}", path.file_name().unwrap().to_string_lossy())));
    }
    // The phone's own C++: no words handed to Android's log but the error output's lines, cleared before they reach it.
    let main = std::fs::read_to_string(root.join("android/main.cpp")).unwrap();
    for (at, call) in main.match_indices("__android_log_print") {
        let said = inside(&main, at + call.len());
        if said.contains("%s") {
            astray.push(format!("main.cpp: %s: {}", said.split_whitespace().collect::<Vec<_>>().join(" ")));
        }
    }
    // JNI's own way to print an exception says its message, past `Plain.of`: its class alone is said (`threw`).
    if main.contains("ExceptionDescribe") {
        astray.push("main.cpp: ExceptionDescribe".to_string());
    }
    assert!(read > 600, "the sources read: {read} lines of the log");
    assert!(astray.is_empty(), "a line of the system's log says no name, address, account or file (docs/crash-log.md): \"an account\", `logline::file`, a count or a code; in Java, Plain.kind and Plain.of:\n{}", astray.join("\n"));
}

/// The reading itself, on made-up lines.
#[test]
fn a_line_that_names_something_is_found() {
    let rust = "fn a() {\n    eprintln!(\"steps: {}: {e:?}\", account.id);\n}\nfn b() {\n    eprintln!(\n        \"kept in {}\",\n        path.display()\n    );\n}\nfn c() {\n    eprintln!(\"the folder {name} (made)\");\n}\n\
                fn d() {\n    eprintln!(\"{} moved: {e}\", crate::logline::file(&item.name));\n    eprintln!(\"{} names in {} ms\", names.len(), names_of.name_count);\n}\n#[cfg(test)]\nmod tests {\n    fn e() {\n        eprintln!(\"{}\", account.id);\n    }\n}\n";
    let leaks = rust_leaks(rust);
    assert_eq!(leaks.len(), 3, "{leaks:?}");
    let java = "Log.e(TAG, \"Doses: no answer about \" + key, e);\nLog.w(TAG, \"not read: \" + e);\nLog.w(TAG, \"not read: \" + Plain.kind(e));\nLog.e(TAG, \"broke (\" + why + \")\", Plain.of(e));\n";
    assert_eq!(java_leaks(java).len(), 2, "{:?}", java_leaks(java));
}

/// A server's words, a file whose name holds spaces, an address, a link and a
/// number: none gets through, in one message of several lines.
#[test]
fn a_line_is_cleared_on_its_way_out() {
    let note = crate::config::data_dir().join("notes").join("Lettre à Jeanne Exemple.md");
    let said = super::logline::cleared(&format!(
        "an account: Server(\"550 jeanne.exemple@example.org unknown\")\nnot read: {}: denied\nGET https://dav.example.org/cal/jeanne/ failed, call 06 12 34 56 78 (jeanne.exemple@example.org)",
        note.display()
    ));
    for personal in ["jeanne", "Jeanne", "Exemple", "example.org", "Lettre", "12 34"] {
        assert!(!said.contains(personal), "{personal}: {said}");
    }
    assert_eq!(said.lines().count(), 3, "{said}");
    assert!(said.contains(": denied") && said.contains("failed, call <number>"), "{said}");
    assert!(!super::logline::file(&note).contains("Lettre"), "{}", super::logline::file(&note));
}
