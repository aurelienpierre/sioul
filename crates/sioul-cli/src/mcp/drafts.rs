// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A draft's every field through MCP (step 7 of the plan of 12 December
//! 2026; docs/mcp.md, "Mail"): `get_draft` gives a draft of Sioul's Drafts
//! whole in `fields` (the table `draft` of `sioul_core::fields`), its subject
//! and text masked as mail is; `update_draft` takes a `fields` object merged
//! over it, each field checked as `draft_message` checks it, saved as the
//! window's writing saves it (`Draft::save`: its server's copy follows at
//! its address's next round), said in the window with Undo; `delete_draft`
//! asks Sioul's window to delete it as its Delete does, with Undo first
//! (`sioul_core::agentmail`). No draft is ever sent by an agent: the person
//! reads it in Sioul's window and sends it themselves.
//!
//! A message waiting in this computer's outbox (an invitation, its update or
//! its cancellation, which Sioul sends itself) is read only.

#[allow(unused_imports)]
use crate::files::Probe as _;
use super::tools::{Answer, Args};
use super::{access, fields, gates, mask, write};
use crate::{Session, one_line};
use serde_json::{Map, Value, json};
use sioul_core::agentmail::{self, Ask, Asked};
use sioul_core::agentwrites::FileChange;
use sioul_core::compose::Draft;
use sioul_core::fields::Access;
use sioul_core::links::{self, Loaded};
use sioul_core::words::Words;
use std::path::{Path, PathBuf};

/// A draft by its address (`sioul:draft/<id>`) or its id, open to agents.
fn found(s: &Session, wanted: &str) -> Result<(Draft, Loaded, sioul_core::consent::Consent), String> {
    let id = wanted.trim();
    let id = id.strip_prefix("sioul:draft/").unwrap_or(id).trim();
    let draft = Draft::by_id(id).ok_or_else(|| format!("No draft “{}” here: links, find and the drafting tools give each draft's address (sioul:draft/<id>).", one_line(&id.chars().take(120).collect::<String>())))?;
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    if !consent.allows(&links::draft_uri(&draft.id)) {
        return Err(access::kept("This draft"));
    }
    Ok((draft, loaded, consent))
}

/// The text of the message a draft answers or forwards, for its masks: a
/// code that message carries is hidden in the draft's subject too ("Re:
/// 482913 is your code").
fn answered_text(draft: &Draft) -> String {
    draft.original_here().and_then(|path| sioul_core::maildir::read_one(&path)).map(|card| card.words_start()).unwrap_or_default()
}

/// A draft's whole record, as agents read it (get_draft's `fields`): every
/// field the table gives agents, those serde leaves out when empty too, its
/// subject and its text masked as mail is.
fn record_of(s: &Session, draft: &Draft) -> Map<String, Value> {
    let words = Words::of(&s.config);
    let answered = answered_text(draft);
    let carried = mask::carried(&words, &draft.subject, &[draft.body.as_str(), answered.as_str()]);
    let masked = mask::of(s);
    let shown = Draft { subject: carried.hide_as(&draft.subject, masked), body: carried.hide_as(&draft.body, masked), ..draft.clone() };
    let mut record = match serde_json::to_value(&shown) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    };
    let table = sioul_core::fields::table("draft").unwrap_or_default();
    for field in &table {
        if field.access == Access::Internal {
            record.remove(&field.name);
        } else if !record.contains_key(&field.name) {
            record.insert(field.name.clone(), fields::default_of(&field.shape));
        }
    }
    record.insert("attachments".into(), json!(draft.attachments.iter().map(|file| name_of(file)).collect::<Vec<_>>()));
    record
}

/// A file a draft carries, as an agent reads it: its name alone, never its place on the disk.
fn name_of(file: &Path) -> String {
    file.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default()
}

