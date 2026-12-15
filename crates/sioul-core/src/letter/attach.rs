// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A written letter's attachments (docs/letters.md, "Attachments"): files
//! copied beside the letter's source as `<letter's name>.attached.<name>`,
//! printed after the letter's own pages in the order its header lists them.
//!
//! - A PDF's pages as they are, all of them or those chosen (`pages`), each
//!   checked against the letter's paper: kept at their own size and said, or
//!   scaled whole to the paper, centred, in their own orientation (`fit:
//!   resize`). Annotations (filled fields, notes, stamps) do not carry over
//!   (krilla's `pdf` feature copies a page's content and resources only), so
//!   a PDF that has some is said.
//! - Pictures one per page, or packed on the fewest pages with the pictures
//!   packed beside them (`layout: packed`), always upright: their own
//!   orientation tag applied, then the header's `turn`.
//!
//! Nothing here reads a file: the bytes come through `Attached`, which the
//! caller points at the letter's folder and which answers only plain names
//! (`plain_name`), so that a header written by hand cannot pull another file
//! into a PDF. The plan is pure: the same header and bytes give the same pages.

use super::Remark;
use super::layout::PT_PER_MM;
use crate::i18n::Translator;
use serde::Serialize;

/// What follows a letter's name in its attachments' file names.
pub const INFIX: &str = ".attached.";

/// Picture pages: their margins and the gap between two pictures, in millimetres.
const PICTURE_MARGIN: f32 = 10.0;
const PICTURE_GAP: f32 = 5.0;
/// A picture says its true size when its density is at least this (a scanner's
/// 300 dpi); under it (a camera's 72) its density means nothing.
const TRUE_SIZE_DPI: f32 = 150.0;
/// Two paper sizes are the same within this, in millimetres.
const TOLERANCE: f32 = 2.0;
/// The papers named, portrait, in millimetres.
const PAPERS: &[(&str, f32, f32)] = &[("a4", 210.0, 297.0), ("letter", 215.9, 279.4), ("legal", 215.9, 355.6), ("a5", 148.0, 210.0), ("a3", 297.0, 420.0)];

/// One attachment as the header lists it (docs/letters.md, "Attachments").
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Attachment {
    /// Its name after `<letter's name>.attached.`.
    pub file: String,
    /// Where it was copied from: a path, or a Sioul address. For the record only.
    pub from: String,
    /// A PDF's pages kept, as "3-4" or "1, 3, 5-7"; empty: every page.
    pub pages: String,
    /// A PDF: "resize" scales its pages of another size whole to the
    /// letter's paper; empty: they keep their own size.
    pub fit: String,
    /// A picture: "packed" shares pages with the packed pictures beside it;
    /// empty or "page": one per page.
    pub layout: String,
    /// A picture: turned clockwise by 0, 90, 180 or 270 degrees, over its own orientation tag.
    pub turn: u16,
}

impl Attachment {
    pub fn packed(&self) -> bool {
        self.layout == "packed"
    }

    pub fn resized(&self) -> bool {
        self.fit == "resize"
    }
}

/// Where a letter's attachments are read from: the caller's, beside the
/// letter's source (`written::Beside`). `NoAttached` has none.
pub trait Attached {
    /// The bytes of the attachment listed as `file`; None when it is not there.
    fn bytes(&self, file: &str) -> Option<Vec<u8>>;
}

/// No attachments: a letter laid out alone (a preview of a letter not saved
/// yet, an address checked).
#[derive(Debug, Clone, Copy, Default)]
pub struct NoAttached;

impl Attached for NoAttached {
    fn bytes(&self, _: &str) -> Option<Vec<u8>> {
        None
    }
}

/// The file name of `file` attached to the letter whose files are named `stem`.
pub fn file_name(stem: &str, file: &str) -> String {
    format!("{stem}{INFIX}{file}")
}

