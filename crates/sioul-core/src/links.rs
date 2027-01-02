// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Links between everything: mail, tasks, events, contacts, notes, drafts,
//! budget lines and projects.
//!
//! Each link lives in the thing that makes it, in that thing's own format,
//! wherever one can: in a task or an event (LINK, RELATED-TO, CONTACT, REFID:
//! CalDAV carries them to every device and other applications keep them), in
//! a note (a Markdown link or its front matter), in a draft (its `links`), in
//! a budget line (its `links`). What none of them can hold goes in a small
//! local file, `links.toml`: a message is never changed, a shared calendar may
//! be read-only. This module gathers both directions: what a thing points at,
//! and what points at it.
//!
//! Things are named by addresses, one scheme per kind:
//! - a message: `mid:<Message-ID>` (RFC 2392); one without a Message-ID,
//!   `sioul:mail/<account>/<digest>` (`mailfind`: the same on every device);
//! - a task, an event, a contact: `sioul:task/<UID>`, `sioul:event/<UID>`, `sioul:contact/<UID>`;
//! - a note: `sioul:note/<path in the notes folder>`;
//! - a draft: `sioul:draft/<id>`; a paper: `sioul:paper/<id>`;
//! - a person your admin is done for: `sioul:person/<id>` (`persons`; you, `sioul:person/me`);
//! - a contract: `sioul:contract/<id>`; a paper letter: `sioul:letter/<id>`;
//!   an invoice you issued: `sioul:invoice/<number>` (the unified agenda,
//!   part 4: each date asked opens the card of what it belongs to by them);
//! - a project: `sioul:project/<id>`; one written before the name changed,
//!   `sioul:case/<id>`, still reads as the same project, and always will;
//! - a budget line: `sioul:budget/<budget>/<position in the file>`;
//! - a money movement: `sioul:movement/<its id, or a source's key>` (`movements`);
//! - a call of a phone: `sioul:call/<phone>:<start in ms>-<in|out>` (`calls::address`:
//!   the phone that had it, by its name in the sharing, when it began and which
//!   way, as its history gives it once: the same on every device, and never a number);
//! - anything else: its URL.

use crate::agenda::EventRef;
use crate::projects::Project;
use crate::compose::Draft;
use crate::contacts::Contact;
use crate::mailindex::{MailIndex, bare_id};
use crate::notes::{self, Vault};
use crate::tasks::Task;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// What a link points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Task,
    Event,
    Mail,
    Draft,
    Note,
    Contact,
    /// A person your admin is done for (`persons`): a child, a parent you help, a partner, you.
    Person,
    Budget,
    Project,
    Paper,
    Contract,
    Letter,
    Invoice,
    /// A money movement (`movements`): a payment out or in, once, with everything that tells of it.
    Movement,
    /// A client, or a part of its file (`clients`): `sioul:client/<id>[/…]`.
    Client,
    /// A site kept in Sioul's Sites: a bank, a tax office, a chat.
    Site,
    /// A call of one of your phones (`calls::Object`): who, when, how long, which way.
    Call,
    /// A bookmark (`bookmarks`): a web address or a file kept as knowledge about the world.
    Bookmark,
    /// A supply (`supplies`): something you keep a stock of, `sioul:supply/<id>`.
    Supply,
    /// A text of one of your phones (`texts::Text`): `sioul:text/<fingerprint>`
    /// (`text_uri`), the same on every phone and computer, no number and no
    /// words in it.
    Text,
    Web,
    File,
    Other,
}

/// Every kind of thing Sioul knows and ties, in `chain::KINDS`' order,
/// without what lies outside it (a web page, a file, any other link): the
/// kinds "Link to…" offers, and "Add" offers among (ThingActions.qml). The
/// one list: a kind declared later in `Kind` and `chain::KINDS` is offered
/// on every card with no change to any of them.
pub fn object_kinds() -> impl Iterator<Item = Kind> {
    crate::chain::KINDS.into_iter().filter(|k| !matches!(k, Kind::Web | Kind::File | Kind::Other))
}

/// The kind of thing an address names.
/// A tie to a task or an event this person does not have is kept in its
/// file and shown nowhere (shared ties A3, rule 2): a line written by someone
/// who shares a list, naming a thing of theirs alone. Never removed.
fn hide_absent(mut out: Vec<Related>) -> Vec<Related> {
    out.retain(|r| r.found || !matches!(r.kind, Kind::Task | Kind::Event));
    out
}

pub fn kind_of(uri: &str) -> Kind {
    if uri.starts_with("mid:") {
        return Kind::Mail;
    }
    if let Some(rest) = uri.strip_prefix("sioul:") {
        return match rest.split('/').next().unwrap_or("") {
            "task" => Kind::Task,
            "event" => Kind::Event,
            "contact" => Kind::Contact,
            "person" => Kind::Person,
            "note" => Kind::Note,
            "draft" => Kind::Draft,
            "budget" => Kind::Budget,
            // A project's address as Sioul wrote it before the name changed.
            "project" | "case" => Kind::Project,
            "paper" => Kind::Paper,
            "contract" => Kind::Contract,
            "letter" => Kind::Letter,
            // An invoice issued at a service, an extension brought (`invoice::external`): an invoice too.
            "invoice" | "external-invoice" => Kind::Invoice,
            "site" => Kind::Site,
            "movement" => Kind::Movement,
            "call" => Kind::Call,
            "client" => Kind::Client,
            "bookmark" => Kind::Bookmark,
            "supply" => Kind::Supply,
            "text" => Kind::Text,
            // A message without a Message-ID: `sioul:mail/<account>/<digest>`.
            "mail" => Kind::Mail,
            _ => Kind::Other,
        };
    }
    if uri.starts_with("uid:") {
        return Kind::Task;
    }
    if uri.starts_with("https://") || uri.starts_with("http://") {
        return Kind::Web;
    }
    if uri.starts_with("file:") {
        return Kind::File;
    }
    Kind::Other
}

/// A UID or an id inside an address: "/" and "%" and spaces percent-encoded,
/// letters of every language kept as they are, so `id_of` gives it back.
fn encode(id: &str) -> String {
    let mut out = String::with_capacity(id.len());
    for c in id.chars() {
        if matches!(c, '%' | '/' | ' ' | '#' | '?' | '"' | '<' | '>') || c.is_control() {
            for byte in c.encode_utf8(&mut [0; 4]).bytes() {
                out.push_str(&format!("%{byte:02X}"));
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Whether the system may be asked to open an address read from a file
/// (someone else's task or event, a note): the web, mail, a phone, a map, a
/// file on this computer. Not a share of another computer ("file://host/…",
/// which Windows reaches with your credentials), nor a scheme that starts a
/// program ("ms-msdt:", "search-ms:"): those are shown, not opened. The
/// window should ask it too before `Qt.openUrlExternally`.
pub fn openable(uri: &str) -> bool {
    let lower = uri.trim().to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("file:") {
        // As Qt reads it: its slashes may be written "%2F".
        let rest = rest.replace("%2f", "/").replace("%5c", "/").replace('\\', "/");
        let Some(after) = rest.strip_prefix("//") else { return true };
        let (host, path) = after.split_once('/').unwrap_or((after, ""));
        // "file:/…", "file:///…", "file://localhost/…", and "file://C:\…" as Sioul wrote it on Windows;
        // "file:////host/…" is a share as much as "file://host/…".
        return !path.starts_with('/') && (host.is_empty() || host == "localhost" || (host.len() == 2 && host.ends_with(':') && host.as_bytes()[0].is_ascii_alphabetic()));
    }
    ["https://", "http://", "mailto:", "tel:", "sms:", "geo:"].iter().any(|scheme| lower.starts_with(scheme))
}

/// What the desktop would start rather than show, by its extension: programs,
/// scripts, installers, shortcuts, disk images (the list attachments are kept from).
const PROGRAMS: &[&str] = &[
    // Windows
    "exe", "com", "scr", "pif", "bat", "cmd", "msi", "msp", "mst", "msu", "ps1", "psm1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "wsb", "hta", "cpl", "lnk", "url", "rdp", "reg", "inf", "scf", "chm", "msc", "jar", "jnlp", "appref-ms", "application", "appinstaller", "appx", "appxbundle", "msix", "msixbundle", "settingcontent-ms", "library-ms", "searchconnector-ms", "diagcab", "theme", "themepack", "xll", "iso", "img", "vhd", "vhdx",
    // Scripts of interpreters a computer may have: Python (its archives and compiled files too), Perl, Ruby, PHP
    "py", "pyw", "pyz", "pyzw", "pyc", "pl", "rb", "php",
    // macOS
    "app", "command", "terminal", "tool", "pkg", "mpkg", "dmg", "workflow", "scpt", "scptd", "applescript", "fileloc", "webloc", "inetloc", "mobileconfig",
    // Linux
    "desktop", "sh", "run", "appimage", "deb", "rpm", "flatpak", "flatpakref", "flatpakrepo", "snap",
];

/// Android's installers, which a phone would offer to install rather than
/// show: an app, and the bundles of split apps other stores pass around.
const PHONE_PROGRAMS: &[&str] = &["apk", "apks", "apkm", "xapk"];

/// Whether a file of this name (or path, or address) is one the desktop would start.
pub fn is_program(name: &str) -> bool {
    extension_in(name, PROGRAMS)
}

/// Whether a file of this name is one of Android's installers: on a phone,
/// kept from opening as programs are (`is_program`).
pub fn is_phone_program(name: &str) -> bool {
    extension_in(name, PHONE_PROGRAMS)
}

/// Whether a name's extension, in any case, is one of `list`; the dots,
/// spaces and slashes a name may end with left aside.
fn extension_in(name: &str, list: &[&str]) -> bool {
    let name = name.trim_end_matches(['.', ' ', '/', '\\']).to_ascii_lowercase();
    let last = name.rsplit(['/', '\\']).next().unwrap_or(&name);
    last.rsplit_once('.').is_some_and(|(_, extension)| list.contains(&extension))
}

/// The folder a file's address is in: "file:///home/a/" for "file:///home/a/run.sh".
fn folder_of(uri: &str) -> String {
    let file = uri.trim_end_matches(['/', '\\']);
    file.rfind(['/', '\\']).map_or_else(|| uri.to_string(), |at| file[..=at].to_string())
}

pub fn task_uri(uid: &str) -> String {
    format!("sioul:task/{}", encode(uid))
}

pub fn event_uri(uid: &str) -> String {
    format!("sioul:event/{}", encode(uid))
}

pub fn contact_uri(uid: &str) -> String {
    format!("sioul:contact/{}", encode(uid))
}

pub fn paper_uri(id: &str) -> String {
    format!("sioul:paper/{}", encode(id))
}

/// A person of `persons`, by their id; you are `sioul:person/me`.
pub fn person_uri(id: &str) -> String {
    format!("sioul:person/{}", encode(id))
}

/// A contract of Budgets ▸ Contracts, by its id.
pub fn contract_uri(id: &str) -> String {
    format!("sioul:contract/{}", encode(id))
}

/// A paper letter of the Porch's letters, by its id.
pub fn letter_uri(id: &str) -> String {
    format!("sioul:letter/{}", encode(id))
}

/// An invoice you issued, by its number ("2026-002"), as its budget line links it.
pub fn invoice_uri(number: &str) -> String {
    format!("sioul:invoice/{}", encode(number))
}

pub fn draft_uri(id: &str) -> String {
    format!("sioul:draft/{}", encode(id))
}

/// A budget line by its budget and its position in the file.
pub fn budget_uri(budget: &str, position: usize) -> String {
    format!("sioul:budget/{}/{position}", encode(budget))
}

/// A budget whole, by its id: `sioul:budget/<budget>`, the collection its
/// lines and movements count in (a line is `sioul:budget/<budget>/<position>`).
pub fn budget_whole_uri(budget: &str) -> String {
    format!("sioul:budget/{}", encode(budget))
}

/// A money movement (`movements::Movement`), by its id or by the key of any
/// of its sources: "sioul:movement/preset:rent%2F2026-11-01".
pub fn movement_uri(id: &str) -> String {
    format!("sioul:movement/{}", encode(id))
}

/// A supply (`supplies::Supply`), by its id.
pub fn supply_uri(id: &str) -> String {
    format!("sioul:supply/{}", encode(id))
}

/// A text of a phone (`texts::Text`), by its fingerprint (`texts::Print::key`,
/// its first 32 digits): the same on every phone and computer that carries
/// it, so that a rule acts on it once. No number is ever readable in it.
pub fn text_uri(print: &str) -> String {
    format!("sioul:text/{}", print.get(..32).unwrap_or(print))
}

/// A site of Sioul's Sites, by its id.
pub fn site_uri(id: &str) -> String {
    format!("sioul:site/{}", encode(id))
}

/// A call of a phone (`calls::Object`): the phone by its name in the sharing,
/// when the call began (ms), which way. No number is ever part of it: a tie
/// written into a task travels to its server.
pub fn call_uri(phone: &str, at_ms: i64, out: bool) -> String {
    format!("sioul:call/{}:{at_ms}-{}", encode(phone), if out { "out" } else { "in" })
}

/// A call's address read back: its phone, when it began (ms), whether it was yours.
pub fn call_parts(uri: &str) -> Option<(String, i64, bool)> {
    let id = uri.trim().strip_prefix("sioul:call/")?;
    let id = notes::decode(id);
    let (phone, rest) = id.rsplit_once(':')?;
    let (at, way) = rest.split_once('-')?;
    let out = match way {
        "in" => false,
        "out" => true,
        _ => return None,
    };
    (!phone.is_empty()).then_some(())?;
    Some((phone.to_string(), at.parse().ok()?, out))
}

/// A project, by its id. An address written before the name changed,
/// `sioul:case/<id>`, reads as the same project (`kind_of`, `World::canonical`).
pub fn project_uri(id: &str) -> String {
    format!("sioul:project/{}", encode(id))
}

/// `mid:` and the Message-ID, without its angle brackets (RFC 2392).
pub fn mail_uri(message_id: &str) -> String {
    format!("mid:{}", encode(&bare_id(message_id)))
}

/// A message without a Message-ID: `sioul:mail/<account>/<digest>`
/// (`mailcache::digest`, the same on every device).
pub fn digest_uri(account: &str, digest: &str) -> String {
    format!("{}{}/{}", crate::mailfind::DIGEST_SCHEME, encode(account), digest.to_ascii_lowercase())
}

/// The kinds a tie to which stays on the person's own devices when the other
/// end is shared with others (review 25 R25-9): a card, which carries a
/// person's name, and a mail, whose address names its sender's domain.
fn private_tie(kind: Kind) -> bool {
    matches!(kind, Kind::Contact | Kind::Mail)
}

/// What a task written into a list others see (`audience` over 1) never
/// carries (review 25 R25-9, extended to every writer by review 26 R26-3):
/// a tie to a mail or to a card, and a person named by `CONTACT`, which the
/// task did not hold before (`had`: what was there stays where it is). They
/// are taken out of `edit`; the addresses returned go to the local file
/// (`LocalLinks`), tied to the task. A `CONTACT` naming no card is kept
/// there too, as its words (`name:<words>`, `NAME_SCHEME`; review 27 R27-5):
/// a name the person typed is never lost. Nothing in a list the person alone
/// sees.
pub fn kept_off_shared(edit: &mut crate::tasks::TaskEdit, had: Option<&crate::tasks::Task>, audience: usize) -> Vec<String> {
    let mut apart = Vec::new();
    if audience <= 1 {
        return apart;
    }
    let (had_links, had_contacts) = had.map_or((&[][..], &[][..]), |t| (t.links.as_slice(), t.contacts.as_slice()));
    edit.links.retain(|l| {
        let private = private_tie(kind_of(l.uri.trim())) && !had_links.iter().any(|h| h.uri == l.uri);
        if private {
            apart.push(l.uri.trim().to_string());
        }
        !private
    });
    edit.contacts.retain(|c| {
        let new = !had_contacts.contains(c);
        if new && !c.uri.trim().is_empty() {
            let id = c.uri.trim().strip_prefix("urn:uuid:").map_or_else(|| id_of(c.uri.trim()), str::to_string);
            apart.push(contact_uri(&id));
        } else if new && !c.name.trim().is_empty() {
            apart.push(name_uri(&c.name));
        }
        !new
    });
    apart.dedup();
    apart
}

/// A person named by words alone, kept in the local file off a shared task
/// (`kept_off_shared`): `name:<words>`, percent-encoded as an id is.
pub const NAME_SCHEME: &str = "name:";

/// `name:<words>` for a person's name and address as typed.
pub fn name_uri(words: &str) -> String {
    format!("{NAME_SCHEME}{}", encode(words.trim()))
}

/// What was kept off a shared task, in words: each name as typed, each
/// other address as it is, joined by commas (an agent's answer says it).
pub fn kept_off_words(apart: &[String]) -> String {
    apart.iter().map(|a| a.strip_prefix(NAME_SCHEME).map_or_else(|| a.clone(), notes::decode)).collect::<Vec<_>>().join(", ")
}

/// The id an address of a kind carries: "sioul:task/abc" → "abc".
pub fn id_of(uri: &str) -> String {
    let rest = uri.strip_prefix("sioul:").and_then(|r| r.split_once('/')).map_or(uri, |(_, id)| id);
    let rest = rest.strip_prefix("uid:").unwrap_or(rest);
    notes::decode(rest.split('#').next().unwrap_or(rest))
}

/// A tie from one thing to another, and how.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Edge {
    pub from: String,
    pub to: String,
    /// "note" (its notes), "source" (made from), "made" (a task a project's
    /// route made of a message, from the task: `routetasks::MADE`), "waits"
    /// (waits for), "step" (a step of), "contact", "project" ("case" in ties
    /// written before the name changed), "mention" (a note names it),
    /// "answers" (a reply), "link".
    #[serde(default)]
    pub how: String,
}

/// Links Sioul keeps itself, for what cannot hold them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalLinks {
    #[serde(default, rename = "link")]
    pub links: Vec<Edge>,
}

impl LocalLinks {
    /// `$XDG_DATA_HOME/sioul/links.toml`.
    pub fn default_path() -> PathBuf {
        crate::config::data_dir().join("links.toml")
    }

    pub fn load(path: &Path) -> LocalLinks {
        crate::files::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("{}: {e}", path.display());
        // A file there that does not read as ties (half written, edited by hand) is
        // left alone: `load` gave it as empty, and written over, every tie kept here
        // would go (`filelock::writable_over`, every such writer's guard).
        crate::filelock::writable_over::<LocalLinks>(path, crate::filelock::Form::Toml)?;
        if let Some(parent) = path.parent() {
            crate::files::create_dir_all(parent).map_err(fail)?;
        }
        let temporary = path.with_extension("toml.new");
        crate::files::write(&temporary, toml::to_string(self).map_err(|e| e.to_string())?).map_err(fail)?;
        crate::files::rename(&temporary, path).map_err(fail)?;
        // Every view of a tie reads it again (what is related, a project, a site's person).
        crate::changes::said(crate::changes::Kind::Links);
        Ok(())
    }

    /// The ties kept at `path` changed by `f`, under the file's lock
    /// (`filelock`, the one the sharing takes to write this file), read again
    /// once it is held: the window, an agent (`sioul mcp`) and the sharing
    /// writing at once never write an older copy over another's tie. `f` says
    /// whether it changed anything; the file is written only then. Returns
    /// what `f` said. Every change to the file goes through here, never
    /// `load` then `save` (which hold no lock: one held inside would wait for itself).
    pub fn change(path: &Path, f: impl FnOnce(&mut LocalLinks) -> bool) -> Result<bool, String> {
        crate::filelock::with_lock(path, || {
            let mut links = LocalLinks::load(path);
            if !f(&mut links) {
                return Ok(false);
            }
            links.save(path).map(|()| true)
        })
    }

    /// Ties added to those kept at `path`, each once (`change`); whether any was new.
    pub fn add_all(path: &Path, edges: &[Edge]) -> Result<bool, String> {
        if edges.is_empty() {
            return Ok(false);
        }
        LocalLinks::change(path, |links| {
            let before = links.links.len();
            for edge in edges {
                links.add(&edge.from, &edge.to, &edge.how);
            }
            links.links.len() != before
        })
    }

    /// Adds a link once.
    pub fn add(&mut self, from: &str, to: &str, how: &str) {
        let edge = Edge { from: from.to_string(), to: to.to_string(), how: how.to_string() };
        if !self.links.contains(&edge) {
            self.links.push(edge);
        }
    }

    /// Removes the links between two things, either way.
    pub fn remove(&mut self, a: &str, b: &str) {
        self.links.retain(|e| !((e.from == a && e.to == b) || (e.from == b && e.to == a)));
    }

    /// Takes out every tie between `a` and `b`, however each end was written;
    /// returns whether there was one.
    pub fn untie(&mut self, world: &World, a: &str, b: &str) -> bool {
        let (a, b) = (world.canonical(a), world.canonical(b));
        let before = self.links.len();
        self.links.retain(|e| {
            let (from, to) = (world.canonical(&e.from), world.canonical(&e.to));
            !((from == a && to == b) || (from == b && to == a))
        });
        self.links.len() != before
    }
}

/// The messages tied to a project, by bare Message-ID, and the project's id.
pub fn mail_projects(links: &LocalLinks) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    for edge in &links.links {
        for (mail, project) in [(&edge.from, &edge.to), (&edge.to, &edge.from)] {
            if mail.starts_with("mid:") && kind_of(project) == Kind::Project {
                out.insert(bare_id(mail), id_of(project));
            }
        }
    }
    out
}

/// A budget line, as links see it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BudgetRef {
    /// `sioul:budget/<budget>/<position>`.
    pub uri: String,
    /// Its label and amount, as the budget page writes them.
    pub title: String,
    pub budget: String,
    pub date: String,
    pub links: Vec<String>,
}

