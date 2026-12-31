// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Written letters (docs/letters.md): one Markdown file with a YAML header,
//! kept in the letters' folder beside the PDF Sioul renders from it, in the
//! manner of LaTeX's `lettre` class. A letter of the Letters list like any
//! scan: same states, same folders, same ties (`crate::letters`).
//!
//! - `header`: the source's header, read and written.
//! - `format`: the country formats (France, the United States), as data.
//! - `address`: the address block's lines, and the placeholders.
//! - `typeset`: the four faces, hyphenation, paragraphs broken into lines.
//! - `layout`: the blocks placed on the pages, the window checked by measure.
//! - `pdf`: the pages written as a PDF/A-2b with krilla.
//! - `written`: the written letter as a letter of the list: created, saved, marked as sent.
//! - `attach`: its attachments, PDF pages and pictures printed after it.
//!
//! One function (`render`) takes a source and what it refers to (the
//! household's profile, today's date, its attachments' bytes), and gives the
//! PDF, its pages, where each block was placed and the remarks. It reads no
//! clock and no file: the
//! same source gives the same bytes, so that two devices rendering one draft
//! never disagree in the sharing. The window, the command line and the
//! agents' server all call it. Nothing here ever blocks an export: every
//! check is a remark of one line.

pub mod address;
pub mod attach;
pub mod format;
pub mod header;
pub mod layout;
pub mod own;
pub mod pdf;
pub mod typeset;
pub mod written;

#[cfg(test)]
mod attach_tests;
#[cfg(test)]
mod tests;

/// The shape (`Header::shape`) of a page rather than a letter: its head, its title and its body, with
/// no address in a window, no greeting, no closing and no room for a pen.
pub const PAGE: &str = "page";

pub use attach::{Attached, Attachment, NoAttached};
pub use format::{Envelope, Format};
pub use header::{Header, HeaderError, Recipient, Sender};
pub use layout::{Laid, Part, Placed};

use crate::i18n::Translator;
use jiff::civil::Date;

/// The file name's ending of a letter's source; its PDF has the same name with `.pdf`.
pub const SOURCE_EXTENSION: &str = "md";

/// A person's place as the household's profile holds it, for the sender's
/// block: filled by the caller (`Profile`), never read from a file here.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProfileSender {
    /// The name letters write.
    pub name: String,
    /// The place's address on lines as they print, when the profile gives
    /// them so; empty: made from the fields below by the letter's format.
    pub lines: Vec<String>,
    /// The place's own name, printed first ("Office", a school's name).
    pub place_name: String,
    /// The place's address in fields, as the household's records hold it.
    pub street: Vec<String>,
    pub postcode: String,
    /// The place's city, for the date line ("Lyon, le …").
    pub city: String,
    /// The state or region, where the country's addresses carry one.
    pub state: String,
    /// Its country (ISO 3166-1).
    pub country: String,
    pub phone: String,
    pub email: String,
}

/// Where `from: me/home` is looked up: the household's profile (persons'
/// records with places, phones and e-mail addresses), which
/// `persons::Persons` answers. `NoProfile` answers nothing: the sender then
/// comes from what the letter writes out.
pub trait Profile {
    /// The sender block of `person` ("me", or a person's id) at `place` ("home", "work", a label of theirs).
    fn sender(&self, person: &str, place: &str) -> Option<ProfileSender>;

    /// The signature `person` keeps as a picture, which a letter with
    /// `signature_picture: true` draws above the printed name.
    fn signature(&self, _person: &str) -> Option<crate::signature::Signature> {
        None
    }
}

/// No profile: the sender is what the letter writes.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoProfile;

impl Profile for NoProfile {
    fn sender(&self, _: &str, _: &str) -> Option<ProfileSender> {
        None
    }
}

