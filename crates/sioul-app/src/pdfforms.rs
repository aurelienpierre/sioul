// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! PDF forms and signatures in the window (docs/pdf-forms.md): the QML
//! object `PdfForms`, which PdfFormDialog.qml makes for itself and a
//! person's side card (ThingCard.qml, its signature) finds on the window.
//!
//! - **A form**: its fields read (`form`), to be filled in the dialog; a
//!   filled copy written beside the original under a free name ("Form –
//!   filled.pdf"), or where a "Save as" dialog said, never over the
//!   original (`fill`); flattened on request; the person's signature, or
//!   that of someone of the household, placed in a field or where a page
//!   was tapped. An XFA form is said plainly: it cannot be filled here.
//! - **A signature**: drawn on the screen (`signature_from_drawing`, the
//!   pad's picture), or taken from a scan or a photo (`signature_from_file`:
//!   Qt reads the picture, the core makes its paper transparent and crops it
//!   to the ink); kept with the person's details when their form is saved.
//!   A picture of a signature is no electronic signature in the legal sense:
//!   the window's words never say it is.
//!
//! **Nothing here touches a file on the window's thread** (the rule of
//! 15 December 2026, docs/architecture.md, "Threads and I/O"). What reads a
//! file (a form, a person's signature, a scan) is a job on this object's
//! reading thread, and the copy is written on its writing thread: each
//! invokable gives a ticket at once, and the answer comes by `answered`
//! (ticket, answer). Whether a PDF holds a form (`has_form`, asked by every
//! card that shows a PDF) is answered from what was found last, by the
//! file's size and time, and looked at again on a thread of its own, which
//! reads the file only when one of them changed and says by `form_known`
//! when the answer changed. Only `signature_from_drawing` answers at once:
//! the pad's picture is in its words, no file read.

#[cxx_qt::bridge]
pub mod qobject {
    // SAFETY: cxx checks these declarations against the headers they include, when it builds; the types are cxx-qt-lib's.
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        /// PDF forms and signatures, for the dialogs that make one.
        #[qobject]
        #[qml_element]
        type PdfForms = super::PdfFormsRust;

        /// A form's fields, pages and what it is, read off the window's
        /// thread: a ticket now, the JSON (`form_json`; {"error"} when it
        /// cannot be read) by `answered`.
        #[qinvokable]
        fn form(self: &PdfForms, file: &QString) -> i32;

        /// Whether a PDF holds a form to fill (or an XFA form, to say why it
        /// cannot be), as last found: false until known. The file is looked
        /// at again off the window's thread, and `form_known` says a changed answer.
        #[qinvokable]
        fn has_form(self: &PdfForms, file: &QString) -> bool;

        /// The form filled and its copy written on the writing thread: a
        /// ticket now, {"copy", "url", "name"} or {"error"} (`fill_json`) by `answered`.
        #[qinvokable]
        fn fill(self: &PdfForms, file: &QString, values: &QString, signature: &QString, flatten: bool, target: &QString) -> i32;

        /// A person's kept signature, read off the window's thread: a ticket
        /// now, its data URL ("" for none) by `answered`.
        #[qinvokable]
        fn signature_of(self: &PdfForms, person: &QString) -> i32;

        /// The pad's drawing made a signature: {"signature", "width", "height"} or {"error"}.
        /// At once: the picture is in its words, no file read.
        #[qinvokable]
        fn signature_from_drawing(self: &PdfForms, data_url: &QString) -> QString;

        /// A scan or a photo made a signature, its paper transparent, read
        /// off the window's thread: a ticket now, {"signature", "width",
        /// "height"} or {"error"} by `answered`.
        #[qinvokable]
        fn signature_from_file(self: &PdfForms, file: &QString) -> i32;
    }

    #[auto_cxx_name]
    // SAFETY: CXX-Qt makes both sides of these signals from this declaration.
    unsafe extern "RustQt" {
        /// What was asked under `ticket`, answered.
        #[qsignal]
        fn answered(self: Pin<&mut PdfForms>, ticket: i32, answer: QString);

        /// Whether `file` holds a form, found changed since `has_form` last said it.
        #[qsignal]
        fn form_known(self: Pin<&mut PdfForms>, file: QString, has: bool);
    }

    impl cxx_qt::Threading for PdfForms {}
}

