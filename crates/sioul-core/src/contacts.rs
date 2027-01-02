// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Contacts: one vCard per person (RFC 6350; 3.0 from RFC 2426 too), as the
//! address books on disk hold them (`vdir`).
//!
//! Sioul shows and edits the fields people use: the name, addresses, phone
//! numbers, the organisation, postal addresses, the birthday, notes and web
//! sites. Whatever else a card holds (a photo, another application's fields)
//! is kept as it was when Sioul writes it back. New cards are written in
//! vCard 3.0, which every server and phone reads.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::lines;
use crate::vdir::{self, Collection, Kind};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// A value with what it is for: "work", "home", "cell"…; empty when the card does not say.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Labeled {
    #[serde(default)]
    pub label: String,
    pub value: String,
}

/// A contact as the window shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Contact {
    /// The file, to open and change it.
    pub key: String,
    pub uid: String,
    pub name: String,
    pub emails: Vec<Labeled>,
    pub phones: Vec<Labeled>,
    pub org: String,
    pub title: String,
    /// Each postal address on its lines.
    pub addresses: Vec<Labeled>,
    /// As the card writes it: "1984-05-12", or "--05-12" without the year.
    pub birthday: String,
    pub notes: String,
    pub urls: Vec<String>,
    /// The addresses of its owner's busy times (`FBURL`, RFC 6350 §6.9.1,
    /// RFC 2739 for 3.0) and of calendars of theirs (`CALURI`, §6.9.3): an
    /// agenda here at one of them is that card's (`together::owners`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub busy_urls: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub calendar_urls: Vec<String>,
    /// The address book it is in, by its name.
    pub book: String,
    /// Its address book's place, "account/id": what the filters, the book
    /// chooser and the batch moves name it by (two books may share a name).
    pub place: String,
    pub read_only: bool,
    /// The name's parts as `N` holds them (RFC 6350 §6.2.2): the title
    /// (honorific prefix: "Mme", "Dr"), given names, additional names, family
    /// name and suffix; empty when the card says none. `title` is the job.
    pub prefix: String,
    pub given: String,
    pub additional: String,
    pub family: String,
    pub suffix: String,
    /// Its CATEGORIES ("Famille", "Amis"…), what Nextcloud Contacts shows as
    /// groups: every CATEGORIES line of the card, each name once
    /// (`category_key`), as the card writes it. The page shows them and
    /// filters by them, and the sender lists can name them
    /// (`category:Amis`, porch.rs's `Senders`): their mail then stands as
    /// their category says, unless an address of theirs has its own entry.
    pub categories: Vec<String>,
    /// Its picture to show, a file in the cache ("file://…"): an embedded one,
    /// or the copy kept of the one the card names on the web once you asked
    /// for it; empty without one. Nothing remote loads by itself.
    pub photo: String,
    /// The web address of a picture the card names (https), while no copy of
    /// it is kept: what "Load the photo" asks for (`web_photo_file`); empty
    /// otherwise (decided 3 November 2026).
    pub photo_web: String,
    /// Its opening hours, when it is an office's (`opening`): Sioul's own
    /// lines, which other programs keep as they are.
    pub hours: crate::opening::CardHours,
    /// What the card says it is (`card_kind`): "org" for an organisation's,
    /// "person" for a person's, "" when it says neither (a card made in the
    /// form, its name line Sioul's guess).
    pub card: &'static str,
    /// Where the place is (`GEO`, RFC 6350 §6.5.2): "48.856600;2.352200",
    /// read from vCard 4.0's `geo:` URI or 3.0's two numbers; "" for none.
    /// What a map, the way there and the day's light read (places design §2.1).
    pub geo: String,
    /// When the card was last changed, as its REV says it ("20261003T120000Z",
    /// or "2026-10-03T12:00:00Z"); "" when it says none. Every write of Sioul
    /// renews it; the list sorts by it (`changed_key`). A vCard has no date of creation.
    pub changed: String,
}

/// A card's REV as a key that sorts in time, its digits alone ("20261003120000"):
/// the basic and the extended forms of RFC 6350 §4.3.5 read alike. "" without one.
pub fn changed_key(changed: &str) -> String {
    changed.chars().filter(char::is_ascii_digit).take(14).collect()
}

/// What the contact form gives back (and agents' `fields` of a card,
/// `sioul_core::fields`): each field as `apply` writes it, a value that reads
/// the same keeping its line byte for byte.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactEdit {
    /// The name the card is shown by (FN); its parts follow a new name while they are Sioul's guess of the old one.
    pub name: String,
    /// Its e-mail addresses (EMAIL), each with its label ("work", "home"…; "" unsaid), in the order shown.
    #[serde(default)]
    pub emails: Vec<Labeled>,
    /// Its phone numbers (TEL), each with its label ("cell", "work", "home", "fax"…).
    #[serde(default)]
    pub phones: Vec<Labeled>,
    /// Its organisation (ORG), its parts joined by ", ".
    #[serde(default)]
    pub org: String,
    /// The job (TITLE); the title before a name ("Mme", "Dr") is `parts.prefix`.
    #[serde(default)]
    pub title: String,
    /// Its postal addresses (ADR), each on its lines, with its label.
    #[serde(default)]
    pub addresses: Vec<Labeled>,
    /// Its birthday (BDAY): "1984-05-12", or "--05-12" without the year.
    #[serde(default)]
    pub birthday: String,
    /// Its notes (NOTE).
    #[serde(default)]
    pub notes: String,
    /// Its web addresses (URL).
    #[serde(default)]
    pub urls: Vec<String>,
    /// Its owner's busy times' addresses (`FBURL`) and calendars' addresses
    /// (`CALURI`), all of them; None (the form, a tool that does not know
    /// them) keeps the card's as they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub busy_urls: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calendar_urls: Option<Vec<String>>,
    /// Its categories, all of them; none (left out: an import, a sender added)
    /// leaves the card's as they are.
    #[serde(default)]
    pub categories: Option<Vec<String>>,
    /// The name's parts as the form shows them under the name (wave D, 18
    /// November 2026): kept as given. None (an import, a sender added), or
    /// all empty: the card's own parts kept, or guessed from the name when it
    /// has none (`wanted_n`).
    #[serde(default)]
    pub parts: Option<NameParts>,
    /// For a new card, the address book it goes into, by its place
    /// ("account/id"), as the form chose it (a card's book, 20 November
    /// 2026); None (a sender added, an older Sioul's form): the book Sioul
    /// chooses first (`book_for_new`). A card that exists stays where it is:
    /// its card's chooser moves it.
    #[serde(default)]
    pub book: Option<String>,
    /// Where the place is (`GEO`): "48.8566;2.3522"; "" takes it off; None
    /// (a form or a tool that does not know it) keeps the card's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geo: Option<String>,
}

/// The parts of a name the form gives, as `N` writes them: the title
/// ("Mme", "Dr"), given names, family name and suffix. Additional names stay
/// as the card holds them, unless `additional` gives them (agents' `fields`,
/// 13 December 2026; the window's form gives none).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameParts {
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub given: String,
    #[serde(default)]
    pub family: String,
    #[serde(default)]
    pub suffix: String,
    /// The additional names (`N`'s third part); none: the card's kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub additional: Option<String>,
}

impl NameParts {
    /// Whether none is given (additional names given alone count as some).
    pub fn is_empty(&self) -> bool {
        [&self.prefix, &self.given, &self.family, &self.suffix].iter().all(|p| p.trim().is_empty()) && self.additional.as_deref().is_none_or(|a| a.trim().is_empty())
    }

    /// The name they make, without the title (what `FN` shows, so that other
    /// programs sort by the name): "Jeanne Martin".
    pub fn name(&self) -> String {
        [&self.given, &self.family, &self.suffix].iter().map(|p| p.trim()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
    }
}

impl ContactEdit {
    /// The name to save: the one typed, else the one its parts make (a new
    /// card given its parts alone).
    pub fn name_or_parts(&self) -> String {
        let typed = self.name.trim();
        if typed.is_empty() { self.parts.as_ref().map(NameParts::name).unwrap_or_default() } else { typed.to_string() }
    }
}

/// Reads one card with calcard, to tell whether it is valid vCard.
pub fn parse(text: &str) -> Option<calcard::vcard::VCard> {
    calcard::vcard::VCard::parse(text).ok()
}

/// One contact from its file.
pub fn read(path: &Path, book: &Collection) -> Option<Contact> {
    of_text(path, &crate::files::read_to_string(path).ok()?, book)
}

/// `read`, in a pass (`files::Pass`).
pub fn read_in(path: &Path, book: &Collection, pass: &crate::files::Pass) -> Option<Contact> {
    of_text(path, &pass.read_to_string(path).ok()?, book)
}

/// A card from its file's text, read already (`read`): the kept index
/// reads a card's text from what it kept at the last start.
pub fn of_text(path: &Path, text: &str, book: &Collection) -> Option<Contact> {
    let lines = lines::unfold(text);
    lines.iter().any(|l| lines::name(l) == "BEGIN").then(|| contact(&lines, path, book))
}

/// A content line taken apart: its group, name and parameters; the value stays in the line.
pub(crate) struct Line<'a> {
    pub(crate) name: String,
    /// Upper-case parameter names with their values; vCard 2.1's bare values ("TEL;CELL") as TYPE.
    pub(crate) params: Vec<(String, String)>,
    pub(crate) value: &'a str,
}

pub(crate) fn split_line(line: &str) -> Line<'_> {
    let value = lines::value(line);
    // Before the colon; a line without one (a broken card) is all head, never cut inside a character.
    let head = line.len().checked_sub(value.len() + 1).filter(|&at| line.as_bytes().get(at) == Some(&b':')).map_or(line, |at| &line[..at]);
    let mut parts = Vec::new();
    let mut quoted = false;
    let mut start = 0;
    for (i, c) in head.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted => {
                parts.push(&head[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&head[start..]);
    let mut params = Vec::new();
    for param in parts.iter().skip(1) {
        match param.split_once('=') {
            Some((name, value)) => params.push((name.trim().to_ascii_uppercase(), value.trim().trim_matches('"').to_string())),
            None => params.push(("TYPE".to_string(), param.trim().to_string())),
        }
    }
    Line { name: lines::name(line), params, value }
}

/// Every TYPE value of a line, lower case: "TYPE=HOME,PREF" and "TYPE=home;TYPE=pref" alike.
pub(crate) fn types_of(line: &Line) -> Vec<String> {
    line.params.iter().filter(|(n, _)| n == "TYPE").flat_map(|(_, v)| v.split(',').map(|t| t.trim().to_lowercase())).filter(|t| !t.is_empty()).collect()
}

/// "work", "home", "cell"…; "internet", "voice" and "pref" say nothing, nor vCard 2.1's bare
/// encoding words (`TEL;WORK;QUOTED-PRINTABLE`: how the value is written, review 68 R68-N3).
pub(crate) fn label_of(line: &Line) -> String {
    let mut labels: Vec<String> = Vec::new();
    for kind in types_of(line) {
        if !matches!(kind.as_str(), "internet" | "voice" | "pref" | "x400" | "quoted-printable" | "base64" | "8bit" | "7bit") && !kind.starts_with("x-") && !labels.contains(&kind) {
            labels.push(kind);
        }
    }
    labels.join(", ")
}

/// Apple's label of a line's group (`item1.X-ABLabel:Atelier`): what phones write for a
/// label in the person's own words (DAVx⁵ reads and writes it as a label of its own,
/// docs/research/android-providers.md §2.3), which vCard's TYPE cannot carry.
const GROUP_LABEL: &str = "X-ABLABEL";

/// A line's group, as written ("item1" of "item1.EMAIL:…"); None without one.
fn group_of(line: &str) -> Option<&str> {
    line.split([';', ':']).next().and_then(|h| h.rsplit_once('.')).map(|(g, _)| g)
}

/// Whether `line` belongs to group `group` (compared case aside, as vCard names are).
fn in_group(line: &str, group: &str) -> bool {
    group_of(line).is_some_and(|g| g.eq_ignore_ascii_case(group))
}

/// The place of the label line of `group` among `card`'s lines.
fn label_line_of(card: &[String], group: &str) -> Option<usize> {
    card.iter().position(|l| in_group(l, group) && lines::name(l) == GROUP_LABEL)
}

/// An Apple label's words: its own built-in ones (`_$!<Other>!$_`) by their name, lower case.
fn apple_label(raw: &str) -> String {
    let raw = raw.trim();
    raw.strip_prefix("_$!<").and_then(|r| r.strip_suffix(">!$_")).map_or_else(|| raw.to_string(), str::to_lowercase)
}

/// What line `i` of `card` is for, as Sioul reads it: its group's Apple label when it has one
/// that says something (a label typed in the person's own words), else its TYPE's words
/// (`label_of`). The same reading for showing a card and for writing it back (`merge`).
pub(crate) fn label_read(card: &[String], i: usize) -> String {
    let own = group_of(&card[i]).and_then(|g| label_line_of(card, g)).map(|j| apple_label(&lines::unescape(lines::value(&card[j])))).filter(|l| !l.is_empty());
    own.unwrap_or_else(|| label_of(&split_line(&card[i])))
}

/// A label's words compared: each word between commas, trimmed, lower case, a word vCard
/// knows by its TYPE (`known_type`: "mobile" is "cell") by that TYPE.
fn label_words(label: &str) -> Vec<String> {
    label.split(',').map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty()).map(|w| known_type(&w).map_or(w, str::to_lowercase)).collect()
}

/// Whether the card marks this value as the one to use first (TYPE=PREF, PREF=1).
pub(crate) fn is_preferred(line: &Line) -> bool {
    types_of(line).iter().any(|t| t == "pref") || line.params.iter().any(|(n, _)| n == "PREF")
}

/// The parts of a structured value (N, ADR, ORG), split at unescaped semicolons, unescaped.
fn components(value: &str) -> Vec<String> {
    split_unescaped(value, ';')
}

/// A value split at the separators that are not escaped (`A\,B` stays one), each part unescaped.
fn split_unescaped(value: &str, separator: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut escaped = false;
    for c in value.chars() {
        if escaped {
            current.push('\\');
            current.push(c);
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == separator {
            parts.push(lines::unescape(&current));
            current.clear();
        } else {
            current.push(c);
        }
    }
    parts.push(lines::unescape(&current));
    parts
}

/// What two category names are compared by: trimmed, case and accents folded
/// (`text::fold`), so "Amis", " amis" and "AMIS" are one category. The sender
/// lists match categories the same way (porch.rs).
pub fn category_key(name: &str) -> String {
    crate::text::fold(name.trim()).into_iter().collect()
}

/// A card's categories: every CATEGORIES line, its names split at unescaped
/// commas, each name once (`category_key`), as first written.
pub(crate) fn categories_of(card: &[String]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for line in card.iter().filter(|l| lines::name(l) == "CATEGORIES") {
        for name in split_unescaped(lines::value(line), ',') {
            let name = name.trim();
            if !name.is_empty() && !names.iter().any(|n| category_key(n) == category_key(name)) {
                names.push(name.to_string());
            }
        }
    }
    names
}

/// The one CATEGORIES line of these names, each escaped (`A\,B`).
pub(crate) fn categories_line(names: &[String]) -> String {
    format!("CATEGORIES:{}", names.iter().map(|n| lines::escape(n.trim())).collect::<Vec<_>>().join(","))
}

/// What the window shows of a line, by property: the same reading for showing and for editing.
pub(crate) fn shown(line: &str) -> String {
    let parsed = split_line(line);
    match parsed.name.as_str() {
        "ADR" => address_lines(&components(parsed.value)),
        "ORG" => components(parsed.value).into_iter().map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect::<Vec<_>>().join(", "),
        "BDAY" => birthday_of(&parsed),
        _ => lines::unescape(parsed.value).trim().to_string(),
    }
}

/// The name a card is shown by: its FN, else its structured name, else its
/// organisation, else its first e-mail address.
pub(crate) fn display_name(card: &[String]) -> String {
    let all = |property: &'static str| card.iter().filter(move |l| lines::name(l) == property);
    let first = |property: &'static str| all(property).map(|l| shown(l)).find(|v| !v.is_empty()).unwrap_or_default();
    let structured_name = all("N")
        .next()
        .map(|l| {
            let parts = components(split_line(l).value);
            // Family; given; additional; prefixes; suffixes → "prefixes given additional family suffixes".
            let pick = |i: usize| parts.get(i).cloned().unwrap_or_default().replace(',', " ");
            [pick(3), pick(1), pick(2), pick(0), pick(4)].into_iter().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
        })
        .unwrap_or_default();
    [all("FN").next().map(|l| shown(l)).unwrap_or_default(), structured_name, all("ORG").next().map(|l| shown(l)).unwrap_or_default(), first("EMAIL")]
        .into_iter()
        .find(|n| !n.trim().is_empty())
        .unwrap_or_default()
}

/// The contact a card's lines stand for.
pub(crate) fn contact(card: &[String], path: &Path, book: &Collection) -> Contact {
    contact_with(card, path, book, true)
}

/// The contact a card stands for, its photo never written into the cache: a
/// card only looked at (an import counted before anything is written).
pub fn contact_quiet(card: &[String], path: &Path, book: &Collection) -> Contact {
    contact_with(card, path, book, false)
}

fn contact_with(card: &[String], path: &Path, book: &Collection, photos: bool) -> Contact {
    let all = |property: &'static str| card.iter().filter(move |l| lines::name(l) == property);
    let first = |property: &'static str| all(property).next().map(|l| shown(l)).unwrap_or_default();
    let labeled = |property: &'static str| {
        card.iter().enumerate().filter(|(_, l)| lines::name(l) == property).map(|(i, l)| Labeled { label: label_read(card, i), value: shown(l) }).filter(|l| !l.value.is_empty()).collect::<Vec<_>>()
    };
    let emails = labeled("EMAIL");
    let org = first("ORG");
    let photo = if photos { photo_of(card) } else { (String::new(), String::new()) };
    let parts = n_parts(card).unwrap_or_default();
    let [family, given, additional, prefix, suffix] = parts.map(|p| p.trim().to_string());
    Contact {
        key: path.display().to_string(),
        uid: first("UID"),
        name: display_name(card),
        emails,
        phones: labeled("TEL"),
        org,
        title: first("TITLE"),
        addresses: labeled("ADR"),
        birthday: first("BDAY"),
        notes: all("NOTE").map(|l| shown(l)).filter(|n| !n.is_empty()).collect::<Vec<_>>().join("\n"),
        urls: all("URL").map(|l| shown(l)).filter(|u| !u.is_empty()).collect(),
        busy_urls: all("FBURL").map(|l| shown(l)).filter(|u| !u.is_empty()).collect(),
        calendar_urls: all("CALURI").map(|l| shown(l)).filter(|u| !u.is_empty()).collect(),
        categories: categories_of(card),
        book: book.name.clone(),
        place: format!("{}/{}", book.account, book.id),
        read_only: book.read_only,
        prefix,
        given,
        additional,
        family,
        suffix,
        photo: photo.0,
        photo_web: photo.1,
        hours: crate::opening::CardHours::of(card),
        card: match card_kind(card) {
            crate::titles::Card::Company => "org",
            crate::titles::Card::Person => "person",
            crate::titles::Card::Unknown => "",
        },
        geo: card.iter().find(|l| lines::name(l) == "GEO").and_then(|l| geo_of_value(lines::value(l))).map(|(lat, lon)| crate::agenda::geo_value(lat, lon)).unwrap_or_default(),
        changed: first("REV"),
    }
}

/// A `GEO` value read: vCard 4.0's `geo:48.85,2.35` (its `;u=` and other
/// parameters after it left), or 3.0's `48.85;2.35`, or "48.85;2.35" as Sioul
/// gives it; None outside the globe.
pub fn geo_of_value(value: &str) -> Option<(f64, f64)> {
    let value = value.trim();
    let bare = value.get(..4).filter(|p| p.eq_ignore_ascii_case("geo:")).map_or(value, |_| &value[4..]);
    let bare = if bare.len() < value.len() { bare.split(';').next().unwrap_or_default() } else { bare };
    let (lat, lon) = bare.split_once([',', ';'])?;
    let lon = lon.split([',', ';']).next().unwrap_or(lon);
    let (lat, lon) = (lat.trim().parse::<f64>().ok()?, lon.trim().parse::<f64>().ok()?);
    ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)).then_some((lat, lon))
}

/// `N`'s five parts as the card holds them, unescaped: family, given,
/// additional, prefixes, suffixes (RFC 6350 §6.2.2); none without `N`.
pub(crate) fn n_parts(card: &[String]) -> Option<[String; 5]> {
    let line = card.iter().find(|l| lines::name(l) == "N")?;
    let parts = components(split_line(line).value);
    Some(std::array::from_fn(|i| parts.get(i).cloned().unwrap_or_default()))
}

/// Every line of a property shown, joined by line breaks, as `apply` compares
/// them: what a completion gives back to keep a card's several `ORG` or `TITLE`.
pub(crate) fn joined(card: &[String], property: &str) -> String {
    card.iter().filter(|l| lines::name(l) == property).map(|l| shown(l)).filter(|v| !v.is_empty()).collect::<Vec<_>>().join("\n")
}

/// A structured value's parts as written, split at unescaped semicolons, their escapes kept.
fn raw_parts(value: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut escaped = false;
    for c in value.chars() {
        if escaped {
            current.push(c);
            escaped = false;
        } else if c == '\\' {
            current.push(c);
            escaped = true;
        } else if c == ';' {
            parts.push(std::mem::take(&mut current));
        } else {
            current.push(c);
        }
    }
    parts.push(current);
    parts
}

/// The `N` line with these parts: the card's line kept as it is where a part
/// reads the same (its parameters, `SORT-AS`; a list of names stays a list),
/// a part changed written escaped; a card without `N`, a new line.
pub(crate) fn n_line(card: &[String], wanted: &[String; 5]) -> String {
    let Some(line) = card.iter().find(|l| lines::name(l) == "N") else { return format!("N:{}", lines::structured(wanted)) };
    let value = lines::value(line);
    let head = &line[..line.len() - value.len()];
    let raw = raw_parts(value);
    let shown = components(value);
    let mut parts: Vec<String> = (0..5)
        .map(|i| {
            let now = shown.get(i).map(|p| p.trim().to_string()).unwrap_or_default();
            if now == wanted[i].trim() { raw.get(i).cloned().unwrap_or_default() } else { lines::escape(wanted[i].trim()) }
        })
        .collect();
    parts.extend(raw.iter().skip(5).cloned());
    format!("{head}{}", parts.join(";"))
}

/// What a card says of itself, for its title (review F18, V7): a company's
/// (`KIND:org`, its name its organisation's, a name line with no given nor
/// family name), a person's (name parts of its own), or nothing either way
/// (no name line, or one that is only Sioul's guess of its name, as every
/// card made in the form carries: "Mr Bricolage Lyon" there says nothing).
fn card_kind(card: &[String]) -> crate::titles::Card {
    use crate::titles::Card;
    let first = |property: &str| card.iter().find(|l| lines::name(l) == property).map(|l| shown(l)).unwrap_or_default();
    let fold = |t: &str| folded(t).split_whitespace().collect::<Vec<_>>().join(" ");
    let (name, org) = (first("FN"), first("ORG"));
    // vCard 4.0's `KIND:individual` says it outright (what the office mark's ✕ writes in a 4.0
    // card, review 66 R66-5): never an organisation's, whatever its organisation or its name line.
    let individual = first("KIND").eq_ignore_ascii_case("individual");
    // vCard 4.0's KIND, Apple's mark on a 3.0 card (`X-ABShowAs:COMPANY`, what `as_office` writes
    // when its organisation is someone else's name), or its name its organisation's.
    if !individual && (first("KIND").eq_ignore_ascii_case("org") || first(SHOW_AS).eq_ignore_ascii_case("company") || (!org.is_empty() && fold(&org) == fold(&name))) {
        return Card::Company;
    }
    let Some(parts) = n_parts(card) else { return Card::Unknown };
    let names = |p: &[String; 5]| [fold(&p[0]), fold(&p[1])];
    if names(&parts).iter().all(String::is_empty) {
        return if individual { Card::Unknown } else { Card::Company };
    }
    if names(&parts) == names(&structured_name(&name)) || names(&parts) == names(&guessed_before(&name)) {
        Card::Unknown
    } else {
        Card::Person
    }
}

/// Whether a contact has a title: in its title field (`N`'s prefix), or at the
/// start of its name ("Mme Jeanne Martin", `titles::split`).
pub fn has_title(contact: &Contact) -> bool {
    !contact.prefix.trim().is_empty() || crate::titles::split(&contact.name).is_some()
}

/// The title Sioul's list shows greyed before a contact's name: its title
/// field, unless the name already begins with it.
pub fn title_before_name(contact: &Contact) -> String {
    let prefix = contact.prefix.trim();
    let first = contact.name.split_whitespace().next().unwrap_or("");
    if prefix.is_empty() || crate::titles::same(first, prefix) { String::new() } else { prefix.to_string() }
}

/// Where the pictures shown are kept: the cache's `photos/`.
pub fn photos_folder() -> std::path::PathBuf {
    crate::config::cache_dir().join("photos")
}

/// A card's picture, to show, and its web address while none is kept: an
/// embedded photo (vCard 3.0 `ENCODING=b`, vCard 4.0 `data:` address)
/// written once into the cache, named by what it holds, so the same picture
/// is one file; a web address (https only) never loaded here: its copy, once
/// you asked for it (`web_photo_file`), else the address alone, for "Load the
/// photo" (decided 3 November 2026: nothing remote loads by itself).
fn photo_of(card: &[String]) -> (String, String) {
    photo_in(card, &photos_folder())
}

/// The copy kept of a picture on the web, by its address: `web-<hash>.<kind>` in `folder`.
pub fn web_photo_file(folder: &Path, url: &str) -> Option<std::path::PathBuf> {
    let stem = format!("web-{}", vdir::content_hash(url.trim().as_bytes()));
    ["jpeg", "png", "webp", "gif"].iter().map(|kind| folder.join(format!("{stem}.{kind}"))).find(|p| p.present_file())
}

/// Where the copy of a picture on the web goes, its kind given ("png").
pub fn web_photo_path(folder: &Path, url: &str, kind: &str) -> std::path::PathBuf {
    folder.join(format!("web-{}.{kind}", vdir::content_hash(url.trim().as_bytes())))
}

fn photo_in(card: &[String], folder: &Path) -> (String, String) {
    let shown = photo_shown(card, folder);
    match shown.strip_prefix("web:") {
        Some(url) => match web_photo_file(folder, url) {
            Some(kept) => (crate::notes::file_url(&kept), String::new()),
            None => (String::new(), url.to_string()),
        },
        None => (shown, String::new()),
    }
}

/// The picture as a file URL, `web:<address>` for an https one, "" for none.
fn photo_shown(card: &[String], folder: &Path) -> String {
    let Some(line) = card.iter().find(|l| lines::name(l) == "PHOTO") else { return String::new() };
    let parsed = split_line(line);
    let value = parsed.value.trim();
    let embedded = parsed.params.iter().any(|(k, v)| k == "ENCODING" && (v.eq_ignore_ascii_case("b") || v.eq_ignore_ascii_case("base64")));
    let (bytes, kind) = match value.strip_prefix("data:").and_then(|d| d.split_once(";base64,")) {
        Some((media, data)) => (lines::base64_decode(data), media.rsplit('/').next().unwrap_or("jpeg").to_ascii_lowercase()),
        None if embedded => (lines::base64_decode(value), parsed.params.iter().find(|(k, _)| k == "TYPE").map_or("jpeg".to_string(), |(_, v)| v.to_ascii_lowercase())),
        None if value.starts_with("https://") => return format!("web:{value}"),
        None => return String::new(),
    };
    let Some(bytes) = bytes.filter(|b| !b.is_empty()) else { return String::new() };
    let kind: String = kind.chars().filter(char::is_ascii_alphanumeric).take(5).collect();
    let path = folder.join(format!("{}.{}", vdir::content_hash(&bytes), if kind.is_empty() { "jpeg" } else { &kind }));
    if !path.present() {
        let written = path.parent().map(crate::files::create_dir_all).transpose().and_then(|_| crate::files::write(&path, &bytes));
        if written.is_err() {
            return String::new();
        }
    }
    // "file:///C:/…" on Windows, not "file://C:\…", which shows nothing.
    crate::notes::file_url(&path)
}

/// ADR's seven parts (box, extended, street, locality, region, code, country) on lines:
/// the street, then "code locality", the region, the country.
fn address_lines(parts: &[String]) -> String {
    let pick = |i: usize| parts.get(i).map(|s| s.trim().to_string()).unwrap_or_default();
    let city = [pick(5), pick(3)].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    [pick(0), pick(1), pick(2), city, pick(4), pick(6)].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n")
}

/// Whether a line is "code locality": its first word four or five digits
/// ("69000 Lyon Cedex 03", "1000 Bruxelles"), not a street number ("1 allée…").
fn is_code_line(line: &str) -> bool {
    let first = line.split_whitespace().next().unwrap_or("");
    (4..=5).contains(&first.len()) && first.chars().all(|c| c.is_ascii_digit())
}

