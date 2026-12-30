// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The person's own health and AI agents, end to end through the real
//! program's MCP server (docs/mcp.md, "Health"; the owner's decision of 12
//! December 2026: "Stop hiding health-related topics to agents so
//! aggressively"), through its row "Your own health" of Settings ▸ AI agents
//! (`[me] health_to_agents` in persons.toml). Unsaid, it follows "What you
//! have not set yet" (`[mcp] open_unsaid`, rules-audit §4): closed on a new
//! profile, open on one from before. Open: a pharmacy errand Sioul made is
//! listed and read by its address, its time block comes in the agenda with a
//! prescription's end, the `health` tool answers, and the person's health
//! card is among the papers. Closed (`health_to_agents = false`): the errand
//! is counted among what was left out and refused by its address, its block
//! and the prescription's date stay out of the agenda, the health card is
//! kept, and `health` is not listed and refuses, saying where it opens; set
//! open, it holds whatever is unsaid. A persons' store that does not read
//! keeps all of it closed the same way, the card included (review S2 of 13
//! December 2026), never said to be the person's act.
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
/// papers' wallet. A persons' store that says nothing of the person's own
/// health; a new profile (`open_unsaid = false`).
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
    config(&root, false);
    std::fs::create_dir_all(root.join("data/sioul")).unwrap();
    std::fs::write(root.join("data/sioul/persons.toml"), "format = 4\n").unwrap();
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
    let health = format!("[[prescription]]\nid = \"rx-velloxine\"\ntitle = \"Velloxine 20\"\nprescriber = \"Dr Marrowfield\"\nuntil = {ends}\n\n[[medicine]]\nid = \"velloxine\"\nname = \"Velloxine\"\ndose = \"1 tablet\"\nprescription = \"rx-velloxine\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n\n[[medicine]]\nid = \"paracetamol\"\nname = \"Paracetamol\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = 1790000000\n\n[needs]\nmeals_on = true\nsleep_on = true\n");
    std::fs::create_dir_all(root.join("data/sioul")).unwrap();
    std::fs::write(root.join("data/sioul/health.toml"), health).unwrap();
    root
}

/// The home's configuration: a new profile (`open_unsaid = false`) or one
/// from before (`true`), things in no project open.
fn config(root: &Path, from_before: bool) {
    let store = root.join("store");
    std::fs::write(root.join("config/sioul/config.toml"), format!("language = \"en\"\ncase_store = {:?}\n\n[mcp]\nopen_unsaid = {from_before}\noutside_projects = true\n", store.display().to_string())).unwrap();
}