/// What a render needs besides the source.
#[derive(Clone)]
pub struct Context<'a> {
    /// Today, for a letter without a date.
    pub today: Date,
    pub profile: &'a dyn Profile,
    /// The format chosen in Letters ▸ ⚙ (empty: France).
    pub format: String,
    /// The envelope chosen in Letters ▸ ⚙ (empty: the format's own).
    pub envelope: String,
    /// Your own envelopes (Letters ▸ ⚙, `own`), by id.
    pub own_envelopes: std::collections::BTreeMap<String, own::OwnEnvelope>,
    /// What follows the sender's address by default: "phone", "email".
    pub from_shows: Vec<String>,
    /// Where the attachments' bytes come from: beside the letter's source
    /// (`written::Beside`), or none.
    pub attached: &'a dyn Attached,
}

impl<'a> Context<'a> {
    /// The defaults of the design: France, its DL, the e-mail address shown.
    pub fn new(today: Date, profile: &'a dyn Profile) -> Context<'a> {
        Context { today, profile, format: String::new(), envelope: String::new(), own_envelopes: Default::default(), from_shows: vec!["email".into()], attached: &NoAttached }
    }
}

/// One remark on a letter, said in one line; none blocks anything.
#[derive(Debug, Clone, PartialEq)]
pub enum Remark {
    /// The letter has no recipient yet.
    NoRecipient,
    /// Nothing is known of the sender: no profile and nothing written.
    NoSender,
    /// The letter asks for the signature's picture, and the sender keeps none.
    NoSignature,
    /// More address lines than the format allows.
    TooManyLines { lines: usize, most: usize },
    /// An address line longer than the format allows.
    LongLine { line: usize, chars: usize, most: usize },
    /// The address is wider than the envelope's window, even at 9 pt.
    TooWide { line: usize, mm: f32, envelope: String },
    /// The address is taller than the envelope's window, even at 9 pt.
    TooTall { mm: f32, envelope: String },
    /// Which of the format's envelopes the address fits, and by how much the others miss.
    Fits { fits: Vec<String>, misses: Vec<(String, bool, f32)> },
    /// A block other than the address reaches into the window's area.
    IntoWindow { part: Part },
    /// A placeholder Sioul does not know, printed as typed.
    UnknownPlaceholder { name: String },
    /// Something of Markdown version 1 does not print (a table, a picture, a footnote).
    NotPrinted { what: String },
    /// Characters the typeface cannot print, left out.
    Unprintable { chars: String },
    /// A remark on one recipient's copy, when there are several.
    For { name: String, remark: Box<Remark> },
    /// A date that does not read; today's is printed.
    BadDate { text: String },
    /// A format Sioul has no file for; France's is used.
    UnknownFormat { id: String },
    /// An envelope the format does not know; the format's own is used.
    UnknownEnvelope { id: String },
    /// An attachment the header lists is not beside the letter.
    AttachmentMissing { file: String },
    /// An attachment that does not open as a PDF or a picture; left out.
    AttachmentUnread { file: String },
    /// Pages of an attached PDF (from 1) whose size (`size`: "letter", "216 × 356 mm") is not the letter's `paper`; they keep their own.
    AttachmentSize { file: String, pages: Vec<usize>, size: String, paper: String },
    /// Pages chosen beyond an attached PDF's last (`last`), up to `named`.
    AttachmentPagesBeyond { file: String, last: usize, named: usize },
    /// An attached PDF with filled fields, notes or stamps, which do not print.
    AttachmentAnnotations { file: String },
    /// A TIFF picture, which is not printed.
    AttachmentTiff { file: String },
}

impl Remark {
    /// Its id, stable for agents and tests.
    pub fn id(&self) -> &'static str {
        match self {
            Remark::NoRecipient => "no-recipient",
            Remark::NoSender => "no-sender",
            Remark::NoSignature => "no-signature",
            Remark::TooManyLines { .. } => "too-many-lines",
            Remark::LongLine { .. } => "long-line",
            Remark::TooWide { .. } => "too-wide",
            Remark::TooTall { .. } => "too-tall",
            Remark::Fits { .. } => "fits",
            Remark::IntoWindow { .. } => "into-window",
            Remark::UnknownPlaceholder { .. } => "unknown-placeholder",
            Remark::NotPrinted { .. } => "not-printed",
            Remark::Unprintable { .. } => "unprintable",
            Remark::BadDate { .. } => "bad-date",
            Remark::UnknownFormat { .. } => "unknown-format",
            Remark::UnknownEnvelope { .. } => "unknown-envelope",
            Remark::For { remark, .. } => remark.id(),
            Remark::AttachmentMissing { .. } => "attachment-missing",
            Remark::AttachmentUnread { .. } => "attachment-unread",
            Remark::AttachmentSize { .. } => "attachment-size",
            Remark::AttachmentPagesBeyond { .. } => "attachment-pages-beyond",
            Remark::AttachmentAnnotations { .. } => "attachment-annotations",
            Remark::AttachmentTiff { .. } => "attachment-tiff",
        }
    }

