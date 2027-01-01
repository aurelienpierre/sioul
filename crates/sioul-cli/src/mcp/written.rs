// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Written letters for agents (docs/mcp.md, "Written letters"): a draft
//! written as the window writes one (`letter::written::create`), its source
//! and its PDF side by side in the letters' folder; a draft changed and
//! rendered again; a letter's PDF rendered on demand (a sent letter's is
//! frozen, never rendered); an address checked against the country format
//! and its envelopes' windows, on this computer, never sent anywhere.
//!
//! A draft's attachments (docs/letters.md, "Attachments") are given whole,
//! in order: those beside it already by their name, with their options
//! changed or not, and files to copy in by a path on this computer or a
//! paper's or a letter's address (refused when kept from agents); those left
//! out are taken off. A picture added without a turn is turned upright by
//! Tesseract's orientation model when this computer has it.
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
use sioul_core::letter::attach::{self, Attachment};
use sioul_core::letter::{self, Context, Header, NoProfile, Recipient, Remark, written};
use sioul_core::letters::{Letters, State};
use sioul_core::links::{self, Kind, Loaded};
use std::path::{Path, PathBuf};

/// The household's profile, for `from: me/home`: you, and the persons of
/// the household opened to agents, whose details `profile` gives agents
/// already; one kept from agents answers nothing here, and the sender is
/// then what the letter writes.
pub(super) fn profile(s: &Session) -> sioul_core::persons::Persons {
    let mut store = super::profile::store(s);
    store.persons.retain(|p| p.agents);
    store
}

/// The render's context: today, and the defaults of Letters ▸ ⚙.
pub(super) fn context<'a>(s: &Session, profile: &'a dyn letter::Profile) -> Context<'a> {
    written::context(&s.config, profile)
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
fn recipient_from(s: &Session, uri: &str, loaded: &Loaded, world: &links::World, consent: &sioul_core::consent::Consent) -> Result<Recipient, String> {
    let uri = write::known(world, consent, uri)?;
    match links::kind_of(&uri) {
        Kind::Contact => {
            let uid = links::id_of(&uri);
            let card = loaded.contacts.iter().find(|c| c.uid == uid).ok_or_else(|| format!("No card is at <{uri}>."))?;
            let name = if card.name.trim().is_empty() { card.org.clone() } else { card.name.clone() };
            let address = card.addresses.first().map(|a| a.value.clone()).unwrap_or_default();
            Ok(Recipient { contact: uri, name, address, ..Recipient::default() })
        }
        Kind::Person => {
            // Their address, as a card's: the first of their places, its country named when it is not the letters' own.
            let person = profile(s).profile(&links::id_of(&uri));
            let country = letter::format::get(s.config.letters.format.as_deref().unwrap_or("fr")).unwrap_or_default().country;
            let address = person.as_ref().and_then(|p| p.places_in_order().first().map(|place| place.text(&country, s.tr.language()))).unwrap_or_default();
            Ok(Recipient { person: uri.clone(), name: world.describe(&uri).title, address, ..Recipient::default() })
        }
        _ => Err(format!("<{uri}> is neither a card nor a person: give a contact (sioul:contact/…), a person (sioul:person/…), or a name and an address.")),
    }
}

