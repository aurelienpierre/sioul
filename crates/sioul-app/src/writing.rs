// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The letters' editor (LetterEditor.qml, docs/letters.md, "The editor in
//! the window"): a written letter's header as a form and its body as text,
//! or the whole source as text; the page rendered in memory shortly after
//! the typing stops, into the cache, never into the letters' folder; the
//! draft saved (its source and its PDF) when the editor leaves it or
//! exports it; "Mark as sent" and "Back to draft". Every render goes through
//! `sioul_core::letter::render`, the one the agents and the command line use.
//!
//! Attachments (docs/letters.md, "Attachments"): a file chosen is looked at
//! first (its pages, their sizes against the letter's paper, whether it is a
//! picture), then copied beside the draft's source with the person's
//! answers, a picture turned upright by Tesseract when this computer can
//! tell; taken off, its copy goes. The editor's source is the one changed
//! and returned: the editor saves it.

use crate::backend::{json, load_config, tr};
use serde_json::{Value, json};
use sioul_core::letter::attach::{self, Attachment, Kind};
use sioul_core::letter::{self, Context, Header, Recipient, own, written};
use sioul_core::letters::Letters;
use std::path::PathBuf;

/// The previews kept in the cache: the newest few, the PDF viewer reading one while the next is made.
const PREVIEWS_KEPT: usize = 4;

/// The render's context: today, and the Letters page's defaults. No profile
/// until the persons' records carry places (branch my-profile): the sender
/// is what the letter writes.
pub(crate) fn context(profile: &dyn letter::Profile) -> Context<'_> {
    written::context(&load_config(), profile)
}

/// A header's fields as the form shows them: its recipients, the first in the form (`to_at`), the sender written out.
pub(crate) fn fields_of(h: &Header) -> Value {
    let to = h.to.first().cloned().unwrap_or_default();
    json!({
        "id": h.id, "format": h.format, "envelope": h.envelope, "language": h.language,
        "from_name": h.from.name, "from_address": h.from.address, "from_person": h.from.person, "from_place": h.from.place,
        "to_name": to.name, "to_attention": to.attention, "to_address": to.address, "to_contact": to.contact, "to_person": to.person,
        "to_at": 0, "to": h.to.iter().map(|r| json!({ "name": r.name, "attention": r.attention, "address": r.address, "contact": r.contact, "person": r.person, "place": r.place })).collect::<Vec<_>>(),
        "place": h.place, "date": h.date, "our_ref": h.our_ref, "your_ref": h.your_ref, "answers": h.answers, "subject": h.subject,
        "opening": h.opening, "closing": h.closing, "signature": h.signature, "signature_picture": h.signature_picture,
        "registered": h.registered.is_some(), "enclosures": h.enclosures.join("\n"), "cc": h.cc.join("\n"), "ps": h.ps,
        "font_size": h.font_size.unwrap_or(0.0), "paper": h.paper,
        "attachments": h.attachments.iter().map(|a| json!({ "file": a.file, "from": a.from, "pages": a.pages, "fit": a.fit, "layout": a.layout, "turn": a.turn })).collect::<Vec<_>>(),
    })
}

/// The form's fields over a header: what the form shows replaced, the rest kept as it was.
pub(crate) fn header_with(mut h: Header, fields: &Value) -> Header {
    let text = |k: &str| fields.get(k).and_then(Value::as_str).map(str::to_string);
    let lines = |k: &str| text(k).map(|t| t.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect::<Vec<_>>());
    for (key, field) in [("format", &mut h.format), ("envelope", &mut h.envelope), ("place", &mut h.place), ("date", &mut h.date), ("our_ref", &mut h.our_ref), ("your_ref", &mut h.your_ref), ("answers", &mut h.answers), ("subject", &mut h.subject), ("opening", &mut h.opening), ("closing", &mut h.closing), ("signature", &mut h.signature), ("ps", &mut h.ps), ("paper", &mut h.paper)] {
        if let Some(value) = text(key) {
            *field = value.trim().to_string();
        }
    }
    for (key, field) in [("from_name", &mut h.from.name), ("from_address", &mut h.from.address)] {
        if let Some(value) = text(key) {
            *field = value.trim().to_string();
        }
    }
    if h.from.person.is_empty() {
        h.from.person = "me".into();
        h.from.place = "home".into();
    }
    // Its recipients, then what the form shows of the one it shows, by its place among them.
    if let Some(list) = fields.get("to").and_then(Value::as_array) {
        let of = |r: &Value, k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default().trim().to_string();
        h.to = list.iter().map(|r| Recipient { name: of(r, "name"), attention: of(r, "attention"), address: of(r, "address"), contact: of(r, "contact"), person: of(r, "person"), place: of(r, "place") }).collect();
    }
    if ["to_name", "to_attention", "to_address", "to_contact"].iter().any(|k| fields.get(*k).is_some()) {
        let at = fields.get("to_at").and_then(Value::as_u64).map_or(0, |at| (at as usize).min(h.to.len()));
        if at == h.to.len() {
            h.to.push(Recipient::default());
        }
        let to = &mut h.to[at];
        for (key, field) in [("to_name", &mut to.name), ("to_attention", &mut to.attention), ("to_address", &mut to.address), ("to_contact", &mut to.contact)] {
            if let Some(value) = text(key) {
                *field = value.trim().to_string();
            }
        }
    }
    h.to.retain(|r| *r != Recipient::default());
    if let Some(enclosures) = lines("enclosures") {
        h.enclosures = enclosures;
    }
    if let Some(cc) = lines("cc") {
        h.cc = cc;
    }
    if let Some(on) = fields.get("registered").and_then(Value::as_bool) {
        h.registered = if on { Some(h.registered.clone().unwrap_or_default()) } else { None };
    }
    if let Some(on) = fields.get("signature_picture").and_then(Value::as_bool) {
        h.signature_picture = on;
    }
    if let Some(size) = fields.get("font_size").and_then(Value::as_f64) {
        h.font_size = (size >= 8.0).then_some((size as f32).min(12.0));
    }
    if let Some(list) = fields.get("attachments").and_then(Value::as_array) {
        h.attachments = list
            .iter()
            .filter_map(|a| {
                let text = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string();
                let turn = a.get("turn").and_then(Value::as_i64).unwrap_or(0).rem_euclid(360) as u16 / 90 * 90;
                let file = text("file");
                (!file.is_empty()).then(|| Attachment { file, from: text("from"), pages: text("pages"), fit: text("fit"), layout: text("layout"), turn })
            })
            .collect();
    }
    h
}