    /// Whether it is about the recipient's address, not the letter.
    fn of_an_address(&self) -> bool {
        matches!(self, Remark::TooManyLines { .. } | Remark::LongLine { .. } | Remark::TooWide { .. } | Remark::TooTall { .. } | Remark::Fits { .. })
    }

    /// Its line in the person's words.
    pub fn say(&self, tr: &Translator) -> String {
        let mut args = crate::i18n::args();
        let mm = |v: f32| format!("{}", (v * 10.0).ceil() / 10.0);
        let id = match self {
            Remark::For { name, remark } => {
                args.set("name", name.clone());
                args.set("remark", remark.say(tr));
                "letter-remark-for"
            }
            Remark::NoRecipient => "letter-remark-no-recipient",
            Remark::NoSender => "letter-remark-no-sender",
            Remark::NoSignature => "letter-remark-no-signature",
            Remark::TooManyLines { lines, most } => {
                args.set("lines", *lines as i64);
                args.set("most", *most as i64);
                "letter-remark-too-many-lines"
            }
            Remark::LongLine { line, chars, most } => {
                args.set("line", *line as i64);
                args.set("chars", *chars as i64);
                args.set("most", *most as i64);
                "letter-remark-long-line"
            }
            Remark::TooWide { line, mm: by, envelope } => {
                args.set("line", *line as i64);
                args.set("mm", mm(*by));
                args.set("envelope", envelope.clone());
                "letter-remark-too-wide"
            }
            Remark::TooTall { mm: by, envelope } => {
                args.set("mm", mm(*by));
                args.set("envelope", envelope.clone());
                "letter-remark-too-tall"
            }
            Remark::Fits { fits, misses } => {
                let mut said: Vec<String> = fits
                    .iter()
                    .map(|e| {
                        let mut a = crate::i18n::args();
                        a.set("envelope", e.clone());
                        tr.text("letter-remark-fits", Some(&a))
                    })
                    .collect();
                for (envelope, wide, by) in misses {
                    let mut a = crate::i18n::args();
                    a.set("envelope", envelope.clone());
                    a.set("mm", mm(*by));
                    said.push(tr.text(if *wide { "letter-remark-misses-wide" } else { "letter-remark-misses-tall" }, Some(&a)));
                }
                return said.join(" ");
            }
            Remark::IntoWindow { part } => {
                args.set("part", tr.text(&format!("letter-part-{}", part.id()), None));
                "letter-remark-into-window"
            }
            Remark::UnknownPlaceholder { name } => {
                args.set("name", format!("{{{name}}}"));
                "letter-remark-unknown-placeholder"
            }
            Remark::NotPrinted { what } => {
                args.set("what", tr.text(&format!("letter-unprinted-{what}"), None));
                "letter-remark-not-printed"
            }
            Remark::Unprintable { chars } => {
                args.set("chars", chars.clone());
                "letter-remark-unprintable"
            }
            Remark::BadDate { text } => {
                args.set("text", text.clone());
                "letter-remark-bad-date"
            }
            Remark::UnknownFormat { id } => {
                args.set("id", id.clone());
                "letter-remark-unknown-format"
            }
            Remark::UnknownEnvelope { id } => {
                args.set("id", id.clone());
                "letter-remark-unknown-envelope"
            }
            Remark::AttachmentMissing { file } => {
                args.set("file", file.clone());
                "letter-remark-attachment-missing"
            }
            Remark::AttachmentUnread { file } => {
                args.set("file", file.clone());
                "letter-remark-attachment-unread"
            }
            Remark::AttachmentSize { file, pages, size, paper } => {
                args.set("file", file.clone());
                args.set("count", pages.len() as i64);
                args.set("pages", attach::pages_words(pages));
                args.set("size", attach::paper_words(size, tr));
                args.set("paper", attach::paper_words(paper, tr));
                "letter-remark-attachment-size"
            }
            Remark::AttachmentPagesBeyond { file, last, .. } => {
                args.set("file", file.clone());
                args.set("last", *last as i64);
                "letter-remark-attachment-pages-beyond"
            }
            Remark::AttachmentAnnotations { file } => {
                args.set("file", file.clone());
                "letter-remark-attachment-annotations"
            }
            Remark::AttachmentTiff { file } => {
                args.set("file", file.clone());
                "letter-remark-attachment-tiff"
            }
        };
        tr.text(id, Some(&args))
    }
}

