// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The spam filter's jobs, run apart by the real program (docs/mcp.md, "The
//! spam filter's tools"): `sioul mcp` served on standard input as an MCP
//! client serves it, `spam_train` started and followed with `spam_job` to
//! its end, in a process of its own; `spam_fetch` with no account that
//! fetches mail ending on what it could not do; `sioul spam job` listing
//! both. A home made in the system's temporary folder, its XDG folders and
//! HOME there, a corpus of invented mail on reserved domains (RFC 2606):
//! the person's own files are never read, no server is reached, no keyring opened.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

const FOLDERS: [(&str, &str); 5] = [("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"), ("XDG_STATE_HOME", "state"), ("XDG_CACHE_HOME", "cache"), ("HOME", "home")];

/// The home: an account that keeps mail here but fetches none (no server), and a corpus of invented mail.
fn home() -> PathBuf {
    let root = std::env::temp_dir().join(format!("sioul-spam-jobs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (_, folder) in FOLDERS {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    let config = root.join("config/sioul/config.toml");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    let maildir = root.join("mail/home");
    for sub in ["cur", "new", "tmp"] {
        std::fs::create_dir_all(maildir.join(sub)).unwrap();
    }
    // AI agents on (docs/features.md): off, `sioul mcp` answers every call with one sentence.
    let text = format!("language = \"en\"\n\n[features]\nai = true\n\n[[account]]\nid = \"home\"\nkind = \"imap\"\naddress = \"owner@example.org\"\nmaildir = \"{}\"\n", maildir.display().to_string().replace('\\', "\\\\"));
    std::fs::write(&config, text).unwrap();
    let dirs = sioul_learn::Dirs { data: root.join("data/sioul/spam"), state: root.join("state/sioul/spam"), cache: root.join("cache/sioul/spam") };
    let mail = sioul_learn::synthetic::mailbox(9, 300, 200);
    let records: Vec<_> = mail.iter().enumerate().map(|(i, m)| sioul_learn::synthetic::record_of(m, 1, i as u32 + 1)).collect();
    sioul_learn::corpus::store(&dirs, &records).unwrap();
    root
}

/// The program, in the home.
fn sioul(root: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sioul"));
    command.arg("--config").arg(root.join("config/sioul/config.toml")).args(["--language", "en"]);
    for (variable, folder) in FOLDERS {
        command.env(variable, root.join(folder));
    }
    command.env_remove("SIOUL_TEST_STORE_KEY");
    command
}

/// The profile's four folders in a home, as the program finds them.
#[cfg(unix)]
fn profile(root: &Path) -> sioul_core::sealed::Folders {
    sioul_core::sealed::Folders { config: root.join("config/sioul"), data: root.join("data/sioul"), state: root.join("state/sioul"), cache: root.join("cache/sioul") }
}

/// `sioul mcp`, served line by line.
struct Served {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    id: u64,
}

impl Served {
    fn start(root: &Path) -> Served {
        Served::spawn(sioul(root))
    }

    /// The server of a sealed home: the store's fixed test key, no session bus (no keyring reached).
    #[cfg(unix)]
    fn start_sealed(root: &Path) -> Served {
        let mut command = sioul(root);
        command.env("SIOUL_TEST_STORE_KEY", "1").env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={}", root.join("no-bus").display())).env_remove("XDG_RUNTIME_DIR");
        Served::spawn(command)
    }

    fn spawn(mut command: Command) -> Served {
        let mut child = command.arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        Served { child, stdin, stdout, id: 0 }
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        writeln!(self.stdin, "{}", json!({ "jsonrpc": "2.0", "id": self.id, "method": method, "params": params })).unwrap();
        self.stdin.flush().unwrap();
        let mut line = String::new();
        self.stdout.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line}"))
    }

    fn call(&mut self, tool: &str, arguments: Value) -> Value {
        self.ask("tools/call", json!({ "name": tool, "arguments": arguments }))["result"].clone()
    }

    /// A job followed until it ends: its last answer.
    fn until_ended(&mut self, id: &str) -> Value {
        let deadline = Instant::now() + Duration::from_secs(300);
        loop {
            let job = self.call("spam_job", json!({ "id": id }));
            let state = job["structuredContent"]["state"].as_str().unwrap_or_default().to_string();
            if !["starting", "running"].contains(&state.as_str()) {
                return job;
            }
            assert!(Instant::now() < deadline, "still {state}: {job}");
            std::thread::sleep(Duration::from_millis(250));
        }
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn text(result: &Value) -> String {
    result["content"][0]["text"].as_str().unwrap_or_default().to_string()
}

#[test]
fn jobs_run_apart_and_say_their_end() {
    let root = home();
    let mut served = Served::start(&root);
    served.ask("initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "jobs", "version": "1" } }));
    // A trial training, started apart: answered at once, with its id.
    let started = served.call("spam_train", json!({ "no_fetch": true, "dim": 8, "epochs": 2, "bucket": 2000, "threads": 2, "errors": 3 }));
    assert_eq!(started["isError"], false, "{started}");
    let id = started["structuredContent"]["id"].as_str().unwrap().to_string();
    assert!(text(&started).starts_with("Started apart") && id.contains("-train-"), "{started}");
    let args: Vec<&str> = started["structuredContent"]["args"].as_array().unwrap().iter().map(|a| a.as_str().unwrap()).collect();
    assert!(args.contains(&"--no-replace") && args.contains(&"--no-fetch") && args.windows(2).any(|w| w == ["--dim", "8"]), "{args:?}");
    // Followed to its end, in its own process.
    let job = served.until_ended(&id);
    let content = &job["structuredContent"];
    assert_eq!(content["state"], "done", "{job}");
    assert!(content["pid"].as_u64().is_some_and(|pid| pid != u64::from(served.child.id())), "{job}");
    let result = &content["result"];
    assert_eq!((result["trial"].clone(), result["summary"]["replaced"].clone(), result["summary"]["model"]["dim"].clone()), (json!(true), json!(false), json!(8)), "{result}");
    assert!(result["errors"]["ham_called_spam"].as_array().is_some_and(|e| e.len() <= 3) && result["grid"].as_array().is_some_and(|g| g.len() == 10), "{result}");
    assert!(text(&job).contains("A trial:"), "{}", text(&job));
    assert!(!root.join("data/sioul/spam/table.bin").exists() && !root.join("state/sioul/spam/trained.toml").exists(), "a trial writes no table");
    let folder = root.join("state/sioul/spam/jobs");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(folder.join(format!("{id}.json"))).unwrap().permissions().mode() & 0o777, 0o600);
    }
    // A download with no account that fetches mail: started, then failed, said.
    let fetch = served.call("spam_fetch", json!({}));
    assert_eq!(fetch["isError"], false, "{fetch}");
    let fetch_id = fetch["structuredContent"]["id"].as_str().unwrap().to_string();
    let ended = served.until_ended(&fetch_id);
    assert_eq!(ended["structuredContent"]["state"], "failed", "{ended}");
    assert!(ended["structuredContent"]["error"].as_str().unwrap().contains("Nothing to fetch"), "{ended}");
    // Both kept, the newest first, from the command line too.
    let listed = sioul(&root).args(["spam", "job", "--json"]).output().unwrap();
    let listed: Value = serde_json::from_slice(&listed.stdout).unwrap();
    let ids: Vec<&str> = listed["jobs"].as_array().unwrap().iter().map(|j| j["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), 2, "{listed}");
    assert!(ids.contains(&id.as_str()) && ids.contains(&fetch_id.as_str()), "{listed}");
    drop(served);
    let _ = std::fs::remove_dir_all(&root);
}

/// A sealed profile (review of 4 December 2026, M8): the training reads its
/// corpus and writes its model and table through the store's door, nothing
/// of it in clear; a job's log and file are sealed too, and a job's error
/// still reaches `spam_job`.
#[cfg(unix)]
#[test]
fn jobs_in_a_sealed_profile_write_through_the_door() {
    use sioul_core::sealed::{LogicalPath, Options, RootKey, Store};
    let root = std::env::temp_dir().join(format!("sioul-spam-jobs-sealed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (_, folder) in FOLDERS {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    let config = root.join("config/sioul/config.toml");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    let maildir = root.join("mail/home");
    for sub in ["cur", "new", "tmp"] {
        std::fs::create_dir_all(maildir.join(sub)).unwrap();
    }
    std::fs::write(&config, format!("language = \"en\"\n\n[[account]]\nid = \"home\"\nkind = \"imap\"\naddress = \"owner@example.org\"\nmaildir = \"{}\"\n", maildir.display())).unwrap();
    // The store made, the configuration moved into it, the corpus written through the door.
    let store = std::sync::Arc::new(Store::create(&profile(&root), &RootKey::test(), Options::default()).unwrap());
    store.write(&LogicalPath::new("config/config.toml").unwrap(), &std::fs::read(&config).unwrap(), Default::default()).unwrap();
    std::fs::remove_file(&config).unwrap();
    {
        let _mounted = sioul_core::sealed::files::mount(store.clone());
        let dirs = sioul_learn::Dirs { data: root.join("data/sioul/spam"), state: root.join("state/sioul/spam"), cache: root.join("cache/sioul/spam") };
        let mail = sioul_learn::synthetic::mailbox(9, 300, 200);
        let records: Vec<_> = mail.iter().enumerate().map(|(i, m)| sioul_learn::synthetic::record_of(m, 1, i as u32 + 1)).collect();
        sioul_learn::corpus::store(&dirs, &records).unwrap();
    }
    drop(store);
    assert!(!root.join("data/sioul/spam").exists(), "the corpus is sealed");

    let mut served = Served::start_sealed(&root);
    served.ask("initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "jobs", "version": "1" } }));
    // A training that replaces the table: the model and the table written, sealed.
    let started = served.call("spam_train", json!({ "no_fetch": true, "replace": true, "dim": 8, "epochs": 2, "bucket": 2000, "threads": 2, "errors": 3 }));
    assert_eq!(started["isError"], false, "{started}");
    let id = started["structuredContent"]["id"].as_str().unwrap().to_string();
    let job = served.until_ended(&id);
    assert_eq!(job["structuredContent"]["state"], "done", "{job}");
    assert_eq!(job["structuredContent"]["result"]["summary"]["replaced"], true, "{job}");
    // A download with nothing to fetch: failed, its error said and logged.
    let fetch = served.call("spam_fetch", json!({}));
    let fetch_id = fetch["structuredContent"]["id"].as_str().unwrap().to_string();
    let ended = served.until_ended(&fetch_id);
    assert_eq!(ended["structuredContent"]["state"], "failed", "{ended}");
    assert!(ended["structuredContent"]["error"].as_str().unwrap().contains("Nothing to fetch"), "{ended}");
    drop(served);

    // Nothing of the training or the jobs in clear: only the jobs' lock files, empty, by rule.
    let mut plain = Vec::new();
    for top in ["data/sioul", "state/sioul", "config/sioul"] {
        let mut stack = vec![root.join(top)];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).into_iter().flatten().filter_map(Result::ok) {
                let path = entry.path();
                let name = path.file_name().unwrap().to_string_lossy().to_string();
                if path.components().any(|c| c.as_os_str() == "sealed") || name == "store.toml" || name.ends_with(".lock") || name.ends_with(".pid") {
                    continue;
                }
                if path.is_dir() { stack.push(path) } else { plain.push(path) }
            }
        }
    }
    assert!(plain.is_empty(), "files in clear beside the store: {plain:?}");
    let store = Store::open(&profile(&root), &RootKey::test(), Options::default()).unwrap();
    let sealed = |p: &str| store.read(&LogicalPath::new(p).unwrap()).unwrap().map(|o| o.bytes);
    assert!(sealed("data/spam/language.bin").is_some_and(|b| b.len() > 100), "the model, sealed");
    assert!(sealed("data/spam/table.bin").is_some_and(|b| !b.is_empty()), "the table, sealed");
    assert!(sealed(&format!("state/spam/jobs/{id}.json")).is_some(), "the job's file, sealed");
    let log = sealed(&format!("state/spam/jobs/{fetch_id}.log")).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default();
    assert!(log.contains("Nothing to fetch"), "the job's log, sealed: {log:?}");
    assert!(!root.join("cache/sioul/spam").read_dir().is_ok_and(|mut d| d.any(|e| e.is_ok_and(|e| e.file_name().to_string_lossy().starts_with("language-")))), "no model left in the cache");
    drop(store);
    let _ = std::fs::remove_dir_all(&root);
}
