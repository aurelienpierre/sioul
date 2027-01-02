// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! « Hand over… » in the window (docs/projects.md, "Handing a project over";
//! HandOver.qml): one page for someone who helps, made from the project by
//! `sioul_core::dossier`, kept as a draft among the letters, or put in a mail
//! draft with its papers. Read and written on the acts' worker (`act_off`
//! "hand-over"); nothing is sent.

use crate::backend::{QtThread, Shared, load_config, say, tr};
use serde_json::{Value, json};
use sioul_core::contacts::{self, Contact};
use sioul_core::dossier::{self, Asked, Dossier, Sources};
use sioul_core::letters::Letters;
use sioul_core::links::{self, Kind, Loaded};
use sioul_core::phrases::{self, Inserts};
use sioul_core::projects::Project;
use std::path::PathBuf;
use std::sync::Arc;

/// `act_off` "hand-over": `verb` "read" {project} (what the card shows), "text" {project, to, ask, parts, handed,
/// going} ({text}: the page's words), "make" the same with {mail} ({letter, draft, said, problem}), "stuck" {uid}
/// ({draft} to who helps with the task's project, or {project} whose card is to open), "forward" {key}
/// ({draft}: the message to who helps, what is known of it on top).
pub(crate) fn call(qt: &QtThread, shared: &Arc<Shared>, verb: &str, asked: &Value) -> Value {
    let done = match verb {
        "read" => read(shared, asked),
        "text" => words(shared, asked).map(|text| json!({ "text": text })),
        "make" => make(qt, shared, asked, None),
        "stuck" => stuck(qt, shared, &text(asked, "uid")),
        "forward" => forward(shared, &text(asked, "key")),
        _ => Err(format!("{verb}?")),
    };
    let mut answer = done.unwrap_or_else(|problem| json!({ "problem": problem }));
    if answer["problem"].is_null() {
        answer["problem"] = json!("");
    }
    answer
}

fn text(asked: &Value, key: &str) -> String {
    asked[key].as_str().unwrap_or_default().trim().to_string()
}

fn list(asked: &Value, key: &str) -> Vec<String> {
    asked[key].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
}

fn project_of<'a>(loaded: &'a Loaded, asked: &Value) -> Result<&'a Project, String> {
    let id = text(asked, "project");
    loaded.projects.iter().find(|p| p.id == id).ok_or_else(|| tr().text("project-gone", None))
}

/// The page's parts, from everything tied to the project; `helper`, the card it is for.
fn gathered(shared: &Arc<Shared>, loaded: &Arc<Loaded>, project: &Project, helper: &str) -> Dossier {
    let config = load_config();
    let letters = config.places().and_then(|p| Letters::load_at(&p).ok()).map(|l| l.list).unwrap_or_default();
    let contracts = config.records_root().and_then(|root| sioul_core::contracts::Contracts::load(&root).ok()).map(|c| c.list).unwrap_or_default();
    let built = crate::work::ties_now(shared, loaded);
    let world = built.world(loaded);
    let plan = crate::work::plan_today(shared, true);
    // What belongs to an optional feature that is off shows nowhere (docs/features.md).
    let shown = |uri: &str| sioul_core::features::of_address(uri).is_none_or(|feature| sioul_core::features::on(&config, feature));
    dossier::gather(project, helper, &Sources { loaded, world: &world, letters: &letters, contracts: &contracts, plan: plan.as_ref(), now: sioul_core::zone::now().timestamp().as_second(), allowed: &shown }, tr())
}

fn asked_of(asked: &Value) -> Asked {
    Asked { ask: text(asked, "ask"), parts: dossier::parts_kept(&text(asked, "parts")), handed: list(asked, "handed"), going: list(asked, "going") }
}

