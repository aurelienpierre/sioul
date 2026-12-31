// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A letter laid out on its pages (docs/letters.md, "Country formats" and
//! "The engine"): the sender, the date line and the recipient placed where
//! the format says, the recipient inside the envelope's safe rectangle (its
//! size shrunk by half points down to 9 pt when it does not fit, then said),
//! nothing else inside the window's zone, then the mention, the references,
//! the subject, the opening, the body (Markdown), the closing, the
//! signature, the post-scriptum, the enclosures and the copies, flowing over
//! pages: no paragraph's first or last line alone on a page, the closing
//! and the signature never without the body's last two lines, "2/3" at the
//! bottom of each page when there are several. Every block placed is
//! returned with its rectangle, in millimetres from the sheet's top left,
//! so that tests compare places, never the PDF's bytes.

use super::address;
use super::format::{self, Envelope, Format};
use super::header::Header;
use super::typeset::{Face, Fonts, Hyphenation, Line, Run, Setting, set};
use super::{Context, Remark};
use serde::Serialize;

pub const PT_PER_MM: f32 = 72.0 / 25.4;
/// Line height, in sizes.
pub const LEADING: f32 = 1.2;
/// The address block never grows over this size, nor shrinks under the least.
const ADDRESS_MOST: f32 = 11.0;
const ADDRESS_LEAST: f32 = 9.0;
/// Fold marks: 3.5 mm from the left edge, 2 mm long, 0.2 pt thick (KOMA-Script's); the punch mark 4 mm long.
const MARK_FROM: f32 = 3.5;
const FOLD_LENGTH: f32 = 2.0;
const PUNCH_LENGTH: f32 = 4.0;
const MARK_WIDTH: f32 = 0.2;

pub(super) fn pt(mm: f32) -> f32 {
    mm * PT_PER_MM
}

fn mm(pt: f32) -> f32 {
    pt / PT_PER_MM
}

/// A block of a letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Part {
    Sender,
    Date,
    Recipient,
    Registered,
    References,
    Subject,
    Opening,
    Body,
    Closing,
    Signature,
    Ps,
    Enclosures,
    Copies,
    PageNumber,
    FoldMark,
    PunchMark,
}

impl Part {
    pub fn id(self) -> &'static str {
        match self {
            Part::Sender => "sender",
            Part::Date => "date",
            Part::Recipient => "recipient",
            Part::Registered => "registered",
            Part::References => "references",
            Part::Subject => "subject",
            Part::Opening => "opening",
            Part::Body => "body",
            Part::Closing => "closing",
            Part::Signature => "signature",
            Part::Ps => "ps",
            Part::Enclosures => "enclosures",
            Part::Copies => "copies",
            Part::PageNumber => "page-number",
            Part::FoldMark => "fold-mark",
            Part::PunchMark => "punch-mark",
        }
    }
}

/// Where a block went: its page (from 0) and its rectangle in millimetres
/// from the sheet's left and top edges.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Placed {
    pub part: Part,
    pub page: usize,
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Placed {
    /// Whether it overlaps a rectangle (left, top, right, bottom).
    pub fn touches(&self, r: [f32; 4]) -> bool {
        self.left < r[2] && self.right > r[0] && self.top < r[3] && self.bottom > r[1]
    }

    /// Whether it lies inside a rectangle.
    pub fn inside(&self, r: [f32; 4]) -> bool {
        self.left >= r[0] - 0.01 && self.right <= r[2] + 0.01 && self.top >= r[1] - 0.01 && self.bottom <= r[3] + 0.01
    }
}

/// What a page holds, in points from the page's top left.
#[derive(Debug, Clone, PartialEq)]
pub enum Mark {
    Text { x: f32, baseline: f32, size: f32, face: Face, text: String },
    Rule { x1: f32, y1: f32, x2: f32, y2: f32, width: f32 },
    /// The signature's picture (`Laid::signature`), from its top left corner.
    Signature { x: f32, y: f32, width: f32, height: f32 },
}

/// A letter laid out.
#[derive(Debug, Clone)]
pub struct Laid {
    /// The paper's width and height in points.
    pub paper: (f32, f32),
    pub pages: Vec<Vec<Mark>>,
    /// How many of these pages each copy takes: one copy per recipient.
    pub copies: Vec<usize>,
    pub placed: Vec<Placed>,
    pub remarks: Vec<Remark>,
    /// The recipient's block as printed, and its size.
    pub address: Vec<String>,
    pub address_size: f32,
    /// The format and the envelope used.
    pub format: String,
    pub envelope: Option<Envelope>,
    /// The PDF's title, language, author and date.
    pub title: String,
    pub language: String,
    pub author: String,
    pub date: jiff::civil::Date,
    /// The signature's picture, a PNG, when the letter shows it.
    pub signature: Option<Vec<u8>>,
}

/// The most the signature's picture takes: 60 mm wide, 20 mm high.
const SIGNATURE_WIDEST: f32 = 60.0;
const SIGNATURE_TALLEST: f32 = 20.0;

