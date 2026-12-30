// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `sioul extensions` and `sioul refresh` (docs/extensions.md, "From the
//! terminal and an agent"): the extensions on this device with where each
//! stands, one of them or everything refreshed. The window alone runs an
//! extension and holds the syncs' locks: a refresh is asked of it
//! (`agentmail::Ask::Refresh`), never run here.

use crate::{Session, one_line};
use serde_json::{Value, json};
use sioul_core::agentmail;
use sioul_core::extensions::state::{self, Installed};

#[derive(clap::Subcommand)]
pub(crate) enum ExtensionsCommand {
    /// Refreshes one extension, by its id or its name, or every one (with everything else): asked of Sioul's window, which must be open
    Refresh { extension: Option<String> },
}

/// The extensions on this device, but one being removed.
fn installed() -> Vec<Installed> {
    state::load(&state::path()).extensions.into_iter().filter(|i| !i.leaving).collect()
}

fn name_of(s: &Session, installed: &Installed) -> String {
    one_line(installed.offer.name.said(s.tr.language() == "fr"))
}

/// One extension as data: where it stands, never a sign-in.
fn as_json(s: &Session, i: &Installed) -> Value {
    json!({
        "id": i.offer.id,
        "name": name_of(s, i),
        "version": i.offer.version,
        "enabled": i.enabled,
        "signs_in": i.offer.sign_in.is_some() || !i.offer.credentials.is_empty(),
        "signed_in": i.signed_in,
        "brings": i.offer.brings,
        "last_run": stamp(i.last_run),
        "last_brought": stamp(i.last_brought),
        "problem": i.problem.as_deref().unwrap_or_default(),
        "detail": i.detail,
        "waiting": i.waiting.as_ref().map(|w| w.version.clone()).unwrap_or_default(),
    })
}

fn stamp(at: i64) -> String {
    jiff::Timestamp::from_second(at).ok().filter(|_| at > 0).map(|t| t.to_zoned(sioul_core::zone::current()).strftime("%Y-%m-%dT%H:%M").to_string()).unwrap_or_default()
}

/// One extension in a line.
fn line(s: &Session, i: &Installed) -> String {
    let mut words = vec![s.tr.text(if i.enabled { "cli-extension-on" } else { "cli-extension-off" }, None)];
    if i.last_brought > 0 {
        words.push(s.say("cli-extension-brought", &[("when", stamp(i.last_brought).replace('T', " "))]));
    }
    if let Some(problem) = &i.problem {
        let detail = if i.detail.trim().is_empty() { problem.clone() } else { format!("{problem}: {}", one_line(&i.detail)) };
        words.push(s.say("cli-extension-problem", &[("problem", detail)]));
    }
    if let Some(waiting) = &i.waiting {
        words.push(s.say("cli-extension-waiting", &[("version", one_line(&waiting.version))]));
    }
    format!("{} <{}> {}: {}", name_of(s, i), i.offer.id, one_line(&i.offer.version), words.join(" "))
}

/// Every extension here, in lines and as data.
pub(crate) fn listed(s: &Session) -> (String, Value) {
    let all = installed();
    let lines: Vec<String> = all.iter().map(|i| line(s, i)).collect();
    let text = if lines.is_empty() { s.tr.text("cli-extensions-none", None) } else { lines.join("\n") };
    (text, Value::Array(all.iter().map(|i| as_json(s, i)).collect()))
}

/// The one enabled extension of this id, or of this name, capitals aside.
fn named(s: &Session, asked: &str) -> Result<Installed, String> {
    let all = installed();
    let same = |i: &&Installed| name_of(s, i).to_lowercase() == asked.trim().to_lowercase();
    let found = match all.iter().find(|i| i.offer.id == asked.trim()) {
        Some(one) => vec![one],
        None => all.iter().filter(same).collect(),
    };
    match found.as_slice() {
        [one] if one.enabled => Ok((*one).clone()),
        [one] => Err(s.say("cli-extension-not-on", &[("name", name_of(s, one))])),
        _ => Err(s.say("cli-extension-unknown", &[("name", one_line(asked))])),
    }
}

/// A refresh asked of the window: of one extension, or of everything. What it
/// says, and the extension's id ("" everything). Asked a moment ago: said, not asked again.
pub(crate) fn ask(s: &Session, extension: Option<&str>, by_agent: bool) -> Result<(String, String), String> {
    let (id, line) = match extension {
        Some(asked) => {
            let one = named(s, asked)?;
            (one.offer.id.clone(), s.say(if by_agent { "agent-refresh-extension" } else { "cli-refresh-extension" }, &[("name", name_of(s, &one))]))
        }
        None => (String::new(), s.tr.text("cli-refresh-everything", None)),
    };
    let asked = agentmail::ask_refresh(&id, &line, sioul_core::zone::now().timestamp().as_millisecond())?;
    Ok((s.tr.text(if asked { "cli-refresh-asked" } else { "cli-refresh-just-asked" }, None), id))
}

pub(crate) fn run(s: &Session, json: bool, command: Option<ExtensionsCommand>) -> Result<(), String> {
    match command {
        Some(ExtensionsCommand::Refresh { extension }) => refresh(s, extension.as_deref()),
        None => {
            let (text, data) = listed(s);
            if json { println!("{data}") } else { println!("{text}") }
            Ok(())
        }
    }
}

pub(crate) fn refresh(s: &Session, extension: Option<&str>) -> Result<(), String> {
    println!("{}", ask(s, extension, false)?.0);
    Ok(())
}
