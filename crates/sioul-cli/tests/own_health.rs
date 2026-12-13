// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The person's own health and AI agents, end to end through the real
//! program's MCP server (docs/mcp.md, "Health"; the owner's decision of 12
//! December 2026: "Stop hiding health-related topics to agents so
//! aggressively"). Open by default: a pharmacy errand Sioul made is listed
//! and read by its address, its time block comes in the agenda with a
//! prescription's end, the `health` tool answers, and the person's health
//! card is among the papers. Closed on the person's own page (`[me]
//! health_to_agents = false` in persons.toml): the errand is counted among
//! what was left out and refused by its address, its block and the
//! prescription's date stay out of the agenda, the health card is kept, and
//! `health` refuses, saying where it opens. A persons' store that does not
//! read keeps all of it closed the same way, the card included (review S2
//! of 13 December 2026).
//!
//! A program of its own: the switch lives in the persons' store, which every
//! test of one program would share. Its home is made in the system's
//! temporary folder, the XDG folders and HOME pointing there (this process's
//! and the server's): the person's own files are never read nor written.

#![cfg(unix)]

use jiff::Zoned;
use serde_json::{Value, json};
use sioul_core::tasks::{self, TaskEdit};
use sioul_core::vdir::{self, Kind};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

const FOLDERS: [(&str, &str); 5] = [("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"), ("XDG_STATE_HOME", "state"), ("XDG_CACHE_HOME", "cache"), ("HOME", "home")];

