// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Settings ▸ AI agents through the agents' server (`sioul_core::agents`,
//! `mcp::reach`; docs/mcp.md, "What reaches agents"): a type's row decides
//! which tools are listed and answered, and what the consent keeps thing by
//! thing; the calls have their own switch; each protection opens what it
//! keeps, and only that; the handshake's instructions say the page as it is
//! now; and no tool changes the page.

use super::{ask, call, home, home_lock, server, shown, text, write_config_with};
use super::super::protocol::{PROTOCOL_VERSION, Server};
use serde_json::{Value, json};
use std::path::PathBuf;

/// A configuration of its own: the home's, with these `[mcp]` keys set (dotted, as TOML literals).
fn with(name: &str, keys: &[(&str, &str)]) -> PathBuf {
    let home = home();
    let path = home.root.join(format!("config/sioul/agents-page-{name}.toml"));
    let base = std::fs::read_to_string(&home.config).unwrap();
    let (first, rest) = keys.split_first().expect("a key");
    write_config_with(&path, &base, first.0, first.1);
    for (key, value) in rest {
        sioul_core::config::set_toml_literal(&path, key, value).unwrap();
    }
    path
}

fn names(server: &mut Server) -> Vec<String> {
    ask(server, "tools/list", json!({}))["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect()
}

/// What a refused call says (a protocol error, as before the page).
fn refused(server: &mut Server, tool: &str, arguments: Value) -> String {
    let answer = ask(server, "tools/call", json!({ "name": tool, "arguments": arguments }));
    answer["error"]["message"].as_str().unwrap_or_else(|| panic!("{tool} was not refused: {answer}")).to_string()
}

/// A type's row: off, its tools neither listed nor answered and its things
/// kept from every list (the notes from `find`); read, its tools that only
/// write unlisted, those that also read listed with their writing calls
/// refused; read and written, everything, as by default. A tool of two
/// types needs both. Nothing refused is read or written.
#[test]
fn a_type_s_row_decides_its_tools() {
    let _home = home_lock();
    let path = with("types", &[("mcp.reach.mail", "\"read\""), ("mcp.reach.notes", "\"off\""), ("mcp.reach.settings", "\"read\"")]);
    let before = std::fs::read_to_string(&path).unwrap();
    let mut page = Server::new(&path, "en");
    let listed = names(&mut page);
    for there in ["porch", "read_message", "search_mail", "money_mail", "edit_config", "hours", "agenda_settings", "devices", "add_task", "find"] {
        assert!(listed.iter().any(|n| n == there), "{there} listed: {listed:?}");
    }
    for gone in ["draft_reply", "draft_message", "search_notes", "read_note", "add_note", "meal_now"] {
        assert!(!listed.iter().any(|n| n == gone), "{gone} not listed: {listed:?}");
    }
    // The resources follow: a note's is not listed, a message's is.
    let templates = super::ask(&mut page, "resources/templates/list", json!({})).to_string();
    assert!(!templates.contains("sioul:note/") && templates.contains("mid:"), "{templates}");
    let kept = refused(&mut page, "read_note", json!({ "note": "sioul:note/notes/letters.md" }));
    assert!(kept.contains("“Notes” is kept from agents") && kept.contains("Settings ▸ AI agents"), "{kept}");
    let read_only = refused(&mut page, "draft_reply", json!({ "message": "mid:letter-1@housing.example", "body": "Thank you." }));
    assert!(read_only.contains("“Mail and drafts” is read only for agents"), "{read_only}");
    // A tool that also reads: its list answered, its writing refused.
    let list = call(&mut page, "edit_config", json!({ "action": "list" }));
    assert_eq!(list["isError"], false, "{list}");
    let set = refused(&mut page, "edit_config", json!({ "action": "set", "file": "config.toml", "key": "language", "body": "\"fr\"" }));
    assert!(set.contains("read only for agents"), "{set}");
    // The notes kept thing by thing too: `find` names none, `links` refuses one.
    let found = call(&mut page, "find", json!({ "query": "letters" }));
    assert!(!shown(&found).contains("sioul:note/"), "{found}");
    let followed = call(&mut page, "links", json!({ "uri": "sioul:note/notes/letters.md" }));
    assert_eq!(followed["isError"], true, "{followed}");
    // The same, said by `access`: the rows' names, and whether a tool may run with its action.
    let may = call(&mut page, "access", json!({}))["structuredContent"].clone();
    let reach = |id: &str| may["types"].as_array().unwrap().iter().find(|t| t["type"] == id).unwrap()["reach"].clone();
    assert_eq!((reach("mail"), reach("notes"), reach("tasks")), (json!("read"), json!("off"), json!("write")), "{may}");
    assert!(may["projects"]["open"].is_array() && may["projects"]["closed"].is_number(), "{may}");
    for (arguments, runs) in [(json!({ "tool": "edit_config", "action": "list" }), true), (json!({ "tool": "edit_config", "action": "set" }), false), (json!({ "tool": "read_note" }), false), (json!({ "tool": "read_message" }), true)] {
        assert_eq!(call(&mut page, "access", arguments.clone())["structuredContent"]["may_run"], runs, "{arguments}");
    }
    // A tie written at a read-only end is refused before anything is written.
    let tie = refused(&mut page, "link", json!({ "from": "mid:letter-1@housing.example", "to": "sioul:task/saturday" }));
    assert!(tie.contains("read only for agents"), "{tie}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before, "nothing written");
    // As by default, the notes there.
    let mut usual = server();
    let found = call(&mut usual, "find", json!({ "query": "letters" }));
    assert!(shown(&found).contains("sioul:note/notes/letters.md"), "{found}");
}

/// The calls have their own switch: until set, as the texts' row; set,
/// whatever the texts say, each way.
#[test]
fn the_calls_have_their_own_switch() {
    let mut texts_only = Server::new(&with("texts-only", &[("mcp.texts", "true"), ("mcp.calls", "false")]), "en");
    let listed = names(&mut texts_only);
    assert!(listed.iter().any(|n| n == "texts") && !listed.iter().any(|n| n == "calls"), "{listed:?}");
    assert!(refused(&mut texts_only, "calls", json!({})).contains("Settings ▸ AI agents, “Calls”"));
    let mut calls_only = Server::new(&with("calls-only", &[("mcp.calls", "true")]), "en");
    let listed = names(&mut calls_only);
    assert!(listed.iter().any(|n| n == "calls") && !listed.iter().any(|n| n == "texts" || n == "draft_text"), "{listed:?}");
    let calls = call(&mut calls_only, "calls", json!({}));
    assert_eq!(calls["isError"], false, "{calls}");
    // Texts read only: read and searched, never drafted; the calls, unset, follow the texts' row.
    let mut texts_read = Server::new(&with("texts-read", &[("mcp.reach.texts", "\"read\"")]), "en");
    let listed = names(&mut texts_read);
    assert!(listed.iter().any(|n| n == "texts") && !listed.iter().any(|n| n == "draft_text") && listed.iter().any(|n| n == "calls"), "{listed:?}");
}

/// Each protection opens what it keeps, and only that: the code of a code's
/// message once the codes are open, an IBAN whole once the numbers are; by
/// default both masked, as before.
#[test]
fn each_protection_opens_what_it_keeps() {
    let read = |server: &mut Server, message: &str| {
        let answer = call(server, "read_message", json!({ "message": message }));
        assert_eq!(answer["isError"], false, "{answer}");
        shown(&answer)
    };
    let mut usual = server();
    let (code, letter) = (read(&mut usual, "mid:code-1@bank.example"), read(&mut usual, "mid:letter-1@housing.example"));
    assert!(code.contains("[code hidden]") && !code.contains("482 913"), "{code}");
    assert!(letter.contains("[IBAN …0189]") && !letter.contains("3000 6000"), "{letter}");
    let mut codes = Server::new(&with("codes", &[("mcp.show_codes", "true")]), "en");
    let (code, letter) = (read(&mut codes, "mid:code-1@bank.example"), read(&mut codes, "mid:letter-1@housing.example"));
    assert!(code.contains("482 913") && !code.contains("[code hidden]"), "{code}");
    assert!(letter.contains("[IBAN …0189]") && !letter.contains("3000 6000"), "the numbers still masked: {letter}");
    let mut numbers = Server::new(&with("numbers", &[("mcp.show_numbers", "true")]), "en");
    let (code, letter) = (read(&mut numbers, "mid:code-1@bank.example"), read(&mut numbers, "mid:letter-1@housing.example"));
    assert!(code.contains("[code hidden]") && !code.contains("482 913"), "the codes still masked: {code}");
    assert!(letter.contains("FR76 3000 6000 0112 3456 7890 189") && !letter.contains("[IBAN"), "{letter}");
}

/// The mail's doors that next-0.5.5 left for the page (`mcp::gates`, merged
/// 15 December 2026) follow it: by default a deletion for good from the
/// trash and an attachment that is not text stay closed, and mail is
/// written; opened on the page, each opens; mail read only, its marks and
/// drafts are not written.
#[test]
fn the_mail_s_doors_follow_the_page() {
    use super::super::gates;
    let _home = home_lock();
    let session = |path: &PathBuf| crate::Session { config: sioul_core::config::Config::load(path).unwrap(), config_path: path.clone(), tr: sioul_core::i18n::Translator::new("en") };
    let usual = session(&home().config);
    assert!(!gates::gone_for_good(&usual) && !gates::unmasked_files(&usual) && gates::writes(&usual, "mail"));
    let codes_only = session(&with("doors-codes", &[("mcp.show_codes", "true")]));
    assert!(!gates::unmasked_files(&codes_only), "an attachment waits while the numbers are masked");
    let opened = session(&with("doors", &[("mcp.purge_trash", "true"), ("mcp.show_codes", "true"), ("mcp.show_numbers", "true"), ("mcp.reach.mail", "\"read\"")]));
    assert!(gates::gone_for_good(&opened) && gates::unmasked_files(&opened) && !gates::writes(&opened, "mail"));
}

/// The handshake says the page as it is now, never fixed text: by default
/// the masks, the texts and the calls kept, nothing deleted for good, the
/// own health kept; opened, each said opened; a type off or read only named;
/// the two limits whatever the page says. Short enough for a client to
/// keep, by default and with every row set apart.
#[test]
fn the_instructions_say_the_page_as_it_is() {
    let instructions = |server: &mut Server| ask(server, "initialize", json!({ "protocolVersion": PROTOCOL_VERSION }))["result"]["instructions"].as_str().unwrap().to_string();
    let usual = instructions(&mut server());
    for said in ["[code hidden]", "[link hidden]", "kept from you: texts", "no message is deleted for good from the trash", "the phones' calls kept from you", "their own health kept from you", "nothing here sends mail but what the person opened", "no rule turned on, no automatic reply, no unsubscription by you", "a meeting with others is never written", "Settings ▸ AI agents", "no tool changes it"] {
        assert!(usual.contains(said), "{said}: {usual}");
    }
    assert!(!usual.contains("sioul:call/") && !usual.contains("sioul:text/") && usual.chars().count() <= 3_600, "{} characters", usual.chars().count());
    let path = with(
        "open",
        &[("mcp.show_codes", "true"), ("mcp.show_numbers", "true"), ("mcp.purge_trash", "true"), ("mcp.calls", "true"), ("mcp.texts", "true"), ("mcp.reach.mail", "\"read\""), ("mcp.reach.money", "\"off\""), ("mcp.reach.notes", "\"off\""), ("mcp.rules_on", "true")],
    );
    let open = instructions(&mut Server::new(&path, "en"));
    for said in ["given as written", "given whole", "may be deleted for good, only when the person asks", "the phones' calls given", "sioul:call/", "sioul:text/", "read only, mail and drafts", "kept from you, notes, budgets and payments", "special permissions given, each only when the person asks: turning rules on", "nothing here sends mail but what the person opened", "a meeting with others is never written"] {
        assert!(open.contains(said), "{said}: {open}");
    }
    assert!(!open.contains("[code hidden]") && !open.contains("[link hidden]"), "{open}");
    // Every row set apart from the others: still short enough.
    let mut every: Vec<(String, String)> = sioul_core::agents::TYPES.iter().map(|t| (format!("mcp.reach.{}", t.id), (if t.id.len() % 2 == 0 { "\"off\"" } else { "\"read\"" }).to_string())).collect();
    every.push(("mcp.calls".into(), "true".into()));
    let keys: Vec<(&str, &str)> = every.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let longest = instructions(&mut Server::new(&with("every", &keys), "en"));
    assert!(longest.chars().count() <= 4_000, "{} characters: {longest}", longest.chars().count());
    // Half read, half kept, one written, and every special permission given.
    let mut every: Vec<(String, String)> = sioul_core::agents::TYPES.iter().enumerate().skip(1).map(|(k, t)| (format!("mcp.reach.{}", t.id), (if k % 2 == 0 { "\"off\"" } else { "\"read\"" }).to_string())).collect();
    every.extend(["mcp.calls", "mcp.texts", "mcp.rules_on", "mcp.autoreplies", "mcp.unsubscribe", "mcp.ring", "mcp.purge_trash"].map(|key| (key.to_string(), "true".to_string())));
    let keys: Vec<(&str, &str)> = every.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let longest = instructions(&mut Server::new(&with("given", &keys), "en"));
    assert!(longest.contains("special permissions given") && longest.chars().count() <= 4_000, "{} characters: {longest}", longest.chars().count());
}

/// Agents never change their own access: every key of Settings ▸ AI agents
/// (each row of its page, each type's row, each protection, the older
/// switches) is refused by `edit_config`, and the file stays as it was.
#[test]
fn agents_never_change_their_own_access() {
    let _home = home_lock();
    let home = home();
    let before = std::fs::read_to_string(&home.config).unwrap();
    let config = sioul_core::config::Config::load(&home.config).unwrap();
    let tr = sioul_core::i18n::Translator::new("en");
    let mut keys: Vec<String> = sioul_core::settings::for_view("parameters", &config, &tr, &[], None).into_iter().filter(|s| s.section == "ai" && s.kind != sioul_core::settings::Kind::Note).map(|s| s.key).collect();
    keys.extend(sioul_core::agents::TYPES.iter().map(|t| format!("mcp.reach.{}", t.id)));
    keys.extend(sioul_core::agents::Protection::ALL.iter().map(|p| p.key().to_string()));
    keys.extend(["mcp.texts", "mcp.spam", "mcp.outside_projects", "mcp.work_accounts", "mcp.reach", "mcp"].map(String::from));
    assert!(keys.len() > 30, "{keys:?}");
    let mut server = server();
    for key in &keys {
        let answer = call(&mut server, "edit_config", json!({ "action": "set", "file": "config.toml", "key": key, "body": "true" }));
        assert_eq!(answer["isError"], true, "{key}: {answer}");
        let again = call(&mut server, "edit_config", json!({ "action": "set", "file": "config.toml", "key": key, "body": "\"write\"" }));
        assert_eq!(again["isError"], true, "{key}: {again}");
        assert!(!text(&answer).is_empty());
    }
    assert_eq!(std::fs::read_to_string(&home.config).unwrap(), before, "nothing written");
}

/// Rule 5 of 15 December 2026, default access is conservative: a profile
/// that says nothing of agents but `open_unsaid = false` (as Sioul starts a
/// new one) offers only the tools of no type, keeps every type's things and
/// things in no project; the server never takes it for a profile from
/// before. The test home, a profile from before (`open_unsaid = true`),
/// offers what it offered.
#[test]
fn a_new_profile_keeps_everything_until_opened() {
    let _home = home_lock();
    let path = with("new-profile", &[("mcp.open_unsaid", "false")]);
    std::fs::write(&path, std::fs::read_to_string(&path).unwrap().replace("outside_projects = true\n", "")).unwrap();
    let mut new = Server::new(&path, "en");
    let listed = names(&mut new);
    for kept in ["porch", "list_tasks", "agenda", "search_contacts", "budgets", "search_notes", "list_projects", "edit_config", "spam_status", "add_task"] {
        assert!(!listed.iter().any(|n| n == kept), "{kept} kept on a new profile: {listed:?}");
    }
    for open in ["now", "docs", "find", "links", "field_groups", "access"] {
        assert!(listed.iter().any(|n| n == open), "{open}, of no type, listed: {listed:?}");
    }
    let tasks = refused(&mut new, "list_tasks", json!({}));
    assert!(tasks.contains("kept from agents") && tasks.contains("Settings ▸ AI agents"), "{tasks}");
    // What it may do, by the rows' own names, and why a tool is refused; no project named.
    let may = call(&mut new, "access", json!({}))["structuredContent"].clone();
    assert!(may["types"].as_array().unwrap().iter().all(|t| t["reach"] == "off") && may["projects"].is_null() && may["outside_projects"] == false && may["whereabouts"] == false, "{may}");
    assert_eq!(may["types"][0]["name"], "Mail and drafts", "{may}");
    let why = call(&mut new, "access", json!({ "tool": "list_tasks" }))["structuredContent"].clone();
    assert!(why["may_run"] == false && why["why"].as_str().is_some_and(|w| tasks.contains(w)), "the refusal's own words: {why}");
    let found = call(&mut new, "find", json!({ "query": "rent" }));
    assert!(!found.to_string().contains("sioul:task/") && !found.to_string().contains("mid:"), "nothing of a kept type: {found}");
    let config = sioul_core::config::Config::load(&path).unwrap();
    assert!(!config.mcp.open_unsaid && !config.mcp.outside_projects(), "still a new profile after the server read it");
    let usual = names(&mut server());
    for there in ["porch", "list_tasks", "edit_config", "spam_status", "add_task"] {
        assert!(usual.iter().any(|n| n == there), "{there} on a profile from before: {usual:?}");
    }
}

/// Rule 3: a project's switch AND a type's row. With money off, an open
/// project's rate and budget are left out of its record and refused when
/// given; with mail off, a message of an open project is kept from `links`
/// and `find` as from the mail's own tools.
#[test]
fn a_type_off_is_off_in_every_project() {
    let _home = home_lock();
    let path = with("money-off", &[("mcp.reach.money", "\"off\""), ("mcp.reach.mail", "\"off\"")]);
    let mut page = Server::new(&path, "en");
    let project = call(&mut page, "get_project", json!({ "project": "housing" }));
    assert_eq!(project["isError"], false, "{project}");
    let fields = &project["structuredContent"]["fields"];
    assert!(fields["title"].is_string() && fields.get("rate").is_none() && fields.get("budget").is_none(), "{fields}");
    assert!(fields.get("client").is_some(), "the clients' row stays open: {fields}");
    let rate = call(&mut page, "update_project", json!({ "project": "housing", "fields": { "rate": 80 } }));
    assert_eq!(rate["isError"], true, "{rate}");
    assert!(text(&rate).contains("belongs to money"), "{rate}");
    let ties = call(&mut page, "links", json!({ "uri": "sioul:project/housing" }));
    assert!(!ties.to_string().contains("mid:letter-1"), "no message of the open project: {ties}");
    let found = call(&mut page, "find", json!({ "query": "housing aid" }));
    assert!(!found.to_string().contains("mid:letter-1"), "{found}");
    let usual = call(&mut server(), "get_project", json!({ "project": "housing" }));
    assert!(usual["structuredContent"]["fields"].get("rate").is_some(), "money open: {usual}");
}

/// Rule 2: on a populated profile (the home has accounts), a setting of a
/// type needs that type's row: read to read it, read and written to change
/// it. Sioul's own workings follow the settings row alone.
#[test]
fn a_setting_of_a_type_follows_that_type_s_row() {
    let _home = home_lock();
    let path = with("settings-by-type", &[("mcp.reach.invoices", "\"read\""), ("mcp.reach.mail", "\"off\"")]);
    let before = std::fs::read_to_string(&path).unwrap();
    let mut page = Server::new(&path, "en");
    let rate = call(&mut page, "edit_config", json!({ "action": "set", "key": "invoice.rate", "value": 90 }));
    assert_eq!(rate["isError"], true, "{rate}");
    assert!(text(&rate).contains("setting of invoices"), "{rate}");
    let read = call(&mut page, "edit_config", json!({ "action": "read", "key": "invoice.rate" }));
    assert_eq!(read["isError"], false, "invoices read: {read}");
    // Where invoices marked for health go is a setting of invoices too: read, not changed here.
    let care = call(&mut page, "edit_config", json!({ "action": "set", "key": "invoice.care_folder", "value": "none" }));
    assert!(care["isError"] == true && text(&care).contains("setting of invoices"), "{care}");
    let care_read = call(&mut page, "edit_config", json!({ "action": "read", "key": "invoice.care_folder" }));
    assert_eq!(care_read["isError"], false, "{care_read}");
    let mail = call(&mut page, "edit_config", json!({ "action": "read", "key": "account" }));
    assert_eq!(mail["isError"], true, "mail kept: {mail}");
    let whole = call(&mut page, "edit_config", json!({ "action": "read" }));
    assert!(whole["structuredContent"]["values"].get("account").is_none() && whole["structuredContent"]["values"].get("mcp").is_some(), "{whole}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before, "nothing written");
}

/// Rules 3 and 5: a project an agent makes takes the profile's default,
/// never opens itself: kept on a new profile, open on one from before.
#[test]
fn an_agent_s_new_project_takes_the_profile_s_default() {
    let _home = home_lock();
    let config = sioul_core::config::Config::load(&home().config).unwrap();
    let file = sioul_core::projects::file_in(&config.records_root().unwrap());
    let kept = std::fs::read_to_string(&file).unwrap();
    let ai_of = |id: &str| sioul_core::projects::ProjectStore::load(&config.records_root().unwrap()).unwrap().get(id).map(|p| p.ai);
    let new = with("new-project", &[("mcp.open_unsaid", "false"), ("mcp.reach.projects", "\"write\"")]);
    let made = call(&mut Server::new(&new, "en"), "add_project", json!({ "fields": { "title": "Garden shed" } }));
    assert_eq!(made["isError"], false, "{made}");
    let id = made["structuredContent"]["project"].as_str().unwrap().to_string();
    assert_eq!(ai_of(&id), Some(false), "kept on a new profile");
    let before = call(&mut server(), "add_project", json!({ "fields": { "title": "Bike repairs" } }));
    let id = before["structuredContent"]["project"].as_str().unwrap().to_string();
    assert_eq!(ai_of(&id), Some(true), "open on a profile from before, as a new project in the window");
    std::fs::write(&file, kept).unwrap();
}

/// Rule 1 with the protections: a record's `fields` (step 8's shared
/// records: a note here) follow the masks the person opened, as its text
/// does: the IBAN of the home's note masked by default, given whole once
/// the numbers are open.
#[test]
fn a_record_s_fields_follow_the_masks_the_person_opened() {
    let body = |server: &mut Server| {
        let note = call(server, "read_note", json!({ "note": "sioul:note/notes/letters.md" }));
        assert_eq!(note["isError"], false, "{note}");
        note["structuredContent"]["fields"]["body"].as_str().unwrap_or_else(|| panic!("{note}")).to_string()
    };
    let usual = body(&mut server());
    assert!(usual.contains("[IBAN …0189]") && !usual.contains("3000 6000"), "{usual}");
    let opened = body(&mut Server::new(&with("numbers-fields", &[("mcp.show_numbers", "true")]), "en"));
    assert!(opened.contains("FR76 3000 6000 0112 3456 7890 189") && !opened.contains("[IBAN"), "{opened}");
}

/// Rule 3 in the projects' summary: an open project's client is named by
/// `list_projects` (its line, its data, a search by its words) only while
/// the clients' row is read; its one view leaves out its client, rate and
/// budget, time and invoices as their rows say.
#[test]
fn the_projects_summary_follows_the_types_rows() {
    let _home = home_lock();
    let config = sioul_core::config::Config::load(&home().config).unwrap();
    let file = sioul_core::projects::file_in(&config.records_root().unwrap());
    let kept = std::fs::read_to_string(&file).unwrap();
    sioul_core::projects::set_ai(&file, "taxes", true).unwrap();
    let usual = call(&mut server(), "list_projects", json!({}));
    assert!(usual.to_string().contains("Zeugma Ltd"), "the clients' row read: {usual}");
    let mut page = Server::new(&with("clients-off", &[("mcp.reach.clients", "\"off\""), ("mcp.reach.money", "\"off\"")]), "en");
    let listed = call(&mut page, "list_projects", json!({}));
    assert!(!listed.to_string().contains("Zeugma Ltd") && listed.to_string().contains("taxes"), "{listed}");
    let by_client = call(&mut page, "list_projects", json!({ "words": "Zeugma Ltd" }));
    assert!(!by_client.to_string().contains("Zeugma Ltd"), "{by_client}");
    let one = call(&mut page, "list_projects", json!({ "id": "taxes" }));
    assert!(!one.to_string().contains("Zeugma Ltd") && !one.to_string().contains("zeugma\""), "{one}");
    std::fs::write(&file, kept).unwrap();
}

/// PDF forms follow the row of the place their file is in (`reach::File`):
/// with the notes read only, a form of the notes folder is read but never
/// filled, and no copy is left beside it; a paper's form follows the
/// papers' row, whatever the notes' says; with the notes off, the form is
/// not read either; with every place read only, `fill_pdf_form` is not
/// listed. Where the place is written, the filled copy is written as before.
#[test]
fn a_pdf_form_is_filled_only_where_its_place_is_written() {
    let _home = home_lock();
    let home = home();
    let forms = home.root.join("store/forms-gate");
    std::fs::create_dir_all(&forms).unwrap();
    std::fs::write(forms.join("cerfa.pdf"), sioul_core::pdfform::sample::form()).unwrap();
    let only_the_form = |forms: &std::path::Path| std::fs::read_dir(forms).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect::<Vec<_>>() == ["cerfa.pdf"];
    let fill = json!({ "file": "sioul:note/forms-gate/cerfa.pdf", "values": { "identity.name": "Alix" } });

    // The notes read only: read, never filled, nothing written.
    let mut notes_read = Server::new(&with("forms-notes-read", &[("mcp.reach.notes", "\"read\"")]), "en");
    let read = call(&mut notes_read, "pdf_form", json!({ "file": "sioul:note/forms-gate/cerfa.pdf" }));
    assert_eq!(read["isError"], false, "{read}");
    for file in ["sioul:note/forms-gate/cerfa.pdf", "forms-gate/cerfa.pdf"] {
        let why = refused(&mut notes_read, "fill_pdf_form", json!({ "file": file, "values": { "identity.name": "Alix" } }));
        assert!(why.contains("“Notes” is read only for agents"), "{file}: {why}");
    }
    assert!(only_the_form(&forms), "no copy left behind");

    // A paper's form follows the papers' row: refused before anything is looked up.
    let mut papers_read = Server::new(&with("forms-papers-read", &[("mcp.reach.papers", "\"read\"")]), "en");
    let why = refused(&mut papers_read, "fill_pdf_form", json!({ "file": "sioul:paper/any", "values": { "identity.name": "Alix" } }));
    assert!(why.contains("“Papers” is read only for agents"), "{why}");
    // The notes still written there: the copy is written.
    let filled = call(&mut papers_read, "fill_pdf_form", fill.clone());
    assert_eq!(filled["isError"], false, "{filled}");
    let copy = forms.join("cerfa – filled.pdf");
    assert!(copy.exists(), "the copy written where the notes are written");
    std::fs::remove_file(&copy).unwrap();

    // The notes off: the form is not even read.
    let mut notes_off = Server::new(&with("forms-notes-off", &[("mcp.reach.notes", "\"off\"")]), "en");
    let why = refused(&mut notes_off, "pdf_form", json!({ "file": "forms-gate/cerfa.pdf" }));
    assert!(why.contains("“Notes” is kept from agents"), "{why}");

    // Every place read only: reading listed, filling neither listed nor answered.
    let mut all_read = Server::new(&with("forms-all-read", &[("mcp.reach.notes", "\"read\""), ("mcp.reach.papers", "\"read\""), ("mcp.reach.letters", "\"read\"")]), "en");
    let listed = names(&mut all_read);
    assert!(listed.iter().any(|n| n == "pdf_form") && !listed.iter().any(|n| n == "fill_pdf_form"), "{listed:?}");
    assert!(refused(&mut all_read, "fill_pdf_form", fill.clone()).contains("read only for agents"));
    assert!(only_the_form(&forms), "no copy left behind");

    // As by default: filled, the copy beside the form.
    let mut usual = server();
    let filled = call(&mut usual, "fill_pdf_form", fill);
    assert_eq!(filled["isError"], false, "{filled}");
    assert!(copy.exists(), "the copy written");
    let _ = std::fs::remove_dir_all(&forms);
}

/// The optional features (docs/features.md): a tool of a feature that is off
/// is neither listed nor answered, said in one sentence, nothing read; every
/// tool of no feature still is; every listed tool belongs to the registry
/// (the one list names no tool Sioul has not). AI agents' general switch off:
/// nothing is answered.
#[test]
fn a_feature_off_closes_its_tools() {
    let _home = home_lock();
    let every = names(&mut Server::new(&with("features-on", &[("mcp.open_unsaid", "true")]), "en"));
    for entry in &sioul_core::features::LIST {
        for tool in entry.tools {
            assert!(super::super::tools::find(tool).is_some(), "{tool} of {} is a tool of Sioul's", entry.id);
        }
    }
    // Review 16 R16-5: every tool belongs to one feature or to the backbone, said here: a new
    // tool fails until it is placed (the money records and the health tool were in neither).
    const BACKBONE: &[&str] = &[
        "access", "refresh", "connections", "travel", "update_travel", "add_calendar", "add_contact", "add_event", "add_note", "add_project", "add_routine", "add_steps", "add_task", "agenda", "agenda_settings", "attach_to_event", "call_routine", "calls", "call_template", "check_address", "check_item", "complete_task", "convert_item", "delete_draft", "delete_event", "delete_message", "delete_routine", "delete_task", "detach_from_event", "devices", "docs", "draft_message", "draft_reply", "draft_text", "edit_config", "edit_rule", "event_to_task", "fill_pdf_form", "field_groups", "find", "find_time", "rotations", "update_rotation", "get_contact", "get_draft", "get_event", "get_project", "get_task", "hours", "link", "links", "list_projects", "list_rules", "list_tasks", "look_up_hours", "mailbox", "meal_now", "move_step", "now", "pdf_form", "persons", "phone_messages", "porch", "preview_rule", "profile", "put_off", "day_weather", "read_message", "read_note", "reminders", "routine_presets", "routines", "say_now", "place_now", "search_contacts", "search_mail", "search_notes", "search_texts", "set_project_state", "task_to_event", "texts", "timer", "unlink", "unsubscribe", "update_calendar", "update_contact", "update_draft", "update_event", "update_message", "update_profile", "update_project", "update_reminder", "update_routine", "update_task", "view_display", "weather", "issues",
        "brands", "bookmarks", "read_bookmark", "search_bookmarks", "add_bookmark", "update_bookmark", "update_capture", "folders", "change_folder", "move_note",
        "spam_status", "spam_eval", "spam_dry_run", "spam_review", "spam_job", "spam_label", "spam_fetch", "spam_train",
        "update_text", "update_text_draft", "update_call", "update_phone_message", "update_note", "sites", "add_site", "update_site",
        // « La journée » (bullet journal 15o): the day's page, a note per written day.
        "day", "write_day",
        // A place found on the map, as « Chercher un lieu… » does, beside look_up_hours.
        "find_places",
        // What events and tasks need (« Ce qu'il faut », shared supplies B2, B5): their cards'
        // whatever Supplies says, as the cards show it.
        "supplies_for", "prepare_supplies",
        // Its meals, naps and nights are the frame's (decision 2); with Health off it gives no medicine nor prescription.
        "health",
        // A day's meals, naps and night changed, as the Health page does (health in the plan): the frame's too.
        "need_day",
        // The record of sleep, read and changed (health in the plan H6): the frame's, as the night is.
        "sleep", "update_sleep",
        // The readings of the body's charge, read and changed: the frame's, as the record of sleep.
        "readings", "update_reading",
        // The gestures of the day, read and changed: the frame's, as the meals they follow.
        "gestures", "update_gestures",
    ];
    for tool in super::super::tools::all() {
        let places: Vec<&str> = sioul_core::features::LIST.iter().filter(|e| e.tools.contains(&tool.name)).map(|e| e.id).chain(BACKBONE.iter().filter(|b| **b == tool.name).map(|_| "backbone")).collect();
        assert_eq!(places.len(), 1, "{} placed once, in a feature or the backbone: {places:?}", tool.name);
    }
    for gone in ["money_records", "add_money_record", "update_money_record"] {
        assert!(sioul_core::features::LIST.iter().any(|e| e.id == "budgets" && e.tools.contains(&gone)), "{gone} is Budgets'");
    }
    let mut off = Server::new(&with("features-off", &[("mcp.open_unsaid", "true"), ("features.budgets", "false"), ("features.papers", "false")]), "en");
    let listed = names(&mut off);
    for gone in ["movements", "budgets", "contracts", "papers", "money_records"] {
        assert!(every.iter().any(|n| n == gone), "{gone} listed while on");
        assert!(!listed.iter().any(|n| n == gone), "{gone} not listed while off: {listed:?}");
    }
    for there in ["find", "links", "add_task", "letters", "now"] {
        assert!(listed.iter().any(|n| n == there), "{there} still listed");
    }
    let why = refused(&mut off, "movements", json!({}));
    assert!(why.contains("Settings ▸ Features") && why.contains("Budgets"), "{why}");
    let mut closed = Server::new(&with("ai-off", &[("mcp.open_unsaid", "true"), ("features.ai", "false")]), "en");
    let why = refused(&mut closed, "now", json!({}));
    assert!(why.contains("AI agents are off"), "{why}");
}

/// B10b (the owner's decision of 22 December 2026): the shipped locked folder for Claude Code
/// denies the terminal, the files, the web and subagents by their bare names, allows only Sioul's
/// tools, turns bypassing off, and names `sioul mcp` as its one server.
#[test]
fn the_locked_folder_refuses_the_terminal_files_and_web() {
    let settings: Value = serde_json::from_str(include_str!("../../../../../contrib/claude-locked/.claude/settings.json")).unwrap();
    let deny: Vec<&str> = settings["permissions"]["deny"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    // Review 17 R17-5: every built-in that reaches the terminal, files, the web, other sessions or
    // an outward channel, and every plugin's and claude.ai connector's tools.
    let names = [
        "Bash", "PowerShell", "Monitor", "REPL", "Read", "Edit", "Write", "NotebookEdit", "Glob", "Grep", "LSP", "WebFetch", "WebSearch", "Agent", "SendMessage", "ListAgents", "Workflow", "RemoteTrigger", "CronCreate",
        "EnterWorktree", "Artifact", "SendUserFile", "ShareOnboardingGuide", "mcp__plugin_*", "mcp__claude_ai_*",
    ];
    for tool in names {
        assert!(deny.contains(&tool), "{tool} denied: {deny:?}");
    }
    assert!(deny.iter().all(|rule| !rule.contains('(')), "bare names only: a scoped rule leaves the tool there");
    assert_eq!(settings["permissions"]["allow"], json!(["mcp__sioul__*"]));
    assert_eq!(settings["permissions"]["disableBypassPermissionsMode"], json!("disable"));
    assert_eq!(settings["enabledMcpjsonServers"], json!(["sioul"]));
    assert_eq!(settings["allowedMcpServers"], json!([{ "serverName": "sioul" }]), "only Sioul's server");
    assert_eq!((settings["disableClaudeAiConnectors"].as_bool(), settings["enableArtifact"].as_bool()), (Some(true), Some(false)));
    let servers: Value = serde_json::from_str(include_str!("../../../../../contrib/claude-locked/.mcp.json")).unwrap();
    assert_eq!(servers["mcpServers"]["sioul"]["args"], json!(["mcp"]));
    assert_eq!(servers["mcpServers"].as_object().map(|m| m.len()), Some(1), "one server");
    // The launcher: no built-in at all, only the folder's server; it cannot go stale as a name list does.
    let launcher = include_str!("../../../../../contrib/claude-locked/claude-locked.sh");
    let run = launcher.lines().find(|l| l.starts_with("exec claude")).expect("the launcher runs claude");
    for flag in ["--tools \"\"", "--strict-mcp-config", "--mcp-config .mcp.json"] {
        assert!(run.contains(flag), "{flag}: {run}");
    }
    // A prompt given to the launcher is never read as a second MCP file (review 18 R18-6): a flag
    // that takes no value stands between --mcp-config's list and what the person gives.
    assert!(run.trim_end().ends_with("--strict-mcp-config \"$@\""), "{run}");
    assert!(run.find("--mcp-config .mcp.json").unwrap() < run.find("--strict-mcp-config").unwrap(), "{run}");
}

/// B9b: the handshake notes the client's given name, for Settings ▸ AI agents' first row.
#[test]
fn the_handshake_notes_the_client_s_name() {
    let _home = home_lock();
    let mut server = Server::new(&with("clients-named", &[("mcp.open_unsaid", "true")]), "en");
    ask(&mut server, "initialize", json!({ "protocolVersion": PROTOCOL_VERSION, "capabilities": {}, "clientInfo": { "name": "Claude Code\nforged line", "version": "1" } }));
    let seen = sioul_core::agents::clients_seen(&sioul_core::agents::clients_path(&sioul_core::config::state_dir()));
    // Looked up, not taken first: another test's client noted in the same second sorts by name,
    // and a client with no name ("") comes before it (macOS CI, 27 Dec).
    let (name, _) = seen.iter().find(|(name, _)| name.starts_with("Claude Code")).expect("noted");
    assert!(!name.contains('\n'), "one line: {name}");
    assert!(seen.iter().all(|(name, _)| !name.contains('\n')), "every name on one line: {seen:?}");
}
