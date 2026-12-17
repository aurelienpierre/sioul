// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! PDF forms (docs/pdf-forms.md): the fields of a form read, filled, and
//! the copy written, with a signature placed where asked and, on request,
//! the fields drawn into the pages (flattened).
//!
//! **What is read**: an AcroForm, the forms PDF itself defines (ISO 32000,
//! 12.7): texts (one line, several lines, boxes of one letter each, a date
//! when the field's format script says so), boxes to tick, buttons of a
//! choice, lists, signature fields. Each field has its whole name
//! ("identity.name"), its label when the form gives one, its value, its
//! choices, its marks (read-only, required) and the places of its widgets,
//! in millimetres from the top-left corner of the page as it shows (`Place`).
//! An XFA form, Adobe's other kind, which only Acrobat draws, is said as
//! such (`Xfa`): one with no AcroForm fields cannot be filled here; one with
//! both is filled through its fields, and the copy loses its XFA part, so
//! that every reader shows the same values.
//!
//! **What is written**: the original's bytes, untouched, then an update at
//! their end (ISO 32000, 7.5.6): the fields changed, their appearance drawn
//! by Sioul in Helvetica (`draw`) and readers asked to draw them again with
//! the form's own fonts (`NeedAppearances`), the signature as a picture
//! (`stamp`), and when flattened, each field's appearance drawn into its page
//! and the fields taken out. A digital signature already in the form stays
//! valid for what it signed. A form encrypted with no password to open
//! (filling allowed, changes not) is filled and keeps its encryption; one
//! that needs a password to open is said (`Problem::Password`). A file whose
//! cross-reference table had to be rebuilt is written anew, whole, first.
//!
//! The file is read with lopdf, its streams bounded (`LARGEST_STREAM`), so
//! that a form from anywhere is read without trusting it.

mod draw;
mod fill;
#[cfg(any(test, feature = "test-hooks"))]
pub mod sample;
#[cfg(test)]
mod tests;

pub use fill::{Fill, Given, SignAt, Signing, fill};

use lopdf::{Dictionary, Document, LoadOptions, Object, ObjectId};
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};

/// The most a stream of the form may inflate to while it is read: 64 MB.
pub const LARGEST_STREAM: usize = 64 << 20;
/// Points in a millimetre (72 points an inch).
pub const POINTS_PER_MM: f32 = 72.0 / 25.4;

/// A form as read.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Form {
    pub pages: Vec<Page>,
    pub fields: Vec<Field>,
    pub xfa: Xfa,
    /// Encrypted with no password to open (restrictions only): the copy keeps the encryption.
    pub encrypted: bool,
    /// A field is signed digitally already: the copy keeps that signature valid for what it signed.
    pub signed: bool,
}

/// A page's size as it shows, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Page {
    pub number: u32,
    pub width: f32,
    pub height: f32,
}

/// Whether the form is an XFA form, Adobe's other kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Xfa {
    /// An AcroForm alone.
    None,
    /// XFA and AcroForm fields both: filled through the fields, the copy loses the XFA part.
    Both,
    /// XFA alone (or drawn by Acrobat alone): it cannot be filled here.
    Only,
}

/// What a field is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Text,
    /// A text whose format script says a date (`AFDate_FormatEx`): `date_format` says how it is written.
    Date,
    /// Hidden as it is typed: filled like a text.
    Password,
    /// A box to tick.
    Check,
    /// Buttons of which one is chosen.
    Radio,
    /// A drop-down list (`editable` when another text may be typed).
    Choice,
    /// A list shown whole (`multiple` when several may be chosen).
    List,
    /// A place to sign: a picture of a signature goes there.
    Signature,
    /// A button that does something in Acrobat: nothing to fill.
    Button,
    /// A file to attach in Acrobat: nothing Sioul fills.
    File,
}

/// One choice of a field: its value as the file keeps it, and its label as the form shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