/// One line of the flow after the head, with what keeps it with the one before.
struct Row {
    part: Part,
    x: f32,
    size: f32,
    line: Line,
    /// Its height (a line's, or the space left for the pen).
    height: f32,
    /// Space before it, dropped at a page's top.
    gap: f32,
    keep_with_previous: bool,
}

/// How an address block fits an envelope's safe rectangle.
#[derive(Debug, Clone, PartialEq)]
pub struct Fit {
    /// The size it fits at; None when it does not, even at 9 pt.
    pub size: Option<f32>,
    /// At 9 pt: by how much the widest line is too wide (and which, from 1), and the block too tall, in millimetres.
    pub wide: Option<(usize, f32)>,
    pub tall: Option<f32>,
}

/// Whether `lines` fit `envelope`'s safe rectangle in `format`, from `start` points down to 9.
pub fn fit(fonts: &Fonts, lines: &[String], format: &Format, envelope: &Envelope, start: f32) -> Fit {
    let left = format.address_left(envelope);
    let width = pt(envelope.safe[2] - left);
    let height = pt(envelope.safe[3] - envelope.safe[1]);
    let measure = |size: f32| -> (Option<(usize, f32)>, Option<f32>) {
        let widest = lines.iter().enumerate().map(|(i, l)| (i + 1, fonts.width(l, Face::REGULAR, size))).fold((0, 0.0f32), |a, b| if b.1 > a.1 { b } else { a });
        let tall = lines.len() as f32 * size * LEADING;
        ((widest.1 > width + 0.01).then(|| (widest.0, mm(widest.1 - width))), (tall > height + 0.01).then(|| mm(tall - height)))
    };
    let mut size = start.clamp(ADDRESS_LEAST, ADDRESS_MOST);
    loop {
        let (wide, tall) = measure(size);
        if wide.is_none() && tall.is_none() {
            return Fit { size: Some(size), wide: None, tall: None };
        }
        if size <= ADDRESS_LEAST {
            return Fit { size: None, wide, tall };
        }
        size = (size - 0.5).max(ADDRESS_LEAST);
    }
}

/// What the body's Markdown gives: paragraphs of runs, each with its left
/// indent (lists, quotations) and its first line's label (a bullet, a number).
struct Paragraph {
    runs: Vec<Run>,
    indent: f32,
    label: String,
    /// A heading: one bold line.
    heading: bool,
}