/// The recipients given: addresses of cards or persons, or objects with name, attention and address.
fn recipients(s: &Session, args: &Args, loaded: &Loaded, world: &links::World, consent: &sioul_core::consent::Consent) -> Result<Option<Vec<Recipient>>, String> {
    let Some(given) = args.raw("to") else { return Ok(None) };
    let items: Vec<Value> = match given {
        Value::Array(items) => items.clone(),
        Value::Null => return Ok(None),
        other => vec![other.clone()],
    };
    let mut out = Vec::new();
    for item in items {
        match item {
            Value::String(text) if text.trim().starts_with("sioul:") => out.push(recipient_from(s, text.trim(), loaded, world, consent)?),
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
                        let found = recipient_from(s, &uri, loaded, world, consent)?;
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

/// One attachment as an agent gives it: one beside the letter already
/// (`file`), or a file to copy in (`add`), with the options it changes.
#[derive(Debug, Clone, Default, PartialEq)]
struct Wanted {
    file: String,
    add: String,
    pages: Option<String>,
    fit: Option<String>,
    layout: Option<String>,
    turn: Option<u16>,
}

impl Wanted {
    /// Its options over an attachment's.
    fn over(&self, mut a: Attachment) -> Attachment {
        if let Some(pages) = &self.pages {
            a.pages = pages.clone();
        }
        if let Some(fit) = &self.fit {
            a.fit = fit.clone();
        }
        if let Some(layout) = &self.layout {
            a.layout = layout.clone();
        }
        if let Some(turn) = self.turn {
            a.turn = turn;
        }
        a
    }
}

/// The attachments given, when given: each a name, or { file | add, pages, fit, layout, turn }.
fn wanted_attachments(args: &Args) -> Result<Option<Vec<Wanted>>, String> {
    let Some(given) = args.raw("attachments") else { return Ok(None) };
    let items: Vec<Value> = match given {
        Value::Array(items) => items.clone(),
        Value::Null => Vec::new(),
        other => vec![other.clone()],
    };
    let mut out = Vec::new();
    for item in items {
        match item {
            Value::String(text) => out.push(Wanted { file: text.trim().to_string(), ..Wanted::default() }),
            Value::Object(map) => {
                let text = |k: &str| map.get(k).and_then(Value::as_str).map(|t| t.trim().to_string());
                let pages = match map.get("pages") {
                    Some(Value::Number(n)) => Some(n.to_string()),
                    _ => text("pages"),
                };
                let fit = text("fit").map(|f| f.to_lowercase());
                if fit.as_deref().is_some_and(|f| !["", "resize", "keep"].contains(&f)) {
                    return Err("“fit” is resize (pages of another size scaled to the letter's paper) or keep (their own size).".into());
                }
                let layout = text("layout").map(|l| l.to_lowercase());
                if layout.as_deref().is_some_and(|l| !["", "page", "packed"].contains(&l)) {
                    return Err("“layout” is page (one picture per page) or packed (the fewest pages).".into());
                }
                let turn = match map.get("turn") {
                    None | Some(Value::Null) => None,
                    Some(value) => Some(value.as_i64().filter(|t| t % 90 == 0).ok_or("“turn” is 0, 90, 180 or 270, clockwise.")?.rem_euclid(360) as u16),
                };
                let wanted = Wanted {
                    file: text("file").unwrap_or_default(),
                    add: text("add").unwrap_or_default(),
                    pages,
                    fit: fit.map(|f| if f == "keep" { String::new() } else { f }),
                    layout: layout.map(|l| if l == "page" { String::new() } else { l }),
                    turn,
                };
                if wanted.file.is_empty() == wanted.add.is_empty() {
                    return Err("Each attachment names either “file” (one beside the letter already) or “add” (a file to copy in), not both.".into());
                }
                out.push(wanted);
            }
            _ => return Err("“attachments” is a list: each { file } (one beside the letter) or { add } (a path, sioul:paper/…, sioul:letter/…), with pages, fit, layout, turn.".into()),
        }
    }
    Ok(Some(out))
}

/// What becomes of each attachment given: one beside the letter kept, or a file's bytes to copy in.
enum Step {
    Keep(Wanted),
    Add { bytes: Vec<u8>, name: String, from: String, wanted: Wanted },
}

/// The file an agent adds: a paper's or a letter's file by its address
/// (refused when kept from agents), else a whole path on this computer.
fn source_of(places: &sioul_core::storage::Places, consent: &sioul_core::consent::Consent, add: &str) -> Result<(PathBuf, String), String> {
    if add.starts_with("sioul:paper/") {
        let id = links::id_of(add);
        let uri = links::paper_uri(&id);
        if !consent.allows(&uri) {
            return Err(access::kept("That paper"));
        }
        let wallet = sioul_core::papers::Wallet::load_at(places)?;
        let paper = wallet.get(&id).ok_or_else(|| format!("No paper is at <{uri}>: papers gives their addresses."))?;
        if paper.file.trim().is_empty() {
            return Err(format!("The paper at <{uri}> has no file to attach."));
        }
        return Ok((wallet.docs.path_of(&paper.file), uri));
    }
    if add.starts_with("sioul:letter/") {
        let id = links::id_of(add);
        let uri = links::letter_uri(&id);
        let all = Letters::load_at(places)?;
        let letter = all.get(&id).ok_or_else(|| format!("No letter is at <{uri}>: letters gives their addresses."))?;
        if !consent.allows_letter(&letter.id, &letter.project) {
            return Err(access::kept("That letter"));
        }
        return Ok((all.docs.path_of(&letter.file), uri));
    }
    let path = PathBuf::from(add);
    if !path.is_absolute() {
        return Err("“add” is a file's whole path on this computer, or a paper's or a letter's address (sioul:paper/…, sioul:letter/…).".into());
    }
    Ok((path, add.to_string()))
}

/// The attachments given, resolved against a draft's (`current`) before
/// anything changes: each kept or read to be copied in, a picture added
/// without a turn turned upright by Tesseract when it can tell.
fn resolve(places: &sioul_core::storage::Places, consent: &sioul_core::consent::Consent, current: &[Attachment], wanted: Vec<Wanted>) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    for mut w in wanted {
        if w.add.is_empty() && current.iter().any(|a| a.file == w.file) {
            steps.push(Step::Keep(w));
            continue;
        }
        if w.add.is_empty() {
            // A name alone that is no attachment of this letter: a file to copy in when it is a path or an address.
            if !(w.file.starts_with("sioul:") || Path::new(&w.file).is_absolute()) {
                return Err(format!("This letter has no attachment “{}”: render_letter lists them; give add to attach a file.", crate::one_line(&w.file)));
            }
            w.add = std::mem::take(&mut w.file);
        }
        let (path, from) = source_of(places, consent, &w.add)?;
        let bytes = crate::files::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if attach::Kind::of(&bytes) == attach::Kind::Unknown {
            return Err(format!("{}: only a PDF or a picture (JPEG, PNG, WebP, GIF) is attached to a letter.", path.display()));
        }
        if w.turn.is_none() && attach::Kind::of(&bytes).is_picture() {
            w.turn = sioul_sync::ocr::upright(&path).map(|rotate| attach::turn_from_osd(rotate, &bytes));
        }
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        steps.push(Step::Add { bytes, name, from, wanted: w });
    }
    Ok(steps)
}

/// The steps applied to a draft's header (its source at `md`): the list
/// made again in the order given, those kept with their options changed and
/// the files added copied in; then the attachments not given taken off the
/// list (their enclosure lines when no other gives them). The copies made,
/// for Undo, and those no longer listed, still beside the letter: they go
/// once the letter is written (`agentwrites::set_aside`).
fn apply(md: &Path, h: &mut Header, steps: Vec<Step>) -> Result<(Vec<PathBuf>, Vec<PathBuf>), String> {
    let before = h.attachments.clone();
    let mut list: Vec<Attachment> = Vec::new();
    let mut made = Vec::new();
    for step in steps {
        match step {
            Step::Keep(w) => {
                if let Some(a) = before.iter().find(|a| a.file == w.file) {
                    list.push(w.over(a.clone()));
                }
            }
            Step::Add { bytes, name, from, wanted } => {
                let file = written::attach(md, h, &bytes, &name, wanted.over(Attachment { from, ..Attachment::default() }))?;
                made.push(written::Beside::source(md).path(&file));
                list.extend(h.attachments.pop());
            }
        }
    }
    let gone: Vec<Attachment> = before.into_iter().filter(|a| !list.iter().any(|kept| kept.file == a.file)).collect();
    h.attachments = list;
    h.attachments.extend(gone.iter().cloned());
    for a in &gone {
        written::unlist(h, &a.file)?;
    }
    let beside = written::Beside::source(md);
    Ok((made, gone.iter().filter(|a| attach::plain_name(&a.file)).map(|a| beside.path(&a.file)).collect()))
}

/// The attachments as rendered, as data: each with its line in the person's words.
/// A paper or a letter kept from agents since is not named, a file is said by its name alone
/// (`filed::attached_from`).
fn attachments_of(s: &Session, rendered: &letter::Rendered) -> Value {
    let named = rendered.attachments.iter().any(|l| !l.from.is_empty());
    let consent = named.then(|| access::of(s, &Loaded::read(&s.config)));
    json!(
        rendered
            .attachments
            .iter()
            .map(|l| {
                let mut v = serde_json::to_value(l).unwrap_or(Value::Null);
                v["said"] = json!(l.say(&s.tr, &rendered.paper));
                if let Some(consent) = &consent {
                    v["from"] = json!(super::filed::attached_from(&l.from, consent));
                }
                v
            })
            .collect::<Vec<_>>()
    )
}

/// The attachments said in an answer's text, one line each.
fn attachments_said(s: &Session, rendered: &letter::Rendered) -> String {
    rendered.attachments.iter().map(|l| format!("\n- Attached: {} ({})", crate::one_line(&l.file), l.say(&s.tr, &rendered.paper))).collect()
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
        if !consent.allows_letter(&first.id, &first.project) {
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
    if let Some(to) = recipients(s, args, &loaded, &world, &consent)? {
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
    let phrase = super::kit::asked(s, args, &consent)?;
    let mut inserts = sioul_core::phrases::Inserts::own(&s.config, "");
    inserts.to_name = h.to.first().map(|to| if to.attention.trim().is_empty() { to.name.clone() } else { to.attention.clone() }).unwrap_or_default();
    let project_uri = (!project.is_empty()).then(|| links::project_uri(&project));
    let inserts = inserts.about(ties.iter().chain(&project_uri), &loaded, sioul_core::zone::now().date(), &s.tr);
    let (body, missing) = super::kit::with(&args.body("body")?, phrase.as_deref(), &inserts);
    let mut steps = match wanted_attachments(args)? {
        Some(wanted) => resolve(&places, &consent, &[], wanted)?,
        None => Vec::new(),
    };
    let manifest = Letters::folder(&places.records).join(sioul_core::letters::MANIFEST);
    let mut was = Vec::new();
    let me = profile(s);
    let ctx = context(s, &me);
    let mut made: Vec<PathBuf> = Vec::new();
    if let Some((name, bytes)) = super::kit::sheet(s, args, &consent, "", &ctx)? {
        steps.push(Step::Add { bytes, name, from: String::new(), wanted: Wanted::default() });
    }
    let (letter, rendered) = Letters::try_change_at(&places, |all| {
        was.push(before(&manifest));
        let (mut letter, mut rendered) = written::create(all, h.clone(), &body, &folder, &ctx)?;
        if !steps.is_empty() {
            let md = all.docs.path_of(&letter.markdown);
            let (mut with, body) = written::read(all, &letter)?;
            (made, _) = apply(&md, &mut with, steps)?;
            (letter, rendered) = written::save(all, &letter.id, &with, &body, &ctx)?;
        }
        letter.project = project.clone();
        all.put(letter.clone());
        Ok((letter, rendered))
    })?;
    let uri = links::letter_uri(&letter.id);
    ties.retain(|t| *t != uri);
    let to = if letter.reading.sender.is_empty() { "?".to_string() } else { letter.reading.sender.clone() };
    let md = places.letters.path_of(&letter.markdown);
    was.push((md, None));
    let mut undo = undo_of(was);
    // Its PDF and the attachments' copies, made by this draft: Undo removes them with its source.
    undo.push(FileChange::rendered(&places.letters.path_of(&letter.file)));
    undo.extend(made.iter().map(|p| FileChange::made(p)));
    say_in_window(s.say("agent-letter-drafted", &[("to", to.clone())]), undo);
    // Written and said by now: a tie that fails is said, never the letter as if it were not made.
    for tie in &ties {
        write::tie(s, &loaded, tie, &uri).map_err(|e| format!("The draft letter is written: <{uri}>. It was not tied to <{tie}>: {e}"))?;
    }
    let (said, remarks) = remarks_of(s, &rendered.remarks);
    let mut text = format!("Draft letter to {} written: <{uri}>. Its source: {}; its PDF: {} ({} page{}). Nothing was sent: the person prints or sends it.", crate::one_line(&to), super::filed::letter_file(&letter.markdown), super::filed::letter_file(&letter.file), rendered.pages, if rendered.pages == 1 { "" } else { "s" });
    text.push_str(&attachments_said(s, &rendered));
    for line in &said {
        text.push_str(&format!("\n- {line}"));
    }
    let mut data = json!({ "letter": uri, "state": letter.state.id(), "source": super::filed::letter_file(&letter.markdown), "pdf": super::filed::letter_file(&letter.file), "pages": rendered.pages, "remarks": remarks, "address": rendered.address, "tied": ties, "project": letter.project, "paper": rendered.paper, "attachments": attachments_of(s, &rendered) });
    super::kit::say(s, &missing, &mut text, &mut data);
    Ok(Answer { text, data })
}

/// The letter of an address, refused when kept from agents.
fn reachable(s: &Session, id: &str, uri: &str) -> Result<(sioul_core::storage::Places, sioul_core::letters::Letter), String> {
    let places = s.config.places().ok_or_else(|| s.tr.text("error-no-store", None))?;
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let all = Letters::load_at(&places)?;
    let letter = all.get(id).cloned().ok_or_else(|| format!("No letter is at <{uri}>: letters gives their addresses."))?;
    if !consent.allows_letter(&letter.id, &letter.project) {
        return Err(access::kept("This letter"));
    }
    Ok((places, letter))
}

/// The letter isn't as it was read.
const MEANWHILE: &str = "This letter was changed meanwhile: nothing was written. Read it again with get_letter, then change it.";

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
    let read = (h.clone(), body.clone());
    if let Some(to) = recipients(s, args, &loaded, &world, &consent)? {
        h.to = to;
    }
    header_fields(args, &mut h)?;
    // Signed by the person for the words it had: an agent's change takes the picture off.
    let unsigned = std::mem::take(&mut h.signature_picture);
    if args.has("body") {
        body = args.body("body")?;
    }
    let steps = match wanted_attachments(args)? {
        Some(wanted) => Some(resolve(&places, &consent, &h.attachments, wanted)?),
        None => None,
    };
    let manifest = Letters::folder(&places.records).join(sioul_core::letters::MANIFEST);
    let md = places.letters.path_of(&letter.markdown);
    let mut was = Vec::new();
    let me = profile(s);
    let ctx = context(s, &me);
    let (mut made, mut gone): (Vec<PathBuf>, Vec<PathBuf>) = (Vec::new(), Vec::new());
    let (letter, rendered) = Letters::try_change_at(&places, |all| {
        // Changed by the person since it was read: their words are never written over.
        let now = all.get(&id).filter(|l| l.markdown == letter.markdown).ok_or(MEANWHILE)?;
        if now.state == State::Draft && written::read(all, now)? != read {
            return Err(MEANWHILE.to_string());
        }
        was = vec![before(&manifest), before(&md)];
        // Not written whole, the draft is as it was: no Undo is offered for it.
        all.done.keep(&md)?;
        all.done.keep(&all.docs.path_of(&now.file))?;
        if let Some(steps) = steps {
            (made, gone) = apply(&md, &mut h, steps)?;
        }
        written::save(all, &id, &h, &body, &ctx)
    })?;
    let to = if letter.reading.sender.is_empty() { "?".to_string() } else { letter.reading.sender.clone() };
    let mut undo = undo_of(was);
    undo.extend(made.iter().map(|p| FileChange::made(p)));
    // Each copy taken off, kept for Undo; one that can't be stays beside the letter, where nothing lists it.
    undo.extend(gone.iter().filter_map(|p| sioul_core::agentwrites::set_aside(p).ok()));
    say_in_window(s.say("agent-letter-redrafted", &[("to", to.clone())]), undo);
    let (said, remarks) = remarks_of(s, &rendered.remarks);
    let mut text = format!("Draft letter to {} changed and rendered again: <{uri}>, {} page{}.", crate::one_line(&to), rendered.pages, if rendered.pages == 1 { "" } else { "s" });
    if unsigned {
        text.push_str(" The signature's picture was taken off, since the letter changed: the person puts it back.");
    }
    text.push_str(&attachments_said(s, &rendered));
    for line in &said {
        text.push_str(&format!("\n- {line}"));
    }
    Ok(Answer { text, data: json!({ "letter": uri, "source": super::filed::letter_file(&letter.markdown), "pdf": super::filed::letter_file(&letter.file), "pages": rendered.pages, "remarks": remarks, "address": rendered.address, "paper": rendered.paper, "attachments": attachments_of(s, &rendered) }) })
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
    let pdf = super::filed::letter_file(&letter.file);
    let mut text = if frozen {
        format!("This letter was sent: its PDF stays as it left, nothing was rendered. {pdf}")
    } else {
        format!("Rendered: {pdf} ({} page{}).", rendered.pages, if rendered.pages == 1 { "" } else { "s" })
    };
    text.push_str(&attachments_said(s, &rendered));
    for line in &said {
        text.push_str(&format!("\n- {line}"));
    }
    let mut data = json!({ "letter": uri, "pdf": pdf, "pages": rendered.pages, "frozen": frozen, "remarks": remarks, "paper": rendered.paper, "attachments": attachments_of(s, &rendered) });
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
        r = recipient_from(s, &uri, &loaded, &world, &consent)?;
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
