// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Captures of a web bookmark (docs/bookmarks.md, "Capture"): one page, or
//! a paginated list followed page after page, made in Sioul's own web view
//! while the person watches. The view saves each page as an archive
//! (MHTML); this module does the rest, the same on every device:
//!
//! - **each page**: its final DOM (`NNN.html.gz`), its archive as the engine
//!   wrote it (`NNN.mhtml.gz`), its text with its tables (`NNN.md`, plain);
//!   at the end, every page's text one after the other (`text.md`); the
//!   record (`capture.toml`, format 1) says when, how, how it ended, and
//!   whether it ran in a pinned site's sign-in (`session`);
//! - **following a list** (`Run`): the next page found in the captured DOM
//!   (`pager`); a challenge pauses (`challenge`), the page not kept; a page
//!   whose text is the one before's means the step has not shown yet; a page
//!   seen before ends it (a pager that loops back); 200 pages, then the
//!   person may go on for 200 more;
//! - **kept**: the last 3 captures with content per bookmark, plus those
//!   the person keeps; older ones go (the store keeps them a while among
//!   its earlier versions, as every removal).
//!
//! - **a whole website** (`How::Site`, review of 8 December 2026, B8): run
//!   in the person's own view, signed in where a pinned site is (the person's
//!   decision of 8 December 2026: an accessibility layer, the person at the
//!   browser, a challenge solved by hand; robots.txt is not read), the record
//!   naming that `session`, so that the capture is closed to agents until
//!   opened; never at a private address
//!   (`site_refusal`), on the first page's own host alone (`site_host`, its
//!   `www.` twin included), following only links that read as pages
//!   (`site_link`): no file, no log-out, delete, unsubscribe or cancel link,
//!   no action in its query, nothing marked `nofollow`, `data-method` or
//!   `download`; at most `SITE_DEPTH` links deep, `SITE_PAGES` pages,
//!   `SITE_FILE_BYTES` a page and `SITE_BYTES` in all, `SITE_TIME` long; a
//!   page that fails to load or leaves the site is skipped and counted
//!   (`skip`, `Record::skipped`), never the end of the run.
//!
//! Every file is written through the store's door, sealed, never over a
//! file there, but a part of the same page left behind (`Run::resume`). Pace and settling are the window's (a page every 6 to 8 s):
//! nothing here waits.

use super::challenge;
use super::dom::Dom;
use super::extract;
use super::mhtml;
use super::pager::{self, Rule};
use super::part::{Files, Mark};
pub use super::keep::{mark_keep, prune, remove, set_agents, set_keep};
use super::{Error, FOLDER, FORMAT};
use crate::clients::door::{self, Door, Expect};
use ammonia::url::Url;
use serde::{Deserialize, Serialize};
use sha2::Digest;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The most pages a capture takes before it asks to go on.
pub const LIMIT: usize = 200;
/// Captures with content kept per bookmark (besides those kept by hand).
pub const KEPT: usize = 3;
/// How many times a page found the same as the one before is saved again before the capture stops.
pub const SAME_TRIES: u8 = 4;
/// A whole website: links followed at most this deep from the first page.
pub const SITE_DEPTH: usize = 5;
/// A whole website: the most pages, "Go on" included.
pub const SITE_PAGES: usize = 1000;
/// A whole website: a page's archive above this is not kept (skipped).
pub const SITE_FILE_BYTES: usize = 25 * 1024 * 1024;
/// A whole website: what its pages take in all, gzipped, before it stops.
pub const SITE_BYTES: u64 = 300 * 1024 * 1024;
/// A whole website: how long it runs, at most.
pub const SITE_TIME: std::time::Duration = std::time::Duration::from_secs(3 * 3600);

/// Why a whole website is not captured from `address`, in words for a
/// reason (`Error::Refused`); none when it may be: only the web (http,
/// https), never this computer, a home or office network, nor a name of
/// one (`localhost`, `.local`, `.lan`, `.internal`, `.home.arpa`, a name of
/// one label).
pub fn site_refusal(address: &str) -> Option<&'static str> {
    let Ok(url) = Url::parse(address) else { return Some("an address that is not the web's") };
    if !matches!(url.scheme(), "http" | "https") {
        return Some("an address that is not the web's");
    }
    let private = match url.host() {
        None => true,
        Some(ammonia::url::Host::Ipv4(ip)) => ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() || ip.is_broadcast() || ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1]),
        Some(ammonia::url::Host::Ipv6(ip)) => ip.is_loopback() || ip.is_unspecified() || (ip.segments()[0] & 0xfe00) == 0xfc00 || (ip.segments()[0] & 0xffc0) == 0xfe80 || ip.to_ipv4_mapped().is_some_and(|v4| v4.is_private() || v4.is_loopback() || v4.is_link_local()),
        Some(ammonia::url::Host::Domain(name)) => {
            let name = name.trim_end_matches('.').to_ascii_lowercase();
            !name.contains('.') || [".localhost", ".local", ".lan", ".internal", ".home.arpa", ".intranet", ".corp"].iter().any(|end| name.ends_with(end)) || name == "localhost"
        }
    };
    private.then_some("a private address: whole websites are captured from the web only")
}

/// The host a whole website keeps to: the first page's, without `www.`
/// (`www.example.org` and `example.org` are one site; `a.github.io` and
/// `b.github.io` are two).
pub fn site_host(address: &str) -> String {
    let host = crate::sites::host_of(address);
    host.strip_prefix("www.").unwrap_or(&host).to_string()
}

/// Words of a link, its address or its text, that act on an account rather than show a page.
const ACTING: &[&str] = &[
    "logout", "log-out", "log_out", "signout", "sign-out", "sign_out", "logoff", "log-off", "sign off", "log out", "sign out",
    "delete", "remove", "destroy", "unsubscribe", "cancel", "revoke", "deactivate", "disable", "unlink", "disconnect", "close-account", "mark-all", "markall",
    "deconnexion", "déconnexion", "deconnecter", "déconnecter", "se déconnecter", "supprimer", "suppression", "desabonner", "désabonner", "désinscrire", "desinscrire", "annuler", "résilier", "resilier",
];
/// Keys of a query that ask a server to do something.
const ACTING_KEYS: &[&str] = &["action", "do", "cmd", "op", "method", "_method", "task", "logout", "delete", "remove", "token", "csrf", "_token", "nonce", "confirm"];
/// What a page's address may end with: none, or a web page's.
const PAGE_ENDINGS: &[&str] = &["html", "htm", "php", "asp", "aspx", "jsp", "shtml", "xhtml", "cfm"];

/// Whether a link of a captured page is a page a whole website follows,
/// its absolute address given (`site_link`'s checks, B8 and S6): a plain
/// page of the web, not a file, not marked `nofollow`, `download` or
/// `data-method`, and nothing in its address or its text that acts on an
/// account (log out, delete, unsubscribe, cancel…) or asks an action of
/// the server in its query.
pub fn site_link(element: &super::dom::Handle, url: &Url) -> bool {
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    let rel = element.attr("rel").unwrap_or_default().to_ascii_lowercase();
    if rel.split_whitespace().any(|r| r == "nofollow") || element.attr("data-method").is_some() || element.attr("download").is_some() || element.attr("data-confirm").is_some() {
        return false;
    }
    let path = url.path().to_lowercase();
    let last = path.rsplit('/').next().unwrap_or("");
    if let Some((_, extension)) = last.rsplit_once('.')
        && !PAGE_ENDINGS.contains(&extension)
    {
        return false;
    }
    let text = element.text().to_lowercase();
    let decoded = percent_decoded(&path);
    let query = url.query().map(|q| percent_decoded(&q.to_lowercase())).unwrap_or_default();
    if ACTING.iter().any(|word| decoded.contains(word) || query.contains(word) || text.contains(word)) {
        return false;
    }
    !url.query_pairs().any(|(key, _)| ACTING_KEYS.contains(&key.to_ascii_lowercase().as_str()))
}

fn percent_decoded(text: &str) -> String {
    ammonia::url::form_urlencoded::parse(format!("x={text}").as_bytes()).next().map(|(_, v)| v.into_owned()).unwrap_or_else(|| text.to_string())
}

/// How a capture ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EndedBy {
    /// Still running (never written so at the end).
    Running,
    /// No next page: the list's end, or a single page saved.
    End,
    /// Stop was pressed.
    Stop,
    /// A page seen before, or a step that never showed.
    Repeat,
    /// The limit, and the person did not go on.
    Limit,
    /// A page that did not load or could not be saved.
    Error,
    /// Its view closed, or Sioul ended, before its end.
    Closed,
}

impl EndedBy {
    pub fn as_str(self) -> &'static str {
        match self {
            EndedBy::Running => "running",
            EndedBy::End => "end",
            EndedBy::Stop => "stop",
            EndedBy::Repeat => "repeat",
            EndedBy::Limit => "limit",
            EndedBy::Error => "error",
            EndedBy::Closed => "closed",
        }
    }

    pub fn parse(text: &str) -> Option<EndedBy> {
        [EndedBy::End, EndedBy::Stop, EndedBy::Repeat, EndedBy::Limit, EndedBy::Error, EndedBy::Closed].into_iter().find(|e| e.as_str() == text)
    }
}

/// How a capture was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    /// The page shown, alone.
    Page,
    /// The page shown, then each next page found, to the list's end.
    Follow,
    /// The pages of the capture's same domain, found by their links and
    /// kept breadth first until no new page remains or the limit is reached.
    Site,
}

/// One page of a capture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page {
    pub n: usize,
    pub address: String,
    #[serde(default)]
    pub title: String,
    pub saved: String,
    /// "sha256:…" of its text: a repeat, and "unchanged since" later.
    pub text_hash: String,
    /// The rows of its text's tables.
    #[serde(default)]
    pub rows: usize,
    #[serde(default)]
    pub bytes: Bytes,
    /// The address asked, when the site answered at another.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub asked: String,
    /// A whole website: how many links it is from the first page.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub depth: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bytes {
    pub html: u64,
    pub mhtml: u64,
    pub md: u64,
}

/// A capture's record (`capture.toml`, format 1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    #[serde(default = "super::format_one")]
    pub format: u32,
    pub bookmark: String,
    /// Its folder's name in the store, from when it started ("20261203-194012").
    pub id: String,
    pub started: String,
    #[serde(default)]
    pub ended: String,
    pub how: How,
    pub ended_by: EndedBy,
    /// How the next page was found, for a list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<Rule>,
    /// The pinned site whose sign-in it ran in, by its id; none outside every pinned site's domain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// A whole website: the pages skipped (a load that failed, a page of
    /// another site, too big). An older Sioul reads the record without it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub skipped: usize,
    /// The person's word on agents: "open" or "closed"; unsaid, closed for a
    /// capture made in a pinned site's sign-in, open for any other.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agents: Option<String>,
    /// Kept by the person: never removed to make room.
    #[serde(default)]
    pub keep: bool,
    /// The last time it was taken up again where it stopped; empty, never.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub resumed: String,
    /// The device that made it, or took it up last, by its id.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub device: String,
    /// What made it: "Qt WebEngine 6.11.2", "Android WebView …".
    #[serde(default)]
    pub engine: String,
    #[serde(default)]
    pub sioul: String,
    #[serde(default, rename = "page")]
    pub pages: Vec<Page>,
}

