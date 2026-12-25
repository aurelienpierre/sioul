// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! PDF forms for agents (docs/mcp.md, "PDF forms"; docs/pdf-forms.md):
//! `pdf_form` reads a form's fields, their values, choices, marks and
//! places; `fill_pdf_form` fills them, places a signature where asked (a
//! field, or a page and a place), flattens on request, and writes a copy
//! beside the original, never over it, said in Sioul's window with Undo.
//!
//! A form is named by its address: a file of the notes folder the agent may
//! read (`sioul:note/<path>`, or its path inside the folder), a paper's file
//! (`sioul:paper/<id>`), a letter's scan (`sioul:letter/<id>`), each as its
//! own switches let it through. A path that leaves the notes folder
//! (rooted, with a drive, a share or `..`, by either separator) is refused
//! on every system, and so is one a link leads out of it.
//!
//! The signature is the person's own (`sioul:person/me`, always open) or
//! that of someone of the household opened to agents: a picture, which is
//! no electronic signature in the legal sense.

use super::access;
use super::items::say_in_window;
use super::tools::{Answer, Args};
use crate::{Session, one_line};
use serde_json::{Value, json};
use sioul_core::agentwrites::FileChange;
use sioul_core::links::{self, Loaded};
use sioul_core::pdfform::{self, Fill, Form, Given, Kind, SignAt, Signing};
use std::path::{Path, PathBuf};

/// The largest PDF read for an agent: 64 MB.
const LARGEST: usize = 64 << 20;

/// A form an agent named: its file, its address, and its path inside the
/// notes folder when it is there (the copy's own switches are checked by it).
struct Named {
    file: PathBuf,
    address: String,
    in_notes: Option<String>,
}

/// The form an agent names, checked before anything is read.
fn named(s: &Session, given: &str) -> Result<Named, String> {
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let given = given.trim();
    let shown = one_line(given);
    if given.starts_with("sioul:paper/") || given.starts_with("sioul:letter/") {
        let places = s.config.places().ok_or_else(|| s.tr.text("error-no-store", None))?;
        let id = links::id_of(given);
        if given.starts_with("sioul:paper/") {
            let uri = links::paper_uri(&id);
            let wallet = sioul_core::papers::Wallet::load_at(&places)?;
            let paper = wallet.get(&id).ok_or_else(|| format!("No paper is at <{uri}>: papers gives their addresses."))?;
            if !consent.allows(&uri) {
                return Err(access::kept("This paper"));
            }
            let file = wallet.file_path(paper).ok_or("This paper has no file.")?;
            return Ok(Named { file, address: uri, in_notes: None });
        }
        let uri = links::letter_uri(&id);
        let letters = sioul_core::letters::Letters::load_at(&places)?;
        let letter = letters.list.iter().find(|l| l.id == id).ok_or_else(|| format!("No letter is at <{uri}>: letters gives their addresses."))?;
        if !consent.allows(&uri) {
            return Err(access::kept("This letter"));
        }
        if letter.file.trim().is_empty() {
            return Err("This letter has no scan.".into());
        }
        return Ok(Named { file: letters.file_path(letter), address: uri, in_notes: None });
    }
    let path = sioul_core::notes::path_of(given).unwrap_or_else(|| given.to_string());
    let outside = || format!("“{shown}” is not a file of the notes folder: name a PDF by its address (sioul:note/…, sioul:paper/…, sioul:letter/…), or by its path inside the notes folder.");
    if path.trim().is_empty() || pdfform::leaves_its_folder(&path) {
        return Err(outside());
    }
    let path = path.trim().trim_start_matches("./").replace('\\', "/");
    let vault = loaded.vault.as_ref().ok_or_else(|| s.tr.text("error-no-store", None))?;
    if !consent.allows_note(&path) {
        return Err(access::kept("This file"));
    }
    let file = vault.file(&path).ok_or_else(outside)?;
    // Through a link, out of the folder: refused as the path itself would be.
    let root = crate::files::canonicalize(&vault.root).unwrap_or_else(|_| vault.root.clone());
    let real = crate::files::canonicalize(&file).map_err(|_| format!("No file is at “{shown}” in the notes folder."))?;
    if !real.starts_with(&root) {
        return Err(outside());
    }
    Ok(Named { file: real, address: sioul_core::notes::uri_of(&path), in_notes: Some(path) })
}