/// Whether `file` is a plain name, looked up beside the letter alone: no
/// folder, no climbing out, not hidden, nothing a file name cannot hold.
pub fn plain_name(file: &str) -> bool {
    !file.is_empty() && file.trim() == file && !file.starts_with('.') && !file.chars().any(|c| c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
}

/// A name for a file copied beside a letter, from its own name (a path's
/// last part): what a file name cannot hold replaced, never hidden, never
/// empty, its ending the one its kind has when it had none.
pub fn name_for(original: &str, kind: Kind) -> String {
    let last = original.rsplit(['/', '\\']).next().unwrap_or("");
    let cleaned: String = last.chars().map(|c| if c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|') { '-' } else { c }).collect();
    let mut name = cleaned.trim().trim_start_matches('.').trim().to_string();
    if name.is_empty() {
        name = "attachment".into();
    }
    let has_ending = name.rsplit_once('.').is_some_and(|(stem, ext)| !stem.is_empty() && (1..=5).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric()));
    if !has_ending && !kind.ending().is_empty() {
        name = format!("{name}.{}", kind.ending());
    }
    name
}

/// `name` numbered for a second copy: "form.pdf" gives "form 2.pdf".
pub fn numbered(name: &str, n: usize) -> String {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => format!("{stem} {n}.{ext}"),
        _ => format!("{name} {n}"),
    }
}

/// The line an attachment adds to the enclosures: its name without its ending.
pub fn enclosure_of(file: &str) -> String {
    match file.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && (1..=5).contains(&ext.len()) => stem.to_string(),
        _ => file.to_string(),
    }
}

/// What a file is, by its first bytes (never its name).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Pdf,
    Jpeg,
    Png,
    Gif,
    Webp,
    /// A TIFF picture: krilla does not read it, so it is said and left out.
    Tiff,
    Unknown,
}

impl Kind {
    pub fn of(bytes: &[u8]) -> Kind {
        let head = &bytes[..bytes.len().min(1024)];
        if bytes.starts_with(b"%PDF-") || head.windows(5).any(|w| w == b"%PDF-") {
            Kind::Pdf
        } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Kind::Jpeg
        } else if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
            Kind::Png
        } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
            Kind::Gif
        } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            Kind::Webp
        } else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
            Kind::Tiff
        } else {
            Kind::Unknown
        }
    }

    pub fn is_picture(self) -> bool {
        matches!(self, Kind::Jpeg | Kind::Png | Kind::Gif | Kind::Webp | Kind::Tiff)
    }

    /// The ending a file of this kind gets when its name has none.
    pub fn ending(self) -> &'static str {
        match self {
            Kind::Pdf => "pdf",
            Kind::Jpeg => "jpg",
            Kind::Png => "png",
            Kind::Gif => "gif",
            Kind::Webp => "webp",
            Kind::Tiff => "tif",
            Kind::Unknown => "",
        }
    }
}

/// What a picture's file says of itself: its stored size in pixels, its
/// density in dots per inch when it states one, its orientation tag as a
/// mirror then a clockwise turn (EXIF 1 to 8).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PictureInfo {
    pub width: u32,
    pub height: u32,
    pub dpi: Option<f32>,
    pub mirror: bool,
    pub rotate: u16,
}

/// An EXIF orientation tag as a mirror (left to right, first) then a clockwise turn.
pub fn oriented(tag: u16) -> (bool, u16) {
    match tag {
        2 => (true, 0),
        3 => (false, 180),
        4 => (true, 180),
        5 => (true, 270),
        6 => (false, 90),
        7 => (true, 90),
        8 => (false, 270),
        _ => (false, 0),
    }
}