impl Record {
    /// Whether agents may read it: the person's word first, on any capture
    /// (Sioul knows a sign-in only by a pinned site's domain, so the person can close
    /// any capture that shows what is theirs: review of the bookmarks, S4); unsaid,
    /// always, but for a capture made in a pinned site's sign-in, closed until
    /// the person opens it (the decision of 3 December 2026).
    pub fn open_to_agents(&self) -> bool {
        match self.agents.as_deref() {
            Some("open") => true,
            Some("closed") => false,
            _ => self.session.is_none(),
        }
    }

    /// The name its export folder takes: when it started, in a form that sorts ("2026-12-03 19.40.12").
    pub fn folder_name(&self) -> String {
        let id = &self.id;
        if id.len() >= 15 && id.as_bytes()[8] == b'-' {
            format!("{}-{}-{} {}.{}.{}{}", &id[0..4], &id[4..6], &id[6..8], &id[9..11], &id[11..13], &id[13..15], &id[15..])
        } else {
            id.clone()
        }
    }

    /// Whether it can be taken up again where it stopped (`Run::resume`): a list or a website, with
    /// a page kept, that did not reach its end (Stop, the limit, a page that did not load, its view
    /// or Sioul closed), and a website not at its most. `device`: this one, whose own capture is
    /// not under way (the caller's to say) and so stopped with Sioul.
    pub fn can_go_on(&self, device: &str) -> bool {
        self.how != How::Page
            && !self.pages.is_empty()
            && !matches!(self.ended_by, EndedBy::End | EndedBy::Repeat)
            && (!self.may_be_running() || (!device.is_empty() && self.device == device))
            && (self.how != How::Site || (self.pages.len() < SITE_PAGES && self.kept_bytes() < SITE_BYTES))
    }

    /// Written as running, its last page, or the moment it was taken up again, less than an hour
    /// old: another device may be at it (captures travel between devices). Older, Sioul ended
    /// before it did.
    fn may_be_running(&self) -> bool {
        let last = self.pages.last().map_or(&self.started, |p| &p.saved);
        let now = crate::zone::now().timestamp().as_second();
        self.ended_by == EndedBy::Running && [last, &self.resumed].into_iter().any(|at| at.parse::<jiff::Timestamp>().is_ok_and(|at| (now - at.as_second()).abs() < 3600))
    }

    /// What its pages take, gzipped.
    fn kept_bytes(&self) -> u64 {
        self.pages.iter().map(|p| p.bytes.html + p.bytes.mhtml + p.bytes.md).sum()
    }

    /// Every row of its tables.
    pub fn rows(&self) -> usize {
        self.pages.iter().map(|p| p.rows).sum()
    }
}

/// A capture found: its folder in the store and its record.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub folder: String,
    pub record: Record,
}

fn captures_of(bookmark: &str) -> String {
    format!("{FOLDER}/captures/{bookmark}")
}

fn valid_capture(id: &str) -> bool {
    (15..=20).contains(&id.len()) && id.chars().all(|c| c.is_ascii_digit() || c == '-')
}

/// A bookmark's captures, the newest first; one whose record does not read is left out.
pub fn list(door: &dyn Door, bookmark: &str) -> Result<Vec<Found>, Error> {
    if !super::valid_id(bookmark) {
        return Err(Error::NotFound);
    }
    let mut out = Vec::new();
    for folder in door.folders(&captures_of(bookmark))? {
        let id = door::name_of(&folder);
        if !valid_capture(id) {
            continue;
        }
        match door.read_text(&format!("{folder}/capture.toml")) {
            Ok(Some((text, _))) => {
                if let Ok(record) = toml::from_str::<Record>(&text)
                    && record.bookmark == bookmark
                {
                    out.push(Found { folder, record });
                }
            }
            Err(crate::clients::Error::NotOpen) => return Err(Error::NotOpen),
            _ => {}
        }
    }
    out.sort_by(|a, b| b.record.id.cmp(&a.record.id));
    Ok(out)
}

/// One capture of a bookmark, by its id or "last".
pub fn find(door: &dyn Door, bookmark: &str, which: &str) -> Result<Found, Error> {
    let all = list(door, bookmark)?;
    let which = which.trim();
    if which.is_empty() || which == "last" {
        return all.into_iter().next().ok_or(Error::NotFound);
    }
    all.into_iter().find(|f| f.record.id == which || f.record.id.starts_with(&which.replace(['-', ' ', ':', '.'], ""))).ok_or(Error::NotFound)
}

/// A page's text as saved (`NNN.md`).
pub fn page_text(door: &dyn Door, found: &Found, n: usize) -> Result<String, Error> {
    match door.read_text(&format!("{}/{n:03}.md", found.folder))? {
        Some((text, _)) => Ok(text),
        None => Err(Error::NotFound),
    }
}

pub(super) fn write_record(door: &dyn Door, folder: &str, record: &Record) -> Result<(), Error> {
    let text = toml::to_string(record).map_err(|e| Error::Io(e.to_string()))?;
    door.write(&format!("{folder}/capture.toml"), text.as_bytes(), Expect::Any)?;
    Ok(())
}

/// The pinned site whose sign-in a page at `address` runs in: the first
/// site whose domain is the page's (`sites::domain_of`, the rule Android
/// uses for "another domain"). What Sioul can know without reading the page.
pub fn session_of(sites: &[crate::sites::Site], address: &str) -> Option<String> {
    let domain = crate::sites::domain_of(&crate::sites::host_of(address));
    if domain.is_empty() {
        return None;
    }
    sites.iter().find(|s| crate::sites::domain_of(&crate::sites::host_of(&s.url)) == domain).map(|s| s.id.clone())
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

fn gzip(bytes: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = encoder.write_all(bytes);
    encoder.finish().unwrap_or_default()
}

/// A gzipped file's bytes back.
pub fn gunzip(bytes: &[u8]) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(bytes).read_to_end(&mut out).ok()?;
    Some(out)
}

fn hash(text: &str) -> String {
    hash_of(text.as_bytes())
}

fn hash_of(bytes: &[u8]) -> String {
    let digest = sha2::Sha256::digest(bytes);
    format!("sha256:{}", digest.iter().map(|b| format!("{b:02x}")).collect::<String>())
}

fn stamp_now() -> (String, String) {
    let now = crate::zone::now();
    (now.strftime("%Y%m%d-%H%M%S").to_string(), now.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string())
}

/// Why a capture is not taken up again (`Run::resume`): a page's file is not on this device.
pub const NOT_ALL_HERE: &str = "a capture whose pages are not all on this device yet";
/// Pages are there that its record does not name.
pub const ON_ELSEWHERE: &str = "a capture another device went on with";
/// Its next page is there in part, not written here as far as is known: taken again once it has waited a day.
pub const IN_PART: &str = "a capture whose next page is there in part";
/// Its next page, which its record does not name, has a file here that does not read: where it
/// stopped is known, and that page is taken again when the person asks ([`Run::take_again`]).
pub const NEXT_UNREADABLE: &str = "a capture whose next page has a file that does not read";
/// A file of a page it kept does not read.
pub const UNREADABLE: &str = "a capture with a page that does not read";

/// Whether a page asked at `asked` is the one answered at `address`: the same host (« www. » or
/// not), path and query, whatever the scheme, a last slash or a fragment.
fn same_page(asked: &str, address: &str) -> bool {
    let parts = |address: &str| {
        let url = Url::parse(address).ok()?;
        let host = url.host_str()?.to_ascii_lowercase();
        Some((host.strip_prefix("www.").map(str::to_string).unwrap_or(host), url.path().trim_end_matches('/').to_string(), url.query().unwrap_or_default().to_string()))
    };
    parts(asked).is_some() && parts(asked) == parts(address)
}

/// Page `n` of the capture in `folder`, whose files are all there and read, though its record does
/// not name it: as `Run::page` would have named it. None while one is missing or does not read.
fn unnamed_page(door: &dyn Door, folder: &str, n: usize) -> Result<Option<Page>, Error> {
    let read = |end: &str| match door.read(&format!("{folder}/{n:03}.{end}")) {
        Ok(found) => Ok(found.map(|o| o.bytes)),
        Err(crate::clients::Error::Damaged(_)) => Ok(None),
        Err(e) => Err(Error::from(e)),
    };
    let (Some(html), Some(mht), Some(md)) = (read("html.gz")?, read("mhtml.gz")?, read("md")?) else { return Ok(None) };
    let (Some(dom), Some(_), Ok(md)) = (gunzip(&html), gunzip(&mht), String::from_utf8(md)) else { return Ok(None) };
    let Some((head, text)) = md.split_once("\n\n") else { return Ok(None) };
    let Some((address, saved)) = head.strip_prefix(&format!("## Page {n} · ")).and_then(|said| said.rsplit_once(" · ")) else { return Ok(None) };
    let text = text.strip_suffix('\n').unwrap_or(text);
    let bytes = Bytes { html: html.len() as u64, mhtml: mht.len() as u64, md: md.len() as u64 };
    let title = Dom::parse(&String::from_utf8_lossy(&dom)).title();
    // The minute its header says, with the seconds and the shift from UTC a record's moment holds.
    let saved = format!("{}:00{}", saved.replace(' ', "T"), crate::zone::now().strftime("%:z"));
    Ok(Some(Page { n, address: address.to_string(), title, saved, text_hash: hash(text), rows: extract::table_rows(text), bytes, asked: String::new(), depth: 0 }))
}

fn normalize_address(address: &str) -> String {
    let Ok(mut url) = Url::parse(address) else { return address.to_string() };
    url.set_fragment(None);
    url.to_string()
}

/// What the window does after a page was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// The page was kept (its number); load `next` at the calm pace, or the capture ended (`ended`).
    Saved { page: usize, next: Option<String> },
    /// A site's check: the page was not kept. Wait for the person, then give the next page that loads.
    Challenge,
    /// The view shows a page of another site than the capture's (a click,
    /// a sign-in's detour): not kept. Wait, as at a challenge, until it is
    /// back on the capture's site (review of the bookmarks, S1).
    Elsewhere,
    /// The same text as the page before: the step has not shown yet. Save the page again in 2 s.
    Unchanged,
    /// The limit reached: ask "Go on for 200 more" (`go_on`), else end with `EndedBy::Limit`.
    Limit { pages: usize },
    /// Over: the record as written.
    Ended(Box<Record>),
}