/// What the card shows: `{title, to: {uri, name, mail}, contacts: [{uri, label, mail}], parts:
/// [{id, name, on}], hide, steps: [{uid, words}], papers: [{uri, words}]}`.
fn read(shared: &Arc<Shared>, asked: &Value) -> Result<Value, String> {
    let loaded = crate::work::loaded(shared);
    let project = project_of(&loaded, asked)?;
    let helper = project.helper.clone().unwrap_or_default();
    let dossier = gathered(shared, &loaded, project, &helper);
    let kept = project.dossier_parts.clone().unwrap_or_default();
    let ticked: Vec<&str> = kept.split('+').filter(|w| dossier::PARTS.contains(w)).collect();
    let to = contacts::card_named(&loaded.contacts, &helper).map(chosen);
    Ok(json!({
        "title": dossier.title,
        "to": to,
        "contacts": choices(&loaded.contacts),
        "parts": dossier::PARTS.iter().map(|id| json!({ "id": id, "name": tr().text(&format!("dossier-{id}"), None), "on": ticked.is_empty() || ticked.contains(id) })).collect::<Vec<_>>(),
        "hide": kept.split('+').any(|w| w == dossier::HIDE_NUMBERS),
        "steps": dossier.steps.lines.iter().map(|l| json!({ "uid": links::id_of(&l.uri), "words": l.words })).collect::<Vec<_>>(),
        "papers": dossier.papers.lines.iter().filter(|l| dossier::can_go(&l.uri)).map(|l| json!({ "uri": l.uri, "words": l.words })).collect::<Vec<_>>(),
    }))
}

fn chosen(card: &Contact) -> Value {
    json!({ "uri": links::contact_uri(&card.uid), "label": label(card), "mail": mail_of(card) })
}

fn mail_of(card: &Contact) -> String {
    card.emails.iter().map(|e| e.value.trim()).find(|v| !v.is_empty()).unwrap_or_default().to_string()
}

fn label(card: &Contact) -> String {
    let name = card.name.trim();
    if name.is_empty() { card.org.trim().to_string() } else { name.to_string() }
}

/// The cards by name; two of one name told apart by their organisation or address.
fn choices(cards: &[Contact]) -> Vec<Value> {
    let mut seen: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for card in cards {
        *seen.entry(label(card)).or_default() += 1;
    }
    let named = |card: &Contact| {
        let mut row = chosen(card);
        if seen.get(&label(card)).is_some_and(|n| *n > 1) {
            let apart = [mail_of(card), card.org.trim().to_string(), card.phones.first().map(|p| p.value.clone()).unwrap_or_default()].into_iter().find(|w| !w.is_empty()).unwrap_or_default();
            row["label"] = json!(if apart.is_empty() { label(card) } else { format!("{} · {apart}", label(card)) });
        }
        row
    };
    let mut out: Vec<Value> = cards.iter().filter(|c| !label(c).is_empty()).map(named).collect();
    out.sort_by_key(|c| c["label"].as_str().unwrap_or_default().to_lowercase());
    out
}

/// The page's words as plain text, for the card's « The page » and to paste in a message.
fn words(shared: &Arc<Shared>, asked: &Value) -> Result<String, String> {
    let loaded = crate::work::loaded(shared);
    let project = project_of(&loaded, asked)?;
    let helper = text(asked, "to");
    let name = contacts::card_named(&loaded.contacts, &helper).map(dossier::first_name).unwrap_or_default();
    let dossier = gathered(shared, &loaded, project, &helper);
    Ok(format!("{}\n\n{}", dossier.title, dossier::body(&dossier, &asked_of(asked), &name, "", false, tr())))
}

