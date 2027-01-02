// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The guard of the standing rule of 12 December 2026 for the records Sioul
//! keeps in its own files and folders (step 4 of the plan; docs/mcp.md,
//! "Every field"): time noted and the timer, routines, reminders, projects,
//! calendars and task lists, and ties. Each is read whole through its tool,
//! every field its table gives agents in its `fields`; every field it
//! writes is changed through its writing tool and read back as written;
//! Undo puts its files back. The refusals the person's rules ask for are
//! checked too: a project closed to agents, a calendar made with no name the
//! person typed, a reminder computed, the person's switch for a project.
//! What lives in the configuration (routines, what the person says of an
//! agenda) is written only in the sealed store: refused in this home, and
//! written through the same functions on a configuration of the test's own.

use super::{call, home, home_lock, said_about, server, text, write_config_with};
use jiff::ToSpan;
use serde_json::{Map, Value, json};
use sioul_core::fields;

/// The types this file guards (`fields::table`), beside `tests/fields.rs`'s.
pub(super) const GUARDED: &[&str] = &["time", "timer", "background", "background-stretch", "routine", "reminder", "project", "calendar", "link"];

/// A record read through MCP: every field the table gives agents in it, and no other.
fn complete(fields: &Value, kind: &str) -> Map<String, Value> {
    let fields = fields.as_object().cloned().unwrap_or_else(|| panic!("{kind}: no fields: {fields}"));
    for name in fields::readable(kind) {
        assert!(fields.contains_key(&name), "{kind}: {name} is not read through MCP: {fields:?}");
    }
    for name in fields.keys() {
        assert!(fields::readable(kind).contains(name), "{kind}: {name} is read but not in the table");
    }
    fields
}

/// Each field of `written` reads back as written in `read`.
fn reads_as_written(read: &Map<String, Value>, written: &Map<String, Value>, what: &str) {
    for (key, value) in written {
        assert_eq!(&read[key.as_str()], value, "{what}: {key} reads back otherwise");
    }
}

/// Every field a table writes is in `changed`, or written apart (`apart`).
fn every_writable_field_in(kind: &str, changed: &Map<String, Value>, apart: &[&str]) {
    for name in fields::writable(kind) {
        assert!(changed.contains_key(&name) || apart.contains(&name.as_str()), "the guard's sample of a {kind} leaves out {name}: set it here, so that it is written and read back");
    }
}

/// A task's file by its UID, in any list.
fn task_file(uid: &str) -> std::path::PathBuf {
    sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).into_iter().flat_map(|c| c.items()).find(|p| std::fs::read_to_string(p).is_ok_and(|t| t.contains(&format!("UID:{uid}\r\n")))).unwrap_or_else(|| panic!("no file for {uid}"))
}

/// A session on a configuration of the test's own (`path`).
fn session_on(path: &std::path::Path) -> crate::Session {
    crate::Session { config: sioul_core::config::Config::load(path).unwrap(), config_path: path.to_path_buf(), tr: sioul_core::i18n::Translator::new("en") }
}

/// Every kept type is guarded here, and each writing tool takes in `fields`
/// every field its type writes, described.
#[test]
fn the_kept_records_writing_tools_take_every_field_they_write() {
    for kind in GUARDED {
        assert!(fields::table(kind).is_some(), "{kind} has a table");
    }
    for (tool, kind) in [("timer", "background"), ("add_time", "time"), ("update_time", "time"), ("add_routine", "routine"), ("update_routine", "routine"), ("update_reminder", "reminder"), ("add_project", "project"), ("update_project", "project"), ("update_calendar", "calendar"), ("link", "link")] {
        super::groups::takes(tool, kind);
    }
}

/// A task of the guard's own, in the open project of the fixture; its UID.
fn task(server: &mut super::super::protocol::Server, title: &str, more: Value) -> String {
    let mut arguments = json!({ "title": title, "projects": ["zz-fields"] });
    for (key, value) in more.as_object().cloned().unwrap_or_default() {
        arguments[key] = value;
    }
    let added = call(server, "add_task", arguments);
    assert_eq!(added["isError"], false, "{added}");
    added["structuredContent"]["uid"].as_str().unwrap().to_string()
}

/// A stretch of time as `time` gives it, by its key, from 60 days ago to today.
fn stretch(server: &mut super::super::protocol::Server, key: &str) -> Option<Map<String, Value>> {
    let today = sioul_core::zone::now().date();
    let read = call(server, "time", json!({ "from": today.checked_sub(60.days()).unwrap().to_string(), "to": today.to_string() }));
    assert_eq!(read["isError"], false, "{read}");
    read["structuredContent"]["sessions"].as_array().unwrap().iter().find(|s| s["fields"]["key"] == key).map(|s| complete(&s["fields"], "time"))
}

/// Every field of time noted (the standing rule of 12 December 2026): noted
/// by hand through `add_time`, typed; read whole through `time`; every field
/// written changed through `update_time`, moved to another month on the
/// way, and read back; Undo puts both months back; taken out by
/// `delete_time`, which Undo puts back. Billed time, a project closed to
/// agents, time kept from them, refused, nothing written.
#[test]
fn every_field_of_time_noted_is_read_and_written_through_mcp() {
    let _home = home_lock();
    home();
    let mut server = server();
    let first = task(&mut server, "Zz kept, plan the garden", json!({}));
    let second = task(&mut server, "Zz kept, order the seeds", json!({}));
    let yesterday = sioul_core::zone::now().date().yesterday().unwrap();
    let noted = call(&mut server, "add_time", json!({ "fields": { "task": first, "minutes": 30, "note": "the first plan" }, "at": format!("{yesterday}T10:00") }));
    assert_eq!(noted["isError"], false, "{noted}");
    let key = noted["structuredContent"]["fields"]["key"].as_str().unwrap().to_string();
    let read = stretch(&mut server, &key).expect("the stretch noted, read");
    assert_eq!((read["minutes"].as_u64(), read["kind"].as_str(), read["when"].as_str(), read["title"].as_str()), (Some(30), Some("typed"), Some(format!("{yesterday}T10:00").as_str()), Some("Zz kept, plan the garden")), "{read:?}");
    assert!(said_about("Zz kept, plan the garden").line.contains("noted 30 min"), "said in the window");
    // Every field written, at once: another task and the project, a day of another month.
    let earlier = sioul_core::zone::now().checked_sub(40.days()).unwrap().timestamp().as_second();
    let changed = json!({ "task": second, "project": "zz-fields", "unbilled": true, "start": earlier, "minutes": 45, "done": true, "note": "the second plan", "did": "ordered the seeds" });
    let changed = changed.as_object().unwrap().clone();
    every_writable_field_in("time", &changed, &[]);
    let answer = call(&mut server, "update_time", json!({ "time": key, "fields": changed }));
    assert_eq!(answer["isError"], false, "{answer}");
    let again = stretch(&mut server, &key).expect("the stretch changed, by the same key");
    reads_as_written(&again, &changed, "the stretch");
    assert_eq!(again["kind"].as_str(), Some("typed"), "typed stays typed");
    let said = said_about("Zz kept, order the seeds");
    assert_eq!(said.files.len(), 2, "two months written: {said:?}");
    assert!(said.put_back(), "Undo");
    let back = stretch(&mut server, &key).expect("back where it was");
    for name in changed.keys() {
        assert_eq!(back[name.as_str()], read[name.as_str()], "after Undo, {name}");
    }
    // The whole record given back changes nothing.
    let same = call(&mut server, "update_time", json!({ "time": key, "fields": back }));
    assert_eq!(same["structuredContent"]["changed"], false, "{same}");
    // Refused, nothing written.
    let kept = sioul_core::timelog::sessions().into_iter().find(|s| s.note == "Zeugma call").expect("the closed project's time");
    let month = sioul_core::timelog::sessions();
    for (tool, arguments, said) in [
        ("update_time", json!({ "time": key, "fields": { "invoice": "2030-001" } }), "is read only"),
        ("update_time", json!({ "time": key, "fields": { "kind": "measured" } }), "is read only"),
        ("update_time", json!({ "time": key, "fields": { "minutes": 0 } }), "from 1 to 1440"),
        ("update_time", json!({ "time": key, "fields": { "project": "taxes" } }), "closed to agents"),
        ("update_time", json!({ "time": key, "fields": { "start": sioul_core::zone::now().timestamp().as_second() + 86_400 } }), "in the future"),
        ("update_time", json!({ "time": kept.id, "fields": { "minutes": 5 } }), "kept from agents"),
        ("add_time", json!({ "fields": { "project": "taxes", "minutes": 10 } }), "closed to agents"),
        ("add_time", json!({ "fields": { "minutes": 10 } }), "for a task or for a project"),
        ("delete_time", json!({ "time": "nothing-here" }), "No time noted"),
    ] {
        let refused = call(&mut server, tool, arguments.clone());
        assert_eq!(refused["isError"], true, "{arguments}: {refused}");
        assert!(text(&refused).contains(said), "{arguments}: {}", text(&refused));
    }
    assert_eq!(sioul_core::timelog::sessions(), month, "nothing written");
    // Taken out, then put back by Undo.
    let gone = call(&mut server, "delete_time", json!({ "time": key }));
    assert_eq!(gone["isError"], false, "{gone}");
    assert!(stretch(&mut server, &key).is_none(), "taken out");
    assert!(said_about("Zz kept, plan the garden").put_back(), "Undo");
    assert!(stretch(&mut server, &key).is_some(), "back");
    call(&mut server, "delete_time", json!({ "time": key }));
    for uid in [first, second] {
        call(&mut server, "delete_task", json!({ "task": uid }));
    }
}

/// TODO 15w: the preset that puts a task to do among those started when its timer starts is
/// a row of the rules (`list_rules`, `preset:timer-marks-started`), on as shipped, with its
/// event, its action and its status, its name in words.
#[test]
fn the_timer_s_preset_is_listed_among_the_rules() {
    let _home = home_lock();
    home();
    let mut server = server();
    let listed = call(&mut server, "list_rules", json!({ "id": "preset:timer-marks-started" }));
    let preset = &listed["structuredContent"]["presets"][0];
    assert_eq!(
        (preset["preset"].as_str(), preset["on"].as_bool(), preset["runs"].as_str(), preset["when"]["event"].as_str(), preset["then"]["action"].as_str(), preset["then"]["with"]["status"].as_str()),
        (Some("timer-marks-started"), Some(true), Some("engine"), Some("timer-starts"), Some("set-status"), Some("in-process")),
        "{listed}"
    );
    assert!(preset["name"].as_str().is_some_and(|n| n.contains("timer")), "{preset}");
}

