// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A written letter's source (docs/letters.md, "The file"): a YAML header
//! between two `---` lines, then the body in Markdown. The header is read
//! with real YAML (`yaml-rust2`: lists of maps, text on several lines) and
//! written back by Sioul itself, always in the same order and form. Keys
//! this version does not know are kept as written, line for line.
//!
//! A header that cannot be read leaves the file as it is: the caller gets
//! the line and what is wrong there (`HeaderError`).

use super::attach::Attachment;
use yaml_rust2::{Yaml, YamlLoader};

/// The header's format: `letter: 1`, which also tells a letter from any other Markdown file.
pub const FORMAT: i64 = 1;

/// The order Sioul writes the keys in; any other key is kept after them.
const KNOWN: &[&str] = &[
    "letter", "id", "format", "language", "from", "from_shows", "to", "place", "date", "our_ref", "your_ref", "answers", "subject", "opening", "closing", "signature", "signature_picture", "enclosures", "attachments", "cc", "ps", "registered", "envelope", "fold_marks", "punch_mark", "paper", "font_size", "margins", "sent", "how", "tracking", "shape",
];

/// The sender: a reference to a person of the household and one of their
/// places (`from: me/home`), and what is written out of it (`name`,
/// `address`, `phone`, `email`). What is written is printed; what is
/// missing comes from the reference at each render (`super::Profile`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sender {
    /// "me", or a person's id.
    pub person: String,
    /// "home", "work", or the person's own label.
    pub place: String,
    pub name: String,
    /// The address's lines, as they print.
    pub address: String,
    pub phone: String,
    pub email: String,
}

impl Sender {
    /// Whether nothing but the reference is written.
    pub fn is_reference(&self) -> bool {
        self.name.trim().is_empty() && self.address.trim().is_empty() && self.phone.trim().is_empty() && self.email.trim().is_empty()
    }
}

/// One recipient: the card or person it was picked from, and its block as it prints.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recipient {
    /// `sioul:contact/<UID>`, when picked from a card.
    pub contact: String,
    /// `sioul:person/<id>`, when picked among the household.
    pub person: String,
    /// Which of that person's places.
    pub place: String,
    /// The first line: a person or an organisation.
    pub name: String,
    /// A person or a service inside the organisation.
    pub attention: String,
    /// The following lines, as they print.
    pub address: String,
}

/// The header of a written letter: every key optional (docs/letters.md,
/// "The header's fields"). Lengths are in millimetres whatever the format.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Header {
    pub id: String,
    /// "page": a page rather than a letter (`super::PAGE`); empty, or a word this Sioul does not
    /// know, a letter.
    pub shape: String,
    /// The country format: "fr", "us", "us-modified".
    pub format: String,
    /// The language of the printed words: "fr", "en".
    pub language: String,
    pub from: Sender,
    /// What follows the sender's address: "phone", "email"; None: the default of the Letters page.
    pub from_shows: Option<Vec<String>>,
    pub to: Vec<Recipient>,
    /// The place on the date line.
    pub place: String,
    /// The letter's date, as written (2026-12-12); empty: today at each render.
    pub date: String,
    pub our_ref: String,
    pub your_ref: String,
    /// The letter this one answers, by its address (`sioul:letter/<id>`): never printed.
    pub answers: String,
    pub subject: String,
    pub opening: String,
    pub closing: String,
    /// The printed name under the signature, on one or two lines.
    pub signature: String,
    pub signature_picture: bool,
    pub enclosures: Vec<String>,
    /// The files printed after the letter, in order, each beside its source (`super::attach`).
    pub attachments: Vec<Attachment>,
    pub cc: Vec<String>,
    pub ps: String,
    /// Some(""): the format's registered-mail mention; Some(text): that text.
    pub registered: Option<String>,
    /// "dl", "c5", "us10", "none"; empty: the default.
    pub envelope: String,
    pub fold_marks: Option<bool>,
    pub punch_mark: bool,
    /// "a4" or "letter"; empty: the format's own.
    pub paper: String,
    /// In points, 8 to 12.
    pub font_size: Option<f32>,
    /// Top, right, bottom, left, in millimetres.
    pub margins: Option<[f32; 4]>,
    /// The day it went, how, and its tracking number ("Mark as sent").
    pub sent: String,
    pub how: String,
    pub tracking: String,
    /// The keys this version does not know, each with its lines as written.
    pub extra: Vec<(String, String)>,
}

/// Why a source could not be read: its line (from 1, in the whole file) and what is wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderError {
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for HeaderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