/// An EXIF block (from its TIFF header): its orientation tag and its horizontal density in dots per inch.
fn exif(t: &[u8]) -> (Option<u16>, Option<f32>) {
    let le = match t.get(..2) {
        Some(b"II") => true,
        Some(b"MM") => false,
        _ => return (None, None),
    };
    let u16_at = |o: usize| t.get(o..o + 2).map(|s| if le { u16::from_le_bytes([s[0], s[1]]) } else { u16::from_be_bytes([s[0], s[1]]) });
    let u32_at = |o: usize| {
        t.get(o..o + 4).map(|s| {
            let a = [s[0], s[1], s[2], s[3]];
            if le { u32::from_le_bytes(a) } else { u32::from_be_bytes(a) }
        })
    };
    let Some(ifd) = u32_at(4).map(|v| v as usize) else { return (None, None) };
    let Some(count) = u16_at(ifd) else { return (None, None) };
    let (mut orientation, mut resolution, mut unit) = (None, None, 2u16);
    for n in 0..usize::from(count) {
        let e = ifd + 2 + n * 12;
        let (Some(tag), Some(short), Some(offset)) = (u16_at(e), u16_at(e + 8), u32_at(e + 8)) else { break };
        match tag {
            0x0112 => orientation = Some(short),
            0x0128 => unit = short,
            0x011A => {
                let o = offset as usize;
                if let (Some(num), Some(den)) = (u32_at(o), u32_at(o + 4))
                    && den > 0
                {
                    resolution = Some(num as f32 / den as f32);
                }
            }
            _ => {}
        }
    }
    (orientation, resolution.map(|r| if unit == 3 { r * 2.54 } else { r }))
}

fn jpeg_info(b: &[u8]) -> Option<PictureInfo> {
    if !b.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut info = PictureInfo::default();
    let (mut jfif_dpi, mut exif_dpi, mut tag) = (None, None, None);
    let mut i = 2;
    while i + 4 <= b.len() {
        if b[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = b[i + 1];
        if marker == 0xFF {
            i += 1;
            continue;
        }
        if marker == 0x01 || (0xD0..=0xD8).contains(&marker) {
            i += 2;
            continue;
        }
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        let length = usize::from(u16::from_be_bytes([b[i + 2], b[i + 3]]));
        if length < 2 || i + 2 + length > b.len() {
            break;
        }
        let segment = &b[i + 4..i + 2 + length];
        match marker {
            0xE0 if segment.starts_with(b"JFIF\0") && segment.len() >= 12 => {
                let x = f32::from(u16::from_be_bytes([segment[8], segment[9]]));
                jfif_dpi = match segment[7] {
                    1 => Some(x),
                    2 => Some(x * 2.54),
                    _ => None,
                };
            }
            0xE1 if segment.starts_with(b"Exif\0\0") => {
                let (o, d) = exif(&segment[6..]);
                tag = o;
                exif_dpi = d;
            }
            0xC0..=0xCF if !matches!(marker, 0xC4 | 0xC8 | 0xCC) && segment.len() >= 5 => {
                info.height = u32::from(u16::from_be_bytes([segment[1], segment[2]]));
                info.width = u32::from(u16::from_be_bytes([segment[3], segment[4]]));
            }
            _ => {}
        }
        i += 2 + length;
    }
    info.dpi = jfif_dpi.or(exif_dpi).filter(|d| *d > 0.0);
    (info.mirror, info.rotate) = oriented(tag.unwrap_or(1));
    (info.width > 0 && info.height > 0).then_some(info)
}

fn png_info(b: &[u8]) -> Option<PictureInfo> {
    if Kind::of(b) != Kind::Png {
        return None;
    }
    let be = |o: usize| b.get(o..o + 4).map(|s| u32::from_be_bytes([s[0], s[1], s[2], s[3]]));
    let mut info = PictureInfo { width: be(16)?, height: be(20)?, ..PictureInfo::default() };
    let mut i = 8usize;
    while let (Some(length), Some(chunk)) = (be(i), b.get(i + 4..i + 8)) {
        if chunk == b"pHYs"
            && let (Some(x), Some(&unit)) = (be(i + 8), b.get(i + 16))
            && unit == 1
            && x > 0
        {
            info.dpi = Some(x as f32 * 0.0254);
        }
        if chunk == b"IDAT" || chunk == b"IEND" {
            break;
        }
        i = i.checked_add(12 + length as usize)?;
    }
    (info.width > 0 && info.height > 0).then_some(info)
}

/// A picture's own words about itself; None when it does not read.
pub fn picture_info(kind: Kind, bytes: &[u8]) -> Option<PictureInfo> {
    let sized = |(width, height): (u32, u32)| PictureInfo { width, height, ..PictureInfo::default() };
    match kind {
        Kind::Jpeg => jpeg_info(bytes),
        Kind::Png => png_info(bytes),
        Kind::Gif => krilla::image::Image::from_gif(krilla::Data::from(bytes.to_vec()), false).ok().map(|i| sized(i.size())),
        Kind::Webp => krilla::image::Image::from_webp(krilla::Data::from(bytes.to_vec()), false).ok().map(|i| sized(i.size())),
        _ => None,
    }
    .filter(|i| i.width > 0 && i.height > 0)
}

/// The turn to write for a picture from Tesseract's orientation answer
/// (`Rotate: N`, the clockwise turn that makes the stored pixels upright;
/// Tesseract reads the pixels and ignores the tag): that turn less the
/// picture's own tag, which the render applies first.
pub fn turn_from_osd(rotate: u16, bytes: &[u8]) -> u16 {
    let tag = match Kind::of(bytes) {
        Kind::Jpeg => jpeg_info(bytes).map(|i| i.rotate).unwrap_or(0),
        _ => 0,
    };
    ((i32::from(rotate % 360) - i32::from(tag)).rem_euclid(360) as u16) / 90 * 90
}

/// The named paper a size is, in either orientation, within 2 mm: "a4", "letter", "legal", "a5", "a3".
pub fn paper_of(mm: (f32, f32)) -> Option<&'static str> {
    PAPERS.iter().find(|(_, w, h)| same_size(mm, (*w, *h))).map(|(id, ..)| *id)
}

