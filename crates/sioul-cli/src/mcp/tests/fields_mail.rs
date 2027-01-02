// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Mail's every field through MCP (step 7 of the plan of 12 December 2026;
//! docs/mcp.md, "Mail"): a message with every field set, read whole through
//! `read_message` (the mailbox's row of it and what the message says), its
//! HTML, its headers and its attachments masked as its text; every field a
//! message's change writes asked of Sioul's window (`agentmail`), never done
//! by the agent itself, nothing asked for what is refused; a message gone
//! for good only through its closed door; a draft read whole, every field
//! written through `update_draft`, put back by Undo, deleted through the
//! window. In a configuration of its own: the home's, with an address of
//! its own and its folders, and one topic.

use super::{Server, call, home, home_lock, said_about, shown, text, write_config_with};
use jiff::{ToSpan, Zoned};
use serde_json::{Map, Value, json};
use sioul_core::agentmail::{self, Ask, Asked};
use sioul_core::compose::Draft;
use sioul_core::fields;
use sioul_core::folders::{Folder, Role, folder};
use std::path::PathBuf;

/// The address of this file's own, by its account's id.
const ACCOUNT: &str = "fields-mail";

/// A message's file name in a folder, as a sync names it: its UIDVALIDITY 5, its UID.
fn name_of(uid: u32, flags: &str) -> String {
    format!("17770001{uid:02}.U5-{uid}.fields{}2,{flags}", sioul_core::maildir::INFO)
}

/// The configuration of this file's tests (made once): the home's, its own
/// address beside with its folders (inbox, archive, trash, junk) and its
/// messages, and one topic of the person's. Returns its path and the
/// address's folders.
fn setup() -> (PathBuf, Vec<Folder>) {
    let home = home();
    let config = home.root.join("config/sioul/fields-mail.toml");
    let maildir = home.root.join("mail/fields-mail");
    let folders = vec![folder("INBOX", Some("/"), Some(Role::Inbox)), folder("Archive", Some("/"), Some(Role::Archive)), folder("Trash", Some("/"), Some(Role::Trash)), folder("Junk", Some("/"), Some(Role::Junk))];
    if config.exists() {
        return (config, folders);
    }
    let account = format!(
        "[[account]]\nid = \"{ACCOUNT}\"\nkind = \"imap\"\naddress = \"jane@fields.example\"\nhost = \"imap.fields.example\"\nmaildir = \"{}\"\ntrusted_authserv_ids = [\"mx.example.org\"]\n\n[[topic]]\nid = \"choir\"\nname = \"Choir\"\n\n[mcp]\n",
        maildir.display().to_string().replace('\\', "\\\\")
    );
    let source = std::fs::read_to_string(&home.config).unwrap().replacen("[mcp]\n", &account, 1);
    write_config_with(&config, &source, "language", "\"en\"");
    let saved: String = folders.iter().map(|f| format!("[[folder]]\nname = \"{}\"\ndisplay = \"{}\"\nrole = \"{}\"\nlocal = \"{}\"\n", f.name, f.display, serde_json::to_value(f.role).unwrap().as_str().unwrap(), f.local)).collect();
    let list = sioul_core::folders::saved_path(ACCOUNT);
    std::fs::create_dir_all(list.parent().unwrap()).unwrap();
    std::fs::write(&list, saved).unwrap();
    for f in &folders {
        for sub in ["tmp", "new", "cur"] {
            std::fs::create_dir_all(maildir.join(&f.local).join(sub)).unwrap();
        }
    }
    let date = Zoned::now().checked_sub(1.days()).unwrap().strftime("%a, %d %b %Y %H:%M:%S %z").to_string();
    let pass = "Authentication-Results: mx.example.org; dkim=pass header.d=fields.example; spf=pass smtp.mailfrom=fields.example; dmarc=pass header.from=fields.example";
    // Every field set: its people, what it answers, its HTML beside its text, a text and a PDF attached.
    let every = format!(
        "{pass}\nFrom: Lena <lena@fields.example>\nTo: Jane <jane@fields.example>\nCc: Bo <bo@fields.example>\nReply-To: desk@fields.example\nSubject: =?utf-8?q?R=C3=A9union_notes?=\nDate: {date}\nMessage-ID: <every-field-1@fields.example>\nIn-Reply-To: <earlier-1@fields.example>\nReferences: <start-1@fields.example> <earlier-1@fields.example>\nMIME-Version: 1.0\nContent-Type: multipart/mixed; boundary=\"mixed\"\n\n--mixed\nContent-Type: multipart/alternative; boundary=\"alt\"\n\n--alt\nContent-Type: text/plain; charset=UTF-8\n\nThe notes of the meeting are attached.\n--alt\nContent-Type: text/html; charset=UTF-8\n\n<p>The notes of the <b>meeting</b> are attached.</p>\n--alt--\n--mixed\nContent-Type: text/plain; name=\"notes.txt\"\nContent-Disposition: attachment; filename=\"notes.txt\"\n\nBring the chairs.\n--mixed\nContent-Type: application/pdf; name=\"plan.pdf\"\nContent-Disposition: attachment; filename=\"plan.pdf\"\nContent-Transfer-Encoding: base64\n\nJVBERi0xLjQK\n--mixed--\n"
    );
    // A code in its text, its HTML, a header and an attachment.
    let code = format!(
        "{pass}\nFrom: Bank <no-reply@fields.example>\nTo: jane@fields.example\nSubject: Your security code\nX-Note: Your code 482913\nDate: {date}\nMessage-ID: <code-mail-1@fields.example>\nMIME-Version: 1.0\nContent-Type: multipart/mixed; boundary=\"mixed\"\n\n--mixed\nContent-Type: multipart/alternative; boundary=\"alt\"\n\n--alt\nContent-Type: text/plain; charset=UTF-8\n\nYour security code is: 482913.\nIt is valid for 10 minutes.\n--alt\nContent-Type: text/html; charset=UTF-8\n\n<p>Your security code:</p><p><b>482913</b></p><a href=\"https://bank.fields.example/login?c=482913\">Sign in</a>\n--alt--\n--mixed\nContent-Type: text/plain; name=\"code.txt\"\nContent-Disposition: attachment; filename=\"code.txt\"\n\nCode: 482913\n--mixed--\n"
    );
    let plain = |id: &str, subject: &str| format!("{pass}\nFrom: Lena <lena@fields.example>\nTo: jane@fields.example\nSubject: {subject}\nDate: {date}\nMessage-ID: <{id}>\n\nA few words.\n");
    // A list's letter, with its one click (RFC 8058): what an agent may ask to leave, once allowed.
    let listed = format!("{pass}\nFrom: Choir news <news@fields.example>\nTo: jane@fields.example\nSubject: This week at the choir\nDate: {date}\nMessage-ID: <list-1@fields.example>\nList-Id: Choir news <choir.fields.example>\nList-Unsubscribe: <https://fields.example/u/1>\nList-Unsubscribe-Post: List-Unsubscribe=One-Click\n\nRehearsal on Thursday.\n");
    for (at, uid, flags, raw) in [(0, 1, "", every), (0, 2, "S", code), (2, 3, "S", plain("binned-1@fields.example", "Old leaflet")), (0, 4, "S", plain("deleted-1@fields.example", "Leaflet to delete")), (0, 5, "S", listed)] {
        std::fs::write(maildir.join(&folders[at].local).join("cur").join(name_of(uid, flags)), raw.replace('\n', "\r\n")).unwrap();
    }
    (config, folders)
}