/// Where a field shows: its page (from 1), and its box in millimetres
/// from the page's top-left corner as the page shows.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Place {
    pub page: u32,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// A field of a form.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Field {
    /// Its whole name, its parents' first ("identity.name"): how it is filled.
    pub name: String,
    /// What the form calls it for people (its tooltip, `/TU`); "" when it says nothing.
    pub label: String,
    pub kind: Kind,
    /// Its value: a text as written, a list's or a choice's value, a box's
    /// or a button's state ("" when none is ticked or chosen).
    pub value: String,
    /// The values chosen in a list where several may be (`multiple`).
    pub values: Vec<String>,
    /// The choices of a list, a drop-down, buttons, a box (its "on" state).
    pub options: Vec<Choice>,
    pub multiline: bool,
    /// A box for each letter (`max_len` of them).
    pub comb: bool,
    /// The most letters it takes; 0 for no limit.
    pub max_len: u32,
    pub read_only: bool,
    pub required: bool,
    /// Several values may be chosen (a list).
    pub multiple: bool,
    /// Another text may be typed (a drop-down).
    pub editable: bool,
    /// How a date is written ("dd/mm/yyyy"), for a date; "" otherwise.
    pub date_format: String,
    pub places: Vec<Place>,
}

/// What stops a form being read or filled.
#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    /// Not a PDF that can be read.
    NotPdf(String),
    /// It needs a password to open.
    Password,
    /// An XFA form with no fields: Acrobat alone fills it.
    XfaOnly,
    /// Nothing asked: no value, no signature, no flattening.
    Nothing,
    /// No field of that name.
    NoField(String),
    /// A field that is read-only, or that Sioul cannot change.
    ReadOnly(String),
    /// A value that is none of the field's choices.
    NotAChoice { field: String, given: String, choices: Vec<String> },
    /// Longer than the field takes.
    TooLong { field: String, most: u32 },
    /// A value of the wrong kind (a list for a text, a value for a button).
    WrongValue { field: String },
    /// A signature field signed digitally already.
    Signed(String),
    /// No such page.
    NoPage(u32),
    /// A place outside its page, or of no size.
    BadPlace,
    /// The copy could not be written.
    NotWritten(String),
}

impl std::fmt::Display for Problem {
    /// In English, for agents and logs; the window says each in the person's language.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Problem::NotPdf(why) => write!(f, "This file cannot be read as a PDF ({why})."),
            Problem::Password => write!(f, "This PDF needs a password to open: Sioul cannot fill it."),
            Problem::XfaOnly => write!(f, "This form is an XFA form: Sioul cannot fill it. Open it in Adobe Acrobat Reader, or print it and fill it by hand."),
            Problem::Nothing => write!(f, "Nothing to do: give values, a signature or flatten."),
            Problem::NoField(name) => write!(f, "The form has no field “{name}”: pdf_form lists its fields."),
            Problem::ReadOnly(name) => write!(f, "The field “{name}” is read-only."),
            Problem::NotAChoice { field, given, choices } => write!(f, "“{given}” is none of the choices of “{field}”: {}.", choices.join(", ")),
            Problem::TooLong { field, most } => write!(f, "The field “{field}” takes at most {most} characters."),
            Problem::WrongValue { field } => write!(f, "The field “{field}” does not take a value of this kind."),
            Problem::Signed(name) => write!(f, "The field “{name}” is signed digitally already."),
            Problem::NoPage(page) => write!(f, "The form has no page {page}."),
            Problem::BadPlace => write!(f, "This place is outside its page, or of no size."),
            Problem::NotWritten(why) => write!(f, "The filled copy could not be written ({why})."),
        }
    }
}

/// A page's box as it shows (its crop box, else its media box) and how it
/// is turned (`/Rotate`, 0, 90, 180 or 270 degrees clockwise).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PageBox {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub rotate: i64,
}

impl PageBox {
    /// Its size as it shows, in points.
    pub fn size(&self) -> (f32, f32) {
        let (w, h) = (self.x1 - self.x0, self.y1 - self.y0);
        if self.rotate % 180 == 90 { (h, w) } else { (w, h) }
    }

    /// A point of the page's space, from the top-left corner as the page shows (points, y down).
    pub fn to_shown(&self, x: f32, y: f32) -> (f32, f32) {
        match self.rotate {
            90 => (y - self.y0, x - self.x0),
            180 => (self.x1 - x, y - self.y0),
            270 => (self.y1 - y, self.x1 - x),
            _ => (x - self.x0, self.y1 - y),
        }
    }

    /// A point as the page shows it (points from its top-left corner, y down), in the page's space.
    pub fn to_page(&self, x: f32, y: f32) -> (f32, f32) {
        match self.rotate {
            90 => (self.x0 + y, self.y0 + x),
            180 => (self.x1 - x, self.y0 + y),
            270 => (self.x1 - y, self.y1 - x),
            _ => (self.x0 + x, self.y1 - y),
        }
    }