/// A source's form: `{fields, body, error, line}`; a header that does not
/// read gives its line and why, the text left as it is.
pub(crate) fn fields(source: &str) -> String {
    match letter::header::parse(source) {
        Ok(Some((h, body))) => json(&json!({ "fields": fields_of(&h), "body": body, "error": "", "line": 0 })),
        Ok(None) => json(&json!({ "fields": fields_of(&Header::default()), "body": source, "error": tr().text("letter-editor-not-a-letter", None), "line": 1 })),
        Err(e) => json(&json!({ "fields": Value::Null, "body": "", "error": e.message, "line": e.line })),
    }
}

/// The source the form and the body make, over the source as it was (its
/// other keys kept): a new letter's when `before` is empty.
pub(crate) fn compose(before: &str, form: &str, body: &str) -> String {
    let base = letter::header::parse(before).ok().flatten().map(|(h, _)| h).unwrap_or_default();
    let fields: Value = serde_json::from_str(form).unwrap_or(Value::Null);
    letter::header::write(&header_with(base, &fields), body)
}

/// The source of the written letter `id`, when the list has it.
fn source_path(id: &str) -> Result<PathBuf, String> {
    let places = load_config().places().ok_or_else(|| tr().text("papers-no-store", None))?;
    let all = Letters::load_at(&places)?;
    let letter = all.get(id).cloned().ok_or_else(|| tr().text("letter-editor-gone", None))?;
    written::source_path(&all, &letter).ok_or_else(|| tr().text("letter-editor-not-a-letter", None))
}

/// A letter's attachments as the editor shows them: each as read, with its line in the person's words.
fn attachments_shown(rendered: &letter::Rendered) -> Value {
    json!(
        rendered
            .attachments
            .iter()
            .map(|l| {
                let mut v = serde_json::to_value(l).unwrap_or(Value::Null);
                v["said"] = json!(l.say(tr(), &rendered.paper));
                v
            })
            .collect::<Vec<_>>()
    )
}

/// The page of a source, rendered into the cache: `{pdf, pages, remarks,
/// attachments, paper, error}`, the attachments read beside the letter `id`
/// (none for a letter not saved yet). Each preview its own file, named by
/// what it holds, so that the viewer reads it anew; the older ones beyond a
/// few removed.
pub(crate) fn preview(id: &str, source: &str) -> String {
    let profile = sioul_core::persons::here();
    let beside = if id.is_empty() { None } else { source_path(id).ok().map(|md| written::Beside::source(&md)) };
    let mut ctx = context(&profile);
    if let Some(beside) = &beside {
        ctx.attached = beside;
    }
    let rendered = match letter::render(source, &ctx) {
        Ok(r) => r,
        Err(e) => return json(&json!({ "pdf": "", "pages": 0, "remarks": [], "error": e.to_string() })),
    };
    let folder = sioul_core::config::cache_dir().join("letter-preview");
    if crate::files::create_dir_all(&folder).is_err() {
        return json(&json!({ "pdf": "", "pages": 0, "remarks": [], "error": folder.display().to_string() }));
    }
    let digest = rendered.pdf.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
    let path = folder.join(format!("{digest:016x}.pdf"));
    if let Err(e) = crate::files::write(&path, &rendered.pdf) {
        return json(&json!({ "pdf": "", "pages": 0, "remarks": [], "error": e.to_string() }));
    }
    prune(&folder, &path);
    json(&json!({ "pdf": path.display().to_string(), "pages": rendered.pages, "remarks": rendered.remarks.iter().map(|r| r.say(tr())).collect::<Vec<_>>(), "attachments": attachments_shown(&rendered), "paper": rendered.paper, "error": "" }))
}

