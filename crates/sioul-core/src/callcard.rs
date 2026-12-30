// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A call's card (docs/written-kit.md, "A call's card"): on a task whose kind
//! is « call », what to say first and the reference numbers one is asked for,
//! gathered from the letters and contracts it is about; once it is done, the
//! words that confirm in writing what was said. Made each time from what is
//! there: nothing is stored on the task, dialled, listened to or sent.

use crate::contracts::Contract;
use crate::i18n::Translator;
use crate::letters::Letter;
use crate::links::{self, Loaded};
use crate::phrases::{self, Inserts};
use crate::tasks::{Task, TurnEnd};
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::Path;

/// The kind a call's task has (`tasks::KINDS`).
pub const CALL: &str = "call";

/// At most this many references: more is a list to search, not one to read on the phone.
const MOST: usize = 8;

/// One reference: with whom, the number as it was read or typed, and where it is from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reference {
    pub what: String,
    pub reference: String,
    pub uri: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CallCard {
    /// What to say first, after "hello".
    pub say_first: String,
    pub references: Vec<Reference>,
}

/// The card of `task`, None when it is no call. `tied` are the addresses it is tied to, its
/// projects' too (`World::related`); `me`, who calls; `opening`, their own sentence when they keep
/// one (`opening_of`). The caller leaves out of the lists what is kept from who asks.
pub fn of<'a>(task: &Task, tied: &BTreeSet<String>, letters: impl IntoIterator<Item = &'a Letter>, contracts: impl IntoIterator<Item = &'a Contract>, loaded: &Loaded, me: &Inserts, opening: Option<&str>, tr: &Translator) -> Option<CallCard> {
    if task.kind != CALL {
        return None;
    }
    Some(CallCard { say_first: say_first(task, loaded, me, opening, tr), references: references(task, tied, letters, contracts) })
}

/// "Hello, I am Camille. It is about: the roof.": the project when there is one, else the task.
fn say_first(task: &Task, loaded: &Loaded, me: &Inserts, opening: Option<&str>, tr: &Translator) -> String {
    let inserts = me.clone().about([&links::task_uri(&task.uid)], loaded, crate::zone::now().date(), tr);
    if let Some(opening) = opening {
        return inserts.fill(opening).0;
    }
    let mut args = crate::i18n::args();
    args.set("named", if inserts.name.is_empty() { "no" } else { "yes" });
    args.set("name", inserts.name);
    let hello = tr.text("call-hello", Some(&args));
    let mut args = crate::i18n::args();
    args.set("what", if inserts.project.is_empty() { task.title.clone() } else { inserts.project });
    format!("{hello} {}", tr.text("call-about", Some(&args)))
}

fn references<'a>(task: &Task, tied: &BTreeSet<String>, letters: impl IntoIterator<Item = &'a Letter>, contracts: impl IntoIterator<Item = &'a Contract>) -> Vec<Reference> {
    let ours = |uri: &str, project: &str| tied.contains(uri) || task.projects.iter().any(|p| !p.is_empty() && p == project);
    // Whom it involves, by name: a contract says whom it is with in words.
    let with = |party: &str| !party.trim().is_empty() && task.contacts.iter().any(|c| c.name.trim().to_lowercase() == party.trim().to_lowercase());
    let of_contracts = contracts.into_iter().filter(|c| ours(&links::contract_uri(&c.id), "") || with(&c.party)).map(|c| Reference {
        what: if c.party.trim().is_empty() { c.title.trim() } else { c.party.trim() }.to_string(),
        reference: c.reference.trim().to_string(),
        uri: links::contract_uri(&c.id),
    });
    // The newest letter first: an office's number may have changed.
    let mut letters: Vec<&Letter> = letters.into_iter().filter(|l| ours(&links::letter_uri(&l.id), l.project.trim()) || (!l.task.is_empty() && l.task == task.uid)).collect();
    letters.sort_by_key(|l| std::cmp::Reverse(l.received));
    let of_letters = letters.into_iter().map(|l| Reference { what: l.reading.sender.trim().to_string(), reference: l.reading.reference.trim().to_string(), uri: links::letter_uri(&l.id) });
    let mut seen = BTreeSet::new();
    of_contracts.chain(of_letters).filter(|r| !r.reference.is_empty() && seen.insert(r.reference.to_lowercase())).take(MOST).collect()
}