/// The files asked of a draft: one it carries already, by its whole path or by its name as
/// `get_draft` gives it, stays as it is; any other is a file added, by its whole path
/// (`attachable`). Several of one name, those said by their path aside, and fewer given back by
/// that name: which one goes is not said, so nothing is changed.
fn files_asked(s: &Session, consent: &sioul_core::consent::Consent, draft: &Draft, asked: &[String]) -> Result<Vec<PathBuf>, String> {
    let mut carried: Vec<&PathBuf> = draft.attachments.iter().collect();
    // By their whole paths first: a name then counts for those left.
    let by_path: Vec<Option<PathBuf>> = asked.iter().map(|given| carried.iter().position(|file| file.as_path() == Path::new(given)).map(|at| carried.remove(at).clone())).collect();
    for name in carried.iter().map(|file| name_of(file)) {
        let held = carried.iter().filter(|file| name_of(file) == name).count();
        let given = asked.iter().zip(&by_path).filter(|(given, found)| found.is_none() && **given == name).count();
        if held > 1 && given > 0 && given < held {
            return Err(format!("This draft carries {held} files named “{}”: which one goes can't be said by its name. Take them all off, or the person takes one off in Sioul's window. Nothing was changed.", one_line(&name)));
        }
    }
    asked
        .iter()
        .zip(by_path)
        .map(|(given, found)| match found.or_else(|| carried.iter().position(|file| name_of(file) == *given).map(|at| carried.remove(at).clone())) {
            Some(file) => Ok(file),
            None => attachable(s, consent, Path::new(given)),
        })
        .collect()
}