/// A record read through MCP: `fields` of an answer, every field the table gives agents in it, none other.
fn record(answer: &Value, kind: &str) -> Map<String, Value> {
    assert_eq!(answer["isError"], false, "{answer}");
    let fields = answer["structuredContent"]["fields"].as_object().cloned().unwrap_or_else(|| panic!("no fields: {answer}"));
    for name in fields::readable(kind) {
        assert!(fields.contains_key(&name), "{kind}: {name} is not read through MCP: {answer}");
    }
    for name in fields.keys() {
        assert!(fields::readable(kind).contains(name), "{kind}: {name} is read but not in the table");
    }
    fields
}

/// Every ask in the window's journal of mail.
fn asks() -> Vec<Asked> {
    agentmail::since(0).0
}

/// The acts of the last ask about `uri`, by their words.
fn last_acts(uri: &str) -> Vec<(String, String)> {
    asks()
        .into_iter()
        .rev()
        .find_map(|a| match a.ask {
            Ask::Message { uri: asked, acts, .. } if asked == uri => Some(acts.into_iter().map(|act| (act.act, act.target)).collect()),
            _ => None,
        })
        .unwrap_or_default()
}

/// The tools that write a message or a draft take each field they write in
/// `fields`, described from the field's documentation.
#[test]
fn the_mail_tools_take_every_field_they_write() {
    for (tool, kind) in [("update_message", "message"), ("update_draft", "draft")] {
        super::groups::takes(tool, kind);
    }
    assert!(!agentmail::ACTS.iter().any(|act| act.contains("unsubscribe") || act.contains("leave") || act.contains("send")), "nothing an agent asks sends");
}