/// The form's bytes: a PDF, not too large.
fn bytes_of(named: &Named) -> Result<Vec<u8>, String> {
    let bytes = crate::files::read(&named.file).map_err(|_| format!("The file of <{}> cannot be read.", named.address))?;
    if bytes.len() > LARGEST {
        return Err("This PDF is too large to be read here (over 64 MB).".into());
    }
    if !bytes.windows(5).take(1024).any(|w| w == b"%PDF-") {
        return Err(format!("<{}> is not a PDF.", named.address));
    }
    Ok(bytes)
}

/// A field's kind in the word agents read.
fn kind_word(kind: Kind) -> &'static str {
    match kind {
        Kind::Text => "text",
        Kind::Date => "date",
        Kind::Password => "password",
        Kind::Check => "check box",
        Kind::Radio => "one of several buttons",
        Kind::Choice => "drop-down list",
        Kind::List => "list",
        Kind::Signature => "signature field",
        Kind::Button => "button (nothing to fill)",
        Kind::File => "file to attach (nothing to fill)",
    }
}

/// One line of a field: its name, kind, label, place, value and marks. What
/// the form says comes from whoever made it: on one line, as data.
fn line_of(field: &pdfform::Field) -> String {
    let mut parts = vec![kind_word(field.kind).to_string()];
    if !field.label.is_empty() {
        parts.push(format!("“{}”", one_line(&field.label)));
    }
    if let Some(p) = field.places.first() {
        parts.push(format!("page {}, {} × {} mm from the top-left corner, {} × {} mm", p.page, p.x, p.y, p.width, p.height));
    }
    let mut marks = Vec::new();
    if field.read_only {
        marks.push("read-only".to_string());
    }
    if field.required {
        marks.push("required".to_string());
    }
    if field.max_len > 0 {
        marks.push(format!("at most {} characters{}", field.max_len, if field.comb { ", one a box" } else { "" }));
    }
    if field.multiline {
        marks.push("several lines".to_string());
    }
    if !field.date_format.is_empty() {
        marks.push(format!("written {} (give 2026-12-14)", field.date_format));
    }
    if field.multiple {
        marks.push("several may be chosen".to_string());
    }
    if field.editable {
        marks.push("another text may be typed".to_string());
    }
    if !field.options.is_empty() {
        marks.push(format!("choices: {}", field.options.iter().map(|c| if c.label == c.value { one_line(&c.value) } else { format!("{} ({})", one_line(&c.value), one_line(&c.label)) }).collect::<Vec<_>>().join(", ")));
    }
    let value = if field.values.len() > 1 { field.values.iter().map(|v| one_line(v)).collect::<Vec<_>>().join(", ") } else { one_line(&field.value) };
    let tail = if marks.is_empty() { String::new() } else { format!(" — {}", marks.join("; ")) };
    format!("- {} ({}): “{}”{}", one_line(&field.name), parts.join(", "), value, tail)
}

/// What an XFA form is, said.
fn xfa_line(form: &Form) -> Option<&'static str> {
    match form.xfa {
        pdfform::Xfa::None => None,
        pdfform::Xfa::Both => Some("This form is an XFA form too: Sioul fills its fields, and the copy loses its XFA part, so that every reader shows the same values."),
        pdfform::Xfa::Only => Some("This form is an XFA form: Sioul cannot fill it. The person can open it in Adobe Acrobat Reader, or print it and fill it by hand."),
    }
}

