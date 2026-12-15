// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Written letters for agents (docs/mcp.md, "Written letters"): a draft
//! written as the window writes one (`letter::written::create`), its source
//! and its PDF side by side in the letters' folder; a draft changed and
//! rendered again; a letter's PDF rendered on demand (a sent letter's is
//! frozen, never rendered); an address checked against the country format
//! and its envelopes' windows, on this computer, never sent anywhere.
//!
//! Agents never send: no tool here posts, prints or signs. Each writing is
//! said in the window with Undo of the list and of the source. Consent holds
//! as for `add_letter`: a draft goes only where agents may write, and a
//! letter kept from agents is refused.

use super::access;
use super::items::say_in_window;
use super::tools::{Answer, Args};
use super::write;
use crate::Session;
use serde_json::{Value, json};
use sioul_core::agentwrites::FileChange;
use sioul_core::letter::{self, Context, Header, NoProfile, Recipient, Remark, written};
use sioul_core::letters::{Letters, State};
use sioul_core::links::{self, Kind, Loaded};
use std::path::PathBuf;

/// The household's profile, for `from: me/home`: you, and the persons of
/// the household opened to agents, whose details `profile` gives agents
/// already; one kept from agents answers nothing here, and the sender is
/// then what the letter writes.
fn profile(s: &Session) -> sioul_core::persons::Persons {
    let mut store = super::profile::store(s);
    store.persons.retain(|p| p.agents);
    store
}

/// The render's context: today, and the defaults of Letters ▸ ⚙.
fn context<'a>(s: &Session, profile: &'a dyn letter::Profile) -> Context<'a> {
    let mut c = Context::new(sioul_core::zone::now().date(), profile);
    let settings = &s.config.letters;
    if let Some(format) = &settings.format {
        c.format = format.clone();
    }
    if let Some(envelope) = &settings.envelope {
        c.envelope = envelope.clone();
    }
    if let Some(shows) = &settings.from_shows {
        c.from_shows = shows.clone();
    }
    c
}

/// A written draft marked as sent by `update_letter` (state "sent"), as the
/// window's "Mark as sent…" does: written out with the day it went (today
/// when unsaid), how and its tracking number, rendered one last time, filed
/// under sent/.
pub(super) fn freeze(s: &Session, all: &mut Letters, id: &str, sent: Option<jiff::civil::Date>, how: &str, tracking: &str) -> Result<sioul_core::letters::Letter, String> {
    let me = profile(s);
    let ctx = context(s, &me);
    let day = sent.unwrap_or(ctx.today);
    written::mark_sent(all, id, &ctx, day, how, tracking)
}

/// A recipient from an address Sioul knows (a card, a person), checked as `link` checks it.
fn recipient_from(uri: &str, loaded: &Loaded, world: &links::World, consent: &sioul_core::consent::Consent) -> Result<Recipient, String> {
    let uri = write::known(world, consent, uri)?;
    match links::kind_of(&uri) {
        Kind::Contact => {
            let uid = links::id_of(&uri);
            let card = loaded.contacts.iter().find(|c| c.uid == uid).ok_or_else(|| format!("No card is at <{uri}>."))?;
            let name = if card.name.trim().is_empty() { card.org.clone() } else { card.name.clone() };
            let address = card.addresses.first().map(|a| a.value.clone()).unwrap_or_default();
            Ok(Recipient { contact: uri, name, address, ..Recipient::default() })
        }
        Kind::Person => Ok(Recipient { person: uri.clone(), name: world.describe(&uri).title, ..Recipient::default() }),
        _ => Err(format!("<{uri}> is neither a card nor a person: give a contact (sioul:contact/…), a person (sioul:person/…), or a name and an address.")),
    }
}