/// The home: a configuration opening things in no project, a task list
/// with a pharmacy errand Sioul made (its mark) and an ordinary task, an
/// agenda with the errand's time block tomorrow, a prescription ending in
/// five days and its medicine, a medicine taken every six hours, and the
/// person's own health card in the
/// papers' wallet. No persons' store: nothing said.
fn home() -> PathBuf {
    let root = std::env::temp_dir().join(format!("sioul-own-health-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (variable, folder) in FOLDERS {
        let dir = root.join(folder);
        sioul_core::config::mark_stand_in(&dir).unwrap();
        // SAFETY: this program's one test sets them once, first, before any
        // read of the environment; no other thread runs yet.
        unsafe { std::env::set_var(variable, &dir) };
    }
    std::fs::create_dir_all(root.join("config/sioul")).unwrap();
    let store = root.join("store");
    std::fs::create_dir_all(store.join("notes")).unwrap();
    std::fs::write(root.join("config/sioul/config.toml"), format!("language = \"en\"\ncase_store = {:?}\n\n[mcp]\noutside_projects = true\n", store.display().to_string())).unwrap();
    // The person's own health card: a paper with no holder is theirs.
    let mut wallet = sioul_core::papers::Wallet::load(&store).unwrap();
    wallet.put(sioul_core::papers::Paper { id: "my-card".into(), kind: sioul_core::papers::Kind::HealthCard, title: "Thornbury health card".into(), ..Default::default() });
    wallet.save().unwrap();
    let now = Zoned::now();
    let zone = jiff::tz::TimeZone::system();
    let list = vdir::create(Kind::Calendars, vdir::LOCAL, "Tasks", None, &["VTODO"]).unwrap();
    for (uid, edit) in [
        ("errand-velloxine", TaskEdit { title: "Pharmacy: Velloxine 20".into(), categories: vec!["health".into()], estimate: 30, errand: Some("refill".into()), ..TaskEdit::default() }),
        ("insurer", TaskEdit { title: "Write to the insurer".into(), estimate: 10, ..TaskEdit::default() }),
    ] {
        vdir::write_item(&list.dir.join(format!("{uid}.ics")), &tasks::new_task(&edit, uid, &zone, &now).unwrap()).unwrap();
    }
    let agenda = vdir::create(Kind::Calendars, vdir::LOCAL, "Agenda", None, &["VEVENT"]).unwrap();
    let tomorrow = now.date().tomorrow().unwrap();
    let edit = sioul_core::agenda::EventEdit { title: "Pharmacy: Velloxine 20".into(), start: format!("{tomorrow}T15:00"), end: format!("{tomorrow}T15:30"), ..Default::default() };
    let block = sioul_core::agenda::add_lines(&sioul_core::agenda::new_event(&edit, &zone).unwrap(), &[format!("{}:errand-velloxine", sioul_core::blocks::TASK)]).unwrap();
    let block: String = block.lines().map(|l| if l.starts_with("UID:") { "UID:errand-velloxine-block".to_string() } else { l.to_string() }).map(|l| l + "\r\n").collect();
    vdir::write_item(&agenda.dir.join("errand-velloxine-block.ics"), &block).unwrap();
    let ends = now.date().checked_add(jiff::Span::new().days(5)).unwrap();
    let health = format!("[[prescription]]\nid = \"rx-velloxine\"\ntitle = \"Velloxine 20\"\nprescriber = \"Dr Marrowfield\"\nuntil = {ends}\n\n[[medicine]]\nid = \"velloxine\"\nname = \"Velloxine\"\ndose = \"1 tablet\"\nprescription = \"rx-velloxine\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n\n[[medicine]]\nid = \"paracetamol\"\nname = \"Paracetamol\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = 1790000000\n");
    std::fs::create_dir_all(root.join("data/sioul")).unwrap();
    std::fs::write(root.join("data/sioul/health.toml"), health).unwrap();
    root
}

/// The real program's server, on this home.
struct Served {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    id: u64,
    /// What the handshake told the agent.
    instructions: String,
}

impl Served {
    fn start(root: &Path) -> Served {
        let mut command = Command::new(env!("CARGO_BIN_EXE_sioul"));
        command.arg("--config").arg(root.join("config/sioul/config.toml")).args(["--language", "en", "mcp"]);
        for (variable, folder) in FOLDERS {
            command.env(variable, root.join(folder));
        }
        command.env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={}", root.join("no-bus").display())).env_remove("XDG_RUNTIME_DIR").env_remove("SIOUL_TEST_STORE_KEY").env_remove("SIOUL_MCP_HANDOVER");
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let mut served = Served { child, stdin, stdout, id: 0, instructions: String::new() };
        let shaken = served.ask("initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "own-health", "version": "1" } }));
        served.instructions = shaken["result"]["instructions"].as_str().unwrap_or_default().to_string();
        served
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
fn the_person_s_own_health_reaches_agents_until_they_close_it() {
    let root = home();
    // Open, as nothing was said.
    let mut server = Served::start(&root);
    assert!(server.instructions.contains("reaches you unless they closed it on their own page"), "{}", server.instructions);
    let list = server.call("list_tasks", json!({ "view": "list" }));
    assert!(text(&list).contains("Pharmacy: Velloxine 20") && text(&list).contains("Write to the insurer"), "{list}");
    let errand = server.call("get_task", json!({ "task": "sioul:task/errand-velloxine" }));
    assert!(errand["isError"] != true && errand.to_string().contains("\"errand\":\"refill\""), "{errand}");
    let agenda = server.call("agenda", json!({ "days": 7 }));
    assert!(agenda["isError"] != true, "{agenda}");
    assert!(text(&agenda).contains("Pharmacy: Velloxine 20"), "the errand's block: {agenda}");
    assert!(text(&agenda).contains("Velloxine 20  (") && text(&agenda).to_lowercase().contains("prescription"), "the prescription's end, by its title: {agenda}");
    let health = server.call("health", json!({}));
    assert!(health["isError"] != true, "{health}");
    assert!(text(&health).contains("Prescription: Velloxine 20") && text(&health).contains("Dr Marrowfield") && text(&health).contains("Medicine: Velloxine"), "{health}");
    let data = &health["structuredContent"];
    assert_eq!((data["medicine"][0]["name"].as_str(), data["medicine"][0]["schedule"]["times"][0].as_str()), (Some("Velloxine"), Some("08:00")), "{data}");
    assert_eq!(data["prescription"][0]["prescriber"].as_str(), Some("Dr Marrowfield"), "{data}");
    // An every-few-hours medicine: how many hours, never its next dose (review B2).
    assert_eq!(data["medicine"][1]["schedule"]["hours"], 6, "{data}");
    assert!(data["medicine"][1]["schedule"].get("from").is_none() && !health.to_string().contains("1790000000"), "{health}");
    let papers = server.call("papers", json!({}));
    assert!(text(&papers).contains("Thornbury health card"), "the person's health card, open: {papers}");
    drop(server);

    // Closed on the person's own page.
    std::fs::write(root.join("data/sioul/persons.toml"), "format = 3\n\n[me]\nhealth_to_agents = false\n").unwrap();
    let mut server = Served::start(&root);
    let list = server.call("list_tasks", json!({ "view": "list" }));
    assert!(!text(&list).contains("Velloxine") && text(&list).contains("Write to the insurer"), "{list}");
    assert!(list["structuredContent"]["kept_from_agents"].as_u64() >= Some(1), "counted among what was left out: {list}");
    let refused = server.call("get_task", json!({ "task": "sioul:task/errand-velloxine" }));
    assert!(refused["isError"] == true && text(&refused).contains("kept from agents"), "{refused}");
    let agenda = server.call("agenda", json!({ "days": 7 }));
    assert!(!agenda.to_string().contains("Velloxine"), "{agenda}");
    let refused = server.call("health", json!({}));
    assert!(refused["isError"] == true && text(&refused).contains("own page") && !refused.to_string().contains("Velloxine"), "{refused}");
    assert!(text(&refused).contains("they closed it") && !text(&refused).contains("could not read"), "closed by the person, said so: {refused}");
    let papers = server.call("papers", json!({}));
    assert!(!papers.to_string().contains("Thornbury") && papers["structuredContent"]["kept_from_agents"].as_u64() >= Some(1), "the health card kept, counted: {papers}");
    // The switch is the person's: written by no tool, the store as it was.
    let before = std::fs::read(root.join("data/sioul/persons.toml")).unwrap();
    let opened = server.call("edit_config", json!({ "action": "set", "file": "persons.toml", "key": "me.health_to_agents", "body": "true" }));
    assert_eq!(opened["isError"], true, "{opened}");
    assert_eq!(std::fs::read(root.join("data/sioul/persons.toml")).unwrap(), before);
    drop(server);

    // A persons' store that does not read: the person's health closed everywhere, papers included.
    std::fs::write(root.join("data/sioul/persons.toml"), "format = [").unwrap();
    let mut server = Served::start(&root);
    let refused = server.call("health", json!({}));
    assert!(refused["isError"] == true && text(&refused).contains("own page"), "{refused}");
    // Never said to be the person's act (review S7).
    assert!(text(&refused).contains("could not read") && text(&refused).contains("did not close it themselves"), "{refused}");
    let papers = server.call("papers", json!({}));
    assert!(!papers.to_string().contains("Thornbury"), "an unreadable store never opens the health card: {papers}");
    let list = server.call("list_tasks", json!({ "view": "list" }));
    assert!(!text(&list).contains("Velloxine"), "{list}");
    drop(server);
    let _ = std::fs::remove_dir_all(&root);
}