/// A message's every field read through `read_message`: the mailbox's row
/// of it and what the message says, its HTML and its headers asked, its
/// encoded subject read; a text attachment given, a PDF kept back while the
/// masks hold.
#[test]
fn every_field_of_a_message_is_read_through_mcp() {
    let _home = home_lock();
    let (config, _) = setup();
    let mut server = Server::new(&config, "en");
    let read = call(&mut server, "read_message", json!({ "message": "mid:every-field-1@fields.example", "html": true, "headers": true }));
    let fields = record(&read, "message");
    assert_eq!(fields["uri"], "mid:every-field-1@fields.example", "{read}");
    assert_eq!((fields["account"].as_str(), fields["folder"].as_str()), (Some(ACCOUNT), Some("INBOX")), "{read}");
    assert!(fields["role"].is_string(), "{read}");
    assert_eq!((fields["read"].as_bool(), fields["flagged"].as_bool(), fields["junk"].as_bool(), fields["answered"].as_bool()), (Some(false), Some(false), Some(false), Some(false)), "{read}");
    assert_eq!(fields["listed"], true, "the mailbox lists it, its row read: {read}");
    assert!(fields["who"].as_str().is_some_and(|w| w.contains("Lena")) && fields["kinds"] == json!(["received"]), "{read}");
    assert_eq!(fields["subject"], "Réunion notes");
    assert_eq!(fields["from"], json!({ "name": "Lena", "address": "lena@fields.example" }));
    assert!(fields["to"].to_string().contains("jane@fields.example") && fields["cc"].to_string().contains("bo@fields.example"), "{read}");
    assert!(fields["reply_to"].to_string().contains("desk@fields.example"), "{read}");
    assert_eq!(fields["in_reply_to"], "<earlier-1@fields.example>");
    assert_eq!(fields["references"], json!(["<start-1@fields.example>", "<earlier-1@fields.example>"]));
    assert_eq!(fields["message_id"], "every-field-1@fields.example");
    assert!(fields["headers"].as_array().unwrap().iter().any(|h| h[0] == "Subject" && h[1] == "Réunion notes"), "encoded words read: {read}");
    assert!(fields["html"].as_str().is_some_and(|h| h.contains("meeting")) && fields["text"].as_str().is_some_and(|t| t.contains("notes of the meeting")), "{read}");
    let attached: Vec<&str> = fields["attachments"].as_array().unwrap().iter().filter_map(|a| a["name"].as_str()).collect();
    assert_eq!(attached, ["notes.txt", "plan.pdf"], "{read}");
    assert!(text(&read).contains("Its headers, top to bottom") && text(&read).contains("Its HTML version"), "{}", text(&read));
    // Without html, the record says null for it; the rest the same.
    let plain = call(&mut server, "read_message", json!({ "message": "mid:every-field-1@fields.example" }));
    assert!(record(&plain, "message")["html"].is_null(), "{plain}");
    // A text attached: its words, framed; a PDF: kept back, said.
    let index = |name: &str| fields["attachments"].as_array().unwrap().iter().find(|a| a["name"] == name).and_then(|a| a["index"].as_u64()).unwrap();
    let notes = call(&mut server, "read_message", json!({ "message": "mid:every-field-1@fields.example", "attachment": index("notes.txt") }));
    assert_eq!(notes["structuredContent"]["attachment"]["given"], true, "{notes}");
    assert!(notes["structuredContent"]["attachment"]["text"].as_str().is_some_and(|t| t.contains("Bring the chairs")) && text(&notes).contains("Bring the chairs"), "{notes}");
    let pdf = call(&mut server, "read_message", json!({ "message": "mid:every-field-1@fields.example", "attachment": index("plan.pdf") }));
    assert_eq!((pdf["structuredContent"]["attachment"]["given"].as_bool(), pdf["structuredContent"]["attachment"]["base64"].is_null()), (Some(false), true), "{pdf}");
    assert!(text(&pdf).contains("not text"), "{}", text(&pdf));
    let none = call(&mut server, "read_message", json!({ "message": "mid:every-field-1@fields.example", "attachment": 9 }));
    assert_eq!(none["isError"], true, "{none}");
    // In the trash, the mailbox lists it not: what only it computes is null, the rest is read.
    let binned = record(&call(&mut server, "read_message", json!({ "message": "mid:binned-1@fields.example" })), "message");
    assert_eq!((binned["listed"].as_bool(), binned["folder"].as_str(), binned["read"].as_bool()), (Some(false), Some("Trash"), Some(true)), "{binned:?}");
    assert_eq!(binned["kinds"], json!(["trash"]));
}

/// A code a message carries is hidden in its HTML, its headers and its
/// attachment's text as in its text, links beside it; never found again by
/// its digits in any answer.
#[test]
fn a_message_s_secrets_stay_masked_in_its_html_headers_and_attachments() {
    let _home = home_lock();
    let (config, _) = setup();
    let mut server = Server::new(&config, "en");
    let read = call(&mut server, "read_message", json!({ "message": "mid:code-mail-1@fields.example", "html": true, "headers": true }));
    let fields = record(&read, "message");
    assert!(!shown(&read).contains("482913") && !shown(&read).contains("bank.fields.example/login"), "{read}");
    assert!(fields["html"].is_null() && read["structuredContent"]["html"].is_null(), "tags cut a code in ways no search finds: {read}");
    assert!(fields["headers"].as_array().unwrap().iter().any(|h| h[0] == "X-Note" && h[1].as_str().is_some_and(|v| v.contains("[code hidden]"))), "{read}");
    let attachment = call(&mut server, "read_message", json!({ "message": "mid:code-mail-1@fields.example", "attachment": 0 }));
    assert_eq!(attachment["structuredContent"]["attachment"]["given"], true, "{attachment}");
    assert!(!shown(&attachment).contains("482913"), "{attachment}");
}