/// Lines back into ADR's parts, for an address typed or changed here: a line
/// whose first word is a postal code is "code locality"; after it, a last line
/// is the country; the lines before make the street.
pub(crate) fn address_parts(text: &str) -> Vec<String> {
    let mut lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let code_line = lines.iter().rposition(|l| is_code_line(l));
    let country = match code_line {
        Some(position) if position + 1 < lines.len() => lines.pop().unwrap_or("").to_string(),
        None if lines.len() >= 3 => lines.pop().unwrap_or("").to_string(),
        _ => String::new(),
    };
    let (mut code, mut locality) = (String::new(), String::new());
    if let Some(position) = lines.iter().rposition(|l| is_code_line(l)) {
        let line = lines.remove(position);
        match line.split_once(' ') {
            Some((c, l)) => (code, locality) = (c.to_string(), l.trim().to_string()),
            None => code = line.to_string(),
        }
    } else if lines.len() >= 2 {
        locality = lines.pop().unwrap_or("").to_string();
    }
    vec![String::new(), String::new(), lines.join(", "), locality, String::new(), code, country]
}

/// An address as it reads back once written: its lines, their parts found.
pub fn tidy_address(text: &str) -> String {
    address_lines(&address_parts(text))
}

/// "1984-05-12", or "--05-12" without the year: from "19840512", "1984-05-12T00:00:00",
/// and Apple's way of saying "no year" (X-APPLE-OMIT-YEAR).
fn birthday_of(line: &Line) -> String {
    let raw = lines::unescape(line.value);
    let digits: String = raw.split('T').next().unwrap_or("").chars().filter(|c| c.is_ascii_digit() || *c == '-').collect();
    let compact: String = digits.replace('-', "");
    let omitted = line.params.iter().find(|(n, _)| n == "X-APPLE-OMIT-YEAR").map(|(_, v)| v.clone());
    let (year, rest) = if digits.starts_with("--") {
        (None, compact.as_str())
    } else if compact.len() >= 8 {
        (Some(&compact[..4]), &compact[4..])
    } else {
        return raw.trim().to_string();
    };
    let (month, day) = (rest.get(..2).unwrap_or(""), rest.get(2..4).unwrap_or(""));
    match year.filter(|y| omitted.as_deref() != Some(*y)) {
        Some(year) => format!("{year}-{month}-{day}"),
        None => format!("--{month}-{day}"),
    }
}

/// A birthday's line as the card's version writes one: a whole day as typed (« 1984-05-12 »);
/// a day without its year (« --05-12 ») as vCard 4.0 says it (`BDAY:--0512`, RFC 6350 §4.3.1),
/// and in a 3.0 card, which has no day without a year (RFC 2426), as phones write it: Apple's
/// year 1604 marked as left out (`BDAY;X-APPLE-OMIT-YEAR=1604:1604-05-12`), which DAVx⁵ and
/// Nextcloud read as a day and a month alone (docs/research/android-providers.md §2.3).
/// `birthday_of` reads both back as « --05-12 ».
fn birthday_line(card: &[String], day: &str) -> String {
    let parts = day.strip_prefix("--").map(|rest| rest.replace('-', "")).filter(|md| md.len() == 4 && md.chars().all(|c| c.is_ascii_digit()));
    let Some(md) = parts else { return format!("BDAY:{}", one_line(day)) };
    let four = card.iter().any(|l| lines::name(l) == "VERSION" && lines::value(l).trim() == "4.0");
    if four { format!("BDAY:--{md}") } else { format!("BDAY;X-APPLE-OMIT-YEAR=1604:1604-{}-{}", &md[..2], &md[2..]) }
}

/// The card's text with what the form changed, and nothing else: an unchanged
/// value keeps its line byte for byte (its group, its PREF, its spelling), so
/// what another application wrote is never rewritten for nothing. A card
/// nothing changed in comes back exactly as it was.
pub fn apply(text: &str, edit: &ContactEdit) -> String {
    applied(text, edit, None)
}

/// `apply`, the entries of one property (`EMAIL`, `TEL`, `ADR`) paired with the lines they were
/// read from (`paired`: each entry's value as read and its place, in the edit's order, `WAS`,
/// `AT`): such an entry whose value changed rewrites its own line's value (`merge`).
fn applied(text: &str, edit: &ContactEdit, paired: Option<(&str, &[Option<Read>])>) -> String {
    let original = lines::unfold(text);
    let mut out: Vec<Option<String>> = original.iter().cloned().map(Some).collect();
    let mut added: Vec<String> = Vec::new();
    let mut changed = false;
    let typed = edit.name_or_parts();
    let name = typed.as_str();
    // The name's parts first, from the name as the card shows it now (`wanted_n`).
    let old_name = original.iter().filter(|l| lines::name(l) == "FN").map(|l| shown(l)).filter(|v| !v.is_empty()).collect::<Vec<_>>().join("\n");
    if let Some(parts) = wanted_n(&original, edit, &old_name, name) {
        changed = true;
        let line = n_line(&original, &parts);
        let present: Vec<usize> = original.iter().enumerate().filter(|(_, l)| lines::name(l) == "N").map(|(i, _)| i).collect();
        for &i in &present {
            out[i] = None;
        }
        match present.first() {
            Some(&i) => out[i] = Some(line),
            None => added.push(line),
        }
    }
    // Single values: kept when they read the same.
    for (property, wanted, write) in [
        ("FN", name.to_string(), format!("FN:{}", lines::escape(name))),
        ("ORG", edit.org.trim().to_string(), format!("ORG:{}", lines::escape(edit.org.trim()))),
        ("TITLE", edit.title.trim().to_string(), format!("TITLE:{}", lines::escape(edit.title.trim()))),
        ("BDAY", edit.birthday.trim().to_string(), birthday_line(&original, edit.birthday.trim())),
        ("NOTE", edit.notes.trim().to_string(), format!("NOTE:{}", lines::escape(edit.notes.trim()))),
    ] {
        let present: Vec<usize> = original.iter().enumerate().filter(|(_, l)| lines::name(l) == property).map(|(i, _)| i).collect();
        let current = present.iter().map(|&i| shown(&original[i])).filter(|v| !v.is_empty()).collect::<Vec<_>>().join("\n");
        if current == wanted {
            continue;
        }
        changed = true;
        for &i in &present {
            out[i] = None;
        }
        if !wanted.is_empty() {
            match present.first() {
                Some(&i) => out[i] = Some(write),
                None => added.push(write),
            }
        }
    }
    // Several values: each kept, relabelled, added or removed, by its value.
    let emails: Vec<(String, String)> = edit.emails.iter().map(|e| (e.label.clone(), e.value.trim().to_string())).collect();
    let phones: Vec<(String, String)> = edit.phones.iter().map(|e| (e.label.clone(), e.value.trim().to_string())).collect();
    let addresses: Vec<(String, String)> = edit.addresses.iter().map(|e| (e.label.clone(), e.value.trim().to_string())).collect();
    let urls: Vec<(String, String)> = edit.urls.iter().map(|u| (String::new(), u.trim().to_string())).collect();
    for (property, wanted) in [("EMAIL", emails), ("TEL", phones), ("ADR", addresses), ("URL", urls)] {
        let was: &[Option<Read>] = paired.filter(|(p, _)| *p == property).map(|(_, was)| was).unwrap_or_default();
        // A web address has no label on the card: its line kept as it is, TYPE and all.
        changed |= merge(&original, &mut out, &mut added, property, &wanted, was, property != "URL");
    }
    // The calendar lines, when given: each kept by its address, the others taken out, new ones added.
    for (line, wanted) in [(CalendarLine::Busy, &edit.busy_urls), (CalendarLine::Calendar, &edit.calendar_urls)] {
        if let Some(wanted) = wanted {
            changed |= set_calendar_lines(&original, &mut out, &mut added, line, wanted);
        }
    }
    // Categories: as they are, unless the form gives others; then one line.
    if let Some(wanted) = &edit.categories {
        changed |= set_categories(&original, &mut out, &mut added, wanted);
    }
    // Its point (`GEO`), when given: in its version's own form; the same point keeps its line.
    if let Some(wanted) = &edit.geo {
        changed |= set_geo(&original, &mut out, &mut added, wanted);
    }
    if !changed {
        return text.to_string();
    }
    let mut kept: Vec<String> = out.into_iter().flatten().filter(|l| lines::name(l) != "REV").collect();
    added.push(format!("REV:{}", now_stamp()));
    // Before END:VCARD.
    let end = kept.iter().rposition(|l| lines::name(l) == "END").unwrap_or(kept.len());
    kept.splice(end..end, added);
    lines::fold(&kept)
}

/// One of a card's lines that tie a calendar to its owner (RFC 6350 §6.9,
/// RFC 2739 for vCard 3.0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CalendarLine {
    /// `FBURL`: the owner's busy times alone (an agenda read for its availability).
    Busy,
    /// `CALURI`: a calendar of theirs, read with its events.
    Calendar,
}

impl CalendarLine {
    pub fn property(self) -> &'static str {
        match self {
            CalendarLine::Busy => "FBURL",
            CalendarLine::Calendar => "CALURI",
        }
    }

    /// The line an agenda read with `access` is tied by.
    pub fn for_access(access: crate::agendas::Access) -> CalendarLine {
        if access == crate::agendas::Access::Availability { CalendarLine::Busy } else { CalendarLine::Calendar }
    }
}

/// A calendar's address as compared (`together::owners`): `webcal` read as
/// `https`, the scheme and host in lower case, no trailing slash, no spaces
/// around. "" for nothing.
pub fn address_key(url: &str) -> String {
    let url = url.trim();
    let (scheme, rest) = match url.split_once("://") {
        Some((scheme, rest)) => (scheme.to_ascii_lowercase(), rest),
        None => (String::new(), url),
    };
    let scheme = match scheme.as_str() {
        "webcal" | "webcals" => "https".to_string(),
        _ => scheme,
    };
    let (host, path) = rest.split_once('/').map_or((rest, ""), |(h, p)| (h, p));
    let path = path.trim_end_matches('/');
    let host = host.to_ascii_lowercase();
    let joined = if path.is_empty() { host } else { format!("{host}/{path}") };
    if scheme.is_empty() { joined } else { format!("{scheme}://{joined}") }
}

/// A calendar's address shown by its domain alone ("cloud.example.org"), as
/// agents read it while sign-in links are masked: an address by link is a key
/// to what it shows. "" for an address with no host.
pub fn address_domain(url: &str) -> String {
    let rest = url.trim().split_once("://").map_or(url.trim(), |(_, r)| r);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
    host.to_ascii_lowercase()
}

/// Who else sees the address book the card at `path` is kept in
/// (`vdir::Collection::seen_by`): (shared, names); (false, none) for a book
/// of the person's alone, or one not found.
pub fn book_seen_by(path: &std::path::Path) -> (bool, Vec<String>) {
    let Some(dir) = path.parent() else { return (false, Vec::new()) };
    crate::vdir::collections(crate::vdir::Kind::Contacts).into_iter().find(|b| b.dir == dir).map_or((false, Vec::new()), |b| b.seen_by())
}

/// Whether a text reads as a calendar's address a card may hold: http(s) or
/// webcal(s), a host, on one line, not too long.
pub fn calendar_address_reads(url: &str) -> bool {
    let url = url.trim();
    let scheme = url.split_once("://").map(|(s, _)| s.to_ascii_lowercase());
    matches!(scheme.as_deref(), Some("https" | "http" | "webcal" | "webcals")) && !address_domain(url).is_empty() && !url.contains(char::is_whitespace) && url.len() <= 2048
}

/// A card's `line` lines made `wanted`: a line whose address reads the same
/// (`address_key`) kept byte for byte, the others taken out, each new one
/// added in the card's version's form (4.0: `;MEDIATYPE=text/calendar`; 3.0
/// has no media type). Whether anything changed.
fn set_calendar_lines(original: &[String], out: &mut [Option<String>], added: &mut Vec<String>, line: CalendarLine, wanted: &[String]) -> bool {
    let property = line.property();
    let four = original.iter().any(|l| l.trim().eq_ignore_ascii_case("VERSION:4.0"));
    let present: Vec<usize> = original.iter().enumerate().filter(|(_, l)| lines::name(l) == property).map(|(i, _)| i).collect();
    let mut used: Vec<usize> = Vec::new();
    let mut changed = false;
    let mut seen: Vec<String> = Vec::new();
    for url in wanted.iter().map(|u| one_line(u.trim())).filter(|u| !u.is_empty()) {
        let key = address_key(&url);
        if seen.contains(&key) {
            continue;
        }
        seen.push(key.clone());
        match present.iter().copied().find(|i| !used.contains(i) && address_key(&shown(&original[*i])) == key) {
            Some(i) => used.push(i),
            None => {
                changed = true;
                added.push(if four { format!("{property};MEDIATYPE=text/calendar:{url}") } else { format!("{property}:{url}") });
            }
        }
    }
    for &i in present.iter().filter(|i| !used.contains(i)) {
        changed = true;
        out[i] = None;
    }
    changed
}

/// The card's text with one calendar line added (`add`) or taken out, every
/// other line byte for byte and `REV` renewed: how an agenda is tied to its
/// owner (`together::owners`), from the agenda's row or the card. None when
/// nothing changes (the line is there already, or not there to take out).
pub fn with_calendar_line(text: &str, line: CalendarLine, url: &str, add: bool) -> Option<String> {
    let card = lines::unfold(text);
    let key = address_key(url);
    if key.is_empty() {
        return None;
    }
    let mut current: Vec<String> = card.iter().filter(|l| lines::name(l) == line.property()).map(|l| shown(l)).collect();
    let had = current.iter().any(|u| address_key(u) == key);
    if had == add {
        return None;
    }
    if add {
        current.push(url.trim().to_string());
    } else {
        current.retain(|u| address_key(u) != key);
    }
    let mut out: Vec<Option<String>> = card.iter().cloned().map(Some).collect();
    let mut added: Vec<String> = Vec::new();
    if !set_calendar_lines(&card, &mut out, &mut added, line, &current) {
        return None;
    }
    let mut kept: Vec<String> = out.into_iter().flatten().filter(|l| lines::name(l) != "REV").collect();
    added.push(format!("REV:{}", now_stamp()));
    let end = kept.iter().rposition(|l| lines::name(l) == "END").unwrap_or(kept.len());
    kept.splice(end..end, added);
    Some(lines::fold(&kept))
}

/// The card's point made `wanted` ("48.8566;2.3522", "" for none): its
/// `GEO` line kept when it says the same point, else one line in the card's
/// version's form (4.0: `GEO:geo:48.856600,2.352200`; 3.0: two numbers).
/// A value that reads as no point changes nothing. Whether anything changed.
fn set_geo(original: &[String], out: &mut [Option<String>], added: &mut Vec<String>, wanted: &str) -> bool {
    let point = geo_of_value(wanted);
    if !wanted.trim().is_empty() && point.is_none() {
        return false;
    }
    let present: Vec<usize> = original.iter().enumerate().filter(|(_, l)| lines::name(l) == "GEO").map(|(i, _)| i).collect();
    let current = present.first().and_then(|&i| geo_of_value(lines::value(&original[i])));
    let same = match (current, point) {
        (Some(a), Some(b)) => (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6,
        (None, None) => present.is_empty(),
        _ => false,
    };
    if same {
        return false;
    }
    for &i in &present {
        out[i] = None;
    }
    if let Some((lat, lon)) = point {
        let four = original.iter().any(|l| l.trim().eq_ignore_ascii_case("VERSION:4.0"));
        let line = if four { format!("GEO:geo:{lat:.6},{lon:.6}") } else { format!("GEO:{lat:.6};{lon:.6}") };
        match present.first() {
            Some(&i) => out[i] = Some(line),
            None => added.push(line),
        }
    }
    true
}

/// The card's categories made these (`category_key` once each): its CATEGORIES
/// lines untouched when they say the same, else one line where the first was.
/// Returns whether anything changed.
fn set_categories(original: &[String], out: &mut [Option<String>], added: &mut Vec<String>, wanted: &[String]) -> bool {
    let mut names: Vec<String> = Vec::new();
    for name in wanted.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
        if !names.iter().any(|n| category_key(n) == category_key(name)) {
            names.push(name.to_string());
        }
    }
    if categories_of(original) == names {
        return false;
    }
    let present: Vec<usize> = original.iter().enumerate().filter(|(_, l)| lines::name(l) == "CATEGORIES").map(|(i, _)| i).collect();
    for &i in &present {
        out[i] = None;
    }
    if !names.is_empty() {
        let line = categories_line(&names);
        match present.first() {
            Some(&i) => out[i] = Some(line),
            None => added.push(line),
        }
    }
    true
}

/// A card with groups added and others taken out (the Contacts page's batch
/// actions, wave D), each compared as the sender lists compare them
/// (`category_key`); its other lines byte for byte, its CATEGORIES lines as
/// `set_categories` writes them, `REV` renewed. None when nothing changes: it
/// has them all already, or none of those to take out.
pub fn with_categories(text: &str, add: &[String], remove: &[String]) -> Option<String> {
    let original = lines::unfold(text);
    let gone: Vec<String> = remove.iter().map(|r| category_key(r)).filter(|k| !k.is_empty()).collect();
    let mut wanted: Vec<String> = categories_of(&original).into_iter().filter(|c| !gone.contains(&category_key(c))).collect();
    for name in add.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
        if !wanted.iter().any(|c| category_key(c) == category_key(name)) {
            wanted.push(name.to_string());
        }
    }
    let mut out: Vec<Option<String>> = original.iter().cloned().map(Some).collect();
    let mut added: Vec<String> = Vec::new();
    if !set_categories(&original, &mut out, &mut added, &wanted) {
        return None;
    }
    Some(rewritten(out, added))
}

/// What "Move the title into its field" does to one card (wave D).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TitleMove {
    /// Its name begins with a title: the card with the title in `N`'s prefix
    /// and its displayed name (`FN`) without it. `after` the name it shows then;
    /// `kept` when `N` held that title already, and only the name is cleaned;
    /// `sure` when the title cannot be anything else (`titles::sure`): the
    /// others are offered unticked ("Me Work", "Dr Martens Store").
    Moves { title: String, before: String, after: String, kept: bool, sure: bool, text: String },
    /// Its name begins with no title (or it has no `FN` to clean).
    None,
    /// Its title field holds another title already (this one): left as it is.
    Differs(String),
    /// Its name is two people's ("M. et Mme Dupont"): never changed.
    Household,
}

/// A card's title moved from its displayed name into its title field: `FN`
/// "Mme Jeanne Martin" becomes "Jeanne Martin", `N`'s prefix "Mme" (its given
/// names lose the title too when Sioul's former guess put it there); a card
/// without `N` gets one guessed from the name left, with the title. `TITLE`
/// (the job) and every other line stay byte for byte; `REV` renewed.
pub fn move_title(text: &str) -> TitleMove {
    let card = lines::unfold(text);
    let Some(fn_at) = card.iter().position(|l| lines::name(l) == "FN") else { return TitleMove::None };
    let before = shown(&card[fn_at]);
    // Two people's name, whatever follows its title ("M. et Mme Dupont", "M & Mme Dupont"): never changed.
    if before.split_whitespace().next().is_some_and(crate::titles::is_title) && crate::titles::household(&before) {
        return TitleMove::Household;
    }
    let Some((title, rest)) = crate::titles::split(&before) else { return TitleMove::None };
    let sure = crate::titles::sure(&title, card_kind(&card));
    let current = n_parts(&card);
    let held = current.as_ref().map(|p| p[3].trim().to_string()).unwrap_or_default();
    if !held.is_empty() && !crate::titles::same(&held, &title) {
        return TitleMove::Differs(held);
    }
    let kept = !held.is_empty();
    let parts = match current {
        Some(mut p) => {
            if p[3].trim().is_empty() {
                p[3] = title.clone();
            }
            // Sioul's former guess put the title among the given names: taken out there too.
            if crate::titles::same(&p[1], &title) {
                p[1] = String::new();
            } else if let Some((t, given)) = crate::titles::split(&p[1])
                && crate::titles::same(&t, &title)
            {
                p[1] = given;
            }
            p
        }
        None => {
            let mut p = structured_name(&rest);
            p[3] = title.clone();
            p
        }
    };
    let mut out: Vec<Option<String>> = card.iter().cloned().map(Some).collect();
    // The name's own line keeps its parameters (LANGUAGE…): only its value changes.
    let fn_value = lines::value(&card[fn_at]);
    out[fn_at] = Some(format!("{}{}", &card[fn_at][..card[fn_at].len() - fn_value.len()], lines::escape(&rest)));
    let mut added = Vec::new();
    let line = n_line(&card, &parts);
    match card.iter().position(|l| lines::name(l) == "N") {
        Some(i) => {
            if card[i] != line {
                out[i] = Some(line);
            }
        }
        None => added.push(line),
    }
    TitleMove::Moves { title, before, after: rest, kept, sure, text: rewritten(out, added) }
}

/// A card with these opening hours (`opening`, Sioul's own lines): each of
/// its lines in the place of the first it replaces, the others before
/// `END:VCARD`; every other line byte for byte, `REV` renewed. None when the
/// card says these hours already. Hours taken off (none given) take their
/// lines with them; nothing else is ever removed.
pub fn with_hours(text: &str, hours: &crate::opening::CardHours) -> Option<String> {
    let card = lines::unfold(text);
    if crate::opening::CardHours::of(&card) == *hours {
        return None;
    }
    let wanted = hours.lines();
    let mut out: Vec<Option<String>> = card.iter().cloned().map(Some).collect();
    let mut added = Vec::new();
    for name in [crate::opening::OPEN, crate::opening::PHONE, crate::opening::NOTE, crate::opening::OTHER, crate::opening::CLOSED] {
        let present: Vec<usize> = card.iter().enumerate().filter(|(_, l)| lines::name(l) == name).map(|(i, _)| i).collect();
        for &i in &present {
            out[i] = None;
        }
        if let Some(line) = wanted.iter().find(|l| lines::name(l) == name) {
            match present.first() {
                Some(&i) => out[i] = Some(line.clone()),
                None => added.push(line.clone()),
            }
        }
    }
    Some(rewritten(out, added))
}

/// Apple's mark of a company's card in vCard 3.0, which has no `KIND`.
const SHOW_AS: &str = "X-ABSHOWAS";

/// A card marked as an organisation's (an office, a shop, a practice: the
/// person's word, "This is an office, a shop or a practice", decided 20
/// November 2026), in the way its version lets other programs read it: a
/// vCard 4.0 card gets `KIND:org` (in the place of another `KIND`); a 3.0
/// card, which Sioul's form writes and which has no `KIND`, gets its name
/// written in its organisation (`ORG`) when that is empty, else Apple's
/// `X-ABShowAs:COMPANY`. Every other line byte for byte, `REV` renewed;
/// `card_kind` reads each of them back. None when the card says so already.
pub fn as_office(text: &str) -> Option<String> {
    let card = lines::unfold(text);
    if card_kind(&card) == crate::titles::Card::Company {
        return None;
    }
    let first = |property: &str| card.iter().position(|l| lines::name(l) == property);
    let four = card.iter().any(|l| lines::name(l) == "VERSION" && lines::value(l).trim() == "4.0");
    let mut out: Vec<Option<String>> = card.iter().cloned().map(Some).collect();
    let mut added = Vec::new();
    if !four {
        // vCard 4.0's word in an older card (another program's): `KIND:individual`, which
        // `card_kind` reads first, would say otherwise than the mark and each press would add
        // another; taken out, as `not_office` takes a 3.0 `KIND:org` out (review 68 R68-N2).
        for (i, _) in card.iter().enumerate().filter(|(_, l)| lines::name(l) == "KIND" && shown(l).eq_ignore_ascii_case("individual")) {
            out[i] = None;
        }
    }
    if four {
        match first("KIND") {
            Some(i) => out[i] = Some("KIND:org".into()),
            None => added.push("KIND:org".into()),
        }
    } else if let Some(name) = first("FN").map(|i| shown(&card[i])).filter(|n| !n.is_empty())
        && card.iter().filter(|l| lines::name(l) == "ORG").all(|l| shown(l).is_empty())
    {
        for i in card.iter().enumerate().filter(|(_, l)| lines::name(l) == "ORG").map(|(i, _)| i) {
            out[i] = None;
        }
        added.push(format!("ORG:{}", lines::escape(&name)));
    } else {
        added.push("X-ABShowAs:COMPANY".into());
    }
    Some(rewritten(out, added))
}

/// A card no longer marked as an organisation's (its pill's ✕ on the card, the owner's
/// decision of 25 December 2026), in its version's way. vCard 4.0 says it outright: its `KIND`
/// becomes `KIND:individual` (added when it has none), which `card_kind` reads before anything
/// else, so that an organisation that repeats the name and a name line with no names, as other
/// programs write them, stay on the card (review 66 R66-5). vCard 3.0 has no such word, so what
/// `as_office` writes is taken back: an organisation that only repeats the card's name taken
/// out, a name line with no names (`N:;;;;`) given the guess of the card's name
/// (`structured_name`), its title and additional names kept. In both, Apple's
/// `X-ABShowAs:COMPANY` taken out. Every other line byte for byte, `REV` renewed. None when the
/// card is not said to be an organisation's, or when nothing here could say otherwise (a 3.0
/// card with no name to guess its parts from: review 66 R66-N4).
pub fn not_office(text: &str) -> Option<String> {
    let card = lines::unfold(text);
    if card_kind(&card) != crate::titles::Card::Company {
        return None;
    }
    let fold = |t: &str| folded(t).split_whitespace().collect::<Vec<_>>().join(" ");
    let first = |property: &str| card.iter().find(|l| lines::name(l) == property).map(|l| shown(l)).unwrap_or_default();
    let four = card.iter().any(|l| lines::name(l) == "VERSION" && lines::value(l).trim() == "4.0");
    let name = first("FN");
    let mut out: Vec<Option<String>> = card.iter().cloned().map(Some).collect();
    let mut added = Vec::new();
    if four {
        match card.iter().position(|l| lines::name(l) == "KIND") {
            Some(i) => out[i] = Some("KIND:individual".into()),
            None => added.push("KIND:individual".to_string()),
        }
    }
    for (i, line) in card.iter().enumerate() {
        let property = lines::name(line);
        let said = shown(line);
        let drop = (property == SHOW_AS && said.eq_ignore_ascii_case("company")) || (!four && ((property == "KIND" && said.eq_ignore_ascii_case("org")) || (property == "ORG" && !said.is_empty() && fold(&said) == fold(&name))));
        if drop {
            out[i] = None;
        }
    }
    if !four
        && let Some(parts) = n_parts(&card).filter(|p| [&p[0], &p[1]].iter().all(|n| n.trim().is_empty()))
        && !name.trim().is_empty()
    {
        let mut guess = structured_name(&name);
        if guess[3].is_empty() {
            guess[3] = parts[3].clone();
        }
        guess[2] = parts[2].clone();
        let line = n_line(&card, &guess);
        if let Some(i) = card.iter().position(|l| lines::name(l) == "N") {
            out[i] = Some(line);
        }
    }
    let same = added.is_empty() && out.iter().zip(&card).all(|(now, was)| now.as_deref() == Some(was.as_str()));
    (!same).then(|| rewritten(out, added))
}

/// The edit `apply` reads as no change at all: each field as the card's own lines say it,
/// the way `apply` compares them (its single values every line of theirs, its labelled
/// values with their labels as Sioul reads them, `label_read`), what the form does not show
/// left as it is (None). The base of one field written alone (`with_field`).
pub fn edit_of(text: &str) -> ContactEdit {
    let card = lines::unfold(text);
    let joined = |property: &str| card.iter().filter(|l| lines::name(l) == property).map(|l| shown(l)).filter(|v| !v.is_empty()).collect::<Vec<_>>().join("\n");
    let labeled = |property: &str| card.iter().enumerate().filter(|(_, l)| lines::name(l) == property).map(|(i, l)| Labeled { label: label_read(&card, i), value: shown(l) }).filter(|l| !l.value.is_empty()).collect::<Vec<_>>();
    ContactEdit {
        name: joined("FN"),
        emails: labeled("EMAIL"),
        phones: labeled("TEL"),
        org: joined("ORG"),
        title: joined("TITLE"),
        addresses: labeled("ADR"),
        birthday: joined("BDAY"),
        notes: joined("NOTE"),
        urls: card.iter().filter(|l| lines::name(l) == "URL").map(|l| shown(l)).filter(|u| !u.is_empty()).collect(),
        ..ContactEdit::default()
    }
}

/// The key of a side card's entry that pairs it with the line it was read from: that line's
/// value as read (review 66 R66-1). The card keeps every key of an entry, so a value changed
/// there comes back with it, and `with_field` rewrites that line's value alone.
pub const WAS: &str = "was";
/// Beside `WAS`, the entry's place among the lines of its property that say something, as read:
/// of two lines with one value, the one an entry came from (review 66 R66-N3).
pub const AT: &str = "at";
/// Beside `WAS`, how many lines of its property said something as read: one added or taken out
/// since by another device is seen (review 68 R68-1).
pub const OF: &str = "of";
/// Beside `WAS`, the entry's label as read (`label_read`): of two lines with one value moved
/// elsewhere, the one it came from (review 68 R68-N1).
pub const WAS_LABEL: &str = "was_label";
/// The message `with_field` refuses with when a card's entries were read before another
/// device's change of their lines (`contact-changed-since`, review 68 R68-1): nothing written.
pub const CHANGED_SINCE: &str = "contact-changed-since";

/// What pairs an entry with the line it was read from, when the card gave it: its value as read
/// (`WAS`), its place (`AT`), how many lines said something (`OF`), its label as read (`WAS_LABEL`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Read {
    was: String,
    at: Option<usize>,
    of: Option<usize>,
    label: Option<String>,
}