/// Whether two sizes are the same paper, either way up, within 2 mm.
pub fn same_size(a: (f32, f32), b: (f32, f32)) -> bool {
    let close = |x: f32, y: f32| (x - y).abs() <= TOLERANCE;
    (close(a.0, b.0) && close(a.1, b.1)) || (close(a.0, b.1) && close(a.1, b.0))
}

/// A size as said: its paper's id, else "216 × 356 mm".
pub fn size_words(mm: (f32, f32)) -> String {
    paper_of(mm).map(str::to_string).unwrap_or_else(|| format!("{} × {} mm", mm.0.round(), mm.1.round()))
}

/// A paper's id in the person's words ("a4": A4, "letter": US Letter); any other text as it is.
pub fn paper_words(id: &str, tr: &Translator) -> String {
    if PAPERS.iter().any(|(p, ..)| *p == id) { tr.text(&format!("letter-paper-{id}"), None) } else { id.to_string() }
}

/// The pages a spec keeps among `count` (from 0), in its order, each once,
/// and the highest page it names beyond the last (from 1). Empty or "all":
/// every page. "3-4", "1, 3, 5-7", "5-" (to the end), "-2" (from the first).
pub fn pages_kept(spec: &str, count: usize) -> (Vec<usize>, Option<usize>) {
    let spec = spec.trim();
    if spec.is_empty() || spec.eq_ignore_ascii_case("all") {
        return ((0..count).collect(), None);
    }
    let (mut kept, mut beyond) = (Vec::new(), None);
    for part in spec.split([',', ';']).map(str::trim).filter(|p| !p.is_empty()) {
        let part = part.replace(['–', '—'], "-");
        let number = |t: &str| t.trim().parse::<usize>().ok();
        let (from, to) = match part.split_once('-') {
            Some((a, b)) => (if a.trim().is_empty() { Some(1) } else { number(a) }, if b.trim().is_empty() { Some(count.max(1)) } else { number(b) }),
            None => (number(&part), number(&part)),
        };
        let (Some(from), Some(to)) = (from, to) else { continue };
        let from = from.max(1);
        if to > count {
            beyond = Some(beyond.unwrap_or(0).max(to));
        }
        for n in from..=to.min(count) {
            if !kept.contains(&(n - 1)) {
                kept.push(n - 1);
            }
        }
    }
    (kept, beyond)
}

