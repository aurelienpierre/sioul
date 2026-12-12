// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A written letter as a letter of the Letters list (docs/letters.md,
//! "What a written letter is"): its source `x.md` and its PDF `x.pdf` side
//! by side in the letters' folder, under `draft/` or `sent/`, the person's
//! own folders, then the year; its entry in `letters.toml` an index of the
//! source (`markdown` names it), made again from the header whenever the
//! source changed. The source is the truth.
//!
//! A draft is rendered again whenever it is saved, exported or asked for. A
//! sent letter's PDF is never rendered again: it is the record of what
//! left. Marking a letter as sent writes out what the header still took
//! from the profile, renders it one last time and files the three files
//! under `sent/`. Every function here runs inside `Letters::try_change_at`,
//! under the list's lock, and is handed what it needs: the letters, the
//! render's context, today's date.

use super::header::{self, Header};
use super::{Context, Rendered, render};
use crate::files::Probe as _;
use crate::letters::{Letter, Letters, State};
use jiff::civil::Date;
use std::path::{Path, PathBuf};

/// The source's state as read: its name, size and time, so that a header is read again only when it changed.
fn trace(path: &Path) -> String {
    crate::letters::scan_source(path)
}

/// A letter's list fields from its header: to whom (its `sender`, as
/// `add_letter` writes for a letter sent by the person), its date, its
/// reference, its subject (`why`), whether it goes registered.
pub fn index(letter: &mut Letter, header: &Header, today: Date) {
    let names: Vec<&str> = header.to.iter().map(|r| if r.name.trim().is_empty() { r.attention.trim() } else { r.name.trim() }).filter(|n| !n.is_empty()).collect();
    letter.reading.sender = match names.len() {
        0 => String::new(),
        1 => names[0].to_string(),
        n => format!("{} (+{})", names[0], n - 1),
    };
    let (day, _) = super::date_of(header, today);
    letter.reading.dated = if header.date.trim().is_empty() { None } else { Some(day) };
    letter.reading.reference = header.our_ref.trim().to_string();
    letter.reading.why = header.subject.trim().to_string();
    letter.reading.registered = header.registered.is_some();
}

/// The text a search reads: the subject, the recipient, the body.
pub fn search_text(header: &Header, body: &str) -> String {
    let mut out = vec![header.subject.clone()];
    for r in &header.to {
        out.extend([r.name.clone(), r.attention.clone(), r.address.clone()]);
    }
    out.push(body.to_string());
    out.into_iter().filter(|t| !t.trim().is_empty()).collect::<Vec<_>>().join("\n")
}

/// Its source's path, when it is a written letter.
pub fn source_path(all: &Letters, letter: &Letter) -> Option<PathBuf> {
    (!letter.markdown.is_empty()).then(|| all.docs.path_of(&letter.markdown))
}

