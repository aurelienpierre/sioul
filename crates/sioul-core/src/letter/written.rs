// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A written letter as a letter of the Letters list (docs/letters.md,
//! "What a written letter is"): its source `x.md` and its PDF `x.pdf` side
//! by side in the letters' folder, under `draft/` or `sent/`, the person's
//! own folders, then the year; its entry in `letters.toml` an index of the
//! source (`markdown` names it), made again from the header whenever the
//! source changed. The source is the truth.
//!
//! Its attachments are copied beside its source as `x.attached.<name>`
//! (`attach`), read through `Beside` at each render, and move with it.
//!
//! A draft is rendered again whenever it is saved, exported or asked for. A
//! sent letter's PDF is never rendered again: it is the record of what
//! left. Marking a letter as sent writes out what the header still took
//! from the profile, renders it one last time and files the three files
//! under `sent/`. Every function here runs inside `Letters::try_change_at`,
//! under the list's lock, and is handed what it needs: the letters, the
//! render's context, today's date.

use super::attach::{self, Attachment, Kind};
use super::header::{self, Header};
use super::{Context, Rendered, render};
use crate::files::Probe as _;
use crate::letters::{Letter, Letters, State};
use jiff::civil::Date;
use std::path::{Path, PathBuf};

/// A letter's attachments, beside its source `x.md`: `x.attached.<name>`,
/// plain names only (`attach::plain_name`): nothing else is ever read.
#[derive(Debug, Clone, Default)]
pub struct Beside {
    pub dir: PathBuf,
    /// The letter's files' name without their ending (`x`).
    pub stem: String,
}

impl Beside {
    /// Beside the source at `md`.
    pub fn source(md: &Path) -> Beside {
        Beside { dir: md.parent().map(Path::to_path_buf).unwrap_or_default(), stem: md.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default() }
    }

    /// The path of the attachment listed as `file`.
    pub fn path(&self, file: &str) -> PathBuf {
        self.dir.join(attach::file_name(&self.stem, file))
    }
}

impl attach::Attached for Beside {
    fn bytes(&self, file: &str) -> Option<Vec<u8>> {
        if !attach::plain_name(file) {
            return None;
        }
        crate::files::read(self.path(file)).ok()
    }
}

/// A file attached to a draft whose source is at `md`: copied beside it as
/// `x.attached.<its name>` (" 2" when taken), listed last in `header`'s
/// attachments with `options` (their `file` set here, the options of the
/// other kind cleared), and its name added once to the enclosures. Only a
/// PDF or a picture is taken. Returns the name it is listed by.
pub fn attach(md: &Path, header: &mut Header, bytes: &[u8], name: &str, mut options: Attachment) -> Result<String, String> {
    let kind = Kind::of(bytes);
    if kind == Kind::Unknown {
        return Err(format!("{}: only a PDF or a picture (JPEG, PNG, WebP, GIF) is attached to a letter.", name.rsplit(['/', '\\']).next().unwrap_or(name)));
    }
    let beside = Beside::source(md);
    let base = attach::name_for(name, kind);
    let taken = |n: &str| beside.path(n).present() || header.attachments.iter().any(|a| a.file == n);
    let file = std::iter::once(base.clone()).chain((2..1000).map(|n| attach::numbered(&base, n))).find(|n| !taken(n)).ok_or("no free name")?;
    let path = beside.path(&file);
    crate::files::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    options.file = file.clone();
    if kind == Kind::Pdf {
        options.layout.clear();
        options.turn = 0;
    } else {
        options.pages.clear();
        options.fit.clear();
        options.turn = (options.turn % 360) / 90 * 90;
    }
    let line = attach::enclosure_of(&file);
    if !header.enclosures.iter().any(|e| e.trim() == line) {
        header.enclosures.push(line);
    }
    header.attachments.push(options);
    Ok(file)
}