/// A session file that does not read (half written, a newer Sioul's) is
/// never written over by an agent's `timer start`, refused in plain words,
/// its bytes unchanged; `timer stop` sets it aside beside it, its bytes
/// kept, said in the window; a Start then goes through.
#[test]
fn an_agent_never_starts_over_a_session_that_does_not_read() {
    let _home = home_lock();
    home();
    let mut server = server();
    let uid = task(&mut server, "Zz unread, sort the papers", json!({}));
    let dir = sioul_core::timelog::folder();
    let file = sioul_core::timelog::running_path(&dir);
    let kept = std::fs::read(&file).ok();
    std::fs::create_dir_all(&dir).unwrap();
    let broken = "task = \"a\"\nstart = \"half written";
    std::fs::write(&file, broken).unwrap();
    let refused = call(&mut server, "timer", json!({ "action": "start", "task": uid }));
    assert_eq!(refused["isError"], true, "{refused}");
    assert!(text(&refused).contains("could not be read") && !text(&refused).contains("running.toml"), "plain words: {refused}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), broken, "never written over");
    let stopped = call(&mut server, "timer", json!({ "action": "stop" }));
    assert_eq!(stopped["isError"], false, "{stopped}");
    assert!(!file.exists(), "set aside");
    // Beside the time's folder, never in it (the sharing reads every file there as a month of sessions).
    let aside: Vec<std::path::PathBuf> = std::fs::read_dir(dir.parent().unwrap()).unwrap().filter_map(Result::ok).map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("time-running.unread-"))).collect();
    assert_eq!(aside.len(), 1, "{aside:?}");
    assert_eq!(std::fs::read_to_string(&aside[0]).unwrap(), broken, "its bytes kept");
    let started = call(&mut server, "timer", json!({ "action": "start", "task": uid }));
    assert_eq!(started["isError"], false, "{started}");
    call(&mut server, "timer", json!({ "action": "stop" }));
    for path in aside {
        let _ = std::fs::remove_file(path);
    }
    match kept {
        Some(bytes) => std::fs::write(&file, bytes).unwrap(),
        None => {
            let _ = std::fs::remove_file(&file);
        }
    }
}

/// The timer through `timer`, as its buttons work it: started on a task,
/// which the window's next pass then starts (preset B.16, never the agent's
/// call, TODO 15w); read whole through `time`'s `running`; paused,
/// resumed, extended; one timer at a time; stopped, the stretch noted with
/// where the person stopped; Undo of the stop puts the timer back.
#[test]
fn the_timer_is_worked_and_read_through_mcp() {
    let _home = home_lock();
    home();
    let mut server = server();
    let uid = task(&mut server, "Zz kept, write the letter", json!({}));
    let running = |server: &mut super::super::protocol::Server| call(server, "time", json!({}))["structuredContent"]["running"].clone();
    // Another test's timer, if any, stopped first: one at a time.
    if !running(&mut server).is_null() {
        call(&mut server, "timer", json!({ "action": "stop" }));
    }
    // A first pass marks when this device first ran phase 24: a start after it is the rules' (TODO 15w).
    let _ = super::rules_pass_as_the_window();
    let started = call(&mut server, "timer", json!({ "action": "start", "task": uid, "minutes": 20 }));
    assert_eq!(started["isError"], false, "{started}");
    let read = complete(&running(&mut server), "timer");
    assert_eq!((read["task"].as_str(), read["planned"].as_u64(), read["title"].as_str()), (Some(uid.as_str()), Some(20), Some("Zz kept, write the letter")), "{read:?}");
    let status = |server: &mut super::super::protocol::Server| call(server, "get_task", json!({ "task": uid }))["structuredContent"]["status"].as_str().map(str::to_string);
    assert_eq!(status(&mut server).as_deref(), Some("needs-action"), "the agent's call writes no status");
    // The window's or the phone's next pass: started by the preset B.16, as the window's Start puts it.
    let _ = super::rules_pass_as_the_window();
    assert_eq!(status(&mut server).as_deref(), Some("in-process"), "started at the next pass");
    let twice = call(&mut server, "timer", json!({ "action": "start", "task": uid }));
    assert!(twice["isError"] == true && text(&twice).contains("runs already"), "{twice}");
    assert_eq!(call(&mut server, "timer", json!({ "action": "pause" }))["isError"], false);
    assert!(!running(&mut server)["paused_at"].is_null(), "paused");
    assert_eq!(call(&mut server, "timer", json!({ "action": "resume" }))["isError"], false);
    assert!(running(&mut server)["paused_at"].is_null(), "going again");
    assert_eq!(call(&mut server, "timer", json!({ "action": "extend", "minutes": 10 }))["isError"], false);
    assert_eq!(running(&mut server)["planned"].as_u64(), Some(30), "ten more minutes");
    let stopped = call(&mut server, "timer", json!({ "action": "stop", "note": "up to the second page", "did": "wrote the first page" }));
    assert_eq!(stopped["isError"], false, "{stopped}");
    assert!(running(&mut server).is_null(), "stopped");
    let noted = sioul_core::timelog::sessions().into_iter().find(|s| s.task == uid).expect("the stretch noted");
    assert_eq!((noted.note.as_str(), noted.did.as_str(), noted.kind), ("up to the second page", "wrote the first page", Some(sioul_core::timelog::Kind::Measured)), "where the person stopped and what was done, each in its place (16z)");
    // « Où j'en étais » read as the task's own field, as its card says it.
    let read = call(&mut server, "get_task", json!({ "task": uid }));
    assert_eq!(read["structuredContent"]["fields"]["stopped"].as_str(), Some("up to the second page"), "{read}");
    // The person's time kept from agents (the `time` row off): a stretch's note is time's, given nowhere.
    let closed = home().root.join("config/sioul/timer-time-off.toml");
    write_config_with(&closed, &std::fs::read_to_string(&home().config).unwrap(), "mcp.reach.time", "\"off\"");
    let mut kept = super::super::protocol::Server::new(&closed, "en");
    let read = call(&mut kept, "get_task", json!({ "task": uid }));
    assert_eq!(read["structuredContent"]["fields"]["stopped"].as_str(), Some(""), "{read}");
    assert!(!read.to_string().contains("up to the second page"), "{read}");
    drop(kept);
    let _ = std::fs::remove_file(closed);
    assert!(said_about("stopped the timer on “Zz kept, write the letter”").put_back(), "Undo");
    assert!(!running(&mut server).is_null(), "the timer back");
    assert!(!sioul_core::timelog::sessions().iter().any(|s| s.task == uid), "and the stretch gone");
    call(&mut server, "timer", json!({ "action": "stop" }));
    let nothing = call(&mut server, "timer", json!({ "action": "pause" }));
    assert!(nothing["isError"] == true && text(&nothing).contains("No timer runs"), "{nothing}");
    for stretch in sioul_core::timelog::sessions().into_iter().filter(|s| s.task == uid) {
        let _ = sioul_core::timelog::remove_in(&sioul_core::timelog::folder(), &[stretch.key()]);
    }
    call(&mut server, "delete_task", json!({ "task": uid }));
}

/// R91-1: where the rules' engine does not follow a start (here, a start before
/// this device first ran phase 24), the agent's `timer start` moves its task to
/// do among those started itself, in the agent's Undo, as the window's Start
/// does; the pass after it leaves it alone (a start before the phase is never
/// the engine's), and Undo puts both the timer and the task back.
#[test]
fn an_agent_s_start_moves_the_task_itself_where_the_engine_does_not() {
    let _home = home_lock();
    home();
    let mut server = server();
    let uid = task(&mut server, "Zz kept, call the plumber", json!({}));
    if !call(&mut server, "time", json!({}))["structuredContent"]["running"].is_null() {
        call(&mut server, "timer", json!({ "action": "stop" }));
    }
    let status = |server: &mut super::super::protocol::Server| call(server, "get_task", json!({ "task": uid }))["structuredContent"]["status"].as_str().map(str::to_string);
    // This device has not run phase 24 yet: its moment is written by the first pass.
    let _ = std::fs::remove_file(sioul_core::config::state_dir().join("rules").join(format!("presets-since-{}", sioul_core::wiring::declare::TIMER)));
    let started = call(&mut server, "timer", json!({ "action": "start", "task": uid }));
    assert_eq!(started["isError"], false, "{started}");
    assert_eq!(status(&mut server).as_deref(), Some("in-process"), "moved in the agent's call itself");
    // The first pass marks phase 24 after the start: the engine leaves this start to the module.
    let pass = super::rules_pass_as_the_window();
    assert!(!pass.done.iter().any(|d| d.act.wrote && d.act.result.ends_with(&uid)), "the engine writes nothing more");
    assert!(said_about("started the timer on “Zz kept, call the plumber”").put_back(), "Undo");
    assert!(call(&mut server, "time", json!({}))["structuredContent"]["running"].is_null(), "the timer gone");
    assert_eq!(status(&mut server).as_deref(), Some("needs-action"), "the task back to do");
    call(&mut server, "delete_task", json!({ "task": uid }));
}