pub fn get_draft(s: &Session, args: &Args) -> Result<Answer, String> {
    let (draft, _, _) = found(s, &args.needed("draft")?)?;
    let record = record_of(s, &draft);
    let text_of = |key: &str| record.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    let list_of = |key: &str| record.get(key).and_then(Value::as_array).map(|items| items.iter().filter_map(Value::as_str).map(one_line).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    let mut lines = vec![format!("Draft: {}", links::draft_uri(&draft.id)), format!("From the account: {}", one_line(&draft.account))];
    for (label, key) in [("To", "to"), ("Cc", "cc"), ("Bcc", "bcc")] {
        let people = list_of(key);
        if !people.is_empty() {
            lines.push(format!("{label}: {people}"));
        }
    }
    lines.push(format!("Subject: {}", one_line(&text_of("subject"))));
    for file in &draft.attachments {
        lines.push(format!("Attached: {}", one_line(&name_of(file))));
    }
    if draft.outbox {
        lines.push("(In this computer's outbox: Sioul sends it itself; agents read it, never change it.)".into());
    }
    lines.push("(Not sent: the person reads it in Sioul's window and sends it themselves.)".into());
    lines.extend(super::read::framed("Its text, in Markdown,", &text_of("body")));
    Ok(Answer { text: lines.join("\n"), data: json!({ "uri": links::draft_uri(&draft.id), "id": draft.id, "fields": record }) })
}

/// A file a draft may carry (a hardening of 27 December 2026): one regular
/// file there now, never a link nor in a hidden folder, never one of Sioul's
/// own lists or folders, that the agent may
/// read by the access rules: a paper's or a letter's own file open to agents,
/// or a file of the notes folder whose note is open to agents
/// (`Consent::allows_note`: its project, things in no project). Never any
/// other file, among them Sioul's own (a message, a record: a message goes
/// by forwarding it). The draft's copy goes to the mail server's Drafts by
/// itself, and to its recipients at Send: so only what the agent may read.
pub(super) fn attachable(s: &Session, consent: &sioul_core::consent::Consent, path: &Path) -> Result<PathBuf, String> {
    let shown = one_line(&path.display().to_string());
    let wrong = || format!("“{shown}” is no file an agent may attach: a draft carries a note of the notes folder, a paper's or a letter's file, each open to agents; a message goes by forwarding it.");
    if !path.is_absolute() {
        return Err(wrong());
    }
    // Never a link: the file itself, checked again once resolved.
    if !crate::files::symlink_metadata(path).is_ok_and(|m| !m.file_type().is_symlink()) {
        return Err(wrong());
    }
    let real = crate::files::canonicalize(path).map_err(|_| wrong())?;
    if !real.present_file() {
        return Err(wrong());
    }
    let resolved = |p: PathBuf| crate::files::canonicalize(&p).unwrap_or(p);
    let open = |uri: String| if consent.allows(&uri) { Ok(path.to_path_buf()) } else { Err(super::access::kept("This file")) };
    // A paper's or a letter's own file: as its paper or letter is open to agents.
    if let Some(places) = s.config.places() {
        let wallet = sioul_core::papers::Wallet::load_at(&places).unwrap_or_default();
        if let Some(paper) = wallet.papers.iter().find(|p| wallet.file_path(p).map(resolved).is_some_and(|f| f == real)) {
            return open(links::paper_uri(&paper.id));
        }
        let letters = sioul_core::letters::Letters::load_at(&places).unwrap_or_default();
        if let Some(letter) = letters.list.iter().filter(|l| !l.file.is_empty()).find(|l| resolved(letters.file_path(l)) == real) {
            return open(links::letter_uri(&letter.id));
        }
    }
    // A file of the notes folder, outside its hidden folders and Sioul's own lists (on a device
    // whose lists still live there: clients, budgets, bank lines, contracts…, by their exact names),
    // and outside Sioul's own folders unless the notes folder itself lies in them: as its note
    // is open to agents.
    let hidden = |rest: &Path| rest.components().any(|c| matches!(c, std::path::Component::Normal(n) if n.to_string_lossy().starts_with('.'))) || sioul_core::storage::is_own_list(rest);
    let own: Vec<PathBuf> = [sioul_core::config::config_dir(), sioul_core::config::data_dir(), sioul_core::config::state_dir(), sioul_core::config::cache_dir()].into_iter().flat_map(|d| [resolved(d.clone()), d]).collect();
    if let Some(notes) = s.config.notes_root_path().map(resolved)
        && let Ok(rest) = real.strip_prefix(&notes)
        && !hidden(rest)
        && (own.iter().any(|d| notes.starts_with(d)) || !(own.iter().any(|d| real.starts_with(d)) || crate::files::is_sealed(&real)))
    {
        return if consent.allows_note(&rest.to_string_lossy().replace('\\', "/")) { Ok(path.to_path_buf()) } else { Err(super::access::kept("This file")) };
    }
    Err(wrong())
}

/// The draft with the fields changed written in, each checked as
/// draft_message checks it; none read only gets here (`fields::changed`).
fn written(s: &Session, loaded: &Loaded, consent: &sioul_core::consent::Consent, draft: &Draft, changed: &Map<String, Value>) -> Result<Draft, String> {
    let mut new = draft.clone();
    for (key, value) in changed {
        match key.as_str() {
            "account" => {
                let id = fields::read::<String>(key, value)?;
                new.account = s.config.account(id.trim()).filter(|a| a.syncs()).map(|a| a.id.clone()).ok_or_else(|| s.say("account-unknown", &[("id", one_line(&id))]))?;
            }
            "to" | "cc" | "bcc" => {
                let people = fields::read::<Vec<String>>(key, value)?.iter().map(|entry| write::recipient(entry)).collect::<Result<Vec<String>, String>>()?;
                match key.as_str() {
                    "to" => new.to = people,
                    "cc" => new.cc = people,
                    _ => new.bcc = people,
                }
            }
            "subject" => {
                let subject = fields::read::<String>(key, value)?;
                if subject.contains(['\n', '\r']) {
                    return Err("“subject” is one line.".into());
                }
                new.subject = subject.trim().to_string();
            }
            "body" => new.body = fields::read::<String>(key, value)?,
            "attachments" => {
                new.attachments = files_asked(s, consent, draft, &fields::read::<Vec<String>>(key, value)?)?;
            }
            "dropped" => new.dropped = fields::read::<Vec<u32>>(key, value)?,
            "sign" => new.sign = fields::read::<bool>(key, value)?,
            "encrypt" => {
                let encrypt = fields::read::<bool>(key, value)?;
                // An answer to encrypted mail stays encrypted: in clear, the conversation would leave its protection.
                if !encrypt && sioul_core::draftserver::wants_encryption(&Draft { encrypt: false, ..draft.clone() }) {
                    return Err("It answers or forwards encrypted mail: it stays encrypted. The person changes that in Sioul's window, if they choose to.".into());
                }
                new.encrypt = encrypt;
            }
            "signature_below" => new.signature_below = fields::read::<bool>(key, value)?,
            "original_goes" => {
                let goes = fields::read::<sioul_core::compose::OriginalGoes>(key, value)?;
                if goes == sioul_core::compose::OriginalGoes::Attached && draft.kind != sioul_core::compose::DraftKind::Forward {
                    return Err("“attached” is for a forward: an answer quotes the message below its text, or in it.".into());
                }
                new.original_goes = goes;
            }
            "links" => {
                let known = write::known_all(&loaded.world(), consent, &fields::read::<Vec<String>>(key, value)?)?;
                write::may_write(consent, &write::projects_among(&known))?;
                new.links = known;
            }
            other => return Err(format!("“{}” of a draft is not written here.", one_line(other))),
        }
    }
    // The address it goes from changed, its words not: a signature typed in the text follows, as in
    // the window; the one below it is the address's own already.
    if new.account != draft.account && !new.signature_below && !changed.contains_key("body") {
        let signature = |id: &str| s.config.account(id).map(|a| sioul_core::mailsign::typed_in(&new.body, a)).unwrap_or_default();
        let before = signature(&draft.account);
        if !before.is_empty() {
            let after = signature(&new.account);
            new.body = Draft::signature_swapped(&new.body, Some(&before), Some(&after));
        }
    }
    // Its words written again, signed by the agent this time: none below them too.
    if changed.contains_key("body") && !changed.contains_key("signature_below") && new.signature_below {
        let account = s.config.account(&new.account);
        sioul_core::mailsign::sign_below(&mut new, account);
    }
    Ok(new)
}

pub fn update_draft(s: &Session, args: &Args) -> Result<Answer, String> {
    if !gates::writes(s, "mail") {
        return Err(gates::closed_to_writes("mail"));
    }
    let (draft, loaded, consent) = found(s, &args.needed("draft")?)?;
    if draft.outbox {
        return Err("This message waits in this computer's outbox: Sioul sends it itself (an invitation, its update or its cancellation). Agents never change it.".into());
    }
    let given = fields::given(args)?.ok_or_else(|| "“fields” is needed: what changes, as get_draft's `fields` gives it.".to_string())?;
    let record = record_of(s, &draft);
    let changed = fields::changed("draft", &record, &given)?;
    if changed.is_empty() {
        return Ok(Answer { text: "Nothing to change: it says this already.".into(), data: json!({ "uri": links::draft_uri(&draft.id), "changed": false, "fields": record }) });
    }
    let new = written(s, &loaded, &consent, &draft, &changed)?;
    let path = new.path();
    let before = crate::files::read_to_string(&path).ok();
    new.save()?;
    let title = super::read::draft_title(s, &new.subject);
    super::items::say_in_window(s.say("agent-draft-changed", &[("subject", one_line(&title))]), vec![FileChange::of(&path, before)]);
    let names: Vec<&str> = changed.keys().map(String::as_str).collect();
    let text = format!("Draft changed ({}). It is NEVER sent: the person reads it in Sioul's window and sends it themselves. Said in the window with Undo.", names.join(", "));
    Ok(Answer { text, data: json!({ "uri": links::draft_uri(&new.id), "changed": true, "fields": record_of(s, &new), "sent": false }) })
}

pub fn delete_draft(s: &Session, args: &Args) -> Result<Answer, String> {
    if !gates::writes(s, "mail") {
        return Err(gates::closed_to_writes("mail"));
    }
    let (draft, _, _) = found(s, &args.needed("draft")?)?;
    if draft.outbox {
        return Err("This message waits in this computer's outbox: Sioul sends it itself (an invitation, its update or its cancellation). Agents never take it out.".into());
    }
    let title = super::read::draft_title(s, &draft.subject);
    let line = s.say("agent-draft-deleted", &[("subject", one_line(&title))]);
    agentmail::note(&Asked { at: sioul_core::zone::now().timestamp().as_millisecond(), line: line.clone(), ask: Ask::Discard { draft: draft.id.clone() } })?;
    let text = "Asked of Sioul's window: delete this draft, as its Delete does, said with Undo for ten seconds first (its copy in the server's Drafts goes at its address's next round); while the window is closed, at its next start. Nothing else changes.".to_string();
    Ok(Answer { text, data: json!({ "uri": links::draft_uri(&draft.id), "asked": "delete", "said": line, "done_by": "window" }) })
}

/// The `fields` argument of update_draft: every field it writes, described.
pub(super) fn fields_schema() -> Value {
    let mut schema = fields::schema("draft");
    // Named by its groups when it is too long to describe here: those words stay.
    if schema["properties"].is_object() {
        schema["description"] = json!("Any field of the draft, as get_draft's `fields` gives them, merged over it: account, to, cc, bcc, subject, body, attachments, dropped, sign, encrypt, signature_below, original_goes, links; the others are read only. A field given as it reads changes nothing, so its record may be given back with what changes.");
    }
    schema
}