/// One thing tied to the one open, as the Related panel shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Related {
    pub uri: String,
    pub kind: Kind,
    pub title: String,
    /// Who, which list, which folder: names only, no sentence.
    pub detail: String,
    /// Its date, Unix seconds, when it has one (a message, an event, a deadline).
    pub when: Option<i64>,
    /// What the window opens: a file, a draft's id, an address.
    pub key: String,
    /// How it is tied, seen from the thing open: "note", "notes-of", "source",
    /// "made", "waits-for", "unblocks", "part-of", "step", "contact",
    /// "involves", "project", "in-project", "mentions", "mentioned-by", "answers",
    /// "answered-by", "link".
    pub how: String,
    /// Still there.
    pub found: bool,
    /// A program, a script or an installer on this computer: `key` is its folder, never it.
    pub program: bool,
    /// Which time of a repeating event the row is (`search_events`, `agenda::Turn::rid`); "" otherwise.
    pub rid: String,
}

/// One thing a search found, before it is said (`World::found`).
struct Found {
    kind: Kind,
    /// Its title starts with what was typed.
    starts: bool,
    /// Its date, Unix seconds; 0 for none.
    when: i64,
    uri: String,
    rid: String,
    /// An event's own file and title, for two copies or a time of it with its own.
    key: Option<String>,
    title: Option<String>,
}

impl Found {
    /// The one order of what a search finds: an event to come before anything
    /// past, whatever the limit cuts; then a title starting with what was
    /// typed; the soonest first of what comes, the newest first of what was.
    fn rank(&self, now: i64) -> (bool, bool, i64, Kind) {
        let coming = self.kind == Kind::Event && self.when > now;
        (!coming, !self.starts, if coming { self.when } else { -self.when }, self.kind)
    }
}

/// How a tie reads from its other end.
fn inverse(how: &str) -> &'static str {
    match how {
        "note" => "notes-of",
        "source" | "made" => "made",
        "waits" => "unblocks",
        "step" => "step",
        "contact" => "involves",
        "project" | "case" => "in-project",
        "mention" => "mentioned-by",
        "answers" => "answered-by",
        "appointment" => "prepared-by",
        _ => "link",
    }
}

/// How a tie reads from where it starts.
fn forward(how: &str) -> &'static str {
    match how {
        "note" => "note",
        // A task a route made of a message (`routetasks::MADE`): made from it.
        "source" | "made" => "source",
        "waits" => "waits-for",
        "step" => "part-of",
        "contact" => "contact",
        "project" | "case" => "project",
        "mention" => "mentions",
        "answers" => "answers",
        "appointment" => "appointment",
        _ => "link",
    }
}

/// Which tie says most, when two things are tied twice: smaller first.
fn closeness(how: &str) -> usize {
    const ORDER: &[&str] = &["appointment", "prepared-by", "waits-for", "unblocks", "part-of", "step", "source", "made", "answers", "answered-by", "note", "notes-of", "contact", "involves", "project", "in-project", "mentions", "mentioned-by", "link"];
    ORDER.iter().position(|h| *h == how).unwrap_or(ORDER.len())
}

/// A tie added to `out`, unless it goes from a thing to itself (`World::edges`).
fn push_edge(out: &mut Vec<Edge>, from: String, to: String, how: &str) {
    if from != to {
        out.push(Edge { from, to, how: how.to_string() });
    }
}

/// Everything Sioul knows, to follow links both ways.
pub struct World<'a> {
    pub tasks: &'a [Task],
    pub events: &'a [EventRef],
    pub contacts: &'a [Contact],
    pub vault: Option<&'a Vault>,
    /// Where the lists, papers and letters are (`Config::places`), as the
    /// caller read them: never read again here from the device's own
    /// configuration. None: the old layout under the vault (tests).
    pub places: Option<&'a crate::storage::Places>,
    pub drafts: &'a [Draft],
    pub mail: &'a MailIndex,
    pub projects: &'a [Project],
    pub budget: &'a [BudgetRef],
    pub local: &'a LocalLinks,
    pub sites: &'a [crate::sites::Site],
    /// The letters of the notes folder, read the first time one is described
    /// (`describe`), once for all (review of e5bd27b, later 5).
    pub letters: std::cell::OnceCell<Option<crate::letters::Letters>>,
    /// Each UID's kind, a task's or an event's, made the first time a `uid:`
    /// address is read (`canonical`), once for all: never a scan of every
    /// task and event per address.
    pub uids: std::cell::OnceCell<std::collections::HashMap<String, Kind>>,
    /// The tie index (`ties`), when one was built: `related` reads from it,
    /// with every tie Sioul knows, and `describe` names movements, papers,
    /// contracts, invoices and persons by it.
    pub ties: Option<crate::ties::Ties<'a>>,
}