/// The tasks in the background through `timer` and `time` (TODO 15p): the
/// task in hand put in the background, its session noted and the timer
/// free; read whole through `time`'s `background`, every field of the table;
/// every field written through `fields` and read back; ten more minutes; an
/// agent's words, cut to one line; back in hand, the timer started on it and
/// its stretch read whole through `background_stretches`, every field written
/// through `stretch_fields`; never a session, never added to the time noted.
/// Undo of the return puts the background back. Asking for a task not in the
/// background is refused.
#[test]
fn every_field_of_the_background_is_read_and_written_through_mcp() {
    let _home = home_lock();
    home();
    let mut server = server();
    let uid = task(&mut server, "Zz kept, wait for the build", json!({}));
    let read = |server: &mut super::super::protocol::Server| call(server, "time", json!({}))["structuredContent"].clone();
    if !read(&mut server)["running"].is_null() {
        call(&mut server, "timer", json!({ "action": "stop" }));
    }
    assert_eq!(call(&mut server, "timer", json!({ "action": "start", "task": uid, "minutes": 0 }))["isError"], false);
    let put = call(&mut server, "timer", json!({ "action": "background", "minutes": 15, "note": "the build runs" }));
    assert_eq!(put["isError"], false, "{put}");
    let now = read(&mut server);
    assert!(now["running"].is_null(), "nothing in hand: {now}");
    let entry = now["background"].as_array().unwrap().iter().find(|b| b["task"] == uid.as_str()).map(|b| complete(b, "background")).expect("in the background");
    assert_eq!((entry["line"].as_str(), entry["title"].as_str()), (Some("the build runs"), Some("Zz kept, wait for the build")), "{entry:?}");
    let since = entry["since"].as_i64().unwrap();
    assert!(entry["back_at"].as_i64().is_some_and(|at| (at - since - 15 * 60).abs() <= 2), "{entry:?}");
    assert!(sioul_core::timelog::sessions().iter().any(|s| s.task == uid), "the time in hand noted");
    // Every field written through `fields`, and read back.
    let mut written = Map::new();
    written.insert("since".into(), json!(since - 60));
    written.insert("back_at".into(), json!(since + 1800));
    written.insert("line".into(), json!("the second test runs"));
    written.insert("planned".into(), json!(12));
    written.insert("asks".into(), json!("Two tests failed"));
    written.insert("waits".into(), json!("zz-the-first-half"));
    written.insert("asked_by".into(), json!("agent"));
    written.insert("asked_at".into(), json!(since + 30));
    every_writable_field_in("background", &written, &[]);
    let changed = call(&mut server, "timer", json!({ "action": "background", "task": uid, "fields": Value::Object(written.clone()) }));
    assert_eq!(changed["isError"], false, "{changed}");
    let entry = read(&mut server)["background"].as_array().unwrap().iter().find(|b| b["task"] == uid.as_str()).map(|b| complete(b, "background")).unwrap();
    reads_as_written(&entry, &written, "a task in the background");
    // Ten more minutes, then an agent's words on one line.
    assert_eq!(call(&mut server, "timer", json!({ "action": "more", "task": uid }))["isError"], false);
    let asked = call(&mut server, "timer", json!({ "action": "ask", "task": uid, "words": "Sioul needs you:\n2 decisions to take" }));
    assert_eq!(asked["isError"], false, "{asked}");
    let entry = &asked["structuredContent"]["background"];
    assert_eq!((entry["asks"].as_str(), entry["asked_by"].as_str()), (Some("Sioul needs you: 2 decisions to take"), Some("agent")), "{entry}");
    let other = task(&mut server, "Zz kept, never in the background", json!({}));
    let refused = call(&mut server, "timer", json!({ "action": "ask", "task": other, "words": "Come" }));
    assert!(refused["isError"] == true && text(&refused).contains("not in the background"), "{refused}");
    // Back in hand: the timer on it, its stretch kept apart from the time noted.
    let back = call(&mut server, "timer", json!({ "action": "back", "task": uid }));
    assert_eq!(back["isError"], false, "{back}");
    let now = read(&mut server);
    assert_eq!(now["running"]["task"].as_str(), Some(uid.as_str()));
    assert!(now["background"].as_array().unwrap().iter().all(|b| b["task"] != uid.as_str()));
    let stretch = now["background_stretches"].as_array().unwrap().iter().find(|b| b["task"] == uid.as_str()).map(|b| complete(b, "background-stretch")).expect("its stretch");
    assert_eq!(stretch["ended"].as_str(), Some("hand"));
    assert!(sioul_core::timelog::sessions().iter().filter(|s| s.task == uid).all(|s| s.start != stretch["start"].as_i64().unwrap()), "never a session");
    // Every field of the stretch written through `stretch_fields`, and read back.
    let id = stretch["id"].as_str().unwrap().to_string();
    let mut corrected = Map::new();
    corrected.insert("task".into(), json!(uid));
    corrected.insert("start".into(), json!(since - 120));
    corrected.insert("minutes".into(), json!(20));
    corrected.insert("ended".into(), json!("left"));
    corrected.insert("corrected".into(), json!(true));
    every_writable_field_in("background-stretch", &corrected, &[]);
    let fixed = call(&mut server, "timer", json!({ "action": "stretch", "stretch": id, "stretch_fields": Value::Object(corrected.clone()) }));
    assert_eq!(fixed["isError"], false, "{fixed}");
    reads_as_written(&complete(&fixed["structuredContent"]["stretch"], "background-stretch"), &corrected, "a stretch in the background");
    // Undo of the stretch's change, then of the return: in the background again, nothing in hand.
    assert!(said_about("changed the time “Zz kept, wait for the build” spent in the background").put_back(), "Undo");
    assert!(said_about("took “Zz kept, wait for the build” back in hand").put_back(), "Undo");
    let now = read(&mut server);
    assert!(now["background"].as_array().unwrap().iter().any(|b| b["task"] == uid.as_str()) && now["running"].is_null(), "{now}");
    assert_eq!(call(&mut server, "timer", json!({ "action": "leave", "task": uid }))["isError"], false);
    for stretch in sioul_core::timelog::sessions().into_iter().filter(|s| s.task == uid) {
        let _ = sioul_core::timelog::remove_in(&sioul_core::timelog::folder(), &[stretch.key()]);
    }
    let _ = sioul_core::background::change_in(&sioul_core::timelog::folder(), |bg| {
        bg.stretches.retain(|_, s| s.task != uid);
        Ok(())
    });
    for done in [uid, other] {
        call(&mut server, "delete_task", json!({ "task": done }));
    }
}

/// Every field of a routine: refused through MCP outside the sealed store,
/// nothing written; on a configuration of the test's own, through the same
/// functions, a routine added, read whole through `routines`, every field
/// changed and read back, Undo putting the file back, then taken out and
/// put back; a step opening a task kept from agents, no title, no minutes,
/// and its id, refused.
#[test]
fn every_field_of_a_routine_is_read_and_written_through_mcp() {
    use super::super::routines::{asked, routines, written};
    use super::super::tools::Args;
    let _home = home_lock();
    let home = home();
    let mut server = server();
    let sample = json!({ "title": "Zz kept morning", "auto": true, "step": [{ "title": "Water", "minutes": 5 }, { "title": "Open the Porch", "minutes": 10, "open": "porch" }] });
    let refused = call(&mut server, "add_routine", json!({ "fields": sample }));
    assert!(refused["isError"] == true && text(&refused).contains("no sealed store"), "{refused}");
    let path = home.root.join("config/sioul/config-routines.toml");
    write_config_with(&path, &std::fs::read_to_string(&home.config).unwrap(), "language", "\"en\"");
    let listed = |path: &std::path::Path| routines(&session_on(path), &Args::of(&Map::new())).unwrap().data["routines"].as_array().cloned().unwrap_or_default();
    let made = asked(&session_on(&path), None, Some(sample.as_object().unwrap())).unwrap().expect("a change");
    assert!(written(&path, &made).unwrap().is_some(), "written, said");
    let all = listed(&path);
    assert_eq!(all.len(), 1, "{all:?}");
    let read = complete(&all[0]["fields"], "routine");
    assert_eq!((read["id"].as_str(), read["auto"].as_bool()), (Some("zz-kept-morning"), Some(true)), "{read:?}");
    reads_as_written(&read, sample.as_object().unwrap(), "the routine");
    // Every field written, at once.
    let changed = json!({ "title": "Zz kept evening", "auto": false, "step": [{ "title": "Close the windows", "minutes": 3 }] });
    let changed = changed.as_object().unwrap().clone();
    every_writable_field_in("routine", &changed, &[]);
    let added = std::fs::read_to_string(&path).unwrap();
    let change = asked(&session_on(&path), Some("zz-kept-morning"), Some(&changed)).unwrap().expect("a change");
    let line = written(&path, &change).unwrap().expect("said");
    let again = complete(&listed(&path)[0]["fields"], "routine");
    reads_as_written(&again, &changed, "the routine changed");
    assert_eq!(again["id"].as_str(), Some("zz-kept-morning"), "its id stays");
    assert!(asked(&session_on(&path), Some("zz-kept-morning"), Some(&again)).unwrap().is_none(), "the whole record given back changes nothing");
    assert!(said_about(&line).put_back(), "Undo");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), added, "put back");
    // Refused, nothing written.
    for (fields, said) in [
        (json!({ "id": "other" }), "is read only"),
        (json!({ "title": " " }), "A name, please"),
        (json!({ "step": [] }), "One step a line"),
        (json!({ "step": [{ "title": "Pay", "minutes": 5, "open": "sioul:task/zeugma-pay" }] }), "a task an agent may see"),
        (json!({ "step": [{ "title": "Rest", "minutes": 0 }] }), "from 1 to 600"),
    ] {
        match asked(&session_on(&path), Some("zz-kept-morning"), Some(fields.as_object().unwrap())) {
            Err(e) => assert!(e.contains(said), "{fields}: {e}"),
            Ok(_) => panic!("{fields}: not refused"),
        }
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), added, "nothing written");
    // Taken out, then put back by Undo.
    let gone = asked(&session_on(&path), Some("zz-kept-morning"), None).unwrap().expect("a change");
    let line = written(&path, &gone).unwrap().expect("said");
    assert!(listed(&path).is_empty(), "taken out");
    assert!(said_about(&line).put_back(), "Undo");
    assert_eq!(listed(&path).len(), 1, "back");
    let _ = std::fs::remove_file(&path);
}

/// Chores-routines R7 through MCP: a sequence added the old way is a routine at once (a task
/// « quand je veux » whose checklist is its steps), its entry marked, no longer among the
/// sequences; `routines` lists it among `tasks` with its steps and the sequence it came from;
/// update_routine and call_routine reach it by its address, delete_routine takes it out.
#[test]
fn a_sequence_added_the_old_way_is_a_routine() {
    use super::super::routines::{add_converted, asked, routines};
    use super::super::tools::Args;
    let _home = home_lock();
    let home = home();
    let mut server = server();
    let path = home.root.join("config/sioul/config-r7.toml");
    write_config_with(&path, &std::fs::read_to_string(&home.config).unwrap(), "language", "\"en\"");
    let sample = json!({ "title": "Zz r7 morning", "auto": true, "step": [{ "title": "Water", "minutes": 5 }, { "title": "Open the Porch", "minutes": 10, "open": "porch" }] });
    let made = asked(&session_on(&path), None, Some(sample.as_object().unwrap())).unwrap().expect("a change");
    let (said, uri) = add_converted(&session_on(&path), &path, made.clone()).unwrap();
    assert!(said.is_some(), "written");
    let uri = uri.expect("a routine");
    assert_eq!(uri, "sioul:task/sioul-sequence-zz-r7-morning");
    // Marked in its entry and in `[sequences]`, in one write with it (review 24 R24-5, R24-3).
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("converted = \"sioul-sequence-zz-r7-morning\""), "{text}");
    assert_eq!(sioul_core::routines::states_of(&text).get(&made.id).map(String::as_str), Some(sioul_core::routines::CONVERTED));
    // Its id names the routine for update_routine (review 24 R24-7).
    let ask = json!({ "routine": made.id, "fields": { "title": "Zz r7 morning by id" } });
    let by_id = super::super::routines::update_routine(&session_on(&path), &Args::of(ask.as_object().unwrap()));
    assert!(by_id.is_ok(), "{:?}", by_id.err());
    let routine = sioul_core::routines::read_from(&path).unwrap().into_iter().find(|r| r.id == made.id).unwrap();
    assert_eq!(routine.title, "Zz r7 morning", "the hidden entry left as it was: the task was changed");
    let listed = routines(&session_on(&path), &Args::of(&Map::new())).unwrap().data;
    assert!(listed["routines"].as_array().unwrap().is_empty(), "no longer a sequence: {listed}");
    let task = listed["tasks"].as_array().unwrap().iter().find(|t| t["uri"] == uri.as_str()).cloned().unwrap_or_else(|| panic!("{listed}"));
    assert_eq!((task["auto"].clone(), task["state"].clone(), task["sequence"].clone()), (json!(true), json!("resting"), json!(made.id)), "{task}");
    assert_eq!(task["steps"][1], json!({ "title": "Open the Porch", "minutes": 10, "open": "porch" }));
    let renamed = call(&mut server, "update_routine", json!({ "routine": uri, "fields": { "title": "Zz r7 mornings" } }));
    assert_eq!(renamed["isError"], false, "{renamed}");
    let called = call(&mut server, "call_routine", json!({ "task": uri }));
    assert_eq!(called["structuredContent"]["changed"], true, "{called}");
    let gone = call(&mut server, "delete_routine", json!({ "routine": uri }));
    assert_eq!(gone["isError"], false, "{gone}");
    let _ = std::fs::remove_file(&path);
}