/// Pages from 1, as said: "2, 3, 5".
pub fn pages_words(pages: &[usize]) -> String {
    pages.iter().map(usize::to_string).collect::<Vec<_>>().join(", ")
}

/// A picture placed on a page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// Its index among `Plan::pictures`.
    pub picture: usize,
    /// Left, top, width and height as it shows, in points from the page's top left.
    pub at: [f32; 4],
    /// Clockwise, its tag's turn and the header's together.
    pub rotate: u16,
    /// Mirrored left to right first (a tag of 2, 4, 5 or 7).
    pub mirror: bool,
}

/// A page after the letter's own.
#[derive(Debug, Clone, PartialEq)]
pub enum Sheet {
    /// A page of an attached PDF (`doc` among `Plan::pdfs`, `page` from 0)
    /// drawn at `at` (left, top, width, height, in points) on a page of `size`.
    Pdf { doc: usize, page: usize, size: (f32, f32), at: [f32; 4] },
    /// Pictures on a page of `size`, in points.
    Pictures { size: (f32, f32), items: Vec<Placement> },
}

/// One attachment as it was read, for the window and agents.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Listed {
    pub file: String,
    pub from: String,
    /// "pdf", "picture", "missing" (not beside the letter), "unread" (not a PDF or a picture Sioul prints).
    pub kind: &'static str,
    /// A PDF: its number of pages.
    pub pages_in_file: usize,
    /// A PDF: each page's size ("a4", "letter", "216 × 356 mm"), from the first.
    pub sizes: Vec<String>,
    /// The pages printed, from 1.
    pub kept: Vec<usize>,
    /// The pages printed whose size is not the letter's paper, from 1.
    pub differ: Vec<usize>,
    /// A PDF whose pages hold annotations that will not print (filled fields, notes, stamps).
    pub annotations: bool,
    pub pages: String,
    pub fit: String,
    pub layout: String,
    pub turn: u16,
    /// A picture: its width and height in pixels as it shows, and its density when it states one.
    pub pixels: Option<(u32, u32)>,
    pub dpi: Option<f32>,
}

impl Listed {
    fn of(a: &Attachment, kind: &'static str) -> Listed {
        Listed { file: a.file.clone(), from: a.from.clone(), kind, pages_in_file: 0, sizes: Vec::new(), kept: Vec::new(), differ: Vec::new(), annotations: false, pages: a.pages.clone(), fit: a.fit.clone(), layout: a.layout.clone(), turn: a.turn, pixels: None, dpi: None }
    }

    /// What it is, in one line of the person's words: "PDF, pages 3, 4 of 5, resized to A4"; "Picture, on the fewest pages, turned a quarter right".
    pub fn say(&self, tr: &Translator, paper: &str) -> String {
        let mut args = crate::i18n::args();
        let mut parts: Vec<String> = Vec::new();
        match self.kind {
            "pdf" => {
                args.set("pages", self.pages_in_file as i64);
                if self.kept.len() == self.pages_in_file {
                    parts.push(tr.text("letter-attached-pdf-all", Some(&args)));
                } else {
                    args.set("kept", pages_words(&self.kept));
                    parts.push(tr.text("letter-attached-pdf-some", Some(&args)));
                }
                if self.fit == "resize" && !self.differ.is_empty() {
                    let mut a = crate::i18n::args();
                    a.set("paper", paper_words(paper, tr));
                    parts.push(tr.text("letter-attached-resized", Some(&a)));
                }
            }
            "picture" => {
                parts.push(tr.text(if self.layout == "packed" { "letter-attached-picture-packed" } else { "letter-attached-picture-page" }, None));
                if matches!(self.turn, 90 | 180 | 270) {
                    parts.push(tr.text(&format!("letter-attached-turn-{}", self.turn), None));
                }
            }
            "missing" => parts.push(tr.text("letter-attached-missing", None)),
            _ => parts.push(tr.text("letter-attached-unread", None)),
        }
        parts.join(", ")
    }
}