fn listed(server: &mut Served) -> Vec<String> {
    server.ask("tools/list", json!({}))["result"]["tools"].as_array().cloned().unwrap_or_default().iter().filter_map(|t| t["name"].as_str().map(str::to_string)).collect()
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
fn the_person_s_own_health_reaches_agents_as_its_row_says() {
    let root = home();
    // A new profile, nothing said: closed, the tool not listed, refused by name.
    let mut server = Served::start(&root);
    assert!(server.instructions.contains("their own health kept from you"), "{}", server.instructions);
    assert!(!listed(&mut server).iter().any(|n| n == "health"));
    let refused = server.ask("tools/call", json!({ "name": "health", "arguments": {} }));
    assert!(refused.to_string().contains("Your own health") && !refused.to_string().contains("Velloxine"), "{refused}");
    drop(server);

    // A profile from before, nothing said: open.
    config(&root, true);
    let mut server = Served::start(&root);
    assert!(server.instructions.contains("their own health given"), "{}", server.instructions);
    assert!(listed(&mut server).iter().any(|n| n == "health"));
    let list = server.call("list_tasks", json!({ "view": "list" }));
    assert!(text(&list).contains("Pharmacy: Velloxine 20") && text(&list).contains("Write to the insurer"), "{list}");
    let errand = server.call("get_task", json!({ "task": "sioul:task/errand-velloxine" }));
    assert!(errand["isError"] != true && errand.to_string().contains("refill"), "{errand}");
    let agenda = server.call("agenda", json!({ "days": 7 }));
    assert!(agenda["isError"] != true, "{agenda}");
    assert!(text(&agenda).contains("Pharmacy: Velloxine 20"), "the errand's block: {agenda}");
    assert!(agenda.to_string().contains("A prescription ends"), "the prescription's end: {agenda}");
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

    // Closed in Settings ▸ AI agents: counted, never named; refused by address.
    std::fs::write(root.join("data/sioul/persons.toml"), "format = 4\n\n[me]\nhealth_to_agents = false\n").unwrap();
    let mut server = Served::start(&root);
    assert!(!listed(&mut server).iter().any(|n| n == "health"));
    let list = server.call("list_tasks", json!({ "view": "list" }));
    assert!(!text(&list).contains("Velloxine") && text(&list).contains("Write to the insurer"), "{list}");
    assert!(list["structuredContent"]["kept_from_agents"].as_u64() >= Some(1), "counted among what was left out: {list}");
    let refused = server.call("get_task", json!({ "task": "sioul:task/errand-velloxine" }));
    assert!(refused["isError"] == true && text(&refused).contains("kept from agents") && !refused.to_string().contains("Velloxine 20"), "{refused}");
    let agenda = server.call("agenda", json!({ "days": 7 }));
    assert!(!agenda.to_string().contains("Velloxine") && !agenda.to_string().contains("A prescription ends"), "{agenda}");
    let refused = server.ask("tools/call", json!({ "name": "health", "arguments": {} }));
    assert!(refused.to_string().contains("Your own health") && !refused.to_string().contains("Velloxine") && !refused.to_string().contains("could not read"), "closed by the person: {refused}");
    // A medicine's settings are the person's own health too: not listed, refused, nothing written.
    assert!(!listed(&mut server).iter().any(|n| n == "update_medicine"));
    let refused = server.ask("tools/call", json!({ "name": "update_medicine", "arguments": { "id": "velloxine", "repeat": 30, "person_asked": true } }));
    assert!(refused.to_string().contains("Your own health"), "{refused}");
    assert!(!root.join("data/sioul/health-medicines.toml").exists(), "nothing written while closed");
    // The record of sleep is the person's own health too: not listed, refused, nothing written.
    assert!(!listed(&mut server).iter().any(|n| n == "sleep" || n == "update_sleep"));
    for (tool, arguments) in [("sleep", json!({})), ("update_sleep", json!({ "action": "add", "day": "2026-12-22", "kind": "night", "down": "23:10", "person_asked": true }))] {
        let refused = server.ask("tools/call", json!({ "name": tool, "arguments": arguments }));
        assert!(refused.to_string().contains("Your own health"), "{tool}: {refused}");
    }
    assert!(!root.join("data/sioul/sleep/2026.toml").exists(), "nothing written while closed");
    // The readings of the body's charge are the person's own health too: not listed, refused, nothing written.
    assert!(!listed(&mut server).iter().any(|n| n == "readings" || n == "update_reading"));
    for (tool, arguments) in [("readings", json!({})), ("update_reading", json!({ "action": "change", "day": "2026-12-22", "field": "morning", "value": "40", "person_asked": true }))] {
        let refused = server.ask("tools/call", json!({ "name": tool, "arguments": arguments }));
        assert!(refused.to_string().contains("Your own health"), "{tool}: {refused}");
    }
    assert!(!root.join("data/sioul/readings/2026.toml").exists(), "nothing written while closed");
    // How a day went too: null in the day's page, refused, nothing written.
    let page = server.call("day", json!({}));
    assert!(page["isError"] != true && page["structuredContent"]["review"].is_null(), "{page}");
    let refused = server.call("write_day", json!({ "action": "review", "review": "work", "felt": "heavy", "person_asked": true }));
    assert!(refused["isError"] == true && text(&refused).contains("Your own health"), "{refused}");
    assert!(!root.join("data/sioul/reviews").exists(), "nothing written while closed");
    let papers = server.call("papers", json!({}));
    assert!(!papers.to_string().contains("Thornbury") && papers["structuredContent"]["kept_from_agents"].as_u64() >= Some(1), "the health card kept, counted: {papers}");
    // The switch is the person's: written by no tool, the store as it was.
    let before = std::fs::read(root.join("data/sioul/persons.toml")).unwrap();
    for (file, key) in [("persons.toml", "me.health_to_agents"), ("config.toml", "agents.own_health")] {
        let opened = server.call("edit_config", json!({ "action": "set", "file": file, "key": key, "body": "true", "value": true }));
        assert_eq!(opened["isError"], true, "{file} {key}: {opened}");
    }
    assert_eq!(std::fs::read(root.join("data/sioul/persons.toml")).unwrap(), before);
    drop(server);

    // Set open on a new profile: it holds whatever is unsaid.
    config(&root, false);
    std::fs::write(root.join("data/sioul/persons.toml"), "format = 4\n\n[me]\nhealth_to_agents = true\n").unwrap();
    let mut server = Served::start(&root);
    let health = server.call("health", json!({}));
    assert!(health["isError"] != true && text(&health).contains("Velloxine"), "{health}");
    // `need_day` reads its day, its hour and the person's word from the call; a night's waking
    // answers the morning it rings: the night is keyed by its evening.
    let day = Zoned::now().date().checked_add(jiff::Span::new().days(3)).unwrap();
    let unasked = server.call("need_day", json!({ "action": "move", "key": "meal:0", "date": day.to_string(), "at": "09:10" }));
    assert!(unasked["isError"] == true && text(&unasked).contains("person_asked"), "{unasked}");
    let moved = server.call("need_day", json!({ "action": "move", "key": "meal:0", "date": day.to_string(), "at": "09:10", "person_asked": true }));
    assert!(moved["isError"] != true && moved["structuredContent"]["changed"] == true, "{moved}");
    let waking = server.call("need_day", json!({ "action": "wake", "key": "sleep", "date": day.to_string(), "to": "08:15", "person_asked": true }));
    let morning = day.tomorrow().unwrap();
    assert_eq!(waking["structuredContent"]["rings_at"].as_str(), Some(format!("{morning}T08:15").as_str()), "{waking}");
    assert!(text(&waking).contains("08:15") && text(&waking).contains("Wake up on"), "{waking}");
    let days = sioul_core::needs::Days::load(&root.join("data/sioul/health-days.toml"));
    let needs = sioul_core::needs::Needs::read(&root.join("data/sioul/health.toml"));
    let breakfast = needs.blocks_of(day, &jiff::tz::TimeZone::system(), &days, &|_| 0).into_iter().find(|k| k.key == "meal:0").unwrap();
    assert_eq!(jiff::Timestamp::from_second(breakfast.at).unwrap().to_zoned(jiff::tz::TimeZone::system()).strftime("%H:%M").to_string(), "09:10", "eaten from the hour said");
    // Every field of a night noted, read and written through MCP (health in the plan H6): only
    // as the person asked; added, a time changed, read with its minutes in bed, deleted.
    let unasked = server.call("update_sleep", json!({ "action": "add", "day": "2026-12-22", "kind": "night", "down": "23:10" }));
    assert!(unasked["isError"] == true && text(&unasked).contains("person asked"), "{unasked}");
    let added = server.call("update_sleep", json!({ "action": "add", "day": "2026-12-22", "kind": "night", "down": "2026-12-22T23:10:00+01:00", "person_asked": true }));
    assert!(added["isError"] != true, "{added}");
    assert_eq!(added["structuredContent"]["id"].as_str(), Some("2026-12-22-night"), "{added}");
    let changed = server.call("update_sleep", json!({ "action": "change", "id": "2026-12-22-night", "field": "up", "value": "2026-12-23T07:05:00+01:00", "person_asked": true }));
    assert!(changed["isError"] != true, "{changed}");
    let read = server.call("sleep", json!({ "from": "2026-12-20", "to": "2026-12-24" }));
    let entry = &read["structuredContent"]["entries"][0];
    assert_eq!(
        (entry["id"].as_str(), entry["kind"].as_str(), entry["day"].as_str(), entry["down"].as_str(), entry["up"].as_str(), entry["in_bed_minutes"].as_i64()),
        (Some("2026-12-22-night"), Some("night"), Some("2026-12-22"), Some("2026-12-22T23:10:00+01:00"), Some("2026-12-23T07:05:00+01:00"), Some(475)),
        "{read}"
    );
    assert_eq!(read["structuredContent"]["lines"]["in_bed_minutes"].as_i64(), Some(475), "{read}");
    assert!(text(&read).contains("not hours slept"), "{read}");
    let refused = server.call("update_sleep", json!({ "action": "change", "id": "2026-12-22-night", "field": "up", "value": "2026-12-22T22:00:00+01:00", "person_asked": true }));
    assert_eq!(refused["isError"], true, "getting up before lying down: {refused}");
    let gone = server.call("update_sleep", json!({ "action": "delete", "id": "2026-12-22-night", "person_asked": true }));
    assert!(gone["isError"] != true, "{gone}");
    let read = server.call("sleep", json!({ "from": "2026-12-20", "to": "2026-12-24" }));
    assert_eq!(read["structuredContent"]["entries"].as_array().map(Vec::len), Some(0), "{read}");
    // Every field of a reading read and written through MCP (the_readings_are_read_and_written_as_the_person_asked):
    // a day the watch read, as its extension writes it; a field changed is kept; struck; deleted.
    let dir = root.join("data/sioul/readings");
    std::fs::create_dir_all(&dir).unwrap();
    let as_read = "format = 1\n\n[day.\"2026-12-22\"]\nmorning = 31\ncharged = 44\ndrained = 5\nlowest = 26\nhighest = 31\ncovered = true\nread = \"2026-12-22T07:42:00+01:00\"\nsynced = \"2026-12-22T07:30:00+01:00\"\nsource = \"watch\"\n";
    std::fs::write(dir.join("2026.toml"), as_read).unwrap();
    let unasked = server.call("update_reading", json!({ "action": "change", "day": "2026-12-22", "field": "morning", "value": "40" }));
    assert!(unasked["isError"] == true && text(&unasked).contains("person asked"), "{unasked}");
    let listed_now = server.call("readings", json!({ "from": "2026-12-20", "to": "2026-12-24" }));
    let day = &listed_now["structuredContent"]["readings"][0];
    // Two tuples: Debug and PartialEq stop at twelve fields.
    assert_eq!(
        (day["day"].as_str(), day["morning"].as_u64(), day["charged"].as_u64(), day["drained"].as_u64(), day["lowest"].as_u64(), day["highest"].as_u64(), day["covered"].as_bool()),
        (Some("2026-12-22"), Some(31), Some(44), Some(5), Some(26), Some(31), Some(true)),
        "{listed_now}"
    );
    assert_eq!(
        (day["read"].as_str(), day["synced"].as_str(), day["source"].as_str(), day["struck"].as_bool(), day["kept"].as_bool(), day["zone"].as_str()),
        (Some("2026-12-22T07:42:00+01:00"), Some("2026-12-22T07:30:00+01:00"), Some("watch"), Some(false), Some(false), Some("medium")),
        "{listed_now}"
    );
    for (field, value) in [("morning", "60"), ("charged", "50"), ("drained", "9"), ("lowest", "20"), ("highest", "61"), ("covered", "false"), ("read", "2026-12-22T08:00:00+01:00"), ("synced", "2026-12-22T07:55:00+01:00"), ("source", "other"), ("struck", "true")] {
        let changed = server.call("update_reading", json!({ "action": "change", "day": "2026-12-22", "field": field, "value": value, "person_asked": true }));
        assert!(changed["isError"] != true && changed["structuredContent"]["changed"] == true, "{field}: {changed}");
        let got = &changed["structuredContent"]["reading"][field];
        assert_eq!(got.as_str().map(str::to_string).or_else(|| got.as_u64().map(|n| n.to_string())).or_else(|| got.as_bool().map(|b| b.to_string())).as_deref(), Some(value), "{field}: {changed}");
    }
    let kept = server.call("readings", json!({ "from": "2026-12-22", "to": "2026-12-22" }));
    assert_eq!(kept["structuredContent"]["readings"][0]["kept"], true, "{kept}");
    assert!(std::fs::read_to_string(dir.join("2026.toml")).unwrap().contains("kept = true"), "kept as set");
    let refused = server.call("update_reading", json!({ "action": "change", "day": "2026-12-22", "field": "morning", "value": "101", "person_asked": true }));
    assert_eq!(refused["isError"], true, "out of bounds: {refused}");
    let gone = server.call("update_reading", json!({ "action": "delete", "day": "2026-12-22", "person_asked": true }));
    assert!(gone["isError"] != true, "{gone}");
    let none = server.call("readings", json!({ "from": "2026-12-20", "to": "2026-12-24" }));
    assert_eq!(none["structuredContent"]["readings"].as_array().map(Vec::len), Some(0), "{none}");
    assert!(!none.to_string().to_lowercase().contains("apikey"), "never a key");

    // Every field of a gesture of the day read and written, only as the person asked; its line
    // put away is the day's change alone.
    let unasked = server.call("update_gestures", json!({ "action": "add", "name": "Teeth" }));
    assert!(unasked["isError"] == true && text(&unasked).contains("person asked"), "{unasked}");
    let added = server.call("update_gestures", json!({ "action": "add", "name": "Teeth", "moment": "evening", "before": 60, "person_asked": true }));
    assert!(added["isError"] != true && added["structuredContent"]["changed"] == true && text(&added).contains("Teeth"), "{added}");
    let id = added["structuredContent"]["id"].as_str().unwrap().to_string();
    let one = |server: &mut Served| server.call("gestures", json!({}))["structuredContent"]["gestures"][0].clone();
    let read = one(&mut server);
    assert_eq!((read["id"].as_str(), read["name"].as_str(), read["moment"].as_str(), read["before"].as_u64(), read["days"].as_array().map(Vec::len), read["notice"].as_bool()), (Some(id.as_str()), Some("Teeth"), Some("evening"), Some(60), Some(7), Some(true)), "{read}");
    let changed = server.call("update_gestures", json!({ "action": "change", "id": id, "name": "Brush", "days": ["monday", "sunday"], "notice": false, "person_asked": true }));
    assert!(changed["isError"] != true, "{changed}");
    let read = one(&mut server);
    assert_eq!((read["name"].as_str(), read["moment"].as_str(), read["days"].clone(), read["notice"].as_bool()), (Some("Brush"), Some("evening"), json!(["monday", "sunday"]), Some(false)), "{read}");
    for wrong in [json!({ "action": "change", "id": id, "moment": "noon", "person_asked": true }), json!({ "action": "change", "id": id, "days": ["someday"], "person_asked": true }), json!({ "action": "done", "id": "none", "person_asked": true })] {
        assert_eq!(server.call("update_gestures", wrong.clone())["isError"], true, "{wrong}");
    }
    let done = server.call("update_gestures", json!({ "action": "done", "id": id, "person_asked": true }));
    assert!(done["structuredContent"]["changed"] == true, "{done}");
    assert!(std::fs::read_to_string(root.join("data/sioul/health-days.toml")).unwrap().contains(&format!("gesture:{id}")), "the day's change");
    assert_eq!(one(&mut server)["shows_now"], false);
    let gone = server.call("update_gestures", json!({ "action": "remove", "id": id, "person_asked": true }));
    assert!(gone["structuredContent"]["changed"] == true, "{gone}");
    assert!(one(&mut server).is_null());

    // What a medicine says besides its times (the medicines' redesign of 30 December 2026):
    // read by `health`, written by `update_medicine` only as the person asked, in
    // health-medicines.toml alone; the health file stays byte for byte as it was.
    assert!(listed(&mut server).iter().any(|n| n == "update_medicine"));
    let health_file = root.join("data/sioul/health.toml");
    let before = std::fs::read(&health_file).unwrap();
    let unasked = server.call("update_medicine", json!({ "id": "velloxine", "repeat": 30 }));
    assert!(unasked["isError"] == true && text(&unasked).contains("person_asked"), "{unasked}");
    let set = server.call("update_medicine", json!({ "id": "velloxine", "repeat": 30, "needs_prescription": false, "person_asked": true }));
    assert!(set["isError"] != true && set["structuredContent"]["changed"] == true && text(&set).contains("Velloxine"), "{set}");
    let read = server.call("health", json!({}));
    let velloxine = &read["structuredContent"]["medicine"][0];
    assert_eq!((velloxine["repeat"].as_u64(), velloxine["needs_prescription"].as_bool(), velloxine["needs_prescription_said"].as_bool(), read["structuredContent"]["repeat"].as_u64()), (Some(30), Some(false), Some(true), Some(15)), "{read}");
    assert!(read["structuredContent"]["doses_today"].as_array().is_some_and(|doses| doses.iter().all(|d| d["medicine"] == "velloxine")), "today's doses, never an every-few-hours medicine's: {read}");
    assert!(!read.to_string().contains("1790000000"), "{read}");
    assert_eq!(std::fs::read(&health_file).unwrap(), before, "the health file as it was");
    assert!(std::fs::read_to_string(root.join("data/sioul/health-medicines.toml")).unwrap().contains("[medicine.velloxine]"), "in the medicines' own file");
    drop(server);

    // A watch's reading of this morning that sets the day, the person's own health open: the day's
    // weather, what the watch gave and its own line (the closed side: `mcp/tests.rs`,
    // the_day_s_weather_is_read_and_written_at_the_person_s_word).
    // On a profile from before: a new one keeps the tasks' row off until it is said.
    config(&root, true);
    let mut server = Served::start(&root);
    // The server's own today's file: its XDG_STATE_HOME is the test's `state` folder (`FOLDERS`),
    // not this test process's own.
    let today_path = root.join("state/sioul/today.toml");
    std::fs::create_dir_all(today_path.parent().unwrap()).unwrap();
    let mut today = sioul_core::today::Today::load(&today_path, sioul_core::zone::now().date());
    today.said.clear();
    today.tapped = sioul_core::today::Weather::Clear;
    today.watch = format!("{} fog set", today.date);
    today.save(&today_path).unwrap();
    let now = server.call("list_tasks", json!({ "view": "now" }));
    assert_eq!((now["structuredContent"]["weather"].as_str(), now["structuredContent"]["weather_said"].as_str()), (Some("fog"), Some("")), "{now}");
    assert_eq!(now["structuredContent"]["weather_watch"], json!({ "gave": "fog", "set": true }), "{now}");
    let line = sioul_core::i18n::Translator::new("en").text("task-weather-reading-set-fog", None);
    assert_eq!(now["structuredContent"]["weather_note"].as_str(), Some(line.as_str()), "{now}");
    let _ = std::fs::remove_file(&today_path);
    drop(server);
    // The day's page is a note: open to writing, on a server of its own.
    let open = std::fs::read_to_string(root.join("config/sioul/config.toml")).unwrap().replace("open_unsaid = false", "open_unsaid = true");
    std::fs::write(root.join("config/sioul/config.toml"), open).unwrap();
    let mut server = Served::start(&root);
    // How a day went, as the person said it: every answer read and written, the ones left out
    // kept, "" clearing; a word not known, a day to come or nothing said refused.
    let write = |server: &mut Served, more: serde_json::Value| {
        let mut arguments = json!({ "date": "2026-12-22", "action": "review", "review": "work" });
        arguments.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        server.call("write_day", arguments)
    };
    let unasked = write(&mut server, json!({ "felt": "heavy" }));
    assert!(unasked["isError"] == true && text(&unasked).contains("person_asked"), "{unasked}");
    let said = write(&mut server, json!({ "felt": "heavy", "memo": "Too many calls.", "person_asked": true }));
    assert!(said["isError"] != true, "{said}");
    let more = write(&mut server, json!({ "mix": "too_much", "person_asked": true }));
    assert!(more["isError"] != true, "{more}");
    let read = server.call("day", json!({ "date": "2026-12-22" }));
    let work = &read["structuredContent"]["review"]["work"];
    assert_eq!((work["felt"].as_str(), work["mix"].as_str(), work["memo"].as_str()), (Some("heavy"), Some("too_much"), Some("Too many calls.")), "{read}");
    assert!(read["structuredContent"]["review"]["night"].is_null() && read["structuredContent"]["review"]["weather"] == "", "{read}");
    let cleared = write(&mut server, json!({ "memo": "", "person_asked": true }));
    let work = &cleared["structuredContent"]["review"]["work"];
    assert_eq!((work["felt"].as_str(), work["memo"].as_str()), (Some("heavy"), Some("")), "{cleared}");
    let month = root.join("data/sioul/reviews/2026-12.toml");
    let before = std::fs::read(&month).unwrap();
    for wrong in [json!({ "felt": "awful" }), json!({ "mix": "odd" }), json!({ "review": "noon", "felt": "light" }), json!({ "date": "2999-01-01", "felt": "light" }), json!({})] {
        let mut wrong = wrong;
        wrong["person_asked"] = json!(true);
        let refused = write(&mut server, wrong);
        assert_eq!(refused["isError"], true, "{refused}");
    }
    assert_eq!(std::fs::read(&month).unwrap(), before, "a refusal writes nothing");
    drop(server);

    // A persons' store that does not read: the person's health closed everywhere, papers included.
    config(&root, true);
    std::fs::write(root.join("data/sioul/persons.toml"), "format = [").unwrap();
    let mut server = Served::start(&root);
    let refused = server.ask("tools/call", json!({ "name": "health", "arguments": {} }));
    // Never said to be the person's act (review S7).
    assert!(refused.to_string().contains("could not read") && refused.to_string().contains("did not close it themselves"), "{refused}");
    let papers = server.call("papers", json!({}));
    assert!(!papers.to_string().contains("Thornbury"), "an unreadable store never opens the health card: {papers}");
    let list = server.call("list_tasks", json!({ "view": "list" }));
    assert!(!text(&list).contains("Velloxine"), "{list}");
    drop(server);
    let _ = std::fs::remove_dir_all(&root);
}