/// The page kept as a draft letter; with `mail`, a mail draft to the helper too, the page and the
/// ticked papers with it; `words`, the message's own in the place of the page's. The ticked steps are handed over last, with Undo, once all is written.
fn make(qt: &QtThread, shared: &Arc<Shared>, given: &Value, message: Option<String>) -> Result<Value, String> {
    let loaded = crate::work::loaded(shared);
    let project = project_of(&loaded, given)?;
    let helper = contacts::card_named(&loaded.contacts, &text(given, "to")).ok_or_else(|| say("hand-to-unknown", &[("name", text(given, "name"))]))?;
    let uri = links::contact_uri(&helper.uid);
    let asked = asked_of(given);
    let by_mail = given["mail"].as_bool().unwrap_or(false);
    let address = mail_of(helper);
    if by_mail && address.is_empty() {
        return Err(tr().text("hand-mail-none", None));
    }
    let config = load_config();
    let places = config.places().ok_or_else(|| tr().text("hand-no-letters", None))?;
    let dossier = gathered(shared, &loaded, project, &uri);
    let files = files_of(&asked.going)?;
    // To print, one file: the papers after the page. By mail, each on its own beside it.
    let after: &[(String, Vec<u8>)] = if by_mail { &[] } else { &files };
    let profile = sioul_core::persons::here();
    let context = crate::writing::context(&profile);
    let (letter, rendered, words) = Letters::try_change_at(&places, |all| dossier::make(all, &dossier, &asked, helper, after, &context, tr()))?;
    let _ = qt.queue(|mut sioul| sioul.as_mut().letters_changed());
    if let Some(root) = config.records_root()
        && let Err(e) = sioul_core::projects::set_helper(&sioul_core::projects::file_in(&root), &project.id, &uri, &asked.parts)
    {
        eprintln!("sioul: who helps with a project, not kept: {e}");
    }
    let draft = if by_mail { mail(&config, project, helper, &letter.id, &dossier.title, message.unwrap_or(words), &rendered.pdf, &files) } else { Ok(String::new()) };
    let hand = || {
        if asked.handed.is_empty() {
            crate::work::show_work(qt, shared);
            return String::new();
        }
        let things: Vec<Value> = asked.handed.iter().map(|uid| json!({ "thing": "task", "uid": uid })).collect();
        let who = json!({ "assignee": { "name": label(helper), "address": address, "contact": uri } });
        let answer: Value = serde_json::from_str(&crate::batch::apply(qt, shared, &json!(things).to_string(), &who.to_string())).unwrap_or_default();
        answer["error"].as_str().unwrap_or_default().to_string()
    };
    Ok(answered(&letter.id, draft, hand, &say("hand-letter-made", &[("name", label(helper))])))
}

/// The answer once the page is kept as letter `letter`: the steps ticked are handed over whether
/// the message could be made or not (the card closes on the page either way), and what failed is
/// said with the page, which is never made twice.
fn answered(letter: &str, draft: Result<String, String>, hand: impl FnOnce() -> String, said: &str) -> Value {
    let not_handed = hand();
    let (draft, not_made) = match draft {
        Ok(draft) => (draft, String::new()),
        Err(problem) => (String::new(), problem),
    };
    let problems: Vec<String> = [not_made, not_handed].into_iter().filter(|p| !p.is_empty()).collect();
    if problems.is_empty() { json!({ "letter": letter, "draft": draft, "said": said }) } else { json!({ "letter": letter, "draft": draft, "said": "", "problem": problems.join(" ") }) }
}

/// « I need someone » on a task: a short message to who helps with its project, the page with it.
/// Nobody known, or no address to write to: the project's card opens; in no project, the message
/// waits for whom it goes to. Nothing says on the task that one was stuck.
fn stuck(qt: &QtThread, shared: &Arc<Shared>, uid: &str) -> Result<Value, String> {
    let loaded = crate::work::loaded(shared);
    let config = load_config();
    let task = loaded.tasks.iter().find(|t| t.uid == uid).ok_or_else(|| tr().text("task-gone", None))?;
    let inserts = Inserts::own(&config, "").about([&links::task_uri(uid)], &loaded, sioul_core::zone::now().date(), tr());
    let words = phrases::stuck(config.notes_root_path().as_deref(), &config.written, &inserts, tr());
    let Some(project) = task.projects.iter().find_map(|id| loaded.projects.iter().find(|p| &p.id == id)) else {
        let draft = crate::work::draft_about_task(qt, shared, uid, |draft, task| {
            draft.to.clear();
            draft.subject = task.title.clone();
            draft.body = words;
        })?;
        return Ok(json!({ "draft": draft }));
    };
    let helper = project.helper.clone().unwrap_or_default();
    if contacts::card_named(&loaded.contacts, &helper).is_none_or(|card| mail_of(card).is_empty()) {
        return Ok(json!({ "project": project.id }));
    }
    let given = json!({ "project": project.id, "to": helper, "ask": tr().text("dossier-ask-1", None), "parts": project.dossier_parts.clone().unwrap_or_default(), "mail": true });
    make(qt, shared, &given, Some(words))
}