/// The pages a letter's attachments add, and what is said of them.
#[derive(Debug, Clone, Default)]
pub struct Plan {
    pub sheets: Vec<Sheet>,
    /// The attached PDFs' bytes, as `Sheet::Pdf` names them.
    pub pdfs: Vec<Vec<u8>>,
    /// The pictures' kinds and bytes, as `Placement` names them.
    pub pictures: Vec<(Kind, Vec<u8>)>,
    pub listed: Vec<Listed>,
    pub remarks: Vec<Remark>,
}

impl Plan {
    /// Whether another PDF's pages are drawn: the PDF is then no PDF/A, which
    /// cannot vouch for what another file holds.
    pub fn has_pdf(&self) -> bool {
        self.sheets.iter().any(|s| matches!(s, Sheet::Pdf { .. }))
    }
}

/// Whether a PDF page holds annotations that print (all but links and the pop-ups of notes).
fn printing_annotations(page: &hayro_syntax::page::Page<'_>) -> bool {
    use hayro_syntax::object::{Array, Dict, Name};
    let Some(annotations) = page.raw().get::<Array<'_>>(b"Annots") else { return false };
    annotations.iter::<Dict<'_>>().any(|a| a.get::<Name<'_>>(b"Subtype").is_none_or(|s| !matches!(s.as_str(), "Link" | "Popup")))
}

/// A picture waiting to be placed: its index, its size as it shows (pixels), its density, its turn.
struct Waiting {
    picture: usize,
    shows: (f32, f32),
    dpi: Option<f32>,
    rotate: u16,
    mirror: bool,
}

impl Waiting {
    /// Its true size in millimetres, when its density says one.
    fn true_size(&self) -> Option<(f32, f32)> {
        self.dpi.filter(|d| *d >= TRUE_SIZE_DPI).map(|d| (self.shows.0 / d * 25.4, self.shows.1 / d * 25.4))
    }
}

/// `size` scaled to fit `room`, kept in proportion; never larger than it was when `grow` is false.
fn fitted(size: (f32, f32), room: (f32, f32), grow: bool) -> (f32, f32) {
    let scale = (room.0 / size.0).min(room.1 / size.1);
    let scale = if grow { scale } else { scale.min(1.0) };
    (size.0 * scale, size.1 * scale)
}

fn placement(p: &Waiting, left: f32, top: f32, size: (f32, f32)) -> Placement {
    Placement { picture: p.picture, at: [left * PT_PER_MM, top * PT_PER_MM, size.0 * PT_PER_MM, size.1 * PT_PER_MM], rotate: p.rotate, mirror: p.mirror }
}

/// One picture alone on a page of `paper` (mm): as large as the margins
/// allow, never larger than its true size when it has one, centred.
fn one_per_page(p: &Waiting, paper: (f32, f32)) -> Sheet {
    let room = (paper.0 - 2.0 * PICTURE_MARGIN, paper.1 - 2.0 * PICTURE_MARGIN);
    let size = match p.true_size() {
        Some(true_size) => fitted(true_size, room, false),
        None => fitted(p.shows, room, true),
    };
    Sheet::Pictures { size: (paper.0 * PT_PER_MM, paper.1 * PT_PER_MM), items: vec![placement(p, (paper.0 - size.0) / 2.0, (paper.1 - size.1) / 2.0, size)] }
}