use crate::backend::{say, tr};
use cxx_qt::{CxxQtType as _, Threading as _};
use serde_json::{Value, json};
use sioul_core::pdfform::{self, Fill, Given, Problem, SignAt, Signing, Xfa};
use sioul_core::persons::{ME, Persons};
use sioul_core::mailsign::pictures;
use sioul_core::signature::{self, Rgba, Signature};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};

#[allow(unused_imports)]
use crate::files::Probe as _;

/// The way back to the window's thread, for this object's answers.
type Qt = cxx_qt::CxxQtThread<qobject::PdfForms>;

/// A job: its ticket, and what makes its answer.
type Job = (i32, Box<dyn FnOnce() -> String + Send>);

/// What was found of one PDF: its size and time when looked at, and whether it holds a form.
#[derive(Clone, Debug, PartialEq)]
struct Known {
    stamp: Option<(u64, Option<std::time::SystemTime>)>,
    has: bool,
}

/// What `has_form` found, by file: kept small (`KNOWN_AT_MOST`).
type Found = Arc<Mutex<HashMap<String, Known>>>;

/// The most PDFs whose answer is kept; past it, all are looked at afresh.
const KNOWN_AT_MOST: usize = 256;

/// Where this object's jobs go: its reading thread, its writing thread, and
/// the thread that looks whether a PDF holds a form. Made at the first ask.
#[derive(Clone)]
struct Queues {
    reads: mpsc::Sender<Job>,
    writes: mpsc::Sender<Job>,
    looks: mpsc::Sender<String>,
}

#[derive(Default)]
pub struct PdfFormsRust {
    /// The ticket of the next job.
    next: AtomicI32,
    queues: Mutex<Option<Queues>>,
    found: Found,
}

impl qobject::PdfForms {
    fn form(&self, file: &cxx_qt_lib::QString) -> i32 {
        let url = file.to_string();
        self.read(move || form_json(&url))
    }

    fn has_form(&self, file: &cxx_qt_lib::QString) -> bool {
        let url = file.to_string();
        if url.is_empty() {
            return false;
        }
        let has = self.rust().found.lock().unwrap_or_else(PoisonError::into_inner).get(&url).is_some_and(|k| k.has);
        let _ = self.queues().looks.send(url);
        has
    }

    fn fill(&self, file: &cxx_qt_lib::QString, values: &cxx_qt_lib::QString, signature: &cxx_qt_lib::QString, flatten: bool, target: &cxx_qt_lib::QString) -> i32 {
        let (url, values, signature, target) = (file.to_string(), values.to_string(), signature.to_string(), target.to_string());
        self.write(move || fill_json(&url, &values, &signature, flatten, &target))
    }

    fn signature_of(&self, person: &cxx_qt_lib::QString) -> i32 {
        let person = person.to_string();
        self.read(move || signature_of(&person))
    }

    fn signature_from_drawing(&self, data_url: &cxx_qt_lib::QString) -> cxx_qt_lib::QString {
        cxx_qt_lib::QString::from(&said_signature(Signature::from_data_url(&data_url.to_string())).to_string())
    }

    fn signature_from_file(&self, file: &cxx_qt_lib::QString) -> i32 {
        let url = file.to_string();
        self.read(move || signature_from_file(&url).to_string())
    }

    /// A job for the reading thread; its ticket.
    fn read(&self, work: impl FnOnce() -> String + Send + 'static) -> i32 {
        let ticket = self.ticket();
        let _ = self.queues().reads.send((ticket, Box::new(work)));
        ticket
    }

    /// A job for the writing thread; its ticket.
    fn write(&self, work: impl FnOnce() -> String + Send + 'static) -> i32 {
        let ticket = self.ticket();
        let _ = self.queues().writes.send((ticket, Box::new(work)));
        ticket
    }