/// The recipients given: addresses of cards or persons, or objects with name, attention and address.
fn recipients(args: &Args, loaded: &Loaded, world: &links::World, consent: &sioul_core::consent::Consent) -> Result<Option<Vec<Recipient>>, String> {
    let Some(given) = args.raw("to") else { return Ok(None) };
    let items: Vec<Value> = match given {
        Value::Array(items) => items.clone(),
        Value::Null => return Ok(None),
        other => vec![other.clone()],
    };
    let mut out = Vec::new();
    for item in items {
        match item {
            Value::String(text) if text.trim().starts_with("sioul:") => out.push(recipient_from(text.trim(), loaded, world, consent)?),
            Value::String(text) => {
                let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
                let name = lines.next().unwrap_or("").to_string();
                out.push(Recipient { name, address: lines.collect::<Vec<_>>().join("\n"), ..Recipient::default() });
            }
            Value::Object(map) => {
                let text = |k: &str| map.get(k).and_then(Value::as_str).map(|t| super::tools::text_lines(t).trim().to_string()).unwrap_or_default();
                let mut r = Recipient { name: text("name"), attention: text("attention"), address: text("address"), ..Recipient::default() };
                for key in ["contact", "person"] {
                    let uri = text(key);
                    if !uri.is_empty() {
                        let found = recipient_from(&uri, loaded, world, consent)?;
                        if r.name.is_empty() {
                            r.name = found.name;
                        }
                        if r.address.is_empty() {
                            r.address = found.address;
                        }
                        r.contact = found.contact;
                        r.person = found.person;
                    }
                }
                out.push(r);
            }
            _ => return Err("“to” is a list: each a card's or a person's address, or { name, attention, address }.".into()),
        }
    }
    Ok(Some(out))
}

/// The header's fields an agent gives, over `h`.
fn header_fields(args: &Args, h: &mut Header) -> Result<(), String> {
    for (key, field) in [
        ("subject", &mut h.subject),
        ("opening", &mut h.opening),
        ("closing", &mut h.closing),
        ("our_ref", &mut h.our_ref),
        ("your_ref", &mut h.your_ref),
        ("place", &mut h.place),
        ("envelope", &mut h.envelope),
        ("format", &mut h.format),
        ("language", &mut h.language),
        ("paper", &mut h.paper),
    ] {
        if args.has(key) {
            *field = args.line(key)?.unwrap_or_default();
        }
    }
    for (key, field) in [("signature", &mut h.signature), ("ps", &mut h.ps)] {
        if args.has(key) {
            *field = args.body(key)?.trim().to_string();
        }
    }
    if args.has("date") {
        h.date = args.date("date")?.map(|d| d.to_string()).unwrap_or_default();
    }
    if args.has("from") {
        let from = args.line("from")?.unwrap_or_default();
        let (person, place) = from.split_once('/').map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).unwrap_or((from.trim().to_string(), "home".to_string()));
        h.from.person = person;
        h.from.place = place;
    }
    if args.has("enclosures") {
        h.enclosures = args.list("enclosures")?;
    }
    if args.has("cc") {
        h.cc = args.list("cc")?;
    }
    match args.raw("registered") {
        None => {}
        Some(Value::Bool(true)) => h.registered = Some(String::new()),
        Some(Value::Bool(false)) | Some(Value::Null) => h.registered = None,
        Some(_) => h.registered = args.line("registered")?.filter(|t| !t.is_empty()),
    }
    if args.has("font_size") {
        h.font_size = args.decimal("font_size", 8.0, 12.0)?.map(|n| n as f32);
    }
    if h.envelope.trim() == "us-10" || h.envelope.trim() == "#10" {
        h.envelope = "us10".into();
    }
    if !h.format.is_empty() && letter::format::get(&h.format).is_none() {
        return Err(format!("“format” is one of {}; not “{}”.", letter::format::ids().join(", "), crate::one_line(&h.format)));
    }
    if args.has("signature_picture") && args.flag("signature_picture")? {
        return Err("The signature's picture is placed by the person alone: leave signature_picture out.".into());
    }
    Ok(())
}