/// Every field of a reminder (an event's, before it): read whole through
/// `reminders`, each computed field read only, with its reason; its mark of
/// told written through `update_reminder`, as the window marks one told,
/// and taken off by Undo.
#[test]
fn every_field_of_a_reminder_is_read_and_its_mark_written_through_mcp() {
    let _home = home_lock();
    home();
    let mut server = server();
    let day = sioul_core::zone::now().date().checked_add(3.days()).unwrap();
    let made = call(&mut server, "add_event", json!({ "title": "Zz kept, choir rehearsal", "start": format!("{day}T10:00"), "end": format!("{day}T11:00"), "fields": { "projects": ["zz-fields"] } }));
    assert_eq!(made["isError"], false, "{made}");
    let about = made["structuredContent"]["uri"].as_str().unwrap().to_string();
    let find = |server: &mut super::super::protocol::Server| {
        let read = call(server, "reminders", json!({ "days": 30 }));
        read["structuredContent"]["reminders"].as_array().unwrap().iter().find(|r| r["about"] == about.as_str()).map(|r| complete(&r["fields"], "reminder")).unwrap_or_else(|| panic!("no reminder about {about}: {read}"))
    };
    let read = find(&mut server);
    assert_eq!((read["told"].as_bool(), read["about"].as_str()), (Some(false), Some(about.as_str())), "{read:?}");
    assert!(read["title"].as_str().is_some_and(|t| t.contains("Zz kept, choir rehearsal")) || read["body"].as_str().is_some_and(|t| t.contains("Zz kept, choir rehearsal")), "{read:?}");
    let key = read["key"].as_str().unwrap().to_string();
    let later = format!("{day}T09:30");
    every_writable_field_in("reminder", &Map::from_iter([("told".to_string(), json!(true)), ("state".to_string(), json!("done")), ("later_until".to_string(), json!(later))]), &[]);
    assert_eq!((read["state"].as_str(), read["source"].as_str(), read["how"].as_str(), read["held_in"].as_str(), read["preset"].as_str(), read["later_until"].as_str()), (Some("waiting"), Some("preset"), Some("tell"), Some("preset"), Some("time-to-leave"), Some("")), "{read:?}");
    for (fields, said) in [(json!({ "title": "Another" }), "is read only"), (json!({ "at": 0 }), "is read only"), (json!({ "target": "x" }), "takes no field")] {
        let refused = call(&mut server, "update_reminder", json!({ "reminder": key, "fields": fields }));
        assert!(refused["isError"] == true && text(&refused).contains(said), "{fields}: {refused}");
    }
    assert!(call(&mut server, "update_reminder", json!({ "reminder": "nothing", "fields": { "told": true } }))["isError"] == true);
    let told = call(&mut server, "update_reminder", json!({ "reminder": key, "fields": { "told": true } }));
    assert_eq!(told["isError"], false, "{told}");
    assert_eq!(find(&mut server)["told"].as_bool(), Some(true), "told");
    let whole = find(&mut server);
    let same = call(&mut server, "update_reminder", json!({ "reminder": key, "fields": whole }));
    assert_eq!(same["structuredContent"]["changed"], false, "the whole record given back changes nothing: {same}");
    assert!(said_about("as told").put_back(), "Undo");
    assert_eq!(find(&mut server)["told"].as_bool(), Some(false), "not told again");
    // Done, then put off, then said again: each for every device, read back.
    let done = call(&mut server, "update_reminder", json!({ "reminder": key, "fields": { "state": "done" } }));
    assert_eq!(done["structuredContent"]["state"], "done", "{done}");
    assert_eq!(find(&mut server)["state"].as_str(), Some("done"));
    let put_off = call(&mut server, "update_reminder", json!({ "reminder": key, "fields": { "later_until": later } }));
    assert_eq!(put_off["structuredContent"]["state"], "later", "{put_off}");
    let read = find(&mut server);
    assert_eq!((read["state"].as_str(), read["later_until"].as_str()), (Some("later"), Some(later.as_str())), "{read:?}");
    assert!(call(&mut server, "update_reminder", json!({ "reminder": key, "fields": { "state": "later", "later_until": "" } }))["isError"] == true, "later needs its moment");
    assert!(call(&mut server, "update_reminder", json!({ "reminder": key, "fields": { "state": "over" } }))["isError"] == true, "over is its thing's");
    // Put off, it is not told: `told: false` changes nothing; `state: "again"` takes the words back.
    let same = call(&mut server, "update_reminder", json!({ "reminder": key, "fields": { "told": false } }));
    assert_eq!(same["structuredContent"]["changed"], false, "{same}");
    let again = call(&mut server, "update_reminder", json!({ "reminder": key, "fields": { "state": "again" } }));
    assert_eq!(again["structuredContent"]["state"], "waiting", "{again}");
    call(&mut server, "delete_event", json!({ "event": about }));
}

/// A reminder its own module keeps (design §14, step 4): a paper letter
/// waiting with a deadline is listed with the others, shown and never told,
/// an instance of `letter-deadline`; `update_reminder`'s "done" is the
/// Porch's own word, said for every device, with Undo; told and later are
/// refused, nothing written.
#[test]
fn a_porch_row_is_a_reminder_whose_done_is_the_porch_s_word() {
    let _home = home_lock();
    home();
    let mut server = server();
    let inbox = super::drop_box("reminder-letter");
    std::fs::write(inbox.join("deadline.pdf"), b"%PDF deadline").unwrap();
    let today = sioul_core::zone::now().date();
    let deadline = today.checked_add(5.days()).unwrap();
    let added = call(&mut server, "add_letter", json!({ "file": inbox.join("deadline.pdf").display().to_string(), "sender": "Zz kept, water board", "date": today.to_string(), "deadline": deadline.to_string(), "project": "zz-fields" }));
    assert_ne!(added["isError"], true, "{added}");
    let letter = added["structuredContent"]["letter"].as_str().unwrap_or_else(|| panic!("{added}")).to_string();
    // What the agent gave is marked as its, the rest as read.
    let kept = complete(&call(&mut server, "get_letter", json!({ "letter": letter }))["structuredContent"]["fields"], "letter");
    assert_eq!((&kept["by_agent"], &kept["said"]), (&json!(["sender", "dated", "deadline"]), &json!([])), "{kept:?}");
    let find = |server: &mut super::super::protocol::Server| {
        let read = call(server, "reminders", json!({ "days": 30 }));
        read["structuredContent"]["reminders"].as_array().unwrap().iter().find(|r| r["about"] == letter.as_str()).map(|r| complete(&r["fields"], "reminder")).unwrap_or_else(|| panic!("no reminder about {letter}: {read}"))
    };
    let read = find(&mut server);
    assert_eq!((read["kind"].as_str(), read["how"].as_str(), read["preset"].as_str(), read["state"].as_str(), read["title"].as_str()), (Some("letter"), Some("show"), Some("letter-deadline"), Some("due"), Some("Zz kept, water board")), "{read:?}");
    let key = read["key"].as_str().unwrap().to_string();
    for fields in [json!({ "told": true }), json!({ "later_until": format!("{deadline}T09:00") })] {
        let refused = call(&mut server, "update_reminder", json!({ "reminder": key, "fields": fields }));
        assert!(refused["isError"] == true && text(&refused).contains("Nothing was changed"), "{fields}: {refused}");
    }
    assert_eq!(find(&mut server)["state"].as_str(), Some("due"), "nothing written");
    let done = call(&mut server, "update_reminder", json!({ "reminder": key, "fields": { "state": "done" } }));
    assert_eq!((done["isError"].as_bool(), done["structuredContent"]["state"].as_str()), (Some(false), Some("done")), "{done}");
    assert_eq!(find(&mut server)["state"].as_str(), Some("done"), "the Porch's word, read back");
    let states = sioul_core::notices::States::read(&sioul_core::notices::folder());
    assert_eq!(states.of(&key, sioul_core::notices::State::default()).mark, sioul_core::notices::Mark::Done, "said on the Porch, for every device");
    assert!(said_about("Zz kept, water board").put_back(), "Undo");
    assert_eq!(find(&mut server)["state"].as_str(), Some("due"), "taken back");
}

/// Every field of a project, on a projects' file of the test's own: added
/// through `add_project` (open to agents, as a new project is), read whole
/// through `get_project`, every field written changed through
/// `update_project` and read back, Undo putting the file back; the person's
/// switch, a project closed to agents, a route making no model of its,
/// refused, nothing written.
#[test]
fn every_field_of_a_project_is_read_and_written_through_mcp() {
    let _home = home_lock();
    let home = home();
    let store = home.root.join("store-kept-projects");
    std::fs::create_dir_all(&store).unwrap();
    let file = store.join("sioul-projects.toml");
    std::fs::write(&file, "# The test's own\n[[project]]\nid = \"secret\"\ntitle = \"Kept project\"\n").unwrap();
    let config = home.root.join("config/sioul/config-kept-projects.toml");
    write_config_with(&config, &std::fs::read_to_string(&home.config).unwrap(), "case_store", &format!("\"{}\"", store.display().to_string().replace('\\', "\\\\")));
    let mut server = super::super::protocol::Server::new(&config, "en");
    let sample = json!({ "title": "Community garden", "client": "Neighbours' club", "files": ["garden/"], "models": [{ "id": "", "name": "Order seeds", "list": "", "prefix": "Order:", "business_days": 3, "estimate": 20, "supplies": [] }] });
    let added = call(&mut server, "add_project", json!({ "fields": sample }));
    assert_eq!(added["isError"], false, "{added}");
    let id = added["structuredContent"]["project"].as_str().unwrap().to_string();
    assert_eq!(id, "community-garden");
    let read = complete(&call(&mut server, "get_project", json!({ "project": id }))["structuredContent"]["fields"], "project");
    assert_eq!((read["title"].as_str(), read["ai"].as_bool(), read["files"].clone(), read["models"][0]["id"].as_str()), (Some("Community garden"), Some(true), json!(["garden/"]), Some("order-seeds")), "{read:?}");
    assert!(read["created"].as_str().is_some_and(|c| c.parse::<jiff::Timestamp>().is_ok()), "a new project says when it was made: {read:?}");
    assert!(said_about("added the project “Community garden”").files.iter().any(|f| f.path.ends_with("sioul-projects.toml")), "said with Undo");
    // Every field written, at once.
    let mut changed = json!({
        "title": "Community garden, spring",
        "kind": "project",
        "status": "waiting",
        "client": "The garden club",
        "rate": 30.5,
        "budget": "home",
        "area": "admin+personal",
        // Where things stand (projects-resume): said by hand, its main note one open to agents.
        "outcome": "The beds are planted.",
        "waiting_for": "The council's answer",
        "look_again": "2027-03-01",
        "record": "garden/plan.md",
        "helper": "",
        "dossier_parts": "steps+papers",
        // When it was made and last changed (the views redesign's sorts): as given, an import's dates.
        "created": "2024-03-01",
        "changed": "2025-01-02T10:00:00Z",
        "files": ["garden/plan.md", "seeds/"],
        "models": [{ "id": "order-seeds", "name": "Order the seeds", "list": "", "prefix": "Seeds:", "business_days": 2, "estimate": 15, "supplies": [] }],
    });
    changed["routes"] = json!([{ "from_domains": ["seeds.example"], "from_addresses": [], "subject_contains": ["Order"], "text_contains": [], "attachment_contains": [], "makes": "order-seeds" }]);
    let changed = changed.as_object().unwrap().clone();
    every_writable_field_in("project", &changed, &[]);
    let before = std::fs::read_to_string(&file).unwrap();
    let answer = call(&mut server, "update_project", json!({ "project": id, "fields": changed }));
    assert_eq!(answer["isError"], false, "{answer}");
    let again = complete(&call(&mut server, "get_project", json!({ "project": id }))["structuredContent"]["fields"], "project");
    for (key, value) in &changed {
        if key == "routes" {
            let route = &again["routes"][0];
            assert_eq!((route["from_domains"].clone(), route["subject_contains"].clone(), route["makes"].as_str()), (json!(["seeds.example"]), json!(["Order"]), Some("order-seeds")), "{again:?}");
            assert!(route["id"].as_str().is_some_and(|i| !i.is_empty()), "a new route takes an id");
        } else {
            assert_eq!(&again[key.as_str()], value, "the project's {key} reads back otherwise");
        }
    }
    // A route kept a route by the routes' fold's Undo says so (`stays`, read only): given back, nothing changes.
    let route = again["routes"][0]["id"].as_str().unwrap().to_string();
    sioul_core::projects::keep_routes(&file, &[(id.clone(), route.clone())], true).unwrap();
    let again = complete(&call(&mut server, "get_project", json!({ "project": id }))["structuredContent"]["fields"], "project");
    assert_eq!(again["routes"][0]["stays"], json!(true), "{again:?}");
    let same = call(&mut server, "update_project", json!({ "project": id, "fields": again }));
    assert_eq!(same["structuredContent"]["changed"], false, "the whole record given back changes nothing: {same}");
    assert!(sioul_core::projects::ProjectStore::load(&store).unwrap().projects.iter().flat_map(|p| &p.routes).all(|r| r.stays), "the mark kept");
    // The mark taken off again, so that the file is as the agent left it: its Undo puts back only such a file.
    sioul_core::projects::keep_routes(&file, &[(id.clone(), route)], false).unwrap();
    assert!(said_about("changed the project “Community garden, spring”").put_back(), "Undo");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before, "put back");
    // Refused, nothing written.
    for (project, fields, said) in [
        ("community-garden", json!({ "ai": false }), "is read only"),
        ("community-garden", json!({ "id": "other" }), "is read only"),
        ("community-garden", json!({ "kind": "hobby" }), "“kind” is"),
        ("community-garden", json!({ "status": "someday" }), "“status” is"),
        ("community-garden", json!({ "files": ["../elsewhere.md"] }), "in the notes folder"),
        ("community-garden", json!({ "routes": [{ "from_domains": ["shop.example"], "makes": "nothing-such" }] }), "one of the project's models"),
        ("community-garden", json!({ "title": "" }), "has a title"),
        ("secret", json!({ "title": "Opened" }), "closed to agents"),
    ] {
        let refused = call(&mut server, "update_project", json!({ "project": project, "fields": fields }));
        assert!(refused["isError"] == true && text(&refused).contains(said), "{project} {fields}: {refused}");
    }
    assert!(call(&mut server, "get_project", json!({ "project": "secret" }))["isError"] == true, "a closed project is not read");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before, "nothing written");
    let _ = std::fs::remove_dir_all(&store);
    let _ = std::fs::remove_file(&config);
}