impl World<'_> {
    /// One address for one thing, however it was written: `uid:` made a task's
    /// or an event's, a message's id bare, a note's path decoded and without its
    /// heading, a project's `sioul:case/` (its address before the name changed) `sioul:project/`;
    /// with the tie index, a movement named by any of its sources' keys its one address.
    pub fn canonical(&self, uri: &str) -> String {
        let uri = uri.trim();
        if let Some(uid) = uri.strip_prefix("uid:") {
            return if self.kind_of_uid(uid) == Kind::Event { event_uri(uid) } else { task_uri(uid) };
        }
        if let Some(ties) = self.ties
            && let Some(address) = ties.index.movement_address(uri)
        {
            return address.to_string();
        }
        if uri.starts_with("mid:") {
            return mail_uri(uri);
        }
        if uri.starts_with(crate::mailfind::DIGEST_SCHEME)
            && let Some(address) = crate::mailfind::Address::parse(uri)
        {
            return address.uri();
        }
        if let Some(path) = notes::path_of(uri) {
            return notes::uri_of(&path);
        }
        if let Some(rest) = uri.strip_prefix("sioul:")
            && let Some((kind, id)) = rest.split_once('/')
        {
            let id = notes::decode(id.split('#').next().unwrap_or(id));
            // A project's address as written before the name changed: the same project.
            let kind = if kind == "case" { "project" } else { kind };
            // A task's or an event's address names a UID; its type word is a hint (shared ties
            // A1): a task made an appointment, or the reverse, keeps its UID, and what named it
            // still opens it, whatever word it was written with.
            // Only when nothing of the kind named holds it (review 25 R25-2): a task and an event
            // holding one UID (a conversion whose deletion was refused, another program's copy),
            // each address opens its own kind. The map says Event only when no task holds it.
            if matches!(kind, "task" | "event") {
                match (kind, self.uid_kind(&id)) {
                    ("task", Some(Kind::Event)) => return event_uri(&id),
                    ("event", Some(Kind::Task)) if !self.events.iter().any(|e| e.uid == id) => return task_uri(&id),
                    _ => {}
                }
            }
            // A budget line keeps the "/" before its position (`budget_uri`): its budget alone is encoded.
            if kind == "budget"
                && let Some((budget, position)) = id.rsplit_once('/')
                && let Ok(position) = position.parse::<usize>()
            {
                return budget_uri(budget, position);
            }
            return format!("sioul:{kind}/{}", encode(&id));
        }
        uri.to_string()
    }

    /// A UID's kind when a task or an event here has it (a task's first); none
    /// for a UID nothing here holds.
    pub fn uid_kind(&self, uid: &str) -> Option<Kind> {
        // The map made once (`kind_of_uid` makes it).
        let _ = self.kind_of_uid(uid);
        self.uids.get().and_then(|m| m.get(uid).copied())
    }

    /// A UID's kind: an event's when an event has it and no task does, else a
    /// task's (`canonical`), from the map made once (`uids`).
    pub fn kind_of_uid(&self, uid: &str) -> Kind {
        let uids = self.uids.get_or_init(|| {
            let mut map = std::collections::HashMap::with_capacity(self.tasks.len() + self.events.len());
            for event in self.events {
                map.insert(event.uid.clone(), Kind::Event);
            }
            for task in self.tasks {
                map.insert(task.uid.clone(), Kind::Task);
            }
            map
        });
        uids.get(uid).copied().unwrap_or(Kind::Task)
    }

    /// Every tie, from every place that holds them.
    pub fn edges(&self) -> Vec<Edge> {
        let mut out: Vec<Edge> = Vec::new();
        // A card named by its UID, `CONTACT;ALTREP="urn:uuid:…"` (an extension's door's, another program's).
        let cards = crate::contacts::ByUid::of(self.contacts);
        for task in self.tasks {
            self.task_edges(task, &cards, &mut out);
        }
        for event in self.events {
            self.event_edges(event, &cards, &mut out);
        }
        if let Some(vault) = self.vault {
            for note in &vault.notes {
                self.note_edges(note, &mut out);
            }
        }
        for draft in self.drafts {
            self.draft_edges(draft, &mut out);
        }
        self.line_edges(&mut out);
        let mut seen = BTreeSet::new();
        out.retain(|e| seen.insert((e.from.clone(), e.to.clone(), e.how.clone())));
        out
    }

    /// The ties a task holds (`edges`, one item's part: the tie index keeps
    /// each item's apart, `ties::Parts`). `cards`: the contacts by UID.
    pub fn task_edges(&self, task: &Task, cards: &crate::contacts::ByUid, out: &mut Vec<Edge>) {
        let card = |uri: &str| cards.find(uri).map(|at| contact_uri(&self.contacts[at].uid));
        let me = task_uri(&task.uid);
        for link in &task.links {
            let how = match link.rel.as_str() {
                "describedby" => "note",
                "via" => "source",
                crate::pairs::APPOINTMENT => "appointment",
                _ => "link",
            };
            push_edge(out, me.clone(), self.canonical(&link.uri), how);
        }
        for relation in &task.relations {
            let other = task_uri(&relation.uid);
            match relation.kind.as_str() {
                "DEPENDS-ON" => push_edge(out, me.clone(), other, "waits"),
                "FINISHTOSTART" | "NEXT" => push_edge(out, other, me.clone(), "waits"),
                "PARENT" => push_edge(out, me.clone(), other, "step"),
                "CHILD" => push_edge(out, other, me.clone(), "step"),
                _ => push_edge(out, me.clone(), self.canonical(&format!("uid:{}", relation.uid)), "link"),
            }
        }
        // Its card in either form, `urn:uuid:` as tasks are written since 26 November 2026 or
        // Sioul's own address as older ones hold it; a card not here as an older task names it.
        for contact in task.contacts.iter().filter(|c| !c.uri.is_empty()) {
            push_edge(out, me.clone(), card(&contact.uri).or_else(|| crate::contacts::card_address(&[], &contact.uri)).unwrap_or_else(|| self.canonical(&contact.uri)), "contact");
        }
        for project in &task.projects {
            push_edge(out, me.clone(), project_uri(project), "project");
        }
    }

    /// The ties an event holds (`edges`, one item's part).
    pub fn event_edges(&self, event: &EventRef, cards: &crate::contacts::ByUid, out: &mut Vec<Edge>) {
        let card = |uri: &str| cards.find(uri).map(|at| contact_uri(&self.contacts[at].uid));
        let me = event_uri(&event.uid);
        for link in &event.links {
            // The task that prepares it: the same tie as the task's own, from its end; a
            // line the task was untied from, or one naming a task tied elsewhere, ties nothing
            // (`pairs::line_ties`, as `pairs::preparation_of` reads it).
            if link.rel == crate::pairs::PREPARATION {
                if self.preparation_ties(event, &link.uri) {
                    push_edge(out, self.canonical(&link.uri), me.clone(), "appointment");
                }
                continue;
            }
            let how = if link.rel == "describedby" { "note" } else if link.rel == "via" { "source" } else { "link" };
            push_edge(out, me.clone(), self.canonical(&link.uri), how);
        }
        for relation in &event.related {
            push_edge(out, me.clone(), self.canonical(&format!("uid:{}", relation.uid)), "link");
        }
        for project in &event.projects {
            push_edge(out, me.clone(), project_uri(project), "project");
        }
        for person in &event.people {
            if let Some(contact) = crate::contacts::by_address(self.contacts, person) {
                push_edge(out, me.clone(), contact_uri(&contact.uid), "contact");
            }
        }
        // Whom it is with (CONTACT): a card it names by its UID, or by Sioul's address; another address, none.
        for uri in &event.contacts {
            if let Some(other) = card(uri).or_else(|| Some(self.canonical(uri)).filter(|c| kind_of(c) == Kind::Contact)) {
                push_edge(out, me.clone(), other, "contact");
            }
        }
    }

    /// Whether an event's line naming the task that prepares it (`uri`) ties
    /// them: no task here by that address, or one whose own line names this
    /// event (`pairs::line_ties`). The only place an item's ties read
    /// another item's text: the kept index compares it (`ties::Context`).
    pub fn preparation_ties(&self, event: &EventRef, uri: &str) -> bool {
        let task = self.tasks.iter().find(|t| task_uri(&t.uid) == self.canonical(uri));
        task.is_none_or(|t| crate::pairs::line_ties(t, &event.uid))
    }

    /// The ties a note holds in its text and front matter (`edges`, one item's part).
    pub fn note_edges(&self, note: &notes::Note, out: &mut Vec<Edge>) {
        let me = note.uri();
        for link in &note.links {
            let target = self.canonical(&link.target);
            if matches!(kind_of(&target), Kind::Web | Kind::File | Kind::Other) {
                continue;
            }
            let how = if kind_of(&target) == Kind::Project { "project" } else { "mention" };
            push_edge(out, me.clone(), target, how);
        }
    }

    /// The ties a draft holds (`edges`, one item's part).
    pub fn draft_edges(&self, draft: &Draft, out: &mut Vec<Edge>) {
        let me = draft_uri(&draft.id);
        for link in &draft.links {
            push_edge(out, me.clone(), self.canonical(link), "link");
        }
        if let Some(answered) = draft.in_reply_to.as_deref().filter(|id| !id.is_empty()) {
            push_edge(out, me.clone(), mail_uri(answered), "answers");
        }
    }

    /// The ties of the budget's lines and of `links.toml` (`edges`' last part).
    pub fn line_edges(&self, out: &mut Vec<Edge>) {
        for line in self.budget {
            for link in &line.links {
                push_edge(out, line.uri.clone(), self.canonical(link), "source");
            }
        }
        for edge in &self.local.links {
            push_edge(out, self.canonical(&edge.from), self.canonical(&edge.to), &edge.how);
        }
    }

    /// What is tied to `uri`, both ways, each once: tasks first, then events,
    /// mail, drafts, notes, contacts, budget lines, projects.
    pub fn related(&self, uri: &str) -> Vec<Related> {
        // With the tie index: every tie Sioul knows, from both ends, without a pass over everything.
        if let Some(ties) = self.ties {
            return hide_absent(ties.index.related(self, uri, ties.rule));
        }
        let me = self.canonical(uri);
        let mut out: Vec<Related> = Vec::new();
        for edge in self.edges() {
            let (other, how) = if edge.from == me {
                (edge.to, forward(&edge.how))
            } else if edge.to == me {
                (edge.from, inverse(&edge.how))
            } else {
                continue;
            };
            // One row per thing: the closest tie says how.
            match out.iter_mut().find(|r| r.uri == other) {
                Some(row) if closeness(how) < closeness(&row.how) => row.how = how.to_string(),
                Some(_) => {}
                None => {
                    let mut found = self.describe(&other);
                    found.how = how.to_string();
                    out.push(found);
                }
            }
        }
        out.sort_by(|a, b| (a.kind, a.when.map(|w| -w), a.title.to_lowercase()).cmp(&(b.kind, b.when.map(|w| -w), b.title.to_lowercase())));
        hide_absent(out)
    }

    /// Things to link to: those whose title or detail holds every word typed
    /// (case and accents aside), of one kind or all, `except` left out, in one
    /// order (`Found::rank`): events to come first, then titles starting with
    /// what was typed, the soonest or the newest first, before `limit` cuts.
    /// A repeating event by its next time, not its first. Typed nothing: a few of
    /// each kind.
    pub fn search(&self, query: &str, kind: Option<Kind>, except: &str, limit: usize) -> Vec<Related> {
        self.found(query, kind, except, limit, None)
    }

    /// Events to tie a task to (the task form's field), found and ordered as
    /// `search`: every agenda's, a repeating one by its next `turns` times, one
    /// row each naming that time (`Related::rid`); one with none to come, by
    /// its first start.
    pub fn search_events(&self, query: &str, except: &str, limit: usize, turns: usize) -> Vec<Related> {
        self.found(query, Some(Kind::Event), except, limit, Some(turns))
    }

    /// The one search (`search`, `search_events`).
    fn found(&self, query: &str, kind: Option<Kind>, except: &str, limit: usize, turns: Option<usize>) -> Vec<Related> {
        let folded = |text: &str| crate::text::fold(text).into_iter().collect::<String>();
        let typed = folded(query.trim());
        let words: Vec<&str> = typed.split_whitespace().collect();
        let matches = |title: &str, detail: &str| {
            let text = folded(&format!("{title} {detail}"));
            words.iter().all(|w| text.contains(w))
        };
        let want = |k: Kind| kind.is_none_or(|wanted| wanted == k);
        let starts = |title: &str| !typed.is_empty() && folded(title).starts_with(&typed);
        let mut found: Vec<Found> = Vec::new();
        let mut push = |k: Kind, title: &str, detail: &str, when: i64, uri: String| {
            if want(k) && matches(title, detail) {
                found.push(Found { kind: k, starts: starts(title), when, uri, rid: String::new(), key: None, title: None });
            }
        };
        for task in self.tasks {
            push(Kind::Task, &task.title, &task.list, 0, task_uri(&task.uid));
        }
        for (id, mail) in self.mail.iter() {
            push(Kind::Mail, &mail.subject, &mail.from, mail.date, mail_uri(id));
        }
        for (uri, mail) in self.mail.without_id() {
            push(Kind::Mail, &mail.subject, &mail.from, mail.date, uri);
        }
        for note in self.vault.map_or(&[][..], |v| &v.notes[..]) {
            push(Kind::Note, &note.title, &note.path, note.modified, note.uri());
        }
        for contact in self.contacts {
            let emails: Vec<&str> = contact.emails.iter().map(|e| e.value.as_str()).collect();
            push(Kind::Contact, &contact.name, &format!("{} {}", contact.org, emails.join(" ")), 0, contact_uri(&contact.uid));
        }
        for line in self.budget {
            push(Kind::Budget, &line.title, &line.budget, 0, line.uri.clone());
        }
        for site in self.sites {
            push(Kind::Site, &site.name, &crate::sites::host_of(&site.url), 0, site_uri(&site.id));
        }
        for project in self.projects {
            push(Kind::Project, &project.title, &project.id, 0, project_uri(&project.id));
        }
        for draft in self.drafts {
            push(Kind::Draft, &draft.subject, &draft.to.join(", "), 0, draft_uri(&draft.id));
        }
        // What the tie index names in stores of its own (papers, letters,
        // contracts, invoices, movements, persons, clients, calls), so that
        // "Link to…" finds every kind it offers (`object_kinds`).
        if let Some(ties) = self.ties {
            for (address, named) in ties.index.all_named() {
                let k = kind_of(address);
                if matches!(k, Kind::Task | Kind::Event | Kind::Mail | Kind::Note | Kind::Contact | Kind::Site | Kind::Project | Kind::Draft | Kind::Budget) {
                    continue;
                }
                push(k, &named.title, &named.detail, named.when.unwrap_or(0), address.to_string());
            }
        }
        // The events apart: a repeating one is read from its file, by its times to come, matching alone.
        let now = crate::zone::now().timestamp().as_second();
        let zone = crate::zone::current();
        if want(Kind::Event) {
            for event in self.events.iter().filter(|e| matches(&e.summary, "")) {
                let coming = if event.recurring { crate::files::read_to_string(&event.key).ok().map(|text| crate::agenda::next_turns(&text, now, turns.unwrap_or(1).max(1), &zone)).unwrap_or_default() } else { Vec::new() };
                let one = |when: i64, rid: String, title: String| Found { kind: Kind::Event, starts: starts(&event.summary), when, uri: event_uri(&event.uid), rid, key: Some(event.key.clone()), title: Some(if title.trim().is_empty() { event.summary.clone() } else { title }) };
                if coming.is_empty() {
                    found.push(one(event.start, String::new(), String::new()));
                }
                for turn in coming {
                    found.push(one(turn.start, if turns.is_some() { turn.rid } else { String::new() }, turn.title));
                }
            }
        }
        let except = self.canonical(except);
        found.retain(|f| f.uri != except);
        found.sort_by_key(|f| f.rank(now));
        // Typed nothing: a few of each kind rather than a flood of one.
        if words.is_empty() {
            let mut per_kind: std::collections::BTreeMap<Kind, usize> = Default::default();
            found.retain(|f| {
                let n = per_kind.entry(f.kind).or_default();
                *n += 1;
                *n <= 6
            });
        }
        found
            .into_iter()
            .take(limit)
            .map(|f| match f.key {
                // An event as it was found, its own file and time, never read again for each row.
                Some(key) => Related { uri: f.uri, kind: f.kind, title: f.title.unwrap_or_default(), detail: String::new(), when: (f.when > 0).then_some(f.when), key, how: String::new(), found: true, program: false, rid: f.rid },
                None => self.describe(&f.uri),
            })
            .collect()
    }

    /// What a link written in `source` leads to (a note's `mid:` or `sioul:`
    /// link), however it is spelled: `mid:<abc@example.org>`,
    /// `mid:abc@example.org` and `mid:abc%40example.org` are one address
    /// (`canonical`). One of `source`'s ties when it is one, else the thing
    /// itself, its message found by the index (the copy that ranks first).
    pub fn link_target(&self, source: &str, href: &str) -> Related {
        let wanted = self.canonical(href);
        // No source: no tie to look through, which walks every thing's.
        if source.is_empty() {
            return self.describe(&wanted);
        }
        self.related(source).into_iter().find(|r| r.uri == wanted).unwrap_or_else(|| self.describe(&wanted))
    }

    /// A thing by its address: its title, a detail, a date, and what opens it.
    pub fn describe(&self, uri: &str) -> Related {
        let uri = self.canonical(uri);
        let kind = kind_of(&uri);
        let id = id_of(&uri);
        let mut out = Related { uri: uri.clone(), kind, title: id.clone(), detail: String::new(), when: None, key: String::new(), how: String::new(), found: false, program: false, rid: String::new() };
        match kind {
            Kind::Task => {
                if let Some(task) = self.tasks.iter().find(|t| t.uid == id) {
                    out.title = task.title.clone();
                    out.detail = task.list.clone();
                    out.key = task.key.clone();
                    out.found = true;
                }
            }
            Kind::Event => {
                if let Some(event) = self.events.iter().find(|e| e.uid == id) {
                    out.title = event.summary.clone();
                    // A repeating event by its next time, as long as it has one: its first is long past.
                    let next = event.recurring.then(|| crate::files::read_to_string(&event.key).ok()).flatten().and_then(|text| crate::agenda::next_turns(&text, crate::zone::now().timestamp().as_second(), 1, &crate::zone::current()).first().map(|t| t.start));
                    out.when = next.or((event.start > 0).then_some(event.start));
                    out.key = event.key.clone();
                    out.found = true;
                }
            }
            Kind::Mail => {
                if let Some(mail) = self.mail.get(&uri) {
                    // Its subject shown, without a filter's tags before it (`subject::shown`).
                    let subject = crate::subject::shown(&crate::words::current(), &mail.subject);
                    out.title = if subject.trim().is_empty() { id.clone() } else { subject.to_string() };
                    out.detail = mail.from.clone();
                    out.when = (mail.date > 0).then_some(mail.date);
                    out.key = mail.path.display().to_string();
                    out.found = true;
                }
            }
            Kind::Draft => {
                if let Some(draft) = self.drafts.iter().find(|d| d.id == id) {
                    out.title = draft.subject.clone();
                    out.detail = draft.to.join(", ");
                    out.key = draft.id.clone();
                    out.found = true;
                }
            }
            Kind::Note => {
                if let (Some(vault), Some(path)) = (self.vault, notes::path_of(&uri)) {
                    if let Some(note) = vault.note(&path) {
                        out.title = note.title.clone();
                        out.detail = note.folder().to_string();
                        out.key = vault.root.join(&note.path).display().to_string();
                        out.found = true;
                    }
                }
            }
            Kind::Contact => {
                if let Some(contact) = self.contacts.iter().find(|c| c.uid == id) {
                    out.title = contact.name.clone();
                    out.detail = if contact.org.is_empty() { contact.emails.first().map(|e| e.value.clone()).unwrap_or_default() } else { contact.org.clone() };
                    out.key = contact.key.clone();
                    out.found = true;
                }
            }
            Kind::Budget => {
                if let Some(line) = self.budget.iter().find(|l| l.uri == uri) {
                    out.title = line.title.clone();
                    out.detail = line.budget.clone();
                    out.key = line.uri.clone();
                    out.found = true;
                } else if !id.contains('/') {
                    // A budget whole, `sioul:budget/<budget>`: by its title, as its lines name it.
                    let prefix = format!("{uri}/");
                    if let Some(line) = self.budget.iter().find(|l| l.uri.starts_with(&prefix)) {
                        out.title = line.budget.clone();
                        out.key = uri.clone();
                        out.found = true;
                    } else {
                        // A budget with no line yet: by the budget file's own list, read here alone.
                        let root = self.places.map(|p| p.records.clone()).or_else(|| self.vault.map(|v| v.root.clone()));
                        if let Some(budget) = root.and_then(|r| crate::budget::Ledger::load(&r).ok()).and_then(|l| l.budgets.into_iter().find(|b| b.id == id)) {
                            out.title = budget.title;
                            out.key = uri.clone();
                            out.found = true;
                        }
                    }
                }
            }
            Kind::Project => {
                if let Some(project) = self.projects.iter().find(|c| c.id == id) {
                    out.title = project.title.clone();
                    out.detail = project.status.clone().unwrap_or_default();
                    out.key = project.id.clone();
                    out.found = true;
                }
            }
            Kind::Site => {
                if let Some(site) = self.sites.iter().find(|s| s.id == id) {
                    out.title = site.name.clone();
                    out.detail = crate::sites::host_of(&site.url);
                    out.key = site.id.clone();
                    out.found = true;
                }
            }
            // A letter by its sender, as the letters' file in the notes folder says it
            // ("Into the agenda" labels its link the same): never by its id (review of
            // part 4, later 11); its card reads the rest.
            Kind::Letter => {
                let letters = self.letters.get_or_init(|| crate::letters::Letters::of(self.places, self.vault.map(|v| v.root.as_path())));
                let sender = letters.as_ref().and_then(|letters| letters.get(&id).map(|l| l.reading.sender.trim().to_string())).filter(|s| !s.is_empty());
                out.title = sender.unwrap_or_else(|| id.clone());
                out.key = id.clone();
                out.found = true;
            }
            // A person, by their name in the store (`persons`, a small file); you by your own word, `me`.
            Kind::Person => {
                out.key = id.clone();
                out.found = id == crate::persons::ME;
                // The tie index read the store once: named by it below, never read again here.
                let indexed = self.ties.is_some_and(|t| t.index.named(&uri).is_some());
                let persons = if indexed { crate::persons::Persons::default() } else { crate::persons::Persons::load(&crate::persons::Persons::default_path()) };
                if let Some(person) = persons.get(&id) {
                    out.title = person.name.clone();
                    out.detail = person.relation.clone();
                    out.found = true;
                }
            }
            // An external invoice (an extension's, `invoice::external`): by where it comes from and
            // its number, its key its address (the window opens it in Budgets ▸ Invoices).
            Kind::Invoice if uri.starts_with(crate::invoice::external::ADDRESS) => {
                out.key = uri.clone();
                if let Some(record) = crate::invoice::external::find_address(&crate::invoice::folder(), &uri) {
                    let source = crate::extensions::category(&record.extension);
                    out.title = if record.number.is_empty() { source } else { format!("{source} {}", record.number) };
                    out.detail = record.customer_name.clone();
                    out.found = true;
                }
            }
            // A paper of the wallet, a contract, an invoice: named by its link's
            // label where the item gives one; its card reads it.
            Kind::Paper | Kind::Contract | Kind::Invoice => {
                out.title = id.clone();
                out.key = id.clone();
                out.found = true;
            }
            // A call, by the tie index that read the phones' calls (`ties::Sources::calls`): its card reads
            // it; one past the month the phones keep their calls is no longer found.
            Kind::Call | Kind::Text => {
                out.title = id.clone();
                out.key = uri.clone();
            }
            // A supply, by its name as the supplies' list keeps it; named by the tie index below
            // once it read the list, never read again here.
            Kind::Supply if self.ties.is_some_and(|t| t.index.named(&uri).is_some()) => {
                out.key = uri.clone();
                out.found = true;
            }
            Kind::Supply => {
                out.key = uri.clone();
                out.title = crate::config::Config::load(&crate::config::default_path())
                    .ok()
                    .and_then(|c| c.records_root())
                    .and_then(|root| crate::supplies::List::load(&root).ok())
                    .and_then(|list| list.get(&id).map(|s| s.name_shown().to_string()))
                    .unwrap_or_else(|| id.clone());
                out.found = true;
            }
            // A money movement, by its address (`movements::Movement::address`): its card reads it.
            // Its key its address: the window opens it there (the Budgets page's Movements tab).
            Kind::Movement => {
                out.title = id.clone();
                out.key = uri.clone();
                out.found = true;
            }
            // A client, by its name as the tie index read it from the clients' files (below);
            // never its id as a title: "a client" until named.
            Kind::Client => {
                out.key = uri.clone();
                out.found = self.ties.is_some_and(|t| t.index.named(&uri).is_some());
            }
            // A bookmark the tie index named (it read the store once): by that name, below.
            Kind::Bookmark if self.ties.is_some_and(|t| t.index.named(&uri).is_some()) => {
                out.key = uri.clone();
                out.found = true;
            }
            // A bookmark, by its title as the store keeps it; not found while the store is not open.
            Kind::Bookmark => {
                out.key = uri.clone();
                out.title = id.clone();
                if let Some(mark) = crate::bookmarks::id_of(&uri).and_then(|id| crate::bookmarks::opened().ok().and_then(|door| crate::bookmarks::get(door.as_ref(), &id).ok())) {
                    out.title = mark.title;
                    out.detail = mark.address.or(mark.file).unwrap_or_default();
                    out.found = true;
                }
            }
            // A person named by words alone, kept off a shared task (`name_uri`): the words as its
            // title, never opened as an address (review 28 R28-11).
            Kind::Other if uri.starts_with(NAME_SCHEME) => {
                out.title = notes::decode(&uri[NAME_SCHEME.len()..]);
                out.found = true;
            }
            Kind::Web | Kind::File | Kind::Other => {
                let file = uri.get(..5).is_some_and(|s| s.eq_ignore_ascii_case("file:"));
                out.title = if file {
                    // A file by its name, not by its host (which a file has none of).
                    notes::decode(uri.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(&uri))
                } else {
                    uri.split("://").nth(1).map_or(uri.as_str(), |rest| rest.split('/').next().unwrap_or(rest)).to_string()
                };
                out.detail = uri.clone();
                // A program, a script, an installer is never started from a link (a synced
                // task's is someone else's word): its folder opens instead, to start it from there.
                out.program = file && is_program(&notes::decode(&uri));
                // What opens it (`openThing` hands the key to the system): only what is safe to.
                out.key = match (openable(&uri), out.program) {
                    (false, _) => String::new(),
                    (true, true) => folder_of(&uri),
                    (true, false) => uri.clone(),
                };
                out.found = true;
            }
        }
        // Named by the tie index, which read their stores once: who a movement is with, its
        // amount and day; a paper's, a contract's, an invoice's, a person's, a budget's title.
        if let Some(named) = self.ties.and_then(|t| t.index.named(&uri)) {
            out.title = named.title.clone();
            out.detail = named.detail.clone();
            out.when = named.when.or(out.when);
            out.found = true;
        }
        out
    }
}