/// The remarks said in the configuration's language, and as data.
fn remarks_of(s: &Session, remarks: &[Remark]) -> (Vec<String>, Value) {
    let said: Vec<String> = remarks.iter().map(|r| r.say(&s.tr)).collect();
    let data = remarks.iter().zip(&said).map(|(r, t)| json!({ "id": r.id(), "said": t })).collect::<Vec<_>>();
    (said, json!(data))
}

fn placed_of(rendered: &letter::Rendered) -> Value {
    json!(rendered.placed.iter().map(|p| json!({ "part": p.part.id(), "page": p.page + 1, "left_mm": p.left, "top_mm": p.top, "right_mm": p.right, "bottom_mm": p.bottom })).collect::<Vec<_>>())
}

/// The list and a source as they were, for the window's Undo.
fn before(path: &std::path::Path) -> (PathBuf, Option<String>) {
    (path.to_path_buf(), crate::files::read_to_string(path).ok())
}

fn undo_of(was: Vec<(PathBuf, Option<String>)>) -> Vec<FileChange> {
    was.into_iter().map(|(p, b)| FileChange::of(&p, b)).filter(|c| c.before != c.after).collect()
}

/// A letter's address and its id, from what an agent gives.
fn letter_id(args: &Args) -> Result<(String, String), String> {
    let given = args.needed("letter")?;
    let id = if given.contains(':') { links::id_of(&given) } else { given };
    let uri = links::letter_uri(&id);
    Ok((id, uri))
}

pub fn draft_letter(s: &Session, args: &Args) -> Result<Answer, String> {
    let places = s.config.places().ok_or_else(|| s.tr.text("error-no-store", None))?;
    let loaded = Loaded::read(&s.config);
    let world = loaded.world();
    let consent = access::of(s, &loaded);
    let mut h = Header { from: letter::Sender { person: "me".into(), place: "home".into(), ..letter::Sender::default() }, ..Header::default() };
    let mut folder = args.line("folder")?.unwrap_or_default();
    let mut project = String::new();
    let mut ties: Vec<String> = args.list("links")?;
    // A reply: the recipient from the letter's sender, its reference as yours, its project and folder.
    if let Some(reply_to) = args.text("reply_to")? {
        let id = links::id_of(&reply_to);
        let uri = links::letter_uri(&id);
        let all = Letters::load_at(&places)?;
        let first = all.get(&id).cloned().ok_or_else(|| format!("No letter is at <{uri}>: letters gives their addresses."))?;
        if !consent.allows_projects([first.project.as_str()]) || consent.keeps_for_persons(&uri) {
            return Err(access::kept("That letter"));
        }
        h.to = vec![Recipient { name: first.reading.sender.clone(), ..Recipient::default() }];
        h.your_ref = first.reading.reference.clone();
        project = first.project.clone();
        if folder.is_empty() {
            folder = all.folder_of(&first);
        }
        ties.push(uri);
    }
    if let Some(to) = recipients(args, &loaded, &world, &consent)? {
        h.to = to;
    }
    header_fields(args, &mut h)?;
    if let Some(given) = args.text("project")? {
        let uri = write::known(&world, &consent, &if given.contains(':') { given.clone() } else { links::project_uri(&given) })?;
        project = links::id_of(&uri);
    }
    let mut ties = write::known_all(&world, &consent, &ties)?;
    let mut projects = write::projects_among(&ties);
    if !project.is_empty() {
        projects.push(project.clone());
    }
    write::may_write(&consent, &projects)?;
    let body = args.body("body")?;
    let manifest = Letters::folder(&places.records).join(sioul_core::letters::MANIFEST);
    let was = before(&manifest);
    let me = profile(s);
    let ctx = context(s, &me);
    let (letter, rendered) = Letters::try_change_at(&places, |all| {
        let (mut letter, rendered) = written::create(all, h.clone(), &body, &folder, &ctx)?;
        letter.project = project.clone();
        all.put(letter.clone());
        Ok((letter, rendered))
    })?;
    let uri = links::letter_uri(&letter.id);
    ties.retain(|t| *t != uri);
    for tie in &ties {
        write::tie(s, &loaded, tie, &uri)?;
    }
    let to = if letter.reading.sender.is_empty() { "?".to_string() } else { letter.reading.sender.clone() };
    let md = places.letters.path_of(&letter.markdown);
    say_in_window(s.say("agent-letter-drafted", &[("to", to.clone())]), undo_of(vec![was, (md, None)]));
    let (said, remarks) = remarks_of(s, &rendered.remarks);
    let mut text = format!("Draft letter to {} written: <{uri}>. Its source: {}; its PDF: {} ({} page{}). Nothing was sent: the person prints or sends it.", crate::one_line(&to), letter.markdown, letter.file, rendered.pages, if rendered.pages == 1 { "" } else { "s" });
    for line in &said {
        text.push_str(&format!("\n- {line}"));
    }
    Ok(Answer { text, data: json!({ "letter": uri, "state": letter.state.id(), "source": letter.markdown, "pdf": letter.file, "pages": rendered.pages, "remarks": remarks, "address": rendered.address, "tied": ties, "project": letter.project }) })
}