/// Every field of a calendar: one made on this device only through
/// `add_calendar`, under the name given (none refused: no server resource
/// without a name the person typed); read whole through `agenda_settings`;
/// its name and colour changed through `update_calendar`, Undo putting its
/// folder back; what the person says of it refused through MCP outside the
/// sealed store, and written on a configuration of the test's own, every
/// field, read back, Undo putting the file back; the other parent found by
/// name, as the window finds them; an agenda made someone's naming no one,
/// as the window allows, said kept from agents, and refused as kept after.
#[test]
fn every_field_of_a_calendar_is_read_and_written_through_mcp() {
    use super::super::calendars::update_calendar_with;
    use super::super::tools::Args;
    // The shared home first, then the household's store, compared byte for byte below.
    let _home = home_lock();
    let _persons = super::persons_lock();
    let home = home();
    let mut server = server();
    let count = || sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).len();
    let before = count();
    for (arguments, said) in [(json!({ "name": "  ", "account": "local" }), "the name the person typed"), (json!({ "name": "Zz kept", "account": "nowhere" }), "That account holds no agendas"), (json!({ "account": "local" }), "needs “name”")] {
        let refused = call(&mut server, "add_calendar", arguments.clone());
        assert!(refused["isError"] == true && text(&refused).contains(said), "{arguments}: {refused}");
    }
    assert_eq!(count(), before, "nothing made");
    let made = call(&mut server, "add_calendar", json!({ "name": "Zz kept agenda", "account": "local", "colour": "#336699" }));
    assert_eq!(made["isError"], false, "{made}");
    let place = made["structuredContent"]["calendar"].as_str().unwrap().to_string();
    let read_from = |server: &mut super::super::protocol::Server| {
        let listed = call(server, "agenda_settings", json!({ "action": "list" }));
        listed["structuredContent"]["agendas"].as_array().unwrap().iter().find(|a| a["agenda"] == place.as_str()).map(|a| complete(&a["fields"], "calendar")).unwrap_or_else(|| panic!("{place} not listed: {listed}"))
    };
    let read = read_from(&mut server);
    assert_eq!((read["display_name"].as_str(), read["colour"].as_str(), read["kept"].as_str(), read["place"].as_str()), (Some("Zz kept agenda"), Some("#336699"), Some(""), Some(place.as_str())), "{read:?}");
    // Its name and colour, in its folder.
    let folder = Map::from_iter([("display_name".to_string(), json!("Zz kept agenda, renamed")), ("colour".to_string(), json!("#aa3300"))]);
    let answer = call(&mut server, "update_calendar", json!({ "calendar": place, "fields": folder }));
    assert_eq!(answer["isError"], false, "{answer}");
    reads_as_written(&read_from(&mut server), &folder, "the calendar's folder");
    assert!(said_about("changed the agenda “Zz kept agenda”").put_back(), "Undo");
    let back = read_from(&mut server);
    assert_eq!((back["display_name"].as_str(), back["colour"].as_str()), (Some("Zz kept agenda"), Some("#336699")), "after Undo");
    // What the person says of it: refused outside the sealed store, nothing written.
    let refused = call(&mut server, "update_calendar", json!({ "calendar": place, "fields": { "display_name": "Never", "area": "work" } }));
    assert!(refused["isError"] == true && text(&refused).contains("no sealed store"), "{refused}");
    assert_eq!(read_from(&mut server)["display_name"].as_str(), Some("Zz kept agenda"), "nothing written");
    // Written on a configuration of the test's own: first what any agenda says, then a child's.
    let path = home.root.join("config/sioul/config-kept-agendas.toml");
    write_config_with(&path, &std::fs::read_to_string(&home.config).unwrap(), "language", "\"en\"");
    let update_at = |at: &str, path: &std::path::Path, fields: &Value| {
        let arguments = json!({ "calendar": at, "fields": fields });
        let owned = path.to_path_buf();
        update_calendar_with(&session_on(path), &Args::of(arguments.as_object().unwrap()), move |_| Ok(owned))
    };
    let update = |path: &std::path::Path, fields: &Value| update_at(&place, path, fields);
    // A child's agenda and the child it names, in one change, as Agenda ⚙'s card says them.
    let own = json!({ "whose": "child", "person": "sioul:person/p-tilda", "area": "admin", "reaches": "outside-work", "access": "read", "titles": "shown", "plan": "no", "what_comes": "no", "busy_time": "no" });
    update(&path, &own).unwrap();
    let written = std::fs::read_to_string(&path).unwrap();
    // The other parent by a name the household has already (the window finds that person, or makes one).
    let child = json!({ "parent": "Odile", "parent_address": "odile@example.net", "parent_answers": "mail", "holders": { "dentist": "other", "school": "me" } });
    let household = std::fs::read_to_string(sioul_core::persons::Persons::default_path()).ok();
    update(&path, &child).unwrap();
    let read = |path: &std::path::Path| {
        let session = session_on(path);
        let listed = super::super::settings::agenda_settings(&session, &Args::of(json!({ "action": "list" }).as_object().unwrap())).unwrap();
        listed.data["agendas"].as_array().unwrap().iter().find(|a| a["agenda"] == place.as_str()).map(|a| complete(&a["fields"], "calendar")).unwrap()
    };
    let now = read(&path);
    let mut every = own.as_object().unwrap().clone();
    every.extend(child.as_object().unwrap().clone());
    every.insert("display_name".into(), json!("Zz kept agenda"));
    every.insert("colour".into(), json!("#336699"));
    // Apart: the child's other parent as a person (the fixture has none open to agents; refused below).
    // And whose it is in one word (owner), over whose and person: its own test (`an_agenda_s_owner_is_read_and_written_through_mcp`).
    every_writable_field_in("calendar", &every, &["parent_person", "owner"]);
    for (key, value) in child.as_object().unwrap().iter().chain(own.as_object().unwrap()) {
        let expected = match key.as_str() {
            "person" => json!("p-tilda"),
            _ => value.clone(),
        };
        assert_eq!(now[key.as_str()], expected, "the calendar's {key} reads back otherwise: {now:?}");
    }
    assert_eq!(now["parent_person"].as_str(), Some("p-odile"), "the other parent found by name, as the window finds them");
    assert_eq!(std::fs::read_to_string(sioul_core::persons::Persons::default_path()).ok(), household, "no one made: the household knew that name");
    assert!(said_about("changed the agenda “Zz kept agenda”").put_back(), "Undo");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), written, "the child's part put back");
    for (fields, said) in [
        (json!({ "parent_person": "sioul:person/p-odile" }), "is not of the relation"),
        (json!({ "role": "someone" }), "is read only"),
        (json!({ "reaches": "sometimes" }), "all-day or outside-work"),
        (json!({ "holders": { "dentist": "grandma" } }), "me or other"),
        (json!({ "whose": "yours" }), "stays a child's"),
    ] {
        let refused = update(&path, &fields);
        assert!(refused.as_ref().is_err_and(|e| e.contains(said)), "{fields}: {:?}", refused.as_ref().err());
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), written, "nothing written");
    // Made someone's naming no one, as the window allows: written, and then kept from agents, said plainly.
    let other = call(&mut server, "add_calendar", json!({ "name": "Zz kept agenda, a partner's", "account": "local" }));
    let other = other["structuredContent"]["calendar"].as_str().unwrap_or_else(|| panic!("{other}")).to_string();
    let lost = update_at(&other, &path, &json!({ "whose": "partner" })).unwrap();
    assert!(lost.text.contains("now kept from agents") && lost.data["kept_from_agents"] == true && lost.data["fields"].is_null(), "{}", lost.text);
    let after = update_at(&other, &path, &json!({ "area": "work" }));
    assert!(after.as_ref().is_err_and(|e| e.contains("kept from agents")), "{:?}", after.as_ref().err());
    let _ = std::fs::remove_file(&path);
    for gone in [place.as_str(), other.as_str()] {
        if let Some(made) = sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).into_iter().find(|c| sioul_core::agendas::place(c) == gone) {
            let _ = std::fs::remove_file(made.state_path());
            let _ = std::fs::remove_dir_all(&made.dir);
        }
    }
}