/// Everything links reach, read from disk.
#[derive(Default)]
pub struct Loaded {
    pub tasks: Vec<Task>,
    pub events: Vec<EventRef>,
    pub contacts: Vec<Contact>,
    /// Shared between readings (`kept`): a reading whose notes did not change holds the same.
    pub vault: Option<std::sync::Arc<Vault>>,
    /// Where the lists, papers and letters are, as `read` found them (`Config::places`).
    pub places: Option<crate::storage::Places>,
    pub drafts: Vec<Draft>,
    /// Shared between readings (`kept`), as the notes.
    pub mail: std::sync::Arc<MailIndex>,
    pub projects: Vec<Project>,
    pub budget: Vec<BudgetRef>,
    pub local: LocalLinks,
    pub sites: Vec<crate::sites::Site>,
    /// When the read began (`read`): a file changed since is newer than what
    /// it holds. None for a set made otherwise.
    pub read_at: Option<std::time::SystemTime>,
    /// The person's own places as « @ » names them (`capture::places_of`),
    /// read with the rest, so that the new-task line reads no file.
    pub my_places: Vec<(String, String, String)>,
    /// Their labels' place ids (`capture::label_ids`): what an event's « @ » writes.
    pub my_place_ids: Vec<(String, String)>,
    /// The days' folder in the notes (`Config::days_folder`, `days::folder_of`),
    /// with "/" between folders: where « La journée »'s pages are, so that
    /// Notes finds a day's page from memory (bullet journal phase 2).
    pub days_folder: String,
}

/// Whether a line of a task or an event points at `other` (a canonical
/// address): its LINK, CONTACT or REFID. A CONTACT points at the card its
/// ALTREP names as the ties name it (`contacts::card_address`): in either
/// form, the card here or not, so that every tie shown can be undone.
fn points_at(world: &World, line: &str, other: &str) -> bool {
    let value = crate::lines::value(line).trim();
    match crate::lines::name(line).as_str() {
        "LINK" if crate::lines::param(line, "VALUE").is_some_and(|v| v.eq_ignore_ascii_case("UID")) => world.canonical(&format!("uid:{value}")) == other,
        "LINK" => world.canonical(value) == other,
        "CONTACT" => crate::lines::param(line, "ALTREP").is_some_and(|uri| {
            world.canonical(&uri) == other || crate::contacts::uid_named(world.contacts, &uri).is_some_and(|uid| contact_uri(uid) == other) || crate::contacts::card_address(world.contacts, &uri).is_some_and(|card| card == other)
        }),
        "REFID" => project_uri(&crate::lines::unescape(value)) == other,
        _ => false,
    }
}

/// `text`, a task's (`kind` Task) or an event's, with the LINK line that
/// points at `other` written again with `label` and `rel` (its address as it
/// was, one line for the tie), its other lines as they are, a task's stamps
/// renewed; None when no LINK line points at `other`, or a pairing's own does.
pub fn relabelled(world: &World, kind: Kind, text: &str, other: &str, label: &str, rel: &str, now: &jiff::Zoned) -> Option<String> {
    let holds = |l: &str| crate::lines::name(l) == "LINK" && points_at(world, l, other) && !crate::pairs::is_pair_link(&crate::tasks::link_of(l));
    let first = crate::lines::unfold(text).into_iter().find(|l| holds(l))?;
    let was = crate::tasks::link_of(&first);
    let line = crate::tasks::link_line(&crate::tasks::Link { uri: was.uri, label: label.trim().to_string(), rel: rel.trim().to_string() });
    match kind {
        Kind::Task => crate::tasks::replace_lines(text, holds, vec![line], now).ok(),
        Kind::Event => crate::agenda::remove_lines(text, holds).and_then(|less| crate::agenda::add_lines(&less, &[line])),
        _ => None,
    }
}

/// A file to write so that a tie is made or undone: the thing that holds it, and its new text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rewrite {
    pub kind: Kind,
    pub path: PathBuf,
    pub text: String,
}