/// The addresses `task` and its projects are tied to, in `world`.
pub fn tied(world: &links::World, task: &Task) -> BTreeSet<String> {
    std::iter::once(links::task_uri(&task.uid)).chain(task.projects.iter().filter(|p| !p.is_empty()).map(|p| links::project_uri(p))).flat_map(|uri| world.related(&uri)).map(|r| r.uri).collect()
}

/// The person's own opening: the ready sentence whose note has the name the window gives it
/// (`call-opening-note`); None when they keep none.
pub fn opening_of(root: &Path, written: &phrases::WrittenSettings, allowed: &dyn Fn(&str) -> bool, tr: &Translator) -> Option<String> {
    sentence(root, written, &tr.text("call-opening-note", None), allowed)
}

fn sentence(root: &Path, written: &phrases::WrittenSettings, name: &str, allowed: &dyn Fn(&str) -> bool) -> Option<String> {
    let found = phrases::list(root, &written.phrases()?, written.sheet().as_deref()).into_iter().find(|p| p.name.to_lowercase() == name.to_lowercase() && allowed(&p.path))?;
    phrases::words(root, &found.path).ok().filter(|words| !words.is_empty())
}

/// The words that confirm a call in writing: the person's sentence « I confirm what we said », as
/// they keep it, else as the starting texts have it, its line left to fill (« - … ») replaced by
/// what the task's notes say of the call. The day is the day it was done; not known, « … ».
/// The subject, then the words.
pub fn confirmation(task: &Task, root: Option<&Path>, written: &phrases::WrittenSettings, inserts: Inserts, loaded: &Loaded, tr: &Translator) -> (String, String) {
    let texts = phrases::starting(tr.language());
    let start = texts.confirm();
    let words = root.and_then(|root| sentence(root, written, &start.name, &|_| true)).unwrap_or_else(|| start.text.trim().to_string());
    let today = crate::zone::now().date();
    let mut inserts = inserts.about([&links::task_uri(&task.uid)], loaded, today, tr);
    // A task that comes back is open again once done: its last turn says the day.
    if inserts.date.is_empty()
        && let Some(turn) = task.turn.as_ref().filter(|t| t.how == TurnEnd::Done)
        && let Ok(at) = jiff::Timestamp::from_second(turn.at)
    {
        inserts.date = tr.day_in(at.to_zoned(crate::zone::now().time_zone().clone()).date(), today);
    }
    let (words, _) = inserts.fill(&words);
    let mut args = crate::i18n::args();
    args.set("dated", if inserts.date.is_empty() { "no" } else { "yes" });
    args.set("day", inserts.date);
    args.set("what", if inserts.project.is_empty() { task.title.clone() } else { inserts.project });
    let subject = tr.text("call-confirm-subject", Some(&args));
    let said = said(&task.notes);
    if said.is_empty() {
        return (subject, words);
    }
    let words = match words.lines().position(|line| line.trim() == "- …") {
        Some(at) => words.lines().enumerate().map(|(i, line)| if i == at { said.as_str() } else { line }).collect::<Vec<_>>().join("\n"),
        None => format!("{words}\n\n{said}"),
    };
    (subject, words)
}

/// The notes as a message says them: a line ticked is a plain line, one not ticked yet, a question
/// left without its answer, stays out.
fn said(notes: &str) -> String {
    let line = |line: &str| {
        let rest = line.trim_start().strip_prefix("- [")?;
        Some((rest.starts_with(' '), format!("- {}", rest.split_once(']').map_or("", |(_, words)| words).trim())))
    };
    notes.lines().filter_map(|l| match line(l) {
        Some((true, _)) => None,
        Some((false, words)) => Some(words),
        None => Some(l.trim_end().to_string()),
    }).collect::<Vec<_>>().join("\n").trim().to_string()
}

#[cfg(test)]
#[path = "callcard_tests.rs"]
mod tests;