/// Pictures packed on the fewest pages of `paper` (mm): each at its true
/// size (capped to the page), or, without one, fitted to half a page; then
/// sorted by height and placed in rows, each in the first row or page where
/// it fits (first fit by decreasing height), never turned to fit.
fn packed(run: &[Waiting], paper: (f32, f32)) -> Vec<Sheet> {
    let room = (paper.0 - 2.0 * PICTURE_MARGIN, paper.1 - 2.0 * PICTURE_MARGIN);
    let sizes: Vec<(f32, f32)> = run
        .iter()
        .map(|p| match p.true_size() {
            Some(true_size) => fitted(true_size, room, false),
            None if p.shows.0 >= p.shows.1 => fitted(p.shows, (room.0, (room.1 - PICTURE_GAP) / 2.0), true),
            None => fitted(p.shows, ((room.0 - PICTURE_GAP) / 2.0, room.1), true),
        })
        .collect();
    let mut order: Vec<usize> = (0..run.len()).collect();
    order.sort_by(|a, b| sizes[*b].1.total_cmp(&sizes[*a].1));
    // Each page: its rows (top, height, width used) and its pictures.
    let mut pages: Vec<(Vec<(f32, f32, f32)>, Vec<Placement>)> = Vec::new();
    for i in order {
        let (w, h) = sizes[i];
        let mut done = false;
        'pages: for (rows, items) in pages.iter_mut() {
            for row in rows.iter_mut() {
                let x = if row.2 == 0.0 { 0.0 } else { row.2 + PICTURE_GAP };
                if h <= row.1 + 0.01 && x + w <= room.0 + 0.01 {
                    items.push(placement(&run[i], PICTURE_MARGIN + x, PICTURE_MARGIN + row.0, (w, h)));
                    row.2 = x + w;
                    done = true;
                    break 'pages;
                }
            }
            let top = rows.last().map(|r| r.0 + r.1 + PICTURE_GAP).unwrap_or(0.0);
            if top + h <= room.1 + 0.01 {
                rows.push((top, h, w));
                items.push(placement(&run[i], PICTURE_MARGIN, PICTURE_MARGIN + top, (w, h)));
                done = true;
                break;
            }
        }
        if !done {
            pages.push((vec![(0.0, h, w)], vec![placement(&run[i], PICTURE_MARGIN, PICTURE_MARGIN, (w, h))]));
        }
    }
    pages.into_iter().map(|(_, items)| Sheet::Pictures { size: (paper.0 * PT_PER_MM, paper.1 * PT_PER_MM), items }).collect()
}