/// A message with an HTML version only, on one line, its code in a cell of its own between two
/// others: hidden in its text, its preview, the search, a draft that quotes it; never found by its
/// digits. An IBAN cut by its blocks too.
#[test]
fn a_page_on_one_line_shows_no_code_to_an_agent() {
    let _home = home_lock();
    let (config, folders) = setup();
    let pass = "Authentication-Results: mx.example.org; dkim=pass header.d=fields.example; spf=pass smtp.mailfrom=fields.example; dmarc=pass header.from=fields.example";
    let date = Zoned::now().checked_sub(1.days()).unwrap().strftime("%a, %d %b %Y %H:%M:%S %z").to_string();
    let message = |id: &str, subject: &str, html: &str| format!("{pass}\nFrom: Lena <lena@fields.example>\nTo: jane@fields.example\nSubject: {subject}\nDate: {date}\nMessage-ID: <{id}@fields.example>\nMIME-Version: 1.0\nContent-Type: text/html; charset=UTF-8\n\n{html}\n").replace('\n', "\r\n");
    let place = home().root.join("mail/fields-mail").join(&folders[0].local).join("cur");
    let code = "<table><tr><td>Hello from the zephyrdesk</td></tr><tr><td>Your security code is</td><td>573914</td><td>It expires in 10 minutes</td></tr></table>";
    std::fs::write(place.join(name_of(40, "S")), message("one-line-code-1", "Signing in 573914", code)).unwrap();
    let iban = "<div>Hello from the zephyrdesk</div><div>Pay to</div><div>FR76</div><div>3000</div><div>6000</div><div>0112</div><div>3456</div><div>7890</div><div>189</div><div>Thanks</div>";
    std::fs::write(place.join(name_of(41, "S")), message("one-line-iban-1", "The rent", iban)).unwrap();
    let mut server = Server::new(&config, "en");
    for (id, hidden) in [("one-line-code-1", "573914"), ("one-line-iban-1", "0112")] {
        for html in [false, true] {
            let read = call(&mut server, "read_message", json!({ "message": format!("mid:{id}@fields.example"), "html": html }));
            assert!(!shown(&read).contains(hidden) && shown(&read).contains("zephyrdesk"), "{read}");
            assert!(record(&read, "message")["html"].is_null(), "{read}");
        }
    }
    let porch = call(&mut server, "porch", json!({ "open": true, "all": true }));
    assert!(!shown(&porch).contains("573914"), "{porch}");
    let found = call(&mut server, "search_mail", json!({ "query": "zephyrdesk", "in_text": true }));
    assert!(shown(&found).contains("one-line-code-1") && !shown(&found).contains("573914"), "{found}");
    let by_digits = call(&mut server, "search_mail", json!({ "query": "573914", "in_text": true }));
    assert!(!shown(&by_digits).contains("one-line-code-1"), "{by_digits}");
    let listed = call(&mut server, "mailbox", json!({}));
    assert!(!shown(&listed).contains("573914"), "{listed}");
    let drafted = call(&mut server, "draft_reply", json!({ "message": "mid:one-line-code-1@fields.example", "body": "Thank you." }));
    assert!(!shown(&drafted).contains("573914"), "{drafted}");
}

/// A picture a message's text names is among its attachments for an agent,
/// who reads no picture drawn, and is given by its index (until 29 December
/// 2026 it was left out of the list as soon as the text named it).
#[test]
fn a_picture_the_text_names_reaches_an_agent() {
    let _home = home_lock();
    let (config, folders) = setup();
    let pass = "Authentication-Results: mx.example.org; dkim=pass header.d=fields.example; spf=pass smtp.mailfrom=fields.example; dmarc=pass header.from=fields.example";
    let date = Zoned::now().checked_sub(1.days()).unwrap().strftime("%a, %d %b %Y %H:%M:%S %z").to_string();
    let raw = format!(
        "{pass}\nFrom: Lena <lena@fields.example>\nTo: jane@fields.example\nSubject: The scan\nDate: {date}\nMessage-ID: <scan-picture-1@fields.example>\nMIME-Version: 1.0\nContent-Type: multipart/related; boundary=\"rel\"\n\n--rel\nContent-Type: text/html; charset=UTF-8\n\n<p>The scan: <img src=\"cid:scan@fields.example\"></p>\n--rel\nContent-Type: image/png\nContent-ID: <scan@fields.example>\nContent-Transfer-Encoding: base64\n\niVBORw0KGgoAAAANSUhEUgAAACgAAAAUCAYAAAA=\n--rel--\n"
    );
    std::fs::write(home().root.join("mail/fields-mail").join(&folders[0].local).join("cur").join(name_of(30, "S")), raw.replace('\n', "\r\n")).unwrap();
    let mut server = Server::new(&config, "en");
    let read = call(&mut server, "read_message", json!({ "message": "mid:scan-picture-1@fields.example" }));
    let fields = record(&read, "message");
    let listed = fields["attachments"].as_array().cloned().unwrap_or_default();
    assert!(listed.iter().any(|a| a["index"] == 0 && a["mime"] == "image/png"), "{read}");
    let given = call(&mut server, "read_message", json!({ "message": "mid:scan-picture-1@fields.example", "attachment": 0 }));
    assert_eq!(given["isError"], false, "{given}");
    assert_eq!(given["structuredContent"]["attachment"]["about"]["mime"], "image/png", "{given}");
}

