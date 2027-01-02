// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The signature of an address you write from (docs/client.md, "Your
//! signature"): its words, links, a photo and a logo, all kept with the
//! account (`config::Account`). It is a block drawn below your text when the
//! message is built (`compose::build_with`), from the address it leaves
//! from, never typed in the draft: a draft only says that it goes there
//! (`Draft::signature_below`).
//!
//! The pictures are files of Sioul's own, in `<data>/signatures/`, each
//! named by its content (`Picture::name`), so that two devices never write
//! one name with two pictures; they travel with the settings. They leave as
//! parts of the message (`cid:`), never as an address to fetch.

pub mod pictures;

use crate::compose::{Draft, DraftKind, SIGNATURE_LINE, escape_attribute, mail_html, mail_text};
use crate::config::Account;
use base64::Engine as _;
use sha2::Digest as _;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What a kept picture weighs at most, in bytes.
pub const HEAVIEST: usize = 32 * 1024;
/// The most a picture in a message's text weighs (`textpictures`).
pub const HEAVIEST_IN_TEXT: usize = 300 * 1024;
/// The folder of the kept pictures, in the data folder.
pub const FOLDER: &str = "signatures";
/// The links a signature holds at most, and a label's letters.
pub const MOST_LINKS: usize = 12;
const LONGEST_LABEL: usize = 80;

/// Where a picture goes in the signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Beside the words.
    Photo,
    /// Below them.
    Logo,
    /// In a message's text (`textpictures`), never in a signature.
    Text,
}

impl Place {
    pub fn parse(name: &str) -> Option<Place> {
        match name {
            "photo" => Some(Place::Photo),
            "logo" => Some(Place::Logo),
            _ => None,
        }
    }

    /// The widest and the tallest it is drawn, in a page's pixels.
    pub fn drawn(self) -> (u32, u32) {
        match self {
            Place::Photo => (96, 96),
            Place::Logo => (200, 72),
            Place::Text => (640, 640),
        }
    }

    /// The most it weighs, in bytes.
    pub fn heaviest(self) -> usize {
        if self == Place::Text { HEAVIEST_IN_TEXT } else { HEAVIEST }
    }
}

/// A picture of a signature, as it is kept and sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub bytes: Vec<u8>,
    /// "jpg" or "png".
    pub extension: &'static str,
}

impl Picture {
    fn new(bytes: Vec<u8>, extension: &'static str) -> Picture {
        Picture { bytes, extension }
    }

    /// Its file's name: the first sixteen figures of its bytes' SHA-256.
    pub fn name(&self) -> String {
        let digest = sha2::Sha256::digest(&self.bytes);
        let figures: String = digest.iter().take(8).map(|b| format!("{b:02x}")).collect();
        format!("{figures}.{}", self.extension)
    }

    /// Its content type.
    pub fn kind(&self) -> &'static str {
        if self.extension == "png" { "image/png" } else { "image/jpeg" }
    }

    /// The width and height it is drawn at in its place, its proportions kept, never enlarged.
    pub fn drawn_at(&self, place: Place) -> Option<(u32, u32)> {
        let (width, height) = crate::notes::picture_size(&self.bytes).filter(|(w, h)| *w > 0 && *h > 0)?;
        let (widest, tallest) = place.drawn();
        let scale = (f64::from(widest) / f64::from(width)).min(f64::from(tallest) / f64::from(height)).min(1.0);
        let side = |n: u32| ((f64::from(n) * scale).round() as u32).max(1);
        Some((side(width), side(height)))
    }

    /// As a form or the preview shows it: "data:image/png;base64,…".
    pub fn data_url(&self) -> String {
        format!("data:{};base64,{}", self.kind(), base64::engine::general_purpose::STANDARD.encode(&self.bytes))
    }

    /// A picture this Sioul made (`pictures`), given back by the form as it
    /// was given (`data_url`): none for anything else.
    pub fn from_data_url(text: &str) -> Option<Picture> {
        let (_, coded) = text.split_once(";base64,")?;
        Picture::made_here(base64::engine::general_purpose::STANDARD.decode(coded.trim()).ok()?, HEAVIEST)
    }

    pub(crate) fn made_here(bytes: Vec<u8>, heaviest: usize) -> Option<Picture> {
        let extension = match crate::notes::picture_type(&bytes)? {
            "image/png" => "png",
            "image/jpeg" => "jpg",
            _ => return None,
        };
        (bytes.len() <= heaviest).then(|| Picture::new(bytes, extension))
    }
}