/// A letter rendered: its PDF, its pages, where each block went, the remarks.
#[derive(Debug, Clone)]
pub struct Rendered {
    pub pdf: Vec<u8>,
    pub pages: usize,
    pub placed: Vec<Placed>,
    pub remarks: Vec<Remark>,
    /// The recipient's block as it printed, and its size in points.
    pub address: Vec<String>,
    pub address_size: f32,
    /// Its attachments as they were read, in the header's order.
    pub attachments: Vec<attach::Listed>,
    /// The letter's paper: "a4", "letter".
    pub paper: String,
}

/// Why a source gives no letter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// No header, or one without `letter:`.
    NotALetter,
    /// A header that does not read: the line and why.
    Header(HeaderError),
    /// The PDF could not be written.
    Pdf(String),
}

impl std::fmt::Display for Unread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Unread::NotALetter => write!(f, "not a letter: its header has no “letter: 1”"),
            Unread::Header(e) => write!(f, "its header does not read, {e}"),
            Unread::Pdf(e) => write!(f, "its PDF could not be written: {e}"),
        }
    }
}

/// A source laid out on pages, without its PDF.
pub fn lay_out(source: &str, context: &Context) -> Result<Laid, Unread> {
    let (header, body) = header::parse(source).map_err(Unread::Header)?.ok_or(Unread::NotALetter)?;
    let fonts = typeset::Fonts::load().map_err(Unread::Pdf)?;
    Ok(layout::lay_out(&header, &body, context, &fonts))
}

/// A source rendered: its PDF (a PDF/A-2b unless another PDF's pages are
/// attached), its pages (its attachments' included), its placed blocks, its
/// remarks (its attachments' after the letter's own).
pub fn render(source: &str, context: &Context) -> Result<Rendered, Unread> {
    let (header, body) = header::parse(source).map_err(Unread::Header)?.ok_or(Unread::NotALetter)?;
    let fonts = typeset::Fonts::load().map_err(Unread::Pdf)?;
    let mut laid = layout::lay_out(&header, &body, context, &fonts);
    let paper = (laid.paper.0 / layout::PT_PER_MM, laid.paper.1 / layout::PT_PER_MM);
    let plan = attach::plan(&header.attachments, paper, context.attached);
    let pdf = pdf::write(&laid, &fonts, &plan).map_err(Unread::Pdf)?;
    laid.remarks.extend(plan.remarks.iter().cloned());
    Ok(Rendered { pdf, pages: laid.pages.len() + plan.sheets.len() * laid.copies.len(), placed: laid.placed, remarks: laid.remarks, address: laid.address, address_size: laid.address_size, attachments: plan.listed, paper: attach::paper_of(paper).unwrap_or("a4").to_string() })
}