/// Whether a project names who helps with it, from what the window already shows: a message's
/// menu offers « Forward to who helps me » by it, on the window's thread.
pub(crate) fn known(shared: &Shared) -> bool {
    crate::work::loaded_known(shared).is_some_and(|loaded| loaded.projects.iter().any(|p| p.helper.as_deref().is_some_and(|h| !h.is_empty())))
}

/// « Forward to who helps me » on a message: a forward to who helps with its project (its own, or
/// that of a task tied to it; none, the one person who helps with every project that names
/// someone), with who sent it, the task it became and that task's date on top. Whom it goes to is
/// left empty when that is not known. A draft: nothing is sent.
fn forward(shared: &Arc<Shared>, key: &str) -> Result<Value, String> {
    let loaded = crate::work::loaded(shared);
    let uri = crate::work::uri_of("mail", key);
    let built = crate::work::ties_now(shared, &loaded);
    let world = built.world(&loaded);
    let mail = world.describe(&uri);
    let tied = world.related(&uri);
    let ids = |kind: Kind| tied.iter().filter(|r| r.kind == kind).map(|r| links::id_of(&r.uri)).collect::<Vec<_>>();
    let tasks: Vec<_> = ids(Kind::Task).iter().filter_map(|uid| loaded.tasks.iter().find(|t| &t.uid == uid)).filter(|t| t.status.is_open()).collect();
    let of_tasks = tasks.iter().flat_map(|t| t.projects.iter().cloned());
    let projects: Vec<&Project> = ids(Kind::Project).into_iter().chain(of_tasks).filter_map(|id| loaded.projects.iter().find(|p| p.id == id)).collect();
    let project = projects.iter().copied().find(|p| helper_of(&loaded, p).is_some()).or_else(|| projects.first().copied());
    let helper = match project {
        Some(project) => helper_of(&loaded, project),
        None => {
            let all: std::collections::BTreeMap<&str, &Contact> = loaded.projects.iter().filter_map(|p| helper_of(&loaded, p)).map(|c| (c.uid.as_str(), c)).collect();
            if all.len() == 1 { all.into_values().next() } else { None }
        }
    };
    let today = sioul_core::zone::now().date();
    let mut lines = Vec::new();
    if mail.found && !mail.detail.trim().is_empty() {
        lines.push(say("hand-forward-from", &[("name", mail.detail.trim().to_string())]));
    }
    // Its first task by date: what it asks, by when.
    if let Some(task) = tasks.iter().min_by_key(|t| (t.due_date().is_none(), t.due_date())) {
        lines.push(say("hand-forward-asks", &[("what", task.title.clone())]));
        if let Some(due) = task.due_date() {
            lines.push(say("hand-forward-by", &[("day", tr().day_in(due, today))]));
        }
    }
    if let Some(project) = project {
        lines.push(say("hand-forward-project", &[("name", project.title.clone())]));
    }
    let ask = tr().text("hand-forward-ask", None);
    let words = if lines.is_empty() { ask } else { format!("{ask}\n\n{}", lines.iter().map(|l| format!("- {l}")).collect::<Vec<_>>().join("\n")) };
    let id = crate::mail::compose("forward", key, "")?;
    let mut draft = sioul_core::compose::Draft::by_id(&id).ok_or_else(|| tr().text("mail-message-gone", None))?;
    if let Some(helper) = helper {
        draft.to = vec![sioul_core::compose::entry(Some(&helper.name), &mail_of(helper))];
    }
    draft.body = words;
    if let Some(project) = project {
        draft.links.push(links::project_uri(&project.id));
    }
    draft.save()?;
    Ok(json!({ "draft": id }))
}