/// An attachment taken off a draft whose source is at `md`: out of its
/// list, its line out of the enclosures (when no other attachment gives the
/// same), its copy beside the source removed. The file it was copied from
/// stays where it was.
pub fn detach(md: &Path, header: &mut Header, file: &str) -> Result<(), String> {
    let at = header.attachments.iter().position(|a| a.file == file).ok_or_else(|| format!("No attachment is named {file}."))?;
    header.attachments.remove(at);
    let line = attach::enclosure_of(file);
    if !header.attachments.iter().any(|a| attach::enclosure_of(&a.file) == line) {
        header.enclosures.retain(|e| e.trim() != line);
    }
    if attach::plain_name(file) {
        let path = Beside::source(md).path(file);
        if path.present() {
            crate::files::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(())
}

/// A letter's attachments copied beside another's source (`to`), from beside
/// `from`, with their options, listed in `header` (a copy's, "Write again
/// from this one"). An attachment not there any more is left out.
pub fn copy_attachments(from: &Path, to: &Path, header: &mut Header, list: &[Attachment]) -> Result<(), String> {
    let beside = Beside::source(from);
    for a in list {
        if !attach::plain_name(&a.file) {
            continue;
        }
        let Ok(bytes) = crate::files::read(beside.path(&a.file)) else { continue };
        attach(to, header, &bytes, &a.file, a.clone())?;
    }
    Ok(())
}

/// The context of a render beside the source at `md`: its attachments read there.
fn beside_context<'b>(context: &Context<'b>, beside: &'b Beside) -> Context<'b> {
    Context { attached: beside, ..context.clone() }
}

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
    out.extend(header.attachments.iter().map(|a| a.file.clone()));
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
    let beside = Beside::source(&md);
    let rendered = render(&source, &beside_context(context, &beside)).map_err(|e| e.to_string())?;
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
    let rendered = match write_both(all, &mut letter, &header, body, context) {
        Ok(rendered) => rendered,
        Err(e) => {
            // No list names them: written again beside them at each try, they would pile up.
            for path in [&md, &pdf] {
                let _ = crate::files::remove_file(path);
            }
            return Err(e);
        }
    };
    all.put(letter.clone());
    Ok((letter, rendered))
}

/// The files of a letter just made (`create`) whose entry could not be written in the letters' list
/// taken out; nothing when the list names it after all, or can't be read.
pub fn unmake(places: &crate::storage::Places, made: &Letter) {
    if !Letters::load_at(places).is_ok_and(|all| all.get(&made.id).is_none()) {
        return;
    }
    for file in [&made.markdown, &made.file] {
        let _ = crate::files::remove_file(places.letters.path_of(file));
    }
}

/// A draft's files named by its day and its recipient as they are now
/// (`file_stem`): one written by itself while its recipient was being typed
/// has the name of half a word. The letter, and whether its files changed name.
pub fn name_after(all: &mut Letters, id: &str, context: &Context) -> Result<(Letter, bool), String> {
    let letter = all.get(id).cloned().ok_or_else(|| format!("No letter has the id {id}."))?;
    if letter.state != State::Draft || letter.markdown.is_empty() {
        return Ok((letter, false));
    }
    let (header, _) = read(all, &letter)?;
    let stem = super::file_stem(&header, super::date_of(&header, context.today).0);
    let named = all.name_draft(id, &stem)?;
    Ok((all.get(id).cloned().unwrap_or(letter), named))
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
        let beside = source_path(all, &letter).map(|md| Beside::source(&md)).unwrap_or_default();
        let mut frozen = beside_context(context, &beside);
        frozen.today = super::date_of(&header, context.today).0;
        let mut laid = render(&source, &frozen).map_err(|e| e.to_string())?;
        laid.pdf = crate::files::read(all.docs.path_of(&letter.file)).map_err(|e| format!("{}: {e}", letter.file))?;
        return Ok((letter, laid));
    }
    let rendered = write_both(all, &mut letter, &header, &body, context)?;
    all.put(letter.clone());
    Ok((letter, rendered))
}

/// The drafts whose sources an Undo put back (`sources`, files as `agentwrites` names them): each
/// one's PDF and search text made again from its source as it stands, so that nothing of the change
/// undone is printed, sent or found. The source and the letters' list stay as the Undo left them:
/// the Undo of an earlier change looks for them so. Anything that is no draft's source is passed over.
pub fn follow_sources(sources: &[&Path]) -> Result<(), String> {
    if !sources.iter().any(|path| path.extension().is_some_and(|e| e == "md")) {
        return Ok(());
    }
    let config = crate::config::Config::load(&crate::config::default_path()).map_err(|e| e.to_string())?;
    let Some(places) = config.places().filter(|places| sources.iter().any(|path| path.starts_with(&places.letters.folder))) else { return Ok(()) };
    let me = crate::persons::here();
    let context = context(&config, &me);
    crate::filelock::with_lock(&Letters::folder(&places.records).join(crate::letters::MANIFEST), || {
        let all = Letters::load_at(&places)?;
        for letter in all.list.iter().filter(|l| l.state == State::Draft) {
            let Some(md) = source_path(&all, letter).filter(|md| sources.contains(&md.as_path())) else { continue };
            let text = crate::files::read_to_string(&md).map_err(|e| e.to_string())?;
            let (header, body) = read(&all, letter)?;
            let beside = Beside::source(&md);
            let rendered = render(&text, &beside_context(&context, &beside)).map_err(|e| e.to_string())?;
            crate::files::write(all.docs.path_of(&letter.file), &rendered.pdf).map_err(|e| e.to_string())?;
            all.save_text(&letter.id, &search_text(&header, &body))?;
        }
        Ok(())
    })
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

/// The render's context: today, and the Letters page's defaults (`[letters]`).
pub fn context<'a>(config: &crate::config::Config, profile: &'a dyn super::Profile) -> Context<'a> {
    let mut c = Context::new(crate::zone::now().date(), profile);
    let settings = &config.letters;
    if let Some(format) = &settings.format {
        c.format = format.clone();
    }
    if let Some(envelope) = &settings.envelope {
        c.envelope = envelope.clone();
    }
    c.own_envelopes = settings.envelopes.clone();
    if let Some(shows) = &settings.from_shows {
        c.from_shows = shows.clone();
    }
    c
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