/// The folder of the kept pictures.
pub fn folder() -> PathBuf {
    crate::config::data_dir().join(FOLDER)
}

/// Whether `name` is one `Picture::name` gives: never a path.
pub fn is_name(name: &str) -> bool {
    name.split_once('.').is_some_and(|(figures, extension)| figures.len() == 16 && figures.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) && matches!(extension, "jpg" | "png"))
}

/// Keeps a picture in `folder`; its name.
pub fn keep(folder: &Path, picture: &Picture) -> Result<String, String> {
    let name = picture.name();
    let path = folder.join(&name);
    if kept(folder, &name).is_none() {
        crate::files::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        crate::filelock::replace(&path, &picture.bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(name)
}

/// The kept picture of this name; none when it has not reached this device,
/// or is not the one its name says.
pub fn kept(folder: &Path, name: &str) -> Option<Picture> {
    if !is_name(name) {
        return None;
    }
    Picture::made_here(crate::files::read(folder.join(name)).ok()?, HEAVIEST).filter(|picture| picture.name() == name)
}

/// How long a picture no account names stays: an Undo, or another device
/// that has not heard yet, may name it again.
pub const UNNAMED_FOR: i64 = 30 * 24 * 3600;
/// A device that did not look for this long was away: the settings it has may be old, and the
/// pictures they name no more may be named again elsewhere. Their time begins anew.
const AWAY_FOR: i64 = 3 * 24 * 3600;
/// When it last looked, beside the pictures' names in `unnamed_file`; written at most once an hour.
const LOOKED: &str = "looked";
const LOOKED_EVERY: i64 = 3600;

/// Where a device keeps since when it finds each picture of `folder` named by no account.
pub fn unnamed_file() -> PathBuf {
    crate::config::state_dir().join("signatures-unnamed.json")
}

/// Removes from `folder` the pictures that this device found named by no
/// account for `UNNAMED_FOR`, as kept in `unnamed`; at `now`, in seconds.
/// The one place a picture goes: never at Save, where another device's
/// setting could still name it. Where the sharing is on, its caller looks only
/// after an exchange that went through: a picture taken out here is taken out on every device.
pub fn tidy(folder: &Path, unnamed: &Path, accounts: &[Account], now: i64) -> Result<(), String> {
    let Ok(entries) = crate::files::read_dir(folder) else { return Ok(()) };
    let named = |name: &String| accounts.iter().any(|a| a.signature_photo.as_ref() == Some(name) || a.signature_logo.as_ref() == Some(name));
    let mut before: BTreeMap<String, i64> = crate::files::read_to_string(unnamed).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    let looked = before.remove(LOOKED).unwrap_or(0);
    let away = now - looked > AWAY_FOR;
    let mut since = BTreeMap::new();
    for name in entries.filter_map(Result::ok).filter_map(|e| e.file_name().into_string().ok()).filter(|name| is_name(name) && !named(name)) {
        // A clock set back never makes it wait longer than from now.
        let first = before.get(&name).copied().filter(|_| !away).unwrap_or(now).min(now);
        if now - first < UNNAMED_FOR {
            since.insert(name, first);
        } else if crate::files::remove_file(folder.join(&name)).is_err() {
            since.insert(name, first);
        }
    }
    if since == before && (since.is_empty() || (0..LOOKED_EVERY).contains(&(now - looked))) {
        return Ok(());
    }
    if !since.is_empty() {
        since.insert(LOOKED.to_string(), now);
    }
    let text = serde_json::to_string(&since).map_err(|e| e.to_string())?;
    crate::filelock::replace(unnamed, text.as_bytes()).map_err(|e| format!("{}: {e}", unnamed.display()))
}

/// A signature's forms typed in a text: its words and links
/// (`Block::typed`), then its words alone, as a draft written before links
/// were added holds it.
fn typed_forms(account: &Account) -> Vec<String> {
    let words = account.signature.as_deref().unwrap_or("").trim().to_string();
    let links = links_of(account);
    let whole = Block { words: words.clone(), links, ..Block::default() }.typed();
    let mut forms = vec![whole];
    if !forms.contains(&words) {
        forms.push(words);
    }
    forms.retain(|form| !form.is_empty());
    forms
}

/// `account`'s signature as `body` ends with it, on lines of its own; else as it would be typed now.
pub fn typed_in(body: &str, account: &Account) -> String {
    typed_at_the_end(body, account).map(|(_, form)| form).or_else(|| typed_forms(account).into_iter().next()).unwrap_or_default()
}

/// Whether `body` ends with `account`'s signature already, on lines of its
/// own: an invoice's mail closes with your name, an agent may have signed.
pub fn closes(body: &str, account: &Account) -> bool {
    typed_at_the_end(body, account).is_some()
}

/// What `body` says before the signature it ends with, and that signature as it is typed there.
fn typed_at_the_end<'a>(body: &'a str, account: &Account) -> Option<(&'a str, String)> {
    let body = body.trim_end();
    typed_forms(account).into_iter().find_map(|form| {
        let before = body.strip_suffix(form.as_str()).filter(|before| before.is_empty() || before.ends_with('\n'))?;
        Some((before, form))
    })
}

/// A message Sioul writes for you (a task's, an invoice's, an agent's), its
/// text written: the signature of `account`, the one it leaves from, goes
/// below the text. A text signed already, all said, gets none there; one
/// signed with the words alone, the links or the pictures left to say, gives
/// those words to the whole signature below, so that none is said twice. A
/// name alone on the last line closes the text only under "-- ", a blank line
/// or a closing (`closes_here`): else it may be a list's last name.
pub fn sign_below(draft: &mut Draft, account: Option<&Account>) {
    draft.signature_below = true;
    let Some(account) = account else { return };
    let Some((before, form)) = typed_at_the_end(&draft.body, account) else { return };
    let pictures = [&account.signature_photo, &account.signature_logo].into_iter().flatten().any(|name| !name.trim().is_empty());
    let pictured = pictures && Block { in_replies: account.signature_pictures_in_replies, ..Block::default() }.pictured(draft);
    if !pictured && typed_forms(account).first() == Some(&form) {
        draft.signature_below = false;
        return;
    }
    let closing = before.trim().is_empty() || before.lines().next_back().is_some_and(|line| line.trim().is_empty()) || before.trim_end_matches('\n').lines().next_back().is_some_and(closes_here);
    if !form.contains('\n') && !closing {
        return;
    }
    let before = before.trim_end_matches('\n');
    draft.body = before.strip_suffix(SIGNATURE_LINE).filter(|b| b.is_empty() || b.ends_with('\n')).unwrap_or(before).trim_end().to_string();
}

/// Closings written without a comma.
const CLOSINGS: [&str; 16] = ["cordialement", "bien cordialement", "cordialement vôtre", "bien à vous", "sincèrement", "respectueusement", "merci", "merci d’avance", "regards", "kind regards", "best regards", "warm regards", "best wishes", "sincerely", "yours sincerely", "thank you"];

/// Whether a name on the line below `line` signs the text: "-- ", a comma at its end, or a closing.
fn closes_here(line: &str) -> bool {
    let words = line.trim().trim_end_matches(['.', '!']).trim_end().replace('\'', "’").to_lowercase();
    line == SIGNATURE_LINE || words.ends_with(',') || CLOSINGS.contains(&words.as_str())
}

fn links_of(account: &Account) -> Vec<Link> {
    account.signature_links.iter().filter_map(|l| Link::read(l)).take(MOST_LINKS).collect()
}

/// A link of a signature: its words and where it leads.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Link {
    #[serde(default)]
    pub label: String,
    pub address: String,
}