    fn ticket(&self) -> i32 {
        self.rust().next.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// This object's queues, its three threads started at the first ask.
    fn queues(&self) -> Queues {
        let mut held = self.rust().queues.lock().unwrap_or_else(PoisonError::into_inner);
        held.get_or_insert_with(|| {
            let qt = self.qt_thread();
            let (reads, read_jobs) = mpsc::channel::<Job>();
            let (writes, write_jobs) = mpsc::channel::<Job>();
            let (looks, asked) = mpsc::channel::<String>();
            let to = qt.clone();
            crate::spawn_named("pdf-forms read", move || answering(&to, &read_jobs));
            let to = qt.clone();
            crate::spawn_named("pdf-forms write", move || answering(&to, &write_jobs));
            let found = Arc::clone(&self.rust().found);
            crate::spawn_named("pdf-forms look", move || looking(&qt, &found, &asked));
            Queues { reads, writes, looks }
        })
        .clone()
    }
}

/// A thread's jobs made in turn, each answer handed to the window by
/// `answered`; it ends with its object. A job that panics answers "".
fn answering(qt: &Qt, jobs: &mpsc::Receiver<Job>) {
    while let Ok((ticket, work)) = jobs.recv() {
        let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_default();
        if qt.queue(move |mut forms| forms.as_mut().answered(ticket, cxx_qt_lib::QString::from(&answer))).is_err() {
            return;
        }
    }
}

/// The looks asked by `has_form`, each file once however often a card asked
/// it meanwhile; a changed answer said by `form_known`.
fn looking(qt: &Qt, found: &Found, asked: &mpsc::Receiver<String>) {
    while let Ok(first) = asked.recv() {
        let mut files = vec![first];
        while let Ok(more) = asked.try_recv() {
            if !files.contains(&more) {
                files.push(more);
            }
        }
        for url in files {
            let Some(has) = look(found, &url, stamp_of, form_in) else { continue };
            if qt.queue(move |mut forms| forms.as_mut().form_known(cxx_qt_lib::QString::from(&url), has)).is_err() {
                return;
            }
        }
    }
}

/// `url` looked at again: its stamp taken (`stamp`), the file read
/// (`read`) only when the stamp changed since, or the first time. Some(the
/// answer) when it changed from what `has_form` said before (false while
/// unknown).
fn look(found: &Mutex<HashMap<String, Known>>, url: &str, stamp: impl Fn(&str) -> Option<(u64, Option<std::time::SystemTime>)>, read: impl Fn(&str) -> bool) -> Option<bool> {
    let stamp = stamp(url);
    let before = found.lock().unwrap_or_else(PoisonError::into_inner).get(url).cloned();
    if before.as_ref().is_some_and(|k| k.stamp == stamp) {
        return None;
    }
    let has = stamp.is_some() && read(url);
    let mut held = found.lock().unwrap_or_else(PoisonError::into_inner);
    if held.len() >= KNOWN_AT_MOST && !held.contains_key(url) {
        held.clear();
    }
    held.insert(url.to_string(), Known { stamp, has });
    (has != before.is_some_and(|k| k.has)).then_some(has)
}

/// A local PDF's size and time; None for a phone's document, another kind of file, or none there.
fn stamp_of(url: &str) -> Option<(u64, Option<std::time::SystemTime>)> {
    let path = local_file(url)?;
    if !path.to_string_lossy().to_lowercase().ends_with(".pdf") {
        return None;
    }
    let meta = crate::files::metadata(&path).ok()?;
    Some((meta.len(), meta.modified().ok()))
}

/// A problem with a form, in the person's words.
pub(crate) fn problem_said(problem: &Problem) -> String {
    match problem {
        Problem::NotPdf(detail) => say("pdf-form-not-pdf", &[("detail", detail.clone())]),
        Problem::Password => tr().text("pdf-form-password", None),
        Problem::XfaOnly => tr().text("pdf-form-xfa-only", None),
        Problem::Nothing => tr().text("pdf-form-nothing", None),
        Problem::NoField(name) => say("pdf-form-no-field", &[("field", name.clone())]),
        Problem::ReadOnly(name) => say("pdf-form-read-only", &[("field", name.clone())]),
        Problem::NotAChoice { field, given, choices } => say("pdf-form-not-a-choice", &[("field", field.clone()), ("given", given.clone()), ("choices", choices.join(", "))]),
        Problem::TooLong { field, most } => say("pdf-form-too-long", &[("field", field.clone()), ("most", most.to_string())]),
        Problem::WrongValue { field } => say("pdf-form-wrong-value", &[("field", field.clone())]),
        Problem::Signed(name) => say("pdf-form-signed", &[("field", name.clone())]),
        Problem::NoPage(page) => say("pdf-form-no-page", &[("page", page.to_string())]),
        Problem::BadPlace => tr().text("pdf-form-bad-place", None),
        Problem::NotWritten(detail) => say("pdf-form-not-written", &[("detail", detail.clone())]),
    }
}

/// A file's bytes, from a path or a dialog's address (a phone's document
/// copied through Android's reader first).
fn bytes_of(url: &str) -> Result<Vec<u8>, String> {
    let chosen = crate::chosen::take(url)?;
    crate::files::read(chosen.path()).map_err(|e| say("pdf-form-not-pdf", &[("detail", e.to_string())]))
}

/// The local file a path or a `file://` address names; None for a phone's document.
fn local_file(url: &str) -> Option<PathBuf> {
    match crate::chosen::address(url) {
        crate::chosen::Address::Path(path) => Some(path),
        _ => None,
    }
}

/// Whether a PDF holds a form (or an XFA form): what offers "Fill the
/// form…". It reads the whole file: never on the window's thread (`look`).
pub(crate) fn form_in(url: &str) -> bool {
    let Some(path) = local_file(url) else { return false };
    if !path.to_string_lossy().to_lowercase().ends_with(".pdf") {
        return false;
    }
    crate::files::read(&path).is_ok_and(|bytes| pdfform::has_form(&bytes))
}

/// The persons whose signature is kept, you first: {id, name}.
fn signers() -> Vec<Value> {
    let store = Persons::load(&Persons::default_path());
    let me = store.me();
    let mut out = Vec::new();
    if me.signature().is_some() {
        out.push(json!({ "id": ME, "name": tr().text("pdf-form-your-signature", None) }));
    }
    out.extend(store.persons.iter().filter(|p| p.signature().is_some()).map(|p| json!({ "id": p.id, "name": p.name })));
    out
}

/// A form for the dialog: its name, its pages (millimetres), its fields
/// (each with its words: its label or name, its kind's word, its choices),
/// whether it is XFA (said), whether a copy can go beside it, its copy's
/// name, and whose signature is kept.
pub(crate) fn form_json(url: &str) -> String {
    let bytes = match bytes_of(url) {
        Ok(bytes) => bytes,
        Err(error) => return json!({ "error": error }).to_string(),
    };
    let form = match pdfform::read(&bytes) {
        Ok(form) => form,
        Err(problem) => return json!({ "error": problem_said(&problem) }).to_string(),
    };
    let local = local_file(url);
    let name = local.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| crate::chosen::shown_name(url));
    let stem = name.strip_suffix(".pdf").or_else(|| name.strip_suffix(".PDF")).unwrap_or(&name).to_string();
    let fields: Vec<Value> = form
        .fields
        .iter()
        .map(|f| {
            let kind = serde_json::to_value(f.kind).unwrap_or_default();
            json!({
                "name": f.name, "label": if f.label.is_empty() { f.name.clone() } else { f.label.clone() }, "kind": kind,
                "kind_said": tr().text(&format!("pdf-form-kind-{}", kind.as_str().unwrap_or("text")), None),
                "value": f.value, "values": f.values, "options": f.options,
                "multiline": f.multiline, "comb": f.comb, "max_len": f.max_len, "read_only": f.read_only, "required": f.required,
                "multiple": f.multiple, "editable": f.editable, "date_format": f.date_format, "places": f.places,
            })
        })
        .collect();
    let xfa = match form.xfa {
        Xfa::None => String::new(),
        Xfa::Both => tr().text("pdf-form-xfa-both", None),
        Xfa::Only => tr().text("pdf-form-xfa-only", None),
    };
    let beside = local.as_ref().and_then(|p| p.parent()).is_some_and(|d| d.present_dir());
    json!({
        "name": name, "pages": form.pages, "fields": fields, "xfa": xfa, "fillable": form.xfa != Xfa::Only,
        "encrypted": form.encrypted, "signed": form.signed, "beside": beside,
        "copy_name": format!("{}.pdf", say("pdf-form-copy-name", &[("name", stem)])),
        "signers": signers(),
    })
    .to_string()
}