/// One capture under way.
pub struct Run {
    door: Arc<dyn Door>,
    folder: String,
    record: Record,
    learned: Option<Rule>,
    hashes: Vec<String>,
    addresses: Vec<String>,
    after_a_list: bool,
    limit: usize,
    same: u8,
    /// The next page, held while the limit asks.
    waiting: Option<String>,
    /// The site of its first page (`sites::domain_of`; a whole website's
    /// `site_host`): no page of another is kept.
    site: String,
    /// Whole-site captures: same-host pages found in document order, each
    /// with how many links deep it is.
    queue: std::collections::VecDeque<(String, usize)>,
    /// Whole-site captures: every address saved or queued, normalized.
    known: std::collections::HashSet<String>,
    /// Whole-site captures: how deep the page asked last is.
    depth: usize,
    /// Whole-site captures: the gzipped bytes kept so far.
    bytes: u64,
    /// When it started, for `SITE_TIME`.
    began: std::time::Instant,
    /// The address asked last, none for the page shown at the start.
    asked: Option<String>,
    /// Just taken up again: no page kept since.
    resuming: bool,
    /// Where this device notes the page it is writing (`Mark::path`).
    mark: std::path::PathBuf,
    /// The next page's files that are there in part, to write over: by ending, the generation
    /// read and the content's hash; no generation for one that does not read, which the person
    /// asked to take again.
    over: Part,
}

/// A page's files there, by ending: the generation read, none for one that does not read, and the
/// content's hash, as far as it is known.
type Part = BTreeMap<String, (Option<u64>, String)>;

/// Whether a gzipped file reads to its end.
fn reads_gz(door: &dyn Door, path: &str) -> bool {
    door.read(path).ok().flatten().is_some_and(|opened| gunzip(&opened.bytes).is_some())
}

/// A page's files by their endings, in the order they are written.
const ENDS: [&str; 3] = ["html.gz", "mhtml.gz", "md"];

/// The files of page `n` there, by ending, with their generations and their contents' hashes.
/// Refused when one does not read, which nothing is written over unless the person asked (`again`).
fn part_of(door: &dyn Door, folder: &str, n: usize, again: bool) -> Result<Part, Error> {
    let mut part = BTreeMap::new();
    for end in ENDS {
        let opened = match door.read(&format!("{folder}/{n:03}.{end}")) {
            Ok(Some(opened)) => opened,
            Ok(None) => continue,
            Err(crate::clients::Error::Damaged(_)) if again => {
                part.insert(end.to_string(), (None, String::new()));
                continue;
            }
            Err(crate::clients::Error::Damaged(_)) => return Err(Error::Refused(NEXT_UNREADABLE)),
            Err(e) => return Err(e.into()),
        };
        if !again && end.ends_with(".gz") && gunzip(&opened.bytes).is_none() {
            return Err(Error::Refused(NEXT_UNREADABLE));
        }
        part.insert(end.to_string(), (Some(opened.generation), hash_of(&opened.bytes)));
    }
    Ok(part)
}

impl Run {
    /// A capture of `bookmark` started: its folder and its record ("running").
    pub fn start(door: Arc<dyn Door>, bookmark: &str, how: How, session: Option<String>, engine: &str) -> Result<Run, Error> {
        if !super::valid_id(bookmark) {
            return Err(Error::NotFound);
        }
        super::get(door.as_ref(), bookmark)?;
        let (mut id, started) = stamp_now();
        let taken: Vec<String> = door.folders(&captures_of(bookmark))?.iter().map(|f| door::name_of(f).to_string()).collect();
        if taken.contains(&id) {
            id = (2..).map(|n| format!("{id}-{n}")).find(|c| !taken.contains(c)).unwrap_or(id);
        }
        let record = Record {
            format: FORMAT,
            bookmark: bookmark.to_string(),
            id: id.clone(),
            started,
            ended: String::new(),
            how,
            ended_by: EndedBy::Running,
            next: None,
            session,
            skipped: 0,
            agents: None,
            keep: false,
            resumed: String::new(),
            device: String::new(),
            engine: engine.to_string(),
            sioul: env!("CARGO_PKG_VERSION").to_string(),
            pages: Vec::new(),
        };
        let folder = format!("{}/{id}", captures_of(bookmark));
        write_record(door.as_ref(), &folder, &record)?;
        let mark = Mark::path(bookmark, &id);
        Ok(Run { mark, over: Default::default(), door, folder, record, learned: None, hashes: Vec::new(), addresses: Vec::new(), after_a_list: false, limit: LIMIT, same: 0, waiting: None, site: String::new(), queue: Default::default(), known: Default::default(), depth: 0, bytes: 0, began: std::time::Instant::now(), asked: None, resuming: false })
    }

    /// The device it runs on, in its record: that device alone knows at once that it stopped.
    pub fn made_on(&mut self, device: &str) -> Result<(), Error> {
        self.record.device = device.to_string();
        self.write()
    }

    /// Its record written, with what was said of it since: the person's word on agents and on
    /// keeping it is on the disk alone. Its record gone: it was removed, and nothing is written.
    fn write(&mut self) -> Result<(), Error> {
        self.still_there()?;
        write_record(self.door.as_ref(), &self.folder, &self.record)
    }

    fn still_there(&mut self) -> Result<(), Error> {
        let text = self.door.read_text(&format!("{}/capture.toml", self.folder))?.ok_or(Error::NotFound)?.0;
        // One that does not read is written over by what the run knows.
        if let Ok(said) = toml::from_str::<Record>(&text) {
            (self.record.agents, self.record.keep) = (said.agents, said.keep);
        }
        Ok(())
    }

    /// The capture `id` of `bookmark` taken up again where it stopped (`Record::can_go_on`), in the
    /// same folder and record, with the next page to load; none when the last page kept has none
    /// (the capture is then over, and said so in its record). What a run learns as it goes (the
    /// pages seen, a list's step, a website's pages still to see) is learned again from the pages
    /// kept. `session`: the pinned site whose sign-in it goes on in, if it had none. Refused while
    /// a page it kept is not on this device (its files come one by one), or while pages its record
    /// does not name are (another device went on with it): nothing of the capture is written then.
    /// One page alone, there in part, is taken again when this device was writing it as Sioul
    /// ended, or when its rest has not come for a day: nothing is removed, its files are written
    /// over once the page is there whole again.
    pub fn resume(door: Arc<dyn Door>, bookmark: &str, id: &str, session: Option<String>, device: &str) -> Result<(Run, Option<String>), Error> {
        Run::resume_noted(door, bookmark, id, session, device, Mark::path(bookmark, id), false)
    }

    /// [`Run::resume`], the person having asked that the next page be taken again though a file of
    /// it here does not read (`NEXT_UNREADABLE`): nothing waits, and its files are written over
    /// once the page is captured again, each still as it was found.
    pub fn take_again(door: Arc<dyn Door>, bookmark: &str, id: &str, session: Option<String>, device: &str) -> Result<(Run, Option<String>), Error> {
        Run::resume_noted(door, bookmark, id, session, device, Mark::path(bookmark, id), true)
    }

    /// [`Run::resume`], with what this device noted of the capture's pages in `mark`.
    fn resume_noted(door: Arc<dyn Door>, bookmark: &str, id: &str, session: Option<String>, device: &str, mark: std::path::PathBuf, again: bool) -> Result<(Run, Option<String>), Error> {
        let Found { folder, mut record } = list(door.as_ref(), bookmark)?.into_iter().find(|f| f.record.id == id).ok_or(Error::NotFound)?;
        if !record.can_go_on(device) {
            return Err(Error::Refused("a capture that is over"));
        }
        let files = door.list(&folder)?;
        let there: std::collections::BTreeSet<&str> = files.iter().map(|path| door::name_of(path)).collect();
        if record.pages.iter().any(|p| !there.contains(format!("{:03}.html.gz", p.n).as_str()) || !there.contains(format!("{:03}.md", p.n).as_str())) {
            return Err(Error::Refused(NOT_ALL_HERE));
        }
        // One page may be there without its record, Sioul having ended between the two; more were kept elsewhere.
        let next = record.pages.len() + 1;
        let beyond: Vec<usize> = files.iter().filter_map(|path| door::name_of(path).split('.').next()?.parse::<usize>().ok()).filter(|n| *n >= next).collect();
        if beyond.iter().any(|n| *n > next) {
            return Err(Error::Refused(ON_ELSEWHERE));
        }
        let mut over = BTreeMap::new();
        if !beyond.is_empty() {
            // Whole, it is the next page, whoever kept it: named. In part, it is what this device
            // was writing, or another's that has not all arrived.
            if let Some(page) = unnamed_page(door.as_ref(), &folder, next)? {
                record.pages.push(page);
            } else {
                over = part_of(door.as_ref(), &folder, next, again)?;
                let part: Files = over.iter().map(|(end, (_, hash))| (end.clone(), hash.clone())).collect();
                let mut noted = Mark::of(&mark, next);
                // Asked again only of what does not read: a part that reads waits as any other.
                let unread = again && over.iter().any(|(end, (generation, _))| generation.is_none() || (end.ends_with(".gz") && !reads_gz(door.as_ref(), &format!("{folder}/{next:03}.{end}"))));
                if !unread && !noted.wrote(&part) && !noted.waited(&mark, &part, crate::zone::now().timestamp().as_second()) {
                    return Err(Error::Refused(IN_PART));
                }
            }
        }
        record.ended = String::new();
        record.ended_by = EndedBy::Running;
        record.resumed = stamp_now().1;
        record.device = device.to_string();
        if record.session.is_none() {
            record.session = session;
        }
        // Opened to agents: said of the pages before, never of those a sign-in will show.
        if record.session.is_some() && record.agents.as_deref() == Some("open") {
            record.agents = None;
        }
        let first = record.pages[0].address.clone();
        let site = if record.how == How::Site { site_host(&first) } else { crate::sites::domain_of(&crate::sites::host_of(&first)) };
        let pages = record.pages.clone();
        let mut run = Run {
            learned: record.next.clone(),
            hashes: pages.iter().map(|p| p.text_hash.clone()).collect(),
            addresses: pages.iter().map(|p| p.address.clone()).collect(),
            after_a_list: false,
            limit: pages.len() + LIMIT,
            same: 0,
            waiting: None,
            site,
            queue: Default::default(),
            known: Default::default(),
            depth: 0,
            bytes: record.kept_bytes(),
            began: std::time::Instant::now(),
            asked: None,
            resuming: true,
            mark,
            over,
            door,
            folder,
            record,
        };
        let mut last = None;
        // A website's pages again, in the order they were seen: their links queued, those seen taken out.
        let read = if run.record.how == How::Site { &pages[..] } else { &pages[pages.len() - 1..] };
        for (at, page) in read.iter().enumerate() {
            // A page that does not read is never the end of the list, nor a page without links.
            let kept = run.door.read(&format!("{}/{:03}.html.gz", run.folder, page.n))?;
            let Some(html) = kept.and_then(|kept| gunzip(&kept.bytes)) else { return Err(Error::Refused(UNREADABLE)) };
            let dom = Dom::parse(&String::from_utf8_lossy(&html));
            run.after_a_list = dom.first("table").is_some();
            if run.record.how == How::Site {
                let here = normalize_address(&page.address);
                let asked = if page.asked.is_empty() { here.clone() } else { normalize_address(&page.asked) };
                run.depth = page.depth;
                if let Some(at) = run.queue.iter().position(|(address, _)| *address == asked || *address == here)
                    && let Some((_, depth)) = run.queue.remove(at)
                {
                    run.depth = depth;
                }
                run.known.extend([here, asked]);
                run.discover_site(&dom, &page.address, at + 1);
            } else {
                last = pager::next(&dom, &page.address, run.learned.as_ref()).map(|next| next.address).filter(|next| !run.addresses.contains(next));
            }
        }
        let next = if run.record.how == How::Site { run.next_site() } else { last };
        // Its word on agents first, whatever is written after (`write` reads it again).
        write_record(run.door.as_ref(), &run.folder, &run.record)?;
        if next.is_none() {
            run.finish(EndedBy::End)?;
        }
        run.asked = next.clone();
        Ok((run, next))
    }