impl Link {
    /// The link of an address typed, its label the one given, else the one
    /// found from the address; none when the address leads nowhere a
    /// signature may lead (`address_of`).
    pub fn of(label: &str, address: &str) -> Option<Link> {
        let address = address_of(address)?;
        let label: String = label.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !matches!(c, '<' | '>') && !c.is_control()).take(LONGEST_LABEL).collect();
        let label = if label.trim().is_empty() { label_of(&address) } else { label.trim().to_string() };
        Some(Link { label, address })
    }

    /// The link the settings hold, "Site <https://example.org>", or an address alone.
    pub fn read(text: &str) -> Option<Link> {
        let text = text.trim();
        match text.strip_suffix('>').and_then(|t| t.rsplit_once('<')) {
            Some((label, address)) => Link::of(label, address),
            None => Link::of("", text),
        }
    }

    /// As the settings hold it.
    pub fn written(&self) -> String {
        format!("{} <{}>", self.label, self.address)
    }
}

/// The address a typed one means: a web address (`https://` added to a bare
/// host), a mail address, a phone number; none for anything else.
pub fn address_of(typed: &str) -> Option<String> {
    let typed = typed.trim();
    if typed.is_empty() || typed.chars().any(|c| c.is_control() || matches!(c, '<' | '>' | '"' | '\\')) {
        return None;
    }
    let phone = |number: &str| -> Option<String> {
        let digits: String = number.chars().filter(|c| c.is_ascii_digit() || *c == '+').collect();
        let written = number.chars().all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | '(' | ')') || c.is_whitespace());
        (written && digits.trim_start_matches('+').len() >= 3 && digits.rfind('+').is_none_or(|at| at == 0)).then(|| format!("tel:{digits}"))
    };
    let lower = typed.to_ascii_lowercase();
    if let Some(number) = lower.strip_prefix("tel:") {
        return phone(number);
    }
    if let Some(number) = phone(typed) {
        return Some(number);
    }
    if typed.contains(char::is_whitespace) {
        return None;
    }
    if lower.starts_with("mailto:") {
        let to = &typed["mailto:".len()..];
        return to.split('?').next().and_then(crate::compose::address_of).map(|_| format!("mailto:{to}"));
    }
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return web_host(typed).map(|_| typed.to_string());
    }
    if !typed.contains('/') && typed.contains('@') {
        return crate::compose::address_of(typed).map(|address| format!("mailto:{address}"));
    }
    // Another scheme ("javascript:", "file:", "c:") is never one; "example.org:8443/" is a host's.
    let host = typed.split(['/', '?', '#']).next().unwrap_or("");
    let bare = match host.split_once(':') {
        Some((host, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => host,
        Some(_) => return None,
        None => host,
    };
    let named = bare.contains('.') && !bare.starts_with('.') && !bare.ends_with('.');
    named.then(|| format!("https://{typed}")).filter(|address| web_host(address).is_some())
}

/// A web address's host, when it has one.
fn web_host(address: &str) -> Option<String> {
    let host = crate::sites::host_of(address);
    (!host.is_empty() && !host.contains("..")).then_some(host)
}

/// The words of a link whose label was left empty: the brand's name when
/// Sioul knows the site, else its host; a mail address or a number itself.
pub fn label_of(address: &str) -> String {
    if let Some(rest) = address.strip_prefix("mailto:").or_else(|| address.strip_prefix("tel:")) {
        return rest.split('?').next().unwrap_or(rest).to_string();
    }
    let host = crate::sites::host_of(address);
    let brand = crate::brands::shipped().brands.iter().find(|b| b.domains.iter().any(|d| host == d.domain || host.strip_suffix(d.domain.as_str()).is_some_and(|rest| rest.ends_with('.'))));
    match brand.and_then(|b| b.claim_names.first()) {
        Some(name) => name.clone(),
        None => host.strip_prefix("www.").map(str::to_string).unwrap_or(host),
    }
}

/// An address's signature, ready to be drawn.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Block {
    /// Its words, in Markdown.
    pub words: String,
    pub links: Vec<Link>,
    pub photo: Option<Picture>,
    pub logo: Option<Picture>,
    /// Its pictures go with replies too.
    pub in_replies: bool,
    /// A picture the account names is not on this device yet.
    pub missing: bool,
}

