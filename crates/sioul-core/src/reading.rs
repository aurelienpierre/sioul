// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A message laid out for reading: who wrote to whom, the attachments apart,
//! and the text cut into what this message says, the messages it quotes, the
//! headers of the messages it forwards, and the signature.
//!
//! HTML mail is shown formatted once made safe (`safe_html`): only text,
//! structure, links and pictures survive; styles, scripts and anything that
//! would load from the network are dropped, so nothing remote loads and
//! nothing runs. The reader's pictures (`read_bytes_with`) are those the
//! message carries (`cid:`, `data:`) and those of the network that the
//! window brought on request, each written in as a `data:` address: the
//! window never asks the network itself. A picture hidden or a pixel or two
//! wide (a tracking picture) never shows, nor counts. Plain text keeps its
//! parts, its links made clickable.

mod quoted;

use mail_parser::{Address, MessageParser, MimeHeaders, PartType};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// One person, as a header names them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Person {
    pub name: Option<String>,
    pub address: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Attachment {
    /// Its place among the message's attachments, to open it.
    pub index: u32,
    pub name: String,
    /// "application/pdf".
    pub mime: String,
    pub size: usize,
}

impl Attachment {
    /// Part of the message's protection, not something to open (`is_protection`).
    pub fn is_protection(&self) -> bool {
        is_protection(&self.mime, &self.name)
    }
}

/// A piece of a message's text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Part {
    /// What this message says.
    Text { text: String },
    /// "Le 1 oct. 2026, Jean a écrit :", above what it quotes.
    Attribution { text: String },
    /// A quoted message; `depth` 1 is the message answered, 2 the one before it.
    Quote { depth: u8, text: String },
    /// The headers of a forwarded or answered message, as the text repeats them.
    Headers { fields: Vec<(String, String)> },
    /// After "-- ".
    Signature { text: String },
}

/// A message, laid out for reading.
#[derive(Debug, Clone, Serialize)]
pub struct Reading {
    pub from: Vec<Person>,
    pub to: Vec<Person>,
    pub cc: Vec<Person>,
    pub subject: String,
    pub attachments: Vec<Attachment>,
    pub parts: Vec<Part>,
    /// The HTML version, made safe, when the message has one.
    pub html: Option<Html>,
}

/// A message's HTML, made safe and calm to read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Html {
    /// What this message says.
    pub main: String,
    /// The messages it answers or forwards, to fold.
    pub quoted: Option<String>,
    /// The pictures of the network it shows, by address, each once, in its
    /// order, that were not brought (`Pictures::fetched`): not shown. A
    /// tracking picture is never among them.
    pub remote: Vec<String>,
}

/// The pictures a message's HTML may show (`safe_html_with`).
#[derive(Debug, Default)]
pub struct Pictures {
    /// Pictures are shown at all: off, every one is left out (a reply's quote,
    /// the command line), the network's still counted in `Html::remote`.
    pub shown: bool,
    /// The message's own, by Content-ID, without its `<>` and in lower case.
    pub carried: HashMap<String, Vec<u8>>,
    /// Pictures of the network brought on request, by their address as the
    /// message writes it.
    pub fetched: HashMap<String, Vec<u8>>,
    /// The network's pictures not brought, as found (`Html::remote`), each
    /// once (`counted`), `MOST_COUNTED` at most.
    remote: Vec<String>,
    counted: HashSet<String>,
    /// What the message's pictures wrote so far, every written one counted,
    /// however many times one source is named: pictures, bytes, pixels
    /// (`MOST_PICTURES`, `MOST_PICTURE_BYTES`, `MOST_PIXELS`).
    written: usize,
    written_bytes: usize,
    written_pixels: u64,
    /// A forward's (`read_to_forward`): the pictures written as parts of the new message, not as `data:`.
    embedding: Option<Embedding>,
    /// The message's own pictures written into its text, by Content-ID (as
    /// `carried`): those alone are not listed again among its attachments
    /// (`drawn_in_text`); one left out (too large, past the budget, pictures
    /// not shown) stays listed, to be opened, saved or forwarded.
    drawn: HashSet<String>,
}

/// The largest picture a message's HTML shows, carried or brought.
pub const LARGEST_PICTURE: usize = 8 * 1024 * 1024;
/// One message's pictures written into its text, at most: their number, their
/// bytes, and their pixels once drawn, a picture's side at most `LARGEST_SIDE`.
/// A source named a thousand times is written a thousand times, each counted:
/// past the budget, a picture is left out, its words kept.
pub const MOST_PICTURES: usize = 48;
pub const MOST_PICTURE_BYTES: usize = 32 * 1024 * 1024;
pub const LARGEST_SIDE: u32 = 4096;
pub const MOST_PIXELS: u64 = 32 * 1024 * 1024;
/// The network's pictures counted for the line that offers them, at most.
pub const MOST_COUNTED: usize = 1000;

impl Pictures {
    /// No picture shown: a message's text alone.
    pub fn none() -> Pictures {
        Pictures::default()
    }

    /// The pictures a parsed message carries, by Content-ID, and those of the network brought.
    pub fn of(message: &mail_parser::Message<'_>, fetched: HashMap<String, Vec<u8>>) -> Pictures {
        let carried = message
            .parts
            .iter()
            .filter_map(|part| {
                let id = part.content_id()?.trim().trim_start_matches('<').trim_end_matches('>').to_ascii_lowercase();
                let bytes = part.contents();
                (!id.is_empty() && bytes.len() <= LARGEST_PICTURE && crate::notes::picture_type(bytes).is_some()).then(|| (id, bytes.to_vec()))
            })
            .collect();
        Pictures { shown: true, carried, fetched, ..Pictures::default() }
    }
}

/// Reads a message file for the reading pane.
pub fn read(path: &Path) -> Option<Reading> {
    read_bytes(&crate::files::read(path).ok()?)
}

/// A message laid out for reading, from its bytes (a decrypted message lives
/// only in memory), its HTML without pictures.
pub fn read_bytes(raw: &[u8]) -> Option<Reading> {
    read_bytes_with(raw, None)
}

/// `read_bytes` for the reader: the pictures the message carries shown, and
/// those of the network in `fetched` (by address); `None` for no picture at all.
pub fn read_bytes_with(raw: &[u8], fetched: Option<HashMap<String, Vec<u8>>>) -> Option<Reading> {
    let raw = &*crate::smime::plain(raw);
    let message = MessageParser::default().parse(raw)?;
    let mut pictures = match fetched {
        Some(fetched) => Pictures::of(&message, fetched),
        None => Pictures::none(),
    };
    Some(laid_out(&message, &mut pictures))
}

/// A message to forward, laid out (`compose::quote`): the pictures it carries
/// (`cid:`, `data:image/…`) written in its HTML as parts of the new message,
/// each under a Content-ID of its own (`Embedded`), within the reader's
/// bounds; none of the network, never fetched.
///
/// Its HTML is the original's own, faithful (`quoted::quoted_html`), in
/// `Html::main` whole; with `plain` (mail held for usurped, hostile or spam,
/// whose look nobody should pass on), as the reader simplifies it.
pub fn read_to_forward(raw: &[u8], plain: bool) -> Option<(Reading, Vec<Embedded>)> {
    let raw = &*crate::smime::plain(raw);
    let message = MessageParser::default().parse(raw)?;
    let mut pictures = Pictures::of(&message, HashMap::new());
    let random: [u8; 4] = crate::ids::random_bytes();
    pictures.embedding = Some(Embedding { stamp: format!("{:08x}", u32::from_le_bytes(random)), ids: HashMap::new(), parts: Vec::new(), faithful: !plain });
    let reading = laid_out(&message, &mut pictures);
    Some((reading, pictures.embedding.take().map(|e| e.parts).unwrap_or_default()))
}

/// A picture of a forwarded message, written again as a part of the new one (`read_to_forward`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Embedded {
    /// Its Content-ID in the new message, without `<>`, named by its HTML as `cid:`.
    pub id: String,
    /// "image/png".
    pub kind: &'static str,
    pub bytes: Vec<u8>,
}

/// The pictures written again so far (`Pictures::embedding`): one Content-ID
/// per source, whatever the times the text names it.
#[derive(Debug, Default)]
struct Embedding {
    stamp: String,
    ids: HashMap<String, String>,
    parts: Vec<Embedded>,
    /// The text around them as the original wrote it (`quoted::quoted_html`), not as the reader simplifies it.
    faithful: bool,
}

/// A message's HTML as a reply quotes it: the original's own, faithful,
/// without its pictures. With `history`, all of it; without, only what this
/// message says, the messages it quotes itself left out.
pub fn answered_html(html: &str, history: bool) -> String {
    let said = if history { html } else { split_history(html).0 };
    quoted::quoted_html(said, &mut Pictures::none())
}

/// The words of a quote (`answered_html`, `read_to_forward`), for its plain version (`htmlwords`).
pub fn words_of(html: &str) -> String {
    crate::htmlwords::words(html)
}

/// A message's text: its text version as written, else its HTML version's words (`words_of`).
pub fn text_of(message: &mail_parser::Message<'_>) -> Option<String> {
    match &message.text_part(0)?.body {
        PartType::Text(text) => Some(text.to_string()),
        PartType::Html(html) => Some(words_of(html)),
        _ => None,
    }
}

/// The HTML part of a message, as it came.
pub fn html_of<'m>(message: &'m mail_parser::Message<'_>) -> Option<&'m str> {
    message.html_part(0).and_then(|part| match &part.body {
        PartType::Html(html) => Some(html.as_ref()),
        _ => None,
    })
}

/// The quote of a message about to leave (`compose`), as the reader would
/// show it to whoever receives it: its pictures, `carried` by their
/// Content-ID, written in; nothing is fetched.
pub fn quote_shown(html: &str, carried: Vec<Embedded>) -> String {
    let mut pictures = Pictures { shown: true, carried: carried.into_iter().map(|p| (p.id.to_ascii_lowercase(), p.bytes)).collect(), ..Pictures::default() };
    let shown = safe_html_with(html, &mut pictures);
    format!("{}{}", shown.main, shown.quoted.unwrap_or_default())
}

/// Whether a part is a picture its message's text drew (`Pictures::drawn`,
/// by its Content-ID): then it is not listed again among the attachments,
/// nor sent loose by a forward, which writes it again in its text. A picture
/// the text names but did not draw (too large, past the budget, pictures not
/// shown at all, for an agent or the command line) stays listed.
fn drawn_in_text(part: &mail_parser::MessagePart<'_>, drawn: &HashSet<String>) -> bool {
    let Some(id) = part.content_id().map(|id| id.trim().trim_start_matches('<').trim_end_matches('>').to_ascii_lowercase()) else { return false };
    !id.is_empty() && drawn.contains(&id)
}

/// A message laid out for reading, its HTML's pictures as `pictures` allows.
fn laid_out(message: &mail_parser::Message<'_>, pictures: &mut Pictures) -> Reading {
    let text = message.body_text(0).map(|b| b.into_owned()).unwrap_or_default();
    // An invitation's calendar beside its text, and the same attached by name (Sioul's, Thunderbird's,
    // Google's): listed once, by that name (`part_name`).
    let named_calendar = message.attachments().any(|part| is_calendar(part) && part.attachment_name().is_some_and(|n| !n.trim().is_empty()));
    let signature = crate::smime::signature_part(message);
    // The text first: a picture it drew is in its place there, not listed again (its index kept for the others).
    let html = html_of(message).map(|html| match &pictures.embedding {
        Some(embedding) if embedding.faithful => Html { main: quoted::quoted_html(html, pictures), quoted: None, remote: Vec::new() },
        _ => safe_html_with(html, pictures),
    });
    Reading {
        from: people(message.from()),
        to: people(message.to()),
        cc: people(message.cc()),
        subject: message.subject().unwrap_or("").to_string(),
        attachments: message
            .attachments()
            .enumerate()
            // An S/MIME message's own signature, whatever the name it gives itself.
            .filter(|(_, part)| signature.is_none_or(|s| !std::ptr::eq(s, *part)))
            .filter(|(_, part)| !(named_calendar && is_calendar(part) && part.attachment_name().is_none_or(|n| n.trim().is_empty())))
            .filter(|(_, part)| !drawn_in_text(part, &pictures.drawn))
            .map(|(i, part)| Attachment {
                index: i as u32,
                name: part_name(part, i),
                mime: part.content_type().map_or_else(String::new, |t| format!("{}/{}", t.ctype(), t.subtype().unwrap_or("octet-stream"))),
                size: part.contents().len(),
            })
            .collect(),
        parts: parts(&text),
        html,
    }
}

/// A part that protects its message rather than something attached to it:
/// OpenPGP's signature, payload and keys, and S/MIME's signature
/// (`smime.p7s`). A `.p7s` of another name signs a document sent with it: it
/// is a file like the others.
pub fn is_protection(mime: &str, name: &str) -> bool {
    let name = name.trim();
    match mime.to_ascii_lowercase().as_str() {
        "application/pgp-signature" | "application/pgp-encrypted" | "application/pgp-keys" => true,
        "application/pkcs7-signature" | "application/x-pkcs7-signature" => name.is_empty() || name.eq_ignore_ascii_case("smime.p7s"),
        _ => false,
    }
}

/// The start of what a message says, for its row's tooltip (MailPage.qml): its
/// own words as plain text, before any quote, attribution or signature.
#[derive(Debug, PartialEq, Eq)]
pub enum Start {
    /// Its first words, spaced as the reader spaces them, cut with "…".
    Words(String),
    /// Encrypted (PGP/MIME, inline PGP, S/MIME): nothing read without opening it.
    Encrypted,
    /// No words of its own: only what it carries, or what it quotes.
    Nothing,
}

/// The most a row's tooltip says of a message: characters, then lines.
pub const START_CHARS: usize = 600;
pub const START_LINES: usize = 12;