    /// A rectangle of the page's space as it shows: its top-left corner and size, in points.
    pub fn shown_box(&self, rect: [f32; 4]) -> (f32, f32, f32, f32) {
        let (ax, ay) = self.to_shown(rect[0], rect[1]);
        let (bx, by) = self.to_shown(rect[2], rect[3]);
        (ax.min(bx), ay.min(by), (ax - bx).abs(), (ay - by).abs())
    }
}

/// A widget of a field, as read: where it is, and what it shows.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Widget {
    /// None: written inside another object, never changed here.
    pub id: Option<ObjectId>,
    pub page: Option<(u32, ObjectId)>,
    /// Its rectangle in the page's space, lower-left then upper-right.
    pub rect: [f32; 4],
    /// A box's or a button's "on" state: the name of its appearance other than Off.
    pub on: Option<String>,
    /// Its turn (`/MK /R`), in degrees.
    pub rotation: i64,
    /// Hidden, or never shown on a screen.
    pub hidden: bool,
    /// It has an appearance of its own already (`/AP`).
    pub drawn: bool,
}

/// A field as read, with where it lives in the file.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Node {
    pub field: Field,
    /// The field's own object; None when written inside another (never changed here).
    pub id: Option<ObjectId>,
    pub widgets: Vec<Widget>,
    /// Its default appearance (`/DA`, its own, a parent's or the form's).
    pub da: String,
    /// Its alignment (`/Q`): 0 left, 1 centred, 2 right.
    pub quadding: i64,
}

/// What a field takes from its parents and the form when it does not say it.
#[derive(Debug, Clone, Default)]
struct Inherited {
    kind: Option<Vec<u8>>,
    flags: Option<i64>,
    value: Option<Object>,
    da: Option<String>,
    quadding: Option<i64>,
    max_len: Option<i64>,
    options: Option<Object>,
}

/// A form read whole, for filling: the file (made whole first when its
/// table had to be rebuilt), the document, its fields and pages.
pub(crate) struct Opened {
    pub bytes: Vec<u8>,
    pub doc: Document,
    pub nodes: Vec<Node>,
    pub pages: BTreeMap<u32, (ObjectId, PageBox)>,
    pub xfa: Xfa,
    pub catalog: ObjectId,
    pub encrypted: bool,
}

/// The fields of a PDF form, its pages and whether it is XFA.
pub fn read(bytes: &[u8]) -> Result<Form, Problem> {
    let opened = open(bytes)?;
    let pages = opened
        .pages
        .iter()
        .map(|(number, (_, b))| {
            let (w, h) = b.size();
            Page { number: *number, width: w / POINTS_PER_MM, height: h / POINTS_PER_MM }
        })
        .collect();
    let signed = opened.nodes.iter().any(|n| n.field.kind == Kind::Signature && n.field.value == SIGNED);
    Ok(Form { pages, fields: opened.nodes.into_iter().map(|n| n.field).collect(), xfa: opened.xfa, encrypted: opened.encrypted, signed })
}

/// What a signature field signed digitally says as its value.
pub const SIGNED: &str = "signed";

/// Whether these bytes look like a PDF form worth offering to fill: a PDF
/// whose catalog names an AcroForm with fields, or an XFA form (said as
/// such). Cheap: the window asks it of each PDF it shows.
pub fn has_form(bytes: &[u8]) -> bool {
    // A form's catalog names `/AcroForm`, in clear even when the file is
    // encrypted, unless it is packed in a compressed object stream: a file
    // with neither is read no further.
    let holds = |word: &[u8]| bytes.windows(word.len()).any(|w| w == word);
    if !holds(b"/AcroForm".as_slice()) && !holds(b"/ObjStm".as_slice()) {
        return false;
    }
    read(bytes).is_ok_and(|form| !form.fields.is_empty() || form.xfa != Xfa::None)
}