/// Every field a message's change writes, asked of Sioul's window in the
/// order it does them (the marks, the topic, then the move), the file left
/// as it was (the agent changes nothing itself); each refusal asks nothing;
/// a message in the trash goes for good only through its door, closed.
#[test]
fn every_field_of_a_message_is_asked_of_the_window() {
    let _home = home_lock();
    let (config, folders) = setup();
    let mut server = Server::new(&config, "en");
    let uri = "mid:every-field-1@fields.example";
    let file = home().root.join("mail/fields-mail").join(&folders[0].local).join("cur").join(name_of(1, ""));
    let read = call(&mut server, "read_message", json!({ "message": uri }));
    let whole = record(&read, "message");
    // Every field the table writes, each changed.
    let changes = json!({ "read": true, "flagged": true, "topic_id": "choir", "folder": "archive" });
    for name in fields::writable("message") {
        assert!(changes.get(&name).is_some() || name == "junk" || name == "standing", "the guard changes {name} too");
    }
    let before = asks().len();
    let asked = call(&mut server, "update_message", json!({ "message": uri, "fields": changes }));
    assert_eq!(asked["isError"], false, "{asked}");
    assert_eq!(asks().len(), before + 1, "one ask");
    assert_eq!(last_acts(uri), [("read".to_string(), String::new()), ("flag".into(), String::new()), ("topic".into(), "choir".into()), ("archive".into(), String::new())]);
    let line = asks().last().map(|a| a.line.clone()).unwrap_or_default();
    assert!(line.contains("An AI agent changed “Réunion notes”") && line.contains("marked read") && line.contains("archived"), "{line}");
    assert!(file.exists(), "the agent changed nothing itself: {}", file.display());
    assert!(text(&asked).contains("Asked of Sioul's window"), "{}", text(&asked));
    // Legitimate, usurped or spam (15 December 2026): read as the card reads it; spam is Spam, asked
    // of the window; usurped needs the address's folder for it, which Sioul never makes.
    assert_eq!(whole["standing"], "legitimate", "{whole:?}");
    let spam = call(&mut server, "update_message", json!({ "message": uri, "fields": { "standing": "spam" } }));
    assert_eq!(spam["isError"], false, "{spam}");
    assert_eq!(last_acts(uri), [("junk".to_string(), String::new())]);
    // Junk alone: said spam, asked; never a list left.
    let junk = call(&mut server, "update_message", json!({ "message": uri, "fields": { "junk": true } }));
    assert_eq!(junk["isError"], false, "{junk}");
    assert_eq!(last_acts(uri), [("junk".to_string(), String::new())]);
    // A folder by its server's name; the one it lies in already: nothing.
    let moved = call(&mut server, "update_message", json!({ "message": uri, "fields": { "folder": "Trash" } }));
    assert_eq!(last_acts(uri), [("trash".to_string(), String::new())], "{moved}");
    let still = call(&mut server, "update_message", json!({ "message": uri, "fields": { "folder": "inbox" } }));
    assert_eq!(still["structuredContent"]["changed"], false, "{still}");
    // The whole record given back: nothing to change, nothing asked.
    let count = asks().len();
    let same = call(&mut server, "update_message", json!({ "message": uri, "fields": whole }));
    assert_eq!((same["isError"].as_bool(), same["structuredContent"]["changed"].as_bool()), (Some(false), Some(false)), "{same}");
    // Refused, saying why, nothing asked.
    for (asked, says) in [
        (json!({ "subject": "Another" }), "read only"),
        (json!({ "nope": 1 }), "takes no field"),
        (json!({ "junk": true, "folder": "archive" }), "give one of them"),
        (json!({ "standing": "spam", "junk": true }), "give one of them"),
        (json!({ "standing": "phishing" }), "legitimate, usurped or spam"),
        (json!({ "standing": "usurped" }), "no folder for usurped mail"),
        (json!({ "folder": "Nowhere" }), "no folder of this address"),
        (json!({ "topic_id": "nope" }), "none of the person's topics"),
    ] {
        let refused = call(&mut server, "update_message", json!({ "message": uri, "fields": asked }));
        assert!(refused["isError"] == true && text(&refused).contains(says), "{asked}: {refused}");
    }
    let kept = call(&mut server, "update_message", json!({ "message": "mid:zeugma-1@finances.example", "fields": { "read": false } }));
    assert!(kept["isError"] == true && text(&kept).contains("kept from agents"), "{kept}");
    let away = call(&mut server, "update_message", json!({ "message": "mid:nowhere-fields@fields.example", "fields": { "read": true } }));
    assert_eq!(away["isError"], true, "{away}");
    // In the trash already: for good, through its door alone, closed.
    let binned = call(&mut server, "delete_message", json!({ "message": "mid:binned-1@fields.example" }));
    assert!(binned["isError"] == true && text(&binned).contains("Delete mail from the trash for good"), "{binned}");
    assert_eq!(asks().len(), count, "nothing asked for what was refused");
    // Elsewhere: into the trash, asked of the window.
    let deleted = call(&mut server, "delete_message", json!({ "message": "mid:deleted-1@fields.example" }));
    assert_eq!(deleted["isError"], false, "{deleted}");
    assert_eq!(last_acts("mid:deleted-1@fields.example"), [("trash".to_string(), String::new())]);
    assert!(asks().last().is_some_and(|a| matches!(&a.ask, Ask::Message { gone_for_good: false, account, .. } if account == ACCOUNT)));
}

