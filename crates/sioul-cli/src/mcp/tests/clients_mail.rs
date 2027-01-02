// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A client kept from agents (docs/clients.md, "What protects"): their mail,
//! from them or to them, is given by no tool that gives mail, and counted,
//! whatever the project it is in says. In a configuration of its own, its
//! lists and its mail apart from the home's. And a note tied to a client
//! keeps its tie where an agent moves it.

use super::{Server, call, home, home_lock, message, seen, text};
use serde_json::{Value, json};
use sioul_core::compose::Draft;
use sioul_core::config::set_toml_literal;
use sioul_core::vdir::{self, Kind};

/// The words of each message, its id and whether it is a client's.
const MAIL: [(&str, bool); 5] = [("Quillwort from", true), ("Quillwort to", true), ("Quillwort copy", true), ("Quillwort bill", true), ("Plain words", false)];

fn id_of(n: usize) -> String {
    format!("kept-client-{n}@quill.example")
}

#[test]
fn a_kept_client_s_mail_is_given_by_no_tool() {
    let _lock = home_lock();
    let home = home();
    let (store, mail) = (home.root.join("store-kept-client"), home.root.join("mail/kept-client"));
    for dir in [store.join("notes"), mail.join("cur"), mail.join("new"), mail.join("tmp")] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let slashes = |p: &std::path::Path| p.display().to_string().replace('\\', "\\\\");
    let config = home.root.join("config/sioul/kept-client.toml");
    std::fs::write(
        &config,
        format!("language = \"en\"\ncase_store = \"{}\"\n\n[[account]]\nid = \"kept-client\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"imap.example.org\"\nmaildir = \"{}\"\ntrusted_authserv_ids = [\"mx.example.org\"]\n\n[mcp]\nopen_unsaid = true\noutside_projects = true\n", slashes(&store), slashes(&mail)),
    )
    .unwrap();
    // The project their mail is in, open to agents.
    std::fs::write(store.join("sioul-projects.toml"), "[[project]]\nid = \"quill\"\ntitle = \"Quill\"\nstatus = \"open\"\nai = true\n[[project.route]]\nfrom_domains = [\"quill.example\"]\n").unwrap();
    // A client by their card, whose invoices go to another address.
    std::fs::write(store.join("sioul-clients.toml"), "[[client]]\nid = \"quill\"\nname = \"Ana Quill\"\ncontact = \"sioul:contact/zz-quill\"\nemail = \"books@office.example\"\n").unwrap();
    let book = vdir::collections(Kind::Contacts).into_iter().next().unwrap();
    let card = book.dir.join("zz-quill.vcf");
    std::fs::write(&card, "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:zz-quill\r\nFN:Ana Quill\r\nEMAIL:Ana@Quill.example\r\nEMAIL:jane@example.org\r\nEND:VCARD\r\n").unwrap();
    let (me, other) = ("Jane <jane@example.org>", "Office <office@quill.example>");
    let parts = [("Ana Quill <ana@quill.example>", me, ""), (me, "\"Ana Quill\" <ana@QUILL.example>", ""), (other, me, "Cc: ana@quill.example\r\n"), (me, "books@office.example", ""), (other, me, "")];
    for (n, ((subject, _), (from, to, more))) in MAIL.iter().zip(parts).enumerate() {
        let raw = message(&id_of(n), from, subject, "The words inside.", 1).replace("To: Jane <jane@example.org>\r\n", &format!("To: {to}\r\n{more}"));
        std::fs::write(mail.join("cur").join(seen(&format!("17770002{n:02}.U9-{n}.kept"))), raw).unwrap();
    }
    let mut draft = Draft::new("kept-client");
    (draft.to, draft.subject) = (vec!["Ana Quill <ana@quill.example>".into()], "Quillwort draft".into());
    draft.save().unwrap();
    let draft_uri = sioul_core::links::draft_uri(&draft.id);

    let ids = |server: &mut Server, tool: &str, arguments: Value| call(server, tool, arguments);
    let count = |answer: &Value| answer["structuredContent"]["kept_from_agents"].as_u64();
    // Nobody kept: every message is given.
    let mut open = Server::new(&config, "en");
    for tool in ["search_mail", "mailbox"] {
        let all = ids(&mut open, tool, json!({}));
        assert!(MAIL.iter().all(|(subject, _)| text(&all).contains(subject)) && count(&all) == Some(0), "{tool}: {all}");
    }
    assert!(text(&ids(&mut open, "get_draft", json!({ "draft": draft_uri }))).contains("Quillwort draft"));

    set_toml_literal(&config, "clients.protect.keep_tied", "true").unwrap();
    let mut server = Server::new(&config, "en");
    for (tool, arguments) in [("search_mail", json!({})), ("search_mail", json!({ "query": "quillwort" })), ("search_mail", json!({ "query": "inside", "in_text": true })), ("mailbox", json!({})), ("mailbox", json!({ "kind": "sent" })), ("porch", json!({ "all": true, "open": true })), ("list_projects", json!({ "id": "quill" }))] {
        let said = ids(&mut server, tool, arguments.clone());
        assert!(said["isError"] != true && !said.to_string().contains("Quillwort"), "{tool} {arguments}: {said}");
        let least = if matches!(tool, "search_mail" | "mailbox") { 4 } else { 1 };
        assert!(count(&said) >= Some(least), "{tool} {arguments}: counted: {said}");
    }
    assert!(text(&ids(&mut server, "search_mail", json!({}))).contains("Plain words"), "the rest of the project's mail stays open");
    assert!(!ids(&mut server, "find", json!({ "query": "Quillwort" })).to_string().contains("Quillwort "), "find");
    for (n, (subject, kept)) in MAIL.iter().enumerate() {
        let uri = sioul_core::links::mail_uri(&id_of(n));
        for (tool, arguments) in [
            ("read_message", json!({ "message": uri })),
            ("read_message", json!({ "message": uri, "html": true, "headers": true })),
            ("links", json!({ "uri": uri })),
            ("draft_reply", json!({ "message": uri, "body": "Thank you." })),
            ("spam_label", json!({ "message": uri, "label": "ham" })),
            ("update_message", json!({ "message": uri, "fields": { "seen": false } })),
        ] {
            let said = ids(&mut server, tool, arguments);
            if *kept {
                assert!(said["isError"] == true && text(&said).contains("is kept from agents: it belongs") && !said.to_string().contains(subject), "{tool}, {subject}: {said}");
            } else {
                assert!(!text(&said).contains("is kept from agents: it belongs"), "{tool}, {subject}: {said}");
            }
        }
    }
    let said = ids(&mut server, "get_draft", json!({ "draft": draft_uri }));
    assert!(said["isError"] == true && text(&said).contains("is kept from agents: it belongs"), "{said}");

    for made in Draft::all().into_iter().filter(|d| d.account == "kept-client") {
        let _ = std::fs::remove_file(made.path());
    }
    std::fs::remove_file(&card).unwrap();
}