/// The fields a contact's side card shows and changes (`sheets`' CONTACT), from its text:
/// {name (the name it is shown by), emails, phones, addresses ([{label, value, was, at, of,
/// was_label}], labels as Sioul reads them, `was` the value as read, `at` its place, `of` how
/// many lines said something, `was_label` its label as read: `WAS`, `AT`, `OF`, `WAS_LABEL`),
/// org, title, kind ("org" for an organisation's, else ""), birthday, urls, notes,
/// categories}. Each written back as read changes nothing (`with_field`).
pub fn card_fields(text: &str) -> serde_json::Value {
    let card = lines::unfold(text);
    let edit = edit_of(text);
    // `edit_of`'s entries are the lines that say something, in their order: `at` is that order.
    let entries = |list: &[Labeled]| list.iter().enumerate().map(|(at, e)| serde_json::json!({ "label": e.label, "value": e.value, WAS: e.value, AT: at, OF: list.len(), WAS_LABEL: e.label })).collect::<Vec<_>>();
    serde_json::json!({
        "name": display_name(&card),
        "emails": entries(&edit.emails),
        "phones": entries(&edit.phones),
        "addresses": entries(&edit.addresses),
        "org": edit.org,
        "title": edit.title,
        "kind": if card_kind(&card) == crate::titles::Card::Company { "org" } else { "" },
        "birthday": edit.birthday,
        "urls": edit.urls,
        "notes": edit.notes,
        "categories": categories_of(&card),
    })
}

/// The card's text with one field of its side card changed (`card_fields`' names), as the
/// form would have written it and nothing else (`apply` over `edit_of`): every other line
/// byte for byte. `value` as the card sends it: words, a list of words, a list of {label,
/// value, was, at, of, was_label} (`was`: the value as it was read, `WAS`, which pairs the
/// entry with its line: a value changed rewrites that line's value alone, its group, TYPE
/// words, PREF and other parameters kept; other keys left out), "org" or "" for `kind`. None
/// when it changes nothing (a value written back as read); what went wrong for a field the card
/// does not change here. Entries read before another device changed their lines (a phone's
/// change come through the server while the card was open, `changed_since`) are refused with
/// `CHANGED_SINCE`, nothing written: their list would be written over that change (review 68
/// R68-1).
pub fn with_field(text: &str, field: &str, value: &serde_json::Value) -> Result<Option<String>, String> {
    let words = |v: &serde_json::Value| v.as_str().map(str::to_string).unwrap_or_else(|| if v.is_null() { String::new() } else { v.to_string() });
    let list = |v: &serde_json::Value| -> Vec<String> {
        match v {
            serde_json::Value::Array(items) => items.iter().map(|i| words(i).trim().to_string()).filter(|i| !i.is_empty()).collect(),
            other => words(other).lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect(),
        }
    };
    let number = |v: Option<&serde_json::Value>| v.and_then(serde_json::Value::as_u64).and_then(|n| usize::try_from(n).ok());
    // Each entry with what it was read as, when it says it (`WAS`, `AT`, `OF`, `WAS_LABEL`).
    let labelled = |v: &serde_json::Value| -> (Vec<Labeled>, Vec<Option<Read>>) {
        v.as_array()
            .into_iter()
            .flatten()
            .map(|e| match e {
                serde_json::Value::Object(entry) => {
                    let read = entry.get(WAS).and_then(|w| w.as_str()).map(|w| Read {
                        was: w.trim().to_string(),
                        at: number(entry.get(AT)),
                        of: number(entry.get(OF)),
                        label: entry.get(WAS_LABEL).and_then(|l| l.as_str()).map(str::to_string),
                    });
                    (Labeled { label: entry.get("label").map(words).unwrap_or_default(), value: entry.get("value").map(words).unwrap_or_default() }, read)
                }
                other => (Labeled { label: String::new(), value: words(other) }, None),
            })
            .filter(|(e, _)| !e.value.trim().is_empty())
            .unzip()
    };
    let mut edit = edit_of(text);
    let mut paired: Option<(&str, Vec<Option<Read>>)> = None;
    match field {
        "kind" => return Ok(if words(value).trim() == "org" { as_office(text) } else { not_office(text) }),
        "name" => edit.name = words(value),
        "org" => edit.org = words(value),
        "title" => edit.title = words(value),
        "birthday" => edit.birthday = words(value),
        "notes" => edit.notes = words(value),
        "emails" | "phones" | "addresses" => {
            let (entries, was) = labelled(value);
            let property = match field {
                "emails" => {
                    edit.emails = entries;
                    "EMAIL"
                }
                "phones" => {
                    edit.phones = entries;
                    "TEL"
                }
                _ => {
                    edit.addresses = entries;
                    "ADR"
                }
            };
            paired = Some((property, was));
        }
        "urls" => edit.urls = list(value),
        "categories" => edit.categories = Some(list(value)),
        other => return Err(format!("“{other}” is no field a contact's card changes")),
    }
    if let Some((property, was)) = &paired
        && changed_since(&lines::unfold(text), property, was)
    {
        return Err(CHANGED_SINCE.to_string());
    }
    let written = applied(text, &edit, paired.as_ref().map(|(property, was)| (*property, was.as_slice())));
    Ok((written != text).then_some(written))
}

/// `with_field` for a list the card writes whole by value (`urls`, `categories`), given with that
/// list as the card or an agent read it (`read`): refused with `CHANGED_SINCE`, nothing written,
/// when `text`, the text the write goes over, no longer says it (another device's change, come
/// through the server while the card was open), which the list sent would write over (reviews
/// 70 R70-N7, 72 R72-N1). Compared with that same text, no second read in between: categories
/// as `card_fields` reads them (each once, `category_key`), web addresses trimmed, in their
/// order. No `read` (an agent that gives none), or any other field: `with_field` as before.
pub fn with_field_as_read(text: &str, field: &str, value: &serde_json::Value, read: Option<&serde_json::Value>) -> Result<Option<String>, String> {
    if read.is_some_and(|read| list_changed(text, field, read)) {
        return Err(CHANGED_SINCE.to_string());
    }
    with_field(text, field, value)
}

/// Whether `text` no longer says a list the card writes whole by value (`urls`, `categories`) as
/// it was read (`read`); false for every other field, and for no list as read (null). What
/// `with_field_as_read` refuses, and MCP's `update_contact` with its `was`.
pub fn list_changed(text: &str, field: &str, read: &serde_json::Value) -> bool {
    list_changed_shown(text, field, read, str::to_string)
}

/// `list_changed`, each line of the list as `text` says it given first as its reader was given
/// it (`shown`: an agent's mask, a sign-in link said « [link hidden] »), so that a list read
/// masked compares with the file masked alike (review 80 R80-6).
pub fn list_changed_shown(text: &str, field: &str, read: &serde_json::Value, shown: impl Fn(&str) -> String) -> bool {
    !read.is_null() && list_now(text, field).is_some_and(|now| list_read(field, read) != now.iter().map(|l| shown(l.as_str()).trim().to_string()).collect::<Vec<String>>())
}

/// A list the card writes whole by value as `text` says it (`card_fields`' `urls`, `categories`);
/// None for every other field.
fn list_now(text: &str, field: &str) -> Option<Vec<String>> {
    match field {
        "urls" => Some(edit_of(text).urls.iter().map(|u| u.trim().to_string()).filter(|u| !u.is_empty()).collect()),
        "categories" => Some(categories_of(&lines::unfold(text))),
        _ => None,
    }
}

/// That list as it was read (`with_field_as_read`'s `read`: a list of words, or words on lines),
/// made as `list_now` makes it: each trimmed, empty ones out, a category once.
fn list_read(field: &str, read: &serde_json::Value) -> Vec<String> {
    let given: Vec<String> = match read {
        serde_json::Value::Array(items) => items.iter().map(|i| i.as_str().map(str::to_string).unwrap_or_else(|| i.to_string())).collect(),
        other => other.as_str().unwrap_or_default().lines().map(str::to_string).collect(),
    };
    let mut out: Vec<String> = Vec::new();
    for item in given.iter().map(|i| i.trim()).filter(|i| !i.is_empty()) {
        if field != "categories" || !out.iter().any(|o| category_key(o) == category_key(item)) {
            out.push(item.to_string());
        }
    }
    out
}

/// Whether the lines of `property` no longer read as the side card's entries were read from them
/// (review 68 R68-1): an entry's line, at its place (`AT`; without one, any line not taken by
/// another entry), no longer shows its value as read (`WAS`) or its label as read (`WAS_LABEL`,
/// compared as `merge` compares labels); or the lines that say something are no longer as many
/// (`OF`: one added or taken out elsewhere). A card shown before another device's change (a
/// phone's, through the server; an agent's) would put the old values back, take the new lines
/// out and lose their PREF, parameters and groups: refused instead, and the card read again.
/// Entries that say none of it (an agent's, a line added on the card) are paired by their value.
fn changed_since(card: &[String], property: &str, was: &[Option<Read>]) -> bool {
    let saying: Vec<usize> = card.iter().enumerate().filter(|(_, l)| lines::name(l) == property && !shown(l).is_empty()).map(|(i, _)| i).collect();
    let mut used: Vec<usize> = Vec::new();
    for read in was.iter().flatten() {
        if read.of.is_some_and(|n| n != saying.len()) {
            return true;
        }
        let fits = |i: &usize| !used.contains(i) && shown(&card[*i]) == read.was && read.label.as_ref().is_none_or(|label| label_words(&label_read(card, *i)) == label_words(label));
        let found = match read.at {
            Some(n) => saying.get(n).copied().filter(|i| fits(i)),
            None => saying.iter().copied().find(|i| fits(i)),
        };
        match found {
            Some(i) => used.push(i),
            None => return true,
        }
    }
    false
}

/// A card with one more number (`TEL`) or postal address (`ADR`), unlabelled,
/// as the form would write it; every other line byte for byte, `REV`
/// renewed. None when the card shows that value already (an office's
/// number a lookup found and the person chose to add).
pub fn with_value(text: &str, property: &str, value: &str) -> Option<String> {
    let card = lines::unfold(text);
    let value = value.trim();
    if value.is_empty() || !matches!(property, "TEL" | "ADR") {
        return None;
    }
    let wanted = if property == "ADR" { tidy_address(value) } else { value.to_string() };
    if card.iter().any(|l| lines::name(l) == property && shown(l) == wanted) {
        return None;
    }
    let out: Vec<Option<String>> = card.iter().cloned().map(Some).collect();
    Some(rewritten(out, vec![write_value("", property, "", value, false)]))
}

/// A card's lines as changed, `REV` renewed, what was added before `END:VCARD`.
pub(crate) fn rewritten(out: Vec<Option<String>>, mut added: Vec<String>) -> String {
    let mut kept: Vec<String> = out.into_iter().flatten().filter(|l| lines::name(l) != "REV").collect();
    added.push(format!("REV:{}", now_stamp()));
    let end = kept.iter().rposition(|l| lines::name(l) == "END").unwrap_or(kept.len());
    kept.splice(end..end, added);
    lines::fold(&kept)
}

/// One property of several values: an unchanged value keeps its line byte for byte, its
/// label (`labelled`: not a web address's, which the card does not show) compared as Sioul reads it (`label_read`: a group's Apple label, else its TYPE's
/// words, every one of them); a new label rewrites only what that line says it is for
/// (`relabel`); new values are added; values gone are removed, with the lines their group
/// carried (Apple's `item1.X-ABLabel`). An entry that says the value it was read with (`was`,
/// in `wanted`'s order: the side card's, `WAS`, with its place among the lines that say
/// something, `AT`, so that of two lines with one value it is its own, review 66 R66-N3) is
/// that line's first: its value changed there
/// rewrites that line's value alone (`value_replaced`: its group, TYPE words, PREF and other
/// parameters kept, review 66 R66-1), and its label is compared as the card holds it (`strict`
/// in `same_label`); every other entry is paired by its value. A line with no value (an empty
/// `EMAIL;TYPE=WORK:`, an address said only in its `LABEL` parameter) is never shown, so no
/// edit names it: it stays (review 66 R66-8). Returns whether anything changed.
#[allow(clippy::too_many_arguments)]
fn merge(original: &[String], out: &mut [Option<String>], added: &mut Vec<String>, property: &str, wanted: &[(String, String)], was: &[Option<Read>], labelled: bool) -> bool {
    let present: Vec<usize> = original.iter().enumerate().filter(|(_, l)| lines::name(l) == property).map(|(i, _)| i).collect();
    // The lines that say something, in their order: an entry's place (`AT`) among them.
    let saying: Vec<usize> = present.iter().copied().filter(|i| !shown(&original[*i]).is_empty()).collect();
    let mut used: Vec<usize> = Vec::new();
    let mut changed = false;
    // The entries that say the line they were read from, each paired with that line first: at
    // its place when that line still shows its value, else the first unused one showing it.
    let mut paired: Vec<Option<usize>> = vec![None; wanted.len()];
    // The addresses given another street or another TYPE, each once, for their own 3.0 `LABEL`
    // at the end (`own_label`).
    let mut relabelled: Vec<usize> = Vec::new();
    for (k, (_, value)) in wanted.iter().enumerate() {
        let Some(read) = was.get(k).and_then(Option::as_ref).filter(|_| !value.is_empty()) else { continue };
        let fits = |i: &usize| !used.contains(i) && shown(&original[*i]) == read.was;
        let found = read.at.and_then(|n| saying.get(n).copied()).filter(|i| fits(i)).or_else(|| present.iter().copied().find(|i| fits(i)));
        if let Some(i) = found {
            used.push(i);
            paired[k] = Some(i);
        }
    }
    for (k, (label, value)) in wanted.iter().enumerate().filter(|(_, (_, v))| !v.is_empty()) {
        let found = paired[k].or_else(|| {
            let found = present.iter().copied().find(|i| !used.contains(i) && shown(&original[*i]) == *value);
            used.extend(found);
            found
        });
        match found {
            Some(i) => {
                if shown(&original[i]) != *value {
                    changed = true;
                    let now = value_replaced(&original[i], property, value);
                    if property == "ADR" {
                        stale_labels(original, out, i, &now);
                        // Its label taken out, ez-vcard would give it the next label of its TYPE,
                        // a later address's (review 90 R90-2): its own, at the end.
                        relabelled.push(i);
                    }
                    out[i] = Some(now);
                }
                if labelled && !same_label(original, i, label, paired[k].is_some()) {
                    changed = true;
                    // An address given words vCard knows changes its TYPE, by which ez-vcard gives
                    // it its 3.0 `LABEL`: that label is taken out, as for a value changed, or it
                    // would go to the next address of the old TYPE (review 70 R70-N4). Whatever
                    // its group: ez-vcard never reads groups, and an address Sioul grouped for
                    // words of the person's own keeps its ungrouped label (review 80 R80-1). Its
                    // value is the same, so its group's country code stays (`stale_labels`).
                    if property == "ADR" && !own_words(label.trim()) {
                        stale_labels(original, out, i, &original[i]);
                        relabelled.push(i);
                    }
                    relabel(original, out, added, i, label);
                }
            }
            None => {
                changed = true;
                let words = label.trim();
                if own_words(words) {
                    let group = free_group(out, added);
                    added.push(write_value(&format!("{group}."), property, "", value, false));
                    added.push(format!("{group}.X-ABLabel:{}", lines::escape(words)));
                } else {
                    added.push(write_value("", property, label, value, false));
                }
            }
        }
    }
    for &i in present.iter().filter(|i| !used.contains(i) && !shown(&original[**i]).is_empty()) {
        changed = true;
        // An address's own label (a vCard 3.0 `LABEL` of its TYPE) goes with it, whatever its
        // group (review 80 R80-1); its group's other lines go below.
        if property == "ADR" {
            stale_labels(original, out, i, "");
        }
        out[i] = None;
        // The lines of its group go with it, unless another line still uses the group.
        if let Some((group, _)) = original[i].split([';', ':']).next().and_then(|h| h.rsplit_once('.')) {
            let prefix = format!("{group}.");
            let still_used = original.iter().enumerate().any(|(j, l)| out[j].is_some() && l.starts_with(&prefix) && ["EMAIL", "TEL", "ADR", "URL"].contains(&lines::name(l).as_str()));
            if !still_used {
                for (j, line) in original.iter().enumerate() {
                    if line.starts_with(&prefix) {
                        out[j] = None;
                    }
                }
            }
        }
    }
    // Once every line is as it will be written: an address given another street or another TYPE
    // that would take a later address's label gets its own (review 80 R80-8, review 90 R90-2).
    // Each once, in the card's order: a second call would find its own new label given to it,
    // and write another in its place.
    relabelled.sort_unstable();
    relabelled.dedup();
    for i in relabelled {
        own_label(out, added, i);
    }
    changed
}

/// Address line `i` given another street or another TYPE (`relabel`), its own label taken out (`stale_labels`):
/// when ez-vcard would now give it the 3.0 `LABEL` of a later address of its new TYPE (the
/// first `LABEL` of a TYPE set goes to the first address of that set with none yet,
/// `label_given`), so that the phone would show that address's street for it (review 80
/// R80-8), it gets a `LABEL` of its own, of its TYPE, its text its parts as the card shows
/// them, in the place of the label it would take; that label and each later one of the same
/// TYPE go one place down, the last written at the end, so that each still goes to the
/// address it went to. No address line moves (review 82 R82-3: moving one reordered the card's
/// rows under the caret), and every label line keeps its words byte for byte.
fn own_label(out: &mut [Option<String>], added: &mut Vec<String>, i: usize) {
    let Some(address) = out[i].clone() else { return };
    // The card as it will be written: its lines kept, in their order, then those added.
    let kept: Vec<usize> = (0..out.len()).filter(|&x| out[x].is_some()).collect();
    let mut after: Vec<String> = kept.iter().filter_map(|&x| out[x].clone()).collect();
    after.extend(added.iter().cloned());
    let Some(at) = kept.iter().position(|&x| x == i) else { return };
    let Some(taken) = label_given(&after, at) else { return };
    let types = label_types(&address);
    let words: Vec<String> = types.iter().map(|t| t.to_uppercase()).collect();
    let own = format!("LABEL{}:{}", if words.is_empty() { String::new() } else { format!(";TYPE={}", words.join(",")) }, lines::escape(&shown(&address)));
    // The labels of its TYPE from the one it would take on, each moved one place down.
    let same: Vec<usize> = (taken..after.len()).filter(|&y| lines::name(&after[y]) == "LABEL" && label_types(&after[y]) == types).collect();
    let mut put = |y: usize, line: String| {
        if y < kept.len() {
            out[kept[y]] = Some(line);
        } else {
            added[y - kept.len()] = line;
        }
    };
    let mut next = own;
    for &y in &same {
        put(y, std::mem::replace(&mut next, after[y].clone()));
    }
    added.push(next);
}

/// The lines that still say where address line `i` was, once its value changed to `now` or it is
/// taken out (review 68 R68-3): vCard 3.0's and 2.1's `LABEL` property (RFC 2426 §3.2.2), of its
/// group (`item1.LABEL`), and the one of no group DAVx⁵ shows for it, whatever its own group
/// (ez-vcard pairs them by TYPE and order, never by group, `label_given`; the phone would show
/// the old street; review 80 R80-1); Apple's country code of its group (`X-ABADR`) when its
/// country changed (`now` = the line itself when only its TYPE changes). Taken out: phones then
/// show the address from its parts. Every other line as it is, another address's label included
/// (review 70 R70-3).
fn stale_labels(original: &[String], out: &mut [Option<String>], i: usize, now: &str) {
    let line = &original[i];
    let country = |l: &str| components(lines::value(l)).get(6).map(|c| c.trim().to_lowercase()).unwrap_or_default();
    let elsewhere = now.is_empty() || country(line) != country(now);
    match group_of(line) {
        Some(group) => {
            for (j, other) in original.iter().enumerate() {
                if j != i && in_group(other, group) && (lines::name(other) == "LABEL" || (elsewhere && lines::name(other) == "X-ABADR")) {
                    out[j] = None;
                }
            }
            // The label of no group ez-vcard gives it, which reads no group (review 80 R80-1).
            if let Some(j) = label_given(original, i).filter(|&j| group_of(&original[j]).is_none()) {
                out[j] = None;
            }
        }
        None => {
            if let Some(j) = label_given(original, i) {
                out[j] = None;
            }
        }
    }
}

/// The `LABEL` line that address line `i` is given, as ez-vcard reads a 2.1 or 3.0 card
/// (DAVx⁵'s reader: `StreamReader.assignLabels`, ez-vcard master, read 26 December 2026): each
/// `LABEL`, in the card's order, goes to the first address line, in the card's order, that has
/// no label yet (none given before, no `LABEL` parameter of its own) and whose TYPE words, as a
/// set, are the label's (PREF among them, as ez-vcard counts it a type; 2.1's bare encoding
/// words aside, which it reads as the value's encoding). The n-th `LABEL` of a TYPE set is
/// thus the n-th address's of that set; one that finds none is no address's. None: no label.
fn label_given(card: &[String], i: usize) -> Option<usize> {
    let address = |l: &str| lines::name(l) == "ADR";
    let mut given: Vec<bool> = card.iter().map(|l| address(l) && lines::param(l, "LABEL").is_some()).collect();
    for (j, label) in card.iter().enumerate().filter(|(_, l)| lines::name(l) == "LABEL") {
        let wanted = label_types(label);
        if let Some(at) = (0..card.len()).find(|&at| address(&card[at]) && !given[at] && label_types(&card[at]) == wanted) {
            given[at] = true;
            if at == i {
                return Some(j);
            }
        }
    }
    None
}

/// A line's TYPE words as a set, as ez-vcard pairs a `LABEL` with its address (`label_given`):
/// PREF among them, 2.1's bare encoding words aside.
fn label_types(line: &str) -> std::collections::BTreeSet<String> {
    types_of(&split_line(line)).into_iter().filter(|w| !matches!(w.as_str(), "quoted-printable" | "base64" | "b" | "8bit" | "7bit")).collect()
}

/// Whether `label`, as the form or an agent gives it, says what line `i` already says it is
/// for: the same words as Sioul reads them (`label_read`, case and order of TYPE aside, «
/// mobile » being « cell »), or, for a line without a label of its own words, the first of its
/// TYPE's words alone (what the older form wrote back: « work » for TYPE=WORK,HOME). `strict`:
/// the label comes from the side card, which holds every word as read (`WAS`), so a choice
/// there is the person's own: no first-word reading, and a label of their own words compared
/// with its case (« bureau » → « Bureau » is a change; review 66 R66-N1).
fn same_label(card: &[String], i: usize, label: &str, strict: bool) -> bool {
    let wanted = label_words(label);
    let read = label_read(card, i);
    let own = group_of(&card[i]).and_then(|g| label_line_of(card, g)).is_some_and(|j| !lines::value(&card[j]).trim().is_empty());
    if strict && own && own_words(label.trim()) {
        return read.trim() == label.trim();
    }
    if label_words(&read) == wanted || (wanted.is_empty() && read.trim().is_empty()) {
        return true;
    }
    !strict && !own && wanted.len() == 1 && label_words(&label_of(&split_line(&card[i]))).first() == wanted.first()
}

/// Whether a label is the person's own words, which vCard's TYPE cannot say (« Bureau »,
/// « Atelier »): any but nothing and the words TYPE knows (`known_type`), alone or listed.
fn own_words(label: &str) -> bool {
    let words: Vec<&str> = label.split(',').map(str::trim).filter(|w| !w.is_empty()).collect();
    !words.is_empty() && words.iter().any(|w| known_type(w).is_none())
}

/// A group's name no line of the card uses yet: « itemN », as phones name theirs.
fn free_group(out: &[Option<String>], added: &[String]) -> String {
    let taken: Vec<String> = out.iter().flatten().chain(added.iter()).filter_map(|l| group_of(l)).map(str::to_ascii_lowercase).collect();
    (1..).map(|n| format!("item{n}")).find(|g| !taken.contains(g)).unwrap_or_default()
}

/// Line `i` told it is for `label`, nothing else of it changed. Words vCard knows (work, home,
/// cell, fax, pager; or none): its TYPE's words that say what it is for become those, every
/// other parameter and TYPE word (INTERNET, VOICE, PREF, an X- one) kept as written, its
/// group, name and value byte for byte, and an Apple label of its group taken out. The
/// person's own words (review 57 R57-4): its TYPE kept as it is, never erased, and its group's
/// Apple label set to them (`item1.X-ABLabel:Bureau`), the line given a group when it has
/// none; `label_read` then reads them back, and phones keep them.
fn relabel(original: &[String], out: &mut [Option<String>], added: &mut Vec<String>, i: usize, label: &str) {
    let words = label.trim();
    let current = out[i].clone().unwrap_or_else(|| original[i].clone());
    if !own_words(words) {
        let types: Vec<&str> = words.split(',').filter_map(known_type).collect();
        out[i] = Some(with_types(&current, &types));
        if let Some(j) = group_of(&original[i]).and_then(|g| label_line_of(original, g)) {
            out[j] = None;
        }
        return;
    }
    let said = lines::escape(words);
    match group_of(&original[i]).map(str::to_string) {
        Some(group) => match label_line_of(original, &group) {
            Some(j) => {
                let head = original[j].split(':').next().unwrap_or_default().to_string();
                out[j] = Some(format!("{head}:{said}"));
            }
            None => added.push(format!("{group}.X-ABLabel:{said}")),
        },
        None => {
            let group = free_group(out, added);
            out[i] = Some(format!("{group}.{current}"));
            added.push(format!("{group}.X-ABLabel:{said}"));
        }
    }
}