/// One file's bytes, for a look before it is attached.
struct One(Vec<u8>);

impl attach::Attached for One {
    fn bytes(&self, _: &str) -> Option<Vec<u8>> {
        Some(self.0.clone())
    }
}

/// The paper a source prints on ("a4", "letter"), and its size in millimetres.
fn paper_of(h: &Header) -> (String, (f32, f32)) {
    let profile = sioul_core::persons::here();
    let paper = letter::paper_of(h, &context(&profile));
    let size = letter::Format::paper_size(&paper);
    (paper, size)
}

/// A file about to be attached to a letter (`source`), or one beside it
/// already (`url` `"attached:<name>"`, beside the letter `id`), looked at
/// with its pages `pages` kept: `{name, kind ("pdf", "picture", "tiff",
/// "unknown"), pages_in_file, sizes, kept, differ, annotations, paper,
/// other (the paper the letter could take instead, when every page that
/// differs is A4 or US Letter), size_line, resize, change, error}`, the
/// lines in the person's words. Nothing is copied.
pub(crate) fn look(id: &str, source: &str, url: &str, pages: &str) -> String {
    let result = (|| {
        let (h, _) = match letter::header::parse(source) {
            Ok(Some(found)) => found,
            _ => (Header::default(), String::new()),
        };
        let (name, bytes) = match url.strip_prefix("attached:") {
            Some(file) => {
                let md = source_path(id)?;
                let path = written::Beside::source(&md).path(file);
                (file.to_string(), crate::files::read(&path).map_err(|e| format!("{}: {e}", path.display()))?)
            }
            None => {
                let chosen = crate::chosen::take(url)?;
                let name = chosen.path().file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                (name, crate::files::read(chosen.path()).map_err(|e| format!("{}: {e}", chosen.path().display()))?)
            }
        };
        let kind = Kind::of(&bytes);
        let (paper, size) = paper_of(&h);
        let kind_id = match kind {
            Kind::Pdf => "pdf",
            Kind::Tiff => "tiff",
            Kind::Unknown => "unknown",
            _ => "picture",
        };
        let mut out = json!({ "name": name, "kind": kind_id, "paper": paper, "pages_in_file": 0, "sizes": [], "kept": [], "differ": [], "annotations": false, "other": "", "size_line": "", "resize": "", "change": "", "error": "" });
        if kind != Kind::Pdf {
            return Ok(out);
        }
        let plan = attach::plan(&[Attachment { file: "looked-at".into(), pages: pages.trim().to_string(), ..Attachment::default() }], size, &One(bytes));
        let Some(listed) = plan.listed.first() else { return Ok(out) };
        if listed.kind != "pdf" {
            out["kind"] = json!("unknown");
            return Ok(out);
        }
        out["pages_in_file"] = json!(listed.pages_in_file);
        out["sizes"] = json!(listed.sizes);
        out["kept"] = json!(listed.kept);
        out["differ"] = json!(listed.differ);
        out["annotations"] = json!(listed.annotations);
        if let Some(first) = listed.differ.first() {
            let theirs = listed.sizes.get(first - 1).cloned().unwrap_or_default();
            let all_alike = listed.differ.iter().all(|p| listed.sizes.get(p - 1) == Some(&theirs));
            let other = if all_alike && ["a4", "letter"].contains(&theirs.as_str()) && theirs != paper { theirs.clone() } else { String::new() };
            let mut args = sioul_core::i18n::args();
            args.set("count", listed.differ.len() as i64);
            args.set("pages", attach::pages_words(&listed.differ));
            args.set("size", attach::paper_words(&theirs, tr()));
            args.set("paper", attach::paper_words(&paper, tr()));
            out["size_line"] = json!(tr().text("letter-attach-size", Some(&args)));
            let mut a = sioul_core::i18n::args();
            a.set("paper", attach::paper_words(&paper, tr()));
            out["resize"] = json!(tr().text("letter-attach-resize", Some(&a)));
            if !other.is_empty() {
                let mut a = sioul_core::i18n::args();
                a.set("paper", attach::paper_words(&other, tr()));
                out["change"] = json!(tr().text("letter-attach-change-paper", Some(&a)));
            }
            out["other"] = json!(other);
        }
        Ok::<Value, String>(out)
    })();
    json(&result.unwrap_or_else(|e| json!({ "name": "", "kind": "unknown", "error": e })))
}

