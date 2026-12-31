// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What follows by itself once a written letter left by mail (phase 36,
//! docs/rules.md): the letter is marked sent (`letter/mark-sent`, preset
//! G.5), and the project of a page handed over waits for the answer
//! (`project/set-waiting`, preset G.6; `crate::dossier`).

use super::acts::Act;
use super::dispatch::{Call, Doing, Mode, Undoing};
use super::engine::{Engine, digest};
use crate::letter::written;
use crate::letters::{Letters, State};
use crate::links;
use crate::projects;

/// How many days after the page left the project is looked at again.
const ANSWER_DAYS: i64 = 7;

/// The draft letters a message carries: those among `tied` (addresses) whose
/// PDF, as it is now, is one of `attached`. A letter only tied to the message,
/// or changed since its PDF was attached, did not leave with it.
pub fn carried(letters: &Letters, tied: &[String], attached: &[std::path::PathBuf]) -> Vec<String> {
    let drafts: Vec<_> = tied.iter().filter(|uri| links::kind_of(uri) == links::Kind::Letter).filter_map(|uri| letters.get(&links::id_of(uri)).filter(|l| l.state == State::Draft && !l.markdown.is_empty())).collect();
    if drafts.is_empty() {
        return Vec::new();
    }
    let held: Vec<String> = attached.iter().filter_map(|path| crate::files::read(path).ok()).map(|bytes| digest(&bytes)).collect();
    drafts.into_iter().filter(|l| crate::files::read(letters.file_path(l)).is_ok_and(|bytes| held.contains(&digest(&bytes)))).map(|l| links::letter_uri(&l.id)).collect()
}

/// A written letter that left with a message of yours is marked sent
/// (`letter/mark-sent`): by mail, on the message's day, as « Mark as
/// sent… » writes it. The letters are those Send tied to the message
/// (`Seen::letters`). Only a draft: one sent already is left as it is.
pub fn run_letter_sent(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let places = e.places.as_ref().ok_or("rules-refused-no-papers")?;
    let ids: Vec<String> = c.subject.seen().map(|seen| seen.letters.iter().map(|uri| links::id_of(uri)).collect()).unwrap_or_default();
    let letters = Letters::load_at(places).map_err(|_| "rules-refused-letter-gone")?;
    let known: Vec<_> = ids.into_iter().filter_map(|id| letters.get(&id).map(|l| (id, l.state))).collect();
    if known.is_empty() {
        return Err("rules-refused-letter-gone");
    }
    let day = e.stamp(c.at).date();
    let me = crate::persons::here();
    let context = written::context(&e.config, &me);
    let mut doings = Vec::new();
    for (id, state) in known {
        let act = Act { act: "letter-sent".into(), result: links::letter_uri(&id), ..c.base.clone() };
        if state != State::Draft {
            doings.push(Doing { act, ..Doing::default() });
            continue;
        }
        let file = if c.mode == Mode::Preview { String::new() } else { Letters::try_change_at(places, |all| written::mark_sent(all, &id, &context, day, "email", "")).map_err(|_| "rules-refused-write")?.file };
        doings.push(Doing { act: Act { wrote: true, digest: digest(file.as_bytes()), ..act }, ..Doing::default() });
    }
    Ok(doings)
}

/// A letter a rule marked sent, a draft again while its file is where the
/// rule left it.
pub fn back_letter_sent(act: &Act, u: &Undoing) -> Result<bool, String> {
    let Some(places) = u.places else { return Ok(false) };
    let id = links::id_of(&act.result);
    Letters::try_change_at(places, |all| match all.get(&id).map(|l| l.state == State::Sent && digest(l.file.as_bytes()) == act.digest) {
        None => Ok(true),
        Some(false) => Ok(false),
        Some(true) => written::back_to_draft(all, &id).map(|_| true),
    })
}

/// What a project says it waits for and the day to look again, as an act
/// remembers them.
fn said(project: &projects::Project) -> String {
    format!("{}\n{}", project.waiting_for.as_deref().unwrap_or_default().trim(), project.look_again.as_deref().unwrap_or_default().trim())
}

/// The project of a letter that left waits for its answer
/// (`project/set-waiting`): `« <the helper>'s answer »`, to look at again a
/// week after. Each written only where the project says nothing yet; a
/// project closed or archived is left alone.
pub fn run_project_waits(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let places = e.places.as_ref().ok_or("rules-refused-no-project")?;
    let id = c.subject.projects().first().cloned().ok_or("rules-refused-no-project")?;
    let project = e.store.as_ref().and_then(|s| s.get(&id)).ok_or("rules-refused-no-project")?;
    if !project.is_current() {
        return Err("rules-refused-project-closed");
    }
    let act = Act { act: "project-waits".into(), result: links::project_uri(&project.id), was: said(project), ..c.base.clone() };
    let empty = |key: &Option<String>| key.as_deref().unwrap_or_default().trim().is_empty();
    let (waits, looks) = (empty(&project.waiting_for), empty(&project.look_again));
    if !waits && !looks {
        return Ok(vec![Doing { act, ..Doing::default() }]);
    }
    // The day it left, the same on every device; else today.
    let left = c.subject.item().and_then(|i| i.memo.get(super::objects::LETTER_DAY)).and_then(|d| d.parse::<jiff::civil::Date>().ok()).unwrap_or_else(|| e.now.date());
    let mut after = project.clone();
    if waits {
        let name = project.helper.as_deref().and_then(|uri| crate::contacts::card_named(&crate::contacts::all(), uri).map(crate::dossier::first_name)).filter(|n| !n.is_empty());
        after.waiting_for = Some(match name {
            Some(name) => {
                let mut args = crate::i18n::args();
                args.set("name", name);
                c.tr.text("dossier-answer-of", Some(&args))
            }
            None => c.tr.text("dossier-answer", None),
        });
    }
    if looks {
        after.look_again = left.checked_add(jiff::Span::new().days(ANSWER_DAYS)).ok().map(|d| d.to_string());
    }
    if c.mode != Mode::Preview {
        projects::set_waiting(&projects::file_in(&places.records), &project.id, after.waiting_for.as_deref().unwrap_or_default(), after.look_again.as_deref().unwrap_or_default()).map_err(|_| "rules-refused-write")?;
    }
    Ok(vec![Doing { act: Act { wrote: true, digest: digest(said(&after).as_bytes()), ..act }, ..Doing::default() }])
}

/// What a rule wrote on a project, taken out while both lines are as it left them.
pub fn back_project_waits(act: &Act, u: &Undoing) -> Result<bool, String> {
    let Some(places) = u.places else { return Ok(false) };
    let store = projects::ProjectStore::open(places)?;
    let Some(project) = store.get(&links::id_of(&act.result)) else { return Ok(true) };
    if digest(said(project).as_bytes()) != act.digest {
        return Ok(false);
    }
    let (waits, looks) = act.was.split_once('\n').unwrap_or_default();
    projects::set_waiting(&projects::file_in(&places.records), &project.id, waits, looks)?;
    Ok(true)
}