/// A draft's every field read through `get_draft` and written through
/// `update_draft`, read back as written, put back by Undo; each refusal
/// writes nothing; a message of the outbox never changed; a draft deleted
/// through the window.
/// A draft's « From » changed through MCP, its words not: a signature typed
/// in the text gives way to the new address's, even when the text holds its
/// words, as in the window; one that goes below the text leaves it alone.
#[test]
fn a_draft_s_signature_follows_its_address_through_mcp() {
    let _home = home_lock();
    let (config, _) = setup();
    // This file's configuration, each address with its signature: the home's long, this one's short.
    let signed = config.with_file_name("fields-mail-signed.toml");
    let source = std::fs::read_to_string(&config).unwrap().replacen("[[account]]\nid = \"home\"\n", "[[account]]\nid = \"home\"\nsignature = \"Jane Doe\\nArchitect\"\n", 1).replacen(&format!("id = \"{ACCOUNT}\"\n"), &format!("id = \"{ACCOUNT}\"\nsignature = \"Jane\"\n"), 1);
    std::fs::write(&signed, source).unwrap();
    let mut server = Server::new(&signed, "en");
    let made = call(&mut server, "draft_message", json!({ "to": ["Lena <lena@fields.example>"], "subject": "Signed draft", "body": "Hello, Jane here.\n\n-- \nJane Doe\nArchitect", "account": "home" }));
    assert_eq!(made["isError"], false, "{made}");
    let uri = format!("sioul:draft/{}", made["structuredContent"]["id"].as_str().unwrap());
    let of = |server: &mut Server| {
        let read = record(&call(server, "get_draft", json!({ "draft": uri })), "draft");
        (read["signature_below"].as_bool().unwrap(), read["body"].as_str().unwrap().to_string())
    };
    // Signed in its text by the agent: none goes below it too.
    assert!(!of(&mut server).0);
    let changed = call(&mut server, "update_draft", json!({ "draft": uri, "fields": { "account": ACCOUNT } }));
    assert_eq!(changed["isError"], false, "{changed}");
    assert_eq!(of(&mut server), (false, "Hello, Jane here.\n\n-- \nJane".to_string()));
    // Below the text, the signature is the address's own at Send: another address changes no word.
    for fields in [json!({ "body": "Hello, Jane here.", "signature_below": true }), json!({ "account": "home" })] {
        let changed = call(&mut server, "update_draft", json!({ "draft": uri, "fields": fields }));
        assert_eq!(changed["isError"], false, "{changed}");
    }
    assert_eq!(of(&mut server), (true, "Hello, Jane here.".to_string()));
    // Its words written again with the signature at their end, no "-- " above: none below too, and it follows the address.
    for (fields, held) in [(json!({ "body": "Hello.\nJane Doe\nArchitect" }), "Hello.\nJane Doe\nArchitect"), (json!({ "account": ACCOUNT }), "Hello.\nJane")] {
        let changed = call(&mut server, "update_draft", json!({ "draft": uri, "fields": fields }));
        assert_eq!(changed["isError"], false, "{changed}");
        assert_eq!(of(&mut server), (false, held.to_string()));
    }
    let _ = call(&mut server, "delete_draft", json!({ "draft": uri }));
}

/// Two files of one name in a draft, one given back: which one goes is not said, nothing changes.
#[test]
fn two_files_of_one_name_in_a_draft_are_never_told_apart_by_guess() {
    let _home = home_lock();
    let (config, _) = setup();
    let mut server = Server::new(&config, "en");
    let made = call(&mut server, "draft_message", json!({ "to": ["lena@fields.example"], "subject": "Plum draft", "body": "Two lists.", "account": "home" }));
    let id = made["structuredContent"]["id"].as_str().unwrap().to_string();
    let uri = format!("sioul:draft/{id}");
    let files: Vec<PathBuf> = ["plum-one", "plum-two"].iter().map(|dir| home().root.join("store").join(dir).join("plum-list.txt")).collect();
    for file in &files {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "A list.").unwrap();
    }
    let mut set = |names: Value| call(&mut server, "update_draft", json!({ "draft": uri, "fields": { "attachments": names } }));
    let two = set(json!([files[0].display().to_string(), files[1].display().to_string()]));
    assert_eq!(two["isError"], false, "{two}");
    let one = set(json!(["plum-list.txt"]));
    assert!(one["isError"] == true && text(&one).contains("2 files named"), "{one}");
    assert_eq!(Draft::by_id(&id).unwrap().attachments, files, "nothing changed");
    // One by its whole path, the other by its name, in any order: each is said.
    for asked in [json!(["plum-list.txt", files[1].display().to_string()]), json!([files[0].display().to_string(), "plum-list.txt"])] {
        let both = set(asked);
        assert_eq!(both["isError"], false, "{both}");
        assert_eq!(Draft::by_id(&id).unwrap().attachments, files);
    }
    // All of them taken off, or all kept: said whole.
    assert_eq!(set(json!(["plum-list.txt", "plum-list.txt"]))["structuredContent"]["changed"], false);
    assert_eq!(set(json!([]))["isError"], false);
    assert!(Draft::by_id(&id).unwrap().attachments.is_empty());
    let _ = call(&mut server, "delete_draft", json!({ "draft": uri }));
    for file in &files {
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }
}