/// MCP's own tie of an agenda's role leaves a key that names nobody here,
/// as the window does (review 65 R65-1): a child open to agents, their
/// agenda's other parent deleted (its key names nobody), a partner of the
/// name the agent types still here; `update_calendar` changing `parent`
/// writes the name and leaves `parent_person` as it was, never the
/// partner's key, and makes nobody. With no key, the name still finds its
/// person, as before.
#[test]
fn an_agenda_s_key_naming_nobody_is_never_given_to_a_namesake_through_mcp() {
    use super::super::calendars::update_calendar_with;
    use super::super::tools::Args;
    use sioul_core::persons::{self, Person, Persons};
    // The shared home first, then the household's store, put back at the end.
    let _home = home_lock();
    let _persons = super::persons_lock();
    let home = home();
    let store = Persons::default_path();
    let was = std::fs::read(&store).unwrap();
    // One person more: the partner « Zz Sam ».
    persons::change(&store, |all| all.put(Person { id: "p-zz-sam-partner".into(), name: "Zz Sam".into(), relation: "partner".into(), ..Person::default() })).unwrap();
    let list = sioul_core::vdir::create(sioul_core::vdir::Kind::Calendars, sioul_core::vdir::LOCAL, "Zz namesake child", None, &["VEVENT"]).unwrap();
    let place = format!("local/{}", list.id);
    let path = home.root.join("config/sioul/config-namesake.toml");
    let source = format!("{}\n[agenda.calendars.\"{place}\"]\nwhose = \"child\"\nname = \"Tilda\"\nperson = \"p-tilda\"\nparent = \"Zz Samuel\"\nparent_person = \"p-zz-sam-gone\"\n", std::fs::read_to_string(&home.config).unwrap());
    write_config_with(&path, &source, "language", "\"en\"");
    let update = |fields: Value| {
        let arguments = json!({ "calendar": place, "fields": fields });
        let owned = path.clone();
        update_calendar_with(&session_on(&path), &Args::of(arguments.as_object().unwrap()), move |_| Ok(owned))
    };
    let said = |key: &str| {
        let config = sioul_core::config::Config::load(&path).unwrap();
        let agenda = &config.agenda.calendars[&place];
        let field = if key == "parent" { &agenda.parent } else { &agenda.parent_person };
        field.clone().unwrap_or_default()
    };
    let before = std::fs::read(&store).unwrap();
    let answer = update(json!({ "parent": "Zz Sam" }));
    assert!(answer.is_ok(), "an open child's agenda: {:?}", answer.err());
    assert_eq!(said("parent"), "Zz Sam", "the name written");
    assert_eq!(said("parent_person"), "p-zz-sam-gone", "the key stays, naming nobody: never the partner's");
    assert_eq!(std::fs::read(&store).unwrap(), before, "nobody made, nothing written in the household");
    // With no key, the name finds its person as before: an other parent « Zz Odile » made.
    write_config_with(&path, &source.replace("parent_person = \"p-zz-sam-gone\"\n", ""), "language", "\"en\"");
    let answer = update(json!({ "parent": "Zz Odile" }));
    assert!(answer.is_ok(), "{:?}", answer.err());
    let made = said("parent_person");
    assert!(!made.is_empty() && made != "p-zz-sam-partner", "a person found or made by the name: {made:?}");
    assert!(Persons::load(&store).get(&made).is_some_and(|p| p.name == "Zz Odile"));
    std::fs::write(&store, was).unwrap();
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(list.state_path());
    let _ = std::fs::remove_dir_all(&list.dir);
}

/// Whose an agenda is (28 December 2026): `owner` written through
/// `update_calendar` as its row's menu writes it, the configuration's words
/// and a line in the owner's card, with one Undo, and read back by
/// `agenda_settings` with where it comes from, who sees it and what its
/// server allows. The card left, and the answer saying so, without « Share
/// your availabilities » and for one of the person's own agendas. Refused,
/// nothing written: someone's agenda given to anyone else, a card or a
/// person unknown, a word that is none. A card's line read back through
/// `get_contact` too, by its domain alone while links are masked; an agent
/// asking the card for your own agenda's address refused.
#[test]
fn an_agenda_s_owner_is_read_and_written_through_mcp() {
    let _home = home_lock();
    let _persons = super::persons_lock();
    let home = home();
    // The shared home's settings put back whatever happens (review 30 R30-4).
    let _back = super::SettingsBack::of(&home.config);
    // The server's own session holds « Share your availabilities » (review 29 R29-4 as corrected).
    sioul_core::config::set_toml_literal(&home.config, "mcp.share_availability", "true").unwrap();
    let mut server = server();
    let made = |server: &mut super::super::protocol::Server, name: &str| call(server, "add_calendar", json!({ "name": name, "account": "local" }))["structuredContent"]["calendar"].as_str().unwrap().to_string();
    let theirs = made(&mut server, "Zz owner, Sam's busy times");
    let mine = made(&mut server, "Zz owner, mine");
    let collection = |place: &str| sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).into_iter().find(|c| sioul_core::agendas::place(c) == place).unwrap();
    let address = "https://cloud.example.org/remote.php/dav/calendars/sam/busy/";
    for (place, url) in [(&theirs, address), (&mine, "https://cloud.example.org/remote.php/dav/calendars/me/personal/")] {
        let c = collection(place);
        let mut state = sioul_core::vdir::State::load(&c.state_path());
        state.url = url.to_string();
        state.save(&c.state_path()).unwrap();
    }
    let path = home.root.join("config/sioul/config-owner-agendas.toml");
    write_config_with(&path, &std::fs::read_to_string(&home.config).unwrap(), "language", "\"en\"");
    // This session's own settings say no until the test turns the permission on (R30-4: the
    // copy of the server's held it, so the refusal below was never seen).
    sioul_core::config::set_toml_literal(&path, "mcp.share_availability", "false").unwrap();
    let update = |at: &str, fields: &Value| {
        let arguments = json!({ "calendar": at, "fields": fields });
        let owned = path.clone();
        super::super::calendars::update_calendar_with(&session_on(&path), &super::super::tools::Args::of(arguments.as_object().unwrap()), move |_| Ok(owned))
    };
    update(&theirs, &json!({ "whose": "shared" })).unwrap();
    let card_of = |server: &mut super::super::protocol::Server, name: &str| call(server, "add_contact", json!({ "fields": { "name": name } }))["structuredContent"]["uri"].as_str().unwrap().to_string();
    let sam = card_of(&mut server, "Zz Owner Sam");
    let alex = card_of(&mut server, "Zz Owner Alex");
    let file_of = |uri: &str| sioul_core::vdir::collections(sioul_core::vdir::Kind::Contacts).into_iter().flat_map(|b| b.items()).find(|p| std::fs::read_to_string(p).is_ok_and(|t| t.contains(&format!("UID:{}\r\n", uri.trim_start_matches("sioul:contact/"))))).unwrap();
    let (sam_before, alex_before) = (std::fs::read_to_string(file_of(&sam)).unwrap(), std::fs::read_to_string(file_of(&alex)).unwrap());
    let read = |place: &str| {
        let listed = super::super::settings::agenda_settings(&session_on(&path), &super::super::tools::Args::of(json!({ "action": "list" }).as_object().unwrap())).unwrap();
        listed.data["agendas"].as_array().unwrap().iter().find(|a| a["agenda"] == place).map(|a| complete(&a["fields"], "calendar")).unwrap()
    };
    let owner = |place: &str| {
        let fields = read(place);
        (fields["owner"].clone(), fields["owner_from"].as_str().unwrap().to_string())
    };
    let program = (json!("program"), "said".to_string());
    assert_eq!((owner(&theirs), owner(&mine)), (program.clone(), (Value::Null, "default".to_string())));
    let undo = || said_about("changed the agenda “Zz owner, Sam's busy times”").put_back();
    // Without « Share your availabilities »: Sioul's words alone, said; a contact who is no one
    // open to agents then keeps the agenda from them, said too.
    let answer = update(&theirs, &json!({ "owner": sam })).unwrap();
    assert!(answer.text.contains("Share your availabilities") && answer.data["kept_from_agents"] == true, "{}", answer.text);
    assert_eq!(std::fs::read_to_string(file_of(&sam)).unwrap(), sam_before, "the card left");
    let said = sioul_core::config::Config::load(&path).unwrap().agenda.calendars[&theirs].clone();
    assert_eq!((said.whose_word(), said.name.as_deref()), (Some(sioul_core::agendas::Whose::Someone), Some("Zz Owner Sam")));
    assert!(undo(), "Undo");
    assert_eq!(owner(&theirs), program, "Undo puts the words back");
    sioul_core::config::set_toml_literal(&path, "mcp.share_availability", "true").unwrap();
    // Allowed: the card's line too, and the answer says who reads the card when its book is shared.
    let book = sioul_core::vdir::collections(sioul_core::vdir::Kind::Contacts).into_iter().find(|b| file_of(&sam).parent() == Some(b.dir.as_path())).unwrap();
    let book_state = sioul_core::vdir::State::load(&book.state_path());
    sioul_core::vdir::State { shared_with: vec!["Zz Lou".into()], ..book_state.clone() }.save(&book.state_path()).unwrap();
    let answer = update(&theirs, &json!({ "owner": sam })).unwrap();
    assert!(answer.text.contains("shared with Zz Lou"), "{}", answer.text);
    book_state.save(&book.state_path()).unwrap();
    let written = std::fs::read_to_string(file_of(&sam)).unwrap();
    assert!(sioul_core::lines::unfold(&written).contains(&format!("CALURI:{address}")), "{written}");
    let card = complete(&call(&mut server, "get_contact", json!({ "contact": sam }))["structuredContent"]["fields"], "contact");
    assert_eq!(card["calendar_urls"], json!(["cloud.example.org"]), "its domain alone: {card:?}");
    assert!(undo(), "Undo");
    assert!(!std::fs::read_to_string(file_of(&sam)).unwrap().contains("CALURI"), "one Undo: the card's line too");
    assert_eq!(owner(&theirs), program);
    // Yours, then its server's word again; one of yours given to a contact never puts its address in their card.
    update(&mine, &json!({ "owner": "me" })).unwrap();
    assert_eq!(owner(&mine), (json!("me"), "said".to_string()));
    update(&mine, &json!({ "owner": null })).unwrap();
    assert_eq!(owner(&mine), (Value::Null, "default".to_string()));
    let answer = update(&mine, &json!({ "owner": alex })).unwrap();
    assert!(answer.text.contains("the person's own agendas"), "{}", answer.text);
    assert_eq!(std::fs::read_to_string(file_of(&alex)).unwrap(), alex_before, "the card left");
    assert!(said_about("changed the agenda “Zz owner, mine”").put_back(), "Undo");
    // Who sees it and what its server allows, as its server last answered on this device.
    assert_eq!((&read(&theirs)["seen_by"], &read(&theirs)["server_access"], &read(&theirs)["kind"]), (&Value::Null, &json!("write"), &json!("agenda")));
    let c = collection(&theirs);
    let state = sioul_core::vdir::State::load(&c.state_path());
    sioul_core::vdir::State { shared_with: vec!["zz-kim".into(), "group:zz-club".into()], writers: vec!["zz-kim".into()], writers_known: true, published: true, read_only: true, busy_only: true, ..state.clone() }.save(&c.state_path()).unwrap();
    let fields = read(&theirs);
    assert_eq!(fields["seen_by"], json!({ "people": [{ "name": "zz-kim", "contact": null, "access": "write" }, { "name": "zz-club", "contact": null, "access": "read" }], "link": true }));
    assert_eq!(fields["server_access"], json!("availability"));
    state.save(&c.state_path()).unwrap();
    // A person of the household open to agents: a child's agenda, which then stays theirs.
    update(&theirs, &json!({ "owner": "sioul:person/p-tilda" })).unwrap();
    assert_eq!(owner(&theirs), (json!("sioul:person/p-tilda"), "said".to_string()));
    assert_eq!(read(&theirs)["whose"], json!("child"), "by their relation");
    // Refused, nothing written.
    let (alex_now, config_now) = (std::fs::read_to_string(file_of(&alex)).unwrap(), std::fs::read_to_string(&path).unwrap());
    for (at, fields, said) in [
        (&theirs, json!({ "owner": "me" }), "stays theirs"),
        (&theirs, json!({ "owner": null }), "stays theirs"),
        (&theirs, json!({ "owner": alex }), "stays theirs"),
        (&mine, json!({ "owner": "sioul:contact/no-such-card" }), "no contact"),
        (&mine, json!({ "owner": "sioul:person/p-nobody" }), "no one of the household"),
        (&mine, json!({ "owner": "Zz Owner Alex" }), "“owner” is me, program"),
        (&mine, json!({ "owner": "program", "whose": "child" }), "on its own"),
    ] {
        let refused = update(at, &fields);
        assert!(refused.as_ref().is_err_and(|e| e.contains(said)), "{fields}: {:?}", refused.as_ref().err());
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), config_now, "nothing written");
    let refused = call(&mut server, "update_contact", json!({ "contact": sam, "fields": { "busy_urls": ["https://cloud.example.org/remote.php/dav/calendars/me/personal"] } }));
    assert!(refused["isError"] == true && text(&refused).contains("one of your own agendas"), "{refused}");
    assert_eq!(std::fs::read_to_string(file_of(&alex)).unwrap(), alex_now, "nothing written");
    assert_ne!(sam_before, alex_before);
    let _ = std::fs::remove_file(file_of(&sam));
    let _ = std::fs::remove_file(file_of(&alex));
    let _ = std::fs::remove_file(&path);
    for gone in [theirs.as_str(), mine.as_str()] {
        let c = collection(gone);
        let _ = std::fs::remove_file(c.state_path());
        let _ = std::fs::remove_dir_all(&c.dir);
    }
}