/// A source's header and body, or why it does not read.
fn parsed(source: &str) -> Result<(Header, String), String> {
    match letter::header::parse(source) {
        Ok(Some(found)) => Ok(found),
        Ok(None) => Err(tr().text("letter-editor-not-a-letter", None)),
        Err(e) => Err(format!("{e}")),
    }
}

/// A file chosen (`url`) attached to the draft `id` whose source the editor
/// holds (`source`): copied beside it with `options` ({pages, fit, layout,
/// turn}), a picture without a turn turned upright by Tesseract when this
/// computer can tell. Returns `{source, file, error}`: the editor's source
/// with the attachment listed, which the editor saves.
pub(crate) fn attach(id: &str, source: &str, url: &str, options: &str) -> String {
    let result = (|| {
        let md = source_path(id)?;
        let (mut h, body) = parsed(source)?;
        let chosen = crate::chosen::take(url)?;
        let bytes = crate::files::read(chosen.path()).map_err(|e| format!("{}: {e}", chosen.path().display()))?;
        let name = chosen.path().file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let given: Value = serde_json::from_str(options).unwrap_or(Value::Null);
        let text = |k: &str| given.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string();
        // Where it came from: its path on this device; a phone's document by its name alone.
        let from = if url.starts_with("file:") || url.starts_with('/') { chosen.path().display().to_string() } else { name.clone() };
        let mut options = Attachment { from, pages: text("pages"), fit: text("fit"), layout: text("layout"), ..Attachment::default() };
        match given.get("turn").and_then(Value::as_i64) {
            Some(turn) => options.turn = turn.rem_euclid(360) as u16 / 90 * 90,
            None if Kind::of(&bytes).is_picture() => options.turn = sioul_sync::ocr::upright(chosen.path()).map(|rotate| attach::turn_from_osd(rotate, &bytes)).unwrap_or(0),
            None => {}
        }
        let file = written::attach(&md, &mut h, &bytes, &name, options)?;
        Ok::<Value, String>(json!({ "source": letter::header::write(&h, &body), "file": file, "error": "" }))
    })();
    json(&result.unwrap_or_else(|e| json!({ "source": source, "file": "", "error": e })))
}

/// An attachment taken off the draft `id` whose source the editor holds:
/// its copy removed, its enclosure line too. Returns `{source, error}`.
pub(crate) fn detach(id: &str, source: &str, file: &str) -> String {
    let result = (|| {
        let md = source_path(id)?;
        let (mut h, body) = parsed(source)?;
        written::detach(&md, &mut h, file)?;
        Ok::<Value, String>(json!({ "source": letter::header::write(&h, &body), "error": "" }))
    })();
    json(&result.unwrap_or_else(|e| json!({ "source": source, "error": e })))
}

/// "Write again from this one": the attachments of the letter `from`
/// copied beside the new draft `id` whose source the editor holds, listed
/// in it. Returns `{source, error}`.
pub(crate) fn copy_attachments(from: &str, id: &str, source: &str) -> String {
    let result = (|| {
        let from_md = source_path(from)?;
        let to_md = source_path(id)?;
        let (from_h, _) = parsed(&crate::files::read_to_string(&from_md).map_err(|e| format!("{}: {e}", from_md.display()))?)?;
        let (mut h, body) = parsed(source)?;
        h.attachments.clear();
        written::copy_attachments(&from_md, &to_md, &mut h, &from_h.attachments)?;
        Ok::<Value, String>(json!({ "source": letter::header::write(&h, &body), "error": "" }))
    })();
    json(&result.unwrap_or_else(|e| json!({ "source": source, "error": e })))
}

/// The previews beyond the newest few removed, `keep` never.
fn prune(folder: &std::path::Path, keep: &std::path::Path) {
    let Ok(entries) = crate::files::read_dir(folder) else { return };
    let mut all: Vec<(std::time::SystemTime, PathBuf)> = entries.filter_map(Result::ok).filter_map(|e| Some((crate::files::metadata(e.path()).ok()?.modified().ok()?, e.path()))).collect();
    all.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, path) in all.into_iter().skip(PREVIEWS_KEPT) {
        if path != keep {
            let _ = crate::files::remove_file(&path);
        }
    }
}

/// A letter as the editor opens it: `{id, source, stamp, state, pdf, folder, written, error}`,
/// `stamp` the source's fingerprint, given back to `save`. A source that can't be read is an error,
/// never an empty letter.
pub(crate) fn open(id: &str) -> String {
    let result = (|| {
        let places = load_config().places().ok_or_else(|| tr().text("papers-no-store", None))?;
        let all = Letters::load_at(&places)?;
        let letter = all.get(id).cloned().ok_or_else(|| tr().text("letter-editor-gone", None))?;
        let source = match written::source_path(&all, &letter) {
            Some(path) => crate::files::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?,
            None => String::new(),
        };
        let pdf = all.docs.path_of(&letter.file);
        Ok::<Value, String>(json!({ "id": letter.id, "stamp": written::stamp(&letter.id, &source), "source": source, "state": letter.state.id(), "pdf": pdf.display().to_string(), "folder": pdf.parent().map(|p| p.display().to_string()).unwrap_or_default(), "written": !letter.markdown.is_empty(), "error": "" }))
    })();
    json(&result.unwrap_or_else(|e| json!({ "id": id, "error": e })))
}