/// The start of what a message says, from its bytes as kept here (`Start`).
/// Its text part, else its HTML read as text by the parser: no picture, no
/// link, nothing of the network. Nothing is decrypted.
pub fn start_of(raw: &[u8]) -> Start {
    let raw = &*crate::smime::plain(raw);
    let Some(message) = MessageParser::default().parse(raw) else { return Start::Nothing };
    let typed = |kind: &str, sub: &str| message.content_type().is_some_and(|t| t.ctype().eq_ignore_ascii_case(kind) && t.subtype().is_some_and(|s| s.eq_ignore_ascii_case(sub)));
    let text = message.body_text(0).map(|b| b.into_owned()).unwrap_or_default();
    if typed("multipart", "encrypted") || typed("application", "pkcs7-mime") || typed("application", "x-pkcs7-mime") || crate::pgp::holds_encrypted(raw) {
        return Start::Encrypted;
    }
    // Its own words: those before any quote, or, in a reply written under what it
    // quotes, the first ones after it (review N6).
    let own: Vec<String> = parts(&text).into_iter().skip_while(|part| !matches!(part, Part::Text { .. })).map_while(|part| if let Part::Text { text } = part { Some(text) } else { None }).collect();
    let start = start_words(&own.join("\n"));
    if start.is_empty() { Start::Nothing } else { Start::Words(start) }
}

/// Plain text spaced as the reader spaces a message (`spacing`): each line's
/// runs of spaces one space, invisible fillers out, a run of empty lines one
/// empty line, none at either end; then cut after `START_LINES` lines or
/// `START_CHARS` characters, at a word, with "…". No word is changed.
fn start_words(text: &str) -> String {
    const FILLERS: [char; 6] = ['\u{200b}', '\u{200c}', '\u{200d}', '\u{2060}', '\u{feff}', '\u{034f}'];
    let mut lines: Vec<String> = Vec::new();
    let mut gap = false;
    for line in text.lines() {
        let line: String = line.chars().filter(|c| !FILLERS.contains(c) && *c != '\u{ad}').collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            gap = !lines.is_empty();
            continue;
        }
        if gap {
            lines.push(String::new());
            gap = false;
        }
        lines.push(line);
    }
    let mut out = String::new();
    let mut cut = false;
    for (n, line) in lines.iter().enumerate() {
        if n == START_LINES {
            cut = true;
            break;
        }
        if n > 0 {
            out.push('\n');
        }
        let room = START_CHARS.saturating_sub(out.chars().count());
        if line.chars().count() > room {
            let mut part: String = line.chars().take(room).collect();
            if let Some(at) = part.rfind(' ').filter(|&at| at > 0) {
                part.truncate(at);
            }
            out.push_str(&part);
            cut = true;
            break;
        }
        out.push_str(line);
    }
    if cut {
        out = out.trim_end().to_string();
        out.push('…');
    }
    out
}

/// Where the messages a reply quotes or a forward carries begin, in the HTML of
/// Gmail, Apple Mail and Thunderbird, and Outlook.
const QUOTE_MARKERS: &[&str] = &[
    "<div class=\"gmail_quote",
    "<blockquote type=\"cite\"",
    "<div class=\"moz-cite-prefix\"",
    "<div id=\"divrplyfwdmsg\"",
    "<div id=\"appendonsend\"",
    "<hr id=\"stopspelling\"",
    "border-top:solid #e1e1e1",
    "border-top:solid #b5c4df",
];

/// A message's HTML, made safe, without pictures.
pub fn safe_html(html: &str) -> Html {
    safe_html_with(html, &mut Pictures::none())
}

/// A message's HTML, made safe: the quoted history split off, then each part
/// cleaned, its pictures as `pictures` allows.
pub fn safe_html_with(html: &str, pictures: &mut Pictures) -> Html {
    let (main, quoted) = split_history(html);
    let main = clean_html(main, pictures);
    let quoted = quoted.map(|q| clean_html(q, pictures)).filter(|q| !q.trim().is_empty());
    Html { main, quoted, remote: std::mem::take(&mut pictures.remote) }
}

/// What a message's HTML says, and the messages it answers or forwards (`QUOTE_MARKERS`).
fn split_history(html: &str) -> (&str, Option<&str>) {
    // ASCII lowercase keeps every byte where it was, so positions hold in `html`.
    let lower = html.to_ascii_lowercase();
    // A marker that is a tag splits where it starts; a style splits at the start of its tag.
    let split = QUOTE_MARKERS
        .iter()
        .filter_map(|m| {
            let at = lower.find(m)?;
            if m.starts_with('<') { Some(at) } else { lower[..at].rfind('<') }
        })
        .min()
        .filter(|at| html.is_char_boundary(*at));
    match split {
        Some(at) if at > 0 => (&html[..at], Some(&html[at..])),
        _ => (html, None),
    }
}

/// Only text, structure, links and pictures: no styles, scripts, forms or
/// frames, no attribute but a link's address and a picture's, its size and
/// its words, a table's border and a cell's spans, only web and mail links,
/// and pictures from the web, the message itself (`cid:`) or written in
/// (`data:image/…`), each then as `pictures` allows (`picture`). A table of
/// data stays a table, a layout table becomes plain blocks (`tables`),
/// headings bold paragraphs, empty blocks go.
fn clean_html(html: &str, pictures: &mut Pictures) -> String {
    let tags: HashSet<&str> = [
        "a", "b", "strong", "i", "em", "u", "p", "br", "div", "span", "ul", "ol", "li", "blockquote", "pre", "code",
        "hr", "table", "thead", "tbody", "tfoot", "tr", "td", "th", "small", "sup", "sub", "dl", "dt", "dd", "h1", "h2",
        "h3", "h4", "h5", "h6", "img", "s", "strike", "del",
    ]
    .into_iter()
    .collect();
    let removed: HashSet<&str> = ["style", "script", "head", "title"].into_iter().collect();
    // A picture's style is read only to tell a hidden one (`picture`), then dropped.
    // A table's border and a cell's spans tell a table of data and keep its shape (`tables`).
    let attributes: HashMap<&str, HashSet<&str>> = [
        ("a", ["href"].into_iter().collect()),
        ("img", ["src", "width", "height", "alt", "style"].into_iter().collect()),
        ("table", ["border"].into_iter().collect()),
        ("td", ["colspan", "rowspan", "style"].into_iter().collect()),
        ("th", ["colspan", "rowspan", "style"].into_iter().collect()),
    ]
    .into_iter()
    .collect();
    // Outlook's paragraphs, which are its lines (`spacing`), by their one class.
    let classes: HashMap<&str, HashSet<&str>> = [("p", ["MsoNormal"].into_iter().collect())].into_iter().collect();
    let cleaned = ammonia::Builder::empty()
        .tags(tags)
        .clean_content_tags(removed)
        .tag_attributes(attributes)
        .allowed_classes(classes)
        // ammonia keeps "lang" and "title" everywhere unless told otherwise.
        .generic_attributes(HashSet::new())
        .url_schemes(["http", "https", "mailto", "cid", "data"].into_iter().collect())
        // A link only to the web or an address; a picture only from the web, the message or written in.
        .attribute_filter(|element, attribute, value| {
            let starts = |prefix: &str| value.get(..prefix.len()).is_some_and(|p| p.eq_ignore_ascii_case(prefix));
            let fits = match (element, attribute) {
                ("a", "href") => starts("http:") || starts("https:") || starts("mailto:"),
                ("img", "src") => starts("http:") || starts("https:") || starts("cid:") || starts("data:image/"),
                // A number, and a small one.
                // A span of two digits at most: a table of data is a few columns wide (`MOST_TABLE_COLUMNS`).
                ("table", "border") => (1..=3).contains(&value.trim().len()) && value.trim().chars().all(|c| c.is_ascii_digit()),
                // A cell's own border tells a table of data (`tables`), its style then dropped.
                ("td" | "th", "style") => return bordered(value).then_some(std::borrow::Cow::Borrowed(BORDERED)),
                ("td" | "th", "colspan" | "rowspan") => (1..=2).contains(&value.trim().len()) && value.trim().chars().all(|c| c.is_ascii_digit()),
                _ => true,
            };
            fits.then_some(std::borrow::Cow::Borrowed(value))
        })
        // A relative link has no page to be relative to in a mail: opened, it would
        // name a file of this computer ("../Downloads/x") or a share ("//host/x").
        .url_relative(ammonia::UrlRelative::Deny)
        .link_rel(None)
        .strip_comments(true)
        .clean(&shallow(html))
        .to_string();
    let mut out = tables(&cleaned);
    for level in 1..=6 {
        out = out.replace(&format!("<h{level}>"), "<p><b>").replace(&format!("</h{level}>"), "</b></p>");
    }
    // Words struck out stay so: read without their line, they would say the contrary.
    for name in ["del", "strike"] {
        out = out.replace(&format!("<{name}>"), "<s>").replace(&format!("</{name}>"), "</s>");
    }
    spacing(&out, pictures).trim().to_string()
}

/// What a cell with a border of its own keeps of its style, for `tables` alone.
const BORDERED: &str = "border";

/// Whether a style draws a border: one of its sides has a line, and a width.
pub(crate) fn bordered(style: &str) -> bool {
    let style = style.to_ascii_lowercase();
    style.split(';').filter_map(|d| d.split_once(':')).any(|(name, value)| {
        let side = matches!(name.trim(), "border" | "border-top" | "border-right" | "border-bottom" | "border-left");
        let words: Vec<&str> = value.split_whitespace().collect();
        side && words.iter().any(|w| matches!(*w, "solid" | "dashed" | "dotted" | "double")) && !words.iter().any(|w| w.starts_with('0') && !w.starts_with("0.") || matches!(*w, "none" | "transparent"))
    })
}

/// The parts of a table of data that the reader keeps (`tables`, `spacing`).
const TABLE_PARTS: &[&str] = &["table", "tr", "td", "th"];

/// The widest row a table of data may have, its cells' spans added, and the
/// cells it may hold, each counted by its spans: past either, the table
/// reads as blocks.
const MOST_TABLE_COLUMNS: u32 = 40;
const MOST_TABLE_CELLS: u32 = 2000;

/// A message's tables made plain to read (`clean_html`). A table of data, one
/// that holds no other table and has header cells (`<th>`) or a visible
/// border (`border` above 0, or a border on most of its cells, two by two at
/// least: a button is a bordered cell alone), stays a table, written `border="1"
/// cellpadding="6" cellspacing="0"`, as Qt's text view draws one, its cells'
/// spans kept (mail-html design, 1.3 e). Any other lays out a page: its rows
/// and cells become blocks one under the other, its header cells bold, as
/// before. A table's head, body and foot marks go. Read from ammonia's
/// output (balanced tags, attributes quoted with `"`), in two passes over
/// its tags: the work grows with the text, never with its square.
fn tables(html: &str) -> String {
    // The tables' tags, in order: where each starts and ends, its name, whether it closes.
    let mut tags: Vec<(usize, usize, String, bool)> = Vec::new();
    let mut from = 0;
    while let Some(lt) = html[from..].find('<').map(|at| from + at) {
        let mut quoted = false;
        let end = html[lt..]
            .char_indices()
            .find(|&(_, c)| {
                if c == '"' {
                    quoted = !quoted;
                }
                c == '>' && !quoted
            })
            .map_or(html.len(), |(at, _)| lt + at + 1);
        from = end;
        let closing = html[lt..].starts_with("</");
        let name = html[lt..end].trim_start_matches(['<', '/']).chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
        if matches!(name.as_str(), "table" | "tr" | "td" | "th" | "thead" | "tbody" | "tfoot") {
            tags.push((lt, end, name, closing));
        }
    }
    if tags.is_empty() {
        return html.to_string();
    }
    // Each table, by its order: one of data or not. Those open (`Open`): its number, whether it
    // holds a table, whether it has a header cell, its row's width so far, its widest row, its cells,
    // its rows, and its cells as written, those with a border of their own among them.
    struct Open {
        at: usize,
        holds: bool,
        headed: bool,
        row: u32,
        widest: u32,
        cells: u32,
        rows: u32,
        met: u32,
        bordered: u32,
    }
    let ruled = |table: &Open| table.widest >= 2 && table.rows >= 2 && table.bordered * 2 > table.met;
    let kept = |data: &[bool], table: &Open| !table.holds && (table.headed || data[table.at] || ruled(table)) && table.widest <= MOST_TABLE_COLUMNS && table.cells <= MOST_TABLE_CELLS;
    let mut data: Vec<bool> = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    for (start, end, name, closing) in &tags {
        match (name.as_str(), *closing) {
            ("table", false) => {
                if let Some(outer) = open.last_mut() {
                    outer.holds = true;
                }
                let border = attributes(&html[*start..*end]).into_iter().find(|(n, _)| n == "border").and_then(|(_, v)| v.trim().parse::<u32>().ok()).unwrap_or(0);
                data.push(border > 0);
                open.push(Open { at: data.len() - 1, holds: false, headed: false, row: 0, widest: 0, cells: 0, rows: 0, met: 0, bordered: 0 });
            }
            ("table", true) => {
                if let Some(table) = open.pop() {
                    data[table.at] = kept(&data, &table);
                }
            }
            ("tr", false) => {
                if let Some(table) = open.last_mut() {
                    table.row = 0;
                    table.rows += 1;
                }
            }
            ("td" | "th", false) => {
                if let Some(table) = open.last_mut() {
                    table.headed |= name == "th";
                    let said = attributes(&html[*start..*end]);
                    table.met += 1;
                    table.bordered += u32::from(said.iter().any(|(n, _)| n == "style"));
                    let span = |which: &str| said.iter().find(|(n, _)| n == which).and_then(|(_, v)| v.trim().parse::<u32>().ok()).unwrap_or(1).max(1);
                    let (columns, rows) = (span("colspan"), span("rowspan"));
                    table.row = table.row.saturating_add(columns);
                    table.widest = table.widest.max(table.row);
                    table.cells = table.cells.saturating_add(columns.saturating_mul(rows));
                }
            }
            _ => {}
        }
    }
    for table in open {
        data[table.at] = kept(&data, &table);
    }
    let mut out = String::with_capacity(html.len());
    let mut copied = 0;
    // The tables open, of data or not; the next table's number.
    let mut kinds: Vec<bool> = Vec::new();
    let mut number = 0;
    for (start, end, name, closing) in &tags {
        out.push_str(&html[copied..*start]);
        copied = *end;
        let in_data = kinds.last().copied().unwrap_or(false);
        match (name.as_str(), *closing) {
            ("table", false) => {
                let kept = data.get(number).copied().unwrap_or(false);
                number += 1;
                kinds.push(kept);
                out.push_str(if kept { "<table border=\"1\" cellpadding=\"6\" cellspacing=\"0\">" } else { "<div>" });
            }
            ("table", true) => out.push_str(if kinds.pop().unwrap_or(false) { "</table>" } else { "</div>" }),
            ("thead" | "tbody" | "tfoot", _) => {}
            ("tr" | "td" | "th", false) if in_data => out.push_str(&html[*start..*end].replace(&format!(" style=\"{BORDERED}\""), "")),
            ("tr" | "td" | "th", true) if in_data => {
                out.push_str("</");
                out.push_str(name);
                out.push('>');
            }
            ("th", false) => out.push_str("<div><b>"),
            ("th", true) => out.push_str("</b></div>"),
            (_, false) => out.push_str("<div>"),
            (_, true) => out.push_str("</div>"),
        }
    }
    out.push_str(&html[copied..]);
    out
}