/// A source split: the header's text, the line it starts on (from 1), and the body.
fn split(source: &str) -> Option<(String, usize, String)> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut lines = source.split_inclusive('\n');
    let first = lines.next()?;
    if first.trim_end() != "---" {
        return None;
    }
    let mut header = String::new();
    let mut consumed = first.len();
    for line in lines {
        consumed += line.len();
        let bare = line.trim_end();
        if bare == "---" || bare == "..." {
            let body = source[consumed..].trim_start_matches(['\n', '\r']).to_string();
            return Some((header, 2, body));
        }
        header.push_str(line);
    }
    None
}

/// Whether a source is a written letter: a header that says `letter:`.
pub fn is_letter(source: &str) -> bool {
    split(source).is_some_and(|(header, _, _)| header.lines().any(|l| l.trim_end().starts_with("letter:")))
}

/// The top-level entries of a header as written: each key with its lines.
fn entries(header: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in header.split_inclusive('\n') {
        let starts = line.chars().next().is_some_and(|c| !c.is_whitespace() && c != '-' && c != '#');
        if starts && let Some((key, _)) = line.split_once(':') {
            let key = key.trim().trim_matches(['"', '\'']).to_string();
            out.push((key, line.to_string()));
        } else if let Some((_, text)) = out.last_mut() {
            text.push_str(line);
        }
    }
    out
}

/// A scalar as text: a number or a yes/no as written in the file (a
/// reference "00123" stays "00123"), a text as it is.
fn text_of(value: &Yaml, raw: Option<&str>) -> String {
    match value {
        Yaml::String(s) => s.clone(),
        Yaml::Integer(_) | Yaml::Real(_) | Yaml::Boolean(_) => match raw {
            Some(raw) => raw.split_once(':').map(|(_, v)| v.trim().to_string()).unwrap_or_default(),
            None => match value {
                Yaml::Integer(i) => i.to_string(),
                Yaml::Real(r) => r.clone(),
                Yaml::Boolean(b) => b.to_string(),
                _ => String::new(),
            },
        },
        _ => String::new(),
    }
}

/// A text on several lines, its last line break dropped.
fn block_of(value: &Yaml) -> String {
    match value {
        Yaml::Array(items) => items.iter().map(|i| text_of(i, None)).collect::<Vec<_>>().join("\n"),
        other => text_of(other, None).trim_end_matches('\n').to_string(),
    }
}

fn list_of(value: &Yaml) -> Vec<String> {
    match value {
        Yaml::Array(items) => items.iter().map(|i| block_of(i)).filter(|t| !t.trim().is_empty()).collect(),
        Yaml::Null | Yaml::BadValue => Vec::new(),
        other => {
            let one = block_of(other);
            if one.trim().is_empty() { Vec::new() } else { vec![one] }
        }
    }
}

fn number_of(value: &Yaml) -> Option<f32> {
    match value {
        Yaml::Integer(i) => Some(*i as f32),
        Yaml::Real(r) => r.parse().ok(),
        Yaml::String(s) => s.trim().trim_end_matches("mm").trim().replace(',', ".").parse().ok(),
        _ => None,
    }
}