/// A draft saved: its source written and its PDF rendered beside it
/// (`written::save`); a new one (`id` empty) made under draft/ in `folder`.
/// `stamp` is the fingerprint of the source the editor read: another writer's change since is never
/// written over, this text goes beside it as a new draft (`written::save_read`), said by `kept`.
/// Returns `{id, pdf, stamp, kept, error, unread}`, `unread` when it is the header, typed as text, that does not read.
pub(crate) fn save(id: &str, source: &str, folder: &str, stamp: &str) -> String {
    /// The letters whose tie could not be written, tried again at their next save.
    static UNTIED: std::sync::Mutex<std::collections::BTreeSet<String>> = std::sync::Mutex::new(std::collections::BTreeSet::new());
    let result = (|| {
        let (h, body) = match letter::header::parse(source) {
            Ok(Some(found)) => found,
            Ok(None) => return Err(tr().text("letter-editor-not-a-letter", None)),
            Err(e) => return Err(format!("{e}")),
        };
        let places = load_config().places().ok_or_else(|| tr().text("papers-no-store", None))?;
        let profile = sioul_core::persons::here();
        let ctx = context(&profile);
        let mut made = None;
        let saved = Letters::try_change_at(&places, |all| {
            if !id.is_empty() {
                return written::save_read(all, id, &h, &body, stamp, &ctx, &mut made);
            }
            let (letter, _) = written::create(all, h.clone(), &body, folder, &ctx)?;
            made = Some(letter.clone());
            Ok(written::SavedRead { letter, kept_beside: false, answered: None })
        })
        .inspect_err(|_| {
            if let Some(made) = &made {
                written::unmake(&places, made);
            }
        })?;
        let letter = &saved.letter;
        // Tied to the letter or the message it answers (a letter's card then says it is answered) when
        // its header begins to say so: a tie the person took off since stays off.
        let mut untied = UNTIED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let begins = saved.answered.as_deref() != Some(h.answers.trim()) || untied.contains(&letter.id);
        if let Some(answered) = answered(&h.answers).filter(|_| begins) {
            let edge = sioul_core::links::Edge { from: answered, to: sioul_core::links::letter_uri(&letter.id), how: "link".into() };
            match sioul_core::links::LocalLinks::add_all(&sioul_core::links::LocalLinks::default_path(), &[edge]) {
                Ok(_) => untied.remove(&letter.id),
                Err(_) => untied.insert(letter.id.clone()),
            };
        }
        let kept = if saved.kept_beside { tr().text("letter-editor-kept-beside", None) } else { String::new() };
        Ok(json!({ "id": letter.id, "pdf": places.letters.path_of(&letter.file).display().to_string(), "stamp": written::stamp(&letter.id, source), "kept": kept, "error": "" }))
    })();
    let unread = result.is_err() && !matches!(letter::header::parse(source), Ok(Some(_)));
    json(&result.unwrap_or_else(|e| {
        // Its source written and the rest not: what is there is this text, no other writer's.
        let mine = written::stamp(id, source);
        let there = source_path(id).ok().and_then(|md| crate::files::read_to_string(md).ok()).map(|text| written::stamp(id, &text));
        json!({ "id": id, "pdf": "", "stamp": if there.as_ref() == Some(&mine) { mine.as_str() } else { stamp }, "error": e, "unread": unread })
    }))
}

/// A draft's files named after its recipient (`written::name_after`): its PDF then, "" when that could not be.
pub(crate) fn name_after(id: &str) -> String {
    let named = || {
        let places = load_config().places()?;
        let profile = sioul_core::persons::here();
        let ctx = context(&profile);
        let (letter, _) = Letters::try_change_at(&places, |all| written::name_after(all, id, &ctx)).ok()?;
        Some(places.letters.path_of(&letter.file).display().to_string())
    };
    named().unwrap_or_default()
}

/// The address of what a letter answers (its header's `answers`): a letter
/// ("Reply by letter") or a message (Add… ▸ "A letter to the sender").
fn answered(answers: &str) -> Option<String> {
    use sioul_core::links::{self, Kind};
    match links::kind_of(answers) {
        Kind::Letter => Some(links::letter_uri(&links::id_of(answers))),
        Kind::Mail => Some(answers.trim().to_string()),
        _ => None,
    }
}

