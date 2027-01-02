// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `draft_dossier`: a project's page for someone who helps
//! (`sioul_core::dossier`, docs/projects.md, "Handing a project over"), as
//! « Hand over… » in the window makes it, from what agents may read alone.
//! A draft letter, and a mail draft when asked; nothing is sent.

use super::access;
use super::tools::{Answer, Args};
use super::write;
use crate::{Session, one_line};
use serde_json::json;
use sioul_core::agentwrites::FileChange;
use sioul_core::dossier::{self, Asked, Sources};
use sioul_core::letters::Letters;
use sioul_core::links;
use sioul_core::projects;

pub fn draft_dossier(s: &Session, args: &Args) -> Result<Answer, String> {
    let root = s.config.records_root().ok_or_else(|| s.tr.text("error-no-store", None))?;
    let places = s.config.places().ok_or_else(|| s.tr.text("error-no-store", None))?;
    let desk = super::read::Desk::read(s);
    let (loaded, consent) = (&desk.loaded, &desk.consent);
    let project = super::projects::find(s, loaded, &args.needed("project")?)?;
    if project.state() == projects::State::Archived {
        return Err(format!("“{}” is archived, read-only: it is reopened first (set_project_state), when the person asks.", one_line(&project.title)));
    }
    write::may_write(consent, &[project.id.clone()])?;
    let built = sioul_core::ties::Built::of(&s.config, loaded);
    let world = built.world(loaded);
    let allowed = |uri: &str| access::allows(consent, &world, uri);
    let wanted = args.text("to")?.or_else(|| project.helper.clone()).ok_or("Whom it is for is not known yet: give “to”, a contact's address (search_contacts).")?;
    let helper = sioul_core::contacts::card_named(&loaded.contacts, wanted.trim()).filter(|card| allowed(&links::contact_uri(&card.uid))).ok_or_else(|| format!("No contact open to agents is at “{}”: search_contacts gives their addresses.", one_line(&wanted)))?;
    let uri = links::contact_uri(&helper.uid);
    let given = args.list("parts")?;
    if let Some(wrong) = given.iter().find(|p| !dossier::PARTS.contains(&p.as_str())) {
        return Err(format!("“parts” takes {}; not “{}”.", dossier::PARTS.join(", "), one_line(wrong)));
    }
    let kept = project.dossier_parts.clone().unwrap_or_default();
    let mut parts = if given.is_empty() { kept } else { given.join("+") };
    if args.flag("hide_numbers")? {
        parts = format!("{parts}+{}", dossier::HIDE_NUMBERS);
    }
    let asked = Asked { ask: args.needed("ask")?, parts: dossier::parts_kept(&parts), ..Asked::default() };
    let by_mail = args.flag("mail")?;
    let address = helper.emails.iter().map(|e| e.value.trim().to_string()).find(|v| !v.is_empty()).unwrap_or_default();
    // The draft is a message: Mail open to writing, whatever the letters are.
    if by_mail && !super::gates::writes(s, "mail") {
        return Err(super::gates::closed_to_writes("mail"));
    }
    if by_mail && address.is_empty() {
        return Err("This contact has no mail address: leave “mail” out; the person prints the page or copies its text.".into());
    }
    let account = if by_mail { Some(write::sender(s, None)?) } else { None };
    let access = sioul_core::agents::Access::of(&s.config);
    let letters = Letters::load_at(&places)?.list;
    let contracts = s.config.records_root().filter(|_| access.reach("contracts").reads()).and_then(|root| sioul_core::contracts::Contracts::load(&root).ok()).map(|c| c.list).unwrap_or_default();
    let letters: Vec<_> = letters.into_iter().filter(|l| consent.allows_letter(&l.id, &l.project)).collect();
    // Its client belongs to the row « Clients », left out while that row is off (as `list_projects` does).
    let mut told = project.clone();
    if !access.reach("clients").reads() {
        told.client = None;
    }
    let made = dossier::gather(&told, &uri, &Sources { loaded, world: &world, letters: &letters, contracts: &contracts, plan: Some(&desk.plan), now: sioul_core::zone::now().timestamp().as_second(), allowed: &allowed }, &s.tr);
    let manifest = Letters::folder(&places.records).join(sioul_core::letters::MANIFEST);
    let file = projects::file_in(&root);
    let (letters_before, projects_before) = (crate::files::read_to_string(&manifest).ok(), crate::files::read_to_string(&file).ok());
    let me = super::written::profile(s);
    let ctx = super::written::context(s, &me);
    let (letter, rendered, words) = Letters::try_change_at(&places, |all| dossier::make(all, &made, &asked, helper, &[], &ctx, &s.tr))?;
    projects::set_helper(&file, &project.id, &uri, &asked.parts)?;
    let letter_uri = links::letter_uri(&letter.id);
    // The draft message before the change is said: its Undo takes it away with the page.
    let mail = account.map(|account| -> Result<sioul_core::compose::Draft, String> {
        let mut draft = sioul_core::compose::Draft::new(&account.id);
        write::free_draft(&mut draft);
        draft.to = vec![sioul_core::compose::entry(Some(&helper.name), &address)];
        draft.subject = made.title.clone();
        draft.body = words.clone();
        draft.links = vec![links::project_uri(&project.id), letter_uri.clone()];
        draft.attachments.push(sioul_core::handed::Incoming::here().keep(&format!("{}.pdf", sioul_core::notes::text_stem(&sioul_core::notes::file_name(&made.title))), &rendered.pdf)?);
        sioul_core::mailsign::sign_below(&mut draft, Some(account));
        draft.save()?;
        Ok(draft)
    });
    let mut undo: Vec<FileChange> = [(manifest, letters_before), (file, projects_before), (places.letters.path_of(&letter.markdown), None)].into_iter().map(|(path, before)| FileChange::of(&path, before)).collect();
    undo.push(FileChange::rendered(&places.letters.path_of(&letter.file)));
    if let Some(Ok(draft)) = &mail {
        undo.push(FileChange::of(&draft.path(), None));
        undo.extend(draft.attachments.iter().map(|file| FileChange::made(file)));
    }
    undo.retain(|f| f.before != f.after);
    super::items::say_in_window(s.say("agent-letter-drafted", &[("to", one_line(&helper.name))]), undo);
    let mut text = format!("The page of “{}” for {} is written, a draft letter: <{letter_uri}>, {} page{}.", one_line(&project.title), one_line(&helper.name), rendered.pages, if rendered.pages == 1 { "" } else { "s" });
    let mut data = json!({ "project": project.id, "letter": letter_uri, "to": uri, "pages": rendered.pages, "text": words, "dossier": made, "draft": null });
    match mail {
        Some(Ok(draft)) => {
            let draft_uri = links::draft_uri(&draft.id);
            text.push_str(&format!(" A draft message to them holds it: <{draft_uri}>."));
            data["draft"] = json!(draft_uri);
        }
        Some(Err(why)) => return Err(format!("{text} The draft message to them was not made: {why}")),
        None => {}
    }
    text.push_str(" Nothing was sent: the person reads it, then sends or prints it.");
    Ok(Answer { text, data })
}