/// A tag's attributes, as ammonia writes them (`name="value"`), their values
/// read back (`&amp;`, `&quot;`, `&lt;`, `&gt;`, `&nbsp;`).
pub(crate) fn attributes(tag: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut rest = tag.trim_start_matches('<').trim_end_matches('>').trim_end_matches('/');
    rest = rest.trim_start_matches(|c: char| c.is_ascii_alphanumeric());
    while let Some(eq) = rest.find("=\"") {
        let name = rest[..eq].trim().to_ascii_lowercase();
        let after = &rest[eq + 2..];
        let Some(end) = after.find('"') else { break };
        let value = after[..end].replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", "\u{a0}").replace("&amp;", "&");
        found.push((name, value));
        rest = &after[end + 1..];
    }
    found
}

/// A length as an attribute or a style says it ("1", "1px", "100%" is none).
fn pixels(value: &str) -> Option<u32> {
    let value = value.trim();
    let digits: String = value.chars().take_while(char::is_ascii_digit).collect();
    let unit = value[digits.len()..].trim();
    (!digits.is_empty() && (unit.is_empty() || unit.starts_with("px") || unit.starts_with('.'))).then(|| digits.parse().ok()).flatten()
}

/// A picture written so that nobody sees it: hidden by its style, or a pixel
/// or two wide or tall. Such pictures only tell their sender that the message
/// was opened (a tracking picture): never shown, never counted, never asked for.
fn tracking(width: Option<u32>, height: Option<u32>, style: &str) -> bool {
    let style: String = style.to_ascii_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
    let said = |name: &str| style.split(';').find_map(|d| d.strip_prefix(name).and_then(|v| v.strip_prefix(':')).and_then(pixels));
    let tiny = |n: Option<u32>| n.is_some_and(|n| n <= 2);
    tiny(width) || tiny(height) || tiny(said("width")) || tiny(said("height")) || tiny(said("max-width")) || tiny(said("max-height"))
        || style.contains("display:none") || style.contains("visibility:hidden")
        || style.split(';').filter_map(|d| d.strip_prefix("opacity:")).any(|v| v.trim_end_matches("!important").parse::<f32>().is_ok_and(|o| o <= 0.0))
}

/// One picture of a message's HTML as the reader shows it, or `None`: the
/// message's own (`cid:`), one written in (`data:image/…`), or one of the
/// network brought on request, each as a `data:` address with its size; one
/// of the network not brought goes in `pictures.remote`, a tracking picture
/// nowhere. The size the message gives wins, the other side kept in
/// proportion; the window fits it to its width (Reader.qml, `fitted`).
fn picture(tag: &str, pictures: &mut Pictures) -> Option<String> {
    use base64::Engine as _;
    let attributes = attributes(tag);
    let get = |name: &str| attributes.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str());
    let src = get("src")?.trim();
    let (width, height) = (get("width").and_then(pixels), get("height").and_then(pixels));
    if tracking(width, height, get("style").unwrap_or_default()) {
        return None;
    }
    let lower = src.to_ascii_lowercase();
    let network = lower.starts_with("http:") || lower.starts_with("https:");
    if network && !(pictures.shown && pictures.fetched.contains_key(src)) {
        if pictures.counted.len() < MOST_COUNTED && pictures.counted.insert(src.to_string()) {
            pictures.remote.push(src.to_string());
        }
        return None;
    }
    // The budget spent: nothing more is written, nor decoded.
    if !pictures.shown || pictures.written >= MOST_PICTURES || pictures.written_bytes >= MOST_PICTURE_BYTES {
        return None;
    }
    let decoded;
    let bytes: &[u8] = if network {
        pictures.fetched.get(src)?
    } else if let Some(id) = lower.strip_prefix("cid:") {
        pictures.carried.get(id.trim_start_matches('<').trim_end_matches('>'))?
    } else {
        let (head, data) = src.split_once(',')?;
        if !head.to_ascii_lowercase().ends_with(";base64") {
            return None;
        }
        // Its size known before it is decoded: four letters for three bytes.
        if data.len() / 4 * 3 > LARGEST_PICTURE.min(MOST_PICTURE_BYTES - pictures.written_bytes) + 3 {
            return None;
        }
        let data: String = data.chars().filter(|c| !c.is_whitespace()).collect();
        decoded = base64::engine::general_purpose::STANDARD.decode(data).ok()?;
        &decoded
    };
    if bytes.len() > LARGEST_PICTURE || pictures.written_bytes + bytes.len() > MOST_PICTURE_BYTES {
        return None;
    }
    let kind = crate::notes::picture_type(bytes)?;
    // Its size read from its header, before anything decodes it: a flat picture of
    // 8000 by 8000 pixels is a few kilobytes, and a quarter of a gigabyte drawn.
    let (natural_width, natural_height) = crate::notes::picture_size(bytes).filter(|&(w, h)| w > 0 && h > 0)?;
    // A pixel brought from the network is a tracking picture too.
    if natural_width <= 2 || natural_height <= 2 {
        return None;
    }
    let pixels = u64::from(natural_width) * u64::from(natural_height);
    if natural_width > LARGEST_SIDE || natural_height > LARGEST_SIDE || pictures.written_pixels + pixels > MOST_PIXELS {
        return None;
    }
    // Drawn: one of the message's own is not listed again among its attachments.
    if let Some(id) = lower.strip_prefix("cid:") {
        pictures.drawn.insert(id.trim_start_matches('<').trim_end_matches('>').to_string());
    }
    // A forward: one part of the new message per source, named by its text as `cid:`.
    if let Some(embedding) = pictures.embedding.as_mut() {
        let id = match embedding.ids.get(src) {
            Some(id) => id.clone(),
            None => {
                let id = format!("{}.{}@forwarded", embedding.stamp, embedding.parts.len() + 1);
                embedding.parts.push(Embedded { id: id.clone(), kind, bytes: bytes.to_vec() });
                embedding.ids.insert(src.to_string(), id.clone());
                id
            }
        };
        pictures.written += 1;
        pictures.written_bytes += bytes.len();
        pictures.written_pixels += pixels;
        let size = |n: Option<u32>, name: &str| n.filter(|n| *n > 0).map(|n| format!(" {name}=\"{n}\"")).unwrap_or_default();
        return Some(format!("<img src=\"cid:{id}\"{}{}>", size(width, "width"), size(height, "height")));
    }
    pictures.written += 1;
    pictures.written_bytes += bytes.len();
    pictures.written_pixels += pixels;
    let scale = |n: u32, by: u32, of: u32| u32::try_from(u64::from(n) * u64::from(by) / u64::from(of).max(1)).unwrap_or(u32::MAX);
    let (width, height) = match (width.filter(|w| *w > 0), height.filter(|h| *h > 0)) {
        (Some(w), Some(h)) => (w, h),
        (Some(w), None) => (w, scale(natural_height, w, natural_width)),
        (None, Some(h)) => (scale(natural_width, h, natural_height), h),
        (None, None) => (natural_width, natural_height),
    };
    Some(format!("<img src=\"data:{kind};base64,{}\" width=\"{width}\" height=\"{height}\">", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// How deep elements may stand in one another in a message's HTML before the
/// deeper ones are left out, their words kept (`shallow`). Mail nests a few
/// dozen levels; web browsers stop at 512 too.
const DEEPEST: usize = 512;

/// Elements that hold nothing: never left open.
const VOID: &[&str] = &[
    "area", "base", "basefont", "bgsound", "br", "col", "embed", "frame", "hr", "image", "img", "input", "keygen", "link", "meta", "param",
    "source", "track", "wbr",
];

/// The start tags before which the parser closes an open paragraph.
const CLOSES_P: &[&str] = &[
    "address", "article", "aside", "blockquote", "center", "details", "dialog", "dir", "div", "dl", "fieldset", "figcaption", "figure",
    "footer", "header", "hgroup", "main", "menu", "nav", "ol", "p", "search", "section", "summary", "ul", "h1", "h2", "h3", "h4", "h5",
    "h6", "pre", "listing", "xmp", "plaintext", "li", "dd", "dt", "hr",
];

const HEADINGS: &[&str] = &["h1", "h2", "h3", "h4", "h5", "h6"];

/// The end tags that close what the parser closes for them on the way, and
/// what, from the innermost out: a paragraph before a block's end, a list
/// item before its list's, a cell and a row before their table's. Any other
/// end tag closes the innermost element only, when it is the one it names.
fn closed_on_the_way(name: &str) -> &'static [&'static [&'static str]] {
    match name {
        "ul" | "ol" => &[&["p"], &["li"]],
        "dl" => &[&["p"], &["dd", "dt"]],
        "table" => &[&["p"], &["td", "th"], &["tr"], &["tbody", "thead", "tfoot"]],
        "tbody" | "thead" | "tfoot" => &[&["p"], &["td", "th"], &["tr"]],
        "tr" => &[&["p"], &["td", "th"]],
        "address" | "article" | "aside" | "blockquote" | "center" | "details" | "dialog" | "dir" | "div" | "fieldset" | "figcaption"
        | "figure" | "footer" | "header" | "hgroup" | "listing" | "main" | "menu" | "nav" | "pre" | "search" | "section" | "summary"
        | "li" | "dd" | "dt" | "td" | "th" | "caption" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => &[&["p"]],
        _ => &[],
    }
}

/// What a start tag closes first when it is innermost, from the innermost
/// out: the next list item closes the last, the next cell the last.
fn closed_before(name: &str) -> &'static [&'static [&'static str]] {
    match name {
        "li" => &[&["li"]],
        "dd" | "dt" => &[&["dd", "dt"]],
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => &[HEADINGS],
        "option" | "optgroup" => &[&["option"]],
        "td" | "th" => &[&["td", "th"]],
        "tr" => &[&["td", "th"], &["tr"]],
        "tbody" | "thead" | "tfoot" => &[&["td", "th"], &["tr"], &["tbody", "thead", "tfoot"]],
        _ => &[],
    }
}

/// The HTML with no element deeper than `DEEPEST`, in one pass. The parser
/// under ammonia looks through the elements still open at most tags, so
/// elements nested by the thousand cost it the square of their number
/// (32,000 empty blocks in one another: 3 seconds; a megabyte of them,
/// minutes). This follows the elements the parser keeps open without ever
/// counting one closed before the parser closes it: an element closes on
/// its own end tag when it is the innermost, or when the parser surely
/// closes it then (`closed_on_the_way`, `closed_before`). Sloppy mail at
/// worst seems deeper than it is; the parser, which also opens elements of
/// its own (a table's body and row), never holds more than a few times what
/// is counted. A start tag past the depth is left out, a space in
/// its place, so that no word runs into the next and no "<" before it starts
/// a tag; its words stay.
pub(crate) fn shallow(html: &str) -> std::borrow::Cow<'_, str> {
    let mut open: Vec<String> = Vec::new();
    // Only once a tag is left out: what came before it, copied.
    let mut out: Option<String> = None;
    let mut copied = 0;
    let mut from = 0;
    while let Some(lt) = html[from..].find('<').map(|at| from + at) {
        let after = &html.as_bytes()[lt + 1..];
        let (end, name_at) = match after {
            [b'/', c, ..] if c.is_ascii_alphabetic() => (true, lt + 2),
            [c, ..] if c.is_ascii_alphabetic() => (false, lt + 1),
            _ => {
                from = lt + 1;
                continue;
            }
        };
        // A tag never ended is words, for the parser too.
        let Some(gt) = html[name_at..].find('>').map(|at| name_at + at) else { break };
        from = gt + 1;
        let name_end = html[name_at..gt].find(|c: char| c.is_ascii_whitespace() || c == '/').map_or(gt, |at| name_at + at);
        let name = html[name_at..name_end].to_ascii_lowercase();
        // The parser keeps one of each, whatever is written.
        if matches!(name.as_str(), "html" | "head" | "body") {
            continue;
        }
        let mut keep = open.len();
        let close = |sets: &[&[&str]], keep: &mut usize| {
            for set in sets {
                if *keep > 0 && set.contains(&open[*keep - 1].as_str()) {
                    *keep -= 1;
                }
            }
        };
        if end {
            close(closed_on_the_way(&name), &mut keep);
            if keep > 0 && open[keep - 1] == name {
                open.truncate(keep - 1);
            }
            continue;
        }
        if CLOSES_P.contains(&name.as_str()) {
            close(&[&["p"]], &mut keep);
        }
        close(closed_before(&name), &mut keep);
        if VOID.contains(&name.as_str()) {
            open.truncate(keep);
        } else if keep < DEEPEST {
            open.truncate(keep);
            open.push(name);
        } else {
            let out = out.get_or_insert_with(|| String::with_capacity(html.len()));
            out.push_str(&html[copied..lt]);
            out.push(' ');
            copied = gt + 1;
        }
    }
    match out {
        None => std::borrow::Cow::Borrowed(html),
        Some(mut out) => {
            out.push_str(&html[copied..]);
            std::borrow::Cow::Owned(out)
        }
    }
}

/// The blocks that start and end a line of their own.
const BLOCKS: &[&str] = &["p", "div", "blockquote", "pre", "ul", "ol", "li", "dl", "dt", "dd"];

/// The blocks a reader's style gives a paragraph's space below (Theme.qml,
/// `spaced`): after one of these, a paragraph break is there already.
const SPACED_BELOW: &[&str] = &["</p>", "</ul>", "</ol>", "</blockquote>", "</pre>", "</dl>"];

/// What a paragraph break left where nothing else carries it becomes: the
/// next block gets the paragraph's space above it (`class="gap"`, Theme.qml);
/// between words, one empty line, which Qt draws one line high only when it
/// is said to be empty (a bare `<div><br></div>` is two lines in Qt).
const GAP: &str = " class=\"gap\"";
const EMPTY_LINE: &str = "<div style=\"-qt-paragraph-type:empty\"><br></div>";

/// A message's HTML as the reader writes it (`safe_html`), for a message
/// that leaves (a reply's or a forward's quote, `compose::quote`): the marks
/// only Qt's text view reads become plain HTML, the empty line
/// `<div><br></div>` as mail programs write it, a paragraph's space above a
/// block an inline margin; nothing else changes.
pub fn sent_html(html: &str) -> String {
    html.replace(EMPTY_LINE, "<div><br></div>").replace(GAP, " style=\"margin-top:1em\"")
}

/// Characters that show nothing: spacers' and preheaders' fill.
fn blank_text(text: &str) -> bool {
    text.replace("&nbsp;", "").chars().all(|c| c.is_whitespace() || matches!(c, '\u{a0}' | '\u{200b}' | '\u{200c}' | '\u{200d}' | '\u{2060}' | '\u{feff}' | '\u{34f}' | '\u{ad}'))
}

/// One element open while the HTML is read (`spacing`).
struct Open {
    /// Its name as written out (an Outlook paragraph is written a `div`).
    name: String,
    /// Where its start tag begins in what is written: an element with nothing
    /// to show is taken out back to there as it ends.
    start: usize,
    /// Something to show is in it.
    shown: bool,
}

/// The spacing of a message's HTML, made calm in one pass, its words never
/// taken out: elements with nothing to show go (empty paragraphs, spacer
/// blocks, `<div><br></div>`), a run of them and of line breaks between
/// blocks becomes one paragraph break, three line breaks or more within a
/// line become two, a line break that ends a block goes, and nothing empty
/// stays before the first words or after the last (the room a layout keeps
/// above its text). An Outlook paragraph (`<p class="MsoNormal">`) is one
/// line, as Outlook draws it, its empty ones the breaks. Read from ammonia's
/// output, whose tags are balanced and whose attributes are quoted with `"`.
/// Done by replacing spacers over the whole text until none was left, the
/// work grew with the square of the nesting (8,000 empty blocks in one
/// another took seconds): here each element is taken out at most once, as it
/// ends, and a paragraph break is written once, before the next words.
fn spacing(html: &str, pictures: &mut Pictures) -> String {
    let mut out = String::with_capacity(html.len());
    let mut open: Vec<Open> = Vec::new();
    // Words were written already: a break before the first words is no break.
    let mut words = false;
    // Words since the last block started or ended: a line is under way.
    let mut in_line = false;
    // A paragraph break waits for the next words.
    let mut paragraph = false;
    // Line breaks within a line wait for the next words: a line's last ones go.
    let mut breaks = 0usize;
    // Where what waits is written: before the first tag opened since.
    let mut mark: Option<usize> = None;
    let mut rest = html;
    while !rest.is_empty() {
        // Words up to the next tag.
        let lt = rest.find('<').unwrap_or(rest.len());
        if lt > 0 {
            let text = &rest[..lt];
            if !blank_text(text) {
                write_waiting(&mut out, &mut mark, &mut paragraph, &mut breaks, words);
                words = true;
                in_line = true;
                if let Some(top) = open.last_mut() {
                    top.shown = true;
                }
            }
            out.push_str(text);
            rest = &rest[lt..];
            continue;
        }
        // The tag, to its ">" outside quotes.
        let mut quoted = false;
        let end = rest
            .char_indices()
            .find(|&(_, c)| {
                if c == '"' {
                    quoted = !quoted;
                }
                c == '>' && !quoted
            })
            .map_or(rest.len(), |(at, _)| at + 1);
        let tag = &rest[..end];
        rest = &rest[end..];
        let closing = tag.starts_with("</");
        let name: String = tag.trim_start_matches(['<', '/']).chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
        let block = BLOCKS.contains(&name.as_str());
        if closing {
            let Some(element) = open.pop() else {
                out.push_str(tag);
                continue;
            };
            let block = BLOCKS.contains(&element.name.as_str());
            if block {
                at_boundary(&mut breaks, &mut paragraph, &mut mark);
                in_line = false;
            }
            // A table of data keeps its rows and cells, an empty one too (`tables`),
            // and nothing waiting in a cell runs into the next.
            let cell = TABLE_PARTS.contains(&element.name.as_str());
            if cell {
                (paragraph, breaks, mark) = (false, 0, None);
                in_line = false;
            }
            if element.shown || cell {
                if let Some(parent) = open.last_mut() {
                    parent.shown = true;
                }
                out.push_str("</");
                out.push_str(&element.name);
                out.push('>');
            } else {
                // Nothing to show: taken out, start tag and all; a block leaves a break.
                out.truncate(element.start);
                if mark.is_some_and(|m| m > element.start) {
                    mark = Some(element.start);
                }
                if block {
                    paragraph = true;
                }
                if (paragraph || breaks > 0) && mark.is_none() {
                    mark = Some(element.start);
                }
            }
            continue;
        }
        match name.as_str() {
            "br" => {
                if in_line {
                    breaks += 1;
                } else {
                    // A line break where no line is under way is an empty line.
                    paragraph = true;
                }
                if mark.is_none() {
                    mark = Some(out.len());
                }
            }
            "hr" | "img" => {
                // A picture as the reader shows it, or nothing (`picture`).
                let shown = if name == "img" { picture(tag, pictures) } else { Some(tag.to_string()) };
                let Some(shown) = shown else { continue };
                // A rule parts what is around it already.
                if name == "hr" {
                    breaks = 0;
                    paragraph = false;
                    mark = None;
                }
                write_waiting(&mut out, &mut mark, &mut paragraph, &mut breaks, words);
                words = true;
                in_line = name == "img";
                if let Some(top) = open.last_mut() {
                    top.shown = true;
                }
                out.push_str(&shown);
            }
            "table" | "tr" | "td" | "th" => {
                // A table of data (`tables`): what waits goes before it, never between its rows and cells.
                if name == "table" {
                    write_waiting(&mut out, &mut mark, &mut paragraph, &mut breaks, words);
                } else {
                    (paragraph, breaks, mark) = (false, 0, None);
                }
                in_line = false;
                let start = out.len();
                out.push_str(tag);
                open.push(Open { name: name.clone(), start, shown: false });
            }
            _ if VOID.contains(&name.as_str()) || tag.ends_with("/>") => out.push_str(tag),
            _ => {
                if block {
                    at_boundary(&mut breaks, &mut paragraph, &mut mark);
                    in_line = false;
                }
                if (paragraph || breaks > 0) && mark.is_none() {
                    mark = Some(out.len());
                }
                let start = out.len();
                // Outlook's lines: a paragraph of its own each, without the space after.
                let outlook = name == "p" && tag.contains("class=\"MsoNormal\"");
                let written = if outlook { "div".to_string() } else { name.clone() };
                if outlook || tag.contains(" class=") {
                    out.push('<');
                    out.push_str(&written);
                    out.push('>');
                } else {
                    out.push_str(tag);
                }
                open.push(Open { name: written, start, shown: false });
            }
        }
    }
    out
}

/// A block starts or ends (`spacing`): the line breaks that ended the line
/// before it go, two or more of them an empty line, which waits for the next
/// words as a paragraph break (its place kept from the next tag on).
fn at_boundary(breaks: &mut usize, paragraph: &mut bool, mark: &mut Option<usize>) {
    if *breaks > 0 {
        // Breaks gather only within a line, after words that wrote what waited before them.
        *paragraph = *breaks >= 2;
        *mark = None;
    }
    *breaks = 0;
}

/// What waits before words about to be written (`spacing`): a paragraph
/// break, or the line breaks within the line, at the place kept for them.
fn write_waiting(out: &mut String, mark: &mut Option<usize>, paragraph: &mut bool, breaks: &mut usize, words: bool) {
    let at = mark.take().unwrap_or(out.len()).min(out.len());
    if words && *paragraph {
        // The last block that ended, through the layout's blocks around it.
        let mut before = out[..at].trim_end();
        while let Some(inner) = before.strip_suffix("</div>") {
            before = inner.trim_end();
        }
        if !SPACED_BELOW.iter().any(|end| before.ends_with(end)) {
            // The next block takes the space above it; between words, an empty line.
            let next = &out[at..];
            let tag_end = next.find('>').unwrap_or(0);
            let opens_block = next.starts_with('<') && !next.starts_with("</") && {
                let name: String = next[1..].chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
                BLOCKS.contains(&name.as_str()) && !next[..tag_end].contains(' ')
            };
            if opens_block {
                out.insert_str(at + tag_end, GAP);
            } else {
                out.insert_str(at, EMPTY_LINE);
            }
        }
    } else if words && *breaks > 0 {
        out.insert_str(at, &"<br>".repeat((*breaks).min(2)));
    }
    *paragraph = false;
    *breaks = 0;
}

/// Plain text as HTML: escaped, its web links clickable and shown by their site
/// ("example.org/…"), its lines kept.
pub fn linkify(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 64);
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push_str("<br>");
        }
        let mut rest = line;
        while let Some((at, length, url)) = next_link(rest) {
            out.push_str(&escape(&rest[..at]));
            let url = url.as_ref();
            let site = url.split("://").nth(1).unwrap_or(url).split(['/', '?', '#']).next().unwrap_or(url);
            let shown = if url.trim_end_matches('/').ends_with(site) { site.to_string() } else { format!("{site}/…") };
            out.push_str(&format!("<a href=\"{}\">{}</a>", escape(url), escape(&shown)));
            rest = &rest[at + length..];
        }
        out.push_str(&escape(rest));
    }
    out
}