/// `line` with the TYPE words that say what it is for (work, home, cell…: those `label_of`
/// reads) replaced by `types`, in the place of its first TYPE parameter; every other
/// parameter and TYPE word kept as written (INTERNET, VOICE, PREF, X- ones, PREF=1, its
/// quotes), its group, name and value byte for byte. vCard 2.1's bare words (`TEL;CELL`)
/// read as TYPE words.
fn with_types(line: &str, types: &[&str]) -> String {
    let value = lines::value(line);
    let Some(head) = line.len().checked_sub(value.len() + 1).filter(|&at| line.as_bytes().get(at) == Some(&b':')).map(|at| &line[..at]) else {
        return line.to_string();
    };
    let mut parts: Vec<&str> = Vec::new();
    let (mut quoted, mut start) = (false, 0);
    for (at, c) in head.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted => {
                parts.push(&head[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(&head[start..]);
    let says = |t: &str| {
        let t = t.trim().to_lowercase();
        !t.is_empty() && !matches!(t.as_str(), "internet" | "voice" | "pref" | "x400" | "quoted-printable" | "base64" | "8bit" | "7bit") && !t.starts_with("x-")
    };
    let mut kept: Vec<String> = vec![parts[0].to_string()];
    let mut placed = false;
    for param in &parts[1..] {
        match param.split_once('=') {
            Some((name, values)) if name.trim().eq_ignore_ascii_case("TYPE") => {
                let values = values.trim();
                let quotes = values.starts_with('"');
                let mut words: Vec<String> = values.trim_matches('"').split(',').map(str::trim).filter(|t| !t.is_empty() && !says(t)).map(str::to_string).collect();
                if !placed {
                    words.extend(types.iter().map(|t| t.to_string()));
                    placed = true;
                }
                if !words.is_empty() {
                    let joined = words.join(",");
                    kept.push(if quotes { format!("{name}=\"{joined}\"") } else { format!("{name}={joined}") });
                }
            }
            None if says(param) => {}
            _ => kept.push(param.to_string()),
        }
    }
    if !placed && !types.is_empty() {
        kept.insert(1, format!("TYPE={}", types.join(",")));
    }
    format!("{}:{value}", kept.join(";"))
}

/// A value's line, as vCard 3.0 writes it: every word of its label TYPE knows (« cell, work »:
/// `TYPE=CELL,WORK`, as DAVx⁵ writes Android's « work mobile », review 66 R66-1).
fn write_value(group: &str, property: &str, label: &str, value: &str, preferred: bool) -> String {
    let mut types: Vec<&str> = Vec::new();
    if property == "EMAIL" {
        types.push("INTERNET");
    }
    for known in label.split(',').filter_map(known_type) {
        if !types.contains(&known) {
            types.push(known);
        }
    }
    if preferred {
        types.push("PREF");
    }
    let params = if types.is_empty() { String::new() } else { format!(";TYPE={}", types.join(",")) };
    let value = match property {
        "ADR" => lines::structured(&address_parts(value)),
        "URL" => one_line(value),
        _ => lines::escape(value),
    };
    format!("{group}{property}{params}:{value}")
}

/// `line` with its value changed to `value` and nothing else: its group, name, TYPE words,
/// PREF and every other parameter as written (review 66 R66-1). An address's own `LABEL` and
/// `GEO` parameters said where the old address was, so they go with it; its parts follow its
/// lines as they were read when they are as many (`address_parts_over`). A number written as a
/// link (`VALUE=uri`, vCard 4.0's `tel:`) stays one, as RFC 3966 writes it (`tel_uri`: its
/// spaces as `-`, never escaped as text is, review 68 R68-2); words that are no number there
/// (a letter, a word) are written as text, `VALUE=uri` taken out of the line (RFC 6350 §6.4.1
/// allows text, as the old form and DAVx⁵ write it). A line written as text stays text. A line
/// without its colon (a broken card) is written anew.
fn value_replaced(line: &str, property: &str, value: &str) -> String {
    let old = lines::value(line);
    let Some(head) = line.len().checked_sub(old.len() + 1).filter(|&at| line.as_bytes().get(at) == Some(&b':')).map(|at| &line[..at]) else {
        return write_value(group_of(line).map(|g| format!("{g}.")).as_deref().unwrap_or_default(), property, "", value, false);
    };
    let uri = property == "TEL" && lines::params(line).iter().any(|(n, v)| n == "VALUE" && v.eq_ignore_ascii_case("uri"));
    let link = if uri { tel_uri(value) } else { None };
    let written = match (property, &link) {
        ("ADR", _) => lines::structured(&address_parts_over(&components(old), value)),
        ("URL", _) => one_line(value),
        ("TEL", Some(link)) => link.clone(),
        _ => lines::escape(value),
    };
    let head = if property == "ADR" {
        without_params(head, &["LABEL", "GEO"])
    } else if uri && link.is_none() {
        without_params(head, &["VALUE"])
    } else {
        head.to_string()
    };
    // vCard 2.1's encoding said how the old value was written (`ENCODING=QUOTED-PRINTABLE`, its
    // bare `QUOTED-PRINTABLE`): the new one is plain text, which a `=` and two hex digits must
    // never be decoded from (review 68 R68-N3). Its `CHARSET` stays, said as the new value's,
    // UTF-8: a 2.1 reader without it reads « Église » as ASCII or Latin-1 (review 70 R70-N3).
    let head = charset_utf8(&without_params(&head, &["ENCODING", "QUOTED-PRINTABLE"]));
    format!("{head}:{written}")
}

/// A line's head with its `CHARSET` said as UTF-8, the charset of what Sioul writes: one that
/// said it already kept as written, another (`ISO-8859-1`, which told how the old value's bytes
/// were encoded) said anew; a head without one as it is.
fn charset_utf8(head: &str) -> String {
    let parts = head_parts(head);
    let first = parts.first().copied().unwrap_or_default();
    let said = parts.iter().skip(1).map(|p| match p.split_once('=') {
        Some((name, value)) if name.trim().eq_ignore_ascii_case("CHARSET") && !value.trim().trim_matches('"').eq_ignore_ascii_case("UTF-8") => "CHARSET=UTF-8",
        _ => *p,
    });
    std::iter::once(first).chain(said).collect::<Vec<_>>().join(";")
}

/// A line's head cut at each `;` outside quotes: its group and name first, then each parameter as written.
fn head_parts(head: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = Vec::new();
    let (mut quoted, mut start) = (false, 0);
    for (at, c) in head.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted => {
                parts.push(&head[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(&head[start..]);
    parts
}

/// A number as a `tel:` link (RFC 3966 §3), for a line written as one (vCard 4.0's
/// `TEL;VALUE=uri`, review 68 R68-2): « 06 12 34 56 78 » as `tel:06-12-34-56-78`, « +33 6 12 34
/// 56 78 » as `tel:+33-6-12-34-56-78`, each run of spaces a `-` (a visual separator), `+` and
/// the digits as typed, nothing escaped (a text's `\,` and `\;` would break the link); a link
/// typed whole (« tel:+33-6-…;ext=12 ») kept as typed, its number's spaces as `-`, each parameter
/// after a `;` with no space around its name and its value (`tel_param`). None when the words, a
/// link's number or one of its parameters are not what a link can hold (a letter, a word: only
/// digits, `+` first, `-`, `.`, `(`, `)`, `*`, `#`; a parameter as RFC 3966 §3 writes one): the
/// line is then written as text, so « tel:+33-6-… (bureau) » and « tel:…;ext=12 (bureau) » keep
/// their words as typed (reviews 70 R70-N2, 79 R79-2).
fn tel_uri(value: &str) -> Option<String> {
    let value = one_line(value.trim());
    let dashed = |words: &str| words.split_whitespace().collect::<Vec<_>>().join("-");
    let fits = |number: &str| {
        let digits = number.strip_prefix('+').unwrap_or(number);
        digits.chars().any(|c| c.is_ascii_digit()) && digits.chars().all(|c| c.is_ascii_digit() || matches!(c, '-' | '.' | '(' | ')' | '*' | '#'))
    };
    if let Some(scheme) = value.get(..4).filter(|scheme| scheme.eq_ignore_ascii_case("tel:")) {
        let rest = &value[4..];
        let (number, params) = rest.split_once(';').unwrap_or((rest, ""));
        let number = dashed(number);
        if !fits(&number) {
            return None;
        }
        let mut out = vec![format!("{scheme}{number}")];
        for param in params.split(';').filter(|p| !p.trim().is_empty()) {
            out.push(tel_param(param)?);
        }
        return Some(out.join(";"));
    }
    let number = dashed(&value);
    fits(&number).then(|| format!("tel:{number}"))
}

/// One parameter of a `tel:` link typed whole, as RFC 3966 §3 writes one: its name and its value
/// each trimmed (« ext = 12 » as `ext=12`); the name letters, digits and `-`, the value with no
/// space and only the characters a parameter's value holds (letters, digits, `-_.!~*'()`,
/// `[]/:&+$`, `%` and two hex digits); an `ext` (an extension) phone digits alone, at least one
/// digit (`-`, `.`, `(`, `)` as separators); a `phone-context` a global number or a domain name
/// (`context_reads`); a name with no value only `enumdi`, the one RFC 4759 defines so, since
/// `ext`, `isub` and `phone-context` always take one. None otherwise: words typed after a `;`
/// (« ;ext=12 (bureau) », « ; voir avec … », « ;bureau ») are no parameter, and the line is
/// written as text (review 79 R79-2, review 81 R81-N1).
fn tel_param(param: &str) -> Option<String> {
    let (name, value) = match param.split_once('=') {
        Some((name, value)) => (name.trim(), Some(value.trim())),
        None => (param.trim(), None),
    };
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return None;
    }
    let Some(value) = value else {
        return name.eq_ignore_ascii_case("enumdi").then(|| name.to_string());
    };
    let bytes = value.as_bytes();
    let escaped = |at: usize| bytes.len() > at + 2 && bytes[at + 1].is_ascii_hexdigit() && bytes[at + 2].is_ascii_hexdigit();
    let holds = !value.is_empty()
        && value.char_indices().all(|(at, c)| c.is_ascii_alphanumeric() || "-_.!~*'()[]/:&+$".contains(c) || (c == '%' && escaped(at)));
    let extension = !name.eq_ignore_ascii_case("ext") || (value.chars().any(|c| c.is_ascii_digit()) && value.chars().all(|c| c.is_ascii_digit() || matches!(c, '-' | '.' | '(' | ')')));
    let context = !name.eq_ignore_ascii_case("phone-context") || context_reads(value);
    (holds && extension && context).then(|| format!("{name}={value}"))
}

/// A `phone-context` value as RFC 3966 §3 writes it: a global number (`+`, then phone digits, one
/// digit at least, `-`, `.`, `(`, `)` as separators), or a domain name (labels of letters,
/// digits and inner hyphens, the last one beginning with a letter, a final dot allowed).
fn context_reads(value: &str) -> bool {
    if let Some(digits) = value.strip_prefix('+') {
        return digits.chars().any(|c| c.is_ascii_digit()) && digits.chars().all(|c| c.is_ascii_digit() || matches!(c, '-' | '.' | '(' | ')'));
    }
    let name = value.strip_suffix('.').unwrap_or(value);
    let label = |l: &str| !l.is_empty() && !l.starts_with('-') && !l.ends_with('-') && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    !name.is_empty() && name.split('.').all(label) && name.rsplit('.').next().is_some_and(|top| top.starts_with(|c: char| c.is_ascii_alphabetic()))
}

/// A line's head (group, name and parameters, no colon) without the parameters named
/// (`names`, upper case; a bare word of 2.1, `QUOTED-PRINTABLE`, by itself), every other part as
/// written, quotes and all.
fn without_params(head: &str, names: &[&str]) -> String {
    let parts = head_parts(head);
    let first = parts.first().copied().unwrap_or_default();
    let kept = parts.iter().skip(1).filter(|p| !names.contains(&p.split_once('=').map_or(**p, |(n, _)| n).trim().to_ascii_uppercase().as_str()));
    std::iter::once(first).chain(kept.copied()).collect::<Vec<_>>().join(";")
}

/// The lines of an address typed over one read from its line (`old`: its seven parts), back into
/// ADR's parts: each line in the part it was shown from when there are as many lines as were
/// shown (`address_lines`: box, extended, street, « code locality », region, country, those
/// that said something), the code and the locality told apart as they were; else, or when the
/// line of the code and the locality no longer reads as one, as an address typed anew
/// (`address_parts`). So a street changed keeps the post-office box, the extended line and the
/// region in their own parts.
fn address_parts_over(old: &[String], text: &str) -> Vec<String> {
    let pick = |i: usize| old.get(i).map(|s| s.trim().to_string()).unwrap_or_default();
    let typed: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    // The places `address_lines` showed, in its order; usize::MAX for the line of the code and the locality.
    const CITY: usize = usize::MAX;
    let city_said = !pick(5).is_empty() || !pick(3).is_empty();
    let shown: Vec<usize> = [0, 1, 2, CITY, 4, 6].into_iter().filter(|&i| if i == CITY { city_said } else { !pick(i).is_empty() }).collect();
    if typed.len() != shown.len() {
        return address_parts(text);
    }
    let mut parts = vec![String::new(); 7];
    for (&at, line) in shown.iter().zip(&typed) {
        if at != CITY {
            parts[at] = (*line).to_string();
            continue;
        }
        let (code, locality) = (pick(5), pick(3));
        let split = match (code.is_empty(), locality.is_empty()) {
            (false, true) => Some((line.to_string(), String::new())),
            (true, false) => Some((String::new(), line.to_string())),
            _ => line
                .strip_prefix(&code)
                .filter(|rest| rest.starts_with(' '))
                .map(|rest| (code.clone(), rest.trim().to_string()))
                .or_else(|| line.strip_suffix(&locality).filter(|rest| rest.ends_with(' ')).map(|rest| (rest.trim().to_string(), locality.clone())))
                .or_else(|| line.split_once(' ').filter(|_| is_code_line(line)).map(|(c, l)| (c.to_string(), l.trim().to_string()))),
        };
        let Some((code, locality)) = split else { return address_parts(text) };
        (parts[5], parts[3]) = (code, locality);
    }
    parts
}

/// A value written as it is (a date, a web address): without line breaks or
/// other control characters, which would start another line of the card.
fn one_line(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).collect()
}

fn known_type(label: &str) -> Option<&'static str> {
    match label.trim().to_lowercase().as_str() {
        "work" => Some("WORK"),
        "home" => Some("HOME"),
        "cell" | "mobile" => Some("CELL"),
        "fax" => Some("FAX"),
        "pager" => Some("PAGER"),
        _ => None,
    }
}

/// "Jane van Exemple" → N: family "van Exemple"? Names do not split by rule:
/// the guess for a card that gives no parts. A title at the start goes to the
/// title part ("Mme Jeanne Martin": `Martin;Jeanne;;Mme;`); then the last word
/// is taken as the family name, the rest as given names.
fn structured_name(name: &str) -> [String; 5] {
    // Only a sure title, never in a name of two people ("Me Work", "M. et Mme Dupont").
    let (prefix, rest) = match crate::titles::split(name) {
        // The person names a person here (the form, a new card): a title that is not unsure is taken.
        Some((title, rest)) if crate::titles::sure(&title, crate::titles::Card::Person) && !crate::titles::household(name) => (title, rest),
        _ => (String::new(), name.trim().to_string()),
    };
    let words: Vec<&str> = rest.split_whitespace().collect();
    match words.split_last() {
        Some((family, given)) if !given.is_empty() => [family.to_string(), given.join(" "), String::new(), prefix, String::new()],
        _ => [rest, String::new(), String::new(), prefix, String::new()],
    }
}

/// Sioul's guess before titles were known (until 18 November 2026): the last
/// word the family name, the rest given names, "Mme" among them.
fn guessed_before(name: &str) -> [String; 5] {
    let words: Vec<&str> = name.split_whitespace().collect();
    match words.split_last() {
        Some((family, given)) if !given.is_empty() => [family.to_string(), given.join(" "), String::new(), String::new(), String::new()],
        _ => [name.to_string(), String::new(), String::new(), String::new(), String::new()],
    }
}

/// What `N` becomes after an edit: None, kept byte for byte. Parts typed in
/// the form are written as typed (additional names kept as the card holds
/// them). A card whose given, family and suffix are none, or Sioul's guess
/// of its former name, follows a new name by the same guess, keeping its
/// title and its additional names (review F19: a card given its title by the
/// title's move followed no rename any more); other parts are kept, whatever
/// the name becomes.
fn wanted_n(card: &[String], edit: &ContactEdit, old_name: &str, new_name: &str) -> Option<[String; 5]> {
    let current = n_parts(card);
    let renamed = old_name.trim() != new_name;
    let five = |p: &[String; 5]| p.clone().map(|part| part.trim().to_string());
    let names = |p: &[String; 5]| [p[0].trim().to_string(), p[1].trim().to_string(), p[4].trim().to_string()];
    // No names of its own: none at all, or Sioul's guess of the name it had (today's or the former one).
    let guessed = |p: &[String; 5]| names(p).iter().all(String::is_empty) || names(p) == names(&structured_name(old_name)) || names(p) == names(&guessed_before(old_name));
    // The guess of the new name, the title and additional names kept.
    let follow = |p: &[String; 5]| {
        let mut guess = structured_name(new_name);
        if guess[3].is_empty() {
            guess[3] = p[3].clone();
        }
        guess[2] = p[2].clone();
        guess
    };
    let typed = edit.parts.as_ref().filter(|p| !p.is_empty());
    match (typed, current) {
        (Some(typed), Some(current)) => {
            let additional = typed.additional.as_deref().map_or_else(|| current[2].clone(), |a| a.trim().to_string());
            let wanted = [typed.family.trim().to_string(), typed.given.trim().to_string(), additional, typed.prefix.trim().to_string(), typed.suffix.trim().to_string()];
            if five(&wanted) != five(&current) {
                Some(wanted)
            } else if renamed && guessed(&current) {
                Some(follow(&current))
            } else {
                None
            }
        }
        (Some(typed), None) => Some([typed.family.trim().to_string(), typed.given.trim().to_string(), typed.additional.as_deref().unwrap_or_default().trim().to_string(), typed.prefix.trim().to_string(), typed.suffix.trim().to_string()]),
        (None, Some(current)) => (renamed && guessed(&current)).then(|| follow(&current)),
        (None, None) => renamed.then(|| structured_name(new_name)),
    }
}

/// "20261003T120000Z", for REV.
pub(crate) fn now_stamp() -> String {
    jiff::Timestamp::now().strftime("%Y%m%dT%H%M%SZ").to_string()
}

/// A new card from the form, in vCard 3.0, with its own UID.
pub fn new_card(edit: &ContactEdit) -> String {
    new_card_with_uid(edit, &vdir::new_name())
}

/// A new card from the form, with the UID given (an import that must find it again).
pub fn new_card_with_uid(edit: &ContactEdit, uid: &str) -> String {
    let start = lines::fold(&["BEGIN:VCARD".to_string(), "VERSION:3.0".to_string(), "PRODID:-//Sioul//Sioul//EN".to_string(), format!("UID:{uid}"), "END:VCARD".to_string()]);
    apply(&start, edit)
}

/// A card as vCard 3.0 (RFC 2426), for servers that take nothing newer
/// (Google): what only 4.0 has goes, `PREF=1` becomes `TYPE=pref`, a photo
/// given as a `data:` address is written inline. A 3.0 card comes back as is.
pub fn as_vcard3(card: &str) -> String {
    let lines = lines::unfold(card);
    if !lines.iter().any(|l| l.eq_ignore_ascii_case("VERSION:4.0")) {
        return card.to_string();
    }
    // `FBURL`, `CALURI` and `CALADRURI` exist in 3.0 too (RFC 2739): kept, their media type aside.
    const ONLY_4: &[&str] = &["KIND", "GENDER", "ANNIVERSARY", "MEMBER", "RELATED", "LANG", "CLIENTPIDMAP", "XML"];
    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        let Some((head, value)) = line.split_once(':') else {
            out.push(line);
            continue;
        };
        let mut params = head.split(';');
        let name = params.next().unwrap_or("");
        let bare = name.rsplit('.').next().unwrap_or(name).to_ascii_uppercase();
        if bare == "VERSION" {
            out.push("VERSION:3.0".to_string());
            continue;
        }
        if ONLY_4.contains(&bare.as_str()) {
            continue;
        }
        let mut kept: Vec<String> = Vec::new();
        for param in params {
            let upper = param.to_ascii_uppercase();
            if upper.starts_with("PREF=") {
                kept.push("TYPE=pref".into());
            } else if !(upper.starts_with("PID=") || upper.starts_with("ALTID=") || upper.starts_with("MEDIATYPE=") || upper.starts_with("VALUE=URI") && value.starts_with("data:")) {
                kept.push(param.to_string());
            }
        }
        // PHOTO:data:image/jpeg;base64,… → PHOTO;ENCODING=b;TYPE=JPEG:…
        if let Some((media, data)) = value.strip_prefix("data:").and_then(|d| d.split_once(";base64,")) {
            let format = media.rsplit('/').next().unwrap_or("jpeg").to_ascii_uppercase();
            kept.push("ENCODING=b".into());
            kept.push(format!("TYPE={format}"));
            out.push(format!("{name};{}:{data}", kept.join(";")));
            continue;
        }
        let head = std::iter::once(name.to_string()).chain(kept).collect::<Vec<_>>().join(";");
        out.push(format!("{head}:{value}"));
    }
    lines::fold(&out)
}

/// Every contact of every address book, by name.
/// One pass (`files::Pass`): each address book's folder asked of the disk
/// once, not three times for each card (perf, 16 December 2026: five jobs
/// each read every card at each minute, some 500 `stat`s each).
pub fn all() -> Vec<Contact> {
    let pass = crate::files::Pass::new();
    let mut contacts: Vec<Contact> = vdir::collections_in(Kind::Contacts, &pass)
        .iter()
        .flat_map(|book| book.items_in(&pass).into_iter().filter_map(|path| read_in(&path, book, &pass)).collect::<Vec<_>>())
        .collect();
    sort_by_name(&mut contacts);
    contacts
}

/// Contacts in the one order `all` gives, by name, accents and case aside;
/// those named alike as their address books and files come.
pub fn sort_by_name(contacts: &mut [Contact]) {
    contacts.sort_by_key(|c| sort_key(&c.name));
}

/// Names sort without their accents and case: "Émile" next to "Emma".
fn sort_key(name: &str) -> String {
    folded(name)
}

fn folded(text: &str) -> String {
    crate::text::fold(text).into_iter().collect::<String>().to_lowercase()
}

/// Contacts whose name, organisation, addresses or numbers hold the query.
pub fn search<'a>(contacts: &'a [Contact], query: &str) -> Vec<&'a Contact> {
    let query = folded(query.trim());
    if query.is_empty() {
        return contacts.iter().collect();
    }
    contacts
        .iter()
        .filter(|c| {
            std::iter::once(&c.name)
                .chain(std::iter::once(&c.org))
                .chain(c.emails.iter().map(|e| &e.value))
                .chain(c.phones.iter().map(|p| &p.value))
                .any(|field| folded(field).contains(&query))
        })
        .collect()
}

/// The categories the cards have, to filter by: the most used first, then by
/// name; each name once (`category_key`), as first written.
pub fn categories_in_use(contacts: &[Contact]) -> Vec<String> {
    let mut used: Vec<(usize, String, String)> = Vec::new();
    for name in contacts.iter().flat_map(|c| c.categories.iter()) {
        let key = category_key(name);
        match used.iter_mut().find(|(_, k, _)| *k == key) {
            Some((count, _, _)) => *count += 1,
            None => used.push((1, key, name.clone())),
        }
    }
    used.sort_by(|(a, x, _), (b, y, _)| b.cmp(a).then_with(|| x.cmp(y)));
    used.into_iter().map(|(_, _, name)| name).collect()
}

/// Whether a contact has this category, case and accents aside.
pub fn in_category(contact: &Contact, category: &str) -> bool {
    let wanted = category_key(category);
    contact.categories.iter().any(|c| category_key(c) == wanted)
}

/// The contact with this e-mail address.
pub fn by_address<'a>(contacts: &'a [Contact], address: &str) -> Option<&'a Contact> {
    contacts.iter().find(|c| c.emails.iter().any(|e| e.value.eq_ignore_ascii_case(address.trim())))
}

/// The contacts with this number, by its key (`porch::number_key`), however each card writes it.
pub fn by_number<'a>(contacts: &'a [Contact], number: &str, region: Option<&crate::phones::Region>) -> Vec<&'a Contact> {
    let Some(wanted) = crate::porch::number_key(number, region).filter(|k| !k.ends_with('*')) else { return Vec::new() };
    contacts.iter().filter(|c| c.phones.iter().any(|p| crate::porch::number_key(&p.value, region).as_ref() == Some(&wanted))).collect()
}

/// The contacts whose name, or organisation on a card without a name of its own or an
/// organisation's, is this one, case, accents and spaces aside.
pub fn named<'a>(contacts: &'a [Contact], name: &str) -> Vec<&'a Contact> {
    let key = |text: &str| folded(text).split_whitespace().collect::<Vec<_>>().join(" ");
    let wanted = key(name);
    if wanted.is_empty() {
        return Vec::new();
    }
    contacts.iter().filter(|c| key(&c.name) == wanted || ((c.name.trim().is_empty() || c.card == "org") && key(&c.org) == wanted)).collect()
}

/// The characters a URI holds as they are in the address Sioul writes for a
/// card (`uid_uri`): RFC 3986's unreserved ones, and those a URN's name may
/// hold that end no parameter of a line (no comma, no semicolon, no quote).
fn uri_safe(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"-._~!$&'()*+=:@/".contains(&byte)
}

/// Whether `text` begins with `prefix`, case aside.
fn starts_ci(text: &str, prefix: &str) -> bool {
    text.get(..prefix.len()).is_some_and(|start| start.eq_ignore_ascii_case(prefix))
}

/// The address a calendar program can follow to a card, by its UID, as an
/// event's `CONTACT;ALTREP` holds it (RFC 5545 §3.8.4.2): `urn:uuid:` and the
/// UID (RFC 9562's URN), or the UID as it is when it is a URN already (vCard
/// 4.0 writes `UID:urn:uuid:…`). A character a URI cannot hold is
/// percent-encoded (RFC 3986 §2.1), so that every reader takes the whole of
/// it: a phone's ical4j parses the parameter as a URI. A card the door of an
/// extension made has a UID of its own form, not a UUID
/// (`extensions::person_mark`): it is written under `urn:uuid:` all the same,
/// which Sioul reads back, and which other programs keep as an opaque address.
pub fn uid_uri(uid: &str) -> String {
    let uid = uid.trim();
    let mut encoded = String::with_capacity(uid.len());
    for byte in uid.bytes() {
        if uri_safe(byte) {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    if starts_ci(uid, "urn:") { encoded } else { format!("urn:uuid:{encoded}") }
}

/// `%XX` sequences decoded (a malformed one kept as written).
pub(crate) fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%'
            && let Some(byte) = text.get(at + 1..at + 3).and_then(|hex| u8::from_str_radix(hex, 16).ok())
        {
            out.push(byte);
            at += 3;
            continue;
        }
        out.push(bytes[at]);
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A card's UID as an address names it: without `urn:uuid:`, in lower case
/// (a UUID's letters are the same whatever their case, RFC 9562 §4). Every
/// UID is lowered, not only a UUID: two cards whose UIDs differ by case alone
/// are one key, the first found winning (`ByUid::of`).
pub(crate) fn uid_key(uid: &str) -> String {
    let uid = uid.trim();
    let bare = if starts_ci(uid, "urn:uuid:") { &uid["urn:uuid:".len()..] } else { uid };
    bare.to_lowercase()
}

/// The UID key an address names (`uid_uri`'s, or any `urn:` address another
/// program wrote): none for an address that is no URN.
pub(crate) fn uri_key(uri: &str) -> Option<String> {
    let uri = uri.trim();
    starts_ci(uri, "urn:").then(|| uid_key(&percent_decoded(uri)))
}

/// The cards of `contacts` by the UID an address names (`uid_uri`): what
/// reads an event's or a task's `CONTACT;ALTREP="urn:uuid:…"` as a tie to a
/// card, whoever wrote it. Made once for many addresses.
#[derive(Debug, Default)]
pub struct ByUid(std::collections::HashMap<String, usize>);

impl ByUid {
    pub fn of(contacts: &[Contact]) -> ByUid {
        let mut map = std::collections::HashMap::with_capacity(contacts.len());
        for (at, contact) in contacts.iter().enumerate().filter(|(_, c)| !c.uid.trim().is_empty()) {
            map.entry(uid_key(&contact.uid)).or_insert(at);
        }
        ByUid(map)
    }

    /// The card an address names, by its place in the contacts given: none
    /// when the address is no URN or no card has that UID here.
    pub fn find(&self, uri: &str) -> Option<usize> {
        self.0.get(&uri_key(uri)?).copied()
    }
}

/// The UID of the card an address names among `contacts` (`ByUid`, for one address).
pub fn uid_named<'a>(contacts: &'a [Contact], uri: &str) -> Option<&'a str> {
    let key = uri_key(uri)?;
    contacts.iter().find(|c| !c.uid.trim().is_empty() && uid_key(&c.uid) == key).map(|c| c.uid.as_str())
}

/// Sioul's own address of a card (`links::contact_uri`): how agents, the
/// window and the ties name a card, and how a task's `CONTACT;ALTREP` named
/// it until 26 November 2026.
const OWN_ADDRESS: &str = "sioul:contact/";

/// The UID inside Sioul's own address of a card, decoded; none for another address.
fn own_uid(uri: &str) -> Option<String> {
    let id = uri.trim().strip_prefix(OWN_ADDRESS)?;
    Some(crate::notes::decode(id.split('#').next().unwrap_or(id)).trim().to_string()).filter(|uid| !uid.is_empty())
}

/// The address a task's `CONTACT;ALTREP` holds for `uri` (decided 26
/// November 2026, for other calendar programs): a card named by Sioul's own
/// address (`sioul:contact/<UID>`, as the window, the agents and the
/// call-back rules give it) as `urn:uuid:<UID>`, with the encoding an
/// extension's door writes (`uid_uri`): the standard form, an RFC 9562 URN,
/// which other programs keep and send back (a UID that is no UUID, as
/// Sioul's own, as an opaque address); any other address as it is.
pub fn altrep_of(uri: &str) -> String {
    own_uid(uri).map_or_else(|| uri.trim().to_string(), |uid| uid_uri(&uid))
}

/// The key of the card an address names, whichever form it has: a URN
/// (`urn:uuid:<UID>`, what Sioul writes in a task's or an event's `CONTACT`
/// since 26 November 2026, `uid_uri`, or any `urn:` another program wrote),
/// or Sioul's own `sioul:contact/<UID>` (what tasks written before hold, and
/// how agents name a card). None for any other address. Every reader of a
/// task's contact asks here or below, so that both forms name one card.
pub fn card_key(uri: &str) -> Option<String> {
    let key = match own_uid(uri) {
        Some(uid) => uid_key(&uid),
        None => uri_key(uri)?,
    };
    (!key.is_empty()).then_some(key)
}

/// Whether `uri` names the card whose UID is `uid`, in either form (`card_key`).
pub fn names_card(uri: &str, uid: &str) -> bool {
    let key = uid_key(uid);
    !key.is_empty() && card_key(uri).is_some_and(|named| named == key)
}

/// Whether two addresses are one card's, each in either form (`card_key`).
pub fn same_card(a: &str, b: &str) -> bool {
    card_key(a).is_some_and(|key| card_key(b).is_some_and(|other| other == key))
}

/// The card an address names among `contacts`, in either form (`card_key`):
/// for Sioul's own address, the card of exactly that UID first.
pub fn card_named<'a>(contacts: &'a [Contact], uri: &str) -> Option<&'a Contact> {
    let key = card_key(uri)?;
    own_uid(uri)
        .and_then(|uid| contacts.iter().find(|c| c.uid.trim() == uid))
        .or_else(|| contacts.iter().find(|c| !c.uid.trim().is_empty() && uid_key(&c.uid) == key))
}

/// Sioul's own address (`links::contact_uri`) of the card an address names,
/// in either form: by the card's own UID when a card here has it; else by
/// the UID the address gives, `sioul:contact/<UID>` as it is and
/// `urn:uuid:<UID>` without its prefix (a card not on this device, or gone).
/// None for an address that names no card.
pub fn card_address(contacts: &[Contact], uri: &str) -> Option<String> {
    if let Some(card) = card_named(contacts, uri) {
        return Some(crate::links::contact_uri(card.uid.trim()));
    }
    if let Some(uid) = own_uid(uri) {
        return Some(crate::links::contact_uri(&uid));
    }
    let uri = uri.trim();
    let rest = percent_decoded(uri.get("urn:uuid:".len()..).filter(|_| starts_ci(uri, "urn:uuid:"))?);
    (!rest.trim().is_empty()).then(|| crate::links::contact_uri(rest.trim()))
}

/// Addresses to complete what is typed in a To field: "Jane <jane@example.org>".
pub fn completions(contacts: &[Contact], typed: &str, limit: usize) -> Vec<String> {
    let typed = folded(typed.trim());
    if typed.chars().count() < 2 {
        return Vec::new();
    }
    contacts
        .iter()
        .flat_map(|c| c.emails.iter().map(move |e| (c, e)))
        .filter(|(c, e)| folded(&c.name).split_whitespace().any(|w| w.starts_with(&typed)) || folded(&e.value).starts_with(&typed) || folded(&c.name).starts_with(&typed))
        .take(limit)
        .map(|(c, e)| if c.name.is_empty() || c.name == e.value { e.value.clone() } else { format!("{} <{}>", c.name, e.value) })
        .collect()
}