/// A value of the dialog: a text, true or false, a list of texts.
fn given(value: &Value) -> Option<Given> {
    match value {
        Value::String(text) => Some(Given::Text(text.clone())),
        Value::Bool(flag) => Some(Given::Check(*flag)),
        Value::Array(items) => Some(Given::Many(items.iter().filter_map(|i| i.as_str().map(str::to_string)).collect())),
        Value::Null => Some(Given::Text(String::new())),
        _ => None,
    }
}

/// Where to sign, from the dialog: {person, field} or {person, page, x, y, width}.
fn signing(text: &str) -> Result<Option<Signing>, String> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    let asked: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let person = asked["person"].as_str().filter(|p| !p.is_empty()).unwrap_or(ME);
    let store = Persons::load(&Persons::default_path());
    let picture = store.profile(person).and_then(|p| p.signature()).ok_or_else(|| tr().text("pdf-form-no-signature", None))?;
    let number = |key: &str| asked[key].as_f64().unwrap_or(0.0) as f32;
    let at = match asked["field"].as_str() {
        Some(field) if !field.is_empty() => SignAt::Field(field.to_string()),
        _ => SignAt::Place { page: asked["page"].as_u64().unwrap_or(1) as u32, x: number("x"), y: number("y"), width: number("width"), height: number("height") },
    };
    Ok(Some(Signing { picture, at }))
}

