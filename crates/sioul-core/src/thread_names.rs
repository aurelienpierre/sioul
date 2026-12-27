// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Every thread Sioul starts carries a name, so that the system's list of a
//! process's threads (`top -H`, `/proc/<pid>/task/*/comm`, which keeps 15
//! bytes of a name; the Task Manager's details on Windows) and the store's
//! counts (`SIOUL_STORE_COUNTS`: the folders whose reads took longest, "by"
//! the thread that read them) say whose each is. A thread started without a
//! name shows as the program's own name, and the counts said "unnamed" for
//! the reader of mail folders and calendars at rest (issue #5, 11 December
//! 2026). The test of this module refuses a thread started without one
//! anywhere in Sioul's crates, outside their tests.

/// What a thread is given by the thread that starts it: the time zone's
/// keeper (`zone::install`), so that it reads the zone shown without reading
/// a file, and the store's counts (`sealed::Counts`), so that its calls are
/// counted where the program counts them. Nothing process-wide.
struct Carried {
    zone: Option<crate::zone::Zone>,
    counts: Option<crate::sealed::Counts>,
}

impl Carried {
    fn here() -> Carried {
        Carried { zone: crate::zone::here(), counts: crate::sealed::Counts::here() }
    }

    fn install(self) {
        crate::zone::install(self.zone);
        crate::sealed::Counts::install(self.counts);
    }
}

/// A thread named `name` doing `work`; as `std::thread::spawn`, it panics
/// when the system refuses a thread. Name it for what it does or the module
/// that starts it ("health-tick", "share-worker", "dav"). It is given what
/// the thread that starts it carries (`Carried`: the time zone's keeper, the
/// store's counts).
pub fn spawn_named<T: Send + 'static>(name: &str, work: impl FnOnce() -> T + Send + 'static) -> std::thread::JoinHandle<T> {
    try_spawn_named(name, work).expect("failed to spawn thread")
}

/// `spawn_named`, the system's refusal of a thread given back instead of a
/// panic: for a worker started again at the next ask when it could not be.
pub fn try_spawn_named<T: Send + 'static>(name: &str, work: impl FnOnce() -> T + Send + 'static) -> std::io::Result<std::thread::JoinHandle<T>> {
    let carried = Carried::here();
    std::thread::Builder::new().name(name.to_string()).spawn(move || {
        carried.install();
        work()
    })
}