/// The letter of an address, refused when kept from agents.
fn reachable(s: &Session, id: &str, uri: &str) -> Result<(sioul_core::storage::Places, sioul_core::letters::Letter), String> {
    let places = s.config.places().ok_or_else(|| s.tr.text("error-no-store", None))?;
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let all = Letters::load_at(&places)?;
    let letter = all.get(id).cloned().ok_or_else(|| format!("No letter is at <{uri}>: letters gives their addresses."))?;
    if !consent.allows_projects([letter.project.as_str()]) || consent.keeps_for_persons(uri) {
        return Err(access::kept("This letter"));
    }
    Ok((places, letter))
}

pub fn update_letter_draft(s: &Session, args: &Args) -> Result<Answer, String> {
    let (id, uri) = letter_id(args)?;
    let (places, letter) = reachable(s, &id, &uri)?;
    if letter.markdown.is_empty() {
        return Err("This letter is a scan: it has no source to change. update_letter changes its card.".into());
    }
    if letter.state != State::Draft {
        return Err("This letter is not a draft: a sent letter stays as it left.".into());
    }
    let loaded = Loaded::read(&s.config);
    let world = loaded.world();
    let consent = access::of(s, &loaded);
    let all = Letters::load_at(&places)?;
    let (mut h, mut body) = written::read(&all, &letter)?;
    if let Some(to) = recipients(args, &loaded, &world, &consent)? {
        h.to = to;
    }
    header_fields(args, &mut h)?;
    if args.has("body") {
        body = args.body("body")?;
    }
    let manifest = Letters::folder(&places.records).join(sioul_core::letters::MANIFEST);
    let md = places.letters.path_of(&letter.markdown);
    let was = vec![before(&manifest), before(&md)];
    let me = profile(s);
    let ctx = context(s, &me);
    let (letter, rendered) = Letters::try_change_at(&places, |all| written::save(all, &id, &h, &body, &ctx))?;
    let to = if letter.reading.sender.is_empty() { "?".to_string() } else { letter.reading.sender.clone() };
    say_in_window(s.say("agent-letter-redrafted", &[("to", to.clone())]), undo_of(was));
    let (said, remarks) = remarks_of(s, &rendered.remarks);
    let mut text = format!("Draft letter to {} changed and rendered again: <{uri}>, {} page{}.", crate::one_line(&to), rendered.pages, if rendered.pages == 1 { "" } else { "s" });
    for line in &said {
        text.push_str(&format!("\n- {line}"));
    }
    Ok(Answer { text, data: json!({ "letter": uri, "source": letter.markdown, "pdf": letter.file, "pages": rendered.pages, "remarks": remarks, "address": rendered.address }) })
}