/// A free name beside `file`: `<copy>.pdf`, then `<copy> 2.pdf`…
fn free_beside(file: &Path, copy: &str) -> Option<PathBuf> {
    let folder = file.parent()?;
    let stem = copy.strip_suffix(".pdf").unwrap_or(copy);
    (1..100).map(|n| folder.join(if n == 1 { format!("{stem}.pdf") } else { format!("{stem} {n}.pdf") })).find(|p| !p.present())
}

/// The form filled from the dialog's values (an object, by field name), its
/// signature placed (`signature`: JSON, or "" for none), flattened when
/// asked, and its copy written: beside the original when `target` is "",
/// else where a "Save as" dialog said, never over the original. Returns
/// {"copy": where it is said to be, "url": its address when local, "name"} or {"error"}.
pub(crate) fn fill_json(url: &str, values: &str, signature: &str, flatten: bool, target: &str) -> String {
    let error = |e: String| json!({ "error": e }).to_string();
    let values: Vec<(String, Given)> = match serde_json::from_str::<Value>(values) {
        Ok(Value::Object(map)) => map.iter().filter_map(|(k, v)| given(v).map(|g| (k.clone(), g))).collect(),
        Ok(Value::Null) | Err(_) if values.trim().is_empty() => Vec::new(),
        _ => return error(tr().text("pdf-form-nothing", None)),
    };
    let signature = match signing(signature) {
        Ok(s) => s,
        Err(e) => return error(e),
    };
    let bytes = match bytes_of(url) {
        Ok(bytes) => bytes,
        Err(e) => return error(e),
    };
    let filled = match pdfform::fill(&bytes, &Fill { values, signature, flatten }) {
        Ok(filled) => filled,
        Err(problem) => return error(problem_said(&problem)),
    };
    let original = local_file(url);
    let copy_name = {
        let name = original.as_ref().and_then(|p| p.file_stem()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "form".into());
        format!("{}.pdf", say("pdf-form-copy-name", &[("name", name)]))
    };
    if target.trim().is_empty() {
        let Some(path) = original.as_deref().and_then(|o| free_beside(o, &copy_name)) else { return error(tr().text("pdf-form-choose-where", None)) };
        return match crate::files::write(&path, &filled) {
            Ok(()) => json!({ "copy": path.display().to_string(), "url": crate::backend::file_url(&path), "name": path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }).to_string(),
            Err(e) => error(say("pdf-form-not-written", &[("detail", e.to_string())])),
        };
    }
    if let (Some(original), Some(chosen)) = (original.as_ref(), local_file(target))
        && (chosen == *original || crate::files::canonicalize(&chosen).ok() == crate::files::canonicalize(original).ok())
    {
        return error(tr().text("pdf-form-not-over-original", None));
    }
    let name = local_file(target).and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or(copy_name);
    match crate::chosen::save(target, &name, &filled, |path| crate::files::write(path, &filled).map_err(|e| say("pdf-form-not-written", &[("detail", e.to_string())]))) {
        Ok(shown) => json!({ "copy": shown, "url": local_file(target).map(|p| crate::backend::file_url(&p)).unwrap_or_default(), "name": name }).to_string(),
        Err(e) => error(e),
    }
}

/// A person's kept signature as a data URL; "" for none.
pub(crate) fn signature_of(person: &str) -> String {
    let id = if person.trim().is_empty() { ME } else { person.trim() };
    Persons::load(&Persons::default_path()).profile(id).and_then(|p| p.signature()).map(|s| s.data_url()).unwrap_or_default()
}