#[test]
fn every_field_of_a_draft_is_read_and_written_through_mcp() {
    let _home = home_lock();
    let (config, _) = setup();
    let mut server = Server::new(&config, "en");
    let made = call(&mut server, "draft_message", json!({ "to": ["Lena <lena@fields.example>"], "subject": "Quince draft", "body": "First words.", "account": "home" }));
    assert_eq!(made["isError"], false, "{made}");
    let id = made["structuredContent"]["id"].as_str().unwrap().to_string();
    let uri = format!("sioul:draft/{id}");
    let got = call(&mut server, "get_draft", json!({ "draft": uri }));
    let whole = record(&got, "draft");
    assert_eq!((whole["subject"].as_str(), whole["account"].as_str(), whole["kind"].as_str()), (Some("Quince draft"), Some("home"), Some("new")), "{got}");
    assert!(text(&got).contains("First words.") && text(&got).contains("Not sent"), "{}", text(&got));
    let path = Draft::by_id(&id).unwrap().path();
    let before = std::fs::read_to_string(&path).unwrap();
    // Every field the table writes, each changed.
    // A file of the notes folder in no project (open to agents here): the only kind a draft carries besides papers and letters.
    let attach = home().root.join("store").join("quince-notes.txt");
    std::fs::write(&attach, "Bring the chairs.").unwrap();
    let changes = json!({
        "account": ACCOUNT,
        "to": ["Bo <bo@fields.example>"],
        "cc": ["lena@fields.example"],
        "bcc": ["jane@example.org"],
        "subject": "Quince draft, again",
        "body": "Second words.",
        "attachments": [attach.display().to_string()],
        "dropped": [1],
        "sign": true,
        "encrypt": true,
        "signature_below": false,
        "original_goes": "in-text",
        "links": ["sioul:project/housing"],
    });
    for name in fields::writable("draft") {
        assert!(changes.get(&name).is_some(), "the guard changes {name} too");
    }
    let changed = call(&mut server, "update_draft", json!({ "draft": uri, "fields": changes }));
    assert_eq!(changed["isError"], false, "{changed}");
    let after = record(&call(&mut server, "get_draft", json!({ "draft": uri })), "draft");
    for (key, value) in changes.as_object().unwrap() {
        // A file by its name alone, never its place on the disk.
        let value = if key == "attachments" { &json!(["quince-notes.txt"]) } else { value };
        assert_eq!(&after[key], value, "{key} read back as written");
    }
    assert_eq!(Draft::by_id(&id).unwrap().attachments, [attach.clone()], "the file itself is kept");
    let read = call(&mut server, "get_draft", json!({ "draft": uri }));
    assert!(text(&read).contains("Attached: quince-notes.txt\n") && ![&read, &changed].iter().any(|said| said.to_string().contains(&home().root.join("store").display().to_string())), "{read}");
    assert!(text(&changed).contains("NEVER sent"), "{}", text(&changed));
    // The whole record given back: nothing changes.
    let written = std::fs::read_to_string(&path).unwrap();
    let same = call(&mut server, "update_draft", json!({ "draft": uri, "fields": after }));
    assert_eq!(same["structuredContent"]["changed"], false, "{same}");
    // Refused, saying why, nothing written.
    let outside = std::env::temp_dir().join(format!("sioul-quince-outside-{}.txt", std::process::id()));
    std::fs::write(&outside, "elsewhere").unwrap();
    // Sioul's own folder (a message, a record, health): never, whatever the access (a hardening of 27 December 2026).
    let own = sioul_core::config::data_dir().join("quince-own.txt");
    std::fs::write(&own, "a record of Sioul's").unwrap();
    // A note of a project closed to agents, and a file in a hidden folder of the notes.
    let closed = home().root.join("store").join("taxes").join("notice.md");
    let moves = home().root.join("store").join("sioul-supplies-moves");
    std::fs::create_dir_all(&moves).unwrap();
    std::fs::write(moves.join("desk.toml"), "[[moved]]\n").unwrap();
    let hidden = home().root.join("store").join(".hidden-quince");
    std::fs::create_dir_all(&hidden).unwrap();
    std::fs::write(hidden.join("secret.txt"), "hidden").unwrap();
    for (asked, says) in [
        (json!({ "id": "another" }), "read only"),
        (json!({ "outbox": true }), "read only"),
        (json!({ "attachments": [outside.display().to_string()] }), "no file an agent may attach"),
        (json!({ "attachments": [own.display().to_string()] }), "no file an agent may attach"),
        (json!({ "attachments": [closed.display().to_string()] }), "kept from agents"),
        (json!({ "attachments": [hidden.join("secret.txt").display().to_string()] }), "no file an agent may attach"),
        (json!({ "attachments": ["store/quince-notes.txt"] }), "no file an agent may attach"),
        // One of Sioul's own lists, on a device whose lists still live in the notes folder: never a note.
        (json!({ "attachments": [home().root.join("store").join("sioul-cases.toml").display().to_string()] }), "no file an agent may attach"),
        (json!({ "attachments": [home().root.join("store").join("sioul-supplies-moves").join("desk.toml").display().to_string()] }), "no file an agent may attach"),
        (json!({ "to": ["not an address"] }), "not one address"),
        (json!({ "links": ["sioul:project/taxes"] }), "closed to agents"),
        (json!({ "body": "[code hidden] in it" }), "what Sioul hides"),
        (json!({ "nope": 1 }), "takes no field"),
        (json!({ "account": "nowhere" }), "nowhere"),
    ] {
        let refused = call(&mut server, "update_draft", json!({ "draft": uri, "fields": asked }));
        assert!(refused["isError"] == true && text(&refused).contains(says), "{asked}: {refused}");
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), written, "nothing written");
    // Undo: the draft as it was, byte for byte.
    assert!(said_about("Quince draft, again").put_back(), "Undo");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
    // A message of the outbox: read, never changed nor taken out.
    let mut boxed = Draft::new("home");
    boxed.outbox = true;
    boxed.subject = "Quince outbox".into();
    let boxed_path = boxed.save().unwrap();
    let boxed_uri = format!("sioul:draft/{}", boxed.id);
    assert_eq!(record(&call(&mut server, "get_draft", json!({ "draft": boxed_uri })), "draft")["outbox"], true);
    for (tool, arguments) in [("update_draft", json!({ "draft": boxed_uri, "fields": { "subject": "Other" } })), ("delete_draft", json!({ "draft": boxed_uri }))] {
        let refused = call(&mut server, tool, arguments);
        assert!(refused["isError"] == true && text(&refused).contains("outbox"), "{tool}: {refused}");
    }
    // Deleted: asked of the window, which deletes it with its Undo; the file stays until then.
    let deleted = call(&mut server, "delete_draft", json!({ "draft": uri }));
    assert_eq!(deleted["isError"], false, "{deleted}");
    assert!(asks().last().is_some_and(|a| a.ask == Ask::Discard { draft: id.clone() } && a.line.contains("Quince draft")), "{:?}", asks().last());
    assert!(path.exists(), "the window deletes it, not the agent");
    let gone = call(&mut server, "get_draft", json!({ "draft": "sioul:draft/nonesuch" }));
    assert_eq!(gone["isError"], true, "{gone}");
    for file in [path, boxed_path, attach, outside, own] {
        let _ = std::fs::remove_file(file);
    }
    let _ = std::fs::remove_dir_all(hidden);
}