/// « Temps libre commun » through `view_display` (shared availability, step
/// 5): the people with an agenda here ticked and their colours written in
/// this device's view, read back by `list`; nobody here, you, or a colour
/// that is none refused before anything is written.
#[test]
fn free_together_s_people_and_colours_are_read_and_written_through_mcp() {
    let _home = home_lock();
    home();
    let mut server = server();
    let made = call(&mut server, "add_calendar", json!({ "name": "Zz together, Sam's busy times", "account": "local" }));
    let place = made["structuredContent"]["calendar"].as_str().unwrap().to_string();
    let collection = sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).into_iter().find(|c| sioul_core::agendas::place(c) == place).unwrap();
    let mut state = sioul_core::vdir::State::load(&collection.state_path());
    state.url = "https://cloud.example.org/remote.php/dav/calendars/zz-sam/busy/".into();
    state.save(&collection.state_path()).unwrap();
    let book = sioul_core::vdir::collections(sioul_core::vdir::Kind::Contacts).into_iter().find(|c| c.account == sioul_core::vdir::LOCAL).expect("the local address book");
    let card = book.dir.join("zz-together-sam.vcf");
    sioul_core::vdir::write_item(&card, "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:zz-together-sam\r\nFN:Zz Together Sam\r\nFBURL;MEDIATYPE=text/calendar:https://cloud.example.org/remote.php/dav/calendars/zz-sam/busy\r\nEND:VCARD\r\n").unwrap();
    let path = sioul_core::agendaview::path();
    let before = std::fs::read_to_string(&path).ok();
    let set = |server: &mut super::super::protocol::Server, field: &str, value: &str| call(server, "view_display", json!({ "action": "set", "view": "agenda", "field": field, "value": value }));
    for (field, value, said) in [("together", "[\"card:nobody-here\"]", "nobody with an agenda here"), ("together", "[\"card:zeugma-ltd\"]", "nobody with an agenda here"), ("together", "[\"me\"]", "nobody with an agenda here"), ("together", "not a list", "JSON list"), ("together_colour.card:zz-together-sam", "blue", "#rrggbb")] {
        let refused = set(&mut server, field, value);
        assert!(refused["isError"] == true && text(&refused).contains(said), "{field} {value}: {refused}");
    }
    assert_eq!(std::fs::read_to_string(&path).ok(), before, "nothing written");
    let ticked = set(&mut server, "together", "[\"card:zz-together-sam\"]");
    assert_eq!(ticked["isError"], false, "{ticked}");
    let coloured = set(&mut server, "together_colour.card:zz-together-sam", "#CC79A7");
    assert_eq!(coloured["isError"], false, "{coloured}");
    let listed = call(&mut server, "view_display", json!({ "action": "list" }));
    assert_eq!(listed["structuredContent"]["agenda_together"], json!({ "together": ["card:zz-together-sam"], "colours": { "card:zz-together-sam": "#cc79a7" }, "left_out": 0 }), "{listed}");
    let none = set(&mut server, "together", "[]");
    assert_eq!(none["isError"], false, "{none}");
    let _ = std::fs::remove_file(&card);
    let _ = std::fs::remove_file(collection.state_path());
    let _ = std::fs::remove_dir_all(&collection.dir);
}

/// `find_time` (shared availability, step 9): refused before anything is
/// computed for a window longer than sixty days or wholly past, someone who
/// is nobody here, the person alone or no person; with another: times in
/// the window, read only; without a length, the free stretches; a card that
/// is none of the person's people is not read, and said so.
#[test]
fn find_time_answers_times_alone_and_refuses_before_computing() {
    let _home = home_lock();
    home();
    let mut server = server();
    let day = |n: i64| sioul_core::zone::now().date().checked_add(jiff::Span::new().days(n)).unwrap().to_string();
    for (asked, said) in [
        (json!({ "who": ["me"], "from": day(1), "to": day(70), "minutes": 30 }), "at most 60 days"),
        (json!({ "who": ["me"], "from": day(-10), "to": day(-5), "minutes": 30 }), "wholly past"),
        (json!({ "who": ["me", "sioul:person/nobody-here"], "from": day(1), "to": day(3), "minutes": 30 }), "nobody here"),
        (json!({ "who": ["sioul:contact/nobody-here"], "from": day(1), "to": day(3) }), "nobody here"),
        (json!({ "who": ["someone"], "from": day(1), "to": day(3) }), "takes me"),
    ] {
        let refused = call(&mut server, "find_time", asked.clone());
        assert!(refused["isError"] == true && text(&refused).contains(said), "{asked}: {refused}");
    }
    let card = call(&mut server, "add_contact", json!({ "fields": { "name": "Zz Find Lou" } }));
    let lou = card["structuredContent"]["uri"].as_str().unwrap().to_string();
    let alone = call(&mut server, "find_time", json!({ "who": [lou.clone()], "from": day(1), "to": day(3), "minutes": 30 }));
    assert!(alone["isError"] == true && text(&alone).contains("holds me"), "{alone}");
    let found = call(&mut server, "find_time", json!({ "who": ["me", lou.clone()], "from": day(1), "to": day(3), "minutes": 30 }));
    assert_eq!(found["isError"], false, "{found}");
    let times = found["structuredContent"]["times"].as_array().unwrap();
    assert!(!times.is_empty() && times.len() <= 3, "{found}");
    assert_eq!(found["structuredContent"]["rests_on"], json!([{ "who": lou, "rests": "kept from you" }]), "a card that is none of the person's people is not read");
    assert!(!found.to_string().contains("busy\"") && !found.to_string().contains("summary"), "never anyone's blocks nor titles");
    // Review 29 R29-5: never one person alone, even without a length; stretches on quarters, half an hour at least.
    let one = call(&mut server, "find_time", json!({ "who": ["me"], "from": day(1), "to": day(2) }));
    assert!(one["isError"] == true && text(&one).contains("at least one other person"), "{one}");
    let free = call(&mut server, "find_time", json!({ "who": ["me", lou.clone()], "from": day(1), "to": day(2) }));
    assert_eq!(free["isError"], false, "{free}");
    let stretches = free["structuredContent"]["free"].as_array().unwrap();
    assert!(!stretches.is_empty(), "{free}");
    for stretch in stretches {
        let (start, end) = (stretch["start"].as_str().unwrap(), stretch["end"].as_str().unwrap());
        assert!([start, end].iter().all(|t| ["00", "15", "30", "45"].contains(&&t[t.len() - 2..])), "on quarters: {stretch}");
    }
    let kept = call(&mut server, "find_time", json!({ "who": ["me", "sioul:contact/zeugma-ltd"], "from": day(1), "to": day(2) }));
    let missing = call(&mut server, "find_time", json!({ "who": ["me", "sioul:contact/zeugma-ltd-not-here"], "from": day(1), "to": day(2) }));
    assert_eq!(text(&kept).replace("zeugma-ltd", ""), text(&missing).replace("zeugma-ltd-not-here", ""), "a kept card answers as one that is not here (R29-15)");
}

/// Review 29 R29-5: a kept event's time counts for whole hours; a stretch is
/// rounded inward to quarters and left out under half an hour.
#[test]
fn find_time_widens_kept_events_and_rounds_stretches() {
    assert_eq!(super::super::together::widened(9 * 3600 + 10 * 60, 10 * 3600 + 20 * 60), (9 * 3600, 11 * 3600));
    let span = |start: i64, end: i64| sioul_core::together::Span { start, end, sure: true };
    assert_eq!(super::super::together::rounded(span(100, 3700)).map(|s| (s.start, s.end)), Some((900, 3600)));
    assert_eq!(super::super::together::rounded(span(100, 2600)), None, "under half an hour once rounded");
}

/// A tie's label and relation: written by `link` in the task's LINK line
/// that holds it, read whole through `links`, changed again and put back by
/// Undo; a tie kept in Sioul's own file takes none, and the pairing's own
/// relation is never written, nothing written.
#[test]
fn a_tie_s_label_and_relation_are_read_and_written_through_mcp() {
    let _home = home_lock();
    home();
    let mut server = server();
    let uid = task(&mut server, "Zz kept, sign the lease", json!({}));
    let uri = format!("sioul:task/{uid}");
    let web = "https://example.org/lease";
    let tie = |server: &mut super::super::protocol::Server| {
        let read = call(server, "links", json!({ "uri": uri }));
        read["structuredContent"]["related"].as_array().unwrap().iter().find(|r| r["uri"] == web).map(|r| complete(&r["fields"], "link")).unwrap_or_else(|| panic!("no tie to {web}: {read}"))
    };
    let made = call(&mut server, "link", json!({ "from": uri, "to": web, "fields": { "label": "The lease", "rel": "describedby" } }));
    assert_eq!(made["isError"], false, "{made}");
    let read = tie(&mut server);
    assert_eq!((read["label"].as_str(), read["rel"].as_str(), read["held_in"].as_str(), read["to"].as_str()), (Some("The lease"), Some("describedby"), Some("task"), Some(web)), "{read:?}");
    let changed = Map::from_iter([("label".to_string(), json!("The lease, signed")), ("rel".to_string(), json!("related"))]);
    every_writable_field_in("link", &changed, &[]);
    let file = task_file(&uid);
    let before = std::fs::read_to_string(&file).unwrap();
    let again = call(&mut server, "link", json!({ "from": uri, "to": web, "fields": changed }));
    assert_eq!(again["isError"], false, "{again}");
    reads_as_written(&tie(&mut server), &changed, "the tie");
    assert!(said_about("changed the tie between “Zz kept, sign the lease”").put_back(), "Undo");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before, "put back");
    // Refused, nothing written: a relation that would pair, a tie kept in Sioul's own file.
    let pairing = call(&mut server, "link", json!({ "from": uri, "to": web, "fields": { "rel": sioul_core::pairs::PREPARATION } }));
    assert!(pairing["isError"] == true && text(&pairing).contains("“rel” is a relation"), "{pairing}");
    let local = sioul_core::links::LocalLinks::default_path();
    let kept = std::fs::read_to_string(&local).ok();
    let elsewhere = call(&mut server, "link", json!({ "from": "mid:letter-1@housing.example", "to": "https://example.org/aid", "fields": { "label": "The aid" } }));
    assert!(elsewhere["isError"] == true && text(&elsewhere).contains("no label nor relation"), "{elsewhere}");
    assert_eq!(std::fs::read_to_string(&local).ok(), kept, "nothing written");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before, "nothing written in the task");
    call(&mut server, "delete_task", json!({ "task": uid }));
}