/// A plain text message's own words as HTML paragraphs: its blank lines part
/// them, a run of them one break, none before the first words or after the
/// last; within a paragraph its lines are kept, its links made (`linkify`).
/// The reader gives a paragraph the app's own space below it, as HTML mail's.
pub fn paragraphs(text: &str) -> String {
    fn flush(lines: &mut Vec<&str>, out: &mut String) {
        if !lines.is_empty() {
            out.push_str("<p>");
            out.push_str(&linkify(&lines.join("\n")));
            out.push_str("</p>");
            lines.clear();
        }
    }
    let mut out = String::with_capacity(text.len() + 64);
    let mut lines: Vec<&str> = Vec::new();
    for line in text.split('\n') {
        if line.trim().is_empty() {
            flush(&mut lines, &mut out);
        } else {
            lines.push(line.trim_end());
        }
    }
    flush(&mut lines, &mut out);
    out
}

/// Plain text as HTML, its web links clickable and shown whole, as written
/// (a text's: a link's site said alone would hide where it leads, 25 October
/// 2026); escaped, its lines kept. Only http and https become links: the
/// window opens them in the browser, never Sioul itself.
pub fn linkify_whole(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 64);
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push_str("<br>");
        }
        let mut rest = line;
        while let Some((at, length, url)) = next_link(rest) {
            out.push_str(&escape(&rest[..at]));
            out.push_str(&format!("<a href=\"{}\">{}</a>", escape(&url), escape(&rest[at..at + length])));
            rest = &rest[at + length..];
        }
        out.push_str(&escape(rest));
    }
    out
}

/// The next web address of a text: where it starts, how long its words are
/// (up to a space, a bracket or a quote, without the stop that ends its
/// sentence), and where it leads: "http://…" or "https://…", capitals aside,
/// and a word that starts by "www.", to which "https://" is given. One search
/// for all: searched apart, a line of a thousand "https://" links had its
/// whole rest read again for an "http://" before each of them.
pub(crate) fn next_link(text: &str) -> Option<(usize, usize, std::borrow::Cow<'_, str>)> {
    let starts = |at: usize, word: &str| text.as_bytes().get(at..at + word.len()).is_some_and(|found| found.eq_ignore_ascii_case(word.as_bytes()));
    let mut before = None;
    for (at, c) in text.char_indices() {
        let inside = before.is_some_and(|b: char| b.is_alphanumeric() || matches!(b, '.' | '/' | '@' | '-' | '_' | ':'));
        before = Some(c);
        let scheme = match c {
            'h' | 'H' => ["https://", "http://"].into_iter().find(|scheme| starts(at, scheme)).map_or(0, str::len),
            _ => 0,
        };
        let bare = matches!(c, 'w' | 'W') && !inside && starts(at, "www.");
        if scheme == 0 && !bare {
            continue;
        }
        let rest = &text[at..];
        let length = rest.find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | ')' | ']')).unwrap_or(rest.len());
        let words = rest[..length].trim_end_matches(['.', ',', ';', ':', '!', '?']);
        if scheme > 0 && words.len() > scheme {
            return Some((at, words.len(), words.into()));
        }
        // "www." then a name and its ending, letters alone ("www.example.org").
        // What stands before an "@" is a name, never the site it leads to.
        let site = words.split(['/', '?', '#']).next().unwrap_or("");
        let host = site.split(':').next().unwrap_or("");
        if bare && !site.contains('@') && host["www.".len().min(host.len())..].rsplit_once('.').is_some_and(|(name, end)| !name.is_empty() && !name.starts_with('.') && end.chars().count() >= 2 && end.chars().all(char::is_alphabetic)) {
            return Some((at, words.len(), format!("https://{words}").into()));
        }
    }
    None
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// One attachment's name and bytes, to open or save it.
/// The iCalendar a message carries, inline or attached (an invitation, RFC 6047):
/// the part with a METHOD first, as Gmail and Outlook send both.
pub fn calendar(path: &Path) -> Option<String> {
    let raw = crate::files::read(path).ok()?;
    let raw = crate::smime::plain(&raw);
    let message = MessageParser::default().parse(&*raw)?;
    calendar_in(&message)
}

/// `calendar`, of a message parsed already.
pub fn calendar_in(message: &mail_parser::Message<'_>) -> Option<String> {
    let mut found: Vec<String> = message
        .parts
        .iter()
        .filter(|part| is_calendar(part))
        .filter_map(|part| match &part.body {
            mail_parser::PartType::Text(text) => Some(text.to_string()),
            mail_parser::PartType::Binary(bytes) | mail_parser::PartType::InlineBinary(bytes) => String::from_utf8(bytes.to_vec()).ok(),
            _ => None,
        })
        .filter(|text| text.contains("BEGIN:VCALENDAR"))
        .collect();
    found.sort_by_key(|text| !text.contains("METHOD:"));
    found.into_iter().next()
}