/// A thread of `scope` named `name` doing `work`: `spawn_named` for
/// `std::thread::scope`'s threads, which may borrow from the caller.
pub fn spawn_scoped<'scope, 'env, T: Send + 'scope>(scope: &'scope std::thread::Scope<'scope, 'env>, name: &str, work: impl FnOnce() -> T + Send + 'scope) -> std::thread::ScopedJoinHandle<'scope, T> {
    let carried = Carried::here();
    std::thread::Builder::new()
        .name(name.to_string())
        .spawn_scoped(scope, move || {
            carried.install();
            work()
        })
        .expect("failed to spawn thread")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A source file's code before its tests' module (`#[cfg(test)]`,
    /// other attributes, then `mod … {` at the line's start): what runs in
    /// Sioul's programs. Files of tests alone (`tests.rs`, `*_tests.rs`) have none.
    fn before_tests(text: &str) -> &str {
        let lines: Vec<&str> = text.split_inclusive('\n').collect();
        let mut offset = 0;
        for (i, line) in lines.iter().enumerate() {
            if line.trim_end() == "#[cfg(test)]" {
                let next = lines[i + 1..].iter().find(|l| !l.starts_with("#[") && !l.trim().is_empty());
                if next.is_some_and(|l| l.starts_with("mod ") && l.trim_end().ends_with('{')) {
                    return &text[..offset];
                }
            }
            offset += line.len();
        }
        text
    }

    /// Where a code, its comments left out, starts a thread without a
    /// name or without what its starter carries (`Carried`): a
    /// `thread::spawn`, a scope's own `spawn` (`s.spawn`, `scope.spawn`),
    /// or a `thread::Builder`, named or not (`try_spawn_named` names it and
    /// carries). Each by its line.
    fn unnamed(code: &str) -> Vec<usize> {
        let lines: Vec<&str> = code.lines().map(|line| if line.trim_start().starts_with("//") { "" } else { line }).collect();
        let mut found = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            let scoped = line.match_indices(".spawn(").any(|(at, _)| {
                let before = &line[..at];
                let starts = before.rfind(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(0, |p| p + 1);
                matches!(&before[starts..], "s" | "scope")
            });
            if line.contains("thread::spawn(") || scoped {
                found.push(i + 1);
            }
        }
        let joined = lines.join("\n");
        for (at, _) in joined.match_indices("thread::Builder::new()") {
            found.push(joined[..at].matches('\n').count() + 1);
        }
        found.sort_unstable();
        found
    }

    /// The rule itself: each way of starting a thread without a name, or
    /// without what its starter carries, is found; `spawn_named` and
    /// `try_spawn_named`, a process started and another type's `spawn` are
    /// not, nor anything in a comment or in the tests' module.
    #[test]
    fn a_thread_without_a_name_is_found() {
        let code = "fn a() {\n    std::thread::spawn(move || 1);\n    std::thread::scope(|s| { s.spawn(|| 2); });\n    std::thread::scope(|scope| scope.spawn(run));\n    std::thread::Builder::new().stack_size(1).spawn(f);\n    std::thread::Builder::new()\n        .name(\"c\".into())\n        .spawn(f);\n}\n";
        assert_eq!(unnamed(code), [2, 3, 4, 5, 6], "a named Builder carries neither the zone's keeper nor the counts");
        let fine = "fn b() {\n    // std::thread::spawn(move || 1) was here\n    spawn_named(\"b\", move || 1);\n    let _ = try_spawn_named(\"c\", f);\n    std::process::Command::new(\"x\").spawn();\n    tasks.spawn(job);\n}\n";
        assert_eq!(unnamed(fine), Vec::<usize>::new());
        let with_tests = "fn c() {}\n\n#[cfg(test)]\n#[allow(unused)]\nmod tests {\n    fn t() { std::thread::spawn(|| ()); }\n}\n";
        assert_eq!(before_tests(with_tests), "fn c() {}\n\n");
        let declared = "#[cfg(test)]\nmod tests;\nfn d() {}\n";
        assert_eq!(before_tests(declared), declared, "a tests' module in a file of its own cuts nothing");
    }

    /// A thread named so says its name to the system and to the store's counts.
    #[test]
    fn a_thread_says_its_name() {
        let name = spawn_named("health-tick", || std::thread::current().name().map(str::to_string)).join().unwrap();
        assert_eq!(name.as_deref(), Some("health-tick"));
        let names: Vec<Option<String>> = std::thread::scope(|scope| {
            let others: Vec<_> = (0..2).map(|_| spawn_scoped(scope, "pool minute", || std::thread::current().name().map(str::to_string))).collect();
            others.into_iter().map(|other| other.join().unwrap()).collect()
        });
        assert_eq!(names, [Some("pool minute".to_string()), Some("pool minute".to_string())]);
    }

    /// No thread of Sioul's programs starts without a name, in any crate:
    /// each is named for what it does or the module that starts it.
    #[test]
    fn every_thread_sioul_starts_is_named() {
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the crates' folder").to_path_buf();
        let mut files = Vec::new();
        let mut folders: Vec<std::path::PathBuf> = std::fs::read_dir(&crates).expect("the crates").filter_map(Result::ok).map(|entry| entry.path().join("src")).filter(|src| src.is_dir()).collect();
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).expect("a source folder").filter_map(Result::ok) {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    files.push(path);
                }
            }
        }
        assert!(files.len() > 100, "the crates' sources read: {} files", files.len());
        let mut offenders = Vec::new();
        for file in files {
            let name = file.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            // This module's own Builders are those that name and carry.
            if name == "tests.rs" || name.ends_with("_tests.rs") || file.ends_with("sioul-core/src/thread_names.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&file).expect("a source file");
            for line in unnamed(before_tests(&text)) {
                offenders.push(format!("{}:{line}", file.strip_prefix(&crates).unwrap_or(&file).display()));
            }
        }
        assert!(offenders.is_empty(), "threads started without a name or without what their starter carries (sioul_core::thread_names::spawn_named, try_spawn_named or spawn_scoped; crate::spawn_named in the window):\n{}", offenders.join("\n"));
    }
}