pub fn pdf_form(s: &Session, args: &Args) -> Result<Answer, String> {
    let named = named(s, &args.needed("file")?)?;
    let form = pdfform::read(&bytes_of(&named)?).map_err(|p| p.to_string())?;
    let name = named.file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut lines = vec![format!("The form “{}” <{}>: {} page{}, {} field{}.", one_line(&name), named.address, form.pages.len(), if form.pages.len() == 1 { "" } else { "s" }, form.fields.len(), if form.fields.len() == 1 { "" } else { "s" })];
    lines.extend(xfa_line(&form).map(str::to_string));
    if form.encrypted {
        lines.push("It is encrypted with no password to open: its copy stays encrypted.".into());
    }
    if form.signed {
        lines.push("A field is signed digitally already: the copy keeps that signature valid for what it signed.".into());
    }
    lines.extend(form.fields.iter().map(line_of));
    if !form.fields.is_empty() {
        lines.push("fill_pdf_form fills them by name, and places the person's signature where asked.".into());
    }
    Ok(Answer { text: lines.join("\n"), data: json!({ "file": named.address, "pages": form.pages, "xfa": form.xfa, "encrypted": form.encrypted, "signed": form.signed, "fields": form.fields }) })
}

/// A value given for a field: a text (a number written as one), true or
/// false for a box, a list of texts for a list; null empties it.
fn given_of(name: &str, value: &Value) -> Result<Given, String> {
    match value {
        Value::String(text) => Ok(Given::Text(super::tools::text_lines(text))),
        Value::Bool(flag) => Ok(Given::Check(*flag)),
        Value::Number(n) => Ok(Given::Text(n.to_string())),
        Value::Null => Ok(Given::Text(String::new())),
        Value::Array(items) => items.iter().map(|i| i.as_str().map(str::to_string).ok_or_else(|| format!("“{name}” is a list of texts."))).collect::<Result<Vec<_>, _>>().map(Given::Many),
        Value::Object(_) => Err(format!("“{name}” takes a text, true or false, or a list of texts.")),
    }
}

/// Where the signature goes and whose it is.
fn signing_of(s: &Session, value: &Value) -> Result<Signing, String> {
    let shape = "“signature” is {person, field} or {person, page, x, y, width, height}: a field's name, or a page (from 1) and a place in millimetres from its top-left corner.";
    let Value::Object(map) = value else { return Err(shape.into()) };
    if let Some(unknown) = map.keys().find(|k| !matches!(k.as_str(), "person" | "field" | "page" | "x" | "y" | "width" | "height")) {
        return Err(format!("“signature” takes no “{}”. {shape}", one_line(unknown)));
    }
    let person = map.get("person").and_then(Value::as_str).map(str::trim).filter(|p| !p.is_empty()).unwrap_or("sioul:person/me");
    let id = person.strip_prefix("sioul:person/").unwrap_or(person);
    let store = super::profile::store(s);
    if id != sioul_core::persons::ME {
        match store.get(id) {
            None => return Err(format!("Sioul knows no person “{}”.", one_line(id))),
            Some(p) if !p.agents => return Err("This person is kept from agents: the person has not opened them. Ask the person if it matters.".into()),
            Some(_) => {}
        }
    }
    let holder = store.profile(id).ok_or_else(|| format!("Sioul knows no person “{}”.", one_line(id)))?;
    let picture = holder.signature().ok_or("No signature is kept for this person: it is drawn or taken from a scan on their page in Sioul (Contacts, their Edit), or given to update_profile.")?;
    let number = |key: &str| -> Result<f32, String> {
        match map.get(key) {
            None | Some(Value::Null) => Ok(0.0),
            Some(v) => v.as_f64().map(|n| n as f32).filter(|n| n.is_finite() && *n >= 0.0).ok_or_else(|| format!("“{key}” is a number of millimetres, 0 or more.")),
        }
    };
    let at = match (map.get("field").and_then(Value::as_str), map.get("page")) {
        (Some(field), None) => SignAt::Field(field.trim().to_string()),
        (None, Some(page)) => {
            let page = page.as_u64().filter(|p| *p >= 1 && *p <= u64::from(u32::MAX)).ok_or("“page” is a page's number, from 1.")? as u32;
            SignAt::Place { page, x: number("x")?, y: number("y")?, width: number("width")?, height: number("height")? }
        }
        _ => return Err(shape.into()),
    };
    Ok(Signing { picture, at })
}