/// Its source read: the header and the body.
pub fn read(all: &Letters, letter: &Letter) -> Result<(Header, String), String> {
    let path = source_path(all, letter).ok_or("This letter has no source: it is a scan.")?;
    let text = crate::files::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    match header::parse(&text) {
        Ok(Some(found)) => Ok(found),
        Ok(None) => Err(format!("{}: its header has no “letter: 1”.", path.display())),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// The source and its PDF written for a draft: the header given (its id the letter's), rendered.
fn write_both(all: &Letters, letter: &mut Letter, header: &Header, body: &str, context: &Context) -> Result<Rendered, String> {
    let md = source_path(all, letter).ok_or("This letter has no source.")?;
    let pdf = all.docs.path_of(&letter.file);
    let source = header::write(header, body);
    let rendered = render(&source, context).map_err(|e| e.to_string())?;
    crate::files::write(&md, &source).map_err(|e| format!("{}: {e}", md.display()))?;
    crate::files::write(&pdf, &rendered.pdf).map_err(|e| format!("{}: {e}", pdf.display()))?;
    letter.source = trace(&md);
    index(letter, header, context.today);
    all.save_text(&letter.id, &search_text(header, body))?;
    Ok(rendered)
}

/// A new draft in the letters' folder, under `draft/`, the person's own
/// `folder` ("" for none), then its year: its source and its PDF, named by
/// its day and its recipient (" 2" when taken), its entry in the list. Its
/// id given to the header when it has none.
pub fn create(all: &mut Letters, mut header: Header, body: &str, folder: &str, context: &Context) -> Result<(Letter, Rendered), String> {
    let (day, _) = super::date_of(&header, context.today);
    let stem = super::file_stem(&header, day);
    let mut dir = all.docs.folder.join(State::Draft.id());
    for part in folder.split('/').map(str::trim).filter(|p| !p.is_empty()) {
        if part.starts_with('.') || part.contains(['\\', ':', '*', '?', '"', '<', '>', '|']) {
            return Err(format!("“{part}” cannot name a folder of letters."));
        }
        dir.push(part);
    }
    dir.push(day.year().to_string());
    crate::files::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let taken = |s: &str| dir.join(format!("{s}.md")).present() || dir.join(format!("{s}.pdf")).present();
    let stem = std::iter::once(stem.clone()).chain((2..1000).map(|n| format!("{stem} {n}"))).find(|s| !taken(s)).ok_or("no free name")?;
    if header.id.trim().is_empty() {
        let ids: Vec<&str> = all.list.iter().map(|l| l.id.as_str()).collect();
        let mut n = 0;
        header.id = loop {
            let id = super::new_id(day, &format!("{}|{stem}|{n}", dir.display()));
            if !ids.contains(&id.as_str()) {
                break id;
            }
            n += 1;
        };
    }
    if all.get(&header.id).is_some() {
        return Err(format!("A letter has the id {} already.", header.id));
    }
    let md = dir.join(format!("{stem}.md"));
    let pdf = dir.join(format!("{stem}.pdf"));
    let mut letter = Letter { id: header.id.clone(), file: all.docs.named(&pdf), markdown: all.docs.named(&md), state: State::Draft, status: "new".into(), received: Some(context.today), ..Letter::default() };
    let rendered = write_both(all, &mut letter, &header, body, context)?;
    all.put(letter.clone());
    Ok((letter, rendered))
}

/// A draft's source written anew (the window's or an agent's change), and rendered.
pub fn save(all: &mut Letters, id: &str, header: &Header, body: &str, context: &Context) -> Result<(Letter, Rendered), String> {
    let mut letter = all.get(id).cloned().ok_or_else(|| format!("No letter has the id {id}."))?;
    if letter.markdown.is_empty() {
        return Err("This letter is a scan: it has no source to change.".into());
    }
    if letter.state != State::Draft {
        return Err("This letter is not a draft: a sent letter stays as it left. “Back to draft” first, or write again from it.".into());
    }
    let mut header = header.clone();
    header.id = letter.id.clone();
    let rendered = write_both(all, &mut letter, &header, body, context)?;
    all.put(letter.clone());
    Ok((letter, rendered))
}

/// A letter's PDF as it stands: a draft rendered again from its source
/// (and its list entry made again from its header); a sent letter's frozen
/// PDF, never rendered, its bytes read.
pub fn rerender(all: &mut Letters, id: &str, context: &Context) -> Result<(Letter, Rendered), String> {
    let mut letter = all.get(id).cloned().ok_or_else(|| format!("No letter has the id {id}."))?;
    let (header, body) = read(all, &letter)?;
    if letter.state != State::Draft {
        let source = header::write(&header, &body);
        let mut frozen = context.clone();
        frozen.today = super::date_of(&header, context.today).0;
        let mut laid = render(&source, &frozen).map_err(|e| e.to_string())?;
        laid.pdf = crate::files::read(all.docs.path_of(&letter.file)).map_err(|e| format!("{}: {e}", letter.file))?;
        return Ok((letter, laid));
    }
    let rendered = write_both(all, &mut letter, &header, &body, context)?;
    all.put(letter.clone());
    Ok((letter, rendered))
}

/// "Mark as sent": the day, how it went and its tracking number written in
/// the header with whatever was still taken from the profile, rendered one
/// last time, and the three files filed under `sent/`, the folder kept.
pub fn mark_sent(all: &mut Letters, id: &str, context: &Context, sent: Date, how: &str, tracking: &str) -> Result<Letter, String> {
    let mut letter = all.get(id).cloned().ok_or_else(|| format!("No letter has the id {id}."))?;
    if letter.state != State::Draft {
        return Err("Only a draft is marked as sent.".into());
    }
    let (header, body) = read(all, &letter)?;
    let out = super::written_out(&header, context, sent, how, tracking);
    write_both(all, &mut letter, &out, &body, context)?;
    let folder = all.folder_of(&letter);
    all.file_into(&mut letter, State::Sent, &folder)?;
    letter.status = "done".into();
    if let Some(md) = source_path(all, &letter) {
        letter.source = trace(&md);
    }
    all.put(letter.clone());
    Ok(letter)
}

/// "Back to draft": its signature removed (the file will change), the three files filed under `draft/` again.
pub fn back_to_draft(all: &mut Letters, id: &str) -> Result<Letter, String> {
    let mut letter = all.get(id).cloned().ok_or_else(|| format!("No letter has the id {id}."))?;
    if letter.markdown.is_empty() || letter.state != State::Sent {
        return Err("Only a written letter marked as sent goes back to draft.".into());
    }
    let signature = PathBuf::from(format!("{}.sig", all.docs.path_of(&letter.file).display()));
    if signature.present() {
        crate::files::remove_file(&signature).map_err(|e| format!("{}: {e}", signature.display()))?;
    }
    let folder = all.folder_of(&letter);
    all.file_into(&mut letter, State::Draft, &folder)?;
    letter.status = "new".into();
    all.put(letter.clone());
    Ok(letter)
}

/// A letter of the list read again from its source when the source changed
/// since (edited by hand, or on another device): its list fields made
/// again. Whether it changed.
pub fn refresh(all: &mut Letters, id: &str, today: Date) -> bool {
    let Some(mut letter) = all.get(id).cloned() else { return false };
    let Some(md) = source_path(all, &letter) else { return false };
    let now = trace(&md);
    if now == letter.source || !md.present() {
        return false;
    }
    let Ok((header, body)) = read(all, &letter) else { return false };
    index(&mut letter, &header, today);
    letter.source = now;
    let _ = all.save_text(&letter.id, &search_text(&header, &body));
    all.put(letter);
    true
}