    /// Whether a page asked at `asked` and answered at `address` is what this site did for a page
    /// kept already (« /list/page/3 » answered at « /list?p=3 »): the same two paths, their
    /// numbers aside, at an address not kept yet.
    fn answers_as_before(&self, asked: &str, address: &str) -> bool {
        let shape = |address: &str| {
            let url = Url::parse(address).ok()?;
            Some((url.host_str()?.to_ascii_lowercase(), url.path().trim_end_matches('/').chars().filter(|c| !c.is_ascii_digit()).collect::<String>()))
        };
        !self.addresses.iter().any(|kept| same_page(kept, address)) && self.record.pages.iter().any(|p| !p.asked.is_empty() && shape(&p.asked).is_some() && shape(&p.asked) == shape(asked) && shape(&p.address) == shape(address))
    }

    pub fn record(&self) -> &Record {
        &self.record
    }

    /// The page the view shows, saved as an archive (`mhtml`), with the address the view shows (`shown`, used when the archive names none).
    pub fn page(&mut self, archive: &[u8], shown: &str) -> Result<Step, Error> {
        let Some(read) = mhtml::read(archive) else { return Err(Error::Refused("the page's archive")) };
        let address = if read.address.is_empty() { shown.to_string() } else { read.address.clone() };
        if self.record.how == How::Site {
            if self.site.is_empty()
                && let Some(why) = site_refusal(&address)
            {
                self.finish(EndedBy::Error)?;
                return Err(Error::Refused(why));
            }
            // Its caps: time and bytes in all end it; a page too big, or of another site, is skipped.
            if self.began.elapsed() >= SITE_TIME || self.bytes >= SITE_BYTES {
                return self.finish(EndedBy::Limit).map(|r| Step::Ended(Box::new(r)));
            }
            if !self.site.is_empty() && (archive.len() > SITE_FILE_BYTES || site_host(&address) != self.site) {
                return self.skip();
            }
        }
        let dom = Dom::parse(&read.html);
        if challenge::is_challenge(&dom, &read.locations, self.after_a_list) {
            return Ok(Step::Challenge);
        }
        // Only the capture's own site is kept: a page the view wandered to
        // (a link clicked, a popup, a sign-in's detour) waits to come back.
        let site = if self.record.how == How::Site { site_host(&address) } else { crate::sites::domain_of(&crate::sites::host_of(&address)) };
        if !self.site.is_empty() && site != self.site {
            return Ok(Step::Elsewhere);
        }
        // Just taken up again, the sign-in may have ended: a page that answers for another (the
        // sign-in's, the list's first) is neither the next page nor the end. The person signs in.
        // A public website's pages may move: it goes on.
        if self.resuming
            && let Some(asked) = &self.asked
            && (self.record.how != How::Site || self.record.session.is_some())
            && !same_page(asked, &address)
            && !self.answers_as_before(asked, &address)
        {
            return Ok(Step::Elsewhere);
        }
        self.still_there()?;
        let text = extract::markdown(&dom, &address);
        let hashed = hash(&text);
        if self.hashes.last() == Some(&hashed) {
            if self.record.how == How::Site {
                return self.onward();
            }
            self.same += 1;
            if self.same < SAME_TRIES {
                return Ok(Step::Unchanged);
            }
            return self.finish(EndedBy::Repeat).map(|r| Step::Ended(Box::new(r)));
        }
        if self.hashes.contains(&hashed) {
            if self.record.how == How::Site {
                return self.onward();
            }
            return self.finish(EndedBy::Repeat).map(|r| Step::Ended(Box::new(r)));
        }
        self.same = 0;
        self.resuming = false;
        let asked = self.asked.take().filter(|asked| normalize_address(asked) != normalize_address(&address)).unwrap_or_default();
        let n = self.record.pages.len() + 1;
        let (_, saved) = stamp_now();
        let header = format!("## Page {n} · {address} · {}", &saved[..16.min(saved.len())].replace('T', " "));
        let md = format!("{header}\n\n{text}\n");
        let html = gzip(read.html.as_bytes());
        let mht = gzip(archive);
        let folder = self.folder.clone();
        // Noted here first: a page cut by Sioul's end is then known as this device's (`resume`).
        let contents: [&[u8]; 3] = [&html, &mht, md.as_bytes()];
        let mut mark = Mark { page: n, ..Mark::default() };
        for (end, bytes) in ENDS.iter().zip(contents) {
            let there = self.over.get(*end).map(|(_, hash)| hash.clone()).filter(|hash| !hash.is_empty());
            mark.writing.insert(end.to_string(), std::iter::once(hash_of(bytes)).chain(there).collect());
        }
        mark.save(&self.mark);
        let mut made = Vec::new();
        for (end, bytes) in ENDS.iter().zip(contents) {
            let path = format!("{folder}/{n:03}.{end}");
            let expect = match self.over.get(*end) {
                None => Expect::Absent,
                Some((Some(generation), _)) => Expect::Generation(*generation),
                // Still one that does not read; come whole since, it is never written over.
                Some((None, _)) => match self.door.read(&path) {
                    Err(crate::clients::Error::Damaged(_)) => Expect::Any,
                    Ok(None) => Expect::Absent,
                    Ok(Some(_)) => return Err(crate::clients::Error::Changed.into()),
                    Err(e) => return Err(e.into()),
                },
            };
            let written = if *end == "md" { self.door.write(&path, bytes, expect) } else { self.door.write_unversioned(&path, bytes, expect) };
            match written {
                Ok(generation) => match self.over.get_mut(*end) {
                    Some(was) => *was = (Some(generation), hash_of(bytes)),
                    None => made.push(path),
                },
                // One that can't be written takes away those this call made; one written over stays.
                Err(e) => {
                    for path in made.iter().rev() {
                        let _ = self.door.remove(path);
                    }
                    return Err(e.into());
                }
            }
        }
        self.over.clear();
        let rows = extract::table_rows(&text);
        self.bytes += (html.len() + mht.len() + md.len()) as u64;
        self.record.pages.push(Page { n, address: address.clone(), title: dom.title(), saved, text_hash: hashed.clone(), rows, bytes: Bytes { html: html.len() as u64, mhtml: mht.len() as u64, md: md.len() as u64 }, asked, depth: self.depth });
        self.hashes.push(hashed);
        self.addresses.push(address.clone());
        self.known.insert(normalize_address(&address));
        if self.site.is_empty() {
            self.site = site;
        }
        self.after_a_list = dom.first("table").is_some();
        self.write()?;
        Mark::forget(&self.mark);
        if self.record.how == How::Page {
            return self.finish(EndedBy::End).map(|r| Step::Ended(Box::new(r)));
        }
        if self.record.how == How::Site {
            self.discover_site(&dom, &address, n);
            return self.onward();
        }
        let next = pager::next(&dom, &address, self.learned.as_ref());
        let Some(next) = next else { return self.finish(EndedBy::End).map(|r| Step::Ended(Box::new(r))) };
        if self.addresses.contains(&next.address) {
            return self.finish(EndedBy::Repeat).map(|r| Step::Ended(Box::new(r)));
        }
        // Learned once; a parameter's step not known on the page it was found on (0) is learned on the next.
        if self.learned.is_none() || matches!(self.learned, Some(Rule::Param { step: 0, .. })) && self.learned.as_ref() != Some(&next.rule) {
            self.learned = Some(next.rule.clone());
            self.record.next = Some(next.rule.clone());
            self.write()?;
        }
        self.asked = Some(next.address.clone());
        if n >= self.limit {
            self.waiting = Some(next.address);
            return Ok(Step::Limit { pages: n });
        }
        Ok(Step::Saved { page: n, next: Some(next.address) })
    }

    /// Find the site's pages in one captured DOM and queue them in document
    /// order, one link deeper than the page: only links that read as pages
    /// (`site_link`), on the site's own host, not seen nor queued, within
    /// `SITE_DEPTH`, never more than `SITE_PAGES` saved (`kept`, this page included) and queued.
    fn discover_site(&mut self, dom: &Dom, address: &str, kept: usize) {
        let Some(base) = Url::parse(address).ok() else { return };
        let depth = self.depth + 1;
        if depth > SITE_DEPTH {
            return;
        }
        for element in dom.elements() {
            if !matches!(element.tag(), "a" | "area") {
                continue;
            }
            let Some(href) = element.attr("href") else { continue };
            let Some(found) = extract::absolute(&href, Some(&base)) else { continue };
            let Ok(mut url) = Url::parse(&found) else { continue };
            url.set_fragment(None);
            if site_host(url.as_str()) != self.site || !site_link(&element, &url) {
                continue;
            }
            // Never more queued than the pages left to take: a page of endless links (a calendar, a
            // hostile site) would otherwise hold millions of addresses in memory.
            if self.queue.len() + kept >= SITE_PAGES {
                return;
            }
            let found = url.to_string();
            if self.known.insert(found.clone()) {
                self.queue.push_back((found, depth));
            }
        }
    }

    fn next_site(&mut self) -> Option<String> {
        let (address, depth) = self.queue.pop_front()?;
        self.depth = depth;
        self.asked = Some(address.clone());
        Some(address)
    }

    /// A whole website's next step: the next page queued, the limit asked
    /// for, or its end (`SITE_PAGES` reached, or nothing left).
    fn onward(&mut self) -> Result<Step, Error> {
        let pages = self.record.pages.len();
        if pages >= SITE_PAGES {
            return self.finish(EndedBy::Limit).map(|r| Step::Ended(Box::new(r)));
        }
        let Some(next) = self.next_site() else {
            return self.finish(EndedBy::End).map(|r| Step::Ended(Box::new(r)));
        };
        if pages >= self.limit {
            self.waiting = Some(next);
            return Ok(Step::Limit { pages });
        }
        Ok(Step::Saved { page: pages, next: Some(next) })
    }

    /// A whole website: the page under way skipped (its load failed, it is of
    /// another site, or too big) and counted; the next one, or the end. Any
    /// other capture: nothing to skip to, it ends in error.
    pub fn skip(&mut self) -> Result<Step, Error> {
        if self.record.how != How::Site {
            return self.finish(EndedBy::Error).map(|r| Step::Ended(Box::new(r)));
        }
        self.record.skipped += 1;
        self.onward()
    }