/// "Mark as sent": the day (ISO), how it went and its tracking number;
/// written out, rendered one last time, filed under sent/. What went wrong, else "".
pub(crate) fn mark_sent(id: &str, day: &str, how: &str, tracking: &str) -> String {
    let result = (|| {
        let day: jiff::civil::Date = day.trim().parse().map_err(|_| tr().text("letter-editor-bad-day", None))?;
        let places = load_config().places().ok_or_else(|| tr().text("papers-no-store", None))?;
        let profile = sioul_core::persons::here();
        let ctx = context(&profile);
        Letters::try_change_at(&places, |all| written::mark_sent(all, id, &ctx, day, how, tracking))?;
        Ok::<(), String>(())
    })();
    result.err().unwrap_or_default()
}

/// "Back to draft": its signature removed, filed under draft/ again. What went wrong, else "".
pub(crate) fn back_to_draft(id: &str) -> String {
    let result = (|| {
        let places = load_config().places().ok_or_else(|| tr().text("papers-no-store", None))?;
        Letters::try_change_at(&places, |all| written::back_to_draft(all, id))?;
        Ok::<(), String>(())
    })();
    result.err().unwrap_or_default()
}

/// The cards matching `query`, each with its first postal address, for the
/// form's recipient: `[{label, name, address, contact}]`, ten at most.
pub(crate) fn recipients(query: &str) -> String {
    if query.trim().chars().count() < 2 {
        return "[]".into();
    }
    let all = sioul_core::contacts::all();
    let found: Vec<Value> = sioul_core::contacts::search(&all, query)
        .into_iter()
        .filter(|c| c.addresses.iter().any(|a| !a.value.trim().is_empty()))
        .take(10)
        .map(|c| {
            let name = if c.name.trim().is_empty() { c.org.clone() } else { c.name.clone() };
            let address = c.addresses.iter().find(|a| !a.value.trim().is_empty()).map(|a| a.value.clone()).unwrap_or_default();
            let first = address.lines().next().unwrap_or("").to_string();
            json!({ "label": format!("{name} · {first}"), "name": name, "address": address, "contact": sioul_core::links::contact_uri(&c.uid) })
        })
        .collect();
    json(&found)
}

/// The usual greetings and closings of a format in its language, for the form: `{openings, closings, envelopes}`.
pub(crate) fn usual(format: &str) -> String {
    let settings = load_config().letters;
    let wanted = if format.is_empty() { settings.format.unwrap_or_else(|| "fr".into()) } else { format.to_string() };
    let format = own::with_own(letter::format::get(&wanted).or_else(|| letter::format::get("fr")).unwrap_or_default(), &settings.envelopes);
    let words = format.words(&format.language);
    json(&json!({ "openings": words.openings, "closings": words.closings, "envelopes": format.envelopes.iter().map(|e| json!({ "id": e.id, "name": e.name })).collect::<Vec<_>>() }))
}

/// Letters ▸ ⚙ ▸ Your own envelopes (EnvelopesSettings.qml): `verb` "read", "keep" {id, envelope}, "remove" {id},
/// "sheet" {paper, folded} (the test sheet, made to be opened). `{list: [{id, name, …}], file, problem}`, and whether a
/// setting was written.
pub(crate) fn envelopes(verb: &str, asked: &Value) -> (Value, bool) {
    let id = asked["id"].as_str().unwrap_or_default();
    let done: Result<String, String> = match verb {
        "keep" => match serde_json::from_value::<own::OwnEnvelope>(asked["envelope"].clone()) {
            Ok(envelope) => own::keep(&crate::backend::config_path(), id, &envelope).map(|_| String::new()).map_err(|e| if e.starts_with("letter-envelope-") { tr().text(&e, None) } else { e }),
            Err(e) => Err(e.to_string()),
        },
        "remove" => own::remove(&crate::backend::config_path(), id).map(|()| String::new()),
        "sheet" => own::sheet(asked["paper"].as_str().unwrap_or_default(), asked["folded"].as_u64().unwrap_or(3) as u32, tr())
            .and_then(|pdf| sioul_core::handed::Incoming::here().keep(&format!("{}.pdf", tr().text("letter-sheet-title", None)), &pdf))
            .map(|file| file.display().to_string()),
        _ => Ok(String::new()),
    };
    let list: Vec<Value> = load_config()
        .letters
        .envelopes
        .iter()
        .map(|(id, e)| {
            let mut args = sioul_core::i18n::args();
            args.set("name", e.name.clone());
            args.set("width", i64::from(e.right) - i64::from(e.left));
            args.set("height", i64::from(e.bottom) - i64::from(e.top));
            let mut shown = serde_json::to_value(e).unwrap_or_default();
            shown["id"] = json!(id);
            shown["line"] = json!(tr().text("letter-envelope-line", Some(&args)));
            shown
        })
        .collect();
    let written = matches!(verb, "keep" | "remove") && done.is_ok();
    (json!({ "list": list, "file": done.as_deref().unwrap_or_default(), "problem": done.as_ref().err().cloned().unwrap_or_default() }), written)
}