/// Whether a part is an iCalendar object, by its type: `text/calendar`, or
/// `application/ics` as Google Calendar and Outlook attach theirs.
fn is_calendar(part: &mail_parser::MessagePart<'_>) -> bool {
    part.content_type().is_some_and(|t| {
        let kind = format!("{}/{}", t.ctype(), t.subtype().unwrap_or("")).to_ascii_lowercase();
        kind == "text/calendar" || kind == "application/ics"
    })
}

pub fn attachment(path: &Path, index: u32) -> Option<(String, Vec<u8>)> {
    attachment_from(&crate::files::read(path).ok()?, index)
}

/// A message sent as an attachment, as it reads: whom it is from, its subject, its text (its HTML
/// version's words when it has no other). Its own bytes may hide them (base64).
pub fn attached_words(raw: &[u8]) -> Option<String> {
    let raw = &*crate::smime::plain(raw);
    let message = MessageParser::default().parse(raw)?;
    let from = people(message.from()).iter().map(|p| [p.name.clone().unwrap_or_default(), p.address.clone().map(|a| format!("<{a}>")).unwrap_or_default()].join(" ").trim().to_string()).collect::<Vec<_>>().join(", ");
    let text = text_of(&message).unwrap_or_default();
    Some(format!("From: {from}\nSubject: {}\n\n{text}", message.subject().unwrap_or_default()))
}

/// An attachment from a message's bytes: its name and content.
pub fn attachment_from(raw: &[u8], index: u32) -> Option<(String, Vec<u8>)> {
    let raw = &*crate::smime::plain(raw);
    let message = MessageParser::default().parse(raw)?;
    let part = message.attachments().nth(index as usize)?;
    Some((part_name(part, index as usize), part.contents().to_vec()))
}

fn people(address: Option<&Address>) -> Vec<Person> {
    address.map_or_else(Vec::new, |a| {
        a.iter().map(|p| Person { name: p.name().map(str::to_string), address: p.address().map(str::to_string) }).collect()
    })
}

/// An attachment's name, as the reader lists it and saves it (`file_name`):
/// a calendar part sent with no name of its own (an invitation's or an
/// answer's `text/calendar` beside the text, RFC 6047 §2.4) is
/// "invite.ics", as Thunderbird and Google Calendar name theirs, never
/// "attachment-1"; another nameless part keeps its number.
fn part_name(part: &mail_parser::MessagePart<'_>, index: usize) -> String {
    match part.attachment_name().filter(|name| !name.trim().is_empty()) {
        None if is_calendar(part) => "invite.ics".to_string(),
        name => file_name(name, index),
    }
}

/// A name safe to write in a folder, on every system, since what is saved may
/// be synced to another: no path, no control characters, none of the
/// characters Windows forbids (`"report.pdf:x"` would write a hidden stream
/// there), no dot or space at the end, and no device's name ("nul.txt"); the
/// extension kept.
fn file_name(name: Option<&str>, index: usize) -> String {
    let base = name.and_then(|n| n.rsplit(['/', '\\']).next()).unwrap_or("").trim();
    let clean: String = base.chars().filter(|c| !c.is_control()).map(|c| if "<>:\"|?*".contains(c) { '_' } else { c }).collect();
    let clean = clean.trim_start_matches('.').trim().trim_end_matches(['.', ' ']);
    if clean.is_empty() {
        return format!("attachment-{}", index + 1);
    }
    let stem = clean.split('.').next().unwrap_or(clean).trim_end().to_ascii_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit());
    if device { format!("_{clean}") } else { clean.to_string() }
}

/// Cuts a message's text into parts (see `Part`), its quoted history read
/// with the words in use (`words::current`).
pub fn parts(text: &str) -> Vec<Part> {
    parts_with(&crate::words::current().quotes, text)
}

/// The words of `words::Quotes`, folded once for a whole text, not once per line.
struct Folded {
    openings: Vec<String>,
    header_names: Vec<String>,
    from_names: Vec<String>,
    enough_names: Vec<String>,
    wrote: Vec<String>,
}

impl Folded {
    fn of(q: &crate::words::Quotes) -> Folded {
        let fold = |list: &[String]| list.iter().map(|w| crate::words::folded(w)).filter(|w| !w.is_empty()).collect();
        Folded { openings: fold(&q.openings), header_names: fold(&q.header_names), from_names: fold(&q.from_names), enough_names: fold(&q.enough_names), wrote: fold(&q.wrote) }
    }
}

/// What `parts_with` looks ahead for, read once from the end of the text: each
/// line's header field, where each run of header fields ends and whether it
/// names a subject or a date, and the next line that is not blank. Looked for
/// again from every line, they made the work grow with the square of the
/// lines: 8,000 lines of "From: x" took half a minute.
struct Ahead {
    fields: Vec<Option<(String, String)>>,
    run_end: Vec<usize>,
    enough: Vec<bool>,
    next_filled: Vec<Option<usize>>,
}

impl Ahead {
    fn of(words: &Folded, lines: &[&str]) -> Ahead {
        let n = lines.len();
        let fields: Vec<Option<(String, String)>> = lines.iter().map(|line| header_field(words, line)).collect();
        let (mut run_end, mut enough, mut next_filled) = (vec![n; n + 1], vec![false; n + 1], vec![None; n + 1]);
        let mut filled = None;
        for i in (0..n).rev() {
            if let Some((name, _)) = &fields[i] {
                run_end[i] = run_end[i + 1];
                enough[i] = enough[i + 1] || words.enough_names.contains(&crate::words::folded(name));
            } else {
                run_end[i] = i;
            }
            next_filled[i] = filled;
            if !lines[i].trim().is_empty() {
                filled = Some(i);
            }
        }
        Ahead { fields, run_end, enough, next_filled }
    }

    /// A block of repeated headers starting at `i`: at least a sender and a
    /// subject or a date among consecutive "Name: value" lines. Returns them
    /// and the line after.
    fn header_block_at(&self, words: &Folded, i: usize) -> Option<(Vec<(String, String)>, usize)> {
        let (name, _) = self.fields.get(i)?.as_ref()?;
        let end = self.run_end[i];
        (words.from_names.contains(&crate::words::folded(name)) && end - i >= 2 && self.enough[i]).then(|| (self.fields[i..end].iter().flatten().cloned().collect(), end))
    }
}

/// Cuts a message's text into parts with these words (`words::Quotes`): the
/// lines that open a forwarded or answered message, the header names of a
/// repeated header block, the endings of an attribution, in any language
/// your correspondents' mail programs write them. Each line is read a set
/// number of times, whatever comes after it (`Ahead`).
pub fn parts_with(q: &crate::words::Quotes, text: &str) -> Vec<Part> {
    let words = Folded::of(q);
    let lines: Vec<&str> = text.lines().collect();
    let ahead = Ahead::of(&words, &lines);
    let mut parts: Vec<Part> = Vec::new();
    let mut i = 0;
    // After the headers of a message answered or forwarded, the rest is that message.
    let mut quoted_below = 0u8;
    while i < lines.len() {
        let line = lines[i];
        let lower = line.trim().to_lowercase();
        let folded = crate::words::folded(line);
        if words.openings.iter().any(|o| folded.starts_with(o.as_str())) || is_separator(&lower) && ahead.header_block_at(&words, i + 1).is_some() {
            i += 1;
            continue;
        }
        if let Some((fields, next)) = ahead.header_block_at(&words, i) {
            parts.push(Part::Headers { fields });
            quoted_below = quoted_below.saturating_add(1);
            i = next;
            continue;
        }
        if is_attribution(&words, &folded, ahead.next_filled[i].map(|j| lines[j])) {
            take_previous_line_into_attribution(q, &mut parts, line);
            i += 1;
            continue;
        }
        if line == "-- " || line == "--" {
            push(&mut parts, Part::Signature { text: String::new() });
            i += 1;
            continue;
        }
        let (depth, content) = quote_depth(line);
        let depth = depth.saturating_add(quoted_below);
        let in_signature = matches!(parts.last(), Some(Part::Signature { .. })) && depth == 0;
        let part = if in_signature {
            Part::Signature { text: content.to_string() }
        } else if depth > 0 {
            Part::Quote { depth, text: content.to_string() }
        } else {
            Part::Text { text: content.to_string() }
        };
        push(&mut parts, part);
        i += 1;
    }
    parts.into_iter().filter_map(tidy).collect()
}

/// Adds a line to the last part when it is of the same kind, else starts a new part.
fn push(parts: &mut Vec<Part>, part: Part) {
    match (parts.last_mut(), part) {
        (Some(Part::Text { text }), Part::Text { text: more })
        | (Some(Part::Signature { text }), Part::Signature { text: more }) => {
            text.push('\n');
            text.push_str(&more);
        }
        (Some(Part::Quote { depth, text }), Part::Quote { depth: d, text: more }) if *depth == d => {
            text.push('\n');
            text.push_str(&more);
        }
        (_, part) => parts.push(part),
    }
}

/// Trims blank lines around a part; empty parts go.
fn tidy(part: Part) -> Option<Part> {
    let trim = |t: String| t.trim_matches('\n').trim_end().to_string();
    let part = match part {
        Part::Text { text } => Part::Text { text: trim(text) },
        Part::Signature { text } => Part::Signature { text: trim(text) },
        Part::Quote { depth, text } => Part::Quote { depth, text: trim(text) },
        other => other,
    };
    let empty = match &part {
        Part::Text { text } | Part::Signature { text } | Part::Quote { text, .. } | Part::Attribution { text } => text.trim().is_empty(),
        Part::Headers { fields } => fields.is_empty(),
    };
    (!empty).then_some(part)
}

/// "> > text" → (2, "text").
fn quote_depth(line: &str) -> (u8, &str) {
    let mut depth = 0u8;
    let mut rest = line;
    loop {
        let trimmed = rest.trim_start();
        match trimmed.strip_prefix('>') {
            Some(after) => {
                depth = depth.saturating_add(1);
                rest = after;
            }
            None => break,
        }
    }
    (depth, if depth > 0 { rest.strip_prefix(' ').unwrap_or(rest) } else { line })
}

/// Outlook's line of underscores before "De :".
fn is_separator(lower: &str) -> bool {
    lower.len() >= 10 && lower.chars().all(|c| c == '_' || c == '-')
}

/// "Name: value", with a header name, possibly with a space before the colon.
fn header_field(words: &Folded, line: &str) -> Option<(String, String)> {
    let (name, value) = line.split_once(':')?;
    let key = crate::words::folded(name.trim().trim_start_matches(['*', '>', ' ']));
    words.header_names.contains(&key).then(|| (name.trim().trim_matches('*').trim().to_string(), value.trim().to_string()))
}

/// "On Thu, 1 Oct 2026, Jean wrote:" or "Le jeu. 1 oct. 2026, Jean a écrit :"
/// (`folded`), right before a quote (`next`, the next line that is not blank).
fn is_attribution(words: &Folded, folded: &str, next: Option<&str>) -> bool {
    words.wrote.iter().any(|e| folded.ends_with(e.as_str())) && next.is_some_and(|l| quote_depth(l).0 > 0)
}