fn flag_of(value: &Yaml) -> Option<bool> {
    match value {
        Yaml::Boolean(b) => Some(*b),
        Yaml::String(s) => match s.trim() {
            "yes" | "on" | "true" => Some(true),
            "no" | "off" | "false" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

/// `a/b` split; one word alone is a person at home.
fn reference(text: &str) -> (String, String) {
    match text.trim().split_once('/') {
        Some((person, place)) => (person.trim().to_string(), place.trim().to_string()),
        None if text.trim().is_empty() => (String::new(), String::new()),
        None => (text.trim().to_string(), "home".to_string()),
    }
}

fn sender_of(value: &Yaml) -> Sender {
    match value {
        Yaml::Hash(map) => {
            let get = |k: &str| map.get(&Yaml::String(k.into()));
            let mut sender = Sender {
                name: get("name").map(|v| text_of(v, None)).unwrap_or_default(),
                address: get("address").map(block_of).unwrap_or_default(),
                phone: get("phone").map(|v| text_of(v, None)).unwrap_or_default(),
                email: get("email").map(|v| text_of(v, None)).unwrap_or_default(),
                person: get("person").map(|v| text_of(v, None)).unwrap_or_default(),
                place: get("place").map(|v| text_of(v, None)).unwrap_or_default(),
            };
            // `person: me/home` in the map, as the short form writes it.
            if sender.place.is_empty() && sender.person.contains('/') {
                (sender.person, sender.place) = reference(&sender.person);
            }
            sender
        }
        other => {
            let (person, place) = reference(&text_of(other, None));
            Sender { person, place, ..Sender::default() }
        }
    }
}

/// A recipient as a map, or the short form "Name <sioul:contact/…>".
fn recipient_of(value: &Yaml) -> Option<Recipient> {
    match value {
        Yaml::Hash(map) => {
            let get = |k: &str| map.get(&Yaml::String(k.into()));
            let text = |k: &str| get(k).map(|v| text_of(v, None)).unwrap_or_default();
            Some(Recipient { contact: text("contact"), person: text("person"), place: text("place"), name: text("name"), attention: text("attention"), address: get("address").map(block_of).unwrap_or_default() })
        }
        Yaml::String(s) => Some(short_recipient(s)),
        _ => None,
    }
}

/// "Caisse des eaux du Val <sioul:contact/3f2a…>": the name, and the card or person named.
pub fn short_recipient(text: &str) -> Recipient {
    let text = text.trim();
    let mut out = Recipient::default();
    if let Some(open) = text.rfind('<')
        && text.ends_with('>')
    {
        let address = text[open + 1..text.len() - 1].trim().to_string();
        out.name = text[..open].trim().to_string();
        if address.starts_with("sioul:person/") {
            out.person = address;
        } else {
            out.contact = address;
        }
    } else {
        out.name = text.to_string();
    }
    out
}

/// An attachment as a map (`file`, `from`, `pages`, `fit`, `layout`,
/// `turn`), or its file's name alone. Its turn is kept to a quarter: 0, 90,
/// 180 or 270.
fn attachment_of(value: &Yaml) -> Option<Attachment> {
    match value {
        Yaml::Hash(map) => {
            let get = |k: &str| map.get(&Yaml::String(k.into()));
            let text = |k: &str| get(k).map(|v| text_of(v, None)).unwrap_or_default().trim().to_string();
            let turn = get("turn").and_then(number_of).map(|n| ((n / 90.0).round() as i64).rem_euclid(4) as u16 * 90).unwrap_or(0);
            Some(Attachment { file: text("file"), from: text("from"), pages: text("pages"), fit: text("fit").to_lowercase(), layout: text("layout").to_lowercase(), turn })
        }
        Yaml::String(s) if !s.trim().is_empty() => Some(Attachment { file: s.trim().to_string(), ..Attachment::default() }),
        _ => None,
    }
}

/// Reads a letter's source: its header and its body. None when it is no
/// letter (no header, or one without `letter:`).
pub fn parse(source: &str) -> Result<Option<(Header, String)>, HeaderError> {
    let Some((text, first_line, body)) = split(source) else {
        return Ok(None);
    };
    let docs = YamlLoader::load_from_str(&text).map_err(|e| HeaderError { line: e.marker().line() + first_line - 1, message: e.info().to_string() })?;
    let Some(Yaml::Hash(map)) = docs.into_iter().next() else {
        return if text.trim().is_empty() { Ok(None) } else { Err(HeaderError { line: first_line, message: "the header is not a list of keys and values".into() }) };
    };
    if !map.contains_key(&Yaml::String("letter".into())) {
        return Ok(None);
    }
    let raw = entries(&text);
    let raw_of = |key: &str| raw.iter().find(|(k, _)| k == key).map(|(_, t)| t.as_str());
    let mut h = Header::default();
    for (key, value) in &map {
        let Some(key) = key.as_str() else { continue };
        let line = || text_of(value, raw_of(key)).trim().to_string();
        match key {
            "letter" => {}
            "id" => h.id = line(),
            "shape" => h.shape = line().to_lowercase(),
            "format" => h.format = line().to_lowercase(),
            "language" => h.language = line().to_lowercase(),
            "from" => h.from = sender_of(value),
            "from_shows" => h.from_shows = Some(list_of(value).into_iter().map(|s| s.trim().to_lowercase()).collect()),
            "to" => {
                h.to = match value {
                    Yaml::Array(items) => items.iter().filter_map(recipient_of).collect(),
                    other => recipient_of(other).into_iter().collect(),
                }
            }
            "place" => h.place = line(),
            "date" => h.date = line(),
            "our_ref" => h.our_ref = line(),
            "your_ref" => h.your_ref = line(),
            "answers" => h.answers = line(),
            "subject" => h.subject = line(),
            "opening" => h.opening = line(),
            "closing" => h.closing = line(),
            "signature" => h.signature = block_of(value),
            "signature_picture" => h.signature_picture = flag_of(value).unwrap_or(false),
            "enclosures" => h.enclosures = list_of(value),
            "attachments" => {
                h.attachments = match value {
                    Yaml::Array(items) => items.iter().filter_map(attachment_of).collect(),
                    other => attachment_of(other).into_iter().collect(),
                }
            }
            "cc" => h.cc = list_of(value),
            "ps" => h.ps = block_of(value),
            "registered" => {
                h.registered = match value {
                    Yaml::Boolean(true) => Some(String::new()),
                    Yaml::Boolean(false) | Yaml::Null => None,
                    other => Some(block_of(other)).filter(|t| !t.trim().is_empty()),
                }
            }
            "envelope" => h.envelope = line().to_lowercase(),
            "fold_marks" => h.fold_marks = flag_of(value),
            "punch_mark" => h.punch_mark = flag_of(value).unwrap_or(false),
            "paper" => h.paper = line().to_lowercase(),
            "font_size" => h.font_size = number_of(value),
            "margins" => {
                h.margins = match value {
                    Yaml::Hash(m) => {
                        let side = |k: &str| m.get(&Yaml::String(k.into())).and_then(number_of);
                        let all = side("all");
                        let pick = |k: &str| side(k).or(all);
                        match (pick("top"), pick("right"), pick("bottom"), pick("left")) {
                            (Some(t), Some(r), Some(b), Some(l)) => Some([t, r, b, l]),
                            _ => None,
                        }
                    }
                    other => number_of(other).map(|n| [n; 4]),
                }
            }
            "sent" => h.sent = line(),
            "how" => h.how = line(),
            "tracking" => h.tracking = line(),
            other => {
                if let Some(text) = raw_of(other) {
                    h.extra.push((other.to_string(), text.to_string()));
                }
            }
        }
    }
    Ok(Some((h, body)))
}

/// Whether a text needs quotes to be read back as the same text.
fn needs_quotes(text: &str) -> bool {
    text.is_empty()
        || text.starts_with([' ', '\t'])
        || text.ends_with([' ', '\t'])
        || text.starts_with(['&', '*', '?', '|', '-', '<', '>', '=', '!', '%', '@', '.', '#', '\'', '"', '[', ']', '{', '}', ',', '`'])
        || text.contains(": ")
        || text.ends_with(':')
        || text.contains(" #")
        || text.chars().any(|c| c.is_control() || matches!(c, '{' | '}' | '[' | ']' | ',' | '"' | '\\' | '`'))
        || ["true", "false", "True", "False", "TRUE", "FALSE", "null", "Null", "NULL", "~", "y", "Y", "n", "N", "yes", "Yes", "YES", "no", "No", "NO", "on", "On", "ON", "off", "Off", "OFF"].contains(&text)
        || text.starts_with("0x")
        || text.starts_with("0o")
        || text.parse::<i64>().is_ok()
        || text.parse::<f64>().is_ok()
}

/// A text on one line as YAML writes it: bare when it reads back the same, else in double quotes.
fn scalar(text: &str) -> String {
    if !needs_quotes(text) {
        return text.to_string();
    }
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `key: value` at `indent`, a text on several lines as a literal block.
fn field(out: &mut String, indent: usize, key: &str, value: &str) {
    let pad = " ".repeat(indent);
    let lines: Vec<&str> = value.split('\n').collect();
    let plain_block = lines.len() > 1 && lines.iter().all(|l| !l.starts_with([' ', '\t']) && !l.ends_with([' ', '\t']) && !l.contains('\r')) && !lines[0].is_empty();
    if plain_block {
        out.push_str(&format!("{pad}{key}: |-\n"));
        for line in lines {
            if line.is_empty() {
                out.push('\n');
            } else {
                out.push_str(&format!("{pad}  {line}\n"));
            }
        }
    } else {
        out.push_str(&format!("{pad}{key}: {}\n", scalar(value)));
    }
}

fn list(out: &mut String, key: &str, items: &[String]) {
    if items.is_empty() {
        return;
    }
    out.push_str(&format!("{key}:\n"));
    for item in items {
        out.push_str(&format!("  - {}\n", scalar(&item.replace('\n', " "))));
    }
}

/// A length as written: whole millimetres without decimals.
fn number(n: f32) -> String {
    if (n - n.round()).abs() < 0.001 { format!("{}", n.round() as i64) } else { format!("{}", (n * 100.0).round() / 100.0) }
}

/// The header written back, then the body: the source of the letter.
pub fn write(h: &Header, body: &str) -> String {
    let mut out = String::from("---\n");
    out.push_str(&format!("letter: {FORMAT}\n"));
    let line = |out: &mut String, key: &str, value: &str| {
        if !value.trim().is_empty() {
            field(out, 0, key, value.trim_end_matches('\n'));
        }
    };
    line(&mut out, "id", &h.id);
    line(&mut out, "shape", &h.shape);
    line(&mut out, "format", &h.format);
    line(&mut out, "language", &h.language);
    let from = &h.from;
    let reference = if from.person.is_empty() { String::new() } else if from.place.is_empty() { from.person.clone() } else { format!("{}/{}", from.person, from.place) };
    if from.is_reference() {
        line(&mut out, "from", &reference);
    } else {
        out.push_str("from:\n");
        for (k, v) in [("person", &from.person), ("place", &from.place), ("name", &from.name), ("address", &from.address), ("phone", &from.phone), ("email", &from.email)] {
            if !v.trim().is_empty() {
                field(&mut out, 2, k, v.trim_end_matches('\n'));
            }
        }
    }
    if let Some(shows) = &h.from_shows {
        out.push_str(&format!("from_shows: [{}]\n", shows.iter().map(|s| scalar(s)).collect::<Vec<_>>().join(", ")));
    }
    if !h.to.is_empty() {
        out.push_str("to:\n");
        for r in &h.to {
            let mut first = true;
            for (k, v) in [("contact", &r.contact), ("person", &r.person), ("place", &r.place), ("name", &r.name), ("attention", &r.attention), ("address", &r.address)] {
                if v.trim().is_empty() {
                    continue;
                }
                let mut one = String::new();
                field(&mut one, 4, k, v.trim_end_matches('\n'));
                if first {
                    one.replace_range(2..4, "- ");
                    first = false;
                }
                out.push_str(&one);
            }
            if first {
                out.push_str("  - name: \"\"\n");
            }
        }
    }
    for (k, v) in [("place", &h.place), ("date", &h.date), ("our_ref", &h.our_ref), ("your_ref", &h.your_ref), ("answers", &h.answers), ("subject", &h.subject), ("opening", &h.opening), ("closing", &h.closing), ("signature", &h.signature)] {
        line(&mut out, k, v);
    }
    if h.signature_picture {
        out.push_str("signature_picture: true\n");
    }
    list(&mut out, "enclosures", &h.enclosures);
    if !h.attachments.is_empty() {
        out.push_str("attachments:\n");
        for a in &h.attachments {
            let mut one = String::new();
            for (k, v) in [("file", &a.file), ("from", &a.from), ("pages", &a.pages), ("fit", &a.fit), ("layout", &a.layout)] {
                if !v.trim().is_empty() {
                    field(&mut one, 4, k, v.trim());
                }
            }
            if a.turn % 360 != 0 {
                one.push_str(&format!("    turn: {}\n", a.turn % 360));
            }
            if one.is_empty() {
                one.push_str("    file: \"\"\n");
            }
            one.replace_range(2..4, "- ");
            out.push_str(&one);
        }
    }
    list(&mut out, "cc", &h.cc);
    line(&mut out, "ps", &h.ps);
    match &h.registered {
        Some(text) if text.trim().is_empty() => out.push_str("registered: true\n"),
        Some(text) => line(&mut out, "registered", text),
        None => {}
    }
    line(&mut out, "envelope", &h.envelope);
    if let Some(marks) = h.fold_marks {
        out.push_str(&format!("fold_marks: {marks}\n"));
    }
    if h.punch_mark {
        out.push_str("punch_mark: true\n");
    }
    line(&mut out, "paper", &h.paper);
    if let Some(size) = h.font_size {
        out.push_str(&format!("font_size: {}\n", number(size)));
    }
    if let Some([t, r, b, l]) = h.margins {
        if t == r && r == b && b == l {
            out.push_str(&format!("margins: {}\n", number(t)));
        } else {
            out.push_str(&format!("margins:\n  top: {}\n  right: {}\n  bottom: {}\n  left: {}\n", number(t), number(r), number(b), number(l)));
        }
    }
    for (k, v) in [("sent", &h.sent), ("how", &h.how), ("tracking", &h.tracking)] {
        line(&mut out, k, v);
    }
    for (key, text) in &h.extra {
        if KNOWN.contains(&key.as_str()) {
            continue;
        }
        out.push_str(text);
        if !text.ends_with('\n') {
            out.push('\n');
        }
    }
    out.push_str("---\n\n");
    out.push_str(body.trim_start_matches(['\n', '\r']));
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}