/// The budget's lines as links see them, the bank's beside (`Loaded::budget`):
/// none when its file does not read.
pub fn budget_refs(root: Option<&Path>, config: &crate::config::Config) -> Vec<BudgetRef> {
    root.and_then(|r| crate::budget::Ledger::load_with_bank(r, &crate::words::Words::of(config)).ok())
        .map(|ledger| {
            let budgets: Vec<(String, String)> = ledger.budgets.iter().map(|b| (b.id.clone(), b.title.clone())).collect();
            ledger
                .lines
                .iter()
                .enumerate()
                .map(|(i, line)| BudgetRef {
                    uri: budget_uri(&line.budget, i),
                    title: line.label.clone(),
                    budget: budgets.iter().find(|(id, _)| *id == line.budget).map_or_else(|| line.budget.clone(), |(_, t)| t.clone()),
                    date: line.date.to_string(),
                    links: line.links.clone(),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// How long each kind took to read in `Loaded::read` (the `sioul-perf` line
/// of everything read, docs/building.md "Timing lines"): what a kept index
/// (docs/database.md, "The local index") saves, measured.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ReadTimes {
    pub total: std::time::Duration,
    pub tasks: std::time::Duration,
    pub events: std::time::Duration,
    pub contacts: std::time::Duration,
    pub notes: std::time::Duration,
    pub drafts: std::time::Duration,
    /// The mail's index of every account (`MailIndex::build_ranked`).
    pub mail: std::time::Duration,
    /// The budget's lines and the bank (`Ledger::load_with_bank`).
    pub ledger: std::time::Duration,
    pub projects: std::time::Duration,
    /// `links.toml`, the sites, the places.
    pub rest: std::time::Duration,
}

impl ReadTimes {
    /// Its line: counts and times only, never a name.
    pub fn line(&self, loaded: &Loaded) -> String {
        let ms = |d: std::time::Duration| d.as_millis();
        format!(
            "sioul-perf: everything read in {} ms: tasks {} ms ({}), events {} ms ({}), contacts {} ms ({}), notes {} ms ({}), drafts {} ms ({}), mail index {} ms ({} messages), ledger {} ms ({} lines), projects {} ms ({}), the rest {} ms",
            ms(self.total),
            ms(self.tasks),
            loaded.tasks.len(),
            ms(self.events),
            loaded.events.len(),
            ms(self.contacts),
            loaded.contacts.len(),
            ms(self.notes),
            loaded.vault.as_deref().map_or(0, |v| v.notes.len()),
            ms(self.drafts),
            loaded.drafts.len(),
            ms(self.mail),
            loaded.mail.len(),
            ms(self.ledger),
            loaded.budget.len(),
            ms(self.projects),
            loaded.projects.len(),
            ms(self.rest)
        )
    }
}

impl Loaded {
    /// The file of an event a tie may be written into: its calendar can be
    /// written, and it is no meeting with others, whose server would tell
    /// every guest (`agenda::with_others`, read in the file as it is now).
    pub fn writable_event(&self, uid: &str) -> Option<PathBuf> {
        let (path, text, writable) = self.event_file(uid)?;
        (writable && !crate::agenda::with_others(&text)).then_some(path)
    }

    /// An event's file, read as it is now: its path, its text, whether its calendar can be written.
    fn event_file(&self, uid: &str) -> Option<(PathBuf, String, bool)> {
        let event = self.events.iter().find(|e| e.uid == uid)?;
        let path = PathBuf::from(&event.key);
        let text = crate::files::read_to_string(&path).ok()?;
        let writable = crate::vdir::collections(crate::vdir::Kind::Calendars).into_iter().find(|c| path.starts_with(&c.dir)).is_some_and(|c| !c.read_only);
        Some((path, text, writable))
    }

    /// The task and the event's UID when `a` and `b` are a pair, a task and
    /// the appointment it prepares, named from either end (`pairs`).
    fn pair_of(&self, a: &str, b: &str) -> Option<(&Task, String)> {
        let (task, event) = match (kind_of(a), kind_of(b)) {
            (Kind::Task, Kind::Event) => (a, b),
            (Kind::Event, Kind::Task) => (b, a),
            _ => return None,
        };
        let task = self.tasks.iter().find(|t| t.uid == id_of(task))?;
        let event_uid = id_of(event);
        let lined = self.events.iter().find(|e| e.uid == event_uid).is_some_and(|e| e.links.iter().any(|l| l.rel == crate::pairs::PREPARATION && self.world().canonical(&l.uri) == task_uri(&task.uid)));
        (crate::pairs::appointment_of(task).as_deref() == Some(event_uid.as_str()) || lined).then_some((task, event_uid))
    }

    /// The line a task or an event holds to point at `other`.
    fn tie_line(&self, other: &str, in_task: bool) -> String {
        use crate::tasks::{ContactRef, Link, contact_line, link_line};
        let id = id_of(other);
        match kind_of(other) {
            Kind::Contact if in_task => contact_line(&ContactRef { name: self.world().describe(other).title, uri: other.to_string() }),
            Kind::Project => crate::tasks::project_line(&id),
            Kind::Note => link_line(&Link { uri: other.to_string(), label: String::new(), rel: "describedby".into() }),
            Kind::Task | Kind::Event => link_line(&Link { uri: format!("uid:{id}"), label: String::new(), rel: "related".into() }),
            _ => link_line(&Link { uri: other.to_string(), label: String::new(), rel: "related".into() }),
        }
    }

    /// `holder` with a tie to `other`, when it can hold one: a task of a list
    /// that can be written, an event of such a calendar, a note.
    fn holding(&self, holder: &str, other: &str, now: &jiff::Zoned) -> Option<Rewrite> {
        // A client's address is never written into a task, an event or a note, which
        // travel to servers and other programs: a client's ties are the clients' own
        // (`clients::ties::tie`, docs/clients.md).
        if kind_of(holder) == Kind::Client || kind_of(other) == Kind::Client {
            return None;
        }
        // A card's name and a message's address stay on the person's own devices when the
        // holder is shared (A3; review 25 R25-9, decided in the owner's place): a tie to a
        // contact or a mail is then never written into it, and goes to the local file.
        if private_tie(kind_of(other)) && matches!(kind_of(holder), Kind::Task | Kind::Event) && self.audience(holder) > 1 {
            return None;
        }
        let id = id_of(holder);
        match kind_of(holder) {
            Kind::Task => {
                let task = self.tasks.iter().find(|t| t.uid == id).filter(|t| !t.read_only)?;
                let text = crate::files::read_to_string(&task.key).ok()?;
                // A call or an outing given an office whose card has hours is ticked « Seulement
                // quand c'est ouvert » by the rules' preset `place-hours-followed`, never here.
                let lines = vec![self.tie_line(other, true)];
                let text = crate::tasks::add_lines(&text, &lines, now).ok()?;
                Some(Rewrite { kind: Kind::Task, path: PathBuf::from(&task.key), text })
            }
            Kind::Event => {
                let path = self.writable_event(&id)?;
                let text = crate::files::read_to_string(&path).ok()?;
                let text = crate::agenda::add_lines(&text, &[self.tie_line(other, false)])?;
                Some(Rewrite { kind: Kind::Event, path, text })
            }
            Kind::Note => {
                let vault = self.vault.as_deref()?;
                let path = vault.file(&notes::path_of(holder)?)?;
                let text = crate::files::read_to_string(&path).ok()?;
                Some(Rewrite { kind: Kind::Note, path, text: notes::add_front_link(&text, other) })
            }
            _ => None,
        }
    }

    /// The ties a task not written yet holds from its card (« Lier à… »
    /// before its title, creation design §2), written into its own text as
    /// `tie` would write them into it once made: the lines, and apart what a
    /// task never holds (a client's: the local file's, `LocalLinks`), nor,
    /// in a list others see (`audience` over 1), a contact's or a mail's
    /// (review 25 R25-9). Itself, a repeat and an empty address are left out.
    pub fn task_tie_lines(&self, uid: &str, others: &[String], audience: usize) -> (Vec<String>, Vec<String>) {
        let world = self.world();
        let me = task_uri(uid);
        let (mut lines, mut apart) = (Vec::new(), Vec::new());
        let mut seen = std::collections::BTreeSet::new();
        for other in others {
            let other = world.canonical(other.trim());
            if other.is_empty() || other == me || !seen.insert(other.clone()) {
                continue;
            }
            if kind_of(&other) == Kind::Client || (audience > 1 && private_tie(kind_of(&other))) {
                apart.push(other);
            } else {
                lines.push(self.tie_line(&other, true));
            }
        }
        (lines, apart)
    }

    /// Where a tie between `a` and `b` is written: in `a` when it can hold
    /// it, else in `b`; None when neither can (a message, a read-only
    /// calendar): it then goes in the local file.
    pub fn tie(&self, a: &str, b: &str, now: &jiff::Zoned) -> Option<Rewrite> {
        let world = self.world();
        let (a, b) = (world.canonical(a), world.canonical(b));
        if a == b {
            return None;
        }
        // In the end fewer people see (shared ties A3): nobody receives a line naming a thing
        // they will never have. Two ends seen alike: `a` first, as before.
        let (first, second) = if self.audience(&a) > self.audience(&b) { (&b, &a) } else { (&a, &b) };
        self.holding(first, second, now).or_else(|| self.holding(second, first, now))
    }

    /// How many people see a task or an event, by its list or calendar
    /// (`Collection::audience`); a note, a message and anything else: 1.
    fn audience(&self, uri: &str) -> usize {
        let id = id_of(uri);
        let folder = match kind_of(uri) {
            Kind::Task => self.tasks.iter().find(|t| t.uid == id).and_then(|t| Path::new(&t.key).parent().map(Path::to_path_buf)),
            Kind::Event => self.events.iter().find(|e| e.uid == id).and_then(|e| Path::new(&e.key).parent().map(Path::to_path_buf)),
            _ => None,
        };
        folder.and_then(|dir| crate::vdir::every_collection(crate::vdir::Kind::Calendars).into_iter().find(|c| c.dir == dir)).map_or(1, |c| c.audience())
    }

    /// The event's own tie to `other` (a note made for it, Add ▸ Note): its
    /// LINK, written only where `writable_event` allows; None otherwise, the
    /// tie then held by the other's end alone (a note's front matter).
    pub fn tie_into_event(&self, event_uid: &str, other: &str, now: &jiff::Zoned) -> Option<Rewrite> {
        self.holding(&event_uri(event_uid), &self.world().canonical(other), now).filter(|r| r.kind == Kind::Event)
    }

    /// Whether a tie between `a` and `b` stays written in a meeting with
    /// others, which is never written (`writable_event`): a line of an
    /// earlier build, or another program's, there to point at the other. A
    /// pair's own line is not one: the mark undoes it (`pairs::untie`).
    pub fn kept_in_meeting(&self, a: &str, b: &str) -> bool {
        let world = self.world();
        let (a, b) = (world.canonical(a), world.canonical(b));
        [(&a, &b), (&b, &a)].into_iter().any(|(holder, other)| {
            kind_of(holder) == Kind::Event
                && self.event_file(&id_of(holder)).is_some_and(|(_, text, _)| {
                    crate::agenda::with_others(&text) && crate::lines::unfold(&text).iter().any(|l| !(crate::lines::name(l) == "LINK" && crate::pairs::is_pair_link(&crate::tasks::link_of(l))) && points_at(&world, l, other))
                })
        })
    }

    /// What undoes a tie between `a` and `b`, wherever it is written: a
    /// task's LINK, CONTACT or REFID, an event's LINK or CONTACT, a note's front matter.
    /// The local file is the caller's (`LocalLinks::untie`). A step, a wait,
    /// a guest or a link in a note's text stay: they are changed where they are.
    pub fn untie(&self, a: &str, b: &str, now: &jiff::Zoned) -> Vec<Rewrite> {
        let world = self.world();
        let (a, b) = (world.canonical(a), world.canonical(b));
        let points_at = |line: &str, other: &str| points_at(&world, line, other);
        // A task and the appointment it prepares: undone by the pair's own rule
        // (`pairs::untie`: its date back, a meeting with others never written,
        // the mark when the event keeps its line), on the event as it is now;
        // what else ties the two goes after, as for any tie.
        let mut paired: BTreeMap<PathBuf, String> = BTreeMap::new();
        if let Some((task, event_uid)) = self.pair_of(&a, &b) {
            let fresh = self.event_file(&event_uid);
            let event = fresh.as_ref().map(|(path, text, writable)| crate::pairs::EventFile { path, text, writable: *writable });
            if let Ok(change) = crate::pairs::untie(task, &event_uid, event.as_ref(), now) {
                paired.extend(change.written);
            }
        }
        let mut out = Vec::new();
        for (holder, other) in [(&a, &b), (&b, &a)] {
            let id = id_of(holder);
            match kind_of(holder) {
                Kind::Task => {
                    if let Some(task) = self.tasks.iter().find(|t| t.uid == id).filter(|t| !t.read_only)
                        && let Ok(text) = crate::files::read_to_string(&task.key)
                    {
                        let path = PathBuf::from(&task.key);
                        let base = paired.remove(&path).unwrap_or_else(|| text.clone());
                        let less = if crate::lines::unfold(&base).iter().any(|l| points_at(l, other)) { crate::tasks::remove_lines(&base, |l| points_at(l, other), now).unwrap_or(base) } else { base };
                        if less != text {
                            out.push(Rewrite { kind: Kind::Task, path, text: less });
                        }
                    }
                }
                Kind::Event => {
                    if let Some(path) = self.writable_event(&id)
                        && let Ok(text) = crate::files::read_to_string(&path)
                    {
                        let base = paired.remove(&path).unwrap_or_else(|| text.clone());
                        let less = crate::agenda::remove_lines(&base, |l| points_at(l, other)).unwrap_or(base);
                        if less != text {
                            out.push(Rewrite { kind: Kind::Event, path, text: less });
                        }
                    }
                }
                Kind::Note => {
                    if let Some(vault) = self.vault.as_deref()
                        && let Some(path) = notes::path_of(holder).and_then(|p| vault.file(&p))
                        && let Ok(text) = crate::files::read_to_string(&path)
                    {
                        let (less, removed) = notes::remove_front_link(&text, |v| world.canonical(v) == **other);
                        if removed {
                            out.push(Rewrite { kind: Kind::Note, path, text: less });
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// A task's or an event's file that may hold a tie (`tie_link`,
    /// `relabel`): its path and its text; with `writable`, only one Sioul
    /// may write (a task of a list that can be written, an event that is no
    /// meeting with others, of a calendar that can be written).
    fn holder_text(&self, holder: &str, writable: bool) -> Option<(PathBuf, String)> {
        let id = id_of(holder);
        match kind_of(holder) {
            Kind::Task => {
                let task = self.tasks.iter().find(|t| t.uid == id).filter(|t| !writable || !t.read_only)?;
                let path = PathBuf::from(&task.key);
                let text = crate::files::read_to_string(&path).ok()?;
                Some((path, text))
            }
            Kind::Event if writable => {
                let path = self.writable_event(&id)?;
                let text = crate::files::read_to_string(&path).ok()?;
                Some((path, text))
            }
            Kind::Event => self.event_file(&id).map(|(path, text, _)| (path, text)),
            _ => None,
        }
    }

    /// The LINK line that holds a tie between `a` and `b` in a task or an
    /// event: the holder's kind and the link as its line writes it (its
    /// address, label and relation); None when no LINK line of either end
    /// holds it (a tie kept in Sioul's own file, a note's front matter, a
    /// contact's or a project's line, a step, a wait).
    pub fn tie_link(&self, a: &str, b: &str) -> Option<(Kind, crate::tasks::Link)> {
        let world = self.world();
        let (a, b) = (world.canonical(a), world.canonical(b));
        for (holder, other) in [(&a, &b), (&b, &a)] {
            let Some((_, text)) = self.holder_text(holder, false) else { continue };
            if let Some(line) = crate::lines::unfold(&text).into_iter().find(|l| crate::lines::name(l) == "LINK" && points_at(&world, l, other) && !crate::pairs::is_pair_link(&crate::tasks::link_of(l))) {
                return Some((kind_of(holder), crate::tasks::link_of(&line)));
            }
        }
        None
    }

    /// Where a tie between `a` and `b` is written: "task" or "event" (its
    /// LINK line), "sioul" (Sioul's own file), "note" (a note's front
    /// matter), or "" when another line holds it (a contact, a project, a
    /// step, a wait) or none does.
    pub fn tie_held_in(&self, a: &str, b: &str) -> &'static str {
        let world = self.world();
        let (a, b) = (world.canonical(a), world.canonical(b));
        if let Some((kind, _)) = self.tie_link(&a, &b) {
            return if kind == Kind::Task { "task" } else { "event" };
        }
        let between = |e: &Edge| {
            let (from, to) = (world.canonical(&e.from), world.canonical(&e.to));
            (from == a && to == b) || (from == b && to == a)
        };
        if self.local.links.iter().any(between) {
            return "sioul";
        }
        for (holder, other) in [(&a, &b), (&b, &a)] {
            if kind_of(holder) == Kind::Note
                && let Some(vault) = self.vault.as_deref()
                && let Some(path) = notes::path_of(holder).and_then(|p| vault.file(&p))
                && let Ok(text) = crate::files::read_to_string(&path)
                && notes::remove_front_link(&text, |v| world.canonical(v) == **other).1
            {
                return "note";
            }
        }
        ""
    }

    /// The tie between `a` and `b` given `label` and `rel`, in the LINK line
    /// that holds it in a task or an event Sioul may write (`relabelled`);
    /// None when no such line holds it.
    pub fn relabel(&self, a: &str, b: &str, label: &str, rel: &str, now: &jiff::Zoned) -> Option<Rewrite> {
        let world = self.world();
        let (a, b) = (world.canonical(a), world.canonical(b));
        for (holder, other) in [(&a, &b), (&b, &a)] {
            let Some((path, text)) = self.holder_text(holder, true) else { continue };
            if let Some(text) = relabelled(&world, kind_of(holder), &text, other, label, rel, now) {
                return Some(Rewrite { kind: kind_of(holder), path, text });
            }
        }
        None
    }

    /// Reads every task, event, contact, draft and link, the notes of the notes
    /// folder, and the headers of the mail kept for the configured accounts.
    /// Its cost goes to the log, by kind (`sioul-perf: everything read …`,
    /// `ReadTimes`): counts and times only.
    pub fn read(config: &crate::config::Config) -> Loaded {
        let (loaded, times) = Loaded::read_timed(config);
        eprintln!("{}", times.line(&loaded));
        loaded
    }

    /// `read`, with how long each kind took, said by no line.
    pub fn read_timed(config: &crate::config::Config) -> (Loaded, ReadTimes) {
        let began = std::time::Instant::now();
        let mut times = ReadTimes::default();
        let read_at = Some(std::time::SystemTime::now());
        let zone = crate::zone::current();
        let root = config.records_root();
        // The time since `since` into `into`, and the next step's start.
        fn timed(into: &mut std::time::Duration, since: &mut std::time::Instant) {
            *into = since.elapsed();
            *since = std::time::Instant::now();
        }
        let mut step = std::time::Instant::now();
        let budget = budget_refs(root.as_deref(), config);
        timed(&mut times.ledger, &mut step);
        let tasks = crate::tasks::all(&zone);
        timed(&mut times.tasks, &mut step);
        let mut events = crate::agenda::event_refs();
        // The person's own needs for each event, read here with them (review 27 R27-8): never by a card.
        crate::own_time::fill_own_needs(&mut events);
        // A meeting's place, from the person's own store too.
        crate::meeting_lines::fill_place_cards(&mut events);
        timed(&mut times.events, &mut step);
        let contacts = crate::contacts::all();
        timed(&mut times.contacts, &mut step);
        let projects = root.as_deref().and_then(|r| crate::projects::ProjectStore::load(r).ok()).map(|s| s.projects).unwrap_or_default();
        timed(&mut times.projects, &mut step);
        // The notes are the notes folder's, wherever Sioul's own lists live: read from
        // `root`, where the lists went once moved, the window showed no note at all.
        let vault = config.notes_root_path().as_deref().map(Vault::open).map(std::sync::Arc::new);
        timed(&mut times.notes, &mut step);
        let drafts = Draft::all();
        timed(&mut times.drafts, &mut step);
        let mail = std::sync::Arc::new(MailIndex::build_ranked(&MailIndex::roots_of(config)));
        timed(&mut times.mail, &mut step);
        let me = crate::persons::Persons::load(&crate::persons::Persons::default_path()).me;
        let loaded = Loaded {
            tasks,
            events,
            contacts,
            projects,
            vault,
            places: config.places(),
            drafts,
            mail,
            budget,
            local: LocalLinks::load(&LocalLinks::default_path()),
            sites: crate::sites::sites(config),
            read_at,
            my_places: crate::capture::places_of(&me),
            my_place_ids: crate::capture::label_ids(&me),
            days_folder: crate::days::folder_of(config.days_folder.as_deref().unwrap_or_default()).to_string_lossy().replace('\\', "/"),
        };
        timed(&mut times.rest, &mut step);
        times.total = began.elapsed();
        (loaded, times)
    }

    pub fn world(&self) -> World<'_> {
        World {
            tasks: &self.tasks,
            events: &self.events,
            contacts: &self.contacts,
            vault: self.vault.as_deref(),
            places: self.places.as_ref(),
            drafts: &self.drafts,
            mail: &self.mail,
            projects: &self.projects,
            budget: &self.budget,
            local: &self.local,
            sites: &self.sites,
            letters: Default::default(),
            uids: Default::default(),
            ties: None,
        }
    }

    /// The world with the tie index (`ties::TieIndex`, built from it) and the
    /// rule it is read by: `related` then reads every tie Sioul knows.
    pub fn world_with<'a>(&'a self, index: &'a crate::ties::TieIndex, rule: &'a dyn crate::ties::Rule) -> World<'a> {
        World { ties: Some(crate::ties::Ties { index, rule }), ..self.world() }
    }
}

#[cfg(test)]
mod tests {
    /// A new task's ties held on its card before its title (« Lier à… »): its own lines, as
    /// `tie` writes them into a task; itself, a repeat and an empty one left out; a client's
    /// apart, for the local file (creation design §2).
    #[test]
    fn a_new_task_s_held_ties_are_its_own_lines() {
        let loaded = Loaded::default();
        let held = ["sioul:project/garden", "sioul:task/new-1", "sioul:project/garden", "sioul:client/c-1", "  ", "sioul:note/plan.md", "sioul:event/e"].map(str::to_string);
        let (lines, apart) = loaded.task_tie_lines("new-1", &held, 1);
        assert_eq!(apart, ["sioul:client/c-1"]);
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert_eq!(lines[0], crate::tasks::project_line("garden"));
        assert!(lines[1].contains("describedby") && lines[1].contains("plan.md"), "{}", lines[1]);
        assert!(lines[2].to_ascii_lowercase().contains("uid:e") && lines[2].contains("related"), "{}", lines[2]);
    }

    use super::*;
    use crate::tasks::{ContactRef, Link, Relation};

    /// The read's timing line says counts and times, never what a thing is
    /// called (docs/building.md, "Timing lines").
    #[test]
    fn the_read_s_timing_line_says_counts_never_names() {
        let loaded = Loaded { tasks: vec![Task { uid: "t1".into(), title: "Call the notary".into(), ..Task::default() }], ..Loaded::default() };
        let line = ReadTimes::default().line(&loaded);
        assert!(line.starts_with("sioul-perf: everything read in 0 ms"), "{line}");
        assert!(line.contains("tasks 0 ms (1)"), "{line}");
        assert!(!line.contains("notary") && !line.contains("t1"), "{line}");
    }

    /// Once Sioul's lists moved out of the notes folder (docs/notes-folder.md), the notes
    /// are still read from the notes folder (found on a real session, 19 November 2026:
    /// they were read from where the lists went, and the Notes page showed none).
    #[test]
    fn the_notes_are_the_notes_folder_s_once_the_lists_moved() {
        crate::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-links-moved-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let notes = dir.join("Notes");
        std::fs::create_dir_all(&notes).unwrap();
        std::fs::write(notes.join("Plan.md"), "# Plan\n").unwrap();
        let mut config: crate::config::Config = toml::from_str(&format!("case_store = \"{}\"\n", notes.display().to_string().replace('\\', "/"))).unwrap();
        let before = Loaded::read(&config);
        assert_eq!(before.vault.as_deref().map(|v| v.notes.len()), Some(1), "before the move");
        config.storage = crate::storage::Storage { moved: 1, from: notes.display().to_string(), ..Default::default() };
        assert!(config.storage.is_moved() && config.records_root().is_some_and(|records| records != notes), "the lists live elsewhere");
        let after = Loaded::read(&config);
        assert_eq!(after.vault.as_deref().map(|v| v.root.clone()), Some(notes.clone()), "the notes folder, not where the lists went");
        assert_eq!(after.vault.as_deref().map(|v| v.notes.len()), Some(1), "its notes");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ties_go_where_they_can_be_written() {
        let dir = std::env::temp_dir().join(format!("sioul-ties-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("vault")).unwrap();
        let task_file = dir.join("t.ics");
        std::fs::write(&task_file, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:t\r\nSUMMARY:Call the CAF\r\nEND:VTODO\r\nEND:VCALENDAR\r\n").unwrap();
        std::fs::write(dir.join("vault/plan.md"), "# Plan\n").unwrap();
        let task = crate::tasks::task_of_text(&std::fs::read_to_string(&task_file).unwrap(), &jiff::tz::TimeZone::UTC).map(|mut t| {
            t.key = task_file.display().to_string();
            t
        });
        let loaded = Loaded {
            tasks: task.into_iter().collect(),
            vault: Some(Vault::open(&dir.join("vault")).into()),
            contacts: vec![Contact { uid: "jane".into(), name: "Jane".into(), ..Contact::default() }],
            ..Loaded::default()
        };
        let now = jiff::Zoned::now();
        // Into the task: it syncs to the phone.
        let tied = loaded.tie("sioul:task/t", "mid:abc@example.org", &now).unwrap();
        assert_eq!((tied.kind, tied.path.clone()), (Kind::Task, task_file.clone()));
        assert!(tied.text.contains("LINK;LINKREL=related;VALUE=URI:mid:abc@example.org"), "{}", tied.text);
        let to_jane = loaded.tie("mid:abc@example.org", "sioul:contact/jane", &now);
        assert_eq!(to_jane, None, "a message and a contact: the local file");
        // A card tied to a task: named as tasks are written since 26 November 2026, `urn:uuid:`.
        let jane = loaded.tie("sioul:contact/jane", "sioul:task/t", &now).unwrap();
        assert!(jane.text.contains("CONTACT;ALTREP=\"urn:uuid:jane\":Jane") && !jane.text.contains("sioul:contact"), "{}", jane.text);
        // A call given an office whose card has hours: the tie alone; the rules' preset
        // `place-hours-followed` ticks it (phase 18), never the tie.
        let call_file = dir.join("c.ics");
        let kind = crate::tasks::concept_line(&format!("{}call", crate::tasks::KIND_CONCEPT));
        std::fs::write(&call_file, format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:c\r\nSUMMARY:Call the office\r\n{kind}\r\nEND:VTODO\r\nEND:VCALENDAR\r\n")).unwrap();
        let call = crate::tasks::task_of_text(&std::fs::read_to_string(&call_file).unwrap(), &jiff::tz::TimeZone::UTC).map(|mut t| {
            t.key = call_file.display().to_string();
            t
        });
        assert_eq!(call.as_ref().map(|c| c.kind.as_str()), Some("call"));
        let office = Contact { uid: "office".into(), name: "Example office".into(), hours: crate::opening::CardHours { open: Some(crate::opening::Hours { value: "Mo-Fr 09:00-12:00".into(), ..Default::default() }), ..Default::default() }, ..Contact::default() };
        let with_office = Loaded { tasks: call.into_iter().collect(), contacts: vec![office, Contact { uid: "jane".into(), name: "Jane".into(), ..Contact::default() }], ..Loaded::default() };
        let ticked = with_office.tie("sioul:contact/office", "sioul:task/c", &now).unwrap();
        let read = crate::tasks::task_of_text(&ticked.text, &jiff::tz::TimeZone::UTC).unwrap();
        assert!(!read.office_hours && read.contacts.iter().any(|c| crate::contacts::names_card(&c.uri, "office")), "{}", ticked.text);
        let plain = with_office.tie("sioul:contact/jane", "sioul:task/c", &now).unwrap();
        assert!(!crate::tasks::task_of_text(&plain.text, &jiff::tz::TimeZone::UTC).unwrap().office_hours);
        // A client's address is never written into a task, an event or a note (docs/clients.md).
        let event_file = dir.join("e.ics");
        let event_text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:e\r\nDTSTART:20261203T100000Z\r\nSUMMARY:Facial\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        std::fs::write(&event_file, event_text).unwrap();
        let with_event = Loaded { events: vec![crate::agenda::EventRef { uid: "e".into(), key: event_file.display().to_string(), ..Default::default() }], ..Loaded { tasks: loaded.tasks.clone(), vault: Some(Vault::open(&dir.join("vault")).into()), ..Loaded::default() } };
        for (a, b) in [("sioul:event/e", "sioul:client/c-1"), ("sioul:client/c-1", "sioul:event/e"), ("sioul:task/t", "sioul:client/c-1"), ("sioul:note/plan.md", "sioul:client/c-1/db/k/r")] {
            assert_eq!(with_event.tie(a, b, &now), None, "{a} {b}");
            assert_eq!(with_event.tie_into_event("e", "sioul:client/c-1", &now), None);
        }
        assert_eq!(std::fs::read_to_string(&event_file).unwrap(), event_text, "the event's text as it was");
        // Into the note when the task is not one of the two.
        let noted = loaded.tie("mid:abc@example.org", "sioul:note/plan.md", &now).unwrap();
        assert_eq!(noted.kind, Kind::Note);
        assert!(noted.text.starts_with("---\nlinks:\n  - mid:abc@example.org\n---"), "{}", noted.text);
        // Undone where written.
        std::fs::write(&task_file, &tied.text).unwrap();
        std::fs::write(&noted.path, &noted.text).unwrap();
        let loaded = Loaded { vault: Some(Vault::open(&dir.join("vault")).into()), ..loaded };
        let undone = loaded.untie("mid:abc@example.org", "sioul:task/t", &now);
        assert_eq!(undone.len(), 1);
        assert!(!undone[0].text.contains("mid:abc@example.org"));
        let undone = loaded.untie("sioul:note/plan.md", "mid:abc@example.org", &now);
        assert_eq!(undone[0].text, "# Plan\n");
        // Ties kept here: a file that does not read is never written over with the one tie added.
        let kept = dir.join("links.toml");
        std::fs::write(&kept, "[[link]]\nfrom = \"mid:a@example.org\"\nto = ").unwrap();
        let mut local = LocalLinks::load(&kept);
        local.add("mid:a@example.org", "sioul:project/x", "project");
        assert!(local.save(&kept).is_err());
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), "[[link]]\nfrom = \"mid:a@example.org\"\nto = ");
        std::fs::remove_file(&kept).unwrap();
        local.save(&kept).unwrap();
        assert_eq!(LocalLinks::load(&kept), local);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A note's link to a message, written with angle brackets, bare or
    /// encoded, finds its tie and the message's file; one to a message that
    /// is not tied finds it by the index; one to a message not here, nothing.
    #[test]
    fn a_note_s_mail_link_is_one_address_however_spelled() {
        let dir = std::env::temp_dir().join(format!("sioul-link-spelling-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("vault")).unwrap();
        std::fs::write(dir.join("vault/plan.md"), "---\nlinks:\n  - mid:abc@example.org\n---\n# Plan\n\nSee <mid:abc@example.org>.\n").unwrap();
        let mut mail = MailIndex::default();
        let message = dir.join("mail/cur/1.U1-1.sioul");
        mail.insert("abc@example.org", crate::mailindex::MailRef { path: message.clone(), subject: "The plan".into(), ..Default::default() });
        let other = dir.join("mail/cur/2.U1-2.sioul");
        mail.insert("other@example.org", crate::mailindex::MailRef { path: other.clone(), subject: "Another".into(), ..Default::default() });
        let loaded = Loaded { vault: Some(Vault::open(&dir.join("vault")).into()), mail: mail.into(), ..Loaded::default() };
        let world = loaded.world();
        for href in ["mid:<abc@example.org>", "mid:abc@example.org", "mid:abc%40example.org", " mid:%3Cabc%40example.org%3E"] {
            let target = world.link_target("sioul:note/plan.md", href);
            assert_eq!((target.kind, target.key.as_str(), target.found), (Kind::Mail, message.to_str().unwrap(), true), "{href}");
        }
        let untied = world.link_target("sioul:note/plan.md", "mid:<other@example.org>");
        assert_eq!(untied.key, other.display().to_string(), "not tied: found by the index");
        assert!(!world.link_target("sioul:note/plan.md", "mid:gone@example.org").found);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Item 13 of 9 October: the window and an agent writing at once. Eight
    /// writers tie things at the same moment, in the file of ties kept here,
    /// into one note's front matter, and make a note of the same title: each
    /// reads the file again under its lock, so no tie and no note is lost,
    /// and no two notes take one name.
    #[test]
    fn two_writers_at_once_lose_nothing() {
        let dir = std::env::temp_dir().join(format!("sioul-ties-writers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (vault_dir, state) = (dir.join("vault"), dir.join("state"));
        std::fs::create_dir_all(&vault_dir).unwrap();
        // Sioul's state folder is there (made at start); a lock's folder outside Sioul's own is never made.
        std::fs::create_dir_all(&state).unwrap();
        std::fs::write(vault_dir.join("plan.md"), "# Plan\n").unwrap();
        let kept = dir.join("links.toml");
        let loaded = Loaded { vault: Some(Vault::open(&vault_dir).into()), ..Loaded::default() };
        let now = jiff::Zoned::now();
        std::thread::scope(|s| {
            for writer in 0..8 {
                let (kept, loaded, now, vault_dir, state) = (&kept, &loaded, &now, &vault_dir, &state);
                s.spawn(move || {
                    for n in 0..25 {
                        let edge = Edge { from: format!("mid:{writer}-{n}@example.org"), to: "sioul:project/x".into(), how: "project".into() };
                        assert!(LocalLinks::add_all(kept, &[edge]).unwrap());
                    }
                    // The note read again under the notes' lock, then written.
                    let written: Result<(), crate::filelock::LockRefused> = notes::with_lock_in(state, || {
                        let change = loaded.tie(&format!("mid:note-{writer}@example.org"), "sioul:note/plan.md", now).unwrap();
                        assert_eq!(change.kind, Kind::Note);
                        notes::write(vault_dir, "plan.md", &change.text).unwrap();
                        Ok(())
                    });
                    written.unwrap();
                    notes::create_in(state, vault_dir, "", "Meeting", &format!("# Meeting\n\nWriter {writer}\n")).unwrap();
                });
            }
        });
        let local = LocalLinks::load(&kept);
        assert_eq!(local.links.len(), 200, "every tie kept");
        let plan = std::fs::read_to_string(vault_dir.join("plan.md")).unwrap();
        for writer in 0..8 {
            assert!(plan.contains(&format!("mid:note-{writer}@example.org")), "{plan}");
        }
        let made: Vec<String> = (0..8).map(|n| if n == 0 { "Meeting.md".to_string() } else { format!("Meeting {}.md", n + 1) }).collect();
        let texts: BTreeSet<String> = made.iter().map(|name| std::fs::read_to_string(vault_dir.join(name)).unwrap()).collect();
        assert_eq!(texts.len(), 8, "eight notes, none written over: {texts:?}");
        assert!(state.join(".notes.lock").exists() && !vault_dir.join(".notes.lock").exists(), "the lock in Sioul's state, never in the notes");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ties_read_both_ways() {
        let certificate = Task {
            uid: "certificate".into(),
            title: "Ask for the certificate".into(),
            key: "/cal/certificate.ics".into(),
            links: vec![
                Link { uri: "sioul:note/admin/letters.md".into(), label: String::new(), rel: "describedby".into() },
                Link { uri: "mid:<abc@caf.example>".into(), label: String::new(), rel: "via".into() },
                Link { uri: "uid:meeting".into(), label: String::new(), rel: "related".into() },
            ],
            relations: vec![Relation { kind: "DEPENDS-ON".into(), uid: "form".into(), gap: 0, months: 0, ..Default::default() }],
            contacts: vec![ContactRef { name: "School".into(), uri: "sioul:contact/school".into() }],
            projects: vec!["school".into()],
            ..Task::default()
        };
        let form = Task { uid: "form".into(), title: "Fill the form".into(), ..Task::default() };
        let meeting = EventRef { uid: "meeting".into(), summary: "Meeting".into(), start: 1_791_000_000, ..EventRef::default() };
        let vault = Vault {
            root: PathBuf::from("/vault"),
            notes: vec![notes::read("admin/letters.md", "# Outbox\n\nSee [the task](sioul:task/certificate).\n"), notes::read("plan.md", "# Plan\n\n[[letters]]\n")],
            folders: vec!["admin".into()],
        };
        let mut local = LocalLinks::default();
        local.add("mid:abc@caf.example", "sioul:contact/caf", "contact");
        let (tasks, events) = (vec![certificate, form], vec![meeting]);
        let world = World { tasks: &tasks, events: &events, contacts: &[], vault: Some(&vault), places: None, drafts: &[], mail: &MailIndex::default(), projects: &[], budget: &[], local: &local, sites: &[], letters: Default::default(), uids: Default::default(), ties: None };
        let related = world.related("sioul:task/certificate");
        let seen: Vec<(Kind, &str, &str)> = related.iter().map(|r| (r.kind, r.how.as_str(), r.uri.as_str())).collect();
        assert_eq!(
            seen,
            vec![
                (Kind::Task, "waits-for", "sioul:task/form"),
                (Kind::Event, "link", "sioul:event/meeting"),
                (Kind::Mail, "source", "mid:abc@caf.example"),
                (Kind::Note, "note", "sioul:note/admin/letters.md"),
                (Kind::Contact, "contact", "sioul:contact/school"),
                (Kind::Project, "project", "sioul:project/school"),
            ]
        );
        assert_eq!(world.related("sioul:task/form")[0].how, "unblocks");
        // The mail knows the task it made, and the contact kept locally.
        let mail: Vec<String> = world.related("mid:<abc@caf.example>").into_iter().map(|r| r.how).collect();
        assert_eq!(mail, vec!["made", "contact"]);
        assert_eq!(world.describe("sioul:task/form").title, "Fill the form");
        assert!(!world.describe("sioul:task/gone").found);
        assert_eq!(id_of(&task_uri("a/b c")), "a/b c");
        // Searching: words anywhere, accents aside, the thing itself left out.
        let found: Vec<String> = world.search("meeting", None, "", 10).into_iter().map(|r| r.uri).collect();
        assert_eq!(found, vec!["sioul:event/meeting"]);
        let found: Vec<String> = world.search("CERTIFICATE ask", Some(Kind::Task), "", 10).into_iter().map(|r| r.uri).collect();
        assert_eq!(found, vec!["sioul:task/certificate"]);
        assert!(world.search("form", None, "sioul:task/form", 10).is_empty());
        assert_eq!(world.search("", None, "", 10).len(), 5, "typed nothing: some of each kind");
        // Accented ids and notes keep their address: read back as they were, the same once made canonical.
        assert_eq!(id_of(&task_uri("tâche/1")), "tâche/1");
        assert_eq!(world.canonical(&notes::uri_of("Santé/impôts.md")), notes::uri_of("Santé/impôts.md"));
        // Handed to the system only when safe: the web, a file here; not a program's scheme, nor another computer's share.
        assert_eq!(world.describe("https://example.org/a").key, "https://example.org/a");
        // A person named by words alone (review 28 R28-11): the words read back, never opened.
        let named = world.describe(&name_uri("Zz Noé"));
        assert_eq!((named.title.as_str(), named.key.as_str(), named.detail.as_str(), named.found), ("Zz Noé", "", "", true));
        assert_eq!(world.describe("file:///home/a/scan.pdf").key, "file:///home/a/scan.pdf");
        assert!(world.describe("ms-msdt:/id PCWDiagnostic").key.is_empty() && world.describe("file://attacker.example/share/x").key.is_empty());
        for share in ["file:%2F%2Fattacker.example/share/a.pdf", "file:///%2Fattacker.example/share/a.pdf", "file:////attacker.example/a.pdf", "file:/%5cattacker.example/a.pdf", "FILE:\\\\attacker.example\\a.pdf"] {
            assert!(!openable(share), "{share}");
        }
        for here in ["file:///home/a%20b.pdf", "file:/home/a.pdf", "file://localhost/home/a.pdf", "file:///C:/a.pdf", "file://C:\\a.pdf"] {
            assert!(openable(here), "{here}");
        }
        // A program on this computer, from a synced task: shown by its name, its folder opens, never it.
        let program = world.describe("file:///home/a/Downloads/update%20now.desktop");
        assert_eq!((program.title.as_str(), program.key.as_str(), program.program), ("update now.desktop", "file:///home/a/Downloads/", true));
        assert!(is_program("C:\\Users\\a\\setup.EXE") && is_program("/Applications/Tool.app/") && !is_program("/home/a/scan.pdf"));
        // Files that install, connect or run when opened, from a site too (docs/sites.md, "Downloads").
        for name in ["app.flatpak", "start.jnlp", "office.rdp", "a.appinstaller", "fix.diagcab", "dark.theme", "dark.themepack", "find.searchconnector-ms", "wifi.mobileconfig", "tool.pyz", "tool.pyzw", "cached.pyc", "add.xll", "box.wsb", "update.msu", "run.pl", "run.rb", "index.php"] {
            assert!(is_program(name), "{name}");
        }
        // Android's installers: a phone's list, apart; a computer's is as it was.
        assert!(is_phone_program("/sdcard/Download/App.APK") && is_phone_program("bundle.apks ") && is_phone_program("game.xapk") && is_phone_program("split.apkm"));
        assert!(!is_phone_program("apk.pdf") && !is_phone_program("setup.exe") && !is_program("app.apk"));
    }

    #[test]
    fn a_project_written_before_the_name_changed_still_opens() {
        // New addresses say "project"; the first form, "case", reads as the same project.
        assert_eq!(project_uri("taxes 2025"), "sioul:project/taxes%202025");
        assert_eq!((kind_of("sioul:case/taxes"), kind_of("sioul:project/taxes")), (Kind::Project, Kind::Project));
        assert_eq!(id_of("sioul:case/taxes%202025"), "taxes 2025");
        let housing = Project { id: "housing".into(), title: "Housing".into(), ..Project::default() };
        // Ties kept here before: a message tied with the old address and the old word.
        let mut local = LocalLinks::default();
        local.add("mid:caf-1@caf.example", "sioul:case/housing", "case");
        local.add("mid:caf-2@caf.example", "sioul:project/housing", "project");
        assert_eq!(mail_projects(&local).into_iter().collect::<Vec<_>>(), [("caf-1@caf.example".to_string(), "housing".to_string()), ("caf-2@caf.example".to_string(), "housing".to_string())]);
        // A note's front matter naming it the old way, and a task by its REFID.
        let vault = Vault { root: PathBuf::from("/vault"), notes: vec![notes::read("lease.md", "---\ncase: housing\n---\n# Lease\n"), notes::read("rent.md", "# Rent\n\nFor [housing](sioul:project/housing).\n")], folders: Vec::new() };
        let tasks = vec![Task { uid: "rent".into(), title: "Pay the rent".into(), projects: vec!["housing".into()], ..Task::default() }];
        let projects = vec![housing];
        let world = World { tasks: &tasks, events: &[], contacts: &[], vault: Some(&vault), places: None, drafts: &[], mail: &MailIndex::default(), projects: &projects, budget: &[], local: &local, sites: &[], letters: Default::default(), uids: Default::default(), ties: None };
        assert_eq!(world.canonical("sioul:case/housing"), "sioul:project/housing");
        for address in ["sioul:case/housing", "sioul:project/housing"] {
            let mut tied: Vec<(Kind, String, String)> = world.related(address).into_iter().map(|r| (r.kind, r.how, r.uri)).collect();
            tied.sort();
            assert_eq!(
                tied,
                [
                    (Kind::Task, "in-project".to_string(), "sioul:task/rent".to_string()),
                    (Kind::Mail, "in-project".to_string(), "mid:caf-1@caf.example".to_string()),
                    (Kind::Mail, "in-project".to_string(), "mid:caf-2@caf.example".to_string()),
                    (Kind::Note, "in-project".to_string(), "sioul:note/lease.md".to_string()),
                    (Kind::Note, "in-project".to_string(), "sioul:note/rent.md".to_string()),
                ],
                "{address}"
            );
            assert_eq!(world.describe(address).title, "Housing");
        }
        assert_eq!(world.related("mid:caf-1@caf.example")[0].how, "project");
        // Untied, however the tie was written.
        let mut kept = local.clone();
        assert!(kept.untie(&world, "sioul:project/housing", "mid:caf-1@caf.example"));
        assert_eq!(kept.links.len(), 1);
    }
    /// A letter named by its sender from the letters' file of the notes
    /// folder, never by its id; its id when the file has it not (review of
    /// part 4, later 11).
    #[test]
    fn a_letter_is_named_by_its_sender() {
        let root = std::env::temp_dir().join(format!("sioul-links-letter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let letter = crate::letters::Letter { id: "2026-10-28-1a2b".into(), status: "new".into(), reading: crate::letters::Reading { sender: "CAF".into(), ..Default::default() }, ..Default::default() };
        crate::letters::Letters::change(&root, |letters| letters.put(letter)).unwrap();
        let vault = Vault::open(&root);
        let local = LocalLinks::default();
        let world = World { tasks: &[], events: &[], contacts: &[], vault: Some(&vault), places: None, drafts: &[], mail: &MailIndex::default(), projects: &[], budget: &[], local: &local, sites: &[], letters: Default::default(), uids: Default::default(), ties: None };
        let named = world.describe("sioul:letter/2026-10-28-1a2b");
        assert_eq!((named.kind, named.title.as_str(), named.found), (Kind::Letter, "CAF", true));
        assert_eq!(world.describe("sioul:letter/elsewhere").title, "elsewhere");
        // Read once for all (review of e5bd27b, later 5): the file gone, the next letter is named still.
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(world.describe("sioul:letter/2026-10-28-1a2b").title, "CAF");
    }

    /// The shape that failed (a calendar's repeating event with one time moved, and two
    /// older one-off events of nearly its title, in other calendars): each row used to say the
    /// series' first start, a week back, and named none of its times to come.
    #[test]
    fn a_repeating_event_is_found_by_its_times_to_come() {
        crate::config::stand_ins_only();
        use crate::vdir;
        let here = vdir::create_fresh(vdir::Kind::Calendars, vdir::LOCAL, "Search here", None, &["VEVENT"]).unwrap();
        let cloud = vdir::create_fresh(vdir::Kind::Calendars, "search-cloud", "Search cloud", None, &["VEVENT"]).unwrap();
        let series = vdir::create_fresh(vdir::Kind::Calendars, "search-cloud", "Search series", None, &["VEVENT"]).unwrap();
        // Its calendars taken out when it ends, whatever happened. Its series repeats for ever: left
        // behind, it was every other day of the far years that the window's tests of What comes read,
        // run after this crate's tests on the same stand-in folders (TODO 15az, 16 December 2026).
        struct Gone(Vec<std::path::PathBuf>);
        impl Drop for Gone {
            fn drop(&mut self) {
                for dir in &self.0 {
                    let _ = std::fs::remove_dir_all(dir);
                }
            }
        }
        let _gone = Gone(vec![here.dir.clone(), cloud.dir.clone(), series.dir.clone()]);
        let now = crate::zone::now().timestamp().as_second();
        // Every other day at 10:00 UTC, begun a little over a week ago; its next time moved by five minutes.
        let first = now - now.rem_euclid(86_400) - 8 * 86_400 + 10 * 3_600;
        let next = (0..).map(|k| first + k * 2 * 86_400).find(|at| *at > now).unwrap();
        let utc = crate::moves::utc;
        let text = format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:search-series\r\nDTSTAMP:20261001T100000Z\r\nDTSTART:{start}\r\nDURATION:PT30M\r\nRRULE:FREQ=DAILY;INTERVAL=2\r\nSUMMARY:Morning routine\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:search-series\r\nDTSTAMP:20261001T100000Z\r\nRECURRENCE-ID:{rid}\r\nDTSTART:{moved}\r\nDURATION:PT30M\r\nSUMMARY:Morning routine\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
            start = utc(first),
            rid = utc(next),
            moved = utc(next + 300)
        );
        std::fs::write(series.dir.join("series.ics"), &text).unwrap();
        let one = |uid: &str, title: &str, at: i64| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261001T100000Z\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:{title}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(at), utc(at + 3_600));
        std::fs::write(here.dir.join("one.ics"), one("search-one", "Morning routine at the desk", first - 40 * 86_400)).unwrap();
        std::fs::write(cloud.dir.join("two.ics"), one("search-two", "Morning routine old", first - 60 * 86_400)).unwrap();
        let ours = |e: &crate::agenda::EventRef| [&here.dir, &cloud.dir, &series.dir].iter().any(|dir| std::path::Path::new(&e.key).parent() == Some(dir.as_path()));
        let events: Vec<_> = crate::agenda::event_refs().into_iter().filter(ours).collect();
        assert_eq!(events.len(), 3);
        let loaded = Loaded { events, ..Loaded::default() };
        let world = loaded.world();
        // The task form's field: its next times, one row each, the moved one where it is now, named as it was.
        let rows = world.search_events("morning", "", 40, 3);
        assert_eq!(rows.len(), 5, "{rows:?}");
        assert!(rows[..3].iter().all(|r| r.uri == "sioul:event/search-series" && r.when.is_some_and(|w| w > now)), "{rows:?}");
        assert_eq!((rows[0].when, rows[0].rid.as_str()), (Some(next + 300), utc(next).as_str()));
        assert_eq!((rows[1].when, rows[1].rid.as_str()), (Some(next + 2 * 86_400), utc(next + 2 * 86_400).as_str()));
        assert_eq!([rows[3].uri.as_str(), rows[4].uri.as_str()], ["sioul:event/search-one", "sioul:event/search-two"], "what was, the newest first");
        assert!(rows[3].rid.is_empty() && rows[3].key.ends_with("one.ics"));
        // The link picker: the event once, a link names the whole of it, by its next time.
        let plain = world.search("morning", Some(Kind::Event), "", 40);
        assert_eq!(plain.iter().map(|r| r.uri.as_str()).collect::<Vec<_>>(), ["sioul:event/search-series", "sioul:event/search-one", "sioul:event/search-two"]);
        assert_eq!((plain[0].when, plain[0].rid.as_str()), (Some(next + 300), ""));
        // What comes first whatever the limit cuts: a title that does not start with the words,
        // behind a hundred past titles that do.
        let past: Vec<crate::agenda::EventRef> = (0..100).map(|k| crate::agenda::EventRef { key: format!("/gone/{k}.ics"), uid: format!("past-{k}"), summary: format!("Budget review {k}"), start: now - (k + 1) * 86_400, ..Default::default() }).collect();
        let coming = crate::agenda::EventRef { key: "/gone/coming.ics".into(), uid: "coming".into(), summary: "Yearly budget".into(), start: now + 86_400, ..Default::default() };
        let crowd = Loaded { events: past.into_iter().chain([coming]).collect(), ..Loaded::default() };
        let world = crowd.world();
        let cut = world.search("budget", None, "", 40);
        assert_eq!((cut.len(), cut[0].uri.as_str()), (40, "sioul:event/coming"));
    }

    /// An event whose file holds changed times alone, its series kept on
    /// the organizer's side (10 November 2026: the pickers never found it):
    /// the task form's field offers its times to come, each named by its
    /// RECURRENCE-ID; the link picker the event once, by its next time.
    #[test]
    fn an_event_of_changed_times_alone_is_found() {
        crate::config::stand_ins_only();
        use crate::vdir;
        let calendar = vdir::create(vdir::Kind::Calendars, "search-times", "Search times", None, &["VEVENT"]).unwrap();
        let now = crate::zone::now().timestamp().as_second();
        let utc = crate::moves::utc;
        // Two times of a weekly meeting, the second moved an hour later; its first a week ago.
        let first = now - now.rem_euclid(86_400) - 7 * 86_400 + 9 * 3_600;
        let (coming, moved) = (first + 14 * 86_400, first + 14 * 86_400 + 3_600);
        let time = |rid: i64, start: i64| format!("BEGIN:VEVENT\r\nUID:search-times\r\nDTSTAMP:20261101T080000Z\r\nRECURRENCE-ID:{}\r\nDTSTART:{}\r\nDURATION:PT45M\r\nSUMMARY:Quarterly planning\r\nORGANIZER:mailto:camille@example.org\r\nATTENDEE:mailto:you@example.org\r\nEND:VEVENT\r\n", utc(rid), utc(start));
        let text = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{}{}END:VCALENDAR\r\n", time(first, first), time(coming, moved));
        std::fs::write(calendar.dir.join("times.ics"), &text).unwrap();
        let events: Vec<_> = crate::agenda::event_refs().into_iter().filter(|e| std::path::Path::new(&e.key).parent() == Some(calendar.dir.as_path())).collect();
        assert_eq!(events.len(), 1, "{events:?}");
        let loaded = Loaded { events, ..Loaded::default() };
        let world = loaded.world();
        let rows = world.search_events("planning", "", 40, 3);
        assert_eq!(rows.iter().map(|r| (r.uri.as_str(), r.when, r.rid.as_str())).collect::<Vec<_>>(), [("sioul:event/search-times", Some(moved), utc(coming).as_str())], "its time to come, where it is now, named as it was");
        let plain = world.search("planning", Some(Kind::Event), "", 40);
        assert_eq!(plain.iter().map(|r| (r.uri.as_str(), r.when, r.rid.as_str())).collect::<Vec<_>>(), [("sioul:event/search-times", Some(moved), "")]);
        assert_eq!(world.describe("sioul:event/search-times").title, "Quarterly planning");
    }
    /// A letter described from the places the caller read, once moved: its
    /// list in the records, never the device's own configuration read from
    /// inside (review S36).
    #[test]
    fn a_letter_is_read_from_the_places_given() {
        let dir = std::env::temp_dir().join(format!("sioul-links-places-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("vault")).unwrap();
        std::fs::create_dir_all(dir.join("records").join("letters")).unwrap();
        std::fs::write(dir.join("records/letters/letters.toml"), "[[letter]]\nid = \"l1\"\nfile = \"2026/l1.pdf\"\nkind = \"other\"\nstatus = \"new\"\nsender = \"Example Office\"\n").unwrap();
        let places = crate::storage::Places::apart(&dir.join("records"), Some(&dir.join("vault")), &dir.join("Papers"), &dir.join("Letters"));
        let loaded = Loaded { vault: Some(Vault::open(&dir.join("vault")).into()), places: Some(places), ..Loaded::default() };
        let described = loaded.world().describe(&letter_uri("l1"));
        assert_eq!(described.title, "Example Office", "{described:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Shared ties A3: a tie between a task of a list shared with someone (a
    /// reader counts) and a private one is written in the private one, whichever
    /// is named first; a tie to a task or an event not here is shown nowhere.
    #[test]
    fn a_tie_goes_in_the_end_fewer_people_see_and_one_to_nothing_here_is_hidden() {
        crate::config::stand_ins_only();
        let shared = crate::vdir::create_fresh(crate::vdir::Kind::Calendars, crate::vdir::LOCAL, "Ties shared", None, &["VTODO"]).unwrap();
        let mine = crate::vdir::create_fresh(crate::vdir::Kind::Calendars, crate::vdir::LOCAL, "Ties mine", None, &["VTODO"]).unwrap();
        let mut state = crate::vdir::State::load(&shared.state_path());
        state.shared_with = vec!["sam".into()];
        state.save(&shared.state_path()).unwrap();
        assert_eq!((shared.audience(), mine.audience()), (2, 1));
        let write = |dir: &Path, uid: &str| {
            let path = dir.join(format!("{uid}.ics"));
            std::fs::write(&path, format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:{uid}\r\nSUMMARY:{uid}\r\nEND:VTODO\r\nEND:VCALENDAR\r\n")).unwrap();
            Task { uid: uid.into(), title: uid.into(), key: path.to_string_lossy().into_owned(), ..Task::default() }
        };
        let tasks = vec![write(&shared.dir, "shopping"), write(&mine.dir, "my-note-task")];
        let loaded = Loaded { tasks, ..Loaded::default() };
        let now = jiff::Zoned::now();
        for (a, b) in [("sioul:task/shopping", "sioul:task/my-note-task"), ("sioul:task/my-note-task", "sioul:task/shopping")] {
            let change = loaded.tie(a, b, &now).unwrap();
            assert_eq!(change.path, mine.dir.join("my-note-task.ics"), "written in the private end, whichever is named first");
        }
        // A line naming a task nobody here has: kept in the file, shown nowhere.
        let named = std::fs::read_to_string(&loaded.tasks[0].key).unwrap().replace("END:VTODO", "X-SIOUL-LINK;LINKREL=related;VALUE=URI:sioul:task/theirs-alone\r\nEND:VTODO");
        std::fs::write(&loaded.tasks[0].key, &named).unwrap();
        let read = crate::tasks::task_of_text(&named, &crate::zone::current()).unwrap();
        let loaded = Loaded { tasks: vec![Task { key: loaded.tasks[0].key.clone(), ..read }, loaded.tasks[1].clone()], ..Loaded::default() };
        assert!(loaded.world().related("sioul:task/shopping").iter().all(|r| r.uri != "sioul:task/theirs-alone"), "hidden");
        let _ = std::fs::remove_dir_all(&shared.dir);
        let _ = std::fs::remove_dir_all(&mine.dir);
    }

    /// Regression (review 25 R25-9, decided in the owner's place): a tie to a
    /// contact or a mail is never written into a task of a list others see,
    /// whether the person shares it or someone shares it with the person; it
    /// goes to the local file (`tie` gives none). A private list holds it as
    /// before; a tie between two tasks is written as before.
    #[test]
    fn a_tie_to_a_card_or_a_mail_stays_off_a_shared_list() {
        crate::config::stand_ins_only();
        let shared = crate::vdir::create_fresh(crate::vdir::Kind::Calendars, crate::vdir::LOCAL, "Ties to cards shared", None, &["VTODO"]).unwrap();
        let mine = crate::vdir::create_fresh(crate::vdir::Kind::Calendars, crate::vdir::LOCAL, "Ties to cards mine", None, &["VTODO"]).unwrap();
        let theirs = crate::vdir::create_fresh(crate::vdir::Kind::Calendars, crate::vdir::LOCAL, "Ties to cards theirs", None, &["VTODO"]).unwrap();
        let mut state = crate::vdir::State::load(&shared.state_path());
        state.shared_with = vec!["sam@example.org".into()];
        state.save(&shared.state_path()).unwrap();
        let mut state = crate::vdir::State::load(&theirs.state_path());
        state.owned = Some(false);
        state.save(&theirs.state_path()).unwrap();
        let write = |dir: &Path, uid: &str| {
            let path = dir.join(format!("{uid}.ics"));
            std::fs::write(&path, format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:{uid}\r\nSUMMARY:{uid}\r\nEND:VTODO\r\nEND:VCALENDAR\r\n")).unwrap();
            Task { uid: uid.into(), title: uid.into(), key: path.to_string_lossy().into_owned(), ..Task::default() }
        };
        let tasks = vec![write(&shared.dir, "c-shared"), write(&mine.dir, "c-mine"), write(&theirs.dir, "c-theirs")];
        let loaded = Loaded { tasks, ..Loaded::default() };
        let now = jiff::Zoned::now();
        for other in ["sioul:contact/doctor-card", "mid:note@example.org"] {
            assert!(loaded.tie("sioul:task/c-shared", other, &now).is_none(), "a list the person shares: {other}");
            assert!(loaded.tie(other, "sioul:task/c-theirs", &now).is_none(), "a list shared with the person: {other}");
            assert_eq!(loaded.tie("sioul:task/c-mine", other, &now).map(|c| c.path), Some(mine.dir.join("c-mine.ics")), "a private list holds it: {other}");
        }
        assert!(loaded.tie("sioul:task/c-shared", "sioul:task/c-theirs", &now).is_some(), "two shared things: written as before");
        let (lines, apart) = loaded.task_tie_lines("new-2", &["sioul:contact/doctor-card".to_string(), "sioul:task/c-shared".to_string()], 2);
        assert_eq!((lines.len(), apart), (1, vec!["sioul:contact/doctor-card".to_string()]), "a new task of a shared list");
        for dir in [&shared.dir, &mine.dir, &theirs.dir] {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// Review 26 R26-3: every writer's one door. A task in a list others see
    /// keeps no tie to a mail or a card, nor a person named, new to it: they
    /// come back as the local file's ties (a card by its address, a name with
    /// no card with none); what it held before stays; a list the person alone
    /// sees keeps them all.
    #[test]
    fn a_shared_list_s_task_keeps_no_mail_nor_person() {
        use crate::tasks::{ContactRef, Link, TaskEdit};
        let link = |uri: &str| Link { uri: uri.into(), label: String::new(), rel: "via".into() };
        let edit = TaskEdit {
            links: vec![link("mid:zz@example.org"), link("sioul:mail/home/0a1b"), link("https://example.org/form"), link("uid:other-task")],
            contacts: vec![ContactRef { name: "Zz Card".into(), uri: "sioul:contact/zz-card".into() }, ContactRef { name: "Zz <zz@example.org>".into(), uri: String::new() }, ContactRef { name: "Zz Other".into(), uri: "urn:uuid:zz-other".into() }],
            ..TaskEdit::default()
        };
        let mut mine = edit.clone();
        assert!(kept_off_shared(&mut mine, None, 1).is_empty());
        assert_eq!(mine, edit, "a list the person alone sees keeps all");
        let mut shared = edit.clone();
        let apart = kept_off_shared(&mut shared, None, 2);
        assert_eq!(apart, ["mid:zz@example.org", "sioul:mail/home/0a1b", "sioul:contact/zz-card", "name:Zz%20%3Czz@example.org%3E", "sioul:contact/zz-other"]);
        assert_eq!(shared.links.iter().map(|l| l.uri.as_str()).collect::<Vec<_>>(), ["https://example.org/form", "uid:other-task"]);
        assert!(shared.contacts.is_empty(), "a name with no card goes too: {:?}", shared.contacts);
        // A name with no card is kept in the local file, never lost, and said as typed (review 27 R27-5).
        assert!(kept_off_words(&apart).contains("Zz <zz@example.org>"), "{}", kept_off_words(&apart));
        let mut named = TaskEdit { contacts: vec![ContactRef { name: "Noé".into(), uri: String::new() }], ..TaskEdit::default() };
        assert_eq!(kept_off_shared(&mut named, None, 2), ["name:Noé"]);
        // What the task held before stays where it is.
        let had = Task { links: vec![link("mid:zz@example.org")], contacts: vec![edit.contacts[0].clone()], ..Task::default() };
        let mut again = edit.clone();
        let apart = kept_off_shared(&mut again, Some(&had), 3);
        assert_eq!(apart, ["sioul:mail/home/0a1b", "name:Zz%20%3Czz@example.org%3E", "sioul:contact/zz-other"]);
        assert!(again.links.iter().any(|l| l.uri == "mid:zz@example.org") && again.contacts == vec![edit.contacts[0].clone()]);
    }

    /// Shared ties A1: an address names a UID, its type word a hint. A task made
    /// an appointment keeps its UID, and `sioul:task/<UID>` written before opens
    /// the appointment; the reverse too; a UID nothing here holds stays as written.
    #[test]
    fn an_address_opens_its_uid_whatever_its_type_word() {
        let tasks = vec![Task { uid: "was-event".into(), title: "Call the bank".into(), ..Task::default() }];
        let events = vec![EventRef { uid: "was-task".into(), summary: "Dentist".into(), start: 1_791_000_000, ..EventRef::default() }];
        let local = LocalLinks::default();
        let world = World { tasks: &tasks, events: &events, contacts: &[], vault: None, places: None, drafts: &[], mail: &MailIndex::default(), projects: &[], budget: &[], local: &local, sites: &[], letters: Default::default(), uids: Default::default(), ties: None };
        assert_eq!(world.canonical("sioul:task/was-task"), event_uri("was-task"));
        assert_eq!(world.canonical("sioul:event/was-event"), task_uri("was-event"));
        let seen = world.describe("sioul:task/was-task");
        assert!(seen.found && seen.title == "Dentist" && seen.kind == Kind::Event, "{seen:?}");
        assert_eq!(world.canonical("sioul:task/nowhere"), task_uri("nowhere"), "nothing here: as written");
        assert_eq!(world.canonical("sioul:event/was-task"), event_uri("was-task"));
    }

    /// Regression (review 25 R25-2): a task and an event holding one UID (a
    /// conversion whose deletion was refused, an older device pushing the old
    /// task back, another program): each address opens its own kind; a UID
    /// held by one kind alone still opens it under either word.
    #[test]
    fn a_uid_held_by_a_task_and_an_event_opens_each_by_its_own_address() {
        let tasks = vec![Task { uid: "both".into(), title: "The task".into(), ..Task::default() }, Task { uid: "task-only".into(), title: "Task only".into(), ..Task::default() }];
        let events = vec![EventRef { uid: "both".into(), summary: "The event".into(), start: 1_791_000_000, ..EventRef::default() }, EventRef { uid: "event-only".into(), summary: "Event only".into(), start: 1_791_000_000, ..EventRef::default() }];
        let local = LocalLinks::default();
        let world = World { tasks: &tasks, events: &events, contacts: &[], vault: None, places: None, drafts: &[], mail: &MailIndex::default(), projects: &[], budget: &[], local: &local, sites: &[], letters: Default::default(), uids: Default::default(), ties: None };
        assert_eq!(world.canonical("sioul:event/both"), event_uri("both"));
        assert_eq!(world.canonical("sioul:task/both"), task_uri("both"));
        assert_eq!(world.describe("sioul:event/both").title, "The event");
        assert_eq!(world.describe("sioul:task/both").title, "The task");
        assert_eq!(world.canonical("sioul:event/task-only"), task_uri("task-only"));
        assert_eq!(world.canonical("sioul:task/event-only"), event_uri("event-only"));
    }

}