/// La Poste's page for an online registered letter, opened by "Send through La Poste online".
pub(crate) const LA_POSTE_ONLINE: &str = "https://www.laposte.fr/lettre-recommandee-en-ligne";

/// Whether a letter is a draft (as `State` says it): the editor writes only those.
#[cfg(test)]
pub(crate) fn is_draft(state: &str) -> bool {
    use sioul_core::letters::State;
    State::of(state) == Some(State::Draft)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "---\nletter: 1\nformat: fr\nfrom:\n  name: Camille Exemple\n  address: |-\n    8 impasse des Glycines\n    69007 Lyon\nto:\n  - name: Lucie Exemple\n    address: |-\n      3 rue B\n      75001 Paris\ndate: 2026-12-12\nsubject: Essai\nkept_by_a_later_sioul: yes\n---\n\nBonjour.\n";

    /// The form shows a source's fields; written back with a change, the rest is kept.
    #[test]
    fn the_form_and_the_text_are_one_file() {
        let shown: Value = serde_json::from_str(&fields(SOURCE)).unwrap();
        assert_eq!(shown["error"], "");
        assert_eq!(shown["fields"]["to_name"], "Lucie Exemple");
        assert_eq!(shown["fields"]["to_address"], "3 rue B\n75001 Paris");
        assert_eq!(shown["fields"]["from_name"], "Camille Exemple");
        assert_eq!(shown["body"], "Bonjour.\n");
        let changed = compose(SOURCE, &json!({ "subject": "Autre objet", "to_attention": "Service clients", "registered": true, "enclosures": "Copie\n\nRelevé" }).to_string(), "Nouveau corps.");
        let (h, body) = letter::header::parse(&changed).unwrap().unwrap();
        assert_eq!((h.subject.as_str(), h.to[0].attention.as_str(), h.to[0].name.as_str()), ("Autre objet", "Service clients", "Lucie Exemple"));
        assert_eq!(h.registered, Some(String::new()));
        assert_eq!(h.enclosures, vec!["Copie".to_string(), "Relevé".to_string()]);
        assert!(changed.contains("kept_by_a_later_sioul: yes"), "{changed}");
        assert_eq!(body, "Nouveau corps.\n");
        // A second recipient typed in the form, the first left as it is; then the first taken off.
        let one = json!({ "name": "Lucie Exemple", "address": "3 rue B\n75001 Paris" });
        let two = compose(SOURCE, &json!({ "to": [one, {}], "to_at": 1, "to_name": "Mairie de Lyon", "to_address": "69001 Lyon" }).to_string(), "x");
        let names = |source: &str| letter::header::parse(source).unwrap().unwrap().0.to.iter().map(|r| r.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&two), ["Lucie Exemple", "Mairie de Lyon"]);
        let shown: Value = serde_json::from_str(&fields(&two)).unwrap();
        assert_eq!((shown["fields"]["to"][1]["address"].as_str(), shown["fields"]["to_at"].as_u64()), (Some("69001 Lyon"), Some(0)));
        assert_eq!(names(&compose(&two, &json!({ "to": [shown["fields"]["to"][1]], "to_at": 0 }).to_string(), "x")), ["Mairie de Lyon"]);
        // A new letter from the form alone.
        let new = compose("", &json!({ "to_name": "Water Board", "to_address": "1 rue A\n69001 Lyon", "subject": "Hello" }).to_string(), "Body.");
        let (h, _) = letter::header::parse(&new).unwrap().unwrap();
        assert_eq!((h.to.len(), h.from.person.as_str(), h.from.place.as_str()), (1, "me", "home"));
    }

    /// A header that does not read names its line; a file without one is said not to be a letter.
    #[test]
    fn a_broken_header_is_said_with_its_line() {
        let broken: Value = serde_json::from_str(&fields("---\nletter: 1\nsubject: [x\n---\nBody")).unwrap();
        assert!(broken["line"].as_u64().unwrap() >= 3 && broken["error"] != "", "{broken}");
        let plain: Value = serde_json::from_str(&fields("Just text")).unwrap();
        assert_ne!(plain["error"], "");
        assert_eq!(plain["body"], "Just text");
    }

    /// A font size under 8 clears it; above 12 is held at 12; the recipient
    /// emptied on a new letter adds none.
    #[test]
    fn the_form_s_numbers_and_empty_fields() {
        let h = header_with(Header::default(), &json!({ "font_size": 14.0, "to_name": "", "to_address": "" }));
        assert_eq!(h.font_size, Some(12.0));
        assert!(h.to.is_empty());
        let h = header_with(h, &json!({ "font_size": 0.0 }));
        assert_eq!(h.font_size, None);
        assert!(is_draft("draft") && !is_draft("sent"));
        let usual: Value = serde_json::from_str(&usual("us")).unwrap();
        assert_eq!(usual["envelopes"][0]["id"], "us10");
        assert!(usual["closings"].as_array().unwrap().iter().any(|c| c == "Sincerely,"));
    }

    /// A letter names what it answers: a letter or a message, kept in its header; anything else ties nothing.
    #[test]
    fn a_letter_answers_a_message() {
        let mail = sioul_core::links::mail_uri("quote@example.org");
        let source = compose("", &json!({ "to_name": "Lucie Exemple", "subject": "Devis", "answers": mail }).to_string(), "Corps.");
        let (h, _) = letter::header::parse(&source).unwrap().unwrap();
        assert_eq!(answered(&h.answers), Some(mail));
        assert_eq!(answered("sioul:letter/l1"), Some(sioul_core::links::letter_uri("l1")));
        assert_eq!((answered(""), answered("sioul:task/t")), (None, None));
    }

    /// The form carries the attachments both ways: listed, a turn kept to a
    /// quarter, read back; a form without them keeps the list, an empty one clears it.
    #[test]
    fn the_form_carries_the_attachments() {
        let source = compose(SOURCE, &json!({ "attachments": [{ "file": "form.pdf", "pages": "2", "fit": "resize" }, { "file": "card.png", "layout": "packed", "turn": 450 }, { "file": "" }] }).to_string(), "Corps.");
        let (h, _) = letter::header::parse(&source).unwrap().unwrap();
        assert_eq!(h.attachments.len(), 2, "an entry without a file is dropped");
        assert_eq!((h.attachments[0].pages.as_str(), h.attachments[0].fit.as_str()), ("2", "resize"));
        assert_eq!(h.attachments[1].turn, 90);
        let shown: Value = serde_json::from_str(&fields(&source)).unwrap();
        assert_eq!(shown["fields"]["attachments"][1]["layout"], "packed");
        assert_eq!(shown["fields"]["attachments"][1]["turn"], 90);
        let kept = compose(&source, &json!({ "subject": "x" }).to_string(), "Corps.");
        assert_eq!(letter::header::parse(&kept).unwrap().unwrap().0.attachments.len(), 2);
        let cleared = compose(&source, &json!({ "attachments": [] }).to_string(), "Corps.");
        assert!(letter::header::parse(&cleared).unwrap().unwrap().0.attachments.is_empty());
    }

    /// A PDF written by hand: one page per size, in points.
    fn hand_pdf(pages: &[(f32, f32)]) -> Vec<u8> {
        let n = pages.len();
        let mut objects: Vec<String> = vec!["<< /Type /Catalog /Pages 2 0 R >>".into(), format!("<< /Type /Pages /Kids [{}] /Count {n} >>", (0..n).map(|i| format!("{} 0 R", 3 + i)).collect::<Vec<_>>().join(" "))];
        for (w, h) in pages {
            objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources << >> >>"));
        }
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (i, o) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
        }
        let xref = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
        for o in offsets {
            out.extend(format!("{o:010} 00000 n \n").as_bytes());
        }
        out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).as_bytes());
        out
    }

    /// A file looked at before it is attached, nothing copied: a PDF's pages
    /// and their sizes, its US Letter page said with the answers offered
    /// (resize, or the whole letter on US Letter); page 1 alone differs not;
    /// a text file is neither PDF nor picture.
    #[test]
    fn a_file_is_looked_at_before_it_is_attached() {
        let dir = std::env::temp_dir().join(format!("sioul-letter-look-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("form.pdf"), hand_pdf(&[(595.28, 841.89), (612.0, 792.0)])).unwrap();
        std::fs::write(dir.join("note.txt"), "plain text").unwrap();
        let form = dir.join("form.pdf").display().to_string();
        let looked: Value = serde_json::from_str(&look("", SOURCE, &form, "")).unwrap();
        assert_eq!((looked["kind"].as_str(), looked["pages_in_file"].as_u64(), looked["paper"].as_str()), (Some("pdf"), Some(2), Some("a4")), "{looked}");
        assert_eq!((looked["differ"].clone(), looked["other"].clone()), (json!([2]), json!("letter")), "{looked}");
        assert!(["size_line", "resize", "change"].iter().all(|k| !looked[k].as_str().unwrap_or("").is_empty()), "{looked}");
        let first: Value = serde_json::from_str(&look("", SOURCE, &form, "1")).unwrap();
        assert_eq!((first["kept"].clone(), first["differ"].clone(), first["size_line"].clone()), (json!([1]), json!([]), json!("")), "{first}");
        let text: Value = serde_json::from_str(&look("", SOURCE, &dir.join("note.txt").display().to_string(), "")).unwrap();
        assert_eq!(text["kind"], "unknown", "{text}");
        assert!(dir.join("form.pdf").is_file() && std::fs::read_dir(&dir).unwrap().count() == 2, "nothing copied");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