/// Rule 4 of 15 December 2026: leaving a list is a special permission. Closed
/// (the default), the tool is neither listed nor answered and nothing is
/// asked; opened, a list's letter is asked of the window to leave its list
/// (the window asks the switch again and does it as its Unsubscribe button,
/// with Undo); a message that names no list is refused.
#[test]
fn leaving_a_list_is_a_special_permission() {
    let _home = home_lock();
    let (config, _) = setup();
    let listed = |server: &mut Server| super::ask(server, "tools/list", json!({}))["result"]["tools"].as_array().unwrap().iter().any(|t| t["name"] == "unsubscribe");
    let mut closed = Server::new(&config, "en");
    assert!(!listed(&mut closed), "closed by default");
    let before = asks().len();
    let refused = super::ask(&mut closed, "tools/call", json!({ "name": "unsubscribe", "arguments": { "message": "mid:list-1@fields.example" } }));
    assert!(refused["error"]["message"].as_str().is_some_and(|m| m.contains("Unsubscribe from lists")), "{refused}");
    assert_eq!(asks().len(), before, "nothing asked");
    let open = home().root.join("config/sioul/fields-mail-unsubscribe.toml");
    write_config_with(&open, &std::fs::read_to_string(&config).unwrap(), "mcp.unsubscribe", "true");
    let mut server = Server::new(&open, "en");
    assert!(listed(&mut server));
    let asked = call(&mut server, "unsubscribe", json!({ "message": "mid:list-1@fields.example" }));
    assert_eq!(asked["isError"], false, "{asked}");
    assert!(text(&asked).contains("Choir news") && asked["structuredContent"]["done_by"] == "window", "{asked}");
    let last = asks().into_iter().last().expect("asked of the window");
    assert!(matches!(&last.ask, Ask::Unsubscribe { uri, .. } if uri == "mid:list-1@fields.example"), "{last:?}");
    assert!(last.line.contains("Choir news"), "{}", last.line);
    let none = call(&mut server, "unsubscribe", json!({ "message": "mid:every-field-1@fields.example" }));
    assert_eq!(none["isError"], true, "no list: {none}");
    let _ = std::fs::remove_file(open);
}