/// The body's paragraphs, from Markdown; what version 1 does not print is
/// printed as its source text and named in `unprinted`.
fn paragraphs(markdown: &str, unprinted: &mut Vec<String>) -> Vec<Paragraph> {
    use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
    let mut out: Vec<Paragraph> = Vec::new();
    let mut runs: Vec<Run> = Vec::new();
    let (mut bold, mut italic) = (0usize, 0usize);
    let mut lists: Vec<Option<u64>> = Vec::new();
    let mut quotes = 0usize;
    let mut label = String::new();
    let mut heading = false;
    let mut link: Option<String> = None;
    let mut link_text = String::new();
    let indent = |lists: &Vec<Option<u64>>, quotes: usize| lists.len() as f32 * 6.0 + quotes as f32 * 8.0;
    let note = |what: &str, unprinted: &mut Vec<String>| {
        if !unprinted.iter().any(|w| w == what) {
            unprinted.push(what.to_string());
        }
    };
    let options = Options::ENABLE_TABLES | Options::ENABLE_FOOTNOTES | Options::ENABLE_STRIKETHROUGH;
    let flush = |runs: &mut Vec<Run>, label: &mut String, heading: &mut bool, lists: &Vec<Option<u64>>, quotes: usize, out: &mut Vec<Paragraph>| {
        if runs.iter().any(|r| !r.text.trim().is_empty()) || !label.is_empty() {
            out.push(Paragraph { runs: std::mem::take(runs), indent: indent(lists, quotes), label: std::mem::take(label), heading: *heading });
        }
        runs.clear();
        *heading = false;
    };
    for event in Parser::new_ext(markdown, options) {
        let face = Face { bold: bold > 0 || heading, italic: italic > 0 };
        match event {
            Event::Start(Tag::Paragraph) => {}
            Event::End(TagEnd::Paragraph) => flush(&mut runs, &mut label, &mut heading, &lists, quotes, &mut out),
            Event::Start(Tag::Heading { .. }) => {
                flush(&mut runs, &mut label, &mut heading, &lists, quotes, &mut out);
                heading = true;
            }
            Event::End(TagEnd::Heading(_)) => {
                heading = true;
                flush(&mut runs, &mut label, &mut heading, &lists, quotes, &mut out);
            }
            Event::Start(Tag::Emphasis) => italic += 1,
            Event::End(TagEnd::Emphasis) => italic = italic.saturating_sub(1),
            Event::Start(Tag::Strong) => bold += 1,
            Event::End(TagEnd::Strong) => bold = bold.saturating_sub(1),
            Event::Start(Tag::BlockQuote(_)) => {
                flush(&mut runs, &mut label, &mut heading, &lists, quotes, &mut out);
                quotes += 1;
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                flush(&mut runs, &mut label, &mut heading, &lists, quotes, &mut out);
                quotes = quotes.saturating_sub(1);
            }
            Event::Start(Tag::List(start)) => {
                flush(&mut runs, &mut label, &mut heading, &lists, quotes, &mut out);
                lists.push(start);
            }
            Event::End(TagEnd::List(_)) => {
                flush(&mut runs, &mut label, &mut heading, &lists, quotes, &mut out);
                lists.pop();
            }
            Event::Start(Tag::Item) => {
                flush(&mut runs, &mut label, &mut heading, &lists, quotes, &mut out);
                label = match lists.last_mut() {
                    Some(Some(n)) => {
                        let this = *n;
                        *n += 1;
                        format!("{this}.")
                    }
                    _ => "–".to_string(),
                };
            }
            Event::End(TagEnd::Item) => flush(&mut runs, &mut label, &mut heading, &lists, quotes, &mut out),
            Event::Start(Tag::Link { dest_url, .. }) => {
                link = Some(dest_url.to_string());
                link_text.clear();
            }
            Event::End(TagEnd::Link) => {
                if let Some(url) = link.take() {
                    let shown = url.trim_start_matches("mailto:");
                    if !shown.is_empty() && shown != link_text.trim() {
                        runs.push(Run::new(format!(" ({shown})"), face));
                    }
                }
            }
            Event::Text(text) => {
                if link.is_some() {
                    link_text.push_str(&text);
                }
                runs.push(Run::new(text.to_string(), face));
            }
            Event::Code(text) => runs.push(Run::new(text.to_string(), face)),
            Event::SoftBreak => runs.push(Run::new(" ", face)),
            Event::HardBreak => runs.push(Run::new("\n", face)),
            Event::Start(Tag::Table(_)) => note("table", unprinted),
            Event::Start(Tag::Image { dest_url, .. }) => {
                note("picture", unprinted);
                runs.push(Run::new(format!("[{dest_url}]"), face));
            }
            Event::FootnoteReference(name) => {
                note("footnote", unprinted);
                runs.push(Run::new(format!("[^{name}]"), face));
            }
            Event::Start(Tag::FootnoteDefinition(_)) => note("footnote", unprinted),
            Event::End(TagEnd::TableRow) | Event::End(TagEnd::TableHead) => flush(&mut runs, &mut label, &mut heading, &lists, quotes, &mut out),
            Event::End(TagEnd::TableCell) => runs.push(Run::new(" | ", face)),
            Event::Start(Tag::CodeBlock(_)) => flush(&mut runs, &mut label, &mut heading, &lists, quotes, &mut out),
            Event::End(TagEnd::CodeBlock) => flush(&mut runs, &mut label, &mut heading, &lists, quotes, &mut out),
            Event::Html(text) | Event::InlineHtml(text) => runs.push(Run::new(text.to_string(), face)),
            _ => {}
        }
    }
    flush(&mut runs, &mut label, &mut heading, &lists, quotes, &mut out);
    out
}

/// A paragraph's hard line breaks split into paragraphs of their own, set together.
fn set_runs(fonts: &Fonts, runs: &[Run], setting: &Setting) -> Vec<Line> {
    let mut out = Vec::new();
    let mut part: Vec<Run> = Vec::new();
    for run in runs {
        let mut pieces = run.text.split('\n').peekable();
        while let Some(piece) = pieces.next() {
            if !piece.is_empty() {
                part.push(Run::new(piece, run.face));
            }
            if pieces.peek().is_some() {
                out.extend(set(fonts, &part, &Setting { justify: false, ..*setting }));
                part.clear();
            }
        }
    }
    out.extend(set(fonts, &part, setting));
    out
}

/// A text as the face prints it, the characters it has no glyph for left
/// out (a PDF/A never draws a missing glyph) and noted.
fn clean(fonts: &Fonts, text: &str, face: Face, missing: &mut Vec<char>) -> String {
    let lacking = fonts.missing(text, face);
    for c in &lacking {
        if !missing.contains(c) {
            missing.push(*c);
        }
    }
    fonts.printable(text, face).chars().filter(|c| !lacking.contains(c)).collect()
}

/// The flow's text, made printable.
fn printable_runs(fonts: &Fonts, runs: Vec<Run>, missing: &mut Vec<char>) -> Vec<Run> {
    runs.into_iter().map(|r| Run { text: clean(fonts, &r.text, r.face, missing), face: r.face }).collect()
}

/// The date written in a format's words: "12 décembre 2026", "1er mai 2027", "December 12, 2026".
pub fn day_words(words: &format::Words, day: jiff::civil::Date) -> String {
    let month = words.months.get(day.month() as usize - 1).cloned().unwrap_or_else(|| day.month().to_string());
    let number = if day.day() == 1 && !words.first_day.is_empty() { words.first_day.clone() } else { day.day().to_string() };
    words.day.replace("{day}", &number).replace("{month}", &month).replace("{year}", &day.year().to_string())
}