/// Where the copy goes: beside the original, under the name given (a
/// file's name alone, never over a file there) or `<name> – filled.pdf` in
/// the person's language, made free ("– filled 2") when taken.
fn copy_of(s: &Session, named: &Named, save_as: Option<String>) -> Result<(PathBuf, Option<String>), String> {
    let folder = named.file.parent().map(Path::to_path_buf).ok_or("The original has no folder.")?;
    let stem = named.file.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "form".into());
    let beside = |name: &str| -> (PathBuf, Option<String>) {
        let rel = named.in_notes.as_ref().map(|p| match p.rsplit_once('/') {
            Some((dir, _)) => format!("{dir}/{name}"),
            None => name.to_string(),
        });
        (folder.join(name), rel)
    };
    use crate::files::Probe as _;
    match save_as {
        Some(given) => {
            let name = one_line(&given).trim().to_string();
            if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') || pdfform::leaves_its_folder(&name) || name.chars().count() > 150 || name.chars().any(|c| matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|')) {
                return Err("“save_as” is a file's name alone (no folder), at most 150 letters: the copy goes beside the original.".into());
            }
            let name = if name.to_lowercase().ends_with(".pdf") { name } else { format!("{name}.pdf") };
            let (path, rel) = beside(&name);
            if path.present() {
                return Err(format!("A file “{}” is there already: Sioul never writes over a file. Give another name.", one_line(&name)));
            }
            Ok((path, rel))
        }
        None => {
            let base = s.say("pdf-form-copy-name", &[("name", stem)]);
            for n in 1..100 {
                let name = if n == 1 { format!("{base}.pdf") } else { format!("{base} {n}.pdf") };
                let (path, rel) = beside(&name);
                if !path.present() {
                    return Ok((path, rel));
                }
            }
            Err("Too many filled copies are there already: give a name with save_as.".into())
        }
    }
}

pub fn fill_pdf_form(s: &Session, args: &Args) -> Result<Answer, String> {
    let named = named(s, &args.needed("file")?)?;
    // The copy goes beside the form, into the form's place: never where the
    // person made agents read only, whatever way the call came (`reach::File`).
    let place = super::reach::file_type(&named.address);
    if let Some(why) = super::reach::type_refusal(place, true, &sioul_core::agents::Access::of(&s.config)) {
        return Err(why);
    }
    let values: Vec<(String, Given)> = match args.raw("values") {
        None => Vec::new(),
        Some(Value::Object(map)) => map.iter().map(|(name, value)| given_of(name, value).map(|g| (name.clone(), g))).collect::<Result<_, _>>()?,
        Some(_) => return Err("“values” is an object: each field's name (as pdf_form gives it) and its value.".into()),
    };
    let signature = args.raw("signature").map(|v| signing_of(s, v)).transpose()?;
    let flatten = args.flag("flatten")?;
    let filled = pdfform::fill(&bytes_of(&named)?, &Fill { values: values.clone(), signature: signature.clone(), flatten }).map_err(|p| p.to_string())?;
    let (copy, rel) = copy_of(s, &named, args.line("save_as")?)?;
    // Into the notes folder: where the agent may write, as for a note.
    if let Some(rel) = &rel {
        let loaded = Loaded::read(&s.config);
        if !access::of(s, &loaded).allows_note(rel) {
            return Err(access::kept("The copy's folder"));
        }
    }
    crate::files::write(&copy, &filled).map_err(|e| format!("The copy could not be written: {e}"))?;
    let original = named.file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let made = copy.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let line = s.say("agent-form-filled", &[("file", original.clone()), ("copy", made.clone())]);
    say_in_window(line.clone(), vec![FileChange::made(&copy)]);
    let address = rel.as_deref().map(sioul_core::notes::uri_of);
    let mut said = vec![format!("{line} Sioul's window says so, with Undo.")];
    said.push(match &address {
        Some(a) => format!("The copy: “{}” <{a}>, beside the original <{}>.", one_line(&made), named.address),
        None => format!("The copy: “{}”, beside the original's file <{}>.", one_line(&made), named.address),
    });
    if flatten {
        said.push("Flattened: its fields are drawn into its pages, nothing is left to fill.".into());
    }
    if signature.is_some() {
        said.push("The person's signature is placed as a picture: it is no electronic signature in the legal sense.".into());
    }
    Ok(Answer {
        text: said.join("\n"),
        data: json!({ "file": named.address, "copy": made, "copy_address": address, "filled": values.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>(), "signed": signature.is_some(), "flattened": flatten }),
    })
}