/// The file read: from its header on (a file with bytes before "%PDF-" is
/// read from there), a document whose table had to be rebuilt written anew
/// and read again, so that an update can follow it.
pub(crate) fn open(bytes: &[u8]) -> Result<Opened, Problem> {
    let start = bytes.windows(5).position(|w| w == b"%PDF-").ok_or_else(|| Problem::NotPdf("no PDF header".into()))?;
    let bytes = &bytes[start..];
    let doc = load(bytes)?;
    // Any repair (an offset corrected, the table rebuilt): the update could not
    // point back at a table readers trust.
    let rebuilt = doc.xref_recovery.is_some() || doc.xref_start == 0;
    let (bytes, doc) = if rebuilt {
        let mut doc = doc;
        let mut whole = Vec::new();
        doc.save_to(&mut whole).map_err(|e| Problem::NotPdf(e.to_string()))?;
        let again = load(&whole)?;
        (whole, again)
    } else {
        (bytes.to_vec(), doc)
    };
    let catalog = doc.trailer.get(b"Root").and_then(Object::as_reference).map_err(|_| Problem::NotPdf("no catalog".into()))?;
    let pages = page_boxes(&doc);
    let nodes = fields(&doc, &pages);
    let xfa = xfa_of(&doc, &nodes);
    let encrypted = doc.encryption_state.is_some();
    Ok(Opened { bytes, doc, nodes, pages, xfa, catalog, encrypted })
}

fn load(bytes: &[u8]) -> Result<Document, Problem> {
    let options = LoadOptions { max_decompressed_size: Some(LARGEST_STREAM), ..LoadOptions::default() };
    match Document::load_mem_with_options(bytes, options) {
        Ok(doc) if doc.is_encrypted() => Err(Problem::Password),
        Ok(doc) => Ok(doc),
        Err(lopdf::Error::InvalidPassword) => Err(Problem::Password),
        Err(e) => Err(Problem::NotPdf(e.to_string())),
    }
}

/// The object behind references (at most 32), or Null when one leads nowhere.
pub(crate) fn resolve<'a>(doc: &'a Document, object: &'a Object) -> &'a Object {
    doc.dereference(object).map(|(_, o)| o).unwrap_or(&NULL)
}

pub(crate) static NULL: Object = Object::Null;

/// A dictionary, or a stream's.
pub(crate) fn dict_of<'a>(doc: &'a Document, object: &'a Object) -> Option<&'a Dictionary> {
    match resolve(doc, object) {
        Object::Dictionary(d) => Some(d),
        Object::Stream(s) => Some(&s.dict),
        _ => None,
    }
}

/// A key's value, references followed.
pub(crate) fn entry<'a>(doc: &'a Document, dict: &'a Dictionary, key: &[u8]) -> Option<&'a Object> {
    dict.get(key).ok().map(|o| resolve(doc, o)).filter(|o| !o.is_null())
}

pub(crate) fn number(object: &Object) -> Option<f32> {
    object.as_float().ok()
}

pub(crate) fn name_of(object: &Object) -> Option<String> {
    object.as_name().ok().map(|n| String::from_utf8_lossy(n).into_owned())
}

/// A text string (PDFDocEncoding, UTF-16 or UTF-8 with its mark), or a stream's text.
pub(crate) fn text(object: &Object) -> Option<String> {
    match object {
        Object::String(..) => lopdf::decode_text_string(object).ok().or_else(|| object.as_str().ok().map(|b| String::from_utf8_lossy(b).into_owned())),
        Object::Stream(s) => s.get_plain_content_with_limit(1 << 20).ok().map(|b| String::from_utf8_lossy(&b).into_owned()),
        Object::Name(n) => Some(String::from_utf8_lossy(n).into_owned()),
        _ => None,
    }
}

/// A rectangle, lower-left then upper-right.
pub(crate) fn rect(doc: &Document, object: &Object) -> Option<[f32; 4]> {
    let list = resolve(doc, object).as_array().ok()?;
    let v: Vec<f32> = list.iter().filter_map(|o| number(resolve(doc, o))).collect();
    (v.len() == 4).then(|| [v[0].min(v[2]), v[1].min(v[3]), v[0].max(v[2]), v[1].max(v[3])])
}