/// The paper a header prints on: its own, else its format's ("a4", "letter").
pub fn paper_of(header: &Header, context: &Context) -> String {
    if !header.paper.trim().is_empty() { header.paper.trim().to_lowercase() } else { format_of(header, context).paper.clone() }
}

impl ProfileSender {
    /// The place's lines as they print in `format`: as the profile gives
    /// them, else its name, then its address set by the format's rules, its
    /// country named when it is not the format's own.
    pub fn lines_in(&self, format: &Format, language: &str) -> Vec<String> {
        if !self.lines.is_empty() {
            return self.lines.clone();
        }
        let mut out: Vec<String> = Some(self.place_name.trim().to_string()).filter(|n| !n.is_empty()).into_iter().collect();
        out.extend(address::from_fields(&self.street, &self.postcode, &self.city, &self.state, &self.country, &format.country, language, format));
        out
    }
}

/// The format a header names, else the context's, else France's.
pub fn format_of(header: &Header, context: &Context) -> Format {
    let wanted = if !header.format.is_empty() { header.format.clone() } else if !context.format.is_empty() { context.format.clone() } else { "fr".to_string() };
    format::get(&wanted).or_else(|| format::get("fr")).unwrap_or_default()
}

/// The day a letter's header says, or today's; None with a date that does not read.
pub fn date_of(header: &Header, today: Date) -> (Date, Option<Remark>) {
    let text = header.date.trim();
    if text.is_empty() {
        return (today, None);
    }
    match text.get(..10).and_then(|t| t.parse::<Date>().ok()) {
        Some(day) => (day, None),
        None => (today, Some(Remark::BadDate { text: text.to_string() })),
    }
}

/// A written letter's file name, without its ending: its day, then its
/// recipient's name made plain ("2026-12-12 caisse-des-eaux-du-val").
pub fn file_stem(header: &Header, day: Date) -> String {
    let name = header.to.first().map(|r| if r.name.trim().is_empty() { r.attention.clone() } else { r.name.clone() }).unwrap_or_default();
    if name.chars().all(|c| !c.is_alphanumeric()) {
        return format!("{day} letter");
    }
    format!("{day} {}", crate::projects::new_id(&name, &[]))
}

/// A new letter's id, as a scan's: its day, then eight hexadecimal digits
/// from what makes it unique here (`seed`: the file's name and the time).
pub fn new_id(day: Date, seed: &str) -> String {
    format!("{day}-{:08x}", seed.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193)))
}

/// The header written out for sending: whatever was still taken from the
/// profile (the sender's name, address, phone, e-mail; the place on the
/// date line; the date) written into it, and the sending recorded. A draft
/// follows a change of the profile; a sent letter keeps what it left with.
pub fn written_out(header: &Header, context: &Context, sent: Date, how: &str, tracking: &str) -> Header {
    let mut h = header.clone();
    let (day, _) = date_of(header, sent);
    if h.date.trim().is_empty() {
        h.date = day.to_string();
    }
    if let Some(found) = context.profile.sender(if h.from.person.is_empty() { "me" } else { &h.from.person }, if h.from.place.is_empty() { "home" } else { &h.from.place }) {
        if h.from.person.is_empty() {
            h.from.person = "me".into();
        }
        if h.from.place.is_empty() {
            h.from.place = "home".into();
        }
        if h.from.name.trim().is_empty() {
            h.from.name = found.name.clone();
        }
        if h.from.address.trim().is_empty() {
            let format = format_of(header, context);
            let language = if header.language.is_empty() { format.language.clone() } else { header.language.clone() };
            h.from.address = found.lines_in(&format, &language).join("\n");
        }
        if h.from.phone.trim().is_empty() {
            h.from.phone = found.phone.clone();
        }
        if h.from.email.trim().is_empty() {
            h.from.email = found.email.clone();
        }
        if h.place.trim().is_empty() {
            h.place = found.city.clone();
        }
    }
    h.sent = sent.to_string();
    h.how = how.trim().to_string();
    h.tracking = tracking.trim().to_string();
    h
}