/// The pages a letter's attachments add after its own, on its `paper`
/// (portrait, millimetres), read through `attached`, with what is said of
/// each. Pure: the same list and bytes give the same pages.
pub fn plan(list: &[Attachment], paper: (f32, f32), attached: &dyn Attached) -> Plan {
    let mut out = Plan::default();
    let paper_id = paper_of(paper).unwrap_or("a4").to_string();
    let mut run: Vec<Waiting> = Vec::new();
    let flush = |run: &mut Vec<Waiting>, out: &mut Plan| {
        if !run.is_empty() {
            out.sheets.extend(packed(run, paper));
            run.clear();
        }
    };
    for a in list {
        let bytes = if plain_name(&a.file) { attached.bytes(&a.file) } else { None };
        let Some(bytes) = bytes else {
            flush(&mut run, &mut out);
            out.remarks.push(Remark::AttachmentMissing { file: a.file.clone() });
            out.listed.push(Listed::of(a, "missing"));
            continue;
        };
        let kind = Kind::of(&bytes);
        if kind == Kind::Pdf {
            flush(&mut run, &mut out);
            let pdf = hayro_syntax::Pdf::new(bytes.clone()).ok().filter(|pdf| !pdf.pages().is_empty());
            let Some(pdf) = pdf else {
                out.remarks.push(Remark::AttachmentUnread { file: a.file.clone() });
                out.listed.push(Listed::of(a, "unread"));
                continue;
            };
            let pages = pdf.pages();
            let sizes: Vec<(f32, f32)> = pages
                .iter()
                .map(|p| {
                    let (w, h) = p.render_dimensions();
                    (w / PT_PER_MM, h / PT_PER_MM)
                })
                .collect();
            let mut listed = Listed::of(a, "pdf");
            listed.pages_in_file = sizes.len();
            listed.sizes = sizes.iter().map(|s| size_words(*s)).collect();
            let (kept, beyond) = pages_kept(&a.pages, sizes.len());
            listed.annotations = kept.iter().any(|i| pages.get(*i).is_some_and(printing_annotations));
            if let Some(named) = beyond {
                out.remarks.push(Remark::AttachmentPagesBeyond { file: a.file.clone(), last: sizes.len(), named });
            }
            if listed.annotations {
                out.remarks.push(Remark::AttachmentAnnotations { file: a.file.clone() });
            }
            let doc = out.pdfs.len();
            for &i in &kept {
                let mm = sizes[i];
                let pt = (mm.0 * PT_PER_MM, mm.1 * PT_PER_MM);
                let same = same_size(mm, paper);
                if !same {
                    listed.differ.push(i + 1);
                }
                if same || !a.resized() {
                    out.sheets.push(Sheet::Pdf { doc, page: i, size: pt, at: [0.0, 0.0, pt.0, pt.1] });
                } else {
                    // The letter's paper in the page's own orientation; the page whole inside it, centred.
                    let room = if mm.0 > mm.1 { (paper.1.max(paper.0), paper.0.min(paper.1)) } else { (paper.0.min(paper.1), paper.1.max(paper.0)) };
                    let (w, h) = fitted(mm, room, true);
                    let at = [(room.0 - w) / 2.0 * PT_PER_MM, (room.1 - h) / 2.0 * PT_PER_MM, w * PT_PER_MM, h * PT_PER_MM];
                    out.sheets.push(Sheet::Pdf { doc, page: i, size: (room.0 * PT_PER_MM, room.1 * PT_PER_MM), at });
                }
            }
            listed.kept = kept.iter().map(|i| i + 1).collect();
            if !listed.differ.is_empty() && !a.resized() {
                out.remarks.push(Remark::AttachmentSize { file: a.file.clone(), pages: listed.differ.clone(), size: size_words(sizes[listed.differ[0] - 1]), paper: paper_id.clone() });
            }
            if !kept.is_empty() {
                out.pdfs.push(bytes);
            }
            out.listed.push(listed);
            continue;
        }
        if kind == Kind::Tiff {
            flush(&mut run, &mut out);
            out.remarks.push(Remark::AttachmentTiff { file: a.file.clone() });
            out.listed.push(Listed::of(a, "unread"));
            continue;
        }
        let info = if kind.is_picture() { picture_info(kind, &bytes) } else { None };
        let Some(info) = info else {
            flush(&mut run, &mut out);
            out.remarks.push(Remark::AttachmentUnread { file: a.file.clone() });
            out.listed.push(Listed::of(a, "unread"));
            continue;
        };
        let rotate = (info.rotate + a.turn) % 360;
        let quarter = rotate % 180 == 90;
        let shows = if quarter { (info.height as f32, info.width as f32) } else { (info.width as f32, info.height as f32) };
        let mut listed = Listed::of(a, "picture");
        listed.pixels = Some((shows.0 as u32, shows.1 as u32));
        listed.dpi = info.dpi;
        out.listed.push(listed);
        let waiting = Waiting { picture: out.pictures.len(), shows, dpi: info.dpi, rotate, mirror: info.mirror };
        out.pictures.push((kind, bytes));
        if a.packed() {
            run.push(waiting);
        } else {
            flush(&mut run, &mut out);
            out.sheets.push(one_per_page(&waiting, paper));
        }
    }
    flush(&mut run, &mut out);
    out
}