/// Each page's number (from 1), object and box, its box and turn as its parents give them when it does not say.
fn page_boxes(doc: &Document) -> BTreeMap<u32, (ObjectId, PageBox)> {
    doc.get_pages()
        .into_iter()
        .map(|(number, id)| {
            let mut found: [Option<[f32; 4]>; 2] = [None, None];
            let mut rotate: Option<i64> = None;
            let mut at = doc.get_dictionary(id).ok();
            for _ in 0..32 {
                let Some(dict) = at else { break };
                for (i, key) in [b"CropBox".as_slice(), b"MediaBox"].into_iter().enumerate() {
                    if found[i].is_none() {
                        found[i] = dict.get(key).ok().and_then(|o| rect(doc, o));
                    }
                }
                if rotate.is_none() {
                    rotate = entry(doc, dict, b"Rotate").and_then(|o| o.as_i64().ok());
                }
                at = entry(doc, dict, b"Parent").and_then(|o| match o {
                    Object::Dictionary(d) => Some(d),
                    _ => None,
                });
            }
            // A4 when the page says nothing (never in a valid file).
            let [x0, y0, x1, y1] = found[0].or(found[1]).unwrap_or([0.0, 0.0, 595.28, 841.89]);
            let rotate = rotate.unwrap_or(0).rem_euclid(360) / 90 * 90;
            (number, (id, PageBox { x0, y0, x1, y1, rotate }))
        })
        .collect()
}

/// Whether the form is XFA: its AcroForm holds an XFA part, or its
/// catalog says that only Acrobat can draw it (`NeedsRendering`).
fn xfa_of(doc: &Document, nodes: &[Node]) -> Xfa {
    let Ok(catalog) = doc.catalog() else { return Xfa::None };
    let rendered = entry(doc, catalog, b"NeedsRendering").and_then(|o| o.as_bool().ok()).unwrap_or(false);
    let xfa = entry(doc, catalog, b"AcroForm").and_then(|o| dict_of(doc, o)).is_some_and(|form| form.has(b"XFA"));
    let fillable = nodes.iter().any(|n| !n.field.read_only && !n.widgets.is_empty());
    match (xfa || rendered, fillable && !rendered) {
        (false, _) => Xfa::None,
        (true, true) => Xfa::Both,
        (true, false) => Xfa::Only,
    }
}

/// Every terminal field of the form, in the order of the pages, then of
/// their place on each page (top to bottom, left to right).
fn fields(doc: &Document, pages: &BTreeMap<u32, (ObjectId, PageBox)>) -> Vec<Node> {
    let Ok(catalog) = doc.catalog() else { return Vec::new() };
    let Some(form) = entry(doc, catalog, b"AcroForm").and_then(|o| dict_of(doc, o)) else { return Vec::new() };
    let base = Inherited { da: entry(doc, form, b"DA").and_then(text), quadding: entry(doc, form, b"Q").and_then(|o| o.as_i64().ok()), ..Inherited::default() };
    // Which page each annotation is on, by its object.
    let mut on_page: BTreeMap<ObjectId, (u32, ObjectId)> = BTreeMap::new();
    for (number, (id, _)) in pages {
        let annots = doc.get_dictionary(*id).ok().and_then(|p| entry(doc, p, b"Annots")).and_then(|o| o.as_array().ok());
        for annot in annots.into_iter().flatten() {
            if let Ok(a) = annot.as_reference() {
                on_page.entry(a).or_insert((*number, *id));
            }
        }
    }
    let page_of_id: BTreeMap<ObjectId, u32> = pages.iter().map(|(n, (id, _))| (*id, *n)).collect();
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let roots: Vec<Object> = entry(doc, form, b"Fields").and_then(|o| o.as_array().ok()).cloned().unwrap_or_default();
    let reader = Reader { doc, on_page: &on_page, page_of_id: &page_of_id, pages };
    for root in &roots {
        reader.walk(root, "", &base, 0, &mut seen, &mut out);
    }
    // In the order of the pages, then top to bottom, left to right; a field
    // with no widget last, in the form's order.
    let order = |n: &Node| -> (u32, i64, i64) {
        match n.field.places.first() {
            Some(p) => (p.page, (p.y * 10.0) as i64, (p.x * 10.0) as i64),
            None => (u32::MAX, 0, 0),
        }
    };
    out.sort_by_key(order);
    out
}

/// Reads the field tree.
struct Reader<'a> {
    doc: &'a Document,
    on_page: &'a BTreeMap<ObjectId, (u32, ObjectId)>,
    page_of_id: &'a BTreeMap<ObjectId, u32>,
    pages: &'a BTreeMap<u32, (ObjectId, PageBox)>,
}