/// A note tied to a client, moved by an agent, then its folder, then renamed: the client's tie
/// follows each time, and the rename's Undo gives it its first name again.
#[test]
fn a_client_s_tie_follows_the_note_an_agent_moves() {
    use sioul_core::clients::door::{self, Memory};
    use sioul_core::clients::{address::Address, record, ties};
    let _lock = home_lock();
    let _ = home();
    let mut server = super::server();
    let note = call(&mut server, "add_note", json!({ "title": "Floor plan", "folder": "plans-of-a-client" }));
    let path = note["structuredContent"]["path"].as_str().unwrap_or_else(|| panic!("{note}")).to_string();
    let files = std::sync::Arc::new(Memory::new());
    let client = record::make(files.as_ref(), "Zz Floor Atelier", &[], record::Billing::default()).unwrap();
    ties::tie(files.as_ref(), &Address::Client { id: client.id.clone() }, &sioul_core::notes::uri_of(&path), &ties::Said::default()).unwrap();
    let tied = || ties::ties_of(files.as_ref(), &client.id).unwrap().items.into_iter().map(|t| t.other).collect::<Vec<_>>();
    door::install(files.clone());
    let moved = call(&mut server, "move_note", json!({ "note": path, "folder": "" }));
    let after_move = tied();
    let back = call(&mut server, "move_note", json!({ "note": "Floor plan.md", "folder": "plans-of-a-client" }));
    let folder = call(&mut server, "change_folder", json!({ "store": "notes", "act": "rename", "folder": "plans-of-a-client", "name": "plans-kept" }));
    let after_folder = tied();
    let renamed = call(&mut server, "update_note", json!({ "note": "plans-kept/Floor plan.md", "fields": { "path": "plans-kept/Ground plan.md" } }));
    let after_rename = tied();
    let said = sioul_core::agentwrites::since(0).0.pop().unwrap();
    let undone = said.put_back();
    let after_undo = tied();
    door::uninstall();
    for answer in [&moved, &back, &folder, &renamed] {
        assert_ne!(answer["isError"], true, "{answer}");
    }
    let named = |path: &str| vec![sioul_core::notes::uri_of(path)];
    assert_eq!(after_move, named("Floor plan.md"));
    assert_eq!(after_folder, named("plans-kept/Floor plan.md"));
    assert_eq!(after_rename, named("plans-kept/Ground plan.md"));
    assert!(undone && after_undo == named("plans-kept/Floor plan.md"), "{undone} {after_undo:?}");
    assert!(!said.line.contains("Zz Floor") && !serde_json::to_string(&said.files).unwrap().contains(&client.id), "the client is never named: {said:?}");
}

/// A client's file that does not open, nobody kept: every card is, and the answers say why and
/// that Settings does not open it, without saying who.
#[test]
fn a_client_s_file_that_does_not_open_is_said_to_the_agent() {
    use sioul_core::clients::door::{self, Memory};
    use sioul_core::clients::record;
    let _lock = home_lock();
    let _ = home();
    let book = vdir::collections(Kind::Contacts).into_iter().next().unwrap();
    let card = book.dir.join("zz-sedge.vcf");
    std::fs::write(&card, "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:zz-sedge\r\nFN:Zz Sedge\r\nEMAIL:zz@sedge.example\r\nEND:VCARD\r\n").unwrap();
    let files = std::sync::Arc::new(Memory::new());
    let client = record::make(files.as_ref(), "Zz Reed Atelier", &[], record::Billing::default()).unwrap();
    door::install(files.clone());
    let mut server = super::server();
    let uri = sioul_core::links::contact_uri("zz-sedge");
    let open = call(&mut server, "links", json!({ "uri": uri }));
    files.damage(&record::record_path(&client.id));
    let closed = call(&mut server, "links", json!({ "uri": uri }));
    let listed = call(&mut server, "clients", json!({}));
    door::uninstall();
    std::fs::remove_file(&card).unwrap();
    assert!(open["isError"] != true && !text(&open).contains("does not open now"), "{open}");
    for said in [&closed, &listed] {
        assert!(text(said).contains("who is kept from agents can't be told") && !said.to_string().contains("Zz Reed") && !said.to_string().contains("Zz Sedge"), "{said}");
    }
}