pub fn render_letter(s: &Session, args: &Args) -> Result<Answer, String> {
    let (id, uri) = letter_id(args)?;
    let (places, letter) = reachable(s, &id, &uri)?;
    if letter.markdown.is_empty() {
        return Err("This letter is a scan: there is nothing to render.".into());
    }
    let me = profile(s);
    let ctx = context(s, &me);
    let frozen = letter.state != State::Draft;
    let (letter, rendered) = Letters::try_change_at(&places, |all| written::rerender(all, &id, &ctx))?;
    let (said, remarks) = remarks_of(s, &rendered.remarks);
    let pdf = places.letters.path_of(&letter.file);
    let mut text = if frozen {
        format!("This letter was sent: its PDF stays as it left, nothing was rendered. {}", pdf.display())
    } else {
        format!("Rendered: {} ({} page{}).", pdf.display(), rendered.pages, if rendered.pages == 1 { "" } else { "s" })
    };
    for line in &said {
        text.push_str(&format!("\n- {line}"));
    }
    let mut data = json!({ "letter": uri, "pdf": pdf.display().to_string(), "pages": rendered.pages, "frozen": frozen, "remarks": remarks });
    if args.flag("placed")? {
        data["placed"] = placed_of(&rendered);
    }
    Ok(Answer { text, data })
}

pub fn check_address(s: &Session, args: &Args) -> Result<Answer, String> {
    let loaded = Loaded::read(&s.config);
    let world = loaded.world();
    let consent = access::of(s, &loaded);
    let mut r = Recipient::default();
    if let Some(uri) = args.text("contact")?.or(args.text("person")?) {
        r = recipient_from(&uri, &loaded, &world, &consent)?;
    }
    if let Some(text) = args.text("address")? {
        let text = super::tools::text_lines(&text);
        let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
        r.name = lines.next().unwrap_or("").to_string();
        r.address = lines.collect::<Vec<_>>().join("\n");
        r.contact.clear();
        r.person.clear();
    }
    if r.name.trim().is_empty() && r.address.trim().is_empty() {
        return Err("Give an address (its lines), a contact (sioul:contact/…) or a person (sioul:person/…).".into());
    }
    let format = args.line("format")?.unwrap_or_else(|| s.config.letters.format.clone().unwrap_or_else(|| "fr".into()));
    if letter::format::get(&format).is_none() {
        return Err(format!("“format” is one of {}; not “{}”.", letter::format::ids().join(", "), crate::one_line(&format)));
    }
    let envelope = args.line("envelope")?.unwrap_or_default();
    let h = Header { format: format.clone(), envelope: envelope.clone(), to: vec![r], ..Header::default() };
    let me = NoProfile;
    let ctx = context(s, &me);
    let laid = letter::lay_out(&letter::header::write(&h, ""), &ctx).map_err(|e| e.to_string())?;
    let address_remarks: Vec<Remark> = laid.remarks.into_iter().filter(|r| matches!(r, Remark::TooManyLines { .. } | Remark::LongLine { .. } | Remark::TooWide { .. } | Remark::TooTall { .. } | Remark::Fits { .. } | Remark::UnknownEnvelope { .. })).collect();
    let (said, remarks) = remarks_of(s, &address_remarks);
    let fits: Vec<String> = address_remarks.iter().find_map(|r| if let Remark::Fits { fits, .. } = r { Some(fits.clone()) } else { None }).unwrap_or_default();
    let mut text = format!("As the {} format writes it, at {} pt:\n{}", format, laid.address_size, laid.address.iter().map(|l| format!("    {l}")).collect::<Vec<_>>().join("\n"));
    for line in &said {
        text.push_str(&format!("\n- {line}"));
    }
    text.push_str("\nOnly its form was checked, on this computer: whether the address exists is not.");
    Ok(Answer { text, data: json!({ "format": format, "lines": laid.address, "size": laid.address_size, "fits": fits, "remarks": remarks, "exists": Value::Null }) })
}