/// Field flags (ISO 32000, tables 221, 226, 228, 230).
pub(crate) const READ_ONLY: i64 = 1;
pub(crate) const REQUIRED: i64 = 1 << 1;
pub(crate) const MULTILINE: i64 = 1 << 12;
pub(crate) const PASSWORD: i64 = 1 << 13;
pub(crate) const RADIO: i64 = 1 << 15;
pub(crate) const PUSH: i64 = 1 << 16;
pub(crate) const COMBO: i64 = 1 << 17;
pub(crate) const EDIT: i64 = 1 << 18;
pub(crate) const FILE: i64 = 1 << 20;
pub(crate) const MULTI_SELECT: i64 = 1 << 21;
pub(crate) const COMB: i64 = 1 << 24;

impl Reader<'_> {
    fn walk(&self, at: &Object, parent: &str, inherited: &Inherited, depth: usize, seen: &mut HashSet<ObjectId>, out: &mut Vec<Node>) {
        let doc = self.doc;
        if depth > 32 {
            return;
        }
        if let Ok(id) = at.as_reference()
            && !seen.insert(id)
        {
            return;
        }
        let Some(dict) = dict_of(doc, at) else { return };
        let partial = entry(doc, dict, b"T").and_then(text);
        let name = match (&partial, parent.is_empty()) {
            (Some(p), true) => p.clone(),
            (Some(p), false) => format!("{parent}.{p}"),
            (None, _) => parent.to_string(),
        };
        let here = Inherited {
            kind: entry(doc, dict, b"FT").and_then(|o| o.as_name().ok()).map(<[u8]>::to_vec).or_else(|| inherited.kind.clone()),
            flags: entry(doc, dict, b"Ff").and_then(|o| o.as_i64().ok()).or(inherited.flags),
            value: entry(doc, dict, b"V").cloned().or_else(|| inherited.value.clone()),
            da: entry(doc, dict, b"DA").and_then(text).or_else(|| inherited.da.clone()),
            quadding: entry(doc, dict, b"Q").and_then(|o| o.as_i64().ok()).or(inherited.quadding),
            max_len: entry(doc, dict, b"MaxLen").and_then(|o| o.as_i64().ok()).or(inherited.max_len),
            options: entry(doc, dict, b"Opt").cloned().or_else(|| inherited.options.clone()),
        };
        let kids: Vec<Object> = entry(doc, dict, b"Kids").and_then(|o| o.as_array().ok()).cloned().unwrap_or_default();
        let named_kids: Vec<&Object> = kids.iter().filter(|k| dict_of(doc, k).is_some_and(|d| d.has(b"T"))).collect();
        if !named_kids.is_empty() {
            for kid in named_kids {
                self.walk(kid, &name, &here, depth + 1, seen, out);
            }
            return;
        }
        if name.is_empty() {
            return;
        }
        let widgets: Vec<Widget> = if kids.is_empty() { self.widget(at).into_iter().collect() } else { kids.iter().filter_map(|k| self.widget(k)).collect() };
        out.push(self.node(at, dict, name, &here, widgets));
    }

    /// A widget, when the object is one (an annotation with a rectangle).
    fn widget(&self, at: &Object) -> Option<Widget> {
        let doc = self.doc;
        let dict = dict_of(doc, at)?;
        let rect = dict.get(b"Rect").ok().and_then(|o| rect(doc, o))?;
        let id = at.as_reference().ok();
        let page = id.and_then(|id| self.on_page.get(&id).copied()).or_else(|| {
            let p = dict.get(b"P").ok().and_then(|o| o.as_reference().ok())?;
            self.page_of_id.get(&p).map(|n| (*n, p))
        });
        let appearance = entry(doc, dict, b"AP").and_then(|o| dict_of(doc, o));
        let on = appearance.and_then(|ap| entry(doc, ap, b"N")).and_then(|n| match n {
            Object::Dictionary(states) => states.iter().map(|(k, _)| String::from_utf8_lossy(k).into_owned()).find(|k| k != "Off"),
            _ => None,
        });
        let rotation = entry(doc, dict, b"MK").and_then(|o| dict_of(doc, o)).and_then(|mk| entry(doc, mk, b"R")).and_then(|o| o.as_i64().ok()).unwrap_or(0).rem_euclid(360) / 90 * 90;
        let flags = entry(doc, dict, b"F").and_then(|o| o.as_i64().ok()).unwrap_or(0);
        Some(Widget { id, page, rect, on, rotation, hidden: flags & (2 | 32) != 0, drawn: appearance.is_some() })
    }

    fn node(&self, at: &Object, dict: &Dictionary, name: String, here: &Inherited, widgets: Vec<Widget>) -> Node {
        let doc = self.doc;
        let flags = here.flags.unwrap_or(0);
        let kind = match here.kind.as_deref() {
            Some(b"Tx") if flags & FILE != 0 => Kind::File,
            Some(b"Tx") if flags & PASSWORD != 0 => Kind::Password,
            Some(b"Tx") => Kind::Text,
            Some(b"Btn") if flags & PUSH != 0 => Kind::Button,
            Some(b"Btn") if flags & RADIO != 0 => Kind::Radio,
            Some(b"Btn") => Kind::Check,
            Some(b"Ch") if flags & COMBO != 0 => Kind::Choice,
            Some(b"Ch") => Kind::List,
            Some(b"Sig") => Kind::Signature,
            _ => Kind::Text,
        };
        // A text whose format script writes a date: in its own actions, or its widget's.
        let date_format = if kind == Kind::Text {
            std::iter::once(dict).chain(widgets.first().and_then(|w| w.id).and_then(|id| doc.get_dictionary(id).ok())).find_map(|d| date_format_of(doc, d)).unwrap_or_default()
        } else {
            String::new()
        };
        let kind = if date_format.is_empty() { kind } else { Kind::Date };
        // Choices: a list's (value, label) pairs; a button's "on" states, labelled by `/Opt` when it gives their values.
        let opt: Vec<(String, String)> = here
            .options
            .as_ref()
            .and_then(|o| o.as_array().ok())
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| match resolve(doc, item) {
                        Object::Array(pair) if pair.len() >= 2 => Some((text(resolve(doc, &pair[0]))?, text(resolve(doc, &pair[1]))?)),
                        other => text(other).map(|t| (t.clone(), t)),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let options: Vec<Choice> = match kind {
            Kind::Choice | Kind::List => opt.iter().map(|(v, l)| Choice { value: v.clone(), label: l.clone() }).collect(),
            Kind::Check | Kind::Radio => {
                let mut list: Vec<Choice> = Vec::new();
                for (i, w) in widgets.iter().enumerate() {
                    let Some(on) = &w.on else { continue };
                    if !list.iter().any(|c| &c.value == on) {
                        let label = opt.get(i).map(|(v, _)| v.clone()).unwrap_or_else(|| on.clone());
                        list.push(Choice { value: on.clone(), label });
                    }
                }
                list
            }
            _ => Vec::new(),
        };
        let (value, values) = match (&kind, here.value.as_ref()) {
            (Kind::Check | Kind::Radio, v) => {
                let state = v.and_then(name_of).or_else(|| {
                    // No value said: the state a widget shows.
                    widgets.iter().filter_map(|w| w.id).filter_map(|id| doc.get_dictionary(id).ok()).filter_map(|d| entry(doc, d, b"AS").and_then(name_of)).find(|s| s != "Off")
                });
                (state.filter(|s| s != "Off").unwrap_or_default(), Vec::new())
            }
            (Kind::Signature, Some(_)) => (SIGNED.to_string(), Vec::new()),
            (Kind::List | Kind::Choice, Some(Object::Array(items))) => {
                let all: Vec<String> = items.iter().filter_map(|i| text(resolve(doc, i))).collect();
                (all.first().cloned().unwrap_or_default(), all)
            }
            (_, Some(v)) => (text(v).unwrap_or_default(), Vec::new()),
            (_, None) => (String::new(), Vec::new()),
        };
        let places = widgets
            .iter()
            .filter_map(|w| {
                let (number, _) = w.page?;
                let (_, page) = self.pages.get(&number)?;
                let (x, y, width, height) = page.shown_box(w.rect);
                let mm = |v: f32| (v / POINTS_PER_MM * 10.0).round() / 10.0;
                Some(Place { page: number, x: mm(x), y: mm(y), width: mm(width), height: mm(height) })
            })
            .collect();
        let signed = kind == Kind::Signature && value == SIGNED;
        let field = Field {
            name,
            label: entry(doc, dict, b"TU").and_then(text).unwrap_or_default(),
            kind,
            value,
            values,
            options,
            multiline: kind == Kind::Text && flags & MULTILINE != 0,
            comb: flags & COMB != 0 && here.max_len.is_some_and(|m| m > 0) && matches!(kind, Kind::Text | Kind::Date),
            max_len: here.max_len.and_then(|m| u32::try_from(m).ok()).unwrap_or(0),
            read_only: flags & READ_ONLY != 0 || matches!(kind, Kind::Button | Kind::File) || signed,
            required: flags & REQUIRED != 0,
            multiple: kind == Kind::List && flags & MULTI_SELECT != 0,
            editable: kind == Kind::Choice && flags & EDIT != 0,
            date_format,
            places,
        };
        Node { field, id: at.as_reference().ok(), widgets, da: here.da.clone().unwrap_or_default(), quadding: here.quadding.unwrap_or(0) }
    }
}