    /// "Go on for 200 more": the next page to load.
    pub fn go_on(&mut self) -> Option<String> {
        if self.record.how == How::Site && self.record.pages.len() >= SITE_PAGES {
            return None;
        }
        self.limit = self.record.pages.len() + LIMIT;
        self.waiting.take()
    }

    /// The capture ended: its record written with its end, every page's text
    /// in `text.md`, older captures beyond the kept ones removed.
    pub fn finish(&mut self, by: EndedBy) -> Result<Record, Error> {
        if self.record.ended_by != EndedBy::Running {
            return Ok(self.record.clone());
        }
        self.still_there()?;
        let by = if by == EndedBy::Running { EndedBy::Closed } else { by };
        let (_, ended) = stamp_now();
        self.record.ended = ended;
        self.record.ended_by = by;
        let mut all = String::new();
        for page in &self.record.pages {
            if let Some((text, _)) = self.door.read_text(&format!("{}/{:03}.md", self.folder, page.n))? {
                all.push_str(&text);
                all.push('\n');
            }
        }
        if !all.is_empty() {
            self.door.write(&format!("{}/text.md", self.folder), all.as_bytes(), Expect::Any)?;
        }
        self.write()?;
        let _ = prune(self.door.as_ref(), &self.record.bookmark);
        Ok(self.record.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bookmarks::{self, New};
    use crate::clients::door::Memory;

    fn list_page(n: usize, last: usize) -> String {
        let rows: String = (0..12).map(|r| format!("<tr><td>Host {n}-{r}</td><td>V2</td><td><a href=\"/g/{n}-{r}.pdf\">Garanties</a></td></tr>")).collect();
        let next = if n < last { format!("<li class=\"page-item page-next\"><a class=page-link rel=next href=\"?page={}\">Page suivante</a></li>", n + 1) } else { String::new() };
        format!("<html><head><title>Liste</title></head><body><main><h1>Liste</h1><table><thead><tr><th>Nom</th><th>Version</th><th>Garanties</th></tr></thead><tbody>{rows}</tbody></table><ul>{next}</ul></main></body></html>")
    }

    fn address(n: usize) -> String {
        if n == 0 { "https://list.example/hosts".into() } else { format!("https://list.example/hosts?page={n}") }
    }

    fn web(door: &dyn Door) -> String {
        bookmarks::add(door, New { address: Some("https://list.example/hosts".into()), folder: "Santé".into(), ..New::default() }).unwrap().id
    }

    #[test]
    fn a_list_followed_to_its_end() {
        let door: Arc<dyn Door> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let mut run = Run::start(door.clone(), &id, How::Follow, None, "test").unwrap();
        let mut n = 0;
        let ended = loop {
            match run.page(&mhtml::make(&address(n), &list_page(n, 4), &[]), &address(n)).unwrap() {
                Step::Saved { next, .. } => {
                    n += 1;
                    assert_eq!(next.as_deref(), Some(address(n).as_str()));
                }
                Step::Ended(record) => break record,
                other => panic!("{other:?}"),
            }
        };
        assert_eq!((ended.pages.len(), ended.ended_by, ended.rows()), (5, EndedBy::End, 60));
        assert_eq!(ended.next, Some(Rule::Rel));
        let found = find(door.as_ref(), &id, "last").unwrap();
        let text = door.read_text(&format!("{}/text.md", found.folder)).unwrap().unwrap().0;
        assert_eq!(extract::table_rows(&text), 60);
        assert!(text.contains("## Page 5 · https://list.example/hosts?page=4"), "{text}");
        let dom = gunzip(&door.read(&format!("{}/002.html.gz", found.folder)).unwrap().unwrap().bytes).unwrap();
        assert!(String::from_utf8(dom).unwrap().contains("Host 1-0"));
        assert!(door.read(&format!("{}/005.mhtml.gz", found.folder)).unwrap().is_some());
    }

    /// A list stopped goes on from its next page, in the same capture, as if it had never stopped;
    /// one that reached its end does not.
    #[test]
    fn a_list_stopped_goes_on_where_it_was() {
        let door: Arc<dyn Door> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let give = |run: &mut Run, n: usize| run.page(&mhtml::make(&address(n), &list_page(n, 4), &[]), &address(n)).unwrap();
        let mut run = Run::start(door.clone(), &id, How::Follow, None, "test").unwrap();
        give(&mut run, 0);
        give(&mut run, 1);
        let stopped = run.finish(EndedBy::Stop).unwrap();
        assert!(stopped.can_go_on("desk"));
        // Written as running a moment ago, another device may be at it; an hour later, it stopped.
        let mut running = Record { ended_by: EndedBy::Running, ..stopped.clone() };
        assert!(!running.can_go_on("desk"));
        // Its own device knows at once that it stopped; an older record says no device.
        assert!(!running.can_go_on(""));
        running.device = "desk".into();
        assert!(running.can_go_on("desk") && !running.can_go_on("phone"));
        running.pages[1].saved = "2026-01-02T10:00:00+01:00".into();
        assert!(running.can_go_on("phone"));
        // Taken up again a moment ago, its pages as old as they are.
        running.resumed = stamp_now().1;
        assert!(!running.can_go_on("phone"));
        // Opened to agents when no sign-in was in it.
        set_agents(door.as_ref(), &id, &stopped.id, true).unwrap();
        drop(run);
        let (mut run, next) = Run::resume(door.clone(), &id, &stopped.id, Some("insurer".into()), "desk").unwrap();
        assert_eq!(next.as_deref(), Some(address(2).as_str()));
        assert_eq!((run.record().ended_by, run.record().pages.len(), run.record().id.as_str()), (EndedBy::Running, 2, stopped.id.as_str()));
        assert!(!run.record().open_to_agents(), "it goes on in a sign-in: closed to agents");
        assert!(matches!(give(&mut run, 2), Step::Saved { page: 3, .. }));
        assert!(matches!(give(&mut run, 3), Step::Saved { page: 4, .. }));
        let Step::Ended(record) = give(&mut run, 4) else { panic!("the list's end") };
        assert_eq!((record.pages.len(), record.ended_by, record.rows()), (5, EndedBy::End, 60));
        assert!(!record.can_go_on("desk"));
        assert!(Run::resume(door.clone(), &id, &record.id, None, "desk").is_err());
        let all = list(door.as_ref(), &id).unwrap();
        assert_eq!(all.len(), 1, "the same capture");
        let text = door.read_text(&format!("{}/text.md", all[0].folder)).unwrap().unwrap().0;
        assert_eq!(extract::table_rows(&text), 60);
    }

    /// A website stopped goes on with the pages its own pages lead to and that were not seen, each
    /// as deep as it was.
    #[test]
    fn a_website_stopped_goes_on_with_what_is_left() {
        let door: Arc<dyn Door> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let mut run = Run::start(door.clone(), &id, How::Site, None, "test").unwrap();
        let give = |run: &mut Run, path: &str, links: &str| {
            let address = format!("https://list.example{path}");
            run.page(&mhtml::make(&address, &page_with(path, links), &[]), &address).unwrap()
        };
        let next_of = |step: Step| match step {
            Step::Saved { next, .. } => next.unwrap_or_default(),
            other => panic!("{other:?}"),
        };
        assert!(next_of(give(&mut run, "/", "<a href=\"/a\">A</a><a href=\"/b\">B</a>")).ends_with("/a"));
        assert!(next_of(give(&mut run, "/a", "<a href=\"/c\">C</a><a href=\"/\">Home</a>")).ends_with("/b"));
        let (left, known) = (run.queue.clone(), run.known.len());
        let stopped = run.finish(EndedBy::Closed).unwrap();
        let (mut again, next) = Run::resume(door.clone(), &id, &stopped.id, None, "desk").unwrap();
        assert_eq!(next.as_deref(), Some("https://list.example/b"));
        assert_eq!((again.queue.clone(), again.depth, again.known.len()), (left, 1, known), "c is two links deep");
        assert!(next_of(give(&mut again, "/b", "<a href=\"/a\">A</a>")).ends_with("/c"));
        assert!(matches!(give(&mut again, "/c", ""), Step::Ended(record) if record.pages.len() == 4 && record.ended_by == EndedBy::End));
    }

    /// Near its most pages, a website goes on with every page that waited.
    #[test]
    fn a_large_website_stopped_loses_no_page() {
        let door: Arc<dyn Door> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let mut run = Run::start(door.clone(), &id, How::Site, None, "test").unwrap();
        run.limit = 10_000;
        let links: String = (0..900).map(|n| format!("<a href=\"/p{n}\">P{n}</a>")).collect();
        let give = |run: &mut Run, address: &str, links: &str| match run.page(&mhtml::make(address, &page_with(address, links), &[]), address).unwrap() {
            Step::Saved { next, .. } => next.unwrap(),
            other => panic!("{other:?}"),
        };
        let mut next = give(&mut run, "https://list.example/", &links);
        for _ in 0..599 {
            next = give(&mut run, &next.clone(), "<a href=\"/\">Home</a>");
        }
        let left = run.queue.clone();
        assert_eq!(left.len(), 300);
        let stopped = run.finish(EndedBy::Stop).unwrap();
        let (again, asked) = Run::resume(door.clone(), &id, &stopped.id, None, "desk").unwrap();
        assert_eq!((asked, again.queue.clone()), (Some(next), left));
    }

    /// A website that answers at other addresses than its links': none is loaded again, each as deep as it was.
    #[test]
    fn a_website_that_redirects_goes_on_as_deep_as_it_was() {
        let door: Arc<dyn Door> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let mut run = Run::start(door.clone(), &id, How::Site, None, "test").unwrap();
        let give = |run: &mut Run, address: &str, links: &str| run.page(&mhtml::make(address, &page_with(address, links), &[]), address).unwrap();
        give(&mut run, "https://list.example/", "<a href=\"http://list.example/a\">A</a>");
        give(&mut run, "https://list.example/a/", "<a href=\"http://list.example/b\">B</a>");
        give(&mut run, "https://list.example/b/", "<a href=\"http://list.example/c\">C</a><a href=\"http://list.example/a\">A</a>");
        let stopped = run.finish(EndedBy::Stop).unwrap();
        assert_eq!(stopped.pages.iter().map(|p| (p.asked.as_str(), p.depth)).collect::<Vec<_>>(), [("", 0), ("http://list.example/a", 1), ("http://list.example/b", 2)]);
        let (again, next) = Run::resume(door.clone(), &id, &stopped.id, None, "desk").unwrap();
        assert_eq!((next.as_deref(), again.depth, again.queue.len()), (Some("http://list.example/c"), 3, 0));
    }

    /// Nothing is taken for the end, nor taken away, when the capture is not whole here.
    #[test]
    fn a_capture_not_whole_here_is_not_taken_up() {
        let door: Arc<dyn Door> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let mut run = Run::start(door.clone(), &id, How::Follow, None, "test").unwrap();
        for n in 0..2 {
            run.page(&mhtml::make(&address(n), &list_page(n, 4), &[]), &address(n)).unwrap();
        }
        let stopped = run.finish(EndedBy::Stop).unwrap();
        let folder = run.folder.clone();
        let refused = |why: &'static str| {
            assert_eq!(Run::resume(door.clone(), &id, &stopped.id, None, "desk").err(), Some(Error::Refused(why)));
            assert_eq!(find(door.as_ref(), &id, "last").unwrap().record, stopped, "nothing written");
        };
        // Another device went on: its pages came, its record not yet.
        for n in 3..5 {
            door.write(&format!("{folder}/{n:03}.md"), b"theirs", Expect::Absent).unwrap();
        }
        refused(ON_ELSEWHERE);
        assert!(door.read(&format!("{folder}/003.md")).unwrap().is_some() && door.read(&format!("{folder}/004.md")).unwrap().is_some());
        door.remove(&format!("{folder}/003.md")).unwrap();
        door.remove(&format!("{folder}/004.md")).unwrap();
        let page = format!("{folder}/002.html.gz");
        let whole = door.read(&page).unwrap().unwrap().bytes;
        door.write_unversioned(&page, b"not gzip", Expect::Any).unwrap();
        refused(UNREADABLE);
        door.remove(&page).unwrap();
        refused(NOT_ALL_HERE);
        door.write_unversioned(&page, &whole, Expect::Any).unwrap();
        assert!(Run::resume(door.clone(), &id, &stopped.id, None, "desk").is_ok());
    }

    /// A page whose files are whole is named, whichever device kept it; one in part is taken away
    /// on the device that was writing it alone.
    #[test]
    fn a_page_its_record_does_not_name_is_never_lost() {
        let door: Arc<dyn Door> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let give = |run: &mut Run, n: usize| run.page(&mhtml::make(&address(n), &list_page(n, 5), &[]), &address(n)).unwrap();
        let mut run = Run::start(door.clone(), &id, How::Follow, None, "test").unwrap();
        run.made_on("desk").unwrap();
        give(&mut run, 0);
        give(&mut run, 1);
        let stopped = run.finish(EndedBy::Stop).unwrap();
        let folder = run.folder.clone();
        drop(run);
        // The phone goes on with the third page; its files are here, its record is not.
        let (mut phone, _) = Run::resume(door.clone(), &id, &stopped.id, None, "phone").unwrap();
        give(&mut phone, 2);
        let third = phone.record().pages[2].clone();
        write_record(door.as_ref(), &folder, &stopped).unwrap();
        let (run, next) = Run::resume(door.clone(), &id, &stopped.id, None, "desk").unwrap();
        let named = &run.record().pages[2];
        assert_eq!((&named.address, &named.title, &named.text_hash, named.rows, &named.saved[..16]), (&third.address, &third.title, &third.text_hash, third.rows, &third.saved[..16]));
        assert_eq!(next.as_deref(), Some(address(3).as_str()));
        // In part, after a capture that ended: another device's on its way, left alone on each.
        write_record(door.as_ref(), &folder, &stopped).unwrap();
        door.remove(&format!("{folder}/003.md")).unwrap();
        for device in ["phone", "desk"] {
            assert_eq!(Run::resume(door.clone(), &id, &stopped.id, None, device).err(), Some(Error::Refused(IN_PART)), "{device}");
            assert!(door.read(&format!("{folder}/003.html.gz")).unwrap().is_some() && door.read(&format!("{folder}/003.mhtml.gz")).unwrap().is_some());
            assert_eq!(find(door.as_ref(), &id, "last").unwrap().record, stopped, "nothing written");
        }
        // In part, its record still running, on whichever device: the record does not say whose
        // the part is, and it is left alone.
        let cut = |device: &str| Record { ended: String::new(), ended_by: EndedBy::Running, started: "2026-01-01T10:00:00+00:00".into(), resumed: String::new(), device: device.into(), pages: stopped.pages.iter().map(|p| Page { saved: "2026-01-01T10:01:00+00:00".into(), ..p.clone() }).collect(), ..stopped.clone() };
        for (written, device) in [("desk", "phone"), ("", "desk"), ("desk", "desk")] {
            write_record(door.as_ref(), &folder, &cut(written)).unwrap();
            assert_eq!(Run::resume(door.clone(), &id, &stopped.id, None, device).err(), Some(Error::Refused(IN_PART)), "{written} {device}");
            assert!(door.read(&format!("{folder}/003.html.gz")).unwrap().is_some());
        }
    }

    /// A store that fails once a page's first file is written, as Sioul ending there.
    struct Cut(Arc<Memory>);

    impl Door for Cut {
        fn read(&self, path: &str) -> Result<Option<crate::clients::door::Opened>, crate::clients::Error> {
            self.0.read(path)
        }
        fn write(&self, path: &str, bytes: &[u8], expect: Expect) -> Result<u64, crate::clients::Error> {
            if path.ends_with(".mhtml.gz") { Err(crate::clients::Error::Refused("cut")) } else { self.0.write(path, bytes, expect) }
        }
        fn remove(&self, _: &str) -> Result<bool, crate::clients::Error> {
            Err(crate::clients::Error::Refused("cut"))
        }
        fn list(&self, folder: &str) -> Result<Vec<String>, crate::clients::Error> {
            self.0.list(folder)
        }
        fn folders(&self, under: &str) -> Result<Vec<String>, crate::clients::Error> {
            self.0.folders(under)
        }
        fn purge(&self, path: &str) -> Result<bool, crate::clients::Error> {
            self.0.purge(path)
        }
        fn purge_under(&self, folder: &str) -> Result<usize, crate::clients::Error> {
            self.0.purge_under(folder)
        }
    }

    /// A page cut by Sioul's end is taken again on the device that was writing it, and nothing is
    /// removed; another's part, at the same page, is left alone until it has waited a day.
    #[test]
    fn a_page_in_part_is_taken_again_by_the_device_that_was_writing_it() {
        let door: Arc<Memory> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let archive = |n: usize| mhtml::make(&address(n), &list_page(n, 5), &[]);
        let mut run = Run::start(door.clone(), &id, How::Follow, None, "test").unwrap();
        run.made_on("desk").unwrap();
        run.page(&archive(0), &address(0)).unwrap();
        let (folder, capture, desk) = (run.folder.clone(), run.record.id.clone(), run.mark.clone());
        assert!(!desk.exists(), "a page named leaves no mark");
        run.door = Arc::new(Cut(door.clone()));
        assert!(run.page(&archive(1), &address(1)).is_err());
        let part = format!("{folder}/002.html.gz");
        let ours = door.read(&part).unwrap().unwrap().bytes;
        // Another device has no such mark.
        let phone = desk.with_extension("phone");
        let on = |device: &str, mark: &std::path::Path| Run::resume_noted(door.clone(), &id, &capture, None, device, mark.to_path_buf(), false);
        let record = door.read(&format!("{folder}/capture.toml")).unwrap().unwrap().bytes;
        let old = String::from_utf8(record).unwrap().replace("ended_by = \"running\"", "ended_by = \"closed\"");
        door.write(&format!("{folder}/capture.toml"), old.as_bytes(), Expect::Any).unwrap();
        assert_eq!(on("phone", &phone).err(), Some(Error::Refused(IN_PART)));
        // Here, twice over: nothing is taken away until the page is there whole.
        for _ in 0..2 {
            let (_, next) = on("desk", &desk).unwrap();
            assert_eq!(next.as_deref(), Some(address(1).as_str()));
            assert_eq!(door.read(&part).unwrap().unwrap().bytes, ours);
        }
        // Another device's part in its place: not what was being written here.
        let theirs = gzip(b"<html><body>theirs</body></html>");
        door.write(&part, &theirs, Expect::Any).unwrap();
        assert_eq!(on("desk", &desk).err(), Some(Error::Refused(IN_PART)));
        assert_eq!(door.read(&part).unwrap().unwrap().bytes, theirs);
        // Still alone a day later, its page is taken again; changed meanwhile, it waits again.
        let mut mark = Mark::of(&desk, 2);
        mark.since -= crate::bookmarks::part::WAIT;
        mark.save(&desk);
        let (mut run, next) = on("desk", &desk).unwrap();
        assert_eq!(next.as_deref(), Some(address(1).as_str()));
        assert!(matches!(run.page(&archive(1), &address(1)).unwrap(), Step::Saved { page: 2, .. }));
        assert_eq!(door.read(&part).unwrap().unwrap().bytes, ours);
        assert!(!desk.exists());
        // A part that grew since is a page on its way.
        let mut mark = Mark { page: 3, since: 1, waiting: Files::from([("md".into(), "other".into())]), ..Mark::default() };
        assert!(!mark.waited(&desk, &Files::from([("md".into(), "one".into())]), 1_000_000));
        assert!(mark.waited(&desk, &Files::from([("md".into(), "one".into())]), 1_000_000 + crate::bookmarks::part::WAIT));
        Mark::forget(&desk);
        Mark::forget(&phone);
    }

    /// A page in part with a file that does not read says so in its own words, each
    /// time; taken again when the person asks, and only then. A file come whole since is left.
    #[test]
    fn a_page_whose_file_does_not_read_is_taken_again_when_asked() {
        for zipped in [true, false] {
            let door: Arc<Memory> = Arc::new(Memory::new());
            let id = web(door.as_ref());
            let archive = |n: usize| mhtml::make(&address(n), &list_page(n, 5), &[]);
            let mut run = Run::start(door.clone(), &id, How::Follow, None, "test").unwrap();
            run.page(&archive(0), &address(0)).unwrap();
            let stopped = run.finish(EndedBy::Stop).unwrap();
            let (folder, note) = (run.folder.clone(), run.mark.with_extension("again"));
            let part = format!("{folder}/002.html.gz");
            let harm = || {
                let _ = door.remove(&part);
                door.write(&part, b"cut", Expect::Absent).unwrap();
                if !zipped {
                    door.damage(&part);
                }
            };
            harm();
            let on = |again: bool| Run::resume_noted(door.clone(), &id, &stopped.id, None, "desk", note.clone(), again);
            for _ in 0..2 {
                assert_eq!(on(false).err(), Some(Error::Refused(NEXT_UNREADABLE)), "{zipped}");
                assert_eq!(find(door.as_ref(), &id, "last").unwrap().record, stopped, "nothing written");
            }
            // Asked: the next page to load, its file as it was until the page is there.
            let (mut run, next) = on(true).unwrap();
            assert_eq!(next.as_deref(), Some(address(1).as_str()));
            assert!(door.read(&part).map_or(true, |there| there.unwrap().bytes == b"cut"));
            // Come whole meanwhile: never written over.
            let theirs = gzip(b"<html><body>theirs</body></html>");
            door.write(&part, &theirs, Expect::Any).unwrap();
            assert!(run.page(&archive(1), &address(1)).is_err());
            assert_eq!(door.read(&part).unwrap().unwrap().bytes, theirs);
            drop(run);
            // It reads now: asked or not, another device's part waits.
            Mark::forget(&note);
            write_record(door.as_ref(), &folder, &stopped).unwrap();
            assert_eq!(on(true).err(), Some(Error::Refused(IN_PART)), "{zipped}");
            harm();
            let (mut run, _) = on(true).unwrap();
            assert!(matches!(run.page(&archive(1), &address(1)).unwrap(), Step::Saved { page: 2, .. }));
            let record = find(door.as_ref(), &id, "last").unwrap().record;
            assert!(record.pages.len() == 2 && unnamed_page(door.as_ref(), &folder, 2).unwrap().is_some());
            Mark::forget(&note);
        }
    }

    /// A page one of whose files can't be written leaves none of them: the capture, ended there,
    /// is taken up again at that page.
    #[test]
    fn a_page_that_can_not_be_written_leaves_nothing_in_part() {
        let door: Arc<dyn Door> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let mut run = Run::start(door.clone(), &id, How::Follow, None, "test").unwrap();
        run.made_on("desk").unwrap();
        run.page(&mhtml::make(&address(0), &list_page(0, 5), &[]), &address(0)).unwrap();
        let folder = run.folder.clone();
        // A text there already: it is never written over, so the page's own can't be.
        let taken = format!("{folder}/002.md");
        door.write(&taken, b"there", Expect::Absent).unwrap();
        assert!(run.page(&mhtml::make(&address(1), &list_page(1, 5), &[]), &address(1)).is_err());
        assert!(door.read(&format!("{folder}/002.html.gz")).unwrap().is_none() && door.read(&format!("{folder}/002.mhtml.gz")).unwrap().is_none());
        assert!(door.read(&taken).unwrap().is_some());
        door.remove(&taken).unwrap();
        let stopped = run.finish(EndedBy::Error).unwrap();
        let (_, next) = Run::resume(door.clone(), &id, &stopped.id, None, "desk").unwrap();
        assert_eq!(next.as_deref(), Some(address(1).as_str()));
    }

    /// A list whose pages answer at another address than the one asked goes on; its first page,
    /// or a sign-in, still waits.
    #[test]
    fn a_list_whose_pages_redirect_goes_on() {
        let door: Arc<dyn Door> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let at = |n: usize| format!("https://list.example/hosts?p={n}");
        let page = |n: usize| mhtml::make(&at(n), &format!("<html><body><p>Hosts of page {n}</p><a rel=\"next\" href=\"/hosts/page/{}\">Next</a></body></html>", n + 1), &[]);
        let mut run = Run::start(door.clone(), &id, How::Follow, None, "test").unwrap();
        for n in 1..3 {
            assert!(matches!(run.page(&page(n), &at(n)).unwrap(), Step::Saved { .. }));
        }
        let stopped = run.finish(EndedBy::Stop).unwrap();
        assert_eq!(stopped.pages[1].asked, "https://list.example/hosts/page/2");
        let (mut run, next) = Run::resume(door.clone(), &id, &stopped.id, None, "desk").unwrap();
        assert_eq!(next.as_deref(), Some("https://list.example/hosts/page/3"));
        assert_eq!(run.page(&page(1), &at(1)).unwrap(), Step::Elsewhere, "the list's first page");
        let login = "https://list.example/login?back=3";
        assert_eq!(run.page(&mhtml::make(login, "<html><body>Sign in</body></html>", &[]), login).unwrap(), Step::Elsewhere);
        assert!(matches!(run.page(&page(3), &at(3)).unwrap(), Step::Saved { page: 3, .. }));
    }

    /// What the person says of a capture while it runs stands: closed to agents, kept, removed.
    #[test]
    fn a_word_said_while_it_runs_stands() {
        let door: Arc<dyn Door> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let mut run = Run::start(door.clone(), &id, How::Follow, None, "test").unwrap();
        run.made_on("desk").unwrap();
        let capture = run.record().id.clone();
        let mut give = |n: usize| run.page(&mhtml::make(&address(n), &list_page(n, 9), &[]), &address(n));
        give(0).unwrap();
        set_agents(door.as_ref(), &id, &capture, false).unwrap();
        set_keep(door.as_ref(), &id, &capture, true).unwrap();
        give(1).unwrap();
        let record = find(door.as_ref(), &id, &capture).unwrap().record;
        assert_eq!((record.open_to_agents(), record.keep, record.pages.len(), record.device.as_str()), (false, true, 2, "desk"));
        remove(door.as_ref(), &id, &capture).unwrap();
        assert_eq!(give(2), Err(Error::NotFound));
        assert!(run.finish(EndedBy::Stop).is_err());
        assert!(door.list(&run.folder).unwrap().is_empty(), "nothing of it comes back");
    }

    /// Opened to agents, then gone on with in a sign-in: closed, whether or not it had one before.
    #[test]
    fn a_sign_in_closes_what_was_opened_to_agents() {
        for before in [None, Some("insurer".to_string())] {
            let door: Arc<dyn Door> = Arc::new(Memory::new());
            let id = web(door.as_ref());
            let mut run = Run::start(door.clone(), &id, How::Follow, before, "test").unwrap();
            run.page(&mhtml::make(&address(0), &list_page(0, 4), &[]), &address(0)).unwrap();
            let stopped = run.finish(EndedBy::Stop).unwrap();
            set_agents(door.as_ref(), &id, &stopped.id, true).unwrap();
            let (run, _) = Run::resume(door.clone(), &id, &stopped.id, Some("insurer".into()), "desk").unwrap();
            assert!(!run.record().open_to_agents());
            assert!(!find(door.as_ref(), &id, "last").unwrap().record.open_to_agents());
        }
    }

    /// The sign-in ended meanwhile: its page, or the list's first, is neither the next page nor the end.
    #[test]
    fn another_page_than_the_one_asked_waits() {
        let door: Arc<dyn Door> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let mut run = Run::start(door.clone(), &id, How::Follow, None, "test").unwrap();
        for n in 0..2 {
            run.page(&mhtml::make(&address(n), &list_page(n, 4), &[]), &address(n)).unwrap();
        }
        let stopped = run.finish(EndedBy::Stop).unwrap();
        let (mut run, _) = Run::resume(door.clone(), &id, &stopped.id, None, "desk").unwrap();
        let login = "https://list.example/login?back=%2Fhosts%3Fpage%3D2";
        assert_eq!(run.page(&mhtml::make(login, &list_page(9, 4), &[]), login).unwrap(), Step::Elsewhere);
        assert_eq!(run.page(&mhtml::make(&address(0), &list_page(0, 4), &[]), &address(0)).unwrap(), Step::Elsewhere);
        assert_eq!(run.record().pages.len(), 2);
        assert!(matches!(run.page(&mhtml::make(&address(2), &list_page(2, 4), &[]), &address(2)).unwrap(), Step::Saved { page: 3, .. }));
        assert!(same_page("http://www.list.example/a/?p=1#x", "https://list.example/a?p=1") && !same_page("https://list.example/a?p=1", "https://list.example/a?p=2"));
    }

    #[test]
    fn a_whole_site_is_followed_breadth_first() {
        let door: Arc<dyn Door> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let mut run = Run::start(door.clone(), &id, How::Site, None, "test").unwrap();
        let root = "https://list.example/";
        let about = "https://list.example/about";
        let docs = "https://list.example/docs";
        let root_page = "<html><head><title>Root</title></head><body><main><h1>Root</h1><a href=\"/about\">About</a><a href=\"/docs\">Docs</a><a href=\"https://elsewhere.example/page\">Elsewhere</a></main></body></html>";
        match run.page(&mhtml::make(root, root_page, &[]), root).unwrap() {
            Step::Saved { page: 1, next } => assert_eq!(next.as_deref(), Some(about)),
            other => panic!("{other:?}"),
        }
        let about_page = "<html><head><title>About</title></head><body><main><h1>About</h1><a href=\"/docs\">Docs again</a><a href=\"/contact\">Contact</a></main></body></html>";
        match run.page(&mhtml::make(about, about_page, &[]), about).unwrap() {
            Step::Saved { page: 2, next } => assert_eq!(next.as_deref(), Some(docs)),
            other => panic!("{other:?}"),
        }
        let docs_page = "<html><head><title>Docs</title></head><body><main><h1>Docs</h1><a href=\"/contact\">Contact</a></main></body></html>";
        match run.page(&mhtml::make(docs, docs_page, &[]), docs).unwrap() {
            Step::Saved { page: 3, next } => assert_eq!(next.as_deref(), Some("https://list.example/contact")),
            other => panic!("{other:?}"),
        }
        let contact = "<html><head><title>Contact</title></head><body><main><h1>Contact</h1></main></body></html>";
        match run.page(&mhtml::make("https://list.example/contact", contact, &[]), "https://list.example/contact").unwrap() {
            Step::Ended(record) => assert_eq!((record.how, record.ended_by, record.pages.len()), (How::Site, EndedBy::End, 4)),
            other => panic!("{other:?}"),
        }
    }

    fn page_with(title: &str, links: &str) -> String {
        format!("<html><head><title>{title}</title></head><body><main><h1>{title}</h1>{links}</main></body></html>")
    }

    /// A whole website never follows what acts on an account, a file, an
    /// action asked in a query, nor a link marked against following (review of
    /// 8 December 2026, B8, S6): only pages.
    #[test]
    fn a_whole_site_follows_pages_only() {
        let door: Arc<dyn Door> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let mut run = Run::start(door.clone(), &id, How::Site, None, "test").unwrap();
        let root = "https://list.example/";
        let links = concat!(
            "<a href=\"/logout\">Bye</a><a href=\"/account/delete?id=3\">Account</a><a href=\"/news?action=remove&id=2\">News</a>",
            "<a href=\"/newsletter/unsubscribe\">Letters</a><a rel=\"nofollow external\" href=\"/x\">X</a><a data-method=\"delete\" href=\"/y\">Y</a>",
            "<a href=\"/setup.exe\">Setup</a><a href=\"/report.pdf\">Report</a><a href=\"/archive.tar.xz\">Archive</a><a download href=\"/z\">Z</a>",
            "<a href=\"/session\">Se déconnecter</a><a href=\"/orders/42\">Cancel order</a><a href=\"/mail?do=markall\">Mail</a>",
            "<a href=\"/page.php\">Page</a><a href=\"/about\">About</a><a href=\"https://other.list.example/b\">Other host</a><a href=\"https://www.list.example/team\">Team</a>"
        );
        let mut followed = Vec::new();
        let mut next = match run.page(&mhtml::make(root, &page_with("Root", links), &[]), root).unwrap() {
            Step::Saved { next, .. } => next,
            other => panic!("{other:?}"),
        };
        while let Some(address) = next {
            followed.push(address.clone());
            next = match run.page(&mhtml::make(&address, &page_with(&address, ""), &[]), &address).unwrap() {
                Step::Saved { next, .. } => next,
                Step::Ended(_) => None,
                other => panic!("{other:?}"),
            };
        }
        assert_eq!(followed, ["https://list.example/page.php", "https://list.example/about", "https://www.list.example/team"]);
    }

    /// A whole website is captured from the web only: never a private address.
    #[test]
    fn a_whole_site_is_never_private() {
        for private in ["http://localhost:8080/", "http://192.168.1.10/", "http://10.0.0.1/admin", "http://[::1]/", "https://nas.local/", "https://router/", "file:///etc/passwd", "http://100.64.0.1/"] {
            assert!(site_refusal(private).is_some(), "{private}");
        }
        assert_eq!(site_refusal("https://www.list.example/hosts"), None);
        assert_eq!((site_host("https://www.list.example/a"), site_host("https://list.example/b"), site_host("https://a.github.io/")), ("list.example".to_string(), "list.example".to_string(), "a.github.io".to_string()));
        let door: Arc<dyn Door> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let mut run = Run::start(door.clone(), &id, How::Site, None, "test").unwrap();
        let home = "http://192.168.1.10/";
        assert!(run.page(&mhtml::make(home, &page_with("Router", "<a href=\"/wifi\">Wi-Fi</a>"), &[]), home).is_err());
        assert_eq!(run.record().ended_by, EndedBy::Error);
        assert!(run.record().pages.is_empty());
    }

    /// A page that fails to load, leaves the site or is too big is skipped
    /// and counted, never the end; depth and bytes in all are bounded (S7, S9).
    #[test]
    fn a_whole_site_skips_bad_pages_and_keeps_to_its_bounds() {
        let door: Arc<dyn Door> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let mut run = Run::start(door.clone(), &id, How::Site, None, "test").unwrap();
        let root = "https://list.example/";
        let links = "<a href=\"/a\">A</a><a href=\"/b\">B</a><a href=\"/c\">C</a><a href=\"/d\">D</a>";
        assert!(matches!(run.page(&mhtml::make(root, &page_with("Root", links), &[]), root).unwrap(), Step::Saved { next: Some(ref n), .. } if n == "https://list.example/a"));
        // /a failed to load twice: skipped, /b next.
        assert!(matches!(run.skip().unwrap(), Step::Saved { next: Some(ref n), .. } if n == "https://list.example/b"));
        // /b redirected to another site: skipped, /c next.
        let away = "https://elsewhere.example/login";
        assert!(matches!(run.page(&mhtml::make(away, &page_with("Away", ""), &[]), away).unwrap(), Step::Saved { next: Some(ref n), .. } if n == "https://list.example/c"));
        // /c at the deepest level: its links are not followed.
        run.depth = SITE_DEPTH;
        let c = "https://list.example/c";
        assert!(matches!(run.page(&mhtml::make(c, &page_with("C", "<a href=\"/deeper\">Deeper</a>"), &[]), c).unwrap(), Step::Saved { next: Some(ref n), .. } if n == "https://list.example/d"));
        // The bytes in all reached: it ends at the limit.
        run.bytes = SITE_BYTES;
        let d = "https://list.example/d";
        match run.page(&mhtml::make(d, &page_with("D", ""), &[]), d).unwrap() {
            Step::Ended(record) => assert_eq!((record.ended_by, record.pages.len(), record.skipped), (EndedBy::Limit, 2, 2)),
            other => panic!("{other:?}"),
        }
    }

    /// A whole website captured in a pinned site's sign-in (the person's
    /// decision of 8 December 2026) keeps its session, so it is closed to
    /// agents until opened, and never follows a log-out, sign-out, delete or
    /// unsubscribe link, nor an action asked in a query: only page loads.
    #[test]
    fn a_whole_site_in_a_sign_in_never_signs_out() {
        let door: Arc<dyn Door> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let mut run = Run::start(door.clone(), &id, How::Site, Some("insurer".into()), "test").unwrap();
        assert_eq!(run.record().session.as_deref(), Some("insurer"));
        assert!(!run.record().open_to_agents(), "a sign-in's capture is closed to agents until opened");
        let root = "https://claims.insurer.example/account";
        let links = concat!(
            "<a href=\"/logout\">Log out</a><a href=\"/auth/signout?next=/\">Bye</a><a href=\"/session/end\">Se déconnecter</a>",
            "<a href=\"/account/delete\">Account</a><a href=\"/letters?action=unsubscribe\">Letters</a><a href=\"/x?_method=delete\">X</a>",
            "<a href=\"/claims\">Claims</a>"
        );
        let next = match run.page(&mhtml::make(root, &page_with("Account", links), &[]), root).unwrap() {
            Step::Saved { next, .. } => next,
            other => panic!("{other:?}"),
        };
        assert_eq!(next.as_deref(), Some("https://claims.insurer.example/claims"));
        assert!(run.queue.is_empty(), "nothing else queued: {:?}", run.queue);
    }

    /// A page of endless links queues no more than the pages a whole website
    /// may still take (review of the branch mcp-fix, 8 December 2026).
    #[test]
    fn a_whole_site_queues_no_more_than_its_pages() {
        let door: Arc<dyn Door> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let mut run = Run::start(door.clone(), &id, How::Site, None, "test").unwrap();
        let root = "https://list.example/";
        let links: String = (0..SITE_PAGES * 3).map(|n| format!("<a href=\"/day/{n}\">{n}</a>")).collect();
        assert!(matches!(run.page(&mhtml::make(root, &page_with("Root", &links), &[]), root).unwrap(), Step::Saved { .. }));
        assert_eq!(run.queue.len() + run.record.pages.len() + 1, SITE_PAGES, "one page saved, one handed on as the next, the rest queued up to the cap");
        assert!(run.known.len() <= SITE_PAGES + 1);
    }

    #[test]
    fn a_challenge_pauses_and_a_repeat_ends() {
        let door: Arc<dyn Door> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let mut run = Run::start(door.clone(), &id, How::Follow, None, "test").unwrap();
        assert!(matches!(run.page(&mhtml::make(&address(0), &list_page(0, 9), &[]), &address(0)).unwrap(), Step::Saved { .. }));
        let wall = "<html><head><title>Just a moment...</title></head><body><div class=cf-turnstile></div></body></html>";
        assert_eq!(run.page(&mhtml::make(&address(1), wall, &[]), &address(1)).unwrap(), Step::Challenge);
        // The same page as before: the step has not shown yet, four times, then a repeat.
        for _ in 0..3 {
            assert_eq!(run.page(&mhtml::make(&address(0), &list_page(0, 9), &[]), &address(0)).unwrap(), Step::Unchanged);
        }
        match run.page(&mhtml::make(&address(0), &list_page(0, 9), &[]), &address(0)).unwrap() {
            Step::Ended(record) => assert_eq!((record.ended_by, record.pages.len()), (EndedBy::Repeat, 1)),
            other => panic!("{other:?}"),
        }
    }

    /// A page of another site, shown while a list is followed, is never kept: the capture waits for its own site (S1).
    #[test]
    fn a_page_of_another_site_is_not_kept() {
        let door: Arc<dyn Door> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let mut run = Run::start(door.clone(), &id, How::Follow, None, "test").unwrap();
        assert!(matches!(run.page(&mhtml::make(&address(0), &list_page(0, 3), &[]), &address(0)).unwrap(), Step::Saved { .. }));
        let away = "https://account.insurer.example/claims";
        assert_eq!(run.page(&mhtml::make(away, &list_page(7, 9), &[]), away).unwrap(), Step::Elsewhere);
        assert!(matches!(run.page(&mhtml::make(&address(1), &list_page(1, 3), &[]), &address(1)).unwrap(), Step::Saved { page: 2, .. }));
        assert!(run.record().pages.iter().all(|p| p.address.starts_with("https://list.example/")));
    }

    #[test]
    fn the_limit_asks_and_goes_on() {
        let door: Arc<dyn Door> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let mut run = Run::start(door.clone(), &id, How::Follow, None, "test").unwrap();
        run.limit = 2;
        assert!(matches!(run.page(&mhtml::make(&address(0), &list_page(0, 9), &[]), &address(0)).unwrap(), Step::Saved { .. }));
        assert_eq!(run.page(&mhtml::make(&address(1), &list_page(1, 9), &[]), &address(1)).unwrap(), Step::Limit { pages: 2 });
        assert_eq!(run.go_on().as_deref(), Some(address(2).as_str()));
        assert_eq!(run.limit, 2 + LIMIT);
        let record = run.finish(EndedBy::Stop).unwrap();
        assert_eq!((record.ended_by, record.pages.len()), (EndedBy::Stop, 2));
    }

    /// The last three captures with content are kept, and any kept by hand; a sign-in's capture is closed until opened.
    #[test]
    fn keeping_and_agents() {
        let door: Arc<dyn Door> = Arc::new(Memory::new());
        let id = web(door.as_ref());
        let mut ids = Vec::new();
        for i in 0..5 {
            let mut run = Run::start(door.clone(), &id, How::Page, (i == 4).then(|| "insurer".to_string()), "test").unwrap();
            // Two captures in one second: told apart.
            let page = list_page(i, 0);
            match run.page(&mhtml::make(&address(0), &page, &[]), &address(0)).unwrap() {
                Step::Ended(record) => ids.push(record.id.clone()),
                other => panic!("{other:?}"),
            }
            if i == 0 {
                set_keep(door.as_ref(), &id, &ids[0], true).unwrap();
            }
        }
        let kept: Vec<String> = list(door.as_ref(), &id).unwrap().into_iter().map(|f| f.record.id).collect();
        assert_eq!(kept.len(), 4, "{kept:?}");
        assert!(kept.contains(&ids[0]) && kept.contains(&ids[4]) && !kept.contains(&ids[1]), "{kept:?} {ids:?}");
        let signed = find(door.as_ref(), &id, "last").unwrap().record;
        assert!(signed.session.is_some() && !signed.open_to_agents());
        assert!(set_agents(door.as_ref(), &id, &signed.id, true).unwrap().open_to_agents());
        assert!(find(door.as_ref(), &id, &ids[2]).unwrap().record.open_to_agents());
        // The person's word closes any capture, one made outside every pinned site too (S4).
        assert!(!set_agents(door.as_ref(), &id, &ids[2], false).unwrap().open_to_agents());
        assert!(!find(door.as_ref(), &id, &ids[2]).unwrap().record.open_to_agents());
    }

    #[test]
    fn a_session_is_known_by_the_domain() {
        let site = |id: &str, url: &str| crate::sites::Site {
            id: id.into(),
            name: id.into(),
            url: url.into(),
            kind: String::new(),
            categories: Vec::new(),
            realtime: false,
            muted: false,
            background: false,
            microphone: false,
            camera: false,
            screen: false,
            clipboard: false,
            discard: false,
            announced_by: Vec::new(),
            area: crate::areas::Area::ADMIN,
            personal: false,
        };
        let sites = [site("insurer", "https://www.insurer.example/account"), site("bank", "https://bank.example")];
        assert_eq!(session_of(&sites, "https://claims.insurer.example/list?page=2").as_deref(), Some("insurer"));
        assert_eq!(session_of(&sites, "https://list.example/hosts"), None);
    }
}