/// Gmail cuts long attributions in two: "Le jeu. 1 oct. 2026 à 12:03, Jean <" and
/// "jean@example.org> a écrit :". The first half is taken back from the text.
fn take_previous_line_into_attribution(q: &crate::words::Quotes, parts: &mut Vec<Part>, line: &str) {
    let mut attribution = line.trim().to_string();
    if let Some(Part::Text { text } | Part::Signature { text }) = parts.last_mut() {
        let trimmed = text.trim_end_matches('\n');
        let (before, last) = match trimmed.rsplit_once('\n') {
            Some((before, last)) => (before.to_string(), last.to_string()),
            None => (String::new(), trimmed.to_string()),
        };
        let starts = q.attribution_starts.iter().map(|s| s.trim()).any(|s| !s.is_empty() && last.starts_with(&format!("{s} ")));
        if starts && !last.trim_end().ends_with('.') {
            attribution = format!("{} {attribution}", last.trim());
            *text = before;
        }
    }
    parts.push(Part::Attribution { text: attribution });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `spacing` with no picture.
    fn spaced(html: &str) -> String {
        spacing(html, &mut Pictures::none())
    }

    /// A text's links, clickable and shown whole; nothing else becomes markup (25 October 2026).
    #[test]
    fn a_texts_links_are_shown_whole() {
        let html = linkify_whole("Suivi : https://colis.example/t?id=1&x=2. <img src=x> javascript:alert(1) smsto:+331\nhttp:// seul");
        assert!(html.contains("<a href=\"https://colis.example/t?id=1&amp;x=2\">https://colis.example/t?id=1&amp;x=2</a>."), "{html}");
        assert!(html.contains("&lt;img src=x&gt;") && !html.contains("<img"), "{html}");
        assert!(!html.contains("href=\"javascript") && !html.contains("href=\"smsto"), "{html}");
        assert!(html.contains("<br>http://") && html.matches("<a ").count() == 1, "an address with nothing after it is no link: {html}");
        let html = linkify_whole("See www.example.org/parcel?id=1, or HTTPS://example.org; not me@www.example.org, www. nor www.v2");
        assert!(!linkify_whole("www.example.org:80@elsewhere.example").contains("<a "), "what stands before an @ is no site");
        assert!(html.starts_with("See <a href=\"https://www.example.org/parcel?id=1\">www.example.org/parcel?id=1</a>, or <a href=\"HTTPS://example.org\">HTTPS://example.org</a>; not me@www"), "{html}");
        assert_eq!(html.matches("<a ").count(), 2, "{html}");
    }

    fn kinds(parts: &[Part]) -> Vec<String> {
        parts
            .iter()
            .map(|p| match p {
                Part::Text { .. } => "text".to_string(),
                Part::Attribution { .. } => "attribution".to_string(),
                Part::Quote { depth, .. } => format!("quote{depth}"),
                Part::Headers { .. } => "headers".to_string(),
                Part::Signature { .. } => "signature".to_string(),
            })
            .collect()
    }

    #[test]
    fn a_reply_with_quotes_and_a_signature() {
        let text = "Merci, c'est noté.\n\n-- \nJean\n\nLe jeu. 1 oct. 2026 à 12:03, Marie Exemple <\nmarie@example.org> a écrit :\n> Bonjour,\n> Voici le document.\n>> Plus ancien.\n";
        let reply = parts(text);
        assert_eq!(kinds(&reply), ["text", "signature", "attribution", "quote1", "quote2"]);
        assert_eq!(reply[0], Part::Text { text: "Merci, c'est noté.".into() });
        assert_eq!(reply[1], Part::Signature { text: "Jean".into() });
        assert_eq!(reply[2], Part::Attribution { text: "Le jeu. 1 oct. 2026 à 12:03, Marie Exemple < marie@example.org> a écrit :".into() });
        assert_eq!(reply[3], Part::Quote { depth: 1, text: "Bonjour,\nVoici le document.".into() });
    }

    #[test]
    fn outlook_answers_and_forwards() {
        let outlook = "Bonjour,\nCi-joint.\n\n________________________________\nDe : Marie Exemple <marie@example.org>\nEnvoyé : jeudi 1 octobre 2026 12:03\nÀ : Jean <jean@example.org>\nObjet : RE: Dossier\n\nBonjour Jean,\nLe dossier est complet.\n";
        let answer = parts(outlook);
        assert_eq!(kinds(&answer), ["text", "headers", "quote1"]);
        let Part::Headers { fields } = &answer[1] else { panic!() };
        assert_eq!(fields[0], ("De".to_string(), "Marie Exemple <marie@example.org>".to_string()));
        assert_eq!(fields.len(), 4);
        let forward = "Pour info.\n\n---------- Forwarded message ---------\nFrom: Shop <shop@example.org>\nDate: Thu, 1 Oct 2026\nSubject: Order\nTo: <jean@example.org>\n\nYour order is confirmed.\n";
        assert_eq!(kinds(&parts(forward)), ["text", "headers", "quote1"]);
        // A German mail program's forward, once its words are added.
        let german = "Siehe unten.\n\n---------- Weitergeleitete Nachricht ---------\nVon: Shop <shop@example.org>\nDatum: Do., 1. Okt. 2026\nBetreff: Bestellung\nAn: <jean@example.org>\n\nIhre Bestellung ist bestätigt.\n";
        let builtin = crate::words::Words::builtin();
        assert_eq!(kinds(&parts_with(&builtin.quotes, german)), ["text"]);
        let mut q = builtin.quotes.clone();
        q.openings.push("---------- Weitergeleitete Nachricht ---------".into());
        q.header_names.extend(["Von", "Datum", "Betreff", "An"].map(String::from));
        q.from_names.push("Von".into());
        q.enough_names.extend(["Betreff", "Datum"].map(String::from));
        assert_eq!(kinds(&parts_with(&q, german)), ["text", "headers", "quote1"]);
    }

    #[test]
    fn html_is_made_safe_and_its_history_folded() {
        let html = "<html><head><style>p{color:red}</style><title>x</title></head><body>\
            <table><tr><td><h1>Hello</h1><p style=\"color:red\">Read <a href=\"https://shop.example/x?t=1\" onclick=\"evil()\">this</a>.</p>\
            <img src=\"https://tracker.example/pixel.gif\"><script>alert(1)</script><form><input></form></td></tr></table>\
            <div class=\"gmail_quote\">On Thu, Jane wrote:<blockquote>Old text</blockquote></div></body></html>";
        let safe = safe_html(html);
        assert_eq!(safe.remote, ["https://tracker.example/pixel.gif"], "a picture of the network, not brought: counted, not shown");
        for gone in ["<img", "tracker", "<script", "alert", "style", "onclick", "<form", "<input", "<table", "<td", "<h1", "color"] {
            assert!(!safe.main.contains(gone), "{gone} in {}", safe.main);
        }
        assert!(safe.main.contains("<p><b>Hello</b></p>"), "{}", safe.main);
        assert!(safe.main.contains("<a href=\"https://shop.example/x?t=1\">this</a>"), "{}", safe.main);
        let quoted = safe.quoted.unwrap();
        assert!(quoted.contains("Old text") && !safe.main.contains("Old text"));
        assert!(!clean_html("<a href=\"javascript:alert(1)\">x</a>", &mut Pictures::none()).contains("javascript"));
        // No link to a file or a share of this computer, no attribute but the address.
        for relative in ["../../Downloads/run.desktop", "//host.example/share/x", "x.sh"] {
            assert!(!clean_html(&format!("<a href=\"{relative}\">x</a>"), &mut Pictures::none()).contains("href"), "{relative}");
        }
        assert_eq!(clean_html("<table title=\"t\" lang=\"fr\"><tr><td>x</td></tr></table>", &mut Pictures::none()), "<div><div><div>x</div></div></div>");
    }

    /// A picture the text shows (`cid:`) is in its place there and not listed
    /// again among the attachments (mail-html design, part 0, found 5); one
    /// the text does not name stays listed, and each keeps its index.
    #[test]
    fn a_picture_the_text_shows_is_not_listed_again() {
        use mail_builder::mime::MimePart;
        let picture = png(40, 20);
        let raw = mail_builder::MessageBuilder::new()
            .from(("Jane", "jane@example.org"))
            .to("me@example.net")
            .subject("The logo")
            .body(MimePart::new(
                "multipart/mixed",
                vec![
                    MimePart::new("multipart/related", vec![MimePart::new("text/html", "<p>Our logo: <img src=\"cid:Logo@example.org\"></p>"), MimePart::new("image/png", picture.clone()).inline().cid("logo@example.org")]),
                    MimePart::new("image/png", picture.clone()).attachment("other.png").cid("unused@example.org"),
                    MimePart::new("application/pdf", b"%PDF-1.4 lease".to_vec()).attachment("lease.pdf"),
                ],
            ))
            .write_to_vec()
            .unwrap();
        let reading = read_bytes_with(&raw, Some(HashMap::new())).unwrap();
        let names: Vec<&str> = reading.attachments.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["other.png", "lease.pdf"]);
        assert_eq!(attachment_from(&raw, reading.attachments[0].index).unwrap().0, "other.png");
        assert!(reading.html.unwrap().main.contains("<img src=\"data:image/png;base64,"), "the picture shows in the text");
    }

    /// A picture the text names but does not draw stays listed among the
    /// attachments, to be opened, saved, forwarded or given to an agent: one
    /// with a side over `LARGEST_SIDE`, the third of three photos past
    /// `MOST_PIXELS`, and any picture when pictures are not shown (an agent,
    /// the command line, a reply's quote). A forward embeds what it draws
    /// and lists the rest.
    #[test]
    fn a_picture_the_text_does_not_draw_stays_listed() {
        use mail_builder::mime::MimePart;
        let message = |pictures: Vec<(&str, Vec<u8>)>| {
            let html = pictures.iter().map(|(id, _)| format!("<img src=\"cid:{id}\">")).collect::<String>();
            let mut related = vec![MimePart::new("text/html", format!("<p>Photos: {html}</p>"))];
            related.extend(pictures.into_iter().map(|(id, bytes)| MimePart::new("image/png", bytes).inline().cid(id)));
            mail_builder::MessageBuilder::new().from(("Jane", "jane@example.org")).to("me@example.net").subject("Photos").body(MimePart::new("multipart/related", related)).write_to_vec().unwrap()
        };
        let listed = |reading: &Reading| reading.attachments.iter().map(|a| a.index).collect::<Vec<u32>>();
        // Too wide: not drawn, listed, and a forward attaches it rather than embedding it.
        let wide = message(vec![("wide@example.org", png(5000, 100))]);
        let shown = read_bytes_with(&wide, Some(HashMap::new())).unwrap();
        assert_eq!(listed(&shown), [0], "{:?}", shown.attachments);
        assert!(!shown.html.as_ref().unwrap().main.contains("data:image/png"), "not drawn");
        let (forward, embedded) = read_to_forward(&wide, false).unwrap();
        assert!(embedded.is_empty() && listed(&forward) == [0], "attached by a forward, never lost");
        assert_eq!(attachment_from(&wide, 0).unwrap().1, png(5000, 100));
        // Three photos of 12 megapixels: two drawn, the third past the budget listed.
        let photos = message(vec![("a@example.org", png(4096, 3000)), ("b@example.org", png(4096, 3000)), ("c@example.org", png(4096, 3000))]);
        let shown = read_bytes_with(&photos, Some(HashMap::new())).unwrap();
        assert_eq!(listed(&shown), [2], "{:?}", shown.attachments);
        let (forward, embedded) = read_to_forward(&photos, false).unwrap();
        assert_eq!((embedded.len(), listed(&forward)), (2, vec![2]), "two embedded, the third attached");
        // Pictures not shown (an agent, the command line): every picture listed.
        assert_eq!(listed(&read_bytes(&photos).unwrap()), [0, 1, 2]);
    }

    /// A table of data reads as a table (mail-html design, 1.3 e): one with
    /// header cells or a visible border, holding no other table, keeps its
    /// rows, its cells (an empty one too) and their spans; a layout table, or
    /// one that holds another, becomes blocks, as before.
    #[test]
    fn a_table_of_data_reads_as_a_table() {
        let kept = "<table border=\"1\" cellpadding=\"6\" cellspacing=\"0\">";
        let headed = clean_html("<p>Prices:</p><table><tr><th>Day</th><th>What</th></tr><tr><td colspan=\"2\">Monday</td></tr><tr><td>Tuesday</td><td></td></tr></table><p>After.</p>", &mut Pictures::none());
        assert!(headed.contains(kept) && headed.contains("<th>Day</th><th>What</th>"), "{headed}");
        assert!(headed.contains("<td colspan=\"2\">Monday</td>") && headed.contains("<td>Tuesday</td><td></td>"), "{headed}");
        assert!(!headed.contains("tbody") && headed.contains("<p>After.</p>"), "{headed}");
        let bordered = clean_html("<table border=\"2\"><tr><td>a</td><td>b</td></tr></table>", &mut Pictures::none());
        assert!(bordered.contains(kept) && bordered.contains("<td>a</td><td>b</td>"), "{bordered}");
        // Borders said by its cells' style, as word processors and spreadsheets write them.
        let cell = |words: &str| format!("<td style=\"border:solid windowtext 1.0pt;padding:0cm 5.4pt\">{words}</td>");
        let styled = clean_html(&format!("<table><tr>{}{}</tr><tr>{}{}</tr></table>", cell("a"), cell("b"), cell("c"), cell("d")), &mut Pictures::none());
        assert!(styled.contains(kept) && styled.contains("<td>a</td><td>b</td>") && !styled.contains("style=\"border"), "{styled}");
        // Layouts, invented after newsletters: a button, a framed card, a menu in one row, rules under rows, columns without a line.
        for layout in [
            "<table><tr><td style=\"border:1px solid #333\"><a href=\"https://a.example/\">Buy</a></td></tr></table>",
            "<table><tr><td style=\"border:1px solid #ddd\"><p>Title</p></td></tr><tr><td style=\"border:1px solid #ddd\">Words</td></tr></table>",
            "<table><tr><td style=\"border-right:1px solid #ddd\">Home</td><td style=\"border-right:1px solid #ddd\">Shop</td><td>Help</td></tr></table>",
            "<table><tr><td style=\"border-bottom:1px solid #ddd\">Item</td><td>1</td></tr><tr><td style=\"border:none\">Item</td><td style=\"border:0 solid\">2</td></tr></table>",
            "<table cellpadding=\"0\"><tr><td style=\"padding:4px\">Left</td><td>Right</td></tr><tr><td>a</td><td>b</td></tr></table>",
        ] {
            let read = clean_html(layout, &mut Pictures::none());
            assert!(!read.contains("<table") && !read.contains("style"), "{read}");
        }
        // A page's layout: blocks, as before; a table of data inside one stays a table.
        assert_eq!(clean_html("<table border=\"0\"><tr><td colspan=\"2\">x</td></tr></table>", &mut Pictures::none()), "<div><div><div>x</div></div></div>");
        let nested = clean_html("<table><tr><td><table><tr><th>A</th></tr><tr><td>1</td></tr></table></td></tr></table>", &mut Pictures::none());
        assert!(nested.starts_with("<div><div><div>") && nested.contains(kept) && nested.contains("<th>A</th>"), "{nested}");
        // A span that is not a small number goes.
        let odd = clean_html("<table><tr><th colspan=\"x\" rowspan=\"9999\">A</th></tr></table>", &mut Pictures::none());
        assert!(odd.contains("<th>A</th>"), "{odd}");
    }

    /// A table past its bounds reads as blocks: a row whose spans pass
    /// `MOST_TABLE_COLUMNS`, cells past `MOST_TABLE_CELLS`; a span of three
    /// digits is dropped; a table of two hundred cells stays one.
    #[test]
    fn a_table_past_its_bounds_reads_as_blocks() {
        let kept = "<table border=\"1\" cellpadding=\"6\" cellspacing=\"0\">";
        let wide = format!("<table border=\"1\"><tr>{}</tr></table>", "<td colspan=\"99\">x</td>".repeat(10));
        let out = clean_html(&wide, &mut Pictures::none());
        assert!(!out.contains(kept) && !out.contains("colspan"), "{}", &out[..out.len().min(200)]);
        let many = format!("<table border=\"1\">{}</table>", "<tr><td>a</td><td>b</td><td>c</td></tr>".repeat(700));
        assert!(!clean_html(&many, &mut Pictures::none()).contains(kept), "2100 cells: blocks");
        let fine = format!("<table border=\"1\">{}</table>", "<tr><td>a</td><td>b</td></tr>".repeat(100));
        assert!(clean_html(&fine, &mut Pictures::none()).contains(kept), "200 cells stay a table");
        let three = clean_html("<table><tr><th colspan=\"100\">A</th></tr></table>", &mut Pictures::none());
        assert!(three.contains("<th>A</th>"), "{three}");
    }

    /// A PNG's first bytes, enough for its type and size.
    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        bytes.extend(width.to_be_bytes());
        bytes.extend(height.to_be_bytes());
        bytes.extend([8, 6, 0, 0, 0]);
        bytes
    }

    /// Pictures on request (11 December 2026): those of the network are
    /// counted and shown only once brought; the message's own (`cid:`) and
    /// those written in (`data:`) show; a tracking picture never shows, nor
    /// counts, even brought; a link never leads to `data:` or `cid:`.
    #[test]
    fn pictures_show_as_asked_and_trackers_never() {
        use base64::Engine as _;
        let html = "<p>Hi<img src=\"https://news.example.org/a.png?u=1&amp;v=2\" width=\"300\"></p>\
            <img src=\"https://t.example.org/o.gif\" width=\"1\" height=\"1\"><img src=\"https://t.example.org/p.gif\" style=\"display: none\">\
            <img src=\"https://t.example.org/q.gif\" style=\"width:0px;height:0px\"><img src=\"https://news.example.org/a.png?u=1&amp;v=2\">\
            <img src=\"https://news.example.org/b.png\"><a href=\"data:text/html,x\">x</a><a href=\"cid:y\">y</a>";
        let none = safe_html(html);
        assert_eq!(none.remote, ["https://news.example.org/a.png?u=1&v=2", "https://news.example.org/b.png"], "each once, trackers out");
        // Hidden however its opacity is written (review N1).
        for style in ["opacity:0.0", "opacity: 0 !important", "OPACITY:0"] {
            assert!(tracking(None, None, style), "{style}");
        }
        assert!(!tracking(None, None, "opacity:0.5"));
        assert!(!none.main.contains("<img") && !none.main.contains("href"), "{}", none.main);
        // Brought: written in, at the size the message gives, the other side in proportion.
        let mut pictures = Pictures { shown: true, ..Pictures::default() };
        pictures.fetched.insert("https://news.example.org/a.png?u=1&v=2".into(), png(600, 200));
        pictures.fetched.insert("https://t.example.org/o.gif".into(), png(40, 40));
        pictures.fetched.insert("https://news.example.org/b.png".into(), png(1, 1));
        let shown = safe_html_with(html, &mut pictures);
        assert!(shown.remote.is_empty(), "{:?}", shown.remote);
        let data = base64::engine::general_purpose::STANDARD.encode(png(600, 200));
        assert_eq!(shown.main.matches("<img").count(), 2, "{}", shown.main);
        assert!(shown.main.contains(&format!("<img src=\"data:image/png;base64,{data}\" width=\"300\" height=\"100\">")), "{}", shown.main);
        assert!(shown.main.contains(&format!("<img src=\"data:image/png;base64,{data}\" width=\"600\" height=\"200\">")), "{}", shown.main);
        // Carried in the message, and written in.
        let raw = format!(
            "From: a@example.org\r\nTo: b@example.org\r\nSubject: hi\r\nMIME-Version: 1.0\r\nContent-Type: multipart/related; boundary=\"b\"\r\n\r\n\
             --b\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<p>Logo <img src=\"cid:Logo@Example.org\"> and <img src=\"data:image/png;base64,{}\"></p>\r\n\
             --b\r\nContent-Type: image/png\r\nContent-ID: <logo@example.org>\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n--b--\r\n",
            base64::engine::general_purpose::STANDARD.encode(png(20, 10)),
            base64::engine::general_purpose::STANDARD.encode(png(64, 32))
        );
        let read = read_bytes_with(raw.as_bytes(), Some(HashMap::new())).unwrap().html.unwrap();
        assert!(read.main.contains("width=\"64\" height=\"32\"") && read.main.contains("width=\"20\" height=\"10\""), "{}", read.main);
        assert!(read.remote.is_empty());
        // A reply's quote and the command line read no picture at all.
        assert!(!read_bytes(raw.as_bytes()).unwrap().html.unwrap().main.contains("<img"));
    }

    /// One budget per message for the pictures it writes (review B1, 11 December
    /// 2026): a picture of its own named a thousand times is written
    /// `MOST_PICTURES` times at most, its bytes counted each time; a picture
    /// too large to draw is left out from its header alone; the words stay.
    #[test]
    fn a_message_s_pictures_keep_to_one_budget() {
        use base64::Engine as _;
        let logo = png(200, 100);
        let html = format!("<p>Start</p>{}<p>End</p>", "<img src=\"cid:a@example.org\">".repeat(1000));
        let raw = format!(
            "From: a@example.org\r\nTo: b@example.org\r\nSubject: many\r\nMIME-Version: 1.0\r\nContent-Type: multipart/related; boundary=\"b\"\r\n\r\n\
             --b\r\nContent-Type: text/html; charset=utf-8\r\n\r\n{html}\r\n\
             --b\r\nContent-Type: image/png\r\nContent-ID: <a@example.org>\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n--b--\r\n",
            base64::engine::general_purpose::STANDARD.encode(&logo)
        );
        let read = read_bytes_with(raw.as_bytes(), Some(HashMap::new())).unwrap().html.unwrap();
        assert_eq!(read.main.matches("<img").count(), MOST_PICTURES);
        assert!(read.main.contains("Start") && read.main.contains("End"), "the words stay");
        assert!(read.main.len() < MOST_PICTURES * (logo.len() * 2 + 100) + 1000, "{}", read.main.len());
        // Bytes: written ones counted, a source brought or carried alike.
        let big = {
            let mut b = png(1000, 1000);
            b.resize(3 * 1024 * 1024, 0);
            b
        };
        let mut pictures = Pictures { shown: true, ..Pictures::default() };
        pictures.carried.insert("big".into(), big);
        let many = safe_html_with(&"<img src=\"cid:big\">".repeat(40), &mut pictures);
        assert_eq!(many.main.matches("<img").count(), MOST_PICTURE_BYTES / (3 * 1024 * 1024));
        // Pixels: a flat picture too large to draw, by its header alone; and their sum.
        let mut pictures = Pictures { shown: true, ..Pictures::default() };
        pictures.carried.insert("huge".into(), png(8000, 7999));
        pictures.carried.insert("wide".into(), png(4000, 4000));
        let drawn = safe_html_with(&format!("<img src=\"cid:huge\">{}", "<img src=\"cid:wide\">".repeat(5)), &mut pictures);
        assert_eq!(drawn.main.matches("<img").count(), usize::try_from(MOST_PIXELS / (4000 * 4000)).unwrap());
        // A picture written in, too long to be one, is not decoded.
        let mut pictures = Pictures { shown: true, ..Pictures::default() };
        let long = format!("<img src=\"data:image/png;base64,{}\">", "A".repeat(LARGEST_PICTURE / 3 * 4 + 400));
        assert!(!safe_html_with(&long, &mut pictures).main.contains("<img"));
        // The network's pictures, counted once each and `MOST_COUNTED` at most.
        let counted = safe_html(&(0..1500).map(|n| format!("<img src=\"https://t.example.org/{n}.png\"><img src=\"https://t.example.org/{n}.png\">")).collect::<String>());
        assert_eq!(counted.remote.len(), MOST_COUNTED);
    }

    #[test]
    fn plain_links_show_their_site() {
        assert_eq!(
            linkify("See https://www.example.org/very/long?tracking=1, then <reply>.\nThanks"),
            "See <a href=\"https://www.example.org/very/long?tracking=1\">www.example.org/…</a>, then &lt;reply&gt;.<br>Thanks"
        );
        assert_eq!(linkify("https://example.org/"), "<a href=\"https://example.org/\">example.org</a>");
    }

    /// An iMIP message as Nextcloud sends it (its shape read from a real one,
    /// 10 December 2026; addresses and words invented): multipart/mixed, the
    /// text and the HTML as alternatives, then the calendar as its own part,
    /// `text/calendar; method=REQUEST; name=event.ics`, base64, with
    /// `Content-Disposition: inline`; its zone's first change after the
    /// meeting. Its calendar is found and read as an invitation, listed by
    /// its name. And an answer as Sioul sent them until 11 December 2026
    /// (the text and a nameless `text/calendar; method=REPLY`, quoted-printable,
    /// as alternatives): its calendar found, listed as "invite.ics", never
    /// "attachment-1".
    #[test]
    fn a_nextcloud_invitation_and_a_nameless_answer_are_read() {
        use base64::Engine as _;
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sabre//Sabre VObject 4.5.6//EN\r\nCALSCALE:GREGORIAN\r\nMETHOD:REQUEST\r\n\
                   BEGIN:VTIMEZONE\r\nTZID:Europe/Paris\r\nBEGIN:DAYLIGHT\r\nDTSTART:20270328T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0200\r\nTZNAME:CEST\r\nEND:DAYLIGHT\r\n\
                   BEGIN:STANDARD\r\nDTSTART:20271031T030000\r\nRRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\r\nTZOFFSETFROM:+0200\r\nTZOFFSETTO:+0100\r\nTZNAME:CET\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n\
                   BEGIN:VEVENT\r\nUID:nextcloud-shape-1\r\nCREATED:20261210T132919Z\r\nDTSTART;TZID=Europe/Paris:20270115T100000\r\nDTEND;TZID=Europe/Paris:20270115T103000\r\n\
                   SUMMARY:Planning — team\r\nORGANIZER:mailto:ana@example.org\r\n\
                   ATTENDEE;ROLE=REQ-PARTICIPANT;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:sam.exemple@example.n\r\n et\r\n\
                   LAST-MODIFIED:20261210T132920Z\r\nLOCATION:https://cloud.example.org/call/abc\r\nDTSTAMP:20261210T132924Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let encoded = base64::engine::general_purpose::STANDARD.encode(ics);
        let wrapped: Vec<&str> = encoded.as_bytes().chunks(76).map(|c| std::str::from_utf8(c).unwrap()).collect();
        let request = format!(
            "From: Ana via Cloud <noreply@cloud.example.org>\r\nReply-To: ana@example.org\r\nTo: sam.exemple@example.net\r\nSubject: Invitation: Planning\r\nDate: Thu, 10 Dec 2026 13:29:24 +0000\r\n\
             Message-ID: <shape-1@cloud.example.org>\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=krbQbkp-\r\n\r\n\
             --krbQbkp-\r\nContent-Type: multipart/alternative; boundary=f2R5pMf1\r\n\r\n\
             --f2R5pMf1\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\nAna has invited you to =C2=BBPlanning=C2=AB\r\n\
             --f2R5pMf1\r\nContent-Type: text/html; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n<p>Ana has invited you to Planning</p>\r\n\
             --f2R5pMf1--\r\n\r\n\
             --krbQbkp-\r\nContent-Type: text/calendar; method=REQUEST; charset=\"utf-8\"; name=event.ics\r\nContent-Transfer-Encoding: base64\r\nContent-Disposition: inline; name=event.ics; filename=event.ics\r\n\r\n{}\r\n\
             --krbQbkp---\r\n",
            wrapped.join("\r\n")
        );
        let message = MessageParser::default().parse(request.as_bytes()).unwrap();
        let found = calendar_in(&message).expect("its calendar found");
        assert!(found.contains("METHOD:REQUEST") && found.contains("UID:nextcloud-shape-1"), "{found}");
        let zone = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
        let asked = crate::agenda::invitation(&found, &zone).expect("read as an invitation");
        assert_eq!((asked.method.as_str(), asked.uid.as_str(), asked.summary.as_str()), ("REQUEST", "nextcloud-shape-1", "Planning — team"));
        assert_eq!(asked.organizer_address, "ana@example.org");
        let at = jiff::civil::date(2027, 1, 15).at(10, 0, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        assert_eq!(asked.start, at, "10:00 in Paris, though the zone's first change comes after it");
        let names: Vec<String> = read_bytes(request.as_bytes()).unwrap().attachments.into_iter().map(|a| a.name).collect();
        assert_eq!(names, ["event.ics"]);
        let reply = "From: <sam.exemple@example.net>\r\nTo: <ana@example.org>\r\nSubject: Maybe: Planning\r\nMIME-Version: 1.0\r\n\
                     Content-Type: multipart/alternative;\r\n boundary=\"18efe8127a20c20f\"\r\n\r\n\
                     --18efe8127a20c20f\r\nContent-Type: text/plain; charset=\"utf-8\"\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\nsam.exemple@example.net may come: Planning.\r\n\
                     --18efe8127a20c20f\r\nContent-Type: text/calendar; method=\"REPLY\"; charset=\"utf-8\"\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n\
                     BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//Sioul//EN\r\nMETHOD:REPLY\r\nBEGIN:VEVENT\r\nUID:nextcloud-shape-1\r\nSUMMARY:Planning\r\nORGANIZER:mailto:ana@example.org\r\n\
                     ATTENDEE;ROLE=3DREQ-PARTICIPANT;PARTSTAT=3DTENTATIVE:mailto:sam.exemple@example.n=\r\net\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n\
                     --18efe8127a20c20f--\r\n";
        let message = MessageParser::default().parse(reply.as_bytes()).unwrap();
        let found = calendar_in(&message).expect("the answer's calendar found");
        assert!(found.contains("METHOD:REPLY") && found.contains("PARTSTAT=TENTATIVE"), "{found}");
        let names: Vec<String> = read_bytes(reply.as_bytes()).unwrap().attachments.into_iter().map(|a| a.name).collect();
        assert_eq!(names, ["invite.ics"], "a nameless calendar part named as mail programs name theirs");
        assert_eq!(attachment_from(reply.as_bytes(), 0).map(|(name, _)| name).as_deref(), Some("invite.ics"), "saved by the same name");
    }

    #[test]
    fn a_row_s_tooltip_says_the_start_of_the_text_alone() {
        let mail = |headers: &str, body: &str| format!("From: Ana <ana@example.org>\r\nTo: noa@example.net\r\nSubject: Hello\r\n{headers}\r\n{body}").into_bytes();
        // Plain text: its spacing collapsed, the quote and the signature left out, every word kept.
        let plain = mail("Content-Type: text/plain; charset=utf-8\r\n", "Hello   Noa,\r\n\r\n\r\n\r\nThe  meeting moves\u{a0}to Thursday.\r\n\r\n> Is Tuesday fine?\r\n\r\n-- \r\nAna\r\n");
        assert_eq!(start_of(&plain), Start::Words("Hello Noa,\n\nThe meeting moves to Thursday.".into()));
        // HTML alone: read as text, nothing of its pictures or links' addresses.
        let html = mail("Content-Type: text/html; charset=utf-8\r\n", "<p>Your parcel <a href=\"https://track.example.com/x\">is on its way</a>.</p><p><br></p><p><br></p><img src=\"https://track.example.com/p.gif\"><p>Thank you.</p>");
        let Start::Words(words) = start_of(&html) else { panic!("HTML reads as text") };
        assert!(words.contains("Your parcel") && words.contains("is on its way") && words.contains("Thank you."), "{words:?}");
        assert!(!words.contains("track.example.com") && !words.contains('<'), "{words:?}");
        assert!(!words.contains("\n\n\n"), "{words:?}");
        // Long: cut at a word, "…" after it.
        let long = mail("Content-Type: text/plain\r\n", &"word ".repeat(400));
        let Start::Words(cut) = start_of(&long) else { panic!("words") };
        assert!(cut.ends_with("word…") && cut.chars().count() <= START_CHARS + 1, "{}", cut.chars().count());
        let many = mail("Content-Type: text/plain\r\n", &(1..=30).map(|n| format!("Line {n}\r\n")).collect::<String>());
        let Start::Words(lines) = start_of(&many) else { panic!("words") };
        assert_eq!(lines.lines().count(), START_LINES);
        assert!(lines.ends_with("Line 12…"), "{lines:?}");
        // Encrypted: nothing read.
        let pgp = mail("Content-Type: multipart/encrypted; protocol=\"application/pgp-encrypted\"; boundary=\"b\"\r\n", "--b\r\nContent-Type: application/pgp-encrypted\r\n\r\nVersion: 1\r\n--b\r\nContent-Type: application/octet-stream\r\n\r\n-----BEGIN PGP MESSAGE-----\r\nabc\r\n-----END PGP MESSAGE-----\r\n--b--\r\n");
        assert_eq!(start_of(&pgp), Start::Encrypted);
        // No words of its own.
        assert_eq!(start_of(&mail("Content-Type: text/plain\r\n", "\r\n\u{200b}\r\n")), Start::Nothing);
        // Written under what it quotes: its own words after the quote.
        assert_eq!(start_of(&mail("Content-Type: text/plain\r\n", "> Is Tuesday fine?\r\n\r\nYes, Tuesday.\r\n")), Start::Words("Yes, Tuesday.".into()));
    }

    #[test]
    fn plain_text_reads_in_paragraphs() {
        assert_eq!(paragraphs("\n\nHello Sam,\n\n\n\nYour parcel left.\nIt arrives Friday: https://parcels.example.net/t\n\n\n"), "<p>Hello Sam,</p><p>Your parcel left.<br>It arrives Friday: <a href=\"https://parcels.example.net/t\">parcels.example.net/…</a></p>");
        assert_eq!(paragraphs("   \n\t\n"), "");
        assert_eq!(paragraphs("a < b"), "<p>a &lt; b</p>");
    }

    #[test]
    fn plain_text_stays_text() {
        assert_eq!(kinds(&parts("Hello.\nDe toute façon: rien.\nSee you.")), ["text"]);
        assert_eq!(file_name(Some("../../etc/passwd"), 0), "passwd");
        assert_eq!(file_name(Some(".hidden"), 2), "hidden");
        assert_eq!(file_name(None, 2), "attachment-3");
        // A name every system can hold, its extension kept.
        assert_eq!(file_name(Some("report.pdf:stream"), 0), "report.pdf_stream");
        assert_eq!(file_name(Some("a<b>?\"*|.pdf"), 0), "a_b_____.pdf");
        assert_eq!(file_name(Some("nul.txt"), 0), "_nul.txt");
        assert_eq!(file_name(Some("COM1"), 0), "_COM1");
        assert_eq!(file_name(Some("scan.pdf. . "), 0), "scan.pdf");
        assert_eq!(file_name(Some("Console.pdf"), 0), "Console.pdf");
    }

    #[test]
    fn spacers_go_in_one_pass() {
        assert_eq!(spaced("<div><p></p><span></span> </div>x"), "x");
        assert_eq!(spaced("<div><div>&nbsp;</div></div><p>&nbsp;</p>"), "");
        assert_eq!(spaced("a<br><br><br><br><br>b"), "a<br><br>b");
        assert_eq!(spaced("<br><div></div><br><br>"), "");
        assert_eq!(spaced("<div><br><br><br></div>"), "");
        assert_eq!(spaced("x<span></span>y"), "xy");
        // A break at a block's end goes; two are an empty line, which the next block's space says.
        assert_eq!(spaced("<div>a<br></div><div>b</div>"), "<div>a</div><div>b</div>");
        assert_eq!(spaced("<div>a<br><br></div><div>b</div>"), "<div>a</div><div class=\"gap\">b</div>");
        // After a paragraph, its own space is the break.
        assert_eq!(spaced("<p>x</p><div>  </div><div><br></div><p>y</p>"), "<p>x</p><p>y</p>");
        assert_eq!(spaced("<div>x</div><div>  </div><p>y</p>"), "<div>x</div><p class=\"gap\">y</p>");
        // Between words, one empty line, said empty so that Qt draws it one line high.
        assert_eq!(spaced("<div>a<div><br></div>b</div>"), format!("<div>a{EMPTY_LINE}b</div>"));
        // Invisible fill is no text; a rule is something to show.
        assert_eq!(spaced("<div>\u{200c}&nbsp;\u{a0}</div><hr><div>a</div>"), "<hr><div>a</div>");
    }

    /// Mail's own shapes (11 December 2026): Outlook's paragraphs, a layout
    /// table with spacer rows, Gmail's lines with `<div><br></div>` between
    /// paragraphs. Nothing empty before the first words (the gap above a
    /// bank's notice), one break for a run, and every word kept.
    #[test]
    fn mail_s_spacing_is_calm_and_keeps_every_word() {
        // The words of some HTML, its tags and its spaces aside.
        let words = |html: &str| -> String {
            let mut text = String::new();
            let mut inside = false;
            for c in html.chars() {
                match c {
                    '<' => {
                        inside = true;
                        text.push(' ');
                    }
                    '>' => inside = false,
                    c if !inside => text.push(c),
                    _ => {}
                }
            }
            text.replace("&nbsp;", " ").replace('\u{a0}', " ").split_whitespace().collect::<Vec<_>>().join(" ")
        };
        let outlook = "<html><body><div class=WordSection1><p class=MsoNormal><o:p>&nbsp;</o:p></p><p class=MsoNormal>Bonjour Madame,<o:p></o:p></p>\
            <p class=MsoNormal><o:p>&nbsp;</o:p></p><p class=MsoNormal><o:p>&nbsp;</o:p></p><p class=MsoNormal>Votre relev\u{e9} est pr\u{ea}t.<o:p></o:p></p>\
            <p class=MsoNormal>Il est en ligne.<o:p></o:p></p><p class=MsoNormal><o:p>&nbsp;</o:p></p></div></body></html>";
        let safe = safe_html(outlook);
        assert_eq!(safe.main, "<div><div>Bonjour Madame,</div><div class=\"gap\">Votre relev\u{e9} est pr\u{ea}t.</div><div>Il est en ligne.</div></div>");
        let table = "<table width=600><tr><td height=40>&nbsp;</td></tr><tr><td><img src=\"https://news.example.org/logo.png\"></td></tr>\
            <tr><td style=\"line-height:24px\"><p style=\"margin:0 0 18px\">Hello Sam,</p></td></tr><tr><td height=30><br></td></tr>\
            <tr><td><p>Your parcel is on its way.</p><p>&nbsp;</p><p>&nbsp;</p><p>Track it <a href=\"https://parcels.example.net/t\">here</a>.</p></td></tr>\
            <tr><td height=60>&nbsp;</td></tr></table>";
        let safe = safe_html(table);
        assert!(safe.main.starts_with("<div><div><div><p>Hello Sam,</p>"), "{}", safe.main);
        assert!(safe.main.contains("<p>Your parcel is on its way.</p><p>Track it"), "{}", safe.main);
        assert!(!safe.main.contains("gap") && !safe.main.contains("<br>") && !safe.main.contains("&nbsp;"), "{}", safe.main);
        let gmail = "<div dir=\"ltr\"><div><br></div><div>Hi Ana,</div><div><br></div><div><br></div><div><br></div><div>Thursday works.</div>\
            <div>See you then.<br><br><br><br>Lou</div><div><br></div><div><br></div></div>";
        let safe = safe_html(gmail);
        assert_eq!(safe.main, "<div><div>Hi Ana,</div><div class=\"gap\">Thursday works.</div><div>See you then.<br><br>Lou</div></div>");
        for html in [outlook, table, gmail] {
            assert_eq!(words(&safe_html(html).main), words(html), "every word kept");
        }
    }

    /// How long a pass may take over one of the texts below (64 to 176 KB, made
    /// to cost the most): linear, it takes milliseconds; quadratic, as it was,
    /// from 10 seconds to a minute. Wide, for a busy machine, and wider for a
    /// debug build.
    fn bound() -> std::time::Duration {
        std::time::Duration::from_secs(if cfg!(debug_assertions) { 20 } else { 2 })
    }

    fn timed<T>(what: &str, f: impl FnOnce() -> T) -> T {
        let start = std::time::Instant::now();
        let out = f();
        let took = start.elapsed();
        eprintln!("{what}: {took:?}");
        assert!(took < bound(), "{what}: {took:?}, more than {:?}", bound());
        out
    }

    #[test]
    fn hostile_html_reads_in_linear_time() {
        // Empty blocks nested in one another: each pass of the old spacer loop took one level off.
        let n = 16_000;
        let html = format!("<html><body>{}{}</body></html>", "<div>".repeat(n), "</div>".repeat(n));
        let safe = timed("nested empty blocks", || safe_html(&html));
        assert!(safe.main.matches("<div>").count() <= DEEPEST, "{}", safe.main.len());
        // The same through the reader's entry point, as a message.
        let raw = format!("From: a@example.org\r\nTo: b@example.org\r\nSubject: hi\r\nMIME-Version: 1.0\r\nContent-Type: text/html; charset=utf-8\r\n\r\n{html}\r\n");
        let reading = timed("a message of nested empty blocks", || read_bytes(raw.as_bytes())).unwrap();
        assert!(reading.html.is_some_and(|h| h.main.matches("<div>").count() <= DEEPEST));
        // Ways to keep elements open in the parser that a count of start and
        // end tags would think closed: end tags it ignores, cells outside a
        // table, items in one another, formatting it opens again.
        let n = 40_000;
        for (what, hostile) in [
            ("ignored end tags", "<div></span>".repeat(n)),
            ("blocks around an ignored end", format!("{}<object>{}", "<div>".repeat(400), "</div>".repeat(400)).repeat(n / 800)),
            ("cells outside a table", "<td><li><dd></td>".repeat(n)),
            ("a list closed by a list it is not in", "<select><ul></select><li><dd></ul>".repeat(n / 4)),
            ("formatting", "<b id=x1><i id=x2><p></b>x".repeat(n / 2)),
            ("paragraphs in buttons", "<button><p>".repeat(n)),
            ("self-closed blocks", "<div/>".repeat(n)),
            ("end tags with nothing to close, deep", format!("{}{}", "<div>".repeat(600), "</p>".repeat(n))),
        ] {
            let safe = timed(what, || safe_html(&hostile));
            assert!(safe.main.len() <= hostile.len(), "{what}");
        }
    }

    #[test]
    fn deep_html_is_cut_and_mail_is_not() {
        // Mail as mail programs write it, sloppy ones too: every element kept.
        let sloppy = "<ul><li>a<li>b</ul><p>c<p>d<div><p>e</div><table><tr><td>f<td>g<tr><td>h</table><dl><dt>i<dd>j</dl><p>k<hr>l<br>".repeat(2_000);
        assert!(matches!(shallow(&sloppy), std::borrow::Cow::Borrowed(_)));
        let nested = format!("{}x{}", "<table><tbody><tr><td><div><p>".repeat(60), "</p></div></td></tr></tbody></table>".repeat(60));
        assert!(matches!(shallow(&nested), std::borrow::Cow::Borrowed(_)));
        // Deeper than `DEEPEST`, start tags go, their words and the end tags stay.
        let deep = format!("{}x{}", "<div class=\"a\">".repeat(1_000), "</div>".repeat(1_000));
        let cut = shallow(&deep);
        assert_eq!(cut.matches("<div").count(), DEEPEST);
        assert!(cut.contains(" x</div>") && cut.matches("</div>").count() == 1_000);
        // A "<" left before a tag taken out never starts another.
        let tricky = format!("{}<<div>img src=x>", "<div>".repeat(DEEPEST));
        assert!(shallow(&tricky).ends_with("< img src=x>"));
    }

    #[test]
    fn hostile_plain_text_reads_in_linear_time() {
        // Lines that each start a header block: the old scan read every line after each.
        let headers = "From: x\n".repeat(8_000);
        let read = timed("header lines", || parts(&headers));
        assert!(!read.is_empty());
        // One word, then blank lines: each looked for the next line that is not blank.
        let blanks = format!("x{}", "\n".repeat(160_000));
        assert_eq!(timed("blank lines", || parts(&blanks)), [Part::Text { text: "x".into() }]);
        // Attributions, each before many blank lines and a quote.
        let attributions = format!("{}\n> quoted", "Jean wrote:\n\n\n\n\n\n\n\n".repeat(8_000));
        assert!(timed("attributions", || parts(&attributions)).iter().any(|p| matches!(p, Part::Quote { .. })));
        // A real header block among them is still one.
        let block = format!("{headers}Subject: y\n\nText.\n");
        assert!(timed("header lines and a subject", || parts(&block)).iter().any(|p| matches!(p, Part::Headers { fields } if fields.len() == 8_001)));
        // A line of links: each looked for "http://" over the rest of the line.
        let links = "https://example.org/a ".repeat(40_000);
        assert_eq!(timed("a line of links", || linkify(&links)).matches("<a href=").count(), 40_000);
    }

    /// A message attached reads as its words, whatever encoding its bytes hide them in.
    #[test]
    fn a_message_attached_is_read_by_its_words() {
        let raw = b"From: Jane <jane@example.org>\r\nSubject: Signing in\r\nMIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\nWW91ciBzZWN1cml0eSBjb2RlIGlzIDQ4MjkxMw==\r\n";
        assert_eq!(attached_words(raw).as_deref().map(str::trim_end), Some("From: Jane <jane@example.org>\nSubject: Signing in\n\nYour security code is 482913"));
    }
}