/// Who helps with a project, a card with an address to write to.
fn helper_of<'a>(loaded: &'a Loaded, project: &Project) -> Option<&'a Contact> {
    contacts::card_named(&loaded.contacts, project.helper.as_deref().filter(|h| !h.is_empty())?).filter(|card| !mail_of(card).is_empty())
}

/// The mail draft: the page's words, its PDF, the papers; tied to the project and to the page.
#[allow(clippy::too_many_arguments)]
fn mail(config: &sioul_core::config::Config, project: &Project, helper: &Contact, letter: &str, title: &str, words: String, pdf: &[u8], files: &[(String, Vec<u8>)]) -> Result<String, String> {
    let account = config.accounts.iter().find(|a| a.syncs()).map(|a| a.id.clone()).unwrap_or_default();
    let mut draft = sioul_core::compose::Draft::new(&account);
    draft.to = vec![sioul_core::compose::entry(Some(&helper.name), &mail_of(helper))];
    draft.subject = title.to_string();
    draft.body = words;
    draft.links = vec![links::project_uri(&project.id), links::letter_uri(letter)];
    // Copies of the drafts' own: the page moves once it is sent, a paper may be filed elsewhere.
    let kept = sioul_core::handed::Incoming::here();
    let page = sioul_core::notes::file_name(title);
    let page = page.strip_suffix(".md").unwrap_or(&page).to_string();
    draft.attachments.push(kept.keep(&format!("{page}.pdf"), pdf)?);
    for (name, bytes) in files {
        draft.attachments.push(kept.keep(name, bytes)?);
    }
    sioul_core::mailsign::sign_below(&mut draft, config.account(&account));
    draft.save()?;
    Ok(draft.id)
}

/// The papers and letters to send, each its file's name and bytes; one not on this device is said.
fn files_of(uris: &[String]) -> Result<Vec<(String, Vec<u8>)>, String> {
    if uris.is_empty() {
        return Ok(Vec::new());
    }
    let letters = load_config().places().and_then(|p| Letters::load_at(&p).ok());
    let wallet = crate::papers::wallet().ok();
    let path_of = |uri: &str| -> Option<PathBuf> {
        let id = links::id_of(uri);
        match links::kind_of(uri) {
            Kind::Letter => letters.as_ref().and_then(|all| all.get(&id).map(|l| all.docs.path_of(&l.file))),
            Kind::Paper => wallet.as_ref().and_then(|w| w.papers.iter().find(|p| p.id == id).and_then(|p| w.file_path(p))),
            _ => None,
        }
    };
    uris.iter()
        .map(|uri| {
            let path = path_of(uri).ok_or_else(|| say("hand-file-gone", &[("name", links::id_of(uri))]))?;
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let bytes = crate::files::read(&path).map_err(|_| say("hand-file-gone", &[("name", name.clone())]))?;
            Ok((name, bytes))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A message that could not be made keeps no ticked step back: they are handed over, and each
    /// thing that failed is said.
    #[test]
    fn the_steps_go_whatever_became_of_the_message() {
        let handed = std::cell::Cell::new(0);
        let hand = |problem: &'static str| {
            handed.set(handed.get() + 1);
            problem.to_string()
        };
        assert_eq!(answered("l-1", Err("No room.".into()), || hand(""), "Made."), json!({ "letter": "l-1", "draft": "", "said": "", "problem": "No room." }));
        assert_eq!(handed.get(), 1, "handed over all the same");
        assert_eq!(answered("l-1", Err("No room.".into()), || hand("Not written."), "Made.")["problem"], "No room. Not written.");
        assert_eq!(answered("l-1", Ok("d-1".into()), || hand("Not written."), "Made."), json!({ "letter": "l-1", "draft": "d-1", "said": "", "problem": "Not written." }));
        assert_eq!(answered("l-1", Ok("d-1".into()), || hand(""), "Made."), json!({ "letter": "l-1", "draft": "d-1", "said": "Made." }));
    }
}
