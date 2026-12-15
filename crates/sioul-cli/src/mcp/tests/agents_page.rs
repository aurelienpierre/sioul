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
    for said in ["[code hidden]", "[link hidden]", "kept from you: texts", "no message is deleted for good from the trash", "the phones' calls kept from you", "their own health kept from you", "an unsubscription included", "a meeting with others is never written", "Settings ▸ AI agents", "no tool changes it"] {
        assert!(usual.contains(said), "{said}: {usual}");
    }
    assert!(!usual.contains("sioul:call/") && usual.chars().count() <= 3_600, "{} characters", usual.chars().count());
    let path = with(
        "open",
        &[("mcp.show_codes", "true"), ("mcp.show_numbers", "true"), ("mcp.purge_trash", "true"), ("mcp.calls", "true"), ("mcp.texts", "true"), ("mcp.reach.mail", "\"read\""), ("mcp.reach.money", "\"off\""), ("mcp.reach.notes", "\"off\"")],
    );
    let open = instructions(&mut Server::new(&path, "en"));
    for said in ["given as written", "given whole", "may be deleted for good, only when the person asks", "the phones' calls given", "sioul:call/", "read only, mail and drafts", "kept from you, notes, budgets and payments", "an unsubscription included", "a meeting with others is never written"] {
        assert!(open.contains(said), "{said}: {open}");
    }
    assert!(!open.contains("[code hidden]") && !open.contains("[link hidden]"), "{open}");
    // Every row set apart from the others: still short enough.
    let mut every: Vec<(String, String)> = sioul_core::agents::TYPES.iter().map(|t| (format!("mcp.reach.{}", t.id), (if t.id.len() % 2 == 0 { "\"off\"" } else { "\"read\"" }).to_string())).collect();
    every.push(("mcp.calls".into(), "true".into()));
    let keys: Vec<(&str, &str)> = every.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let longest = instructions(&mut Server::new(&with("every", &keys), "en"));
    assert!(longest.chars().count() <= 4_000, "{} characters: {longest}", longest.chars().count());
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