/// Whether a path an agent gives leaves the folder it is read from, read
/// the same on every system: rooted (`/`, `\`), with a drive (`C:`,
/// `C:foo`) or a Windows prefix (`\\server\share`, `\\?\`), or climbing
/// out with `..` between either separator. `Path::is_absolute` alone says
/// no to `/etc/hosts` on Windows (it has no drive) and to `C:\x` elsewhere.
/// The same rule as an agent's main note of a project (`names_its_own_place`
/// and `climbs_out`, branch projects-resume).
pub fn leaves_its_folder(path: &str) -> bool {
    use std::path::{Component, Path};
    let path = path.trim();
    let given = Path::new(path);
    let drive = path.as_bytes().get(..2).is_some_and(|b| b[0].is_ascii_alphabetic() && b[1] == b':');
    path.starts_with(['/', '\\'])
        || drive
        || given.has_root()
        || given.is_absolute()
        || given.components().any(|c| matches!(c, Component::Prefix(_) | Component::RootDir | Component::ParentDir))
        || path.split(['/', '\\']).any(|part| part.trim() == "..")
}

/// How a field's format script writes a date (`AFDate_FormatEx("dd/mm/yyyy")`,
/// or one of `AFDate_Format(n)`'s), from its format action (`/AA /F /JS`).
fn date_format_of(doc: &Document, dict: &Dictionary) -> Option<String> {
    let actions = entry(doc, dict, b"AA").and_then(|o| dict_of(doc, o))?;
    let format = entry(doc, actions, b"F")?;
    let script = match format {
        Object::Dictionary(d) => entry(doc, d, b"JS").and_then(text)?,
        _ => return None,
    };
    date_format_in(&script)
}