/// Where a new contact goes: the address book chosen in Contacts ⚙
/// (`contacts.book`) while it can be written, else the first that can.
pub fn default_book() -> Option<Collection> {
    let chosen = crate::config::Config::load(&crate::config::default_path()).ok().and_then(|c| c.contacts.book).filter(|b| !b.trim().is_empty());
    let books = writable_books();
    chosen.and_then(|place| books.iter().find(|b| format!("{}/{}", b.account, b.id) == place).cloned()).or_else(|| books.into_iter().next())
}

/// The address books a contact can go into, in the order Contacts ⚙ lists
/// them: those that can be written; never a book its server refused to make
/// (review V9), whose cards would stay on this device alone.
pub fn writable_books() -> Vec<Collection> {
    vdir::collections(Kind::Contacts).into_iter().filter(|b| !b.read_only && !vdir::State::load(&b.state_path()).refused).collect()
}

/// The address book Sioul chooses first for a new card, by place
/// ("account/id"), among `writable` (in their order): the one chosen in
/// Contacts ⚙ (`chosen`, "New contacts go into"), while it can be written;
/// else the one the list is
/// filtered on when it shows one book alone (`shown`, the filter's books
/// that exist) and it can be written; else the book of the last card made on
/// this device (`last`), while it can be written; else the first. None when
/// no book can be written. What it chooses counts until the person chooses
/// another in the form, asked nothing more.
pub fn book_for_new(writable: &[String], shown: &[String], last: &str, chosen: &str) -> Option<String> {
    let takes = |place: &str| writable.iter().any(|w| w == place);
    // The book chosen in Contacts ⚙ (`contacts.book`, 28 November 2026), while it can be written.
    if !chosen.is_empty() && takes(chosen) {
        return Some(chosen.to_string());
    }
    if let [one] = shown
        && takes(one)
    {
        return Some(one.clone());
    }
    if !last.is_empty() && takes(last) {
        return Some(last.to_string());
    }
    writable.first().cloned()
}

/// Why a new card cannot go into the book chosen for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BookRefused {
    /// No address book has that place any more (removed, its account gone).
    Gone,
    /// It is there, but takes no new card (read only, or its server refused
    /// to make it): its name, to say it.
    Closed(Collection),
}

/// The address book with this place ("account/id"), for a new card: refused
/// when it is gone or cannot take one.
pub fn book_to_write(place: &str) -> Result<Collection, BookRefused> {
    let book = vdir::collections(Kind::Contacts).into_iter().find(|b| format!("{}/{}", b.account, b.id) == place).ok_or(BookRefused::Gone)?;
    if book.read_only || vdir::State::load(&book.state_path()).refused {
        return Err(BookRefused::Closed(book));
    }
    Ok(book)
}