/// The letter laid out: one copy for each of its recipients, one after the other, each from a
/// page of its own. What is said of an address says whose; the rest is said once.
pub fn lay_out(h: &Header, body: &str, context: &Context, fonts: &Fonts) -> Laid {
    if h.to.len() < 2 || h.shape == super::PAGE {
        return lay_out_one(h, body, context, fonts);
    }
    let mut copies: Vec<Laid> = h.to.iter().map(|to| lay_out_one(&Header { to: vec![to.clone()], ..h.clone() }, body, context, fonts)).collect();
    // What an address raises names whose it is, unless every copy says the same.
    let mut remarks: Vec<Remark> = Vec::new();
    for (to, copy) in h.to.iter().zip(&copies) {
        let name = if to.name.trim().is_empty() { to.attention.trim() } else { to.name.trim() };
        for remark in &copy.remarks {
            let of_all = !remark.of_an_address() || copies.iter().all(|c| c.remarks.contains(remark));
            let remark = if of_all { remark.clone() } else { Remark::For { name: name.to_string(), remark: Box::new(remark.clone()) } };
            if !remarks.contains(&remark) {
                remarks.push(remark);
            }
        }
    }
    let mut all = copies.remove(0);
    for one in copies {
        let before = all.pages.len();
        all.placed.extend(one.placed.into_iter().map(|p| Placed { page: p.page + before, ..p }));
        all.pages.extend(one.pages);
        all.copies.extend(one.copies);
    }
    all.remarks = remarks;
    all
}