/// The date format a script names.
pub(crate) fn date_format_in(script: &str) -> Option<String> {
    if let Some(rest) = script.split("AFDate_FormatEx(").nth(1) {
        let quote = rest.trim_start().chars().next()?;
        if quote == '"' || quote == '\'' {
            let inner = rest.trim_start()[1..].split(quote).next()?;
            return (!inner.trim().is_empty()).then(|| inner.to_string());
        }
    }
    if let Some(rest) = script.split("AFDate_Format(").nth(1) {
        let index: usize = rest.split(')').next()?.trim().parse().ok()?;
        // Acrobat's own list (its AForm.js).
        const KNOWN: [&str; 12] = ["m/d", "m/d/yy", "mm/dd/yy", "mm/yy", "d-mmm", "d-mmm-yy", "dd-mmm-yy", "yy-mm-dd", "mmm-yy", "mmmm-yy", "mmm d, yyyy", "mmmm d, yyyy"];
        return KNOWN.get(index).map(|f| f.to_string());
    }
    None
}

/// A day written in a field's date format: "dd/mm/yyyy", "d mmmm yyyy", "yy-mm-dd"…
/// (Acrobat's letters: d, dd, m, mm, mmm, mmmm, yy, yyyy; the rest as it is).
pub fn write_date(day: jiff::civil::Date, format: &str) -> String {
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let month = MONTHS[(day.month() - 1) as usize];
    let mut out = String::new();
    let chars: Vec<char> = format.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let run = chars[i..].iter().take_while(|x| **x == c).count();
        match (c, run) {
            ('d', 1) => out.push_str(&day.day().to_string()),
            ('d', _) => out.push_str(&format!("{:02}", day.day())),
            ('m', 1) => out.push_str(&day.month().to_string()),
            ('m', 2) => out.push_str(&format!("{:02}", day.month())),
            ('m', 3) => out.push_str(&month[..3]),
            ('m', _) => out.push_str(month),
            ('y', 1 | 2) => out.push_str(&format!("{:02}", day.year().rem_euclid(100))),
            ('y', _) => out.push_str(&format!("{:04}", day.year())),
            _ => {
                for _ in 0..run {
                    out.push(c);
                }
            }
        }
        i += run;
    }
    out
}