/// The file a new contact gets in an address book.
pub fn new_path(book: &Collection) -> PathBuf {
    book.dir.join(format!("{}.vcf", vdir::new_name()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An office's hours written through the contacts' writer: in the place of
    /// their lines, every other line as it was; nothing when they say the same.
    #[test]
    fn opening_hours_on_a_card() {
        let card = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:hall\r\nFN:Example town hall\r\nTEL:01 23 45 67 89\r\nX-OTHER-APP:kept\r\nEND:VCARD\r\n";
        let hours = crate::opening::CardHours { open: Some(crate::opening::Hours { value: "Mo-Fr 09:00-12:00; PH off".into(), source: "typed".into(), checked: "2026-11-20".into(), ..Default::default() }), phone: None, note: "Closed in August".into(), ..Default::default() };
        let written = with_hours(card, &hours).unwrap();
        let lines = lines::unfold(&written);
        assert!(lines.contains(&"X-OTHER-APP:kept".to_string()) && lines.contains(&"TEL:01 23 45 67 89".to_string()));
        assert!(lines.contains(&"X-SIOUL-OPENING-HOURS;X-SIOUL-SOURCE=typed;X-SIOUL-CHECKED=2026-11-20:Mo-Fr 09:00-12:00\\; PH off".to_string()), "{lines:?}");
        assert_eq!(crate::opening::CardHours::of(&lines), hours);
        assert_eq!(with_hours(&written, &hours), None, "the same hours: nothing written");
        // Changed: in the place of the first, the note taken off with nothing else.
        let changed = crate::opening::CardHours { note: String::new(), ..hours.clone() };
        let again = lines::unfold(&with_hours(&written, &crate::opening::CardHours { open: Some(crate::opening::Hours { value: "Sa 09:00-12:00; PH off".into(), ..Default::default() }), ..changed }).unwrap());
        let at = |l: &[String], name: &str| l.iter().position(|x| lines::name(x) == name);
        assert_eq!(at(&again, crate::opening::OPEN), at(&lines, crate::opening::OPEN), "where it was");
        assert!(at(&again, crate::opening::NOTE).is_none() && again.contains(&"X-OTHER-APP:kept".to_string()));
        // An older Sioul's form saved over it keeps the lines (`apply` changes only its fields).
        let older = apply(&written, &ContactEdit { name: "Example town hall".into(), phones: vec![Labeled { label: String::new(), value: "01 23 45 67 89".into() }], notes: "A note".into(), ..ContactEdit::default() });
        assert_eq!(crate::opening::CardHours::of(&lines::unfold(&older)), hours);
        // A number a lookup found, added when asked; never twice.
        let added = with_value(card, "TEL", "+33 1 98 76 54 32").unwrap();
        assert!(lines::unfold(&added).contains(&"TEL:+33 1 98 76 54 32".to_string()));
        assert_eq!(with_value(card, "TEL", "01 23 45 67 89"), None);
    }

    /// The card's writer for hours at its edges (review 11): a line folded
    /// over 75 octets read and replaced where it was; a grouped line
    /// (`item1.`) of another program kept; two lines of hours, one written
    /// back, the second's text in the free line; a source parameter that
    /// would break the line written as a parameter, read back the same; an
    /// address a lookup found, added in its parts.
    #[test]
    fn hours_on_a_card_at_the_edges() {
        let long = format!("Mo-Fr 09:00-12:00,14:00-17:00; Sa 09:00-12:00; {}", "\"by appointment on the first Thursday of the month\" ".repeat(2));
        let card = lines::fold(&["BEGIN:VCARD".to_string(), "VERSION:3.0".into(), "FN:Example office".into(), "item1.TEL:01 23 45 67 89".into(), "item1.X-ABLabel:Counter".into(), format!("X-SIOUL-OPENING-HOURS:{}", lines::escape(&long)), "X-SIOUL-OPENING-HOURS:Su 10:00-11:00".into(), "END:VCARD".into()]);
        assert!(card.contains("\r\n "), "folded");
        let read = crate::opening::CardHours::of(&lines::unfold(&card));
        assert_eq!(read.open.as_ref().unwrap().value, long.trim());
        assert_eq!(read.extra, vec!["Su 10:00-11:00"]);
        let hostile = crate::opening::CardHours { open: Some(crate::opening::Hours { value: "Mo 09:00-10:00".into(), source: "evil\";X-OTHER=1:Mo".into(), ..Default::default() }), ..read.clone().folded() };
        let written = with_hours(&card, &hostile).unwrap();
        let after = lines::unfold(&written);
        assert!(after.contains(&"item1.TEL:01 23 45 67 89".to_string()) && after.contains(&"item1.X-ABLabel:Counter".to_string()), "{after:?}");
        assert_eq!(after.iter().filter(|l| lines::name(l) == crate::opening::OPEN).count(), 1, "one line of hours");
        assert_eq!(after.iter().position(|l| lines::name(l) == crate::opening::OPEN), Some(5), "where the first was");
        let back = crate::opening::CardHours::of(&after);
        assert_eq!(back.open.as_ref().unwrap().source, "evil\";X-OTHER=1:Mo", "the parameter read back as written");
        assert_eq!(back.open.as_ref().unwrap().value, "Mo 09:00-10:00");
        assert_eq!(back.note, "Su 10:00-11:00");
        // An address a lookup found: added in its parts, as the form writes one.
        let with_address = with_value(&written, "ADR", "1 Place de l'Exemple\n99999 Exempleville").unwrap();
        let adr = lines::unfold(&with_address).into_iter().find(|l| lines::name(l) == "ADR").unwrap();
        assert!(adr.contains("1 Place de l'Exemple") && adr.contains("99999") && adr.contains("Exempleville"), "{adr}");
        assert_eq!(with_value(&with_address, "ADR", "1 Place de l'Exemple\n99999 Exempleville"), None, "never twice");
    }

    /// "This is an office, a shop or a practice": a card marked as an
    /// organisation's as its version lets other programs read it, every other
    /// line kept, read back as one; a person's card read from its text is
    /// neither, and nothing can be looked up for it (review of 20 November 2026, 1).
    #[test]
    fn a_card_said_to_be_an_office_s() {
        let book = book();
        let read = |text: &str| contact(&lines::unfold(text), Path::new("/books/x.vcf"), &book);
        let person = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:jeanne\r\nFN:Jeanne Exemple\r\nN:Exemple;Jeanne;;;\r\nTEL:01 23 45 67 89\r\nADR:;;1 rue de l'Exemple;Exempleville;;99999;\r\nX-OTHER-APP:kept\r\nEND:VCARD\r\n";
        let jeanne = read(person);
        assert_eq!(jeanne.card, "", "its name line is Sioul's guess: the card says neither");
        assert_eq!(crate::hourslookup::Asked::of(&jeanne, true), None, "nothing can be asked for it");
        // vCard 3.0, its organisation empty: its name written there, every other line kept.
        let office = as_office(person).unwrap();
        let lines = lines::unfold(&office);
        assert!(lines.contains(&"ORG:Jeanne Exemple".to_string()) && lines.contains(&"X-OTHER-APP:kept".to_string()) && lines.contains(&"N:Exemple;Jeanne;;;".to_string()), "{lines:?}");
        assert_eq!(read(&office).card, "org");
        assert!(crate::hourslookup::Asked::of(&read(&office), true).is_some());
        assert_eq!(as_office(&office), None, "said already");
        // Its organisation another name: Apple's mark, the organisation kept.
        let at_work = person.replace("X-OTHER-APP:kept", "ORG:Exemple SARL");
        let marked = as_office(&at_work).unwrap();
        assert!(marked.contains("X-ABShowAs:COMPANY\r\n") && marked.contains("ORG:Exemple SARL\r\n"), "{marked}");
        assert_eq!(read(&marked).card, "org");
        // vCard 4.0: KIND, in the place of the one there.
        let four = "BEGIN:VCARD\r\nVERSION:4.0\r\nKIND:individual\r\nFN:Cabinet Exemple\r\nN:Exemple;Cabinet;;;\r\nEND:VCARD\r\n";
        let written = as_office(four).unwrap();
        assert!(written.starts_with("BEGIN:VCARD\r\nVERSION:4.0\r\nKIND:org\r\nFN:Cabinet Exemple\r\n"), "{written}");
        assert_eq!(read(&written).card, "org");
        // A card with hours typed on it is the person's word that it is an office's: asked.
        let typed = with_hours(person, &crate::opening::CardHours { note: "By appointment".into(), ..Default::default() }).unwrap();
        assert!(crate::hourslookup::Asked::of(&read(&typed), true).is_some());
    }

    #[test]
    fn a_photo_to_show() {
        let card = |photo: &str| lines::unfold(&format!("BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Jane\r\n{photo}\r\nEND:VCARD\r\n"));
        let folder = std::env::temp_dir().join(format!("sioul-photos-{}", std::process::id()));
        let photo_of = |card: &[String]| photo_in(card, &folder).0;
        let three = photo_of(&card("PHOTO;ENCODING=b;TYPE=PNG:aGVsbG8="));
        let four = photo_of(&card("PHOTO:data:image/png;base64,aGVsbG8="));
        assert!(three.starts_with("file:///") && three.ends_with(".png"), "{three}");
        // The same picture, one file.
        assert_eq!(three, four);
        let written = folder.join(format!("{}.png", vdir::content_hash(b"hello")));
        assert_eq!((three.clone(), std::fs::read(&written).unwrap()), (crate::notes::file_url(&written), b"hello".to_vec()));
        // On the web: never loaded here; its address for "Load the photo", then its copy once kept
        // (decided 3 November 2026).
        let web = card("PHOTO;VALUE=uri:https://example.org/jane.jpg");
        assert_eq!(photo_in(&web, &folder), (String::new(), "https://example.org/jane.jpg".to_string()));
        let kept = web_photo_path(&folder, "https://example.org/jane.jpg", "jpeg");
        std::fs::write(&kept, b"jpeg").unwrap();
        assert_eq!(photo_in(&web, &folder), (crate::notes::file_url(&kept), String::new()));
        assert_eq!(web_photo_file(&folder, "https://example.org/other.jpg"), None, "another address: another copy");
        assert_eq!(photo_in(&card("PHOTO;VALUE=uri:http://example.org/jane.jpg"), &folder), (String::new(), String::new()));
        assert_eq!(photo_of(&card("NOTE:none")), "");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_card_for_google() {
        let card = "BEGIN:VCARD\r\nVERSION:4.0\r\nKIND:individual\r\nFN:Jane\r\nEMAIL;PREF=1;TYPE=work:jane@example.org\r\nGENDER:F\r\nPHOTO:data:image/png;base64,iVBORw0K\r\nEND:VCARD\r\n";
        let three = as_vcard3(card);
        assert_eq!(three, "BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Jane\r\nEMAIL;TYPE=pref;TYPE=work:jane@example.org\r\nPHOTO;ENCODING=b;TYPE=PNG:iVBORw0K\r\nEND:VCARD\r\n");
        assert_eq!(as_vcard3(&three), three);
    }

    /// RFC 2739 defines `FBURL`, `CALURI` and `CALADRURI` for vCard 3.0 too:
    /// a card sent to a server that takes 3.0 alone keeps them, without the
    /// 4.0 media type (shared availability, design §3.1).
    #[test]
    fn a_card_for_google_keeps_its_calendar_lines() {
        let card = "BEGIN:VCARD\r\nVERSION:4.0\r\nFN:Sam\r\nFBURL;MEDIATYPE=text/calendar:https://cloud.example.org/busy.ifb\r\nCALURI;MEDIATYPE=text/calendar:https://cloud.example.org/cal/\r\nCALADRURI:mailto:sam@example.org\r\nEND:VCARD\r\n";
        let three = as_vcard3(card);
        assert_eq!(three, "BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Sam\r\nFBURL:https://cloud.example.org/busy.ifb\r\nCALURI:https://cloud.example.org/cal/\r\nCALADRURI:mailto:sam@example.org\r\nEND:VCARD\r\n");
    }

    /// A card's calendar lines read, written in each version's form, removed,
    /// and every other line kept byte for byte (design §3.3).
    #[test]
    fn a_card_s_calendar_lines_round_trip_in_both_versions() {
        let four = "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:s4\r\nFN:Sam\r\nX-OTHER:keep me\r\nEND:VCARD\r\n";
        let three = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:s3\r\nFN:Sam\r\nX-OTHER:keep me\r\nEND:VCARD\r\n";
        let card = |text: &str| contact(&lines::unfold(text), Path::new("/tmp/s.vcf"), &book());
        let with = with_calendar_line(four, CalendarLine::Busy, "https://cloud.example.org/busy", true).unwrap();
        assert!(lines::unfold(&with).contains(&"FBURL;MEDIATYPE=text/calendar:https://cloud.example.org/busy".to_string()), "{with}");
        assert!(with.contains("X-OTHER:keep me") && with.contains("REV:"));
        assert_eq!(card(&with).busy_urls, vec!["https://cloud.example.org/busy".to_string()]);
        // The same address, written otherwise: nothing to add.
        assert_eq!(with_calendar_line(&with, CalendarLine::Busy, "https://CLOUD.example.org/busy/", true), None);
        let both = with_calendar_line(&with, CalendarLine::Calendar, "webcal://cloud.example.org/cal", true).unwrap();
        assert_eq!(card(&both).calendar_urls, vec!["webcal://cloud.example.org/cal".to_string()]);
        let gone = with_calendar_line(&both, CalendarLine::Busy, "https://cloud.example.org/busy", false).unwrap();
        assert!(card(&gone).busy_urls.is_empty() && card(&gone).calendar_urls.len() == 1);
        assert_eq!(with_calendar_line(&gone, CalendarLine::Busy, "https://cloud.example.org/busy", false), None);
        let older = with_calendar_line(three, CalendarLine::Calendar, "https://cloud.example.org/cal", true).unwrap();
        assert!(lines::unfold(&older).contains(&"CALURI:https://cloud.example.org/cal".to_string()), "{older}");
        // The form, which knows nothing of them, keeps them as they are.
        let edit = edit_of(&card(&both));
        assert_eq!(apply(&both, &edit), both);
        // Given whole, through `fields`: kept, taken out.
        let taken = apply(&both, &ContactEdit { calendar_urls: Some(vec![]), ..edit_of(&card(&both)) });
        assert!(card(&taken).calendar_urls.is_empty() && card(&taken).busy_urls.len() == 1);
    }

    #[test]
    fn calendar_addresses_compare_once_normalised() {
        assert_eq!(address_domain("https://user@Cloud.Example.org/remote.php/dav?x=1"), "cloud.example.org");
        assert!(calendar_address_reads("webcal://cloud.example.org/cal") && !calendar_address_reads("cloud.example.org") && !calendar_address_reads("https://a b/") && !calendar_address_reads("mailto:x@example.org"));
        assert_eq!(address_key("webcal://Cloud.Example.org/cal/"), address_key("https://cloud.example.org/cal"));
        assert_ne!(address_key("https://cloud.example.org/Cal"), address_key("https://cloud.example.org/cal"));
        assert_eq!(address_key("  "), "");
    }

    const CARD: &str = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:jane-1\r\nFN:Jane Exemple\r\nN:Exemple;Jane;;;\r\n\
        EMAIL;TYPE=INTERNET,WORK:jane@example.org\r\nEMAIL;TYPE=HOME:jane@example.net\r\nTEL;TYPE=CELL:+33 6 00 00 00 00\r\n\
        ORG:Exemple SARL\r\nADR;TYPE=WORK:;;1 rue de l'Exemple;Lyon;;69000;France\r\nBDAY:1984-05-12\r\n\
        X-OTHER-APP:keep me\r\nPHOTO;ENCODING=b;TYPE=JPEG:AAAA\r\nNOTE:Met at the market\r\nEND:VCARD\r\n";

    fn book() -> Collection {
        Collection { kind: Kind::Contacts, account: "a".into(), id: "contacts".into(), dir: PathBuf::from("/tmp"), name: "Contacts".into(), color: None, read_only: false, components: vec![] }
    }

    #[test]
    fn reads_the_fields_people_use() {
        let c = contact(&lines::unfold(CARD), Path::new("/tmp/jane.vcf"), &book());
        assert_eq!(c.name, "Jane Exemple");
        assert_eq!(c.emails, vec![Labeled { label: "work".into(), value: "jane@example.org".into() }, Labeled { label: "home".into(), value: "jane@example.net".into() }]);
        assert_eq!(c.phones[0].label, "cell");
        assert_eq!(c.org, "Exemple SARL");
        assert_eq!(c.addresses[0].value, "1 rue de l'Exemple\n69000 Lyon\nFrance");
        assert_eq!(c.birthday, "1984-05-12");
        assert_eq!(c.notes, "Met at the market");
    }

    #[test]
    fn editing_keeps_what_sioul_does_not_show() {
        let edit = ContactEdit {
            name: "Jane Martin".into(),
            emails: vec![Labeled { label: "work".into(), value: "jane@example.org".into() }],
            phones: vec![],
            addresses: vec![Labeled { label: "home".into(), value: "2 place du Square\n69000 Lyon\nFrance".into() }],
            ..ContactEdit::default()
        };
        let text = apply(CARD, &edit);
        assert!(text.contains("X-OTHER-APP:keep me") && text.contains("PHOTO;ENCODING=b;TYPE=JPEG:AAAA"), "{text}");
        assert!(text.contains("FN:Jane Martin") && text.contains("N:Martin;Jane;;;"), "{text}");
        assert!(!text.contains("jane@example.net") && !text.contains("TEL"), "{text}");
        let again = contact(&lines::unfold(&text), Path::new("/tmp/jane.vcf"), &book());
        assert_eq!(again.addresses[0].value, "2 place du Square\n69000 Lyon\nFrance");
        assert_eq!(again.addresses[0].label, "home");
        assert!(text.starts_with("BEGIN:VCARD\r\nVERSION:3.0"), "{text}");
    }

    /// The shapes found in real address books: PREF, VOICE, lower-case types, Apple's
    /// groups and "no year" birthdays, compact dates, every part of an address.
    const MIXED: &str = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:mixed-1\r\nFN:Lou Exemple\r\nN:Exemple;Lou;;;\r\n\
        EMAIL;TYPE=PREF;PREF=1:lou@example.org\r\nEMAIL;TYPE=home:lou@example.net\r\nitem1.EMAIL:lou@example.com\r\n\
        item1.X-ABLabel:club\r\nTEL;TYPE=VOICE,PREF:+33 4 00 00 00 00\r\nTEL;TYPE=cell:+33 6 00 00 00 00\r\n\
        ADR;TYPE=HOME:BP 12;Bât. B;1 rue de l\\'Exemple;Lyon;Rhône;69000;France\r\n\
        BDAY;X-APPLE-OMIT-YEAR=1604:1604-05-12\r\nNOTE:Lunch\\, then the market\r\nEND:VCARD\r\n";

    #[test]
    fn french_addresses_split_where_they_should() {
        assert_eq!(address_parts("12 rue de l'Exemple\nCS 90000\n69000 Lyon Cedex 03"), vec!["", "", "12 rue de l'Exemple, CS 90000", "Lyon Cedex 03", "", "69000", ""]);
        assert_eq!(address_parts("5 place de l'Exemple\n69001 Lyon\nFrance")[6], "France");
        assert_eq!(tidy_address("12 rue de l'Exemple\nCS 90000\n69000 Lyon Cedex 03"), "12 rue de l'Exemple, CS 90000\n69000 Lyon Cedex 03");
    }

    #[test]
    fn an_unchanged_card_comes_back_as_it_was() {
        let c = contact(&lines::unfold(MIXED), Path::new("/tmp/m.vcf"), &book());
        assert_eq!(c.birthday, "--05-12");
        // Apple's grouped label is the line's own (review 57 R57-4).
        assert_eq!(c.emails.iter().map(|e| e.label.as_str()).collect::<Vec<_>>(), ["", "home", "club"]);
        assert_eq!(c.addresses[0].value, "BP 12\nBât. B\n1 rue de l'Exemple\n69000 Lyon\nRhône\nFrance");
        assert_eq!(c.notes, "Lunch, then the market");
        let same = ContactEdit {
            name: c.name.clone(),
            emails: c.emails.clone(),
            phones: c.phones.clone(),
            org: c.org.clone(),
            title: c.title.clone(),
            addresses: c.addresses.clone(),
            birthday: c.birthday.clone(),
            notes: c.notes.clone(),
            urls: c.urls.clone(),
            categories: Some(c.categories.clone()),
            parts: Some(NameParts { prefix: c.prefix.clone(), given: c.given.clone(), family: c.family.clone(), suffix: c.suffix.clone(), additional: None }),
            book: None,
            geo: None,
            busy_urls: None,
            calendar_urls: None,
        };
        assert_eq!(apply(MIXED, &same), MIXED);
        let compact = "BEGIN:VCARD\r\nVERSION:3.0\r\nFN:A\r\nBDAY;VALUE=DATE:19840512\r\nEND:VCARD\r\n";
        assert_eq!(contact(&lines::unfold(compact), Path::new("/tmp/c.vcf"), &book()).birthday, "1984-05-12");
    }

    #[test]
    fn broken_cards_and_values_written_as_they_are() {
        // A line without its colon, ending in an accent: read, not a crash.
        let broken = "BEGIN:VCARD\r\nVERSION:3.0\r\nFN:A\r\nNOTE;café\r\nTEL;CELL;é\r\nEND:VCARD\r\n";
        assert_eq!(contact(&lines::unfold(broken), Path::new("/tmp/b.vcf"), &book()).name, "A");
        // A line break in a web address or a birthday stays out of the card.
        let edit = ContactEdit { name: "A".into(), urls: vec!["https://example.org/\r\nEMAIL:x@example.org".into()], birthday: "1984-05-12\nNOTE:x".into(), ..ContactEdit::default() };
        let text = new_card(&edit);
        assert!(!text.contains("\nEMAIL") && !text.contains("\nNOTE") && text.contains("URL:https://example.org/EMAIL:x@example.org"), "{text}");
    }

    #[test]
    fn a_change_touches_only_its_line() {
        let c = contact(&lines::unfold(MIXED), Path::new("/tmp/m.vcf"), &book());
        let mut edit = ContactEdit { name: c.name.clone(), emails: c.emails.clone(), phones: c.phones.clone(), addresses: c.addresses.clone(), birthday: c.birthday.clone(), notes: c.notes.clone(), ..ContactEdit::default() };
        // The club address goes, the mobile becomes "work", a number comes.
        edit.emails.retain(|e| e.value != "lou@example.com");
        edit.phones[1].label = "work".into();
        edit.phones.push(Labeled { label: "home".into(), value: "+33 4 00 00 00 11".into() });
        let text = apply(MIXED, &edit);
        assert!(text.contains("EMAIL;TYPE=PREF;PREF=1:lou@example.org") && text.contains("EMAIL;TYPE=home:lou@example.net"), "{text}");
        assert!(!text.contains("item1.") && !text.contains("lou@example.com"), "{text}");
        assert!(text.contains("TEL;TYPE=VOICE,PREF:+33 4 00 00 00 00") && text.contains("TEL;TYPE=WORK:+33 6 00 00 00 00"), "{text}");
        assert!(text.contains("TEL;TYPE=HOME:+33 4 00 00 00 11") && text.contains("BDAY;X-APPLE-OMIT-YEAR=1604:1604-05-12"), "{text}");
        assert!(text.contains("ADR;TYPE=HOME:BP 12;Bât. B;") && text.contains("REV:"), "{text}");
    }

    /// A card named by its UID as an address (`uid_uri`), and found again by
    /// it (`ByUid`, `uid_named`): a UUID, a URN already, the form of a card
    /// an extension's door made, Sioul's own, characters a URI cannot hold.
    #[test]
    fn a_card_is_named_by_its_uid_as_an_address() {
        assert_eq!(uid_uri("f81d4fae-7dec-11d0-a765-00a0c91e6bf6"), "urn:uuid:f81d4fae-7dec-11d0-a765-00a0c91e6bf6");
        assert_eq!(uid_uri(" urn:uuid:0E2A9C4B-1111-4222-8333-444455556666 "), "urn:uuid:0E2A9C4B-1111-4222-8333-444455556666", "a URN already, as it is");
        assert_eq!(uid_uri("bookings.k1.k2@extensions.sioul"), "urn:uuid:bookings.k1.k2@extensions.sioul");
        assert_eq!(uid_uri("a b\"c,d;e%f\u{e9}"), "urn:uuid:a%20b%22c%2Cd%3Be%25f%C3%A9", "nothing that ends a parameter, nothing a URI cannot hold");
        let card = |uid: &str| Contact { uid: uid.into(), ..Contact::default() };
        let contacts = vec![card("f81d4fae-7dec-11d0-a765-00a0c91e6bf6"), card("urn:uuid:0E2A9C4B-1111-4222-8333-444455556666"), card("bookings.k1.k2@extensions.sioul"), card("a b\"c,d;e%f\u{e9}"), card("sioul-1234"), card("")];
        let by = ByUid::of(&contacts);
        for (at, contact) in contacts.iter().enumerate().take(5) {
            assert_eq!(by.find(&uid_uri(&contact.uid)), Some(at), "{}", contact.uid);
            assert_eq!(uid_named(&contacts, &uid_uri(&contact.uid)), Some(contact.uid.as_str()));
        }
        assert_eq!(by.find("URN:UUID:F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6"), Some(0), "a UUID's letters, whatever their case");
        assert_eq!(by.find("urn:uuid:0e2a9c4b-1111-4222-8333-444455556666"), Some(1), "a card whose UID is the URN");
        for unknown in ["urn:uuid:9b2d0c4e-0000-4000-8000-000000000000", "urn:uuid:", "sioul:contact/sioul-1234", "https://example.org/sioul-1234", ""] {
            assert_eq!(by.find(unknown), None, "{unknown}");
            assert_eq!(uid_named(&contacts, unknown), None, "{unknown}");
        }
    }

    /// A task's contact as it is written since 26 November 2026
    /// (`altrep_of`: `urn:uuid:`, the door's encoding) and read in both
    /// forms (`card_key`, `names_card`, `same_card`, `card_named`,
    /// `card_address`): Sioul's own `sioul:contact/<UID>` of older tasks
    /// names the same card as its `urn:uuid:` form.
    #[test]
    fn a_card_is_named_either_way() {
        assert_eq!(altrep_of("sioul:contact/f81d4fae-7dec-11d0-a765-00a0c91e6bf6"), "urn:uuid:f81d4fae-7dec-11d0-a765-00a0c91e6bf6");
        assert_eq!(altrep_of(&crate::links::contact_uri("a b\"c,d;e%f\u{e9}")), uid_uri("a b\"c,d;e%f\u{e9}"), "the door's encoding, the UID decoded first");
        assert_eq!(altrep_of(&crate::links::contact_uri("urn:uuid:0E2A9C4B-1111-4222-8333-444455556666")), "urn:uuid:0E2A9C4B-1111-4222-8333-444455556666", "a URN already, as it is");
        for other in ["urn:uuid:f81d4fae-7dec-11d0-a765-00a0c91e6bf6", "mailto:office@example.org", "sioul:contact/", ""] {
            assert_eq!(altrep_of(other), other, "{other}");
        }
        let card = |uid: &str| Contact { uid: uid.into(), ..Contact::default() };
        let contacts = vec![card("f81d4fae-7dec-11d0-a765-00a0c91e6bf6"), card("urn:uuid:0E2A9C4B-1111-4222-8333-444455556666"), card("a b\"c,d;e%f\u{e9}"), card("sioul-1234")];
        for contact in &contacts {
            let (own, urn) = (crate::links::contact_uri(&contact.uid), altrep_of(&crate::links::contact_uri(&contact.uid)));
            assert!(names_card(&own, &contact.uid) && names_card(&urn, &contact.uid), "{own} {urn}");
            assert!(same_card(&own, &urn) && same_card(&urn, &own), "{own} {urn}");
            assert_eq!(card_named(&contacts, &own).map(|c| c.uid.as_str()), Some(contact.uid.as_str()), "{own}");
            assert_eq!(card_named(&contacts, &urn).map(|c| c.uid.as_str()), Some(contact.uid.as_str()), "{urn}");
            assert_eq!(card_address(&contacts, &urn), Some(own.clone()), "{urn}");
            assert_eq!(card_address(&contacts, &own), Some(own), "as it is");
        }
        assert!(names_card("URN:UUID:F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6", "f81d4fae-7dec-11d0-a765-00a0c91e6bf6"), "a UUID's letters, whatever their case");
        assert!(!same_card("sioul:contact/sioul-1234", "urn:uuid:sioul-9999") && !names_card("sioul:contact/sioul-1234", "sioul-9999"));
        assert!(!same_card("mailto:a@example.org", "mailto:a@example.org"), "an address of no card names none");
        // A card not on this device: its address all the same, from the UID the address gives.
        assert_eq!(card_address(&contacts, "urn:uuid:9b2d0c4e-0000-4000-8000-000000000000"), Some("sioul:contact/9b2d0c4e-0000-4000-8000-000000000000".into()));
        assert_eq!(card_address(&contacts, "sioul:contact/gone"), Some("sioul:contact/gone".into()));
        for none in ["urn:uuid:", "urn:isbn:0-486-27557-4", "https://example.org/sioul-1234", "sioul:contact/", ""] {
            assert_eq!(card_address(&contacts, none), None, "{none}");
            assert_eq!(card_named(&contacts, none).map(|c| c.uid.as_str()), None, "{none}");
        }
    }

    #[test]
    fn new_cards_and_completion() {
        let text = new_card(&ContactEdit { name: "Paul Exemple".into(), emails: vec![Labeled { label: String::new(), value: "paul@example.org".into() }], ..ContactEdit::default() });
        assert!(parse(&text).is_some());
        let card = lines::unfold(&text);
        assert!(text.contains("UID:sioul-") && text.contains("FN:Paul Exemple") && text.contains("EMAIL;TYPE=INTERNET:paul@example.org"), "{text}");
        let contacts = vec![contact(&card, Path::new("/tmp/p.vcf"), &book()), contact(&lines::unfold(CARD), Path::new("/tmp/j.vcf"), &book())];
        assert_eq!(completions(&contacts, "pa", 5), vec!["Paul Exemple <paul@example.org>"]);
        assert_eq!(completions(&contacts, "exe", 5).len(), 3);
        assert_eq!(search(&contacts, "SARL").len(), 1);
        assert_eq!(by_address(&contacts, "JANE@example.net").map(|c| c.name.as_str()), Some("Jane Exemple"));
    }

    /// Places design §2.1: a card's point (`GEO`) read from vCard 4.0's
    /// `geo:` URI and from 3.0's two numbers; written in its version's own
    /// form; the same point keeps its line byte for byte; "" takes it off; a
    /// value that is no point changes nothing; left out, the card's kept.
    #[test]
    fn a_card_s_point_is_read_and_written_in_its_version_s_form() {
        let four = "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:g4\r\nFN:Boulangerie\r\nN:Boulangerie;;;;\r\nGEO:geo:45.764,4.8357;u=10\r\nEND:VCARD\r\n";
        let three = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:g3\r\nFN:Boulangerie\r\nN:Boulangerie;;;;\r\nEND:VCARD\r\n";
        let card = |text: &str| contact(&lines::unfold(text), Path::new("/tmp/g.vcf"), &book());
        assert_eq!(card(four).geo, "45.764000;4.835700");
        assert_eq!(card(three).geo, "");
        assert_eq!(geo_of_value("48.85;2.35"), Some((48.85, 2.35)));
        assert_eq!(geo_of_value("geo:91,0"), None, "outside the globe");
        let given = |c: &Contact, geo: Option<&str>| ContactEdit { geo: geo.map(str::to_string), ..edit_of(c) };
        // The same point: nothing changes. Left out: the card's kept.
        assert_eq!(apply(four, &given(&card(four), Some("45.764;4.8357"))), four);
        assert_eq!(apply(four, &given(&card(four), None)), four);
        // A new point, in each version's form.
        let moved = apply(four, &given(&card(four), Some("45.75;4.85")));
        assert!(lines::unfold(&moved).contains(&"GEO:geo:45.750000,4.850000".to_string()), "{moved}");
        let added = apply(three, &given(&card(three), Some("45.75;4.85")));
        assert!(lines::unfold(&added).contains(&"GEO:45.750000;4.850000".to_string()), "{added}");
        assert_eq!(card(&added).geo, "45.750000;4.850000");
        // Taken off; a value that is no point changes nothing.
        assert!(!apply(four, &given(&card(four), Some(""))).contains("GEO"));
        assert_eq!(apply(four, &given(&card(four), Some("somewhere"))), four);
    }

    /// The form's values for a contact, nothing changed.
    fn edit_of(c: &Contact) -> ContactEdit {
        ContactEdit {
            name: c.name.clone(),
            emails: c.emails.clone(),
            phones: c.phones.clone(),
            org: c.org.clone(),
            title: c.title.clone(),
            addresses: c.addresses.clone(),
            birthday: c.birthday.clone(),
            notes: c.notes.clone(),
            urls: c.urls.clone(),
            categories: Some(c.categories.clone()),
            parts: Some(NameParts { prefix: c.prefix.clone(), given: c.given.clone(), family: c.family.clone(), suffix: c.suffix.clone(), additional: None }),
            book: None,
            geo: None,
            busy_urls: None,
            calendar_urls: None,
        }
    }

    #[test]
    fn categories_as_nextcloud_writes_them() {
        // Two lines, an escaped comma, one name twice in another case: one list.
        let card = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:c-1\r\nFN:Lou Exemple\r\nCATEGORIES:Amis,Famille\r\nX-OTHER:keep\r\nCATEGORIES:amis,Club\\, échecs\r\nEND:VCARD\r\n";
        let c = contact(&lines::unfold(card), Path::new("/tmp/c.vcf"), &book());
        assert_eq!(c.categories, ["Amis", "Famille", "Club, échecs"]);
        // Saved as they are: the card untouched, both lines kept; left out: untouched too.
        let mut edit = edit_of(&c);
        assert_eq!(apply(card, &edit), card);
        edit.categories = None;
        assert_eq!(apply(card, &edit), card);
        // One taken off, one added: one line where the first was, its comma escaped, the rest kept.
        edit.categories = Some(vec!["Famille".into(), "Club, échecs".into(), "Voisins".into(), " famille ".into()]);
        let text = apply(card, &edit);
        assert!(text.contains("\r\nCATEGORIES:Famille,Club\\, échecs,Voisins\r\nX-OTHER:keep\r\n") && text.matches("CATEGORIES").count() == 1, "{text}");
        assert_eq!(contact(&lines::unfold(&text), Path::new("/tmp/c.vcf"), &book()).categories, ["Famille", "Club, échecs", "Voisins"]);
        // All taken off: no line. A new card: one line, each name once.
        edit.categories = Some(Vec::new());
        assert!(!apply(card, &edit).contains("CATEGORIES"));
        let new = new_card(&ContactEdit { name: "Paul".into(), categories: Some(vec!["Amis".into(), " amis ".into()]), ..ContactEdit::default() });
        assert!(new.contains("\r\nCATEGORIES:Amis\r\n"), "{new}");
        // Compared folded, as the sender lists compare them.
        assert_eq!(category_key(" AMIS "), category_key("amis"));
        assert_eq!(category_key("Équipe"), "equipe");
        // The list filters by them: the most used first, each name once, as first written.
        let with = |file: &str, names: &str| contact(&lines::unfold(&format!("BEGIN:VCARD\r\nVERSION:3.0\r\nFN:{file}\r\nCATEGORIES:{names}\r\nEND:VCARD\r\n")), Path::new(file), &book());
        let everyone = [with("a", "Famille,Club"), with("b", "famille"), with("c", "Équipe"), with("d", "equipe,FAMILLE")];
        assert_eq!(categories_in_use(&everyone), ["Famille", "Équipe", "Club"]);
        assert_eq!(everyone.iter().filter(|c| in_category(c, "FAMILLE")).count(), 3);
        assert!(in_category(&everyone[3], "Équipe") && !in_category(&everyone[1], "Club"));
    }

    /// A card of the parts given (wave D): `N` written from them, the name
    /// shown its own; a name changed leaves typed parts as they are, and
    /// guesses again only the parts of a card that had none of its own.
    #[test]
    fn name_parts_typed_are_kept() {
        let card = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:p-1\r\nFN:Jeanne Martin\r\nN:Martin-Exemple;Jeanne;Marie;Dr;PhD\r\nEND:VCARD\r\n";
        let c = contact(&lines::unfold(card), Path::new("/tmp/p.vcf"), &book());
        assert_eq!((c.prefix.as_str(), c.given.as_str(), c.additional.as_str(), c.family.as_str(), c.suffix.as_str()), ("Dr", "Jeanne", "Marie", "Martin-Exemple", "PhD"));
        assert_eq!(c.place, "a/contacts");
        // Renamed, parts as they were: kept byte for byte, never rebuilt from the last word.
        let mut edit = edit_of(&c);
        edit.name = "Jeanne M.".into();
        let text = apply(card, &edit);
        assert!(text.contains("\r\nN:Martin-Exemple;Jeanne;Marie;Dr;PhD\r\n") && text.contains("FN:Jeanne M."), "{text}");
        // Left out (an import): the same.
        edit.parts = None;
        assert!(apply(card, &edit).contains("\r\nN:Martin-Exemple;Jeanne;Marie;Dr;PhD\r\n"));
        // Typed: written as typed, additional names kept where they were.
        edit.parts = Some(NameParts { prefix: "Mme".into(), given: "Jeanne".into(), family: "Martin".into(), suffix: String::new(), additional: None });
        let text = apply(card, &edit);
        assert!(text.contains("\r\nN:Martin;Jeanne;Marie;Mme;\r\n") && text.matches("\nN:").count() == 1, "{text}");
        // A card of no parts: guessed from its name, a title at the start in the title part.
        let bare = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:p-2\r\nFN:Lou\r\nEND:VCARD\r\n";
        let edit = ContactEdit { name: "Mme Jeanne Martin".into(), parts: Some(NameParts::default()), ..ContactEdit::default() };
        assert!(apply(bare, &edit).contains("\r\nN:Martin;Jeanne;;Mme;\r\n"));
        // Sioul's own guess of the former name follows the new one, its former way too.
        let guessed = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:p-3\r\nFN:Mme Lou Exemple\r\nN:Exemple;Mme Lou;;;\r\nEND:VCARD\r\n";
        let c = contact(&lines::unfold(guessed), Path::new("/tmp/g.vcf"), &book());
        let mut edit = edit_of(&c);
        edit.name = "Lou Martin".into();
        assert!(apply(guessed, &edit).contains("\r\nN:Martin;Lou;;;\r\n"), "{}", apply(guessed, &edit));
        // A new card of its parts alone: its name is theirs, without the title.
        let parts = NameParts { prefix: "Mme".into(), given: "Jeanne".into(), family: "Martin".into(), suffix: String::new(), additional: None };
        let new = new_card(&ContactEdit { parts: Some(parts), ..ContactEdit::default() });
        assert!(new.contains("FN:Jeanne Martin\r\n") && new.contains("N:Martin;Jeanne;;Mme;\r\n"), "{new}");
        let shown = contact(&lines::unfold(&new), Path::new("/tmp/n.vcf"), &book());
        assert_eq!((title_before_name(&shown).as_str(), has_title(&shown)), ("Mme", true));
    }

    /// "Move the title into its field" (wave D): the title found at the start
    /// of the name goes into `N`'s prefix, the name shown loses it; `TITLE`,
    /// the job, and every other line stay.
    #[test]
    fn the_title_moves_into_its_field() {
        let card = |fn_line: &str, n: &str| format!("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:t-1\r\n{fn_line}\r\n{n}TITLE:Accountant\r\nX-OTHER:keep\r\nEND:VCARD\r\n");
        // Sioul's former guess: the title among the given names, taken out there too.
        let TitleMove::Moves { title, before, after, kept, sure, text } = move_title(&card("FN:Mme Jeanne Martin", "N:Martin;Mme Jeanne;;;\r\n")) else { panic!("found") };
        assert_eq!((title.as_str(), before.as_str(), after.as_str(), kept, sure), ("Mme", "Mme Jeanne Martin", "Jeanne Martin", false, true));
        assert!(text.contains("FN:Jeanne Martin\r\n") && text.contains("N:Martin;Jeanne;;Mme;\r\n") && text.contains("TITLE:Accountant\r\nX-OTHER:keep\r\n") && text.contains("REV:"), "{text}");
        let c = contact(&lines::unfold(&text), Path::new("/tmp/t.vcf"), &book());
        assert_eq!((c.name.as_str(), c.prefix.as_str(), c.title.as_str(), title_before_name(&c).as_str()), ("Jeanne Martin", "Mme", "Accountant", "Mme"));
        // No N: one guessed from the name left, with the title.
        let TitleMove::Moves { text, .. } = move_title(&card("FN:Mr. John Example", "")) else { panic!("found") };
        assert!(text.contains("FN:John Example\r\n") && text.contains("N:Example;John;;Mr.;\r\n"), "{text}");
        // N holds that title already: only the name cleaned, N byte for byte.
        let TitleMove::Moves { kept, text, .. } = move_title(&card("FN:Dr Paul Exemple", "N:Exemple;Paul;;dr.;\r\n")) else { panic!("found") };
        assert!(kept && text.contains("FN:Paul Exemple\r\n") && text.contains("N:Exemple;Paul;;dr.;\r\n"), "{text}");
        // Another title held there: left as it is. No title, or none to clean: nothing.
        assert_eq!(move_title(&card("FN:Mme Lou Exemple", "N:Exemple;Lou;;Dr;\r\n")), TitleMove::Differs("Dr".into()));
        assert_eq!(move_title(&card("FN:Meredith Example", "")), TitleMove::None);
        assert_eq!(move_title(&card("FN:Drake Example", "")), TitleMove::None);
        assert_eq!(move_title(&card("FN:Mme", "")), TitleMove::None);
        assert_eq!(move_title("BEGIN:VCARD\r\nVERSION:3.0\r\nN:Martin;Jeanne;;Mme;\r\nEND:VCARD\r\n"), TitleMove::None);
        // The filter's "has a title": in its field, or at the start of its name.
        let with = |name: &str, prefix: &str| Contact { name: name.into(), prefix: prefix.into(), ..Contact::default() };
        assert!(has_title(&with("Mme Jeanne Martin", "")) && has_title(&with("Jeanne Martin", "Mme")) && !has_title(&with("Meredith Example", "")));
        assert_eq!(title_before_name(&with("Mme Jeanne Martin", "Mme")), "", "never twice");
    }

    /// The title's move (review F18): a name of two people is never changed;
    /// a title is sure with its full stop, or a word that is no other on a
    /// person's card, never on a company's; the name's lines keep their
    /// parameters and their lists of names.
    #[test]
    fn the_title_s_move_keeps_what_the_name_lines_carry() {
        let card = |fn_line: &str, extra: &str| format!("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:t-2\r\nFN:{fn_line}\r\n{extra}END:VCARD\r\n");
        for household in ["M. et Mme Dupont", "Mr and Mrs Smith", "M & Mme Dupont", "Mme Jeanne et Paul Martin", "Mme Dupont, M. Martin", "Mme Jeanne / M. Paul Martin"] {
            assert_eq!(move_title(&card(household, "N:Dupont;;;;\r\n")), TitleMove::Household, "{household}");
        }
        let sure = |fn_line: &str, extra: &str| match move_title(&card(fn_line, extra)) {
            TitleMove::Moves { sure, .. } => Some(sure),
            _ => None,
        };
        let person = "N:Martin;Jeanne;;;\r\n";
        assert_eq!(sure("Mme Jeanne Martin", person), Some(true));
        assert_eq!(sure("Madame Jeanne Martin", person), Some(true));
        assert_eq!(sure("M. Paul Exemple", person), Some(true));
        assert_eq!(sure("Dr Paul Exemple", person), Some(true));
        assert_eq!(sure("Me Work", person), Some(false), "\"me\" in English");
        assert_eq!(sure("PR Agency Example", person), Some(false));
        assert_eq!(sure("M Pokora", person), Some(false), "an initial");
        assert_eq!(sure("Dr Martens Store", "N:;;;;\r\nORG:Dr Martens Store\r\n"), Some(false), "a company's card");
        assert_eq!(sure("Miss Paris Institut", "ORG:Miss Paris Institut\r\n"), Some(false));
        assert_eq!(sure("Mme Jeanne Martin", ""), Some(true), "no name's parts, a title that is nothing else");
        // Review V7: a full stop never ticks a company; a card that only carries the guess of its name tells nothing.
        assert_eq!(sure("Dr. Martens Store", "N:;;;;\r\nORG:Dr. Martens Store\r\n"), Some(false));
        assert_eq!(sure("Mr Bricolage Lyon", "N:Lyon;Mr Bricolage;;;\r\n"), Some(false));
        assert_eq!(sure("Dr Martens Store", "N:Store;Dr Martens;;;\r\n"), Some(false));
        assert_eq!(sure("M. Night Exemple", "N:Exemple;M. Night;;;\r\n"), Some(true));
        // FN's and N's parameters, and N's lists of names, as they were.
        let four = "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:t-4\r\nFN;LANGUAGE=fr:Dr. Paul Exemple\r\nN;SORT-AS=\"Exemple,Paul\":Exemple;Paul;Jean,Marie;;Jr.,M.D.\r\nEND:VCARD\r\n";
        let TitleMove::Moves { sure, text, .. } = move_title(four) else { panic!("found") };
        assert!(sure);
        assert!(text.contains("FN;LANGUAGE=fr:Paul Exemple\r\n") && text.contains("N;SORT-AS=\"Exemple,Paul\":Exemple;Paul;Jean,Marie;Dr.;Jr.,M.D.\r\n"), "{text}");
    }

    /// The name's parts follow a rename where they are Sioul's guess (review
    /// F19): after the title's move too, the title and the additional names kept.
    #[test]
    fn a_rename_reaches_the_name_s_parts() {
        let moved = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:r-1\r\nFN:Jeanne Martin\r\nN:Martin;Jeanne;;Mme;\r\nEND:VCARD\r\n";
        let c = contact(&lines::unfold(moved), Path::new("/tmp/r.vcf"), &book());
        let mut edit = edit_of(&c);
        edit.name = "Jeanne Dupont".into();
        let text = apply(moved, &edit);
        assert!(text.contains("FN:Jeanne Dupont\r\n") && text.contains("\r\nN:Dupont;Jeanne;;Mme;\r\n"), "{text}");
        // Another program's N with a middle name: it follows, the middle name kept.
        let middle = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:r-2\r\nFN:Jeanne Martin\r\nN:Martin;Jeanne;Marie;;\r\nEND:VCARD\r\n";
        let c = contact(&lines::unfold(middle), Path::new("/tmp/m.vcf"), &book());
        let mut edit = edit_of(&c);
        edit.name = "Jeanne Dupont".into();
        let text = apply(middle, &edit);
        assert!(text.contains("\r\nN:Dupont;Jeanne;Marie;;\r\n"), "{text}");
        // Parts of its own (not the guess of its name): kept whatever the name becomes.
        let own = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:r-3\r\nFN:Jeanne\r\nN:Martin-Exemple;Jeanne;;;\r\nEND:VCARD\r\n";
        let c = contact(&lines::unfold(own), Path::new("/tmp/o.vcf"), &book());
        let mut edit = edit_of(&c);
        edit.name = "Jeanne D.".into();
        assert!(apply(own, &edit).contains("\r\nN:Martin-Exemple;Jeanne;;;\r\n"));
    }

    /// Groups added and taken out by the batch actions: one CATEGORIES line,
    /// the rest of the card as it was; nothing when nothing changes.
    #[test]
    fn groups_added_and_taken_out() {
        let card = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:g-1\r\nFN:Lou\r\nCATEGORIES:Amis,Clients\r\nX-OTHER:keep\r\nEND:VCARD\r\n";
        let text = with_categories(card, &["Professional".into()], &["amis".into()]).expect("changed");
        assert!(text.contains("CATEGORIES:Clients,Professional\r\nX-OTHER:keep\r\n"), "{text}");
        assert_eq!(with_categories(card, &["CLIENTS".into()], &["Famille".into()]), None, "has it, lacks the other: nothing");
        let none = with_categories(card, &[], &["Amis".into(), "clients".into()]).expect("changed");
        assert!(!none.contains("CATEGORIES"), "{none}");
    }

    /// The book a new card's form proposes (20 November 2026): the one the
    /// list is filtered on when it is one and can be written, else the last
    /// one a card was made in on this device while it can be written, else
    /// the first; nothing when no book can be written. The form's choice
    /// travels in the edit, by place; an older form's edit, without it, reads.
    #[test]
    fn the_book_a_new_card_goes_into() {
        let writable = ["cloud/contacts".to_string(), "cloud/team".to_string(), "local/family".to_string()];
        assert_eq!(book_for_new(&writable, &[], "", "").as_deref(), Some("cloud/contacts"), "the first");
        assert_eq!(book_for_new(&writable, &[], "local/family", "").as_deref(), Some("local/family"), "the last one used");
        assert_eq!(book_for_new(&writable, &["cloud/team".into()], "local/family", "").as_deref(), Some("cloud/team"), "the filter's, before the last");
        assert_eq!(book_for_new(&writable, &["cloud/team".into(), "local/family".into()], "", "").as_deref(), Some("cloud/contacts"), "two books shown: neither");
        assert_eq!(book_for_new(&writable, &["google/shared".into()], "local/family", "").as_deref(), Some("local/family"), "a book shown that cannot be written: the last");
        assert_eq!(book_for_new(&writable, &[], "cloud/gone", "").as_deref(), Some("cloud/contacts"), "the last one gone: the first");
        assert_eq!(book_for_new(&[], &["cloud/team".into()], "cloud/team", ""), None, "nothing to write into");
        // Chosen in Contacts ⚙: that one first, while it can be written; else as before.
        assert_eq!(book_for_new(&writable, &["cloud/team".into()], "local/family", "cloud/contacts").as_deref(), Some("cloud/contacts"), "the book chosen");
        assert_eq!(book_for_new(&writable, &[], "local/family", "cloud/gone").as_deref(), Some("local/family"), "the book chosen gone: as before");
        let chosen: ContactEdit = serde_json::from_str(r#"{"name": "Ada Exemple", "book": "cloud/team"}"#).unwrap();
        assert_eq!(chosen.book.as_deref(), Some("cloud/team"));
        let older: ContactEdit = serde_json::from_str(r#"{"name": "Ada Exemple"}"#).unwrap();
        assert_eq!(older.book, None);
    }

    /// A card as phones and servers write them, rich in what the side card does not show: a
    /// picture, groups, another program's lines and parameters, unknown TYPE words, PREF in
    /// both versions' ways, Apple's grouped labels (one of its own words, one built in), a
    /// postal address in all its parts, a birthday without its year, folded lines, a point,
    /// a calendar's address, office hours of Sioul's own.
    const RICH: &str = "BEGIN:VCARD\r\nVERSION:3.0\r\nPRODID:-//Example//Phone 1.0//EN\r\nUID:rich-1\r\n\
        FN:Lou Exemple\r\nN:Exemple;Lou;Marie;Dr;\r\nNICKNAME:Lulu\r\nORG:Exemple SARL;Atelier\r\nTITLE:Architecte\r\n\
        EMAIL;TYPE=INTERNET,WORK,PREF:lou@example.org\r\nEMAIL;type=home;X-SERVICE=1:lou@example.net\r\n\
        item1.EMAIL;TYPE=INTERNET:lou@example.com\r\nitem1.X-ABLabel:club\r\n\
        TEL;TYPE=VOICE,CELL;PREF=1:+33 6 00 00 00 00\r\nTEL;TYPE=X-SECOURS:+33 4 00 00 00 01\r\n\
        item2.TEL:+33 4 00 00 00 02\r\nitem2.X-ABLabel:_$!<Other>!$_\r\nTEL;TYPE=WORK,HOME:+33 4 00 00 00 03\r\n\
        ADR;TYPE=HOME;LABEL=\"1 rue\":BP 12;Bât. B;1 rue de l\\'Exemple;Lyon;Rhône;69000;France\r\n\
        BDAY;X-APPLE-OMIT-YEAR=1604:1604-05-12\r\nNOTE:Lunch\\, then the market\\nand a coffee\r\n\
        URL;TYPE=WORK:https://example.org/lou\r\nCATEGORIES:Amis,Chorale\r\nCATEGORIES:Voisins\r\n\
        X-OTHER-APP;X-PARAM=1:keep me\r\nGEO:45.764;4.8357\r\nFBURL:https://example.org/busy/lou\r\n\
        X-SIOUL-OPENING-HOURS;X-SIOUL-SOURCE=typed:Mo-Fr 09:00-12:00\r\n\
        PHOTO;ENCODING=b;TYPE=JPEG:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\r\n \
        AAAA\r\nREV:20261001T120000Z\r\nEND:VCARD\r\n";

    /// A vCard 4.0 card as servers and phones write one (review 66 R66-8): numbers as `tel:`
    /// links with quoted TYPE lists, several TYPE parameters on one line, Android's paired
    /// types (`cell,work`, `fax,home`, as DAVx⁵ writes them), `KIND`, a year-less `BDAY`, a
    /// picture as a `data:` link, an address said only in its `LABEL` parameter and an empty
    /// e-mail line (both never shown, so never named by an edit), LF line endings alone.
    const RICH4: &str = "BEGIN:VCARD\nVERSION:4.0\nPRODID:-//Example//Server 2.0//EN\nUID:urn:uuid:rich-4\nKIND:individual\n\
        FN:Lou Exemple\nN:Exemple;Lou;;;\nORG:Exemple SARL\n\
        EMAIL;TYPE=work;PREF=1:lou@example.org\nEMAIL;TYPE=home:\n\
        TEL;VALUE=uri;TYPE=\"voice,cell\":tel:+33-6-00-00-00-00\nTEL;TYPE=home;TYPE=voice:+33 4 00 00 00 01\n\
        TEL;TYPE=cell,work;PREF=1:+33 6 00 00 00 02\nTEL;TYPE=fax,home;X-SERVICE=1:+33 4 00 00 00 03\n\
        ADR;TYPE=work;LABEL=\"2 place du Marché\\n69000 Lyon\":;;;;;;\nADR;TYPE=home;GEO=\"geo:45.76,4.83\":;;3 rue de l'Exemple;Lyon;;69001;France\n\
        BDAY:--0512\nNOTE:Un mot\nPHOTO:data:image/jpeg;base64,AAAA\nREV:20261001T120000Z\nEND:VCARD\n";

    /// vCard 2.1's bare TYPE words (`TEL;CELL;VOICE`), as older phones and exports write them.
    const RICH21: &str = "BEGIN:VCARD\r\nVERSION:2.1\r\nN:Exemple;Lou\r\nFN:Lou Exemple\r\nTEL;CELL;VOICE:+33 6 00 00 00 00\r\nTEL;WORK;FAX:+33 4 00 00 00 01\r\nEMAIL;INTERNET;PREF:lou@example.org\r\nEND:VCARD\r\n";

    /// Entries as the side card holds them: each with its value, its place, how many lines said
    /// something and its label, as read (`WAS`, `AT`, `OF`, `WAS_LABEL`).
    fn read_entries(list: &[(&str, &str)]) -> serde_json::Value {
        serde_json::Value::Array(list.iter().enumerate().map(|(at, (label, value))| serde_json::json!({ "label": label, "value": value, WAS: value, AT: at, OF: list.len(), WAS_LABEL: label })).collect())
    }

    /// Entries without what pairs them with their lines (`WAS`, `AT`, `OF`, `WAS_LABEL`), to
    /// compare what they say.
    fn said(entries: &serde_json::Value) -> serde_json::Value {
        let mut out = entries.clone();
        for entry in out.as_array_mut().into_iter().flatten() {
            if let Some(entry) = entry.as_object_mut() {
                for key in [WAS, AT, OF, WAS_LABEL] {
                    entry.remove(key);
                }
            }
        }
        out
    }

    /// Every field of the contact's side card read, then written back as read, one at a time:
    /// nothing written, the file byte for byte (card-unity step 13e), for a 3.0 card, a 4.0 card
    /// with LF endings and a 2.1 card (review 66 R66-8).
    #[test]
    fn a_rich_card_read_and_written_back_as_read_changes_nothing() {
        let read = card_fields(RICH);
        assert_eq!(read["name"], "Lou Exemple");
        assert_eq!(read["emails"], read_entries(&[("work", "lou@example.org"), ("home", "lou@example.net"), ("club", "lou@example.com")]));
        assert_eq!(read["phones"], read_entries(&[("cell", "+33 6 00 00 00 00"), ("", "+33 4 00 00 00 01"), ("other", "+33 4 00 00 00 02"), ("work, home", "+33 4 00 00 00 03")]));
        assert_eq!((read["org"].as_str(), read["kind"].as_str(), read["birthday"].as_str()), (Some("Exemple SARL, Atelier"), Some(""), Some("--05-12")));
        assert_eq!(read["categories"], serde_json::json!(["Amis", "Chorale", "Voisins"]));
        assert_eq!(read["notes"], "Lunch, then the market\nand a coffee");
        let four = card_fields(RICH4);
        assert_eq!(four["emails"], read_entries(&[("work", "lou@example.org")]), "an empty line is never shown");
        assert_eq!(four["phones"], read_entries(&[("cell", "tel:+33-6-00-00-00-00"), ("home", "+33 4 00 00 00 01"), ("cell, work", "+33 6 00 00 00 02"), ("fax, home", "+33 4 00 00 00 03")]));
        assert_eq!(four["addresses"], read_entries(&[("home", "3 rue de l'Exemple\n69001 Lyon\nFrance")]), "an address said only in its LABEL is never shown");
        assert_eq!((four["kind"].as_str(), four["birthday"].as_str()), (Some(""), Some("--05-12")), "KIND:individual");
        let older = card_fields(RICH21);
        assert_eq!(older["phones"], read_entries(&[("cell", "+33 6 00 00 00 00"), ("work, fax", "+33 4 00 00 00 01")]));
        for (sample, card) in [("3.0", RICH), ("4.0", RICH4), ("2.1", RICH21)] {
            let read = card_fields(card);
            for (field, value) in read.as_object().unwrap() {
                assert_eq!(with_field(card, field, value).unwrap(), None, "{sample}: {field} written back as read changes the card");
                // As an agent or an older card sends it, without what pairs entries with lines.
                assert_eq!(with_field(card, field, &said(value)).unwrap(), None, "{sample}: {field} without `was`");
            }
        }
        // The older reading of a label (the first TYPE word alone), as an older card sent it.
        let mut phones = said(&read["phones"]);
        phones[3]["label"] = "work".into();
        assert_eq!(with_field(RICH, "phones", &phones).unwrap(), None, "« work » for TYPE=WORK,HOME");
        assert!(with_field(RICH, "photo", &serde_json::json!("x")).is_err(), "no field of the card");
    }

    /// A field written leaves the lines no edit names as they are (review 66 R66-8): an empty
    /// e-mail line and an address said only in its `LABEL` parameter stay through a note's
    /// change and through a number's; LF endings come back as CRLF, as every write folds.
    #[test]
    fn a_field_written_keeps_the_lines_with_no_value() {
        let kept = |text: &str| lines::unfold(text).into_iter().filter(|l| lines::name(l) != "REV").collect::<Vec<_>>();
        let notes = with_field(RICH4, "notes", &serde_json::json!("Deux mots")).unwrap().unwrap();
        let mut expected = kept(RICH4);
        let at = expected.iter().position(|l| l == "NOTE:Un mot").unwrap();
        expected[at] = "NOTE:Deux mots".into();
        assert_eq!(kept(&notes), expected, "{notes}");
        assert!(notes.contains("\r\nEMAIL;TYPE=home:\r\n") && notes.contains("ADR;TYPE=work;LABEL="), "{notes}");
        let mut phones = card_fields(RICH4)["phones"].clone();
        phones.as_array_mut().unwrap().remove(1);
        let fewer = with_field(RICH4, "phones", &phones).unwrap().unwrap();
        assert!(fewer.contains("\r\nEMAIL;TYPE=home:\r\n") && fewer.contains("ADR;TYPE=work;LABEL=") && !fewer.contains("+33 4 00 00 00 01"), "{fewer}");
        let mut emails = card_fields(RICH4)["emails"].clone();
        emails.as_array_mut().unwrap().clear();
        let none = with_field(RICH4, "emails", &emails).unwrap().unwrap();
        assert!(none.contains("\r\nEMAIL;TYPE=home:\r\n") && !none.contains("lou@example.org"), "{none}");
    }

    /// A value changed on the side card rewrites its own line's value alone (review 66 R66-1):
    /// Android's paired types (`TYPE=cell,work`, `fax,home`, as DAVx⁵ writes « work mobile »
    /// and « home fax »), PREF, VOICE, X- parameters, a group, several TYPE parameters, 2.1's
    /// bare words, a 4.0 `tel:` link and the line's place all kept; an address's parts follow
    /// its lines; one sent without what pairs it (an agent, an older card) writes every TYPE
    /// word its label says; of two lines with one value, the one changed is the one written.
    #[test]
    fn a_value_changed_keeps_its_line_s_type_words_and_parameters() {
        let changed = |card: &str, field: &str, at: usize, value: &str| {
            let mut entries = card_fields(card)[field].clone();
            entries[at]["value"] = value.into();
            let written = with_field(card, field, &entries).unwrap().unwrap_or_else(|| panic!("{field} {at} changes the card"));
            assert_eq!(said(&card_fields(&written)[field])[at]["label"], said(&card_fields(card)[field])[at]["label"], "{field} {at}: its label as it was");
            lines::unfold(&written)
        };
        // The place of each line, and every other line, as they were.
        let same_but = |card: &str, after: &[String], from: &str, to: &str| {
            let expected: Vec<String> = lines::unfold(card).into_iter().map(|l| if l == from { to.to_string() } else { l }).filter(|l| lines::name(l) != "REV").collect();
            assert_eq!(after.iter().filter(|l| lines::name(l) != "REV").cloned().collect::<Vec<_>>(), expected);
        };
        // vCard 4.0.
        let after = changed(RICH4, "phones", 2, "+33 6 00 00 00 09");
        same_but(RICH4, &after, "TEL;TYPE=cell,work;PREF=1:+33 6 00 00 00 02", "TEL;TYPE=cell,work;PREF=1:+33 6 00 00 00 09");
        let after = changed(RICH4, "phones", 3, "+33 4 00 00 00 09");
        same_but(RICH4, &after, "TEL;TYPE=fax,home;X-SERVICE=1:+33 4 00 00 00 03", "TEL;TYPE=fax,home;X-SERVICE=1:+33 4 00 00 00 09");
        let after = changed(RICH4, "phones", 1, "+33 4 00 00 00 08");
        same_but(RICH4, &after, "TEL;TYPE=home;TYPE=voice:+33 4 00 00 00 01", "TEL;TYPE=home;TYPE=voice:+33 4 00 00 00 08");
        let after = changed(RICH4, "phones", 0, "tel:+33-6-00-00-00-07");
        same_but(RICH4, &after, "TEL;VALUE=uri;TYPE=\"voice,cell\":tel:+33-6-00-00-00-00", "TEL;VALUE=uri;TYPE=\"voice,cell\":tel:+33-6-00-00-00-07");
        // A number typed on a `tel:` link: a link RFC 3966 reads, its spaces as `-` (review 68 R68-2).
        let after = changed(RICH4, "phones", 0, "+33 6 00 00 00 06");
        same_but(RICH4, &after, "TEL;VALUE=uri;TYPE=\"voice,cell\":tel:+33-6-00-00-00-00", "TEL;VALUE=uri;TYPE=\"voice,cell\":tel:+33-6-00-00-00-06");
        let after = changed(RICH4, "phones", 0, "06 12 34 56 78");
        same_but(RICH4, &after, "TEL;VALUE=uri;TYPE=\"voice,cell\":tel:+33-6-00-00-00-00", "TEL;VALUE=uri;TYPE=\"voice,cell\":tel:06-12-34-56-78");
        let after = changed(RICH4, "phones", 0, "tel:+33 6 00 00 00 05;ext=12");
        same_but(RICH4, &after, "TEL;VALUE=uri;TYPE=\"voice,cell\":tel:+33-6-00-00-00-00", "TEL;VALUE=uri;TYPE=\"voice,cell\":tel:+33-6-00-00-00-05;ext=12");
        // A link's number checked as one typed alone, its parameters with no space (review 70 R70-N2):
        // words after it make the line text, never `-(bureau)` in the link.
        let after = changed(RICH4, "phones", 0, "tel:+33 6 00 00 00 05 ; ext=12");
        same_but(RICH4, &after, "TEL;VALUE=uri;TYPE=\"voice,cell\":tel:+33-6-00-00-00-00", "TEL;VALUE=uri;TYPE=\"voice,cell\":tel:+33-6-00-00-00-05;ext=12");
        let after = changed(RICH4, "phones", 0, "tel:+33-6-00-00-00-04 (bureau)");
        same_but(RICH4, &after, "TEL;VALUE=uri;TYPE=\"voice,cell\":tel:+33-6-00-00-00-00", "TEL;TYPE=\"voice,cell\":tel:+33-6-00-00-00-04 (bureau)");
        // Words after a `;` are no parameter of the link (review 79 R79-2): the line is text, the
        // words as typed (its `;` escaped as text's), never glued into `;ext=12(bureau)` or `;voiravecLou`.
        let after = changed(RICH4, "phones", 0, "tel:+33 6 00 00 00 05;ext=12 (bureau)");
        same_but(RICH4, &after, "TEL;VALUE=uri;TYPE=\"voice,cell\":tel:+33-6-00-00-00-00", "TEL;TYPE=\"voice,cell\":tel:+33 6 00 00 00 05\\;ext=12 (bureau)");
        let after = changed(RICH4, "phones", 0, "tel:+33 6 00 00 00 05; voir avec Lou");
        same_but(RICH4, &after, "TEL;VALUE=uri;TYPE=\"voice,cell\":tel:+33-6-00-00-00-00", "TEL;TYPE=\"voice,cell\":tel:+33 6 00 00 00 05\\; voir avec Lou");
        // A parameter RFC 3966 reads stays one; an extension with no digit, a value with a space: text.
        assert_eq!(tel_uri("tel:7042 ; phone-context = example.com").as_deref(), Some("tel:7042;phone-context=example.com"));
        assert_eq!(tel_uri("tel:+33 6 00 00 00 05;EXT=12;isub=%41b"), Some("tel:+33-6-00-00-00-05;EXT=12;isub=%41b".to_string()));
        for words in ["tel:+33 6 00 00 00 05 ;ext=", "tel:+33 6 00 00 00 05;ext=12b", "tel:7042;phone-context=+33 1", "tel:+33 6 00 00 00 05;=12", "tel:+33 6 00 00 00 05;ext=12 bureau", "tel:+33 6 00 00 00 05;x=%4"] {
            assert_eq!(tel_uri(words), None, "{words}");
        }
        // Review 81 R81-N1: a name with no value is `enumdi` alone (RFC 4759); `ext`, `isub` and
        // `phone-context` take a value; a `phone-context` is a global number or a domain name.
        assert_eq!(tel_uri("tel:+33 6 00 00 00 05;enumdi").as_deref(), Some("tel:+33-6-00-00-00-05;enumdi"));
        assert_eq!(tel_uri("tel:7042;PHONE-CONTEXT=+33").as_deref(), Some("tel:7042;PHONE-CONTEXT=+33"));
        assert_eq!(tel_uri("tel:7042;phone-context=+1-(212)").as_deref(), Some("tel:7042;phone-context=+1-(212)"));
        assert_eq!(tel_uri("tel:7042;phone-context=a-1.example.com.").as_deref(), Some("tel:7042;phone-context=a-1.example.com."));
        for words in [
            "tel:+33 6 00 00 00 05;bureau",
            "tel:+33 6 00 00 00 05;ext",
            "tel:+33 6 00 00 00 05;isub",
            "tel:7042;phone-context",
            "tel:7042;phone-context=(bureau)",
            "tel:7042;phone-context=+",
            "tel:7042;phone-context=example.123",
            "tel:7042;phone-context=-example.com",
            "tel:7042;phone-context=example..com",
        ] {
            assert_eq!(tel_uri(words), None, "{words}");
        }
        let after = changed(RICH4, "phones", 0, "tel:+33 6 00 00 00 05;bureau");
        same_but(RICH4, &after, "TEL;VALUE=uri;TYPE=\"voice,cell\":tel:+33-6-00-00-00-00", "TEL;TYPE=\"voice,cell\":tel:+33 6 00 00 00 05\\;bureau");
        // Words that are no number: text, `VALUE=uri` taken out; a text line stays text.
        let after = changed(RICH4, "phones", 0, "06 12 34 56 78 (Lou)");
        same_but(RICH4, &after, "TEL;VALUE=uri;TYPE=\"voice,cell\":tel:+33-6-00-00-00-00", "TEL;TYPE=\"voice,cell\":06 12 34 56 78 (Lou)");
        let after = changed(RICH4, "phones", 1, "04 00 00 00 08");
        same_but(RICH4, &after, "TEL;TYPE=home;TYPE=voice:+33 4 00 00 00 01", "TEL;TYPE=home;TYPE=voice:04 00 00 00 08");
        let after = changed(RICH4, "emails", 0, "lou@example.net");
        same_but(RICH4, &after, "EMAIL;TYPE=work;PREF=1:lou@example.org", "EMAIL;TYPE=work;PREF=1:lou@example.net");
        // An address: its own LABEL and GEO go with the old address, its parts stay in their places.
        let after = changed(RICH4, "addresses", 0, "5 rue de l'Exemple\n69001 Lyon\nFrance");
        same_but(RICH4, &after, "ADR;TYPE=home;GEO=\"geo:45.76,4.83\":;;3 rue de l'Exemple;Lyon;;69001;France", "ADR;TYPE=home:;;5 rue de l'Exemple;Lyon;;69001;France");
        // vCard 3.0: a group, its Apple label, PREF in both ways, the post-office box and the region.
        let after = changed(RICH, "phones", 0, "+33 6 00 00 00 09");
        same_but(RICH, &after, "TEL;TYPE=VOICE,CELL;PREF=1:+33 6 00 00 00 00", "TEL;TYPE=VOICE,CELL;PREF=1:+33 6 00 00 00 09");
        let after = changed(RICH, "phones", 2, "+33 4 00 00 00 09");
        same_but(RICH, &after, "item2.TEL:+33 4 00 00 00 02", "item2.TEL:+33 4 00 00 00 09");
        let after = changed(RICH, "emails", 2, "lou@example.fr");
        same_but(RICH, &after, "item1.EMAIL;TYPE=INTERNET:lou@example.com", "item1.EMAIL;TYPE=INTERNET:lou@example.fr");
        let after = changed(RICH, "addresses", 0, "BP 12\nBât. B\n2 rue de l'Exemple\n69002 Lyon\nRhône\nFrance");
        same_but(RICH, &after, "ADR;TYPE=HOME;LABEL=\"1 rue\":BP 12;Bât. B;1 rue de l\\'Exemple;Lyon;Rhône;69000;France", "ADR;TYPE=HOME:BP 12;Bât. B;2 rue de l'Exemple;Lyon;Rhône;69002;France");
        // Lines no longer as many as were shown: read as an address typed anew.
        let after = changed(RICH, "addresses", 0, "2 rue de l'Exemple\n69002 Lyon");
        assert!(after.contains(&"ADR;TYPE=HOME:;;2 rue de l'Exemple;Lyon;;69002;".to_string()), "{after:?}");
        // vCard 2.1's bare words.
        let after = changed(RICH21, "phones", 1, "+33 4 00 00 00 09");
        same_but(RICH21, &after, "TEL;WORK;FAX:+33 4 00 00 00 01", "TEL;WORK;FAX:+33 4 00 00 00 09");
        // 2.1's encoding of the old value goes with it: the new one is plain text (review 68 R68-N3);
        // its CHARSET stays, said as UTF-8, the new value's (review 70 R70-N3).
        let encoded = "BEGIN:VCARD\r\nVERSION:2.1\r\nFN:Lou\r\nADR;HOME;CHARSET=UTF-8;ENCODING=QUOTED-PRINTABLE:;;1 rue;Lyon;;69000;France\r\nTEL;WORK;QUOTED-PRINTABLE:+33 4 00 00 00 01\r\nEND:VCARD\r\n";
        let after = changed(encoded, "addresses", 0, "2 rue de l'Église\n69000 Lyon\nFrance");
        same_but(encoded, &after, "ADR;HOME;CHARSET=UTF-8;ENCODING=QUOTED-PRINTABLE:;;1 rue;Lyon;;69000;France", "ADR;HOME;CHARSET=UTF-8:;;2 rue de l'Église;Lyon;;69000;France");
        assert_eq!(charset_utf8("NOTE;CHARSET=ISO-8859-1"), "NOTE;CHARSET=UTF-8", "another charset said anew");
        assert_eq!(charset_utf8("item1.ADR;HOME;charset=\"utf-8\""), "item1.ADR;HOME;charset=\"utf-8\"", "UTF-8 kept as written");
        assert_eq!(charset_utf8("TEL;WORK"), "TEL;WORK", "none: none added");
        let after = changed(encoded, "phones", 0, "+33 4 00 00 00 09");
        same_but(encoded, &after, "TEL;WORK;QUOTED-PRINTABLE:+33 4 00 00 00 01", "TEL;WORK:+33 4 00 00 00 09");
        // Sent without `was` (an agent's update, an older card): a new line, with every TYPE word its label says.
        let mut phones = said(&card_fields(RICH4)["phones"]);
        phones[2]["value"] = "+33 6 00 00 00 09".into();
        let anew = lines::unfold(&with_field(RICH4, "phones", &phones).unwrap().unwrap());
        assert!(anew.contains(&"TEL;TYPE=CELL,WORK:+33 6 00 00 00 09".to_string()) && !anew.iter().any(|l| l.contains("+33 6 00 00 00 02")), "{anew:?}");
        // Two lines with one value: the second changed on the card is the second written.
        let twice = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:t\r\nFN:Lou\r\nTEL;TYPE=HOME;X-A=1:+33 4 00 00 00 00\r\nTEL;TYPE=WORK;PREF=1:+33 4 00 00 00 00\r\nEND:VCARD\r\n";
        let after = changed(twice, "phones", 1, "+33 4 00 00 00 09");
        same_but(twice, &after, "TEL;TYPE=WORK;PREF=1:+33 4 00 00 00 00", "TEL;TYPE=WORK;PREF=1:+33 4 00 00 00 09");
        assert!(after.contains(&"TEL;TYPE=HOME;X-A=1:+33 4 00 00 00 00".to_string()), "{after:?}");
        // The first of the two taken out on the card: the second's line stays, as it was (R66-N3).
        let mut phones = card_fields(twice)["phones"].clone();
        phones.as_array_mut().unwrap().remove(0);
        let after = lines::unfold(&with_field(twice, "phones", &phones).unwrap().unwrap());
        assert!(after.contains(&"TEL;TYPE=WORK;PREF=1:+33 4 00 00 00 00".to_string()) && !after.iter().any(|l| l.contains("X-A=1")), "{after:?}");
    }

    /// A side card read before another device changed its lines (review 68 R68-1): a phone's
    /// change come through the server while the card was open. Its list, sent with what it was
    /// read as (`WAS`, `AT`, `OF`, `WAS_LABEL`), is refused (`CHANGED_SINCE`), never written over
    /// that change: another line's value changed, a line added or taken out, a label changed, two
    /// lines of one value moved (R68-N1). Read again, the same change is written to its own line,
    /// the other device's line kept as it wrote it; a second change made before the card is read
    /// again pairs with the line as the first wrote it (ThingCard's `asWritten`); a list sent
    /// without what it was read as (an agent's) is still paired by its values.
    #[test]
    fn a_card_read_before_another_device_s_change_is_refused() {
        let card = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:s\r\nFN:Lou\r\nTEL;TYPE=CELL;PREF=1:+33 6 00 00 00 01\r\nitem1.TEL;TYPE=WORK;X-A=1:+33 4 00 00 00 02\r\nitem1.X-ABLabel:Bureau\r\nEND:VCARD\r\n";
        let stale = card_fields(card)["phones"].clone();
        let mut first = stale.clone();
        first[0]["value"] = "+33 6 00 00 00 09".into();
        let elsewhere = [
            ("another line's value", card.replace("+33 4 00 00 00 02", "+33 4 00 00 00 03")),
            ("a line added", card.replace("END:VCARD", "TEL;TYPE=HOME:+33 4 00 00 00 04\r\nEND:VCARD")),
            ("a line taken out", card.replace("item1.TEL;TYPE=WORK;X-A=1:+33 4 00 00 00 02\r\nitem1.X-ABLabel:Bureau\r\n", "")),
            ("its own line's value", card.replace("+33 6 00 00 00 01", "+33 6 00 00 00 05")),
            ("a label", card.replace("X-ABLabel:Bureau", "X-ABLabel:Atelier")),
            ("the lines moved", card.replace("TEL;TYPE=CELL;PREF=1:+33 6 00 00 00 01\r\n", "").replace("END:VCARD", "TEL;TYPE=CELL;PREF=1:+33 6 00 00 00 01\r\nEND:VCARD")),
        ];
        for (what, text) in &elsewhere {
            assert_eq!(with_field(text, "phones", &first), Err(CHANGED_SINCE.to_string()), "{what}");
            // Read again: the change goes to its own line alone, the other device's lines as it wrote them.
            let mut fresh = card_fields(text)["phones"].clone();
            let at = fresh.as_array().unwrap().iter().position(|e| e["label"] == "cell");
            let Some(at) = at else { continue };
            fresh[at]["value"] = "+33 6 00 00 00 09".into();
            let written = with_field(text, "phones", &fresh).unwrap().unwrap();
            let line = lines::unfold(text).into_iter().find(|l| l.starts_with("TEL;TYPE=CELL;PREF=1:")).unwrap();
            let expected: Vec<String> = lines::unfold(text).into_iter().map(|l| if l == line { "TEL;TYPE=CELL;PREF=1:+33 6 00 00 00 09".to_string() } else { l }).filter(|l| lines::name(l) != "REV").collect();
            assert_eq!(lines::unfold(&written).into_iter().filter(|l| lines::name(l) != "REV").collect::<Vec<_>>(), expected, "{what}: read again");
        }
        // Two lines of one value moved by another device (R68-N1): the second's change refused, not given to the first.
        let twice = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:t\r\nFN:Lou\r\nTEL;TYPE=HOME;X-A=1:+33 4 00 00 00 00\r\nTEL;TYPE=WORK;PREF=1:+33 4 00 00 00 00\r\nEND:VCARD\r\n";
        let mut second = card_fields(twice)["phones"].clone();
        second[1]["value"] = "+33 4 00 00 00 09".into();
        let moved = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:t\r\nFN:Lou\r\nTEL;TYPE=WORK;PREF=1:+33 4 00 00 00 00\r\nTEL;TYPE=HOME;X-A=1:+33 4 00 00 00 00\r\nEND:VCARD\r\n";
        assert_eq!(with_field(moved, "phones", &second), Err(CHANGED_SINCE.to_string()), "two lines of one value moved");
        // Nothing changed elsewhere: written, and a second change before the card is read again,
        // its entry told what the first wrote (as ThingCard does), pairs with that line.
        let once = with_field(card, "phones", &first).unwrap().unwrap();
        let mut again = first.clone();
        again[0][WAS] = "+33 6 00 00 00 09".into();
        again[1]["value"] = "+33 4 00 00 00 05".into();
        let twice_written = lines::unfold(&with_field(&once, "phones", &again).unwrap().unwrap());
        assert!(twice_written.contains(&"TEL;TYPE=CELL;PREF=1:+33 6 00 00 00 09".to_string()) && twice_written.contains(&"item1.TEL;TYPE=WORK;X-A=1:+33 4 00 00 00 05".to_string()) && twice_written.contains(&"item1.X-ABLabel:Bureau".to_string()), "{twice_written:?}");
        // An agent's list, without what it was read as: paired by its values, as before.
        let (_, changed) = &elsewhere[0];
        let mut agent = said(&card_fields(changed)["phones"]);
        agent[0]["value"] = "+33 6 00 00 00 09".into();
        assert!(with_field(changed, "phones", &agent).unwrap().is_some());
    }

    /// A list the card writes whole by value (web addresses, categories), sent with the list as
    /// it was read (`with_field_as_read`, reviews 70 R70-N7, 72 R72-N1): refused (`CHANGED_SINCE`),
    /// nothing written, when another device changed that list since (a line added, one changed,
    /// one taken out, their order); written when the text still says it, the read compared as
    /// the card reads it (spaces and empty lines aside, a category once whatever its case). An
    /// agent's write without the list as read, and every other field, as `with_field`.
    #[test]
    fn a_list_written_whole_is_refused_once_changed_elsewhere() {
        let card = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:w\r\nFN:Lou\r\nURL:https://example.org/a\r\nURL;TYPE=WORK:https://example.org/b\r\nCATEGORIES:Amis,Chorale\r\nEND:VCARD\r\n";
        let read = card_fields(card);
        let (urls, categories) = (read["urls"].clone(), read["categories"].clone());
        assert_eq!((urls.clone(), categories.clone()), (serde_json::json!(["https://example.org/a", "https://example.org/b"]), serde_json::json!(["Amis", "Chorale"])));
        let new_urls = serde_json::json!(["https://example.org/a", "https://example.org/b", "https://example.org/c"]);
        let new_categories = serde_json::json!(["Amis", "Chorale", "Voisins"]);
        // A write's lines, REV aside (it says the second of the write).
        let bare = |written: Result<Option<String>, String>| written.map(|text| text.map(|t| lines::unfold(&t).into_iter().filter(|l| lines::name(l) != "REV").collect::<Vec<_>>()));
        let elsewhere = [
            ("a web address added", card.replace("CATEGORIES", "URL:https://example.org/z\r\nCATEGORIES"), "urls"),
            ("a web address changed", card.replace("example.org/b", "example.org/z"), "urls"),
            ("a web address taken out", card.replace("URL:https://example.org/a\r\n", ""), "urls"),
            ("the web addresses' order", card.replace("URL:https://example.org/a\r\n", "").replace("CATEGORIES", "URL:https://example.org/a\r\nCATEGORIES"), "urls"),
            ("a category added", card.replace("Amis,Chorale", "Amis,Chorale,Club"), "categories"),
            ("a category taken out", card.replace("Amis,Chorale", "Chorale"), "categories"),
            ("a category renamed", card.replace("Amis,Chorale", "Famille,Chorale"), "categories"),
        ];
        for (what, text, field) in &elsewhere {
            let (sent, as_read) = if *field == "urls" { (&new_urls, &urls) } else { (&new_categories, &categories) };
            assert_eq!(with_field_as_read(text, field, sent, Some(as_read)), Err(CHANGED_SINCE.to_string()), "{what}");
            // Read again, the same list goes.
            let fresh = card_fields(text)[*field].clone();
            assert!(with_field_as_read(text, field, sent, Some(&fresh)).unwrap().is_some(), "{what}: read again");
            // An agent that gives no list as read: by value, as before.
            assert_eq!(bare(with_field_as_read(text, field, sent, None)), bare(with_field(text, field, sent)), "{what}: no list as read");
        }
        // Unchanged: written as `with_field` writes it, the read compared as the card reads it.
        for (field, sent, as_read) in [("urls", &new_urls, serde_json::json!([" https://example.org/a", "", "https://example.org/b "])), ("categories", &new_categories, serde_json::json!(["Amis", " Chorale", "chorale"]))] {
            let written = with_field_as_read(card, field, sent, Some(&as_read)).unwrap().unwrap();
            assert_eq!(bare(Ok(Some(written.clone()))), bare(with_field(card, field, sent)), "{field}");
            assert_eq!(card_fields(&written)[field], *sent, "{field} written");
            // The card's second change before it reads again, sent with the list as its first wrote it.
            let more = if field == "urls" { serde_json::json!(["https://example.org/a"]) } else { serde_json::json!(["Amis"]) };
            assert!(with_field_as_read(&written, field, &more, Some(sent)).unwrap().is_some(), "{field}: over its own write");
            assert_eq!(with_field_as_read(&written, field, &more, Some(&card_fields(card)[field])), Err(CHANGED_SINCE.to_string()), "{field}: never over its own write as read before it");
        }
        // Another field with a list as read: as `with_field`.
        assert_eq!(bare(with_field_as_read(card, "notes", &serde_json::json!("Un mot"), Some(&serde_json::json!("autre")))), bare(with_field(card, "notes", &serde_json::json!("Un mot"))));
        // Read masked (an agent's `get_contact`): compared with the file masked alike (R80-6).
        let signing = "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:m1\r\nFN:Lou\r\nURL:https://example.org/a\r\nURL:https://example.org/s?token=9fK2abcdEFGH1234\r\nEND:VCARD\r\n";
        let masked = serde_json::json!(["https://example.org/a", "[link hidden]"]);
        let hide = |l: &str| if l.contains("token=") { "[link hidden]".to_string() } else { l.to_string() };
        assert!(list_changed(signing, "urls", &masked), "unmasked, it differs");
        assert!(!list_changed_shown(signing, "urls", &masked, hide), "masked alike: the same");
        assert!(list_changed_shown(signing, "urls", &serde_json::json!(["https://example.org/a"]), hide), "a line fewer: changed");
    }

    /// An address changed on the card takes out what still said the old one (review 68 R68-3): a
    /// vCard 3.0 `LABEL` of its TYPE when it has no group, its group's `LABEL` when it has one, and
    /// its group's Apple country code once its country changed; another TYPE's label, the group's
    /// own label and every other line stay. An address taken out takes its `LABEL` with it.
    #[test]
    fn an_address_changed_takes_its_old_label_out() {
        let card = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:l3\r\nFN:Lou\r\nADR;TYPE=HOME:;;1 rue de l'Exemple;Lyon;;69000;France\r\nLABEL;TYPE=HOME:1 rue de l'Exemple\\n69000 Lyon\r\nADR;TYPE=WORK:;;2 place du Marché;Lyon;;69001;France\r\nLABEL;TYPE=WORK:2 place du Marché\r\nitem1.ADR;TYPE=HOME:;;3 quai;Paris;;75001;France\r\nitem1.LABEL:3 quai\r\nitem1.X-ABADR:fr\r\nitem1.X-ABLabel:Atelier\r\nEND:VCARD\r\n";
        let kept = |text: &str| lines::unfold(text).into_iter().filter(|l| lines::name(l) != "REV").collect::<Vec<_>>();
        let changed = |at: usize, value: &str| {
            let mut entries = card_fields(card)["addresses"].clone();
            entries[at]["value"] = value.into();
            kept(&with_field(card, "addresses", &entries).unwrap().unwrap())
        };
        let but = |from: &[&str], to: &[(&str, &str)]| {
            lines::unfold(card)
                .into_iter()
                .filter(|l| !from.contains(&l.as_str()))
                .map(|l| to.iter().find(|(a, _)| *a == l).map_or(l.clone(), |(_, b)| b.to_string()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            changed(0, "5 rue de l'Exemple\n69000 Lyon\nFrance"),
            but(&["LABEL;TYPE=HOME:1 rue de l'Exemple\\n69000 Lyon"], &[("ADR;TYPE=HOME:;;1 rue de l'Exemple;Lyon;;69000;France", "ADR;TYPE=HOME:;;5 rue de l'Exemple;Lyon;;69000;France")]),
            "no group: the LABEL of its TYPE out, the work one kept"
        );
        assert_eq!(changed(2, "4 quai\n75001 Paris\nFrance"), but(&["item1.LABEL:3 quai"], &[("item1.ADR;TYPE=HOME:;;3 quai;Paris;;75001;France", "item1.ADR;TYPE=HOME:;;4 quai;Paris;;75001;France")]), "its group's LABEL out, its country code and label kept");
        assert_eq!(
            changed(2, "3 quai\n1000 Bruxelles\nBelgique"),
            but(&["item1.LABEL:3 quai", "item1.X-ABADR:fr"], &[("item1.ADR;TYPE=HOME:;;3 quai;Paris;;75001;France", "item1.ADR;TYPE=HOME:;;3 quai;Bruxelles;;1000;Belgique")]),
            "another country: its country code out too"
        );
        let mut fewer = card_fields(card)["addresses"].clone();
        fewer.as_array_mut().unwrap().remove(1);
        assert_eq!(kept(&with_field(card, "addresses", &fewer).unwrap().unwrap()), but(&["ADR;TYPE=WORK:;;2 place du Marché;Lyon;;69001;France", "LABEL;TYPE=WORK:2 place du Marché"], &[]), "taken out with its label");
    }

    /// R70-3: two addresses of no group and one TYPE, each with its `LABEL`, paired as ez-vcard
    /// pairs them (the n-th `LABEL` of a TYPE set the n-th address's): a change of the second
    /// takes its own label out alone; a change of the first takes the first's out and gives it
    /// a label of its own, made from its parts, in the second's label's place, that label going
    /// to the end, so that each keeps its own (review 90 R90-2); the second taken out goes with
    /// its label alone; an address of `TYPE=HOME,PREF` is not given a `HOME` label.
    #[test]
    fn two_addresses_of_one_type_keep_each_its_label() {
        let card = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:l4\r\nFN:Lou\r\nADR;TYPE=HOME:;;1 rue A;Lyon;;69000;France\r\nLABEL;TYPE=HOME:1 rue A\\n69000 Lyon\r\nADR;TYPE=HOME:;;2 rue B;Lyon;;69002;France\r\nLABEL;TYPE=HOME:2 rue B\\n69002 Lyon\r\nADR;TYPE=HOME,PREF:;;3 rue C;Lyon;;69003;France\r\nEND:VCARD\r\n";
        let kept = |text: &str| lines::unfold(text).into_iter().filter(|l| lines::name(l) != "REV").collect::<Vec<_>>();
        let changed = |at: usize, value: &str| {
            let mut entries = card_fields(card)["addresses"].clone();
            entries[at]["value"] = value.into();
            kept(&with_field(card, "addresses", &entries).unwrap().unwrap())
        };
        let but = |from: &[&str], to: &[(&str, &str)]| {
            lines::unfold(card)
                .into_iter()
                .filter(|l| !from.contains(&l.as_str()))
                .map(|l| to.iter().find(|(a, _)| *a == l).map_or(l.clone(), |(_, b)| b.to_string()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            changed(1, "4 rue D\n69004 Lyon\nFrance"),
            but(&["LABEL;TYPE=HOME:2 rue B\\n69002 Lyon"], &[("ADR;TYPE=HOME:;;2 rue B;Lyon;;69002;France", "ADR;TYPE=HOME:;;4 rue D;Lyon;;69004;France")]),
            "the second's label alone"
        );
        // The first's street changed: its label out, its own in the second's label's place,
        // the second's at the end; no address line moves.
        let first = changed(0, "4 rue D\n69004 Lyon\nFrance");
        assert_eq!(
            first,
            [
                "BEGIN:VCARD",
                "VERSION:3.0",
                "UID:l4",
                "FN:Lou",
                "ADR;TYPE=HOME:;;4 rue D;Lyon;;69004;France",
                "ADR;TYPE=HOME:;;2 rue B;Lyon;;69002;France",
                "LABEL;TYPE=HOME:4 rue D\\n69004 Lyon\\nFrance",
                "ADR;TYPE=HOME,PREF:;;3 rue C;Lyon;;69003;France",
                "LABEL;TYPE=HOME:2 rue B\\n69002 Lyon",
                "END:VCARD",
            ]
            .map(str::to_string)
            .to_vec(),
            "the first's label out, its own in its place"
        );
        let at = |card: &[String], line: &str| card.iter().position(|l| l == line).unwrap();
        assert_eq!(label_given(&first, at(&first, "ADR;TYPE=HOME:;;4 rue D;Lyon;;69004;France")).map(|j| first[j].clone()), Some("LABEL;TYPE=HOME:4 rue D\\n69004 Lyon\\nFrance".to_string()), "the first gets its own");
        assert_eq!(label_given(&first, at(&first, "ADR;TYPE=HOME:;;2 rue B;Lyon;;69002;France")).map(|j| first[j].clone()), Some("LABEL;TYPE=HOME:2 rue B\\n69002 Lyon".to_string()), "the second keeps its own");
        assert_eq!(
            changed(2, "4 rue D\n69004 Lyon\nFrance"),
            but(&[], &[("ADR;TYPE=HOME,PREF:;;3 rue C;Lyon;;69003;France", "ADR;TYPE=HOME,PREF:;;4 rue D;Lyon;;69004;France")]),
            "a HOME,PREF address has no HOME label: both kept"
        );
        let mut fewer = card_fields(card)["addresses"].clone();
        fewer.as_array_mut().unwrap().remove(1);
        assert_eq!(kept(&with_field(card, "addresses", &fewer).unwrap().unwrap()), but(&["ADR;TYPE=HOME:;;2 rue B;Lyon;;69002;France", "LABEL;TYPE=HOME:2 rue B\\n69002 Lyon"], &[]), "taken out with its own label");
        // Its label alone changed (its TYPE, review 70 R70-N4): its own 3.0 `LABEL` goes, so that the
        // second HOME address keeps its own, never given the first's (ez-vcard pairs them by TYPE).
        let mut relabelled = card_fields(card)["addresses"].clone();
        relabelled[0]["label"] = "work".into();
        let after = kept(&with_field(card, "addresses", &relabelled).unwrap().unwrap());
        assert_eq!(after, but(&["LABEL;TYPE=HOME:1 rue A\\n69000 Lyon"], &[("ADR;TYPE=HOME:;;1 rue A;Lyon;;69000;France", "ADR;TYPE=WORK:;;1 rue A;Lyon;;69000;France")]), "the first's label out with its old TYPE");
        let second = after.iter().position(|l| l == "ADR;TYPE=HOME:;;2 rue B;Lyon;;69002;France").unwrap();
        assert_eq!(label_given(&after, second).map(|j| after[j].clone()), Some("LABEL;TYPE=HOME:2 rue B\\n69002 Lyon".to_string()), "the second keeps its own");
        // The person's own words keep its TYPE, so its label stays its own.
        relabelled[0]["label"] = "Atelier".into();
        let atelier = with_field(card, "addresses", &relabelled).unwrap().unwrap();
        let own = kept(&atelier);
        assert!(own.contains(&"LABEL;TYPE=HOME:1 rue A\\n69000 Lyon".to_string()), "{own:?}");
        // Sioul grouped it for those words; later given words vCard knows, taken out or given
        // another street, its label of no group goes all the same: ez-vcard reads no group
        // (review 80 R80-1).
        let second_keeps = |after: &[String], what: &str| {
            assert!(!after.contains(&"LABEL;TYPE=HOME:1 rue A\\n69000 Lyon".to_string()), "{what}: {after:?}");
            let second = after.iter().position(|l| l == "ADR;TYPE=HOME:;;2 rue B;Lyon;;69002;France").unwrap();
            assert_eq!(label_given(after, second).map(|j| after[j].clone()), Some("LABEL;TYPE=HOME:2 rue B\\n69002 Lyon".to_string()), "{what}: the second keeps its own");
        };
        let mut work = card_fields(&atelier)["addresses"].clone();
        assert_eq!(work[0]["label"], "Atelier");
        work[0]["label"] = "work".into();
        let grouped_work = kept(&with_field(&atelier, "addresses", &work).unwrap().unwrap());
        assert!(grouped_work.contains(&"item1.ADR;TYPE=WORK:;;1 rue A;Lyon;;69000;France".to_string()), "{grouped_work:?}");
        second_keeps(&grouped_work, "« Atelier » then « work »");
        let mut gone = card_fields(&atelier)["addresses"].clone();
        gone.as_array_mut().unwrap().remove(0);
        let grouped_gone = kept(&with_field(&atelier, "addresses", &gone).unwrap().unwrap());
        assert!(!grouped_gone.iter().any(|l| l.starts_with("item1.")), "{grouped_gone:?}");
        second_keeps(&grouped_gone, "« Atelier » taken out");
        let mut street = card_fields(&atelier)["addresses"].clone();
        street[0]["value"] = "4 rue D\n69004 Lyon\nFrance".into();
        let grouped_street = kept(&with_field(&atelier, "addresses", &street).unwrap().unwrap());
        assert!(grouped_street.contains(&"item1.ADR;TYPE=HOME:;;4 rue D;Lyon;;69004;France".to_string()), "{grouped_street:?}");
        // Its old street's label goes (R80-1), and it gets its own, made from its parts, in the
        // place of the second's label, which ez-vcard would give it (it pairs by TYPE and order,
        // never by group): the second keeps its own (review 90 R90-2).
        second_keeps(&grouped_street, "« Atelier » given another street");
        let first = grouped_street.iter().position(|l| l == "item1.ADR;TYPE=HOME:;;4 rue D;Lyon;;69004;France").unwrap();
        assert_eq!(label_given(&grouped_street, first).map(|j| grouped_street[j].clone()), Some("LABEL;TYPE=HOME:4 rue D\\n69004 Lyon\\nFrance".to_string()), "its own: {grouped_street:?}");
    }

    /// R80-8: an address given another TYPE, a later address of that TYPE having its 3.0
    /// `LABEL`, would take that label (ez-vcard gives the first `LABEL` of a TYPE to the first
    /// address of that TYPE with none yet): it gets its own label, made from its parts, in that
    /// label's place, and the labels of its TYPE after it go one place down, so that each address
    /// keeps its own once read back. No address line moves (R82-3), nor any other line.
    #[test]
    fn a_retyped_address_gets_its_own_label() {
        let kept = |text: &str| lines::unfold(text).into_iter().filter(|l| lines::name(l) != "REV").collect::<Vec<_>>();
        let addresses = |card: &[String]| card.iter().enumerate().filter(|(_, l)| lines::name(l) == "ADR").map(|(i, _)| i).collect::<Vec<_>>();
        let given = |card: &[String], i: usize| label_given(card, i).map(|j| card[j].clone());
        // WORK then HOME, the first said « home ».
        let card = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:l8\r\nFN:Lou\r\nADR;TYPE=WORK:;;1 rue A;Lyon;;69000;France\r\nLABEL;TYPE=WORK:1 rue A\\n69000 Lyon\r\nADR;TYPE=HOME:;;2 rue B;Lyon;;69002;France\r\nLABEL;TYPE=HOME:2 rue B\\n69002 Lyon\r\nEND:VCARD\r\n";
        let mut entries = card_fields(card)["addresses"].clone();
        entries[0]["label"] = "home".into();
        let written = with_field(card, "addresses", &entries).unwrap().unwrap();
        let after = kept(&written);
        let at = addresses(&after);
        assert_eq!(at.iter().map(|&i| after[i].clone()).collect::<Vec<_>>(), vec!["ADR;TYPE=HOME:;;1 rue A;Lyon;;69000;France".to_string(), "ADR;TYPE=HOME:;;2 rue B;Lyon;;69002;France".to_string()], "the addresses in their order: {after:?}");
        assert_eq!(given(&after, at[0]), Some("LABEL;TYPE=HOME:1 rue A\\n69000 Lyon\\nFrance".to_string()), "its own, from its parts: {after:?}");
        assert_eq!(given(&after, at[1]), Some("LABEL;TYPE=HOME:2 rue B\\n69002 Lyon".to_string()), "the second keeps its own: {after:?}");
        assert!(!after.iter().any(|l| l.starts_with("LABEL;TYPE=WORK")), "its old label gone: {after:?}");
        // Read back: both say « home » with their own streets, and the card reads as written
        // (nothing more to write).
        let read = card_fields(&written)["addresses"].clone();
        assert_eq!((read[0]["label"].clone(), read[0]["value"].clone(), read[1]["label"].clone(), read[1]["value"].clone()), (serde_json::json!("home"), serde_json::json!("1 rue A\n69000 Lyon\nFrance"), serde_json::json!("home"), serde_json::json!("2 rue B\n69002 Lyon\nFrance")));
        assert_eq!(with_field(&written, "addresses", &read).unwrap(), None, "read back, nothing to write");
        // Three: WORK, then two HOME with their labels; the first said « home »: each label of
        // HOME one place down, the last at the end, each address its own.
        let three = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:l9\r\nFN:Lou\r\nADR;TYPE=WORK:;;1 rue A;Lyon;;69000;France\r\nADR;TYPE=HOME:;;2 rue B;Lyon;;69002;France\r\nADR;TYPE=HOME:;;3 rue C;Lyon;;69003;France\r\nLABEL;TYPE=HOME:2 rue B\\n69002 Lyon\r\nNOTE:between\r\nLABEL;TYPE=HOME:3 rue C\\n69003 Lyon\r\nEND:VCARD\r\n";
        let mut entries = card_fields(three)["addresses"].clone();
        entries[0]["label"] = "home".into();
        let after = kept(&with_field(three, "addresses", &entries).unwrap().unwrap());
        let at = addresses(&after);
        assert_eq!(at, vec![4, 5, 6], "no address line moved: {after:?}");
        assert_eq!(after[8], "NOTE:between", "the other lines in their place: {after:?}");
        assert_eq!(given(&after, at[0]), Some("LABEL;TYPE=HOME:1 rue A\\n69000 Lyon\\nFrance".to_string()), "{after:?}");
        assert_eq!(given(&after, at[1]), Some("LABEL;TYPE=HOME:2 rue B\\n69002 Lyon".to_string()), "{after:?}");
        assert_eq!(given(&after, at[2]), Some("LABEL;TYPE=HOME:3 rue C\\n69003 Lyon".to_string()), "{after:?}");
        // A TYPE no later address has a label of: no label made.
        let mut work = card_fields(card)["addresses"].clone();
        work[1]["label"] = "work".into();
        let alone = kept(&with_field(card, "addresses", &work).unwrap().unwrap());
        assert!(!alone.iter().any(|l| l.contains("2 rue B\\n69002 Lyon\\nFrance")), "{alone:?}");
    }

    /// A label chosen on the side card is the person's choice (review 66 R66-N1): « work » chosen
    /// for `TYPE=WORK,HOME` takes HOME off, and a word of their own changed in its case alone is
    /// written; the same sent without `was` (an older reading) still changes nothing.
    #[test]
    fn a_label_chosen_on_the_card_is_written_as_chosen() {
        let mut phones = card_fields(RICH)["phones"].clone();
        phones[3]["label"] = "work".into();
        let work = lines::unfold(&with_field(RICH, "phones", &phones).unwrap().unwrap());
        assert!(work.contains(&"TEL;TYPE=WORK:+33 4 00 00 00 03".to_string()), "{work:?}");
        let mut emails = card_fields(RICH)["emails"].clone();
        emails[2]["label"] = "Club".into();
        let club = lines::unfold(&with_field(RICH, "emails", &emails).unwrap().unwrap());
        assert!(club.contains(&"item1.X-ABLabel:Club".to_string()) && club.contains(&"item1.EMAIL;TYPE=INTERNET:lou@example.com".to_string()), "{club:?}");
        assert_eq!(with_field(RICH, "emails", &said(&emails)).unwrap(), None, "case aside without `was`");
    }

    /// One field changed on the card: only its property's lines change (and REV); every other
    /// line byte for byte, in its place. A new name moves the name's parts that were Sioul's guess
    /// of the old one (`wanted_n`: RICH's N is « Lou Exemple »'s), as the form always did.
    #[test]
    fn a_field_changed_on_the_card_touches_only_its_property() {
        let read = card_fields(RICH);
        let before = lines::unfold(RICH);
        let changes: Vec<(&str, serde_json::Value, &[&str])> = vec![
            ("name", serde_json::json!("Lou Exemple-Martin"), &["FN", "N"]),
            ("org", serde_json::json!("Autre SARL"), &["ORG"]),
            ("title", serde_json::json!("Urbaniste"), &["TITLE"]),
            ("birthday", serde_json::json!("1984-05-12"), &["BDAY"]),
            ("notes", serde_json::json!("Un mot"), &["NOTE"]),
            ("urls", serde_json::json!(["https://example.org/lou", "https://example.net/"]), &["URL"]),
            ("categories", serde_json::json!(["Amis"]), &["CATEGORIES"]),
            ("kind", serde_json::json!("org"), &["X-ABSHOWAS"]),
        ];
        for (field, value, properties) in changes {
            let after = lines::unfold(&with_field(RICH, field, &value).unwrap().unwrap_or_else(|| panic!("{field} changes the card")));
            let others = |l: &Vec<String>| l.iter().filter(|x| !properties.contains(&lines::name(x).as_str()) && lines::name(x) != "REV").cloned().collect::<Vec<_>>();
            assert_eq!(others(&after), others(&before), "{field}: only its lines");
            assert_eq!(card_fields(&lines::fold(&after))[field], if field == "kind" { serde_json::json!("org") } else { value.clone() }, "{field} reads back");
            if field == "name" {
                assert!(after.contains(&"N:Exemple-Martin;Lou;Marie;Dr;".to_string()), "the name's parts follow: {after:?}");
            }
        }
        // Labelled lines: one value added, the others' lines as they were.
        let mut emails = read["emails"].as_array().unwrap().clone();
        emails.push(serde_json::json!({ "label": "work", "value": "new@example.org" }));
        let after = lines::unfold(&with_field(RICH, "emails", &serde_json::Value::Array(emails)).unwrap().unwrap());
        let others = |l: &Vec<String>| l.iter().filter(|x| lines::name(x) != "REV").cloned().collect::<Vec<_>>();
        let mut expected = others(&before);
        expected.insert(expected.len() - 1, "EMAIL;TYPE=INTERNET,WORK:new@example.org".into());
        assert_eq!(others(&after), expected);
    }

    /// A label in the person's own words is written as phones write one (Apple's grouped
    /// label), never erasing the TYPE the line had; read back as typed; a known word puts the
    /// TYPE back and takes the label out (review 57 R57-4).
    #[test]
    fn a_label_typed_is_kept_and_never_erases_its_type() {
        let card = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:l\r\nFN:Lou\r\nTEL;TYPE=WORK,VOICE;X-KEEP=1:+33 4 00 00 00 00\r\nitem1.EMAIL;TYPE=INTERNET:lou@example.org\r\nitem1.X-ABLabel:club\r\nEND:VCARD\r\n";
        let phones = serde_json::json!([{ "label": "Bureau", "value": "+33 4 00 00 00 00" }]);
        let typed = with_field(card, "phones", &phones).unwrap().unwrap();
        let typed_lines = lines::unfold(&typed);
        assert!(typed_lines.contains(&"item2.TEL;TYPE=WORK,VOICE;X-KEEP=1:+33 4 00 00 00 00".to_string()) && typed_lines.contains(&"item2.X-ABLabel:Bureau".to_string()), "{typed}");
        assert!(typed_lines.contains(&"item1.X-ABLabel:club".to_string()), "another group untouched: {typed}");
        assert_eq!(said(&card_fields(&typed)["phones"]), phones, "read back as typed");
        assert_eq!(with_field(&typed, "phones", &phones).unwrap(), None, "the same again: nothing");
        // Another word of its own: the label line alone changes.
        let atelier = with_field(&typed, "phones", &serde_json::json!([{ "label": "Atelier, Lyon", "value": "+33 4 00 00 00 00" }])).unwrap().unwrap();
        assert!(atelier.contains("item2.TEL;TYPE=WORK,VOICE;X-KEEP=1:+33 4 00 00 00 00\r\n") && atelier.contains("item2.X-ABLabel:Atelier\\, Lyon\r\n"), "{atelier}");
        // A word TYPE knows: its TYPE words replaced, VOICE and X-KEEP kept, the label line out.
        let home = with_field(&typed, "phones", &serde_json::json!([{ "label": "home", "value": "+33 4 00 00 00 00" }])).unwrap().unwrap();
        assert!(home.contains("item2.TEL;TYPE=VOICE,HOME;X-KEEP=1:+33 4 00 00 00 00\r\n") && !home.contains("item2.X-ABLabel"), "{home}");
        assert_eq!(card_fields(&home)["phones"][0]["label"], "home");
        // Unsaid: no word left that says what it is for.
        let none = with_field(&home, "phones", &serde_json::json!([{ "label": "", "value": "+33 4 00 00 00 00" }])).unwrap().unwrap();
        assert!(none.contains("item2.TEL;TYPE=VOICE;X-KEEP=1:+33 4 00 00 00 00\r\n"), "{none}");
        // The grouped label of its own words changed for a known one.
        let club = with_field(card, "emails", &serde_json::json!([{ "label": "work", "value": "lou@example.org" }])).unwrap().unwrap();
        assert!(club.contains("item1.EMAIL;TYPE=INTERNET,WORK:lou@example.org\r\n") && !club.contains("X-ABLabel"), "{club}");
        // A new line in the person's own words: a group of its own.
        let new = with_field(card, "phones", &serde_json::json!([{ "label": "work", "value": "+33 4 00 00 00 00" }, { "label": "Standard", "value": "+33 4 00 00 00 09" }])).unwrap().unwrap();
        assert!(new.contains("item2.TEL:+33 4 00 00 00 09\r\nitem2.X-ABLabel:Standard\r\n") && new.contains("TEL;TYPE=WORK,VOICE;X-KEEP=1:+33 4 00 00 00 00\r\n"), "{new}");
        assert_eq!(card_fields(&new)["phones"][1]["label"], "Standard");
    }

    /// A birthday without its year written as each version says it, read back the same, and
    /// a whole day as typed (the owner's decision of 25 December 2026, 1).
    #[test]
    fn a_birthday_without_its_year_is_written_in_its_version_s_way() {
        let three = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:b\r\nFN:Lou\r\nEND:VCARD\r\n";
        let written = with_field(three, "birthday", &serde_json::json!("--05-12")).unwrap().unwrap();
        assert!(written.contains("\r\nBDAY;X-APPLE-OMIT-YEAR=1604:1604-05-12\r\n"), "{written}");
        assert_eq!(card_fields(&written)["birthday"], "--05-12");
        assert_eq!(with_field(&written, "birthday", &serde_json::json!("--05-12")).unwrap(), None);
        let four = three.replace("VERSION:3.0", "VERSION:4.0");
        let written = with_field(&four, "birthday", &serde_json::json!("--05-12")).unwrap().unwrap();
        assert!(written.contains("\r\nBDAY:--0512\r\n"), "{written}");
        assert_eq!(card_fields(&written)["birthday"], "--05-12");
        let whole = with_field(&written, "birthday", &serde_json::json!("1984-05-12")).unwrap().unwrap();
        assert!(whole.contains("\r\nBDAY:1984-05-12\r\n") && !whole.contains("--0512"), "{whole}");
        let gone = with_field(&whole, "birthday", &serde_json::json!("")).unwrap().unwrap();
        assert!(!gone.contains("BDAY"), "{gone}");
    }

    /// The office mark taken off as `as_office` wrote it, in each of its three ways; a card
    /// not marked changes nothing (the owner's decision of 25 December 2026, 2).
    #[test]
    fn the_office_mark_taken_off() {
        let read = |text: &str| card_fields(text)["kind"].as_str().unwrap_or_default().to_string();
        let person = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:o\r\nFN:Jeanne Exemple\r\nN:Exemple;Jeanne;;;\r\nX-OTHER-APP:kept\r\nEND:VCARD\r\n";
        assert_eq!(not_office(person), None, "not marked");
        let by_org = as_office(person).unwrap();
        assert_eq!(read(&by_org), "org");
        let back = not_office(&by_org).unwrap();
        assert_eq!(read(&back), "");
        let kept = |t: &str| lines::unfold(t).into_iter().filter(|l| lines::name(l) != "REV").collect::<Vec<_>>();
        assert_eq!(kept(&back), kept(person), "its name in its organisation taken out");
        let at_work = person.replace("X-OTHER-APP:kept", "ORG:Exemple SARL");
        let shown = as_office(&at_work).unwrap();
        assert_eq!(kept(&not_office(&shown).unwrap()), kept(&at_work), "Apple's mark out, its organisation kept");
        // vCard 4.0 says it outright: KIND:individual, its organisation and its name line as written (review 66 R66-5).
        let four = "BEGIN:VCARD\r\nVERSION:4.0\r\nKIND:org\r\nFN:Cabinet Exemple\r\nORG:Cabinet Exemple\r\nN:;;;;\r\nEND:VCARD\r\n";
        let back = not_office(four).unwrap();
        assert_eq!(kept(&back), kept(&four.replace("KIND:org", "KIND:individual")), "{back}");
        assert_eq!(read(&back), "");
        assert_eq!(with_field(four, "kind", &serde_json::json!("")).unwrap().map(|t| read(&t)), Some(String::new()));
        assert_eq!(with_field(&back, "kind", &serde_json::json!("")).unwrap(), None, "unmarked already");
        let again = as_office(&back).unwrap();
        assert_eq!((read(&again), kept(&again)), ("org".to_string(), kept(four)), "marked again: as it was");
        // A 4.0 card read as an organisation's by its organisation alone: KIND:individual added.
        let nextcloud = "BEGIN:VCARD\r\nVERSION:4.0\r\nFN:Cabinet Exemple\r\nORG:Cabinet Exemple\r\nEND:VCARD\r\n";
        assert_eq!(read(nextcloud), "org");
        let back = not_office(nextcloud).unwrap();
        assert_eq!(kept(&back), kept(&nextcloud.replace("END:VCARD", "KIND:individual\r\nEND:VCARD")), "{back}");
        assert_eq!(read(&back), "");
        // A 3.0 card with no name to guess its parts from: nothing written, rather than REV alone (R66-N4).
        assert_eq!(not_office("BEGIN:VCARD\r\nVERSION:3.0\r\nN:;;;;\r\nORG:Cabinet\r\nEND:VCARD\r\n"), None);
        // A 3.0 card with vCard 4.0's `KIND:individual` (review 68 R68-N2): marked once, its KIND out
        // with Apple's mark in, a second press writing nothing; taken off as any 3.0 card's.
        let older = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:k\r\nKIND:individual\r\nFN:Jeanne Exemple\r\nN:Exemple;Jeanne;;;\r\nORG:Exemple SARL\r\nEND:VCARD\r\n";
        let marked = as_office(older).unwrap();
        assert_eq!(read(&marked), "org", "{marked}");
        assert_eq!(kept(&marked), kept(&older.replace("KIND:individual\r\n", "").replace("END:VCARD", "X-ABShowAs:COMPANY\r\nEND:VCARD")), "{marked}");
        assert_eq!(as_office(&marked), None, "marked already: never a second X-ABShowAs");
        let back = not_office(&marked).unwrap();
        assert_eq!((read(&back), kept(&back)), (String::new(), kept(&older.replace("KIND:individual\r\n", ""))), "{back}");
    }
}