/// A signature as it leaves with one message.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Leaving {
    pub text: String,
    pub html: String,
    /// The pictures its HTML names, each with its Content-ID.
    pub pictures: Vec<(String, Picture)>,
}

impl Block {
    /// The signature of `account`, its pictures read from Sioul's files.
    pub fn of(account: &Account) -> Block {
        Block::from_folder(account, &folder())
    }

    /// The same, its pictures read from `folder`.
    pub fn from_folder(account: &Account, folder: &Path) -> Block {
        let named = |name: &Option<String>| name.as_deref().map(str::trim).filter(|n| !n.is_empty()).map(|n| kept(folder, n));
        let (photo, logo) = (named(&account.signature_photo), named(&account.signature_logo));
        Block {
            words: account.signature.as_deref().unwrap_or("").trim().to_string(),
            links: links_of(account),
            missing: matches!(photo, Some(None)) || matches!(logo, Some(None)),
            photo: photo.flatten(),
            logo: logo.flatten(),
            in_replies: account.signature_pictures_in_replies,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty() && self.links.is_empty() && self.photo.is_none() && self.logo.is_none()
    }

    /// What the writing window says of `account`'s signature for `draft`,
    /// no picture read: whether it adds anything below the text, and whether
    /// a picture it should carry has not reached `folder` yet.
    pub fn told(account: &Account, folder: &Path, draft: &Draft) -> (bool, bool) {
        let block = Block { in_replies: account.signature_pictures_in_replies, ..Block::default() };
        let pictures: Vec<&str> = [&account.signature_photo, &account.signature_logo].into_iter().flatten().map(|n| n.trim()).filter(|n| !n.is_empty() && block.pictured(draft)).collect();
        let missing = pictures.iter().any(|name| !is_name(name) || crate::files::metadata(folder.join(name)).is_err());
        (!pictures.is_empty() || !typed_forms(account).is_empty(), missing)
    }

    /// Whether its pictures go with this draft: a new message and a forward
    /// carry them, a reply when the account says so; never a message Sioul
    /// sends itself, an invitation or its cancellation.
    pub fn pictured(&self, draft: &Draft) -> bool {
        let answers = matches!(draft.kind, DraftKind::Reply | DraftKind::ReplyAll);
        !draft.outbox && draft.calendar.is_none() && (!answers || self.in_replies)
    }

    /// What it adds to `draft`, `stamp` making its pictures' Content-IDs
    /// this message's own; none when it adds nothing.
    pub(crate) fn leaving(&self, draft: &Draft, stamp: &str) -> Option<Leaving> {
        if !draft.signature_below {
            return None;
        }
        let mut pictures = Vec::new();
        let html = self.html(self.pictured(draft), &mut |picture| {
            let id = format!("signature-{}.{stamp}", pictures.len() + 1);
            pictures.push((id.clone(), picture.clone()));
            format!("cid:{id}")
        });
        let text = self.text();
        (!html.is_empty() || !text.is_empty()).then_some(Leaving { text, html, pictures })
    }

    /// As the form and the writing window's preview draw it, its pictures written in.
    pub fn preview(&self, pictured: bool) -> String {
        self.html(pictured, &mut |picture| picture.data_url())
    }

    /// Its words and links as they are typed in a text, in Markdown, for
    /// « Write it in the text » (`Draft::signature_swapped` puts them there).
    pub fn typed(&self) -> String {
        let links = self.links.iter().map(Link::written);
        Some(self.words.clone()).filter(|w| !w.is_empty()).into_iter().chain(links).collect::<Vec<_>>().join("\n")
    }

    /// Its plain version: the line "-- ", its words as typed, then each link
    /// with its address written out; "" when there is nothing to say.
    fn text(&self) -> String {
        let mut lines = Vec::new();
        if !self.words.is_empty() {
            lines.push(mail_text(&self.words).trim_end().to_string());
        }
        lines.extend(self.links.iter().map(Link::written));
        if lines.is_empty() { String::new() } else { format!("{SIGNATURE_LINE}\n{}", lines.join("\n")) }
    }

    /// Its HTML: the words, the links on one line and the logo, beside the
    /// photo in a layout table, which Outlook's drawing (Word's) needs to
    /// put two things side by side. `source` gives each picture's address.
    fn html(&self, pictured: bool, source: &mut dyn FnMut(&Picture) -> String) -> String {
        let mut image = |picture: &Option<Picture>, place: Place| -> String {
            let Some((picture, (width, height))) = picture.as_ref().filter(|_| pictured).and_then(|p| Some((p, p.drawn_at(place)?))) else { return String::new() };
            format!("<img src=\"{}\" width=\"{width}\" height=\"{height}\" alt=\"\">", escape_attribute(&source(picture)))
        };
        let photo = image(&self.photo, Place::Photo);
        let logo = image(&self.logo, Place::Logo);
        let mut words = if self.words.is_empty() { String::new() } else { mail_html(&self.words) };
        if !self.links.is_empty() {
            let links: Vec<String> = self.links.iter().map(|l| format!("<a href=\"{}\">{}</a>", escape_attribute(&l.address), escape_attribute(&l.label))).collect();
            words.push_str(&format!("<p>{}</p>\n", links.join(" · ")));
        }
        if !logo.is_empty() {
            words.push_str(&format!("<p>{logo}</p>\n"));
        }
        match (photo.is_empty(), words.is_empty()) {
            (true, true) => String::new(),
            (true, false) => format!("<div style=\"margin-top:16px\">\n{words}</div>\n"),
            (false, _) => format!(
                "<table role=\"presentation\" border=\"0\" cellpadding=\"0\" cellspacing=\"0\" style=\"margin-top:16px\"><tr><td valign=\"top\" style=\"padding-right:12px\">{photo}</td><td valign=\"top\">{words}</td></tr></table>\n"
            ),
        }
    }
}

#[cfg(test)]
mod tests;