/// One copy, for its first recipient, with its placed blocks and its remarks.
fn lay_out_one(h: &Header, body: &str, context: &Context, fonts: &Fonts) -> Laid {
    let mut remarks: Vec<Remark> = Vec::new();
    // The format and the envelope.
    let wanted = if !h.format.is_empty() { h.format.clone() } else if !context.format.is_empty() { context.format.clone() } else { "fr".to_string() };
    let format = format::get(&wanted).unwrap_or_else(|| {
        remarks.push(Remark::UnknownFormat { id: wanted.clone() });
        format::get("fr").unwrap_or_default()
    });
    let language = if h.language.is_empty() { format.language.clone() } else { h.language.clone() };
    let words = format.words(&language);
    // Your envelopes of its paper, after its own.
    let mut format = super::own::with_own(format, &context.own_envelopes);
    // A page (`shape: page`): nothing of a letter's own blocks.
    let page_shape = h.shape == super::PAGE;
    let envelope_id = if page_shape { "none".to_string() } else if !h.envelope.is_empty() { h.envelope.clone() } else if !context.envelope.is_empty() && format.envelope(&context.envelope).is_some() { context.envelope.clone() } else { format.default_envelope.clone() };
    let envelope: Option<Envelope> = if envelope_id == "none" {
        None
    } else {
        Some(format.envelope(&envelope_id).cloned().unwrap_or_else(|| {
            remarks.push(Remark::UnknownEnvelope { id: envelope_id.clone() });
            format.envelope(&format.default_envelope).cloned().unwrap_or_default()
        }))
    };
    // Under a window of your own that is lower than the format's.
    if let Some(own) = envelope.as_ref().filter(|e| context.own_envelopes.contains_key(&e.id)) {
        format.body_from = format.body_from.max(own.zone[3] + 2.0);
    }
    // Where the address goes without an envelope: where the format's own puts it.
    let place_of_address = envelope.clone().or_else(|| format.envelope(&format.default_envelope).cloned()).unwrap_or_default();
    let paper_name = if h.paper.is_empty() { format.paper.clone() } else { h.paper.clone() };
    let (paper_w, paper_h) = Format::paper_size(&paper_name);
    let [m_top, m_right, m_bottom, m_left] = h.margins.unwrap_or(format.margins);
    let size = h.font_size.unwrap_or(11.0).clamp(8.0, 12.0);
    let leading = size * LEADING;
    let (day, bad_date) = super::date_of(h, context.today);
    remarks.extend(bad_date);
    // The sender: what the letter writes, else what the profile says.
    let found = context.profile.sender(if h.from.person.is_empty() { "me" } else { &h.from.person }, if h.from.place.is_empty() { "home" } else { &h.from.place });
    let pick = |written: &str, profile: Option<&str>| if written.trim().is_empty() { profile.unwrap_or("").to_string() } else { written.to_string() };
    let sender_name = pick(&h.from.name, found.as_ref().map(|f| f.name.as_str()));
    let sender_lines: Vec<String> = if h.from.address.trim().is_empty() { found.as_ref().map(|f| f.lines_in(&format, &language)).unwrap_or_default() } else { h.from.address.lines().map(str::to_string).collect() };
    let shows = h.from_shows.clone().unwrap_or_else(|| context.from_shows.clone());
    let phone = pick(&h.from.phone, found.as_ref().map(|f| f.phone.as_str()));
    let email = pick(&h.from.email, found.as_ref().map(|f| f.email.as_str()));
    if sender_name.trim().is_empty() && sender_lines.is_empty() {
        remarks.push(Remark::NoSender);
    }
    let place = if !h.place.trim().is_empty() { h.place.clone() } else { found.as_ref().map(|f| f.city.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| address::city_of(&sender_lines)) };
    // The recipient of this copy.
    let recipient = if page_shape { Default::default() } else { h.to.first().cloned().unwrap_or_default() };
    if h.to.is_empty() && !page_shape {
        remarks.push(Remark::NoRecipient);
    }
    let lines = address::recipient_lines(&recipient, &format);
    // The placeholders' values.
    let date_text = day_words(&words, day);
    let values: address::Values = vec![
        ("to.name", recipient.name.clone()),
        ("to.attention", recipient.attention.clone()),
        ("from.name", sender_name.clone()),
        ("place", place.clone()),
        ("date", date_text.clone()),
        ("subject", h.subject.clone()),
        ("our_ref", h.our_ref.clone()),
        ("your_ref", h.your_ref.clone()),
    ];
    let mut unknown: Vec<String> = Vec::new();
    let mut fill = |text: &str, markdown: bool| address::fill(text, &values, markdown, &mut unknown);
    let subject = fill(&h.subject, false);
    let opening = if page_shape { String::new() } else { fill(&h.opening, false) };
    let closing = if page_shape { String::new() } else { fill(&h.closing, false) };
    let ps = fill(&h.ps, false);
    let body_text = fill(body, true);
    let mut unprinted: Vec<String> = Vec::new();
    let paragraphs = paragraphs(&body_text, &mut unprinted);
    let mut missing: Vec<char> = Vec::new();

    let mut page_one: Vec<Mark> = Vec::new();
    let mut placed: Vec<Placed> = Vec::new();
    let hyphenation = Hyphenation::of(&language, format.hyphenate);
    let ragged = |width_mm: f32, size: f32| Setting { width: pt(width_mm), size, justify: false, hyphenation: Hyphenation::None };
    // Lines of text placed from (x, top) in millimetres, each kept on one line; their rectangle.
    let place_lines = |marks: &mut Vec<Mark>, part: Part, x: f32, top: f32, size: f32, lines: &[Line], placed: &mut Vec<Placed>| -> f32 {
        let mut y = pt(top);
        let mut right = x;
        for line in lines {
            for (dx, run) in &line.runs {
                marks.push(Mark::Text { x: pt(x) + dx, baseline: y + size * 0.95, size, face: run.face, text: run.text.clone() });
            }
            right = right.max(x + mm(line.width));
            y += size * LEADING;
        }
        let bottom = mm(y);
        if !lines.is_empty() {
            placed.push(Placed { part, page: 0, left: x, top, right, bottom });
        }
        bottom
    };

    // The sender, top left: the name (where the format prints it), the address, then a phone and an e-mail address.
    let mut sender_block: Vec<String> = Vec::new();
    if format.sender_name && !sender_name.trim().is_empty() {
        sender_block.push(sender_name.clone());
    }
    sender_block.extend(sender_lines.iter().filter(|l| !l.trim().is_empty()).cloned());
    if shows.iter().any(|s| s == "phone") && !phone.trim().is_empty() {
        sender_block.push(phone.clone());
    }
    if shows.iter().any(|s| s == "email") && !email.trim().is_empty() {
        sender_block.push(email.clone());
    }
    let mut sender_set: Vec<Line> = Vec::new();
    for (i, text) in sender_block.iter().enumerate() {
        let face = if i == 0 && format.sender_name { Face::BOLD } else { Face::REGULAR };
        let runs = printable_runs(fonts, vec![Run::new(text.clone(), face)], &mut missing);
        sender_set.extend(set(fonts, &runs, &ragged(format.sender.width, size)));
    }
    let sender_bottom = place_lines(&mut page_one, Part::Sender, format.sender.x, format.sender.top, size, &sender_set, &mut placed);

    // The date line, one line on the axis, moved left when it would pass the right margin.
    let date_line = if place.trim().is_empty() { words.date_alone.replace("{date}", &date_text) } else { words.date_line.replace("{place}", place.trim()).replace("{date}", &date_text) };
    let date_runs = printable_runs(fonts, vec![Run::new(date_line, Face::REGULAR)], &mut missing);
    let date_width = mm(date_runs.iter().map(|r| fonts.width(&r.text, r.face, size)).sum());
    // On a page, at the top right, level with the name.
    let date_x = if page_shape { paper_w - m_right - date_width } else { format.date.x.min(paper_w - m_right - date_width) }.max(m_left);
    let date_top = if page_shape && date_x >= format.sender.x + format.sender.width { format.sender.top } else if format.date.x < format.sender.x + format.sender.width && !sender_set.is_empty() { format.date.top.max(sender_bottom + mm(leading)) } else { format.date.top };
    let mut date_x_at = 0.0;
    let date_set = vec![Line {
        runs: date_runs
            .into_iter()
            .map(|r| {
                let at = date_x_at;
                date_x_at += fonts.width(&r.text, r.face, size);
                (at, r)
            })
            .collect(),
        width: pt(date_width),
        ..Line::default()
    }];
    let date_bottom = place_lines(&mut page_one, Part::Date, date_x, date_top, size, &date_set, &mut placed);

    // The recipient, inside the envelope's safe rectangle, shrunk until it fits.
    let address_lines: Vec<String> = lines.iter().map(|l| clean(fonts, l, Face::REGULAR, &mut missing)).collect();
    let (too_many, long) = address::rule_remarks(&address_lines, &format);
    if let Some(n) = too_many {
        remarks.push(Remark::TooManyLines { lines: n, most: format.address.max_lines });
    }
    for (line, chars) in long {
        remarks.push(Remark::LongLine { line, chars, most: format.address.max_chars });
    }
    let chosen = fit(fonts, &address_lines, &format, &place_of_address, size);
    let address_size = chosen.size.unwrap_or(ADDRESS_LEAST);
    if let Some(envelope) = &envelope {
        if let Some((line, by)) = chosen.wide {
            remarks.push(Remark::TooWide { line, mm: by, envelope: envelope.name.clone() });
        }
        if let Some(by) = chosen.tall {
            remarks.push(Remark::TooTall { mm: by, envelope: envelope.name.clone() });
        }
    }
    let address_x = format.address_left(&place_of_address);
    let address_set: Vec<Line> = address_lines
        .iter()
        .map(|l| {
            let run = Run::new(l.clone(), Face::REGULAR);
            Line { width: fonts.width(l, Face::REGULAR, address_size), runs: vec![(0.0, run)], ..Line::default() }
        })
        .collect();
    let address_bottom = place_lines(&mut page_one, Part::Recipient, address_x, place_of_address.safe[1], address_size, &address_set, &mut placed);
    // Which of the format's envelopes it fits.
    if !address_lines.is_empty() {
        let mut fits = Vec::new();
        let mut misses = Vec::new();
        for e in &format.envelopes {
            let f = fit(fonts, &address_lines, &format, e, size);
            match (f.size, f.wide, f.tall) {
                (Some(_), _, _) => fits.push(e.name.clone()),
                (None, Some((_, by)), _) => misses.push((e.name.clone(), true, by)),
                (None, None, Some(by)) => misses.push((e.name.clone(), false, by)),
                (None, None, None) => {}
            }
        }
        remarks.push(Remark::Fits { fits, misses });
    }

    // The flow, from under the window.
    let width = paper_w - m_left - m_right;
    let mut rows: Vec<Row> = Vec::new();
    let line_row = |part: Part, x: f32, size: f32, line: Line, gap: f32, keep: bool| Row { part, x, size, line, height: size * LEADING, gap, keep_with_previous: keep };
    let gap = format.paragraph_gap * leading;
    let push_text = |rows: &mut Vec<Row>, part: Part, x: f32, width: f32, runs: Vec<Run>, gap: f32, justify: bool, missing: &mut Vec<char>| {
        let runs = printable_runs(fonts, runs, missing);
        let lines = set_runs(fonts, &runs, &Setting { width: pt(width), size, justify, hyphenation });
        let count = lines.len();
        for (i, line) in lines.into_iter().enumerate() {
            // No first line alone at a page's bottom, no last line alone at its top.
            let keep = count >= 2 && (i == 1 || i + 1 == count);
            rows.push(line_row(part, x, size, line, if i == 0 { gap } else { 0.0 }, keep));
        }
    };
    if let Some(mention) = &h.registered {
        let text = if mention.trim().is_empty() { words.registered.clone() } else { mention.clone() };
        push_text(&mut rows, Part::Registered, m_left, width, vec![Run::new(text, Face::BOLD)], 0.0, false, &mut missing);
    }
    for (label, value) in [(&words.our_ref, &h.our_ref), (&words.your_ref, &h.your_ref)] {
        if !value.trim().is_empty() {
            push_text(&mut rows, Part::References, m_left, width, vec![Run::new(label.clone(), Face::REGULAR), Run::new(value.trim().to_string(), Face::REGULAR)], 0.0, false, &mut missing);
        }
    }
    if !subject.trim().is_empty() {
        let before = if rows.is_empty() { 0.0 } else { leading * 0.5 };
        // A page's title stands without « Objet : ».
        let label = if page_shape { None } else { Some(Run::new(words.subject.clone(), Face::BOLD)) };
        let subject_runs = label.into_iter().chain([Run::new(subject.trim().to_string(), Face::BOLD)]).collect();
        push_text(&mut rows, Part::Subject, m_left, width, subject_runs, before, false, &mut missing);
    }
    if !opening.trim().is_empty() {
        let before = if rows.is_empty() { 0.0 } else { leading };
        push_text(&mut rows, Part::Opening, m_left, width, vec![Run::new(opening.trim().to_string(), Face::REGULAR)], before, false, &mut missing);
    }
    let body_start = rows.len();
    for (n, p) in paragraphs.iter().enumerate() {
        // A page is read at a glance: what stands under a heading follows it, a list is one block, and the parts close up.
        let follows = page_shape && n > 0 && (paragraphs[n - 1].heading || !p.label.is_empty() && !paragraphs[n - 1].label.is_empty());
        let between = if page_shape { gap.min(leading * 0.5) } else { gap };
        let before = if rows.is_empty() { 0.0 } else if n == 0 && body_start > 0 { leading } else if follows { 0.0 } else { between };
        if p.heading {
            let runs: Vec<Run> = p.runs.iter().map(|r| Run { text: r.text.clone(), face: Face { bold: true, italic: r.face.italic } }).collect();
            push_text(&mut rows, Part::Body, m_left + p.indent, width - p.indent, runs, before, false, &mut missing);
            continue;
        }
        let first = rows.len();
        let label_width = if p.label.is_empty() { 0.0 } else { 5.0 };
        push_text(&mut rows, Part::Body, m_left + p.indent + label_width, width - p.indent - label_width, p.runs.clone(), before, format.justify, &mut missing);
        if !p.label.is_empty()
            && let Some(row) = rows.get_mut(first)
        {
            // The label hangs in the indent, before the first line.
            let shift = pt(label_width);
            let mut runs = vec![(-shift, Run::new(p.label.clone(), Face::REGULAR))];
            runs.extend(row.line.runs.drain(..));
            row.line.runs = runs;
            row.line.spaced.insert(0, false);
            if let Some(first) = row.line.spaced.get_mut(1) {
                *first = true;
            }
        }
    }
    // The body's last line goes with the one before it, and the closing with both.
    if rows.len() > body_start + 1
        && let Some(last) = rows.last_mut()
    {
        last.keep_with_previous = true;
    }
    let body_end = rows.len();
    if !closing.trim().is_empty() {
        let before = if rows.is_empty() { 0.0 } else { leading };
        let x = format.closing_x.unwrap_or(m_left);
        push_text(&mut rows, Part::Closing, x, width - (x - m_left), vec![Run::new(closing.trim().to_string(), Face::REGULAR)], before, false, &mut missing);
    }
    // The signature: space for the pen, then the printed name, on the format's axis.
    let signed = if page_shape { String::new() } else if h.signature.trim().is_empty() { sender_name.clone() } else { h.signature.clone() };
    let sign_x = format.signature_x;
    let sign_width = paper_w - m_right - sign_x;
    // The sender's picture in the pen's place, when the letter asks for it: its proportions kept.
    let picture = if h.signature_picture && !page_shape { context.profile.signature(if h.from.person.is_empty() { "me" } else { &h.from.person }) } else { None };
    if h.signature_picture && !page_shape && picture.is_none() {
        remarks.push(Remark::NoSignature);
    }
    let picture_size = picture.as_ref().map(|p| {
        let (w, h) = (p.width.max(1) as f32, p.height.max(1) as f32);
        let scale = (SIGNATURE_WIDEST.min(sign_width) / w).min(SIGNATURE_TALLEST / h);
        (pt(w * scale), pt(h * scale))
    });
    let pen_row = rows.len();
    if !page_shape {
        rows.push(Row { part: Part::Signature, x: sign_x, size, line: Line::default(), height: picture_size.map_or(format.signature_lines as f32 * leading, |(_, h)| h), gap: if rows.is_empty() { 0.0 } else { leading * 0.5 }, keep_with_previous: true });
    }
    for text in signed.lines().filter(|l| !l.trim().is_empty()) {
        let runs = printable_runs(fonts, vec![Run::new(text.trim().to_string(), Face::REGULAR)], &mut missing);
        for line in set(fonts, &runs, &ragged(sign_width, size)) {
            rows.push(line_row(Part::Signature, sign_x, size, line, 0.0, true));
        }
    }
    for i in body_end..rows.len() {
        rows[i].keep_with_previous = rows[i].keep_with_previous || i == body_end || rows[i].part == Part::Signature;
    }
    if !ps.trim().is_empty() {
        push_text(&mut rows, Part::Ps, m_left, width, vec![Run::new(words.ps.clone(), Face::REGULAR), Run::new(ps.trim().to_string(), Face::REGULAR)], leading, false, &mut missing);
    }
    for (part, label, items) in [(Part::Enclosures, &words.enclosures, &h.enclosures), (Part::Copies, &words.cc, &h.cc)] {
        if items.is_empty() {
            continue;
        }
        let text = items.iter().map(|i| i.trim()).filter(|i| !i.is_empty()).collect::<Vec<_>>().join(", ");
        push_text(&mut rows, part, m_left, width, vec![Run::new(label.clone(), Face::REGULAR), Run::new(text, Face::REGULAR)], leading * 0.5, false, &mut missing);
    }

    // The flow on pages: page one from under the head, the next ones from the top margin.
    let head_bottom = [sender_bottom, date_bottom, if page_shape { 0.0 } else { address_bottom }].into_iter().fold(0.0f32, f32::max);
    let first_top = pt(if page_shape { head_bottom + 2.0 * mm(leading) } else { format.body_from.max(head_bottom + mm(leading)) });
    let bottom = pt(paper_h - m_bottom);
    let mut at: Vec<(usize, f32)> = Vec::with_capacity(rows.len());
    let (mut page, mut y, mut page_first) = (0usize, first_top, 0usize);
    let mut i = 0;
    while i < rows.len() {
        let row = &rows[i];
        let gap = if i == page_first { 0.0 } else { row.gap };
        if y + gap + row.height > bottom && i > page_first {
            // Back over the rows kept with the one before, while some stay on this page.
            let mut k = i;
            while k > page_first && rows[k].keep_with_previous {
                k -= 1;
            }
            if k == page_first {
                k = i;
            }
            at.truncate(k);
            page += 1;
            y = pt(m_top);
            page_first = k;
            i = k;
            continue;
        }
        at.push((page, y + gap));
        y += gap + row.height;
        i += 1;
    }
    let pages_count = page + 1;
    let mut pages: Vec<Vec<Mark>> = vec![Vec::new(); pages_count];
    pages[0] = page_one;
    for (n, (row, (page, top))) in rows.iter().zip(&at).enumerate() {
        let drawn = picture_size.filter(|_| n == pen_row);
        if let Some((width, height)) = drawn {
            pages[*page].push(Mark::Signature { x: pt(row.x), y: *top, width, height });
        }
        for (dx, run) in &row.line.runs {
            pages[*page].push(Mark::Text { x: pt(row.x) + dx, baseline: top + row.size * 0.95, size: row.size, face: run.face, text: run.text.clone() });
        }
        let rect = Placed { part: row.part, page: *page, left: row.x + mm(row.line.runs.first().map_or(0.0, |(dx, _)| dx.min(0.0))), top: mm(*top), right: row.x + mm(drawn.map_or(row.line.width, |(w, _)| w)), bottom: mm(top + row.height) };
        // One rectangle per block and page.
        let near = mm(row.size * LEADING) + mm(leading);
        match placed.iter().rposition(|p| p.part == row.part && p.page == *page && (p.bottom - rect.top).abs() < near) {
            Some(n) => {
                let p = &mut placed[n];
                p.left = p.left.min(rect.left);
                p.right = p.right.max(rect.right);
                p.bottom = p.bottom.max(rect.bottom);
            }
            None => placed.push(rect),
        }
    }
    // "2/3" at each page's bottom right when there are several.
    if pages_count > 1 {
        let small = (size - 2.0).max(7.0);
        for (n, marks) in pages.iter_mut().enumerate() {
            let text = format!("{}/{}", n + 1, pages_count);
            let w = fonts.width(&text, Face::REGULAR, small);
            let baseline = pt(paper_h - m_bottom / 2.0);
            let x = pt(paper_w - m_right) - w;
            marks.push(Mark::Text { x, baseline, size: small, face: Face::REGULAR, text });
            placed.push(Placed { part: Part::PageNumber, page: n, left: mm(x), top: mm(baseline - small), right: paper_w - m_right, bottom: mm(baseline) });
        }
    }
    // The fold marks and the punch mark, on the first page, at the left edge.
    let marks_on = h.fold_marks.unwrap_or(envelope.is_some());
    if let Some(envelope) = envelope.as_ref().filter(|_| marks_on) {
        for fold in &envelope.fold {
            pages[0].push(Mark::Rule { x1: pt(MARK_FROM), y1: pt(*fold), x2: pt(MARK_FROM + FOLD_LENGTH), y2: pt(*fold), width: MARK_WIDTH });
            placed.push(Placed { part: Part::FoldMark, page: 0, left: MARK_FROM, top: *fold, right: MARK_FROM + FOLD_LENGTH, bottom: *fold });
        }
    }
    if h.punch_mark {
        let half = paper_h / 2.0;
        pages[0].push(Mark::Rule { x1: pt(MARK_FROM), y1: pt(half), x2: pt(MARK_FROM + PUNCH_LENGTH), y2: pt(half), width: MARK_WIDTH });
        placed.push(Placed { part: Part::PunchMark, page: 0, left: MARK_FROM, top: half, right: MARK_FROM + PUNCH_LENGTH, bottom: half });
    }
    // Nothing but the address inside the window's zone.
    if let Some(envelope) = &envelope {
        for p in placed.iter().filter(|p| p.page == 0 && !matches!(p.part, Part::Recipient | Part::FoldMark | Part::PunchMark)) {
            if p.touches(envelope.zone) && !remarks.iter().any(|r| *r == Remark::IntoWindow { part: p.part }) {
                remarks.push(Remark::IntoWindow { part: p.part });
            }
        }
    }
    for name in unknown {
        remarks.push(Remark::UnknownPlaceholder { name });
    }
    for what in unprinted {
        remarks.push(Remark::NotPrinted { what });
    }
    if !missing.is_empty() {
        remarks.push(Remark::Unprintable { chars: missing.into_iter().collect() });
    }
    let title = if subject.trim().is_empty() { recipient.name.clone() } else { subject.trim().to_string() };
    Laid {
        paper: (pt(paper_w), pt(paper_h)),
        copies: vec![pages.len()],
        pages,
        placed,
        remarks,
        address: address_lines,
        address_size,
        format: format.id.clone(),
        envelope,
        title,
        language,
        author: sender_name,
        date: day,
        signature: picture.map(|p| p.png),
    }
}
