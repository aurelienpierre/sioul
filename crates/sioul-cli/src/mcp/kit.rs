// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! « In writing » for agents (docs/written-kit.md): the drafting tools' two
//! arguments, `phrase` (one of the person's ready sentences, its inserts
//! filled) and `sheet` (the note « How to communicate with me », as a PDF).
//! Both are notes: asked for only while agents may read the notes, and only
//! the notes open to them. Nothing is sent. And a call task's card, `call` in get_task's answer.

use super::tools::Args;
use super::access;
use crate::{Session, one_line};
use serde_json::{Value, json};
use sioul_core::agents::Access;
use sioul_core::callcard;
use sioul_core::consent::Consent;
use sioul_core::contracts::Contracts;
use sioul_core::letter::Context;
use sioul_core::letters::Letters;
use sioul_core::links::{self, Loaded};
use sioul_core::phrases::{self, Inserts, Phrase};
use sioul_core::tasks::Task;
use std::path::PathBuf;

/// The notes' folder, while agents read the notes.
fn root(s: &Session) -> Result<PathBuf, String> {
    if !Access::of(&s.config).reach("notes").reads() {
        return Err("“phrase” and “sheet” are notes, and agents do not read the notes here: the person opens that in Settings ▸ AI agents, if they want it.".into());
    }
    s.config.notes_root_path().ok_or_else(|| s.tr.text("error-no-store", None))
}

/// The sentence `phrase` asks for, with where it is read; None when none is asked. Named by its
/// note's name, its path or its address; never a note outside the folder of the sentences.
pub(super) fn asked(s: &Session, args: &Args, consent: &Consent) -> Result<Option<String>, String> {
    let Some(wanted) = args.line("phrase")? else { return Ok(None) };
    let root = root(s)?;
    let folder = s.config.written.phrases().ok_or_else(|| "The person keeps no ready sentences here: they set them up on their own page in Contacts, “In writing”. Write the words in “body”.".to_string())?;
    let open: Vec<Phrase> = phrases::list(&root, &folder, s.config.written.sheet().as_deref()).into_iter().filter(|p| consent.allows_note(&p.path)).collect();
    let path = if wanted.starts_with("sioul:note/") { sioul_core::links::id_of(&wanted) } else { wanted.clone() };
    let found = open.iter().find(|p| p.path == path).or_else(|| open.iter().find(|p| p.name.to_lowercase() == path.to_lowercase()));
    match found {
        Some(phrase) => phrases::words(&root, &phrase.path).map(Some),
        None => Err(format!("No ready sentence “{}” here. Those open to agents: {}.", one_line(&wanted), if open.is_empty() { "none".to_string() } else { open.iter().map(|p| one_line(&p.name)).collect::<Vec<_>>().join("; ") })),
    }
}

/// `body` with the sentence in it: where it says {phrase}, else as its last paragraph. Second,
/// what is left to fill, « … » in the text.
pub(super) fn with(body: &str, phrase: Option<&str>, inserts: &Inserts) -> (String, Vec<&'static str>) {
    let Some(phrase) = phrase else { return (body.to_string(), Vec::new()) };
    let (words, missing) = inserts.fill(phrase);
    let body = if body.contains("{phrase}") { body.replacen("{phrase}", &words, 1) } else { [body.trim_end(), &words].into_iter().filter(|p| !p.trim().is_empty()).collect::<Vec<_>>().join("\n\n") };
    (body, missing)
}

/// The sheet's PDF, its name and its bytes, when `sheet` is true.
pub(super) fn sheet(s: &Session, args: &Args, consent: &Consent, account: &str, context: &Context) -> Result<Option<(String, Vec<u8>)>, String> {
    if !args.flag("sheet")? {
        return Ok(None);
    }
    let root = root(s)?;
    let path = s.config.written.sheet().ok_or_else(|| "The person keeps no sheet “How to communicate with me” here: they set it up on their own page in Contacts, “In writing”.".to_string())?;
    if !consent.allows_note(&path) {
        return Err(access::kept("The sheet"));
    }
    phrases::sheet_file(&root, &path, &Inserts::own(&s.config, account), s.tr.language(), context).map(Some)
}

/// A call task's card for an agent (`callcard::of`): the letters, the contracts and the person's
/// own opening only while agents read each, and only those open to them. None for another task.
pub(super) fn call_card(s: &Session, loaded: &Loaded, consent: &Consent, task: &Task) -> Option<callcard::CallCard> {
    if task.kind != callcard::CALL {
        return None;
    }
    let access = Access::of(&s.config);
    let letters = s.config.places().filter(|_| access.reach("letters").reads()).and_then(|p| Letters::load_at(&p).ok()).map(|l| l.list).unwrap_or_default();
    let contracts = s.config.records_root().filter(|_| access.reach("contracts").reads()).and_then(|root| Contracts::load(&root).ok()).map(|c| c.list).unwrap_or_default();
    let opening = root(s).ok().and_then(|root| callcard::opening_of(&root, &s.config.written, &|path| consent.allows_note(path), &s.tr));
    let letters = letters.iter().filter(|l| consent.allows_letter(&l.id, &l.project));
    let contracts = contracts.iter().filter(|c| consent.allows(&links::contract_uri(&c.id)));
    callcard::of(task, &callcard::tied(&loaded.world(), task), letters, contracts, loaded, &Inserts::own(&s.config, ""), opening.as_deref(), &s.tr)
}

/// What is left to fill said at the end of an answer, and given in its data.
pub(super) fn say(s: &Session, missing: &[&'static str], text: &mut String, data: &mut Value) {
    if !missing.is_empty() {
        text.push('\n');
        text.push_str(&phrases::to_fill_words(missing, &s.tr));
        data["to_fill"] = json!(missing);
    }
}

/// The two arguments as the drafting tools declare them; a text carries no file.
pub(super) fn declare(properties: &mut Value, with_sheet: bool) {
    properties["phrase"] = json!({ "type": "string", "description": "One of the person's ready sentences (notes of theirs), by its name: its words, filled for this draft, where body says {phrase}, else after it. body may then be left out." });
    if with_sheet {
        properties["sheet"] = json!({ "type": "boolean", "description": "true joins the person's sheet \"How to communicate with me\", as a PDF." });
    }
}