/// A signature made, as the dialogs show it; what went wrong in words.
fn said_signature(made: Result<Signature, String>) -> Value {
    match made {
        Ok(s) => json!({ "signature": s.data_url(), "width": s.width, "height": s.height }),
        Err(e) if e == signature::NO_INK => json!({ "error": tr().text("signature-no-ink", None) }),
        Err(e) => json!({ "error": say("signature-not-read", &[("detail", e)]) }),
    }
}

/// The widest a scan is read at: a signature needs no more.
const READ_WIDTH: i32 = 2000;

/// A scan or a photo of a signature: read by Qt (any picture it reads, a
/// phone's document copied first), made at most `READ_WIDTH` wide, set
/// upright as its camera says, its pixels handed to the core, which makes its paper transparent and crops
/// it to the ink.
pub(crate) fn signature_from_file(url: &str) -> Value {
    let bytes = match crate::chosen::take(url).and_then(|c| crate::files::read(c.path()).map_err(|e| e.to_string())) {
        Ok(bytes) => bytes,
        Err(e) => return json!({ "error": say("signature-not-read", &[("detail", e)]) }),
    };
    if bytes.len() > 40 << 20 {
        return json!({ "error": say("signature-not-read", &[("detail", "too large".to_string())]) });
    }
    let Some(image) = cxx_qt_lib::QImage::from_data(&bytes, None) else { return json!({ "error": say("signature-not-read", &[("detail", "not a picture".to_string())]) }) };
    let image = if image.width() > READ_WIDTH { image.scaled_to_width(READ_WIDTH, cxx_qt_lib::TransformationMode::SmoothTransformation) } else { image };
    let (width, height) = (image.width().max(0) as u32, image.height().max(0) as u32);
    if width == 0 || height == 0 {
        return json!({ "error": say("signature-not-read", &[("detail", "empty".to_string())]) });
    }
    let mut pixels = Rgba::blank(width, height);
    for y in 0..height {
        for x in 0..width {
            let c = image.pixel_color(x as i32, y as i32);
            pixels.set(x, y, [c.red() as u8, c.green() as u8, c.blue() as u8, c.alpha() as u8]);
        }
    }
    // Qt reads a photo as it is stored: set upright as its camera says.
    let pixels = pictures::upright(pixels, pictures::orientation_of(&bytes));
    said_signature(Signature::from_rgba(pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A test's own folder, its forms written there, and the persons it made
    /// taken out of the shared store when it ends. Never the whole store
    /// written back as it was: the window's unit tests run side by side
    /// (CI runs them since 14 December 2026), and that would undo what a
    /// test beside it wrote (your page's own, in persons.rs).
    struct Own {
        root: PathBuf,
        made: Vec<String>,
    }

    impl Own {
        fn new(name: &str) -> Own {
            sioul_core::config::stand_ins_only();
            let root = sioul_core::config::data_dir().join(format!("pdfforms-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            Own { root, made: Vec::new() }
        }
    }

    impl Drop for Own {
        fn drop(&mut self) {
            let made = self.made.clone();
            let _ = sioul_core::persons::change(&Persons::default_path(), |store| {
                for id in &made {
                    store.remove(id);
                }
            });
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    /// The dialog's form read: its fields with their words, its copy's name,
    /// a copy beside it; then filled and its copy written beside the original
    /// under a free name, again under the next, and where "Save as" said,
    /// never over the original; a value that does not fit said in words.
    #[test]
    fn a_form_is_read_and_its_copy_written_beside_it() {
        let own = Own::new("fill");
        let file = own.root.join("Demande.pdf");
        std::fs::write(&file, pdfform::sample::form()).unwrap();
        let url = crate::backend::file_url(&file);
        assert!(form_in(&url) && form_in(&file.display().to_string()));
        let form: Value = serde_json::from_str(&form_json(&url)).unwrap();
        assert_eq!(form["fields"].as_array().unwrap().len(), 10, "{form}");
        assert_eq!(form["fields"][0]["label"], "Nom de naissance");
        assert_eq!(form["fields"][1]["kind"], "date");
        assert_eq!(form["fields"][1]["kind_said"], tr().text("pdf-form-kind-date", None));
        assert_eq!((form["beside"].as_bool(), form["fillable"].as_bool(), form["xfa"].as_str()), (Some(true), Some(true), Some("")));
        assert_eq!(form["copy_name"], format!("{}.pdf", say("pdf-form-copy-name", &[("name", "Demande".to_string())])));
        let values = json!({ "identity.name": "Alix Exemplaire", "agree": true, "colours": ["Vert"] }).to_string();
        let first: Value = serde_json::from_str(&fill_json(&url, &values, "", false, "")).unwrap();
        let copy = PathBuf::from(first["copy"].as_str().unwrap_or_else(|| panic!("{first}")));
        assert_eq!(copy.parent(), file.parent());
        let read = pdfform::read(&std::fs::read(&copy).unwrap()).unwrap();
        assert_eq!(read.fields.iter().find(|f| f.name == "identity.name").unwrap().value, "Alix Exemplaire");
        let second: Value = serde_json::from_str(&fill_json(&url, &values, "", true, "")).unwrap();
        assert_ne!(second["copy"], first["copy"], "a free name");
        assert!(pdfform::read(&std::fs::read(second["copy"].as_str().unwrap()).unwrap()).unwrap().fields.is_empty(), "flattened");
        let elsewhere = own.root.join("Chosen name.pdf");
        let saved: Value = serde_json::from_str(&fill_json(&url, &values, "", false, &crate::backend::file_url(&elsewhere))).unwrap();
        assert!(saved.get("error").is_none() && elsewhere.exists(), "{saved}");
        let over: Value = serde_json::from_str(&fill_json(&url, &values, "", false, &url)).unwrap();
        assert_eq!(over["error"], tr().text("pdf-form-not-over-original", None));
        assert_eq!(std::fs::read(&file).unwrap(), pdfform::sample::form(), "the original untouched");
        let long: Value = serde_json::from_str(&fill_json(&url, &json!({ "ssn": "12345678901234" }).to_string(), "", false, "")).unwrap();
        assert_eq!(long["error"], say("pdf-form-too-long", &[("field", "ssn".to_string()), ("most", "13".to_string())]));
        let xfa = own.root.join("Xfa.pdf");
        std::fs::write(&xfa, pdfform::sample::Sample { xfa_only: true, ..Default::default() }.bytes()).unwrap();
        let said: Value = serde_json::from_str(&form_json(&xfa.display().to_string())).unwrap();
        assert_eq!((said["fillable"].as_bool(), said["xfa"].as_str()), (Some(false), Some(tr().text("pdf-form-xfa-only", None).as_str())));
    }

    /// A signature drawn, kept with a person's details, placed in the form's
    /// signature field; none kept said in words; a blank drawing said too.
    /// A person of the household of the test's own signs, never you: your
    /// record is persons.rs's test's, which changes it beside this one.
    #[test]
    fn a_drawn_signature_is_kept_and_placed() {
        // It writes the persons' file (the signer's signature): one test at a time, and held
        // until its own cleaning ends (declared first, dropped last).
        let _people = crate::test_locks::people();
        let mut own = Own::new("sign");
        let signer = format!("p-pdfforms-sign-{}", std::process::id());
        own.made.push(signer.clone());
        let mut ink = Rgba::blank(90, 30);
        for x in 5..85 {
            ink.set(x, 15, [0, 0, 0, 255]);
        }
        let url = format!("data:image/png;base64,{}", Signature { png: signature::png::encode(&ink), width: 90, height: 30 }.to_base64());
        let drawn = said_signature(Signature::from_data_url(&url));
        let data_url = drawn["signature"].as_str().unwrap_or_else(|| panic!("{drawn}")).to_string();
        assert_eq!((drawn["width"].as_u64(), drawn["height"].as_u64()), (Some(88), Some(9)), "cropped to the ink");
        let blank = format!("data:image/png;base64,{}", Signature { png: signature::png::encode(&Rgba::blank(10, 10)), width: 10, height: 10 }.to_base64());
        assert_eq!(said_signature(Signature::from_data_url(&blank))["error"], tr().text("signature-no-ink", None));
        let file = own.root.join("Signable.pdf");
        std::fs::write(&file, pdfform::sample::form()).unwrap();
        let at = json!({ "person": signer, "field": "signature" }).to_string();
        // None kept yet.
        let name = format!("Zz Signer {}", std::process::id());
        sioul_core::persons::change(&Persons::default_path(), |s| s.put(sioul_core::persons::Person { id: signer.clone(), name: name.clone(), relation: "kin".into(), ..Default::default() })).unwrap();
        let none: Value = serde_json::from_str(&fill_json(&file.display().to_string(), "{}", &at, false, "")).unwrap();
        assert_eq!(none["error"], tr().text("pdf-form-no-signature", None));
        assert!(!signers().iter().any(|s| s["id"] == json!(signer)), "no signature, not offered");
        // Kept as the person's form keeps it, then placed.
        sioul_core::persons::change(&Persons::default_path(), |s| {
            if let Some(p) = s.get_mut(&signer) {
                p.signature = Signature::from_data_url(&data_url).unwrap().to_base64();
            }
        })
        .unwrap();
        assert_eq!(signature_of(&signer), data_url);
        assert!(signers().iter().any(|s| s["id"] == json!(signer) && s["name"] == json!(name)), "offered by their name");
        let signed: Value = serde_json::from_str(&fill_json(&file.display().to_string(), "{}", &at, false, "")).unwrap();
        let copy = signed["copy"].as_str().unwrap_or_else(|| panic!("{signed}"));
        let doc = std::fs::read(copy).unwrap();
        assert!(doc.windows(6).any(|w| w == b"/SMask"), "the picture and its soft mask in the copy");
    }

    /// Whether a PDF holds a form is read once per size and time: asked
    /// again unchanged, the file is not read; changed, it is read again and
    /// a changed answer said; "no form" the first time is not said (the
    /// card shows nothing until it knows). Past `KNOWN_AT_MOST` files, all
    /// are looked at afresh.
    #[test]
    fn a_pdf_is_read_for_its_form_once_per_size_and_time() {
        use std::cell::Cell;
        let found: Mutex<HashMap<String, Known>> = Mutex::new(HashMap::new());
        let stamp = Cell::new(Some((10_u64, None::<std::time::SystemTime>)));
        let holds = Cell::new(true);
        let reads = Cell::new(0);
        let look_at = |url: &str| {
            look(&found, url, |_| stamp.get(), |_| {
                reads.set(reads.get() + 1);
                holds.get()
            })
        };
        assert_eq!(look_at("/a.pdf"), Some(true), "a form: said");
        assert_eq!((look_at("/a.pdf"), reads.get()), (None, 1), "unchanged: not read again");
        stamp.set(Some((12, None)));
        holds.set(false);
        assert_eq!((look_at("/a.pdf"), reads.get()), (Some(false), 2), "changed: read again, said");
        assert_eq!(look_at("/b.pdf"), None, "no form the first time: nothing to say");
        stamp.set(None);
        assert_eq!((look_at("/gone.pdf"), reads.get()), (None, 3), "no file there: never read");
        stamp.set(Some((1, None)));
        for n in 0..=KNOWN_AT_MOST {
            look_at(&format!("/many/{n}.pdf"));
        }
        assert!(found.lock().unwrap().len() <= KNOWN_AT_MOST, "kept small");
    }

    /// Nothing of PdfForms touches a file on the window's thread (the rule
    /// of 15 December 2026): its invokables hand their work to a thread of
    /// the object's own and give a ticket, `has_form` answers from what was
    /// found; the files are read by the functions those threads run. Read
    /// from the source.
    #[test]
    fn pdf_forms_touch_no_file_on_the_window_s_thread() {
        let code = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/pdfforms.rs")).unwrap();
        let invokables = code.split("impl qobject::PdfForms {").nth(1).unwrap().split("\n}\n").next().unwrap();
        for io in ["files::", "std::fs", "chosen::take", "chosen::save", "Persons::load", "bytes_of(", "form_in(", "stamp_of("] {
            assert!(!invokables.contains(io), "{io} on the window's thread");
        }
        let body = |name: &str| invokables.split(&format!("    fn {name}(")).nth(1).unwrap().split("\n    }\n").next().unwrap().to_string();
        for (name, way) in [("form", "self.read(move || form_json("), ("signature_of", "self.read(move || signature_of("), ("signature_from_file", "self.read(move || signature_from_file("), ("fill", "self.write(move || fill_json(")] {
            assert!(body(name).contains(way), "{name} goes through {way}");
        }
        let has = body("has_form");
        assert!(has.contains(".found.lock()") && has.contains(".looks.send("), "answered from what was found, looked at elsewhere");
        let looking = code.split("fn looking(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(looking.contains("look(found, &url, stamp_of, form_in)"), "the file read on the looking thread");
        assert_eq!(invokables.matches("crate::spawn_named(\"pdf-forms ").count(), 3, "three threads of its own");
        // What makes a drawing a signature reads no file: it stays at once.
        assert!(!body("signature_from_drawing").contains("self.read("));
    }
}