/// Rotations (the custody planner's first phase): every field written by
/// `update_rotation` and read back by `rotations`, a new one made from a
/// preset and its turns laid in its agenda, with the window's Undo; refused
/// before anything is written: a field it has not, a preset that is none, a
/// pattern that does not fit, an agenda that is not here.
#[test]
fn a_rotation_s_every_field_is_read_and_written_through_mcp() {
    use super::super::rotations::{rotations, update_rotation_with};
    use super::super::tools::Args;
    let _home = home_lock();
    let home = home();
    let mut server = server();
    let place = call(&mut server, "add_calendar", json!({ "name": "Zz turns", "account": "local" }))["structuredContent"]["calendar"].as_str().unwrap().to_string();
    let path = home.root.join("config/sioul/config-rotation.toml");
    write_config_with(&path, &std::fs::read_to_string(&home.config).unwrap(), "language", "\"en\"");
    // A mirror of an availability: never laid in by an agent (review 30 R30-7).
    let mirror = call(&mut server, "add_calendar", json!({ "name": "Zz turns mirror", "account": "local" }))["structuredContent"]["calendar"].as_str().unwrap().to_string();
    let (mirror_account, mirror_id) = mirror.split_once('/').unwrap();
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str(&format!("\n[[agenda.availabilities]]\nid = \"zz-mirror\"\nname = \"Zz\"\nagendas = []\n\n[[agenda.availabilities.mirrors]]\naccount = \"{mirror_account}\"\ncalendar = \"{mirror_id}\"\n"));
    std::fs::write(&path, text).unwrap();
    let update = |args: Value| {
        let owned = path.clone();
        update_rotation_with(&session_on(&path), &Args::of(args.as_object().unwrap()), move |_| Ok(owned))
    };
    let read = || rotations(&session_on(&path), &Args::of(json!({ "days": 60 }).as_object().unwrap())).unwrap();
    let today = sioul_core::zone::now().date();
    let monday = today.checked_add(((7 - i64::from(today.weekday().to_monday_zero_offset())) % 7).days()).unwrap().to_string();
    let holders = json!([{ "name": "Zz Parent A", "address": "zz-a@example.org", "person": "", "colour": "" }, { "name": "Zz Parent B", "address": "zz-b@example.org", "person": "", "colour": "" }]);
    let before = std::fs::read_to_string(&path).unwrap();
    for (fields, said) in [
        (json!({ "colour": "red" }), "takes no field"),
        (json!({ "preset": "nope", "holders": holders, "calendar": place, "pattern": { "start": monday } }), "No preset"),
        (json!({ "preset": "every-other-weekend", "holders": [{ "name": "Zz alone", "address": "zz@example.org" }], "calendar": place, "pattern": { "start": monday } }), "two holders"),
        (json!({ "preset": "every-other-weekend", "holders": holders, "calendar": "local/no-such", "pattern": { "start": monday } }), "no agenda"),
        (json!({ "preset": "every-other-weekend", "holders": holders, "calendar": mirror, "pattern": { "start": monday } }), "no agenda"),
    ] {
        let refused = update(json!({ "rotation": "new", "fields": fields }));
        assert!(refused.as_ref().is_err_and(|e| e.contains(said)), "{fields}: {:?}", refused.as_ref().err());
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before, "nothing written");
    // Made from a preset, its turns laid.
    let made = update(json!({ "rotation": "new", "fields": { "about": "Zz children", "calendar": place, "holders": holders, "pattern": { "start": monday, "drop": "08:15", "pick": "16:45" }, "preset": "weekend-and-wednesday" }, "lay": true })).unwrap();
    assert!(made.data["laid"].as_u64().is_some_and(|n| n > 20), "{}", made.text);
    let id = made.data["rotation"].as_str().unwrap().to_string();
    let listed = read();
    let one = &listed.data["rotations"][0];
    assert_eq!((one["id"].as_str(), one["fields"]["about"].as_str(), one["fields"]["pattern"]["weeks"].as_u64()), (Some(id.as_str()), Some("Zz children"), Some(2)));
    // The school's own times kept by the preset (review 30 R30-2).
    let pattern = &one["fields"]["pattern"];
    assert_eq!((pattern["drop"].as_str(), pattern["pick"].as_str(), pattern["turns"][0]["from"]["time"].as_str(), pattern["turns"][0]["to"]["time"].as_str()), (Some("08:15"), Some("16:45"), Some("16:45"), Some("08:15")));
    assert!(one["turns"].as_array().is_some_and(|t| !t.is_empty() && t.iter().all(|t| t["pattern_had"].is_null())), "laid as the pattern says: {}", one["turns"]);
    // Every field changed at once, read back as written.
    let changed = json!({
        "about": "Zz the dog",
        "persons": [],
        "calendar": place,
        "holders": [{ "name": "Zz Kim", "address": "zz-kim@example.org", "person": "", "colour": "#0072b2" }, { "name": "Zz Lou", "address": "zz-lou@example.org", "person": "", "colour": "#e69f00" }],
        "pattern": { "weeks": 1, "start": monday, "turns": [{ "name": "weekend", "holder": 1, "from": { "week": 1, "day": 4, "time": "18:00" }, "to": { "week": 1, "day": 6, "time": "18:00" } }], "rest": 0, "through_place": false, "drop": "", "pick": "" },
        "months": 6
    });
    update(json!({ "rotation": id, "fields": changed })).unwrap();
    let fields = read().data["rotations"][0]["fields"].clone();
    for (key, value) in changed.as_object().unwrap() {
        assert_eq!(&fields[key.as_str()], value, "{key} read back as written");
    }
    assert_eq!(fields["id"], json!(id), "its id kept");
    assert!(said_about("changed the rotation “Zz the dog”").put_back(), "Undo");
    // Its usual bag, off at first, refused empty or with a part it has not, made and turned off again.
    assert_eq!(read().data["rotations"][0]["bag"], json!({ "on": false, "list": "", "items": [] }));
    let list = call(&mut server, "add_calendar", json!({ "name": "Zz bag tasks", "account": "local", "events": false, "tasks": true }))["structuredContent"]["calendar"].as_str().unwrap_or_default().to_string();
    for (bag, said) in [(json!({ "on": true }), "Nothing was changed"), (json!({ "colour": "red" }), "does not read"), (json!(true), "an object")] {
        assert!(update(json!({ "rotation": id, "fields": { "bag": bag } })).is_err_and(|e| e.contains(said)), "{bag}");
    }
    let made = update(json!({ "rotation": id, "fields": { "bag": { "on": true, "items": ["Zz kits", "Zz flute"], "list": list } } }));
    if let Err(refused) = &made {
        assert!(refused.contains("called by a rule"), "{refused}");
    } else {
        let bag = read().data["rotations"][0]["bag"].clone();
        assert_eq!((bag["on"].as_bool(), &bag["items"]), (Some(true), &json!(["Zz kits", "Zz flute"])));
        let config = sioul_core::config::Config::load(&home.config).unwrap_or_default();
        let rules = sioul_core::wiring::store::Rules::load_for(&sioul_core::wiring::store::path(), &config).unwrap();
        assert!(rules.running().any(|r| r.id == sioul_core::bag::rule_id(&id)), "said on: it runs");
        update(json!({ "rotation": id, "fields": { "bag": { "on": false } } })).unwrap();
        assert_eq!(read().data["rotations"][0]["bag"]["on"], json!(false));
    }
    assert_eq!(read().data["rotations"][0]["fields"]["about"], json!("Zz children"), "put back");
    let _ = std::fs::remove_file(&path);
    for gone in [place.as_str(), mirror.as_str()] {
        if let Some(c) = sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).into_iter().find(|c| sioul_core::agendas::place(c) == gone) {
            assert!(gone != mirror || c.items().is_empty(), "nothing laid in the mirror");
            let _ = std::fs::remove_file(c.state_path());
            let _ = std::fs::remove_dir_all(&c.dir);
        }
    }
}

/// How long a way takes the person (mcp/travel.rs): said for them once, in the window's words with
/// Undo, read back both ways of asking, taken off; no way of going said, no place, a wrong time refused.
#[test]
fn a_way_s_minutes_are_said_for_the_person() {
    use super::super::travel::{travel, update_travel};
    let _home = home_lock();
    let dir = std::env::temp_dir().join(format!("sioul-mcp-travel-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.toml");
    std::fs::write(&path, "[travel]\nway = \"bike\"\n").unwrap();
    let ask = |tool: fn(&crate::Session, &super::super::tools::Args) -> Result<super::super::tools::Answer, String>, asked: Value| tool(&session_on(&path), &super::super::tools::Args::of(asked.as_object().unwrap()));
    let there = "3 Quorvelle Lane, Exampleton";
    assert_eq!(ask(travel, json!({ "place": there })).unwrap().data, json!({ "way": "bike", "minutes": null, "said": null, "journeys": [] }));
    let said = ask(update_travel, json!({ "place": there, "minutes": 35 })).unwrap();
    assert_eq!(said.data, json!({ "way": "bike", "minutes": 35, "said": 35, "journeys": [], "changed": true }), "{}", said.text);
    assert!(said.text.contains("35") && said.text.contains("Undo"), "{}", said.text);
    assert_eq!(ask(update_travel, json!({ "place": there, "minutes": 35 })).unwrap().data["changed"], json!(false));
    assert_eq!(ask(travel, json!({ "place": there, "way": "walk" })).unwrap().data["minutes"], json!(null), "another way of going");
    assert_eq!(ask(update_travel, json!({ "place": there, "minutes": 0 })).unwrap().data["said"], json!(null));
    for wrong in [json!({ "place": there }), json!({ "place": there, "minutes": 2000 }), json!({ "minutes": 5 }), json!({ "task": "nothing-of-that-uid", "minutes": 5 }), json!({ "place": there, "way": "boat", "minutes": 5 })] {
        assert!(ask(update_travel, wrong.clone()).is_err(), "{wrong}");
    }
    std::fs::write(&path, "").unwrap();
    assert!(ask(travel, json!({ "place": there })).is_err_and(|e| e.contains("travel.way")));
    let _ = std::fs::remove_dir_all(&dir);
}
