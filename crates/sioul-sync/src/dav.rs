// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Contacts and calendars on a server: CardDAV (RFC 6352) and CalDAV (RFC
//! 4791), both WebDAV (RFC 4918), synced both ways with the folders on disk
//! (`sioul_core::vdir`).
//!
//! - **Finding them**: the address you give, else `/.well-known/caldav` and
//!   `/.well-known/carddav` on the domain (RFC 6764), else the known places of
//!   some providers, else the domain's own records (`_caldavs._tcp`,
//!   `_carddavs._tcp`, within your domain or your mail server's); then your principal (RFC 5397) and its home sets, and
//!   the address books and calendars in them.
//! - **What you changed here goes first**: a changed file is sent with
//!   `If-Match` and its ETag, so nobody's change is overwritten silently; a new
//!   one with `If-None-Match: *`; a deleted one is deleted there.
//! - **Then what changed there**: with the sync token when the server keeps
//!   one (RFC 6578), else by comparing ETags; changed items come in batches
//!   (`calendar-multiget`, `addressbook-multiget`) of 50 at most, half as
//!   many after a slow or cut answer, twice as many again after quick ones
//!   (`pace`).
//! - **A new item whose UID the server holds already** (an invitation
//!   answered on two devices): the item there takes its place here, said
//!   when its answer differs (`same_uid_there`, `adopt`).
//! - **When both changed the same item**, the server's version wins and yours
//!   is kept among this device's earlier versions (`history::ACCOUNTS`), which
//!   the window lists and puts back, said in the report.
//! - **Cut short** (the network lost, the app killed), a sync resumes where it
//!   stopped: what was sent or brought is known at once, never sent twice.
//!
//! Only HTTPS, with the password in the system keyring and sent as Basic
//! authentication over TLS; for Google, its OAuth access token instead
//! (google.rs). A small client on `ureq`, written for this: the protocol
//! needed is a handful of requests.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::http::{Policy, Said, Sent as SentBytes};
use crate::SyncError;
use crate::fetch::{Control, Parked};
use sioul_core::config::{Account, state_dir};
use sioul_core::connections::{Log, Round};
use sioul_core::refused::{self, Tried};
use sioul_core::vdir::{self, ItemState, Kind, State};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub(crate) const DAV: &str = "DAV:";
pub(crate) const CALDAV: &str = "urn:ietf:params:xml:ns:caldav";
const CARDDAV: &str = "urn:ietf:params:xml:ns:carddav";
pub(crate) const CALSERVER: &str = "http://calendarserver.org/ns/";
pub(crate) const APPLE: &str = "http://apple.com/ns/ical/";
/// Nextcloud's (ownCloud's) namespace: its sharing and a calendar's owner.
pub(crate) const OWNCLOUD: &str = "http://owncloud.org/ns";
/// Nextcloud's own: a card's favourite (`favorite`), a property of the
/// person's on each card, kept outside the vCard.
pub(crate) const NEXTCLOUD: &str = "http://nextcloud.com/ns";

/// Items asked for in one multiget, at most: the batch after quick answers.
const BATCH: usize = 50;

/// A multiget answered in this long or more is slow: the next batch of that
/// collection is half as large (one item at least). A batch of 50 events with
/// their attachments, or of 50 cards with their photos, on a weak signal, can
/// take longer than a request may (`BUDGET`): asked again whole, it would fail
/// again at every sync.
const SLOW: Duration = if cfg!(test) { Duration::from_millis(600) } else { Duration::from_secs(20) };

/// A multiget answered within this is quick: the next batch is twice as
/// large, up to `BATCH`.
const QUICK: Duration = if cfg!(test) { Duration::from_millis(300) } else { Duration::from_secs(5) };

/// Each collection's batch now, by its address, in this process: halved after
/// a slow answer or a cut one, doubled after a quick one (`pace`). Not kept
/// on disk: a new start begins at `BATCH`, and a slow line slows it again at
/// the first batch.
static PACE: Mutex<BTreeMap<String, usize>> = Mutex::new(BTreeMap::new());

/// The batch of the collection at `url` now.
fn batch_of(url: &str) -> usize {
    PACE.lock().ok().and_then(|pace| pace.get(&path_key(url)).copied()).unwrap_or(BATCH)
}

/// A multiget of that collection answered (`Some`: in that long) or cut by
/// the network (`None`): its next batch follows.
fn pace(url: &str, took: Option<Duration>) {
    let Ok(mut pace) = PACE.lock() else { return };
    let now = pace.get(&path_key(url)).copied().unwrap_or(BATCH);
    let next = match took {
        Some(took) if took <= QUICK => (now * 2).min(BATCH),
        Some(took) if took < SLOW => now,
        _ => (now / 2).max(1),
    };
    pace.insert(path_key(url), next);
}

/// A connection to one server, with its login.
pub struct Client {
    agent: ureq::Agent,
    /// Its requests in the connection log: one line for a round.
    round: Round,
    authorization: Mutex<String>,
    /// A Google account's address: its access token ends after an hour, and a
    /// refused one is asked again, once.
    google: Option<String>,
    /// The servers the login goes to, by origin (`origin`), once the
    /// account's homes are known (`keep_to`): an address a server's answer
    /// names on any other is refused, never asked with the login.
    own: Mutex<Option<Vec<String>>>,
    /// The login, for the host's clock (`hostclock`); none for Google's token.
    login: Option<String>,
    /// The person's own try (an account tried, a sign-in): a password
    /// refused before is sent all the same, once.
    person: bool,
    /// The host that refused the login last (401), for `refused_by`.
    refused: Mutex<Option<String>>,
}

/// What a server answered.
pub(crate) struct Answer {
    pub(crate) status: u16,
    etag: Option<String>,
    location: Option<String>,
    /// Its DAV header: the classes and extensions it offers (RFC 4918 §10.1),
    /// "calendarserver-sharing" among them where calendars are shared (`calendars`).
    pub(crate) dav: Option<String>,
    pub(crate) body: String,
}

/// How long a request may wait: to connect; for each read or write, so a big
/// answer trickling in on a weak signal goes on as long as it moves, and one
/// that stops is given up soon; and for the whole of it, a bound for the worst.
pub(crate) struct Budget {
    pub(crate) connect: Duration,
    pub(crate) stall: Duration,
    pub(crate) whole: Duration,
}

const BUDGET: Budget = Budget { connect: Duration::from_secs(20), stall: Duration::from_secs(60), whole: Duration::from_secs(15 * 60) };

/// What a calendars' and contacts' client's requests are for (`http::Said`).
const SAID: Said = Said::new("calendars-contacts");

pub(crate) fn agent(said: Said, budget: &Budget) -> ureq::Agent {
    // Each read and write bounded by `stall`, as long as the answer moves:
    // on ureq's transport, which follows no semver (`stalls`).
    crate::stalls::agent(config(said, budget), budget.stall, false)
}

/// The sharing's server's one agent in this process (`remote::Server`): its
/// connections and TLS sessions kept between the requests of a pull, of the
/// sends after it and of the next pull, so that a phone's step opens one
/// connection, not one per pull, per send and per file sent (on mobile data,
/// each new one wakes the radio for a TLS handshake). Each request says its
/// own budget (its whole and its connection's time, `configure_request`; its
/// stall, `stalls::ask`); ureq keeps an idle connection fifteen seconds.
pub(crate) fn shared_agent() -> ureq::Agent {
    static SHARED: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    if let Some(agent) = SHARED.get() {
        return agent.clone();
    }
    // Made before the once's lock, which other threads may wait on: the
    // configuration reads the system's certificates (`tls::ureq_config`).
    let config = config(Said::new("sharing"), &BUDGET);
    SHARED.get_or_init(|| crate::stalls::shared_agent(config, BUDGET.stall)).clone()
}

/// The configuration of both, through the door of every HTTP request (`http`).
fn config(said: Said, budget: &Budget) -> ureq::config::Config {
    crate::http::config_builder(said, Policy::new().timeout_connect(Some(budget.connect)).timeout_global(Some(budget.whole)).http_status_as_error(false).max_redirects(0).allow_non_standard_methods(true)).build()
}

impl Client {
    pub fn new(login: &str, password: &str) -> Client {
        Client {
            agent: agent(SAID, &BUDGET),
            round: Round::begin(Log::here(), SAID.part, login),
            authorization: Mutex::new(format!("Basic {}", sioul_core::lines::base64_encode(format!("{login}:{password}").as_bytes()))),
            google: None,
            own: Mutex::new(None),
            login: Some(login.to_string()),
            person: false,
            refused: Mutex::new(None),
        }
    }

    /// A client for the person's own try (an account added or its password
    /// given, a sign-in): a password the host refused before is tried all
    /// the same, and kept as refused again if it is (`hostclock`).
    pub fn by_person(login: &str, password: &str) -> Client {
        Client { person: true, ..Client::new(login, password) }
    }

    /// The host that refused the login, if a request did (401).
    pub(crate) fn refused_by(&self) -> Option<String> {
        self.refused.lock().ok().and_then(|r| r.clone())
    }

    /// A Google account, signed in with its access token.
    pub fn google(address: &str) -> Result<Client, SyncError> {
        let token = crate::google::access_token(address, false)?;
        Ok(Client { agent: agent(SAID, &BUDGET), round: Round::begin(Log::here(), SAID.part, address), authorization: Mutex::new(format!("Bearer {token}")), google: Some(address.to_string()), own: Mutex::new(None), login: None, person: false, refused: Mutex::new(None) })
    }

    pub fn is_google(&self) -> bool {
        self.google.is_some()
    }

    /// From now on, the login goes only to the servers of the account's
    /// homes: their scheme, host and port. Every address of its address
    /// books, calendars and items comes from a server's answer, which may
    /// name any server; one on another is refused, and said
    /// (`SyncError::Elsewhere`).
    pub(crate) fn keep_to(&self, homes: &Homes) {
        let own = [&homes.calendars, &homes.contacts].into_iter().flatten().filter_map(|home| origin(home)).collect();
        *self.own.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(own);
    }

    /// From now on, the login goes to `server`'s origin only, even while the
    /// homes are found (`discover_on`): a sign-in's app password is the
    /// server's own, for it alone.
    pub(crate) fn keep_to_origin(&self, server: &str) {
        *self.own.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(origin(server).into_iter().collect());
    }

    /// Whether a request may go to `url` with the login: before the homes
    /// are known, finding them (`discover`) keeps to the account's domain.
    fn mine(&self, url: &str) -> Result<(), SyncError> {
        match &*self.own.lock().unwrap_or_else(std::sync::PoisonError::into_inner) {
            Some(own) if !origin(url).is_some_and(|o| own.contains(&o)) => Err(SyncError::Elsewhere(url.to_string())),
            _ => Ok(()),
        }
    }

    pub(crate) fn send(&self, method: &str, url: &str, headers: &[(&str, &str)], body: Option<&str>) -> Result<Answer, SyncError> {
        match (self.send_once(method, url, headers, body), &self.google) {
            // The access token ended early: a new one, once.
            (Err(SyncError::Login(_)), Some(address)) => {
                let token = crate::google::access_token(address, true)?;
                if let Ok(mut authorization) = self.authorization.lock() {
                    *authorization = format!("Bearer {token}");
                }
                self.send_once(method, url, headers, body)
            }
            (result, _) => result,
        }
    }

    fn send_once(&self, method: &str, url: &str, headers: &[(&str, &str)], body: Option<&str>) -> Result<Answer, SyncError> {
        allowed(url)?;
        self.mine(url)?;
        // The host asked to wait, or refused this password before: nothing sent (`hostclock`).
        let host = crate::hostclock::of_url(url);
        crate::hostclock::may_ask(&host, self.login.as_deref().filter(|_| !self.person)).inspect_err(|e| self.round.kept_back(&host, e.detail()))?;
        let authorization = self.authorization.lock().map(|a| a.clone()).unwrap_or_default();
        let mut request = ureq::http::Request::builder().method(method).uri(url).header("Authorization", &authorization).header("User-Agent", "Sioul");
        // The calendars you subscribed to in your Nextcloud's web page, listed and read as your
        // others, read only (its `WebcalCaching\Plugin`: asked for by this header, else each is
        // an address alone); a server that knows it not passes over it.
        if self.google.is_none() {
            request = request.header("X-NC-CalDAV-Webcal-Caching", "On");
        }
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let body = body.unwrap_or("").to_string();
        let request = request.extension(self.round.clone()).extension(SentBytes(body.len() as u64)).body(body).map_err(|e| SyncError::Server(e.to_string()))?;
        let mut response = self.agent.run(request).map_err(|e| SyncError::Network(e.to_string()))?;
        let header = |name: &str| response.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
        let (etag, location, dav, retry_after) = (header("ETag"), header("Location"), header("DAV"), header("Retry-After"));
        let status = response.status().as_u16();
        let body = response.body_mut().with_config().limit(64 * 1024 * 1024).read_to_string().unwrap_or_default();
        match status {
            401 => {
                if let Ok(mut refused) = self.refused.lock() {
                    *refused = Some(host);
                }
                return Err(SyncError::Login(format!("{method} {url}: 401")));
            }
            // Throttled or unavailable: every request to that host waits now, this round's too.
            // Its status kept, so that the item it refused is noted as refused (`sioul_core::refused`).
            429 | 503 => {
                let mut wait = crate::hostclock::asked_to_wait(&host, retry_after.as_deref());
                if let SyncError::Wait { status: asked, .. } = &mut wait {
                    *asked = status;
                }
                return Err(wait);
            }
            _ => crate::hostclock::answered(&host, self.login.as_deref()),
        }
        Ok(Answer { status, etag, location, dav, body })
    }

    /// A PROPFIND, its answer whole: a multistatus (207) read, its responses;
    /// any other answer an error with its status (review F1: a 503 read as an
    /// empty listing let a merged book be deleted with its cards). A body that
    /// does not read is an error too.
    fn propfind(&self, url: &str, depth: &str, props: &str) -> Result<Vec<Response>, SyncError> {
        let (status, responses) = self.propfind_answer(url, depth, props)?;
        if status != 207 {
            return Err(SyncError::Server(format!("PROPFIND {url}: {status}")));
        }
        Ok(responses)
    }

    /// A PROPFIND and its status, for a caller that tells "not here" (404,
    /// 403…) from a failure; the responses of a 207 only.
    fn propfind_answer(&self, url: &str, depth: &str, props: &str) -> Result<(u16, Vec<Response>), SyncError> {
        let body = format!(
            r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:" xmlns:c="{CALDAV}" xmlns:a="{CARDDAV}" xmlns:cs="{CALSERVER}" xmlns:ic="{APPLE}" xmlns:oc="{OWNCLOUD}"><d:prop>{props}</d:prop></d:propfind>"#
        );
        let answer = self.send("PROPFIND", url, &[("Depth", depth), ("Content-Type", "application/xml; charset=utf-8")], Some(&body))?;
        if answer.status != 207 {
            return Ok((answer.status, Vec::new()));
        }
        Ok((answer.status, multistatus(&answer.body)?.0))
    }
}

/// Plain HTTP only to this computer, and only in a test build.
pub(crate) fn allowed(url: &str) -> Result<(), SyncError> {
    if url.starts_with("https://") {
        return Ok(());
    }
    #[cfg(feature = "insecure-test-tls")]
    if std::env::var_os("SIOUL_TEST_INSECURE_TLS").is_some() && (url.starts_with("http://localhost") || url.starts_with("http://127.0.0.1")) {
        return Ok(());
    }
    // This crate's own tests, against their stand-in (`stand_in`).
    #[cfg(test)]
    if url.starts_with("http://127.0.0.1:") {
        return Ok(());
    }
    Err(SyncError::Tls(format!("{url}: not encrypted")))
}

/// One `response` of a multistatus: an address and what was found there.
#[derive(Debug, Default, Clone)]
pub(crate) struct Response {
    pub(crate) href: String,
    /// The status of the whole response (sync-collection says 404 for what went).
    pub(crate) status: Option<u16>,
    pub(crate) props: Vec<Prop>,
}

/// One property, found (200) or not.
#[derive(Debug, Default, Clone)]
pub(crate) struct Prop {
    ns: String,
    name: String,
    status: u16,
    text: String,
    pub(crate) hrefs: Vec<String>,
    /// Child elements, by namespace and name (resourcetype, privileges).
    children: Vec<(String, String)>,
    /// `name` attributes of `comp` children (supported-calendar-component-set).
    comps: Vec<String>,
    /// For Nextcloud's `oc:invite`: those it is shared with to write, by the
    /// last segment of their principal, `"group:<name>"` for a group.
    writers: Vec<String>,
    /// Everyone it is shared with, readers included, named the same way (shared ties A3).
    sharees: Vec<String>,
}

impl Response {
    pub(crate) fn prop(&self, ns: &str, name: &str) -> Option<&Prop> {
        self.props.iter().find(|p| p.ns == ns && p.name == name && p.status / 100 == 2)
    }

    pub(crate) fn text(&self, ns: &str, name: &str) -> Option<String> {
        self.prop(ns, name).map(|p| p.text.trim().to_string()).filter(|t| !t.is_empty())
    }

    pub(crate) fn is(&self, ns: &str, kind: &str) -> bool {
        self.prop(DAV, "resourcetype").is_some_and(|p| p.children.iter().any(|(n, k)| n == ns && k == kind))
    }
}

fn status_code(text: &str) -> Option<u16> {
    text.split_whitespace().nth(1).and_then(|c| c.parse().ok())
}

/// The responses of a 207 Multi-Status, and the sync token when one came.
pub(crate) fn multistatus(xml: &str) -> Result<(Vec<Response>, Option<String>), SyncError> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| SyncError::Server(format!("XML: {e}")))?;
    let mut responses = Vec::new();
    let mut token = None;
    for node in doc.root_element().children().filter(roxmltree::Node::is_element) {
        if node.has_tag_name((DAV, "sync-token")) {
            token = node.text().map(|t| t.trim().to_string());
            continue;
        }
        if !node.has_tag_name((DAV, "response")) {
            continue;
        }
        let mut response = Response::default();
        for part in node.children().filter(roxmltree::Node::is_element) {
            if part.has_tag_name((DAV, "href")) {
                response.href = part.text().unwrap_or("").trim().to_string();
            } else if part.has_tag_name((DAV, "status")) {
                response.status = status_code(part.text().unwrap_or(""));
            } else if part.has_tag_name((DAV, "propstat")) {
                let status = part.children().find(|c| c.has_tag_name((DAV, "status"))).and_then(|s| status_code(s.text().unwrap_or(""))).unwrap_or(200);
                for prop in part.children().filter(|c| c.has_tag_name((DAV, "prop"))).flat_map(|p| p.children().filter(roxmltree::Node::is_element)) {
                    let tag = prop.tag_name();
                    let elements: Vec<roxmltree::Node> = prop.descendants().filter(|d| d.is_element() && *d != prop).collect();
                    response.props.push(Prop {
                        ns: tag.namespace().unwrap_or("").to_string(),
                        name: tag.name().to_string(),
                        status,
                        text: prop.children().filter(|c| c.is_text()).filter_map(|c| c.text()).collect::<String>(),
                        hrefs: elements.iter().filter(|d| d.has_tag_name((DAV, "href"))).filter_map(|d| d.text()).map(|t| t.trim().to_string()).collect(),
                        children: elements.iter().map(|d| (d.tag_name().namespace().unwrap_or("").to_string(), d.tag_name().name().to_string())).collect(),
                        comps: elements.iter().filter(|d| d.tag_name().name() == "comp").filter_map(|d| d.attribute("name")).map(str::to_string).collect(),
                        writers: elements
                            .iter()
                            .filter(|d| d.has_tag_name((OWNCLOUD, "user")) && d.descendants().any(|a| a.has_tag_name((OWNCLOUD, "read-write"))))
                            .filter_map(|u| u.children().find(|c| c.has_tag_name((DAV, "href"))).and_then(|h| h.text()))
                            .map(sharee_name)
                            .collect(),
                        sharees: elements.iter().filter(|d| d.has_tag_name((OWNCLOUD, "user"))).filter_map(|u| u.children().find(|c| c.has_tag_name((DAV, "href"))).and_then(|h| h.text())).map(sharee_name).collect(),
                    });
                }
            }
        }
        responses.push(response);
    }
    Ok((responses, token))
}

/// A sharee by the last segment of its principal, `"group:<name>"` for a group.
fn sharee_name(href: &str) -> String {
    let href = href.trim().trim_end_matches('/');
    let name = href.rsplit('/').next().unwrap_or(href).to_string();
    if href.contains("/groups/") { format!("group:{name}") } else { name }
}

/// An address's origin, what a login is kept to: its scheme, host and port,
/// in lowercase, the port written even when it is the scheme's own
/// (`https://dav.example.org:443`). None without a scheme or a host.
pub fn origin(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    // What stands before an "@" is a login, not the host.
    let at = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    let (host, port) = match at.rsplit_once(':') {
        // "[2001:db8::1]" holds colons of its own.
        Some((host, port)) if !port.contains(']') => (host, port.parse::<u16>().ok()?),
        _ => (at, if scheme == "https" { 443 } else if scheme == "http" { 80 } else { return None }),
    };
    (!host.is_empty()).then(|| format!("{scheme}://{}:{port}", host.to_ascii_lowercase()))
}

/// `href` made absolute against `base` ("https://host/a/b/" + "/c/" → "https://host/c/").
/// An absolute `href` is kept as it is, whatever its server: the login goes
/// only to the account's own (`Client::keep_to`).
pub fn absolute(base: &str, href: &str) -> String {
    if href.starts_with("http://") || href.starts_with("https://") {
        return href.to_string();
    }
    let origin_end = base.find("://").map_or(0, |i| i + 3);
    let origin = match base[origin_end..].find('/') {
        Some(slash) => &base[..origin_end + slash],
        None => base,
    };
    if href.starts_with('/') {
        return format!("{origin}{href}");
    }
    let directory = base.rsplit_once('/').map_or(base, |(d, _)| d);
    format!("{directory}/{href}")
}

/// The path of an address, percent-decoded: what to compare hrefs by, however a server writes them.
pub(crate) fn path_key(url: &str) -> String {
    let path = url.find("://").and_then(|i| url[i + 3..].find('/').map(|j| &url[i + 3 + j..])).unwrap_or(url);
    let mut out = Vec::with_capacity(path.len());
    let bytes = path.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(byte) = path.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    let decoded = String::from_utf8_lossy(&out).to_string();
    decoded.trim_end_matches('/').to_string()
}

/// Where to look for the server of `domain`: the address given, the
/// well-known places, then the providers that put it elsewhere.
fn candidates(kind: Kind, given: Option<&str>, address: &str, mail_host: Option<&str>) -> Vec<String> {
    let mut out: Vec<String> = given.map(|g| vec![g.trim().to_string()]).unwrap_or_default();
    let domain = address.rsplit_once('@').map(|(_, d)| d.to_ascii_lowercase()).unwrap_or_default();
    let service = match kind {
        Kind::Calendars => "caldav",
        Kind::Contacts => "carddav",
    };
    if !domain.is_empty() {
        out.push(format!("https://{domain}/.well-known/{service}"));
        out.push(format!("https://{service}.{domain}/.well-known/{service}"));
    }
    let known: &[(&str, &str, &str)] = &[
        ("murena.io", "https://murena.io/remote.php/dav/", "https://murena.io/remote.php/dav/"),
        ("e.email", "https://murena.io/remote.php/dav/", "https://murena.io/remote.php/dav/"),
        ("fastmail.com", "https://caldav.fastmail.com/dav/", "https://carddav.fastmail.com/dav/"),
        ("icloud.com", "https://caldav.icloud.com/", "https://contacts.icloud.com/"),
        ("me.com", "https://caldav.icloud.com/", "https://contacts.icloud.com/"),
        ("posteo.de", "https://posteo.de:8443/", "https://posteo.de:8843/"),
        ("mailbox.org", "https://dav.mailbox.org/", "https://dav.mailbox.org/"),
    ];
    if let Some((_, calendars, contacts)) = known.iter().find(|(d, _, _)| *d == domain) {
        out.push(match kind {
            Kind::Calendars => calendars.to_string(),
            Kind::Contacts => contacts.to_string(),
        });
    }
    // cPanel hosts serve both on port 2080 of the mail server.
    if let Some(host) = mail_host {
        out.push(format!("https://{host}:2080/.well-known/{service}"));
        out.push(format!("https://{host}/.well-known/{service}"));
    }
    out.dedup();
    out
}

/// Where the account's contacts or calendars live, as found.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Homes {
    #[serde(default)]
    pub calendars: Option<String>,
    #[serde(default)]
    pub contacts: Option<String>,
}

fn homes_path(account: &str) -> PathBuf {
    state_dir().join("dav").join(account).join("homes.toml")
}

impl Homes {
    pub fn load(account: &str) -> Homes {
        crate::files::read_to_string(homes_path(account)).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, account: &str) -> Result<(), SyncError> {
        let path = homes_path(account);
        let fail = |e: std::io::Error| SyncError::Disk(format!("{}: {e}", path.display()));
        if let Some(parent) = path.parent() {
            crate::files::create_dir_all(parent).map_err(fail)?;
        }
        crate::files::write(&path, toml::to_string(self).map_err(|e| SyncError::Disk(e.to_string()))?).map_err(fail)
    }

    pub fn is_empty(&self) -> bool {
        self.calendars.is_none() && self.contacts.is_none()
    }
}

/// Finds an account's calendar home and address book home: where the
/// calendars and address books are. `given` is a server address you typed, if any.
pub fn discover(client: &Client, address: &str, given: Option<&str>, mail_host: Option<&str>) -> Result<Homes, SyncError> {
    if client.is_google() {
        // Google's calendars from the address's principal, its contacts from its well-known address.
        let homes = Homes { calendars: home(client, Kind::Calendars, &crate::google::caldav_start(address))?, contacts: home(client, Kind::Contacts, crate::google::CARDDAV_START)? };
        return if homes.is_empty() { Err(SyncError::NotFound("google.com".into())) } else { Ok(homes) };
    }
    let records = |kind: Kind| {
        let service = match kind {
            Kind::Calendars => "caldav",
            Kind::Contacts => "carddav",
        };
        crate::discover::dav_start(service, &address.rsplit_once('@')?.1.to_ascii_lowercase())
    };
    homes_from(client, address, mail_host, &|kind| candidates(kind, given, address, mail_host), &records)
}

/// `discover`, the addresses tried in order (`starts`), then, where none
/// answered, the one the domain's own records give (`records`). Nothing signs
/// a domain's records: a login goes there only within the address's own
/// domain or its mail server's; elsewhere, the address is said, and nothing is sent.
fn homes_from(client: &Client, address: &str, mail_host: Option<&str>, starts: &dyn Fn(Kind) -> Vec<String>, records: &dyn Fn(Kind) -> Option<String>) -> Result<Homes, SyncError> {
    let mut homes = Homes::default();
    let mut last_error = None;
    let own: Vec<String> = address.rsplit_once('@').map(|(_, d)| d).into_iter().chain(mail_host).map(|host| domain(&format!("https://{host}/"))).filter(|d| !d.is_empty()).collect();
    for kind in [Kind::Calendars, Kind::Contacts] {
        let recorded = || {
            let start = records(kind)?;
            Some(if own.contains(&domain(&start)) { Ok(start) } else { Err(SyncError::Elsewhere(start)) })
        };
        for start in starts(kind).into_iter().map(Ok).chain(std::iter::once_with(recorded).flatten()) {
            let start = match start {
                Ok(start) => start,
                Err(e) => {
                    last_error = Some(e);
                    continue;
                }
            };
            match home(client, kind, &start) {
                Ok(Some(found)) => {
                    match kind {
                        Kind::Calendars => homes.calendars = Some(found),
                        Kind::Contacts => homes.contacts = Some(found),
                    }
                    break;
                }
                Ok(None) => {}
                // A refused password is said at once: retrying elsewhere could lock the account.
                Err(e @ SyncError::Login(_)) => return Err(e),
                Err(e) => last_error = Some(e),
            }
        }
    }
    if homes.is_empty() {
        let domain = address.rsplit_once('@').map_or(address, |(_, d)| d).to_string();
        return Err(last_error.unwrap_or(SyncError::NotFound(domain)));
    }
    Ok(homes)
}

/// Finds the homes on one Nextcloud only, `server` as its sign-in named it
/// (`https://murena.io`, `https://cloud.example.org/nextcloud`): its own
/// `remote.php/dav/`, then its well-known addresses, every request (and every
/// redirect) on that server's origin alone, whatever its answers name
/// (`Client::keep_to_origin`): an app password from its sign-in
/// (`loginflow`) never goes anywhere else, the domain of your login neither.
pub(crate) fn discover_on(client: &Client, server: &str) -> Result<Homes, SyncError> {
    let server = server.trim_end_matches('/');
    let Some(origin) = origin(server) else { return Err(SyncError::NotFound(server.to_string())) };
    client.keep_to_origin(server);
    let root = server.split_once("://").and_then(|(scheme, rest)| rest.split('/').next().map(|host| format!("{scheme}://{host}"))).unwrap_or_else(|| server.to_string());
    let mut homes = Homes::default();
    let mut last_error = None;
    for kind in [Kind::Calendars, Kind::Contacts] {
        let service = match kind {
            Kind::Calendars => "caldav",
            Kind::Contacts => "carddav",
        };
        for start in [format!("{server}/remote.php/dav/"), format!("{root}/.well-known/{service}")] {
            match home(client, kind, &start) {
                Ok(Some(found)) if self::origin(&found).as_deref() == Some(origin.as_str()) => {
                    match kind {
                        Kind::Calendars => homes.calendars = Some(found),
                        Kind::Contacts => homes.contacts = Some(found),
                    }
                    break;
                }
                Ok(_) => {}
                Err(e @ SyncError::Login(_)) => return Err(e),
                Err(e) => last_error = Some(e),
            }
        }
    }
    if homes.is_empty() {
        return Err(last_error.unwrap_or_else(|| SyncError::NotFound(crate::remote::host_of(server))));
    }
    Ok(homes)
}

/// The domain an address belongs to ("caldav.example.org" → "example.org").
fn domain(url: &str) -> String {
    sioul_core::sites::domain_of(&sioul_core::sites::host_of(url))
}

/// From a starting address: follows redirects, finds the principal, then its home for `kind`.
fn home(client: &Client, kind: Kind, start: &str) -> Result<Option<String>, SyncError> {
    let mut url = start.to_string();
    // Redirects are followed by hand: the well-known addresses answer with one (RFC 6764 §5).
    // Each request carries the password, and the addresses tried are guesses
    // from your domain: a redirect to another domain (a parked domain's
    // advertiser, a web host's) is not followed, so it never goes there; the
    // server's own address can be given instead. Google's are its own, fixed.
    for _ in 0..5 {
        let answer = client.send("PROPFIND", &url, &[("Depth", "0"), ("Content-Type", "application/xml; charset=utf-8")], Some(PRINCIPAL))?;
        match answer.status {
            301 | 302 | 303 | 307 | 308 => match answer.location.map(|location| absolute(&url, &location)) {
                Some(next) if client.is_google() || domain(&next) == domain(start) => url = next,
                _ => return Ok(None),
            },
            207 => {
                let (responses, _) = multistatus(&answer.body)?;
                // A principal that does not name itself is the one asked.
                let principal = responses
                    .iter()
                    .find_map(|r| r.prop(DAV, "current-user-principal").and_then(|p| p.hrefs.first().cloned()))
                    .map_or_else(|| url.clone(), |href| absolute(&url, &href));
                // The principal and the home are asked with the login too: on
                // the domain started from only, as redirects (iCloud's homes
                // are on another of its hosts).
                let ours = |next: &str| if client.is_google() || domain(next) == domain(start) { Ok(()) } else { Err(SyncError::Elsewhere(next.to_string())) };
                ours(&principal)?;
                let (ns, name) = match kind {
                    Kind::Calendars => (CALDAV, "calendar-home-set"),
                    Kind::Contacts => (CARDDAV, "addressbook-home-set"),
                };
                let prop = match kind {
                    Kind::Calendars => "<c:calendar-home-set/>",
                    Kind::Contacts => "<a:addressbook-home-set/>",
                };
                // No home there (404, 403, 405, 501): none; a passing failure (5xx, 429): an error, never "none".
                let (status, responses) = client.propfind_answer(&principal, "0", prop)?;
                if status != 207 && !matches!(status, 403 | 404 | 405 | 501) {
                    return Err(SyncError::Server(format!("PROPFIND {principal}: {status}")));
                }
                let home = responses.iter().find_map(|r| r.prop(ns, name).and_then(|p| p.hrefs.first().cloned())).map(|href| absolute(&principal, &href));
                if let Some(home) = &home {
                    ours(home)?;
                }
                return Ok(home);
            }
            // A passing failure (throttled, the server down): an error, asked again, never "no home" (review V9).
            429 | 500..=599 => return Err(SyncError::Server(format!("PROPFIND {url}: {}", answer.status))),
            _ => return Ok(None),
        }
    }
    Ok(None)
}

const PRINCIPAL: &str = r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:prop><d:current-user-principal/></d:prop></d:propfind>"#;

/// An address book or calendar the server lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub kind: Kind,
    pub url: String,
    pub id: String,
    pub name: String,
    pub color: Option<String>,
    pub read_only: bool,
    pub ctag: Option<String>,
    pub sync_token: Option<String>,
    /// For calendars: what it holds ("VEVENT", "VTODO"); empty when the server does not say.
    pub components: Vec<String>,
    /// For calendars: it takes none of your time as a whole (RFC 6638 §9.1,
    /// `schedule-calendar-transp` transparent); opaque when the server says nothing.
    pub transparent: bool,
    /// For calendars: the server keeps that mark for it (it answered
    /// `schedule-calendar-transp`, opaque or transparent: Nextcloud, Murena),
    /// so that Sioul's switch "Counts as busy time" reads and writes it there.
    pub transp_known: bool,
    /// Whose it is, as the server says (`owned_by_you`); none when it does not.
    pub owned: Option<bool>,
    /// Those it is shared with to write (Nextcloud's `oc:invite`); none when
    /// it says nothing.
    pub writers: Vec<String>,
    /// Whether the server said with whom it is shared (an `oc:invite` answered).
    pub writers_known: bool,
    /// Everyone it is shared with, readers included (`oc:invite`; shared ties A3).
    pub shared_with: Vec<String>,
    /// For calendars: anyone with its link reads it (`cs:publish-url`).
    pub published: bool,
    /// Its owner's name as the server shows it (Nextcloud's
    /// `nc:owner-displayname`); "" when it gives none.
    pub owner_name: String,
    /// For calendars: the server gives you its busy times alone
    /// (`CALDAV:read-free-busy` without `DAV:read`, RFC 4791 §6.1.1).
    pub busy_only: bool,
}

/// Whether the server says a collection is yours: its owner (Nextcloud's
/// `oc:owner-principal`, which its `DAV:owner` also gives for a calendar
/// shared with you, `Calendar::getOwner`, apps/dav, read 4 November 2026;
/// else `DAV:owner`, RFC 3744 §5.1) compared with your principal
/// (`current-user-principal`, RFC 5397, on this response or another of the
/// listing); else CalendarServer's resource types, `shared-owner` yours and
/// `shared` someone else's (caldav-sharing). None when it says nothing.
fn owned_by_you(response: &Response, me: Option<&str>) -> Option<bool> {
    let owner = response.text(OWNCLOUD, "owner-principal").or_else(|| response.prop(DAV, "owner").and_then(|p| p.hrefs.first().cloned()));
    let mine = response.prop(DAV, "current-user-principal").and_then(|p| p.hrefs.first().cloned()).or_else(|| me.map(str::to_string));
    match (owner, mine) {
        (Some(owner), Some(mine)) => Some(same_principal(&owner, &mine)),
        _ if response.is(CALSERVER, "shared") => Some(false),
        _ if response.is(CALSERVER, "shared-owner") => Some(true),
        _ => None,
    }
}

/// Whether a collection's privileges give its busy times and nothing else:
/// `CALDAV:read-free-busy`, which a server may grant without `DAV:read`
/// (RFC 4791 §6.1.1), and neither `read` nor what holds it.
fn busy_times_alone(privileges: Option<&Prop>) -> bool {
    privileges.is_some_and(|p| {
        let has = |ns: &str, names: &[&str]| p.children.iter().any(|(n, k)| n == ns && names.contains(&k.as_str()));
        has(CALDAV, &["read-free-busy"]) && !has(DAV, &["read", "all", "write", "write-content", "bind"])
    })
}

/// Two principals the same, whether written as an address, a path, or
/// Nextcloud's `principals/users/<name>` without its base.
fn same_principal(a: &str, b: &str) -> bool {
    let path = |text: &str| {
        let text = text.trim();
        let rest = text.split_once("://").map_or(text, |(_, rest)| rest.find('/').map_or("", |at| &rest[at..]));
        percent_decoded(rest.trim_matches('/'))
    };
    let (a, b) = (path(a), path(b));
    !a.is_empty() && !b.is_empty() && (a == b || a.ends_with(&format!("/{b}")) || b.ends_with(&format!("/{a}")))
}

fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 3 <= bytes.len()
            && let Ok(byte) = u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or(""), 16)
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_lowercase()
}

/// The collections in a home.
pub fn collections(client: &Client, kind: Kind, home: &str) -> Result<Vec<Listed>, SyncError> {
    let props = "<d:resourcetype/><d:displayname/><cs:getctag/><d:sync-token/><d:current-user-privilege-set/><ic:calendar-color/><c:supported-calendar-component-set/><c:schedule-calendar-transp/><d:owner/><d:current-user-principal/><oc:owner-principal/>";
    // Its owner's name, for one shared with you (Nextcloud's `CalDavBackend::addOwnerPrincipalToCalendar`).
    let props = format!(r#"{props}<nc:owner-displayname xmlns:nc="{NEXTCLOUD}"/>"#);
    // An address book's writers (`oc:invite`): whether its groups count for who may reach you.
    // A calendar's or a task list's too (shared ties A3): with whom it is shared, readers included,
    // decides in which end a tie is written. A server that knows no `oc:invite` answers it 404, read as nothing.
    let props = format!("{props}<oc:invite/><cs:publish-url/>");
    let responses = client.propfind(home, "1", &props)?;
    let (ns, wanted) = match kind {
        Kind::Calendars => (CALDAV, "calendar"),
        Kind::Contacts => (CARDDAV, "addressbook"),
    };
    let mut found: Vec<Listed> = Vec::new();
    // Your principal, as any response of the listing gives it (the home's own, first).
    let me = responses.iter().find_map(|r| r.prop(DAV, "current-user-principal").and_then(|p| p.hrefs.first().cloned()));
    for response in responses.iter().filter(|r| r.is(ns, wanted)) {
        let url = absolute(home, &response.href);
        let privileges = response.prop(DAV, "current-user-privilege-set");
        let writable = privileges.is_none_or(|p| p.children.iter().any(|(n, k)| n == DAV && matches!(k.as_str(), "write" | "write-content" | "all" | "bind")));
        // Google's calendars all end in "/events": named by the calendar's own id before it,
        // so that one made or listed first never renames another (part 5).
        let mut id = match response.href.trim_end_matches('/').rsplit_once('/') {
            Some((before, "events")) if client.is_google() => vdir::folder_id(before),
            _ => vdir::folder_id(&response.href),
        };
        // Two collections may end alike on different paths.
        while found.iter().any(|l| l.id == id) {
            id.push('_');
        }
        found.push(Listed {
            kind,
            name: response.text(DAV, "displayname").unwrap_or_else(|| id.clone()),
            color: response.text(APPLE, "calendar-color").map(|c| c.chars().take(7).collect()),
            read_only: !writable,
            owner_name: response.text(NEXTCLOUD, "owner-displayname").unwrap_or_default(),
            busy_only: kind == Kind::Calendars && busy_times_alone(privileges),
            ctag: response.text(CALSERVER, "getctag"),
            sync_token: response.text(DAV, "sync-token"),
            components: response.prop(CALDAV, "supported-calendar-component-set").map(|p| p.comps.clone()).unwrap_or_default(),
            transparent: calendar_mark(&response) == Some(true),
            transp_known: calendar_mark(&response).is_some(),
            owned: owned_by_you(response, me.as_deref()),
            writers: response.prop(OWNCLOUD, "invite").map(|p| p.writers.clone()).unwrap_or_default(),
            writers_known: response.prop(OWNCLOUD, "invite").is_some(),
            shared_with: response.prop(OWNCLOUD, "invite").map(|p| p.sharees.clone()).unwrap_or_default(),
            published: response.prop(CALSERVER, "publish-url").is_some_and(|p| !p.hrefs.is_empty() || !p.text.trim().is_empty()),
            url,
            id,
        });
    }
    Ok(found)
}

/// A calendar's mark as a whole (RFC 6638 §9.1, `schedule-calendar-transp`):
/// transparent (true) or opaque (false) when its server keeps one; none when
/// it answers nothing for it (a server without scheduling, Google's).
fn calendar_mark(response: &Response) -> Option<bool> {
    let prop = response.prop(CALDAV, "schedule-calendar-transp")?;
    prop.children.iter().filter(|(n, _)| n == CALDAV).find_map(|(_, k)| match k.as_str() {
        "transparent" => Some(true),
        "opaque" => Some(false),
        _ => None,
    })
}

/// What a sync of one account did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Items sent to the server: changed, new or deleted here.
    pub sent: usize,
    /// Items brought from the server.
    pub received: usize,
    pub removed: usize,
    /// Changed on both sides: the server's kept, yours set aside.
    pub conflicts: Vec<PathBuf>,
    /// Deleted here, changed on the server before the deletion reached it
    /// (its DELETE refused, 412): each one's kind ("event", "task",
    /// "contact") and title ("" when it has none: said by its kind), back
    /// here, said once (third review of the organizer's door, R8; review of
    /// round 4, R4-B). A meeting you organize is said among `meetings` instead.
    pub undeleted: Vec<(String, String)>,
    /// Moved to another calendar here, its old copy changed on its server
    /// before its deletion reached it: each one's kind and title. The move
    /// holds, and what changed there is kept among the earlier versions, said
    /// once (review of round 4, R4-F).
    pub moved_changed: Vec<(String, String)>,
    /// Contacts moved to another book here whose old copy someone changed on
    /// its server before the move reached it: kept in both books, never one
    /// taken off the server (review F16); each one's kind and name, said once.
    pub kept_both: Vec<(String, String)>,
    /// Moved to another calendar here, its old copy a meeting with others on
    /// its server by then, and its new copy one too: neither can go without
    /// telling its guests, so both stay, each its calendar's, and the person
    /// chooses: each one's kind and title, said once (review of f85f504, M7).
    pub moved_both: Vec<(String, String)>,
    /// A task made an appointment here, or the reverse, while it changed on
    /// its server first (shared ties A1; review 25 R25-3): its server's
    /// version came back, of the type it has there, and yours is kept among
    /// the earlier versions. Each one's kind on the server ("task", "event")
    /// and title, said once: a conversion never comes undone without a word.
    pub type_back: Vec<(String, String)>,
    /// Collections synced whole this time (calendars and address books).
    pub collections: usize,
    /// Collections the server listed, each made here at once, empty until pulled.
    pub listed: usize,
    /// Of them, the calendars: listed, and synced whole (the phone's log).
    pub calendars_listed: usize,
    pub calendars_synced: usize,
    /// Of the calendars listed, those read only, and those that keep no event
    /// (tasks only): neither is offered for a new event (the phone's log).
    pub calendars_read_only: usize,
    pub calendars_without_events: usize,
    /// Collections made here this time, gone because the server no longer
    /// lists them, or whose name or colour changed: the pages read them
    /// again, even with no item come or gone yet (lists made or removed on the
    /// server or in another app show while Sioul runs).
    pub registered: usize,
    /// What went wrong with some of them (a collection refused, cut, timed
    /// out), the first first: the others synced all the same. An error of the
    /// whole account (its homes refused) is the sync's own `Err`.
    pub problems: Vec<SyncError>,
    /// The calendars and address books whose own sync did not go through
    /// this time, each with its kind, its folder id and its first problem
    /// (also among `problems`): what each one's row says, rather than the
    /// whole account said as failed when one of its calendars did not go
    /// through (a real account, 10 December 2026: one task of one list
    /// refused, every agenda of the account read "did not go through").
    pub failed: Vec<(Kind, String, SyncError)>,
    /// Invitations answered on another device first, and otherwise: each
    /// one's title, and the answer the server holds and this device now keeps
    /// ("ACCEPTED", "TENTATIVE", "DECLINED"), yours replaced by it (`adopt`).
    pub answered: Vec<(String, String)>,
    /// Tasks and events rewritten once in the form a phone's account manager
    /// can send back (`sioul_core::interop`, at a collection's first sync with
    /// this Sioul), and the titles of the events moved out of a list of tasks
    /// only into the calendar for new events: said once.
    pub rewritten: usize,
    pub moved_out: Vec<String>,
    /// The items the pulls brought, by their file here: those the rewrite
    /// after the pull looks at once the calendar's form is said done
    /// (`upgrade`), never one sent here in its own form a moment before.
    pub brought: BTreeSet<PathBuf>,
    /// The items a server answered with a passing error (`refused_for_good`
    /// false: 5xx, 429, 507…): tried again at the next sync, and a calendar's
    /// form not said done meanwhile (the A6 check, L1).
    pub passing: usize,
    /// The meetings you organize whose version here was set aside for the
    /// server's, changed there meanwhile (`set_aside_meeting`): what became
    /// of their guests' messages, each said once (review of 1e8551e, F10;
    /// its second review, N3, N8).
    pub meetings: Vec<MeetingSetAside>,
}

/// A meeting you organize whose change here was set aside for its server's
/// version (`set_aside_meeting`), as the window says it once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MeetingSetAside {
    /// Its title.
    pub summary: String,
    /// How many of its unsent messages were taken out of your Drafts: they said your change.
    pub withdrawn: usize,
    /// Those an invitation of the server's version was drafted for, as a sentence names them.
    pub invited: Vec<String>,
    /// Its guests its server tells, as a sentence names them: it never had your change.
    pub served: Vec<String>,
    /// Your change was its deletion, which its server refused: the meeting is back.
    pub deleted: bool,
    /// Its deletion refused, the guests its cancellation had reached already,
    /// as a sentence names them: an invitation of it was drafted for them.
    pub reinvited: Vec<String>,
}

/// Whether a server's answer refuses an item for what it is (its content or
/// its place: 400, 403, 409, 415, 422), said and not tried again until it
/// changes; any other (5xx, 429, 507, a status of no such meaning) passes,
/// and the item is tried again at the next sync (the A6 check, L1: a passing
/// error was taken for a refusal, and the rewrite said done over it).
fn refused_for_good(status: u16) -> bool {
    matches!(status, 400 | 403 | 409 | 415 | 422)
}

/// An account's client: Google's access token, or its login and the password in the keyring.
pub fn client_for(account: &Account) -> Result<Client, SyncError> {
    let login = account.login().ok_or(SyncError::NoServer)?;
    if account.auth.as_deref() == Some("google") {
        return Client::google(account.address.as_deref().unwrap_or(login));
    }
    Ok(Client::new(login, &crate::secret::password(account)?))
}

/// Syncs every calendar and address book of a contacts-and-calendars account
/// (the calendars whole first: they never wait for contacts). Every collection the
/// server lists is made here at once, its folder, name, colour and state,
/// before any is pulled, so that each is listed, can be written to and is
/// reached even before its first pull ends (the phone's calendars of 21
/// October 2026). Then they are pulled in turns, a slice of time each
/// (`SLICE`), until all are whole: no big first calendar keeps the others
/// waiting. An error in one collection, a lasting one too (a calendar shared
/// with you refusing your login), ends that one alone, said in the report;
/// only the homes refused end the account (`Err`).
pub fn sync(account: &Account) -> Result<Report, SyncError> {
    let client = client_for(account)?;
    let synced = sync_with(&client, account);
    // The merges' bases past their days: once per sync, here, never at each write (review 26 R26-5).
    vdir::sweep_bases();
    // The homes refused the password: never sent again by itself (`hostclock`). A
    // calendar shared with you refusing it alone ends that calendar, nothing more.
    if let (Err(e @ SyncError::Login(_)), Some(host), Some(login)) = (&synced, client.refused_by(), client.login.as_deref()) {
        crate::hostclock::refused(&host, login, e.detail());
    }
    synced
}

/// The time one collection is pulled in a turn before the others have theirs.
const SLICE: Duration = if cfg!(test) { Duration::from_millis(150) } else { Duration::from_secs(20) };

fn sync_with(client: &Client, account: &Account) -> Result<Report, SyncError> {
    let login = account.login().ok_or(SyncError::NoServer)?;
    // One sync of an account at a time, across processes too (the window's
    // watcher, `sioul task add`): both would send the same new item, and the
    // last to keep its state would forget what the other did.
    let _lock = crate::fetch::lock(&state_dir().join("dav").join(format!("{}.lock", account.id)))?;
    let mut homes = Homes::load(&account.id);
    if homes.is_empty() {
        homes = discover(client, account.address.as_deref().unwrap_or(login), account.url.as_deref(), None)?;
        homes.save(&account.id)?;
    }
    client.keep_to(&homes);
    // An item's move to another calendar cut short (a crash): finished before anything is sent.
    vdir::finish_moves();
    let mut report = Report::default();
    // A home refused for good (its login, its certificate): the account's error, said at the end.
    let mut account_error: Option<SyncError> = None;
    // Calendars whole first, then contacts: an address book, however big or broken, never holds a calendar back.
    for (kind, home) in [(Kind::Calendars, &homes.calendars), (Kind::Contacts, &homes.contacts)] {
        let Some(home) = home else { continue };
        // Google's CalDAV makes, renames and deletes no calendar: its Calendar API does (part 5),
        // its address books stay as they are.
        if !client.is_google() {
            if let Err(e) = send_changes(client, &account.id, kind) {
                report.problems.push(e);
            }
            if let Err(e) = create_pending(client, &account.id, kind, home) {
                report.problems.push(e);
            }
            // Cards moved here between two of its address books, events and tasks between two of
            // its calendars: moved there by its own MOVE where it has one.
            match move_on_server(client, &account.id, kind) {
                Ok(moved) => report.sent += moved,
                Err(e) => report.problems.push(e),
            }
            // A calendar emptied by those moves before it goes: deleted now that they are done.
            if kind == Kind::Calendars
                && vdir::every_collection(kind).iter().any(|c| c.account == account.id && State::load(&c.state_path()).removed)
                && let Err(e) = send_changes(client, &account.id, kind)
            {
                report.problems.push(e);
            }
        } else if kind == Kind::Calendars
            && google_changes_due(&account.id)
            && let Err(e) = crate::calendars::GoogleApi::new(account.address.as_deref().unwrap_or(login)).and_then(|api| google_changes(client, &api, &account.id))
        {
            report.problems.push(e);
        }
        let mut listed = match collections(client, kind, home) {
            Ok(listed) => listed,
            Err(e) if e.is_lasting() => {
                account_error.get_or_insert(e);
                continue;
            }
            Err(e) => {
                report.problems.push(e);
                continue;
            }
        };
        // Google's calendars hold events only, whether or not they say it.
        if client.is_google() {
            listed.iter_mut().filter(|l| l.kind == Kind::Calendars && l.components.is_empty()).for_each(|l| l.components = vec!["VEVENT".into()]);
        }
        keep_ids(&account.id, kind, &mut listed);
        // Gone from the server (removed there, or in another app): gone here, and the pages read again.
        report.registered += forget_gone(&account.id, kind, &listed);
        match make_listed(&account.id, &listed) {
            Ok(made) => report.registered += made,
            Err(e) => report.problems.push(e),
        }
        // Google's CalDAV says no owner: its calendar list does (`accessRole`), asked
        // while one of its calendars is of an owner not known yet; refused (its
        // Calendar API off), they stay unknown, hidden here only when left.
        if client.is_google() && kind == Kind::Calendars && listed.iter().any(|l| State::load(&vdir::state_path(&account.id, l.kind, &l.id)).owned.is_none()) {
            let _ = crate::calendars::GoogleApi::new(account.address.as_deref().unwrap_or(login)).and_then(|api| google_owners(&api, &account.id, &listed));
        }
        report.listed += listed.len();
        let synced_before = report.collections;
        // In turns, a slice of time each, until each is whole or failed; one removed or left
        // here, and not gone there yet, is not pulled; nor one that gives its busy times alone,
        // whose events its server refuses to list (RFC 4791 §6.1.1).
        let mut pending: Vec<&Listed> = listed.iter().filter(|l| !l.busy_only && !State::load(&vdir::state_path(&account.id, l.kind, &l.id)).removed).collect();
        let mut first = true;
        // The books whose sync went through: only their favourites are looked at (H4).
        let mut whole: Vec<String> = Vec::new();
        while !pending.is_empty() {
            let mut again = Vec::new();
            for collection in pending {
                match sync_part(client, &account.id, collection, &mut report, first, Some(Instant::now() + SLICE)) {
                    Ok(true) => {
                        report.collections += 1;
                        whole.push(collection.id.clone());
                    }
                    Ok(false) => again.push(collection),
                    Err(e) => {
                        report.failed.push((collection.kind, collection.id.clone(), e.clone()));
                        report.problems.push(e);
                    }
                }
            }
            pending = again;
            first = false;
        }
        // Starred people both ways, off: each book's memory forgotten, so that turned on again the first look
        // takes nobody off (H3).
        if kind == Kind::Contacts && !drafts_config().dnd.stars {
            for collection in &listed {
                sioul_core::stars::Memory::forget(&sioul_core::stars::folder().join(&account.id).join(format!("{}.json", collection.id)));
            }
        }
        // Starred people both ways, on the address books of yours whose server keeps a favourite per card.
        if kind == Kind::Contacts && drafts_config().dnd.stars {
            // Never after a sync that failed: a card gone there may still be here, read as unmarked (H4).
            for collection in listed.iter().filter(|l| whole.contains(&l.id)) {
                if let Err(e) = keep_stars(client, &account.id, collection, jiff::Timestamp::now().as_second()) {
                    eprintln!("sioul: stars: an address book: {e}");
                }
            }
        }
        if kind == Kind::Calendars {
            // Whether its server sends your meetings' invitations itself (RFC 6638), once a day: who tells
            // the guests of a meeting made elsewhere, never both a server's and a draft (`scheduling`).
            crate::scheduling::keep_fresh(client, &account.id, home);
            report.calendars_listed = listed.len();
            report.calendars_synced = report.collections - synced_before;
            report.calendars_read_only = listed.iter().filter(|l| l.read_only).count();
            report.calendars_without_events = listed.iter().filter(|l| !l.components.is_empty() && !l.components.iter().any(|c| c.eq_ignore_ascii_case("VEVENT"))).count();
        }
    }
    // Google's task lists, over Google Tasks.
    if client.is_google() {
        match crate::google_tasks::sync(account) {
            Ok(tasks) => {
                report.sent += tasks.sent;
                report.received += tasks.received;
                report.removed += tasks.removed;
                report.collections += tasks.collections;
                report.listed += tasks.collections;
            }
            Err(e) if e.is_lasting() && report.listed == 0 => {
                account_error.get_or_insert(e);
            }
            Err(e) => report.problems.push(e),
        }
    }
    account_error.map_or(Ok(report), Err)
}

// ---------------------------------------------------------------- favourites: starred people

/// A book's stars are looked at again at least this often (seconds), the
/// list unchanged: a favourite set in another app may move no card's tag.
const STARS_EVERY: i64 = 15 * 60;

/// A book not known to keep favourites is asked once a day at most, not at
/// every sync (review of `phones`, L11).
const STARS_UNKNOWN_EVERY: i64 = 24 * 3600;

/// Each card of an address book with its favourite as its server says it
/// (`{http://nextcloud.com/ns}favorite`, "1" set, Nextcloud's contacts of
/// May 2026): by its address there; and whether the server answered the
/// property as its own for any card (200, with its value). A card that is
/// not a favourite is answered 404 by a Nextcloud that keeps them and by a
/// server that keeps none alike: only a favourite set tells them apart.
/// Any answer but a multistatus that reads is an error (`Client::propfind`),
/// so nothing is concluded from a failed one (review of `phones`, H4).
fn favourites(client: &Client, url: &str) -> Result<(BTreeMap<String, bool>, bool), SyncError> {
    let responses = client.propfind(url, "1", &format!(r#"<d:getetag/><nc:favorite xmlns:nc="{NEXTCLOUD}"/>"#))?;
    let (mut cards, mut answered) = (BTreeMap::new(), false);
    // A card the answer names, present (its etag read): favourite or not. One the answer does not
    // name, or names as gone, is left out: unknown, never "not a favourite" (review of `phones`, H4).
    for response in responses.iter().filter(|r| !r.href.ends_with('/') && r.prop(DAV, "getetag").is_some()) {
        let favourite = response.prop(NEXTCLOUD, "favorite");
        answered |= favourite.is_some();
        cards.insert(response.href.clone(), favourite.is_some_and(|p| matches!(p.text.trim(), "1" | "true")));
    }
    Ok((cards, answered))
}

/// A card's favourite set ("1") or cleared (an empty value, which the
/// server reads as none and deletes), as Nextcloud's own contacts app
/// writes it (cdav-library's `vcardPropSet`): a PROPPATCH of that property
/// alone, never the card. Whether the server kept it.
fn set_favourite(client: &Client, url: &str, on: bool) -> Result<bool, SyncError> {
    let value = if on { "<nc:favorite>1</nc:favorite>" } else { "<nc:favorite/>" };
    let body = format!(r#"<?xml version="1.0" encoding="utf-8"?><d:propertyupdate xmlns:d="DAV:" xmlns:nc="{NEXTCLOUD}"><d:set><d:prop>{value}</d:prop></d:set></d:propertyupdate>"#);
    let answer = client.send("PROPPATCH", url, &[("Content-Type", "application/xml; charset=utf-8")], Some(&body))?;
    match answer.status {
        207 => Ok(multistatus(&answer.body)?.0.iter().any(|r| r.props.iter().any(|p| p.ns == NEXTCLOUD && p.name == "favorite" && p.status / 100 == 2))),
        200 | 204 => Ok(true),
        status if (400..500).contains(&status) => Ok(false),
        status => Err(SyncError::Server(format!("PROPPATCH {url}: {status}"))),
    }
}

/// Starred people both ways on one address book of yours
/// (`sioul_core::stars`), after its sync, while `[dnd] stars` is on: where
/// its server keeps a favourite per card, a card marked favourite adds its
/// person to Always through, and everyone on it is marked favourite there,
/// by the same rules as a phone's stars (never lost). Whether the server
/// keeps favourites is learnt by reading only, never by writing nor from
/// its name: a PROPFIND of the property on the book and its cards, the
/// server answering it as its own (a card marked favourite, by the
/// person's own contacts app). Until one is, nothing is written there, and
/// the list's block says that this book's favourites cannot be kept in step
/// yet (a card that is not a favourite reads alike on a server that keeps
/// them and on one that keeps none: Nextcloud stores the property as any
/// other of the person's, `CustomPropertiesBackend`, and answers a card
/// without it 404). Once known, it is remembered. A book you only read, or
/// one shared with you, is left. Looked at again when the list changed, the
/// book changed here, or every quarter of an hour. Whether the list changed.
fn keep_stars(client: &Client, account: &str, listed: &Listed, now: i64) -> Result<bool, SyncError> {
    if listed.kind != Kind::Contacts || listed.read_only || listed.owned == Some(false) {
        return Ok(false);
    }
    let disk = |e: String| SyncError::Disk(e);
    let memory_path = sioul_core::stars::folder().join(account).join(format!("{}.json", listed.id));
    let mut memory = sioul_core::stars::Memory::load(&memory_path);
    let list = sioul_core::everywhere::People::default_path();
    let state_path = vdir::state_path(account, Kind::Contacts, &listed.id);
    let changed = |path: &Path| crate::files::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    if memory.looked > 0 && now - memory.looked < STARS_EVERY && changed(&list) < memory.looked && changed(&state_path) < memory.looked {
        return Ok(false);
    }
    // Not known to keep favourites: asked again once a day, whatever changed (L11).
    if memory.kept != Some(true) && memory.looked > 0 && now - memory.looked < STARS_UNKNOWN_EVERY {
        return Ok(false);
    }
    let (marked, answered) = favourites(client, &listed.url)?;
    memory.looked = now;
    if answered {
        memory.kept = Some(true);
    }
    let place = format!("book:{account}/{}", listed.id);
    if memory.kept != Some(true) {
        // Not known to keep favourites: nothing written, nothing taken from it; said on the page.
        memory.save(&memory_path).map_err(disk)?;
        return Ok(false);
    }
    let state = State::load(&state_path);
    let Some(book) = vdir::collections(Kind::Contacts).into_iter().find(|c| c.account == account && c.id == listed.id) else { return Ok(false) };
    // A card the answer does not name is unknown: left out of the look, never read as unmarked (H4).
    let marked_at = |href: &str| marked.get(href).or_else(|| marked.get(&percent_decoded(href))).copied();
    let seen: Vec<sioul_core::stars::Seen> = state
        .items
        .iter()
        .filter_map(|item| {
            let starred = marked_at(&item.href)?;
            let card = sioul_core::contacts::read(&book.dir.join(&item.file), &book)?;
            Some(sioul_core::stars::Seen {
                id: item.href.clone(),
                name: card.name.trim().to_string(),
                phones: card.phones.iter().map(|p| p.value.trim().to_string()).collect(),
                emails: card.emails.iter().map(|e| e.value.trim().to_string()).collect(),
                uid: card.uid.trim().to_string(),
                starred,
            })
        })
        .collect();
    // An answer that names none of the cards held here (a proxy that drops the depth, a book that
    // moved, its addresses changed): nothing read, nothing changed, the memory kept (H4).
    if seen.is_empty() {
        memory.save(&memory_path).map_err(disk)?;
        return Ok(false);
    }
    let config = drafts_config();
    let senders = sioul_core::porch::Senders::load(&config);
    let blocked = |c: &sioul_core::stars::Seen| c.phones.iter().any(|n| senders.judge_number(n).who == sioul_core::reach::Who::Blocked) || c.emails.iter().any(|e| senders.who(e) == sioul_core::reach::Who::Blocked);
    // A card the server refused a favourite for is never written again (L11): left as not written.
    let refused_before = memory.refused.clone();
    let refused_now = std::cell::RefCell::new(Vec::new());
    let mut write = |star: &[String], unstar: &[String]| -> Vec<String> {
        star.iter()
            .map(|h| (h, true))
            .chain(unstar.iter().map(|h| (h, false)))
            .filter(|(href, on)| {
                if refused_before.contains(*href) {
                    return true;
                }
                match set_favourite(client, &absolute(&listed.url, href), *on) {
                    Ok(true) => false,
                    Ok(false) => {
                        refused_now.borrow_mut().push((*href).clone());
                        true
                    }
                    Err(_) => true,
                }
            })
            .map(|(href, _)| href.clone())
            .collect()
    };
    let result = sioul_core::stars::look(&list, &mut memory, &place, &seen, senders.region(), &blocked, Some(&mut write));
    memory.refused.extend(refused_now.into_inner());
    memory.save(&memory_path).map_err(disk)?;
    let looked = result.map_err(disk)?;
    // People kept whose favourites went at once: told by the window (H3).
    sioul_core::stars::note_kept(&place, &looked.kept).map_err(disk)?;
    Ok(looked.changed)
}

/// What a check of named calendars found (`check_named`), by folder id.
#[derive(Debug, Default)]
pub struct Checked {
    /// Nothing changed there since the last pull: their copies here said
    /// current now (`State::pulled`), no item read.
    pub unchanged: Vec<String>,
    /// Synced, as the account's sync does it: what changed here sent, what changed there brought.
    pub synced: Vec<String>,
    /// Not known here yet (never listed, or removed), or not synced: their problems.
    pub problems: Vec<SyncError>,
    /// The account's sync held its lock: nothing was asked, the sync brings it all.
    pub busy: bool,
}

/// A calendar as this device knows it, without listing its home: what its
/// state and its folder say. None when it was never listed here, or is removed.
fn listed_here(account: &str, id: &str) -> Option<Listed> {
    let state = State::load(&vdir::state_path(account, Kind::Calendars, id));
    if state.url.is_empty() || state.removed || state.deleted || state.pending {
        return None;
    }
    let collection = vdir::every_collection(Kind::Calendars).into_iter().find(|c| c.account == account && c.id == id)?;
    Some(Listed {
        kind: Kind::Calendars,
        url: state.url.clone(),
        id: id.to_string(),
        name: collection.name.clone(),
        color: collection.color.clone(),
        read_only: state.read_only,
        // Its ctag unknown, never the one kept: the check found a change, so the pull goes on (`both_ways`).
        ctag: None,
        sync_token: state.sync_token.clone(),
        components: state.components.clone(),
        transparent: state.transparent,
        transp_known: state.transp_known,
        owned: state.owned,
        writers: state.writers.clone(),
        writers_known: state.writers_known,
        shared_with: state.shared_with.clone(),
        published: state.published,
        owner_name: state.owner_name.clone(),
        busy_only: state.busy_only,
    })
}

/// Only the calendars of `account` named by `ids` (folder ids) brought up to
/// date, inside a burst of network that runs anyway (a phone's background
/// step: design-availability-sharing §3): for each, one sync-collection
/// REPORT with its token (RFC 6578, a few hundred bytes when nothing
/// changed). Nothing changed there and nothing here: its copy is said current
/// now (`State::pulled`, when the check began), and no item is read or
/// written. Else it is synced as the account's sync does it (`sync_part`).
/// Its home is not listed, nor its other calendars or address books. The
/// account's sync holding its lock, nothing is asked (`Checked::busy`): that
/// sync brings it all.
pub fn check_named(account: &Account, ids: &[String]) -> Result<Checked, SyncError> {
    let homes = Homes::load(&account.id);
    if homes.is_empty() {
        return Err(SyncError::NoServer);
    }
    let client = client_for(account)?;
    client.keep_to(&homes);
    let Some(_lock) = crate::fetch::lock_within(&state_dir().join("dav").join(format!("{}.lock", account.id)), Duration::from_secs(5)) else { return Ok(Checked { busy: true, ..Checked::default() }) };
    Ok(check_named_with(&client, &account.id, ids))
}

/// `check_named` with a client, under the account's lock.
pub(crate) fn check_named_with(client: &Client, account: &str, ids: &[String]) -> Checked {
    let mut checked = Checked::default();
    for id in ids {
        let Some(listed) = listed_here(account, id) else {
            checked.problems.push(SyncError::Server(format!("{account}/{id}: not on its server yet")));
            continue;
        };
        let state_path = vdir::state_path(account, Kind::Calendars, id);
        let mut state = State::load(&state_path);
        let dir = Kind::Calendars.root().join(account).join(id);
        if !has_local_changes(&dir, Kind::Calendars, &state)
            && let Some(token) = state.sync_token.clone()
        {
            let began = jiff::Timestamp::now().as_second();
            match changes_since(client, &listed.url, &token) {
                Ok(Some((changed, gone, new))) if changed.is_empty() && gone.is_empty() => {
                    if let Some(new) = new {
                        state.sync_token = Some(new);
                    }
                    state.pulled = Some(began);
                    match state.save(&state_path) {
                        Ok(()) => checked.unchanged.push(id.clone()),
                        Err(e) => checked.problems.push(SyncError::Disk(e)),
                    }
                    continue;
                }
                // Cut: nothing pulled, said; its copy stays as old as it was.
                Err(e) => {
                    checked.problems.push(e);
                    continue;
                }
                // Changed there, or the token forgotten: synced below.
                Ok(_) => {}
            }
        }
        let mut report = Report::default();
        match sync_part(client, account, &listed, &mut report, true, None) {
            Ok(_) => checked.synced.push(id.clone()),
            Err(e) => checked.problems.push(e),
        }
    }
    checked
}

/// Every listed collection made here, at once and in one pass: its folder,
/// its name and colour (`vdir::prepare`), its state (address, read-only,
/// components), empty until pulled. The first one that cannot be written is
/// returned, the others made all the same; else how many are new here, or
/// renamed or recoloured (the pages read them again).
fn make_listed(account: &str, listed: &[Listed]) -> Result<usize, SyncError> {
    let mut failed = None;
    let mut changed = 0;
    for collection in listed {
        let dir = collection.kind.root().join(account).join(&collection.id);
        let read = |name: &str| crate::files::read_to_string(dir.join(name)).ok().map(|t| t.trim().to_string());
        if read("displayname").as_deref() != Some(collection.name.trim()) || read("color") != collection.color.as_ref().map(|c| c.trim().to_string()) {
            changed += 1;
        }
        // A name or a colour changed here and not sent yet stays as it is here.
        let path = vdir::state_path(account, collection.kind, &collection.id);
        let before = State::load(&path);
        let name = if before.renamed { read("displayname").unwrap_or_else(|| collection.name.clone()) } else { collection.name.clone() };
        let color = if before.recoloured { read("color") } else { collection.color.clone() };
        let made = vdir::prepare(collection.kind, account, &collection.id, &name, color.as_deref()).map_err(|e| SyncError::Disk(e.to_string())).and_then(|_| {
            let mut state = State::load(&path);
            // A list nobody else saw until now: everything in it is the person's own, marked on
            // every sync, even one that pulls nothing (its ctag unchanged), and before what the
            // server says now of its sharing, so that the sync where it becomes shared still
            // marks what it held alone (review 31 R31-2).
            state.mark_alone(&collection.id);
            state.url = collection.url.clone();
            state.read_only = collection.read_only;
            state.components = collection.components.clone();
            state.transparent = collection.transparent;
            state.transp_known = collection.transp_known;
            // Whose it is, when the server says; what it said before kept when it says nothing now.
            if collection.owned.is_some() {
                state.owned = collection.owned;
            }
            // Who else writes it, as listed now: an address book's groups count once you say so for
            // them; a calendar's say who can change it (`agenda_settings`' seen_by).
            if collection.kind == Kind::Contacts || collection.writers_known {
                state.writers = collection.writers.clone();
                state.writers_known = collection.writers_known;
            }
            // Whom it is shared with, readers included, for every kind (shared ties A3: a tie goes
            // in the end fewer people see; review 25 R25-1): only when the server answered
            // `oc:invite`, what it said before kept when it says nothing now.
            if collection.writers_known {
                state.shared_with = collection.shared_with.clone();
                state.published = collection.published;
            }
            state.owner_name = collection.owner_name.clone();
            // Google's say it in its calendar list alone (`google_owners`): kept here.
            state.busy_only = collection.busy_only || (state.busy_only && crate::calendars::google_id(&collection.url).is_some());
            state.save(&path).map_err(SyncError::Disk)
        });
        if let Err(e) = made {
            failed.get_or_insert(e);
        }
    }
    failed.map_or(Ok(changed), Err)
}

/// Syncs an account now, then every `every` until stopped (see
/// [`Control::pause`]: counted on the wall clock; while quiet, only when
/// nudged), each sync reported. After a lasting error (a refused password…)
/// it waits for a nudge instead of ending, then tries again (see
/// `fetch::Parked`: a refused password, unchanged, only after
/// [`Control::retry`], never by itself).
pub fn watch(account: &Account, control: &Control, every: Duration, report: impl FnMut(Result<Report, SyncError>)) {
    let mut report = report;
    watch_forgiving(control, every, &mut || sync(account), || crate::secret::password(account).ok(), &mut report, || forgive(account));
}

/// The person asked ("Refresh everything"): the account's password, refused
/// by its servers, may be tried again, once (`hostclock`); another
/// account's refusal there stays.
fn forgive(account: &Account) {
    let Some(login) = account.login() else { return };
    let homes = Homes::load(&account.id);
    for url in [&homes.calendars, &homes.contacts].into_iter().flatten() {
        crate::hostclock::forgive_login(&crate::hostclock::of_url(url), login);
    }
}

/// `watch`, syncing with `sync`; `password` reads the one kept now (the tests' own way in).
#[cfg(test)]
fn watch_with(control: &Control, every: Duration, mut sync: impl FnMut() -> Result<Report, SyncError>, password: impl Fn() -> Option<String>, mut report: impl FnMut(Result<Report, SyncError>)) {
    watch_forgiving(control, every, &mut sync, password, &mut report, || {});
}

/// `watch_with`, `forgive` called when the person asks again.
fn watch_forgiving(control: &Control, every: Duration, sync: &mut impl FnMut() -> Result<Report, SyncError>, password: impl Fn() -> Option<String>, report: &mut impl FnMut(Result<Report, SyncError>), forgive: impl Fn()) {
    while !control.stopped() {
        let result = sync();
        let parked = result.as_ref().err().filter(|e| e.is_lasting()).map(|e| Parked::after(e, if e.wants_password() { password() } else { None }));
        // The server asked to wait (`hostclock`): not before the time it gave. Each device's
        // rounds moved a little at random, so that devices on one account drift apart.
        let asked = waited(&result);
        report(result);
        let Some(parked) = parked else {
            control.pause(crate::hostclock::spread(every).max(asked));
            continue;
        };
        // A "Sync now" asked before this error is not an answer to it.
        control.retried();
        loop {
            if !control.park() {
                return;
            }
            let asked = control.retried();
            if !parked.refused() || parked.again(password().as_deref()) || asked {
                // Asked by the person ("Sync now"): the refused password may go once more.
                if asked {
                    forgive();
                }
                break;
            }
        }
    }
}

/// What is left of the wait a round met (`hostclock`): the account's error,
/// or a collection's.
fn waited(result: &Result<Report, SyncError>) -> Duration {
    match result {
        Err(e) => crate::hostclock::left(e),
        Ok(report) => report.problems.iter().map(crate::hostclock::left).max().unwrap_or_default(),
    }
}

/// Goes on after an error of one collection: the first is kept, to say at
/// the end. A lasting one (a refused password, a certificate) stops there:
/// the others would meet it too, and retries can lock an account.
fn go_on(first: &mut Option<SyncError>, result: Result<(), SyncError>) -> Result<(), SyncError> {
    match result {
        Err(e) if !e.is_lasting() => {
            first.get_or_insert(e);
            Ok(())
        }
        other => other,
    }
}

/// Collections deleted on the server go here too: they were copies. One made
/// here and not created there yet stays, and so does one holding items never
/// sent, new or changed since (as Google Tasks' lists do).
/// Returns how many went.
fn forget_gone(account: &str, kind: Kind, listed: &[Listed]) -> usize {
    let kept: BTreeSet<&str> = listed.iter().map(|l| l.id.as_str()).collect();
    let mut gone = 0;
    for collection in vdir::collections(kind).into_iter().filter(|c| c.account == account && !kept.contains(c.id.as_str())) {
        let state = State::load(&collection.state_path());
        let unsent = has_local_changes(&collection.dir, kind, &state);
        // Google's task lists are not on its CalDAV: Google Tasks says when they go.
        if state.pending || unsent || crate::google_tasks::is_tasks_list(&state.url) {
            continue;
        }
        let _ = crate::files::remove_dir_all(&collection.dir);
        let _ = crate::files::remove_file(collection.state_path());
        gone += 1;
    }
    gone
}

/// Tells the server the collections renamed here (PROPPATCH, RFC 4918 §9.2),
/// and deletes those deleted here (RFC 4918 §9.6), only when the server
/// holds nothing in them either: one filled elsewhere meanwhile comes back.
/// One refused, the others are still told; the first refusal is returned.
fn send_changes(client: &Client, account: &str, kind: Kind) -> Result<(), SyncError> {
    let mut refused = None;
    for collection in vdir::every_collection(kind).into_iter().filter(|c| c.account == account) {
        let path = collection.state_path();
        let mut state = State::load(&path);
        if state.url.is_empty() {
            continue;
        }
        // Removed here with what it holds (part 5): deleted there whatever it holds, a copy
        // kept here first (`vdir::remove_collection`); shared with you, the share left (a
        // sharee's DELETE, as Nextcloud takes it). Refused, it stays hidden here, asked again.
        // The second guard: a DELETE of a whole calendar only on its server's
        // word of whose it is, yours to remove, someone else's to leave
        // (`State::owned`); otherwise it is shown again, nothing sent.
        if (state.removed || state.deleted) && !owner_lets(&state) {
            state.removed = false;
            state.leave = false;
            state.deleted = false;
            go_on(&mut refused, state.save(&path).map_err(SyncError::Disk))?;
            continue;
        }
        // An address book removed with its cards (review F5): deleted there only after a whole
        // listing (207) shows that its server holds nothing this device has not; a card added
        // or changed there since keeps the book, shown again, and its line says why. Any other
        // answer keeps it hidden, asked again at the next sync.
        // The listing must be whole (review V4): the book itself named, each member answered,
        // and every card this device holds a row for among them; else kept, asked again.
        if state.removed && kind == Kind::Contacts && !state.leave {
            let Ok(found) = client.propfind(&state.url, "1", "<d:getetag/>") else { continue };
            let Some(members) = whole_listing(&state.url, &found) else { continue };
            if holds_unknown(&state, &members) {
                state.removed = false;
                state.kept = "held".into();
                go_on(&mut refused, state.save(&path).map_err(SyncError::Disk))?;
                continue;
            }
            if misses_rows(&state, &members) {
                continue;
            }
        }
        if state.removed {
            // Undone meanwhile (its Undo, while this sync ran): not deleted (review V9).
            if !State::load(&path).removed {
                continue;
            }
            // A calendar emptied into another before it goes (Remove…, "Move them to"):
            // deleted only once each item moved out is on its new server, never before
            // (its old copy is the item's only one there until then).
            if kind == Kind::Calendars && !state.leave && items_leaving(&collection.dir) {
                // Waiting long (a new copy its server refuses): said, never silently for ever (review S7).
                let waited = state.kept.strip_prefix("waiting:").and_then(|n| n.parse::<u32>().ok()).unwrap_or(0) + 1;
                state.kept = format!("waiting:{waited}");
                go_on(&mut refused, state.save(&path).map_err(SyncError::Disk))?;
                if waited >= WAITS_SAID {
                    refused.get_or_insert(SyncError::Server(format!("{}: still waits for its items' new copies", state.url)));
                }
                continue;
            }
            // Never deleted on what this device last knew of it (review B1): what its
            // server holds that this device does not know as it is there, kept in the
            // copy first; a meeting with others among it stops the removal.
            if kind == Kind::Calendars && !state.leave {
                match before_deleting(client, &collection, &mut state) {
                    Ok(true) => {}
                    Ok(false) => continue,
                    Err(e) => {
                        if state.kept == "meetings" {
                            go_on(&mut refused, state.save(&path).map_err(SyncError::Disk))?;
                        }
                        refused.get_or_insert(e);
                        continue;
                    }
                }
            }
            let answer = client.send("DELETE", &state.url, &[], None)?;
            if (200..300).contains(&answer.status) || answer.status == 404 {
                let _ = crate::files::remove_dir_all(&collection.dir);
                let _ = crate::files::remove_file(&path);
                // What moved out of it waits for no deletion any more: it went with it.
                for (old, _) in vdir::moves_waiting().into_iter().filter(|(old, _)| old.parent() == Some(collection.dir.as_path())) {
                    vdir::deletion_done(&old);
                }
            } else if !state.leave && kind == Kind::Calendars && refuses_for_good(answer.status) {
                // Its server refuses (its default calendar, RFC 6638 §4.3; no right to;
                // locked): shown again as it was, nothing lost here, and its line says why.
                state.removed = false;
                state.kept = format!("refused:{}", answer.status);
                go_on(&mut refused, state.save(&path).map_err(SyncError::Disk))?;
                refused.get_or_insert(SyncError::Server(format!("DELETE {}: {}", state.url, answer.status)));
            } else if !state.leave {
                refused.get_or_insert(SyncError::Server(format!("DELETE {}: {}", state.url, answer.status)));
            }
            continue;
        }
        if state.renamed || state.recoloured {
            let name = if state.renamed { format!("<d:displayname>{}</d:displayname>", xml_escape(&collection.name)) } else { String::new() };
            let colour = match collection.color.as_deref() {
                Some(colour) if state.recoloured => format!("<ic:calendar-color>{}</ic:calendar-color>", xml_escape(colour)),
                _ => String::new(),
            };
            let body = format!(r#"<?xml version="1.0" encoding="utf-8"?><d:propertyupdate xmlns:d="DAV:" xmlns:ic="{APPLE}"><d:set><d:prop>{name}{colour}</d:prop></d:set></d:propertyupdate>"#);
            let answer = client.send("PROPPATCH", &state.url, &[("Content-Type", "application/xml; charset=utf-8")], Some(&body))?;
            if !(200..300).contains(&answer.status) {
                refused.get_or_insert(SyncError::Server(format!("PROPPATCH {}: {}", state.url, answer.status)));
                continue;
            }
            state.renamed = false;
            state.recoloured = false;
            go_on(&mut refused, state.save(&path).map_err(SyncError::Disk))?;
        }
        if state.deleted {
            // Deleted there only after a whole listing (207) shows it empty, taken right
            // before the DELETE (review F1): any other answer (429, 503, 504, a timeout, a
            // body that does not read) keeps it, asked again at the next sync.
            let Ok(found) = client.propfind(&state.url, "1", "<d:getetag/>") else { continue };
            // A whole listing (review V4): the book itself named, each member answered; else kept.
            let Some(members) = whole_listing(&state.url, &found) else { continue };
            let held = members.len();
            // An address book emptied here by a merge or a removal (wave D): its cards
            // still wait for their old copies' deletion there, after their new copies;
            // it is deleted once they are gone, never shown again meanwhile.
            if held > 0 && cards_leaving(&collection.dir, &state) {
                continue;
            }
            if held > 0 {
                // Something added there since (another person, another device): the book stays, said on its line.
                state.deleted = false;
                if kind == Kind::Contacts {
                    state.kept = "held".into();
                }
            } else {
                // Empty there, but this device still holds rows of its cards: the listing and
                // this device disagree, kept and asked again (review V4); undone meanwhile, kept (V9).
                if !state.items.is_empty() || !State::load(&path).deleted {
                    continue;
                }
                let answer = client.send("DELETE", &state.url, &[], None)?;
                if !(200..300).contains(&answer.status) && answer.status != 404 {
                    refused.get_or_insert(SyncError::Server(format!("DELETE {}: {}", state.url, answer.status)));
                    continue;
                }
                let _ = crate::files::remove_dir_all(&collection.dir);
                let _ = crate::files::remove_file(&path);
                continue;
            }
            go_on(&mut refused, state.save(&path).map_err(SyncError::Disk))?;
        }
    }
    refused.map_or(Ok(()), Err)
}

/// How many looks a removed calendar may wait for its items' new copies
/// before the wait is said (two looks a sync: about three syncs).
const WAITS_SAID: u32 = 6;

/// A calendar removed here, read on its server right before its DELETE
/// (review B1): a whole listing, then each item this device does not know as
/// it is there (added elsewhere since the last sync, changed there, a move's
/// old copy changed meanwhile) read and added to the copy set aside
/// (`vdir::add_to_copy`), on the disk before the DELETE goes. A meeting with
/// others, among those or among what this device holds, stops the removal:
/// `state` shown again, `kept = "meetings"`, and said (its DELETE would
/// cancel it for every guest, RFC 6638 §3.2.3.2). Ok(true): it may go now;
/// Ok(false): the listing is not whole, asked again at the next sync.
fn before_deleting(client: &Client, collection: &vdir::Collection, state: &mut State) -> Result<bool, SyncError> {
    let Ok(found) = client.propfind(&state.url, "1", "<d:getetag/>") else { return Ok(false) };
    let Some(members) = whole_listing(&state.url, &found) else { return Ok(false) };
    let known: BTreeMap<String, &str> = state.items.iter().map(|i| (path_key(&absolute(&state.url, &i.href)), i.etag.as_str())).collect();
    let mut gained = Vec::new();
    for member in members {
        let key = path_key(&absolute(&state.url, &member.href));
        if matches!((known.get(&key), member.text(DAV, "getetag")), (Some(mine), Some(theirs)) if !mine.is_empty() && *mine == theirs) {
            continue;
        }
        let answer = client.send("GET", &absolute(&state.url, &member.href), &[], None)?;
        match answer.status {
            200..=299 => gained.push(answer.body),
            // Gone between the listing and the read: nothing to keep.
            404 | 410 => {}
            _ => return Ok(false),
        }
    }
    let own = sioul_core::agenda::own_addresses();
    let here: Vec<String> = collection.items().iter().filter_map(|p| crate::files::read_to_string(p).ok()).collect();
    if gained.iter().chain(&here).any(|text| sioul_core::agenda::meeting_with_others(text, &own)) {
        state.removed = false;
        state.kept = "meetings".into();
        return Err(SyncError::Server(format!("{}: holds a meeting with others", state.url)));
    }
    if !gained.is_empty() {
        vdir::add_to_copy(&vdir::removed_copy(collection), &collection.name, &gained).map_err(SyncError::Disk)?;
    }
    Ok(true)
}

/// Whether a server's answer to a calendar's DELETE says no for good (403
/// forbidden, 405 not allowed, 409 conflict, 412, 423 locked, and the other
/// refusals of the 4xx), rather than "not now" (408, 425, 429) or a fault
/// of the server (5xx), after which it is asked again at the next sync.
fn refuses_for_good(status: u16) -> bool {
    (400..500).contains(&status) && !matches!(status, 401 | 404 | 407 | 408 | 425 | 429)
}

/// Whether items moved out of the calendar at `dir` still wait for their
/// new copies on their servers (`vdir::deletion_waits_for`).
fn items_leaving(dir: &Path) -> bool {
    vdir::moves_waiting().iter().any(|(old, _)| old.parent() == Some(dir) && vdir::deletion_waits_for(old).is_some())
}

/// A collection's listing as its deletion needs it (review V4): the
/// collection itself named, and each member answered (no error inside the
/// 207, its ETag given); its members then. None otherwise: a 207 of no
/// response, one naming the collection alone where it lists members as
/// errors, or any other answer that cannot tell what it holds.
fn whole_listing<'a>(url: &str, found: &'a [Response]) -> Option<Vec<&'a Response>> {
    let me = path_key(url);
    if !found.iter().any(|r| path_key(&absolute(url, &r.href)) == me) {
        return None;
    }
    let members: Vec<&Response> = found.iter().filter(|r| path_key(&absolute(url, &r.href)) != me).collect();
    let answered = |r: &&Response| r.status.is_none_or(|s| s / 100 == 2) && r.props.iter().all(|p| p.status / 100 == 2) && r.text(DAV, "getetag").is_some();
    members.iter().all(answered).then_some(members)
}

/// Whether a listing holds an item this device does not know as it is
/// there: one it never had, one changed there since, or one whose ETag this
/// device never learnt (review V9: it cannot tell it unchanged).
fn holds_unknown(state: &State, members: &[&Response]) -> bool {
    let known: BTreeMap<String, &str> = state.items.iter().map(|i| (path_key(&absolute(&state.url, &i.href)), i.etag.as_str())).collect();
    members.iter().any(|r| {
        let key = path_key(&absolute(&state.url, &r.href));
        match (known.get(&key), r.text(DAV, "getetag")) {
            (None, _) => true,
            (Some(mine), Some(theirs)) => mine.is_empty() || *mine != theirs,
            (Some(_), None) => true,
        }
    })
}

/// Whether a listing leaves out a card this device holds a row for: it and
/// this device disagree on what the collection holds (review V4).
fn misses_rows(state: &State, members: &[&Response]) -> bool {
    let listed: BTreeSet<String> = members.iter().map(|r| path_key(&absolute(&state.url, &r.href))).collect();
    state.items.iter().any(|i| !listed.contains(&path_key(&absolute(&state.url, &i.href))))
}

/// Whether cards moved out of the collection at `dir` still wait for their
/// old copies' deletion on its server: those it still holds a row for. A
/// move whose old copy was never there (made here, moved before its first
/// sync) waits for nothing (review F23).
fn cards_leaving(dir: &Path, state: &State) -> bool {
    vdir::moves_waiting().iter().any(|(old, _)| old.parent() == Some(dir) && old.file_name().and_then(|n| n.to_str()).is_some_and(|file| state.items.iter().any(|i| i.file == file)))
}

/// Each listed collection known here by its address keeps its folder's id,
/// whatever the listing would name it (a Google calendar made here, a
/// listing's order): what you said of it stays with it.
fn keep_ids(account: &str, kind: Kind, listed: &mut [Listed]) {
    let here: Vec<(String, String)> = vdir::every_collection(kind).into_iter().filter(|c| c.account == account).map(|c| (c.id.clone(), path_key(&State::load(&c.state_path()).url))).filter(|(_, url)| !url.is_empty()).collect();
    for item in listed.iter_mut() {
        let key = path_key(&item.url);
        if let Some((id, _)) = here.iter().find(|(id, url)| *url == key && *id != item.id) {
            item.id = id.clone();
        }
    }
}

/// Whether a Google account has calendars made, renamed, recoloured, removed or left here.
/// Each Google calendar's owner, from the calendar list: yours where its
/// `accessRole` is "owner" (Calendar API v3, calendarList); one you see the
/// busy times of alone, "freeBusyReader".
pub(crate) fn google_owners(api: &crate::calendars::GoogleApi, account: &str, listed: &[Listed]) -> Result<(), SyncError> {
    let roles = api.roles()?;
    for collection in listed {
        let path = vdir::state_path(account, collection.kind, &collection.id);
        let mut state = State::load(&path);
        if let Some(role) = crate::calendars::google_id(&collection.url).and_then(|id| roles.get(&id)) {
            state.owned = Some(role == "owner");
            state.busy_only = role == "freeBusyReader";
            state.save(&path).map_err(SyncError::Disk)?;
        }
    }
    Ok(())
}

/// Whether a calendar's removal or leaving may go to its server: left,
/// someone else's as its server says; removed with what it holds, yours as
/// it says; deleted empty (Agenda ⚙ ▸ Calendars), not someone else's. A
/// calendar's role in Sioul never says it (a child's agenda may be yours).
fn owner_lets(state: &State) -> bool {
    if state.leave {
        state.owned == Some(false)
    } else if state.removed {
        state.owned == Some(true)
    } else {
        state.owned != Some(false)
    }
}

fn google_changes_due(account: &str) -> bool {
    vdir::every_collection(Kind::Calendars).into_iter().filter(|c| c.account == account && c.components.iter().all(|k| k.eq_ignore_ascii_case("VEVENT"))).any(|c| {
        let state = State::load(&c.state_path());
        (state.pending && !crate::google_tasks::is_tasks_list(&state.url)) || state.renamed || state.recoloured || state.removed || state.deleted
    })
}

/// A Google account's calendars made, changed, removed or left here, told
/// through its Calendar API (`calendars`): made, its CalDAV address noted
/// for the listing that follows; one refused, the others still told.
pub(crate) fn google_changes(client: &Client, api: &crate::calendars::GoogleApi, account: &str) -> Result<(), SyncError> {
    let mut refused = None;
    for collection in vdir::every_collection(Kind::Calendars).into_iter().filter(|c| c.account == account) {
        // Events only: a Google task list is Google Tasks' (`google_tasks`).
        if !collection.components.iter().all(|k| k.eq_ignore_ascii_case("VEVENT")) {
            continue;
        }
        let path = collection.state_path();
        let mut state = State::load(&path);
        let done = if state.pending {
            api.insert(&collection.name).and_then(|id| {
                if let Some(colour) = collection.color.as_deref() {
                    api.colour(&id, colour)?;
                }
                state.url = crate::calendars::google_caldav_url(&id);
                state.pending = false;
                state.owned = Some(true);
                state.save(&path).map_err(SyncError::Disk)
            })
        } else if let Some(id) = crate::calendars::google_id(&state.url) {
            // Removed (Your agendas), or deleted empty (Agenda ⚙ ▸ Calendars), on
            // Google's word of whose it is alone (`owner_lets`); else shown again.
            if (state.removed || state.deleted) && !owner_lets(&state) {
                state.removed = false;
                state.leave = false;
                state.deleted = false;
                state.save(&path).map_err(SyncError::Disk)
            } else if state.removed && !state.leave && items_leaving(&collection.dir) {
                // Its events moved into another account's calendar: deleted once each new copy is there (review S6).
                Err(SyncError::Server(format!("{}: waits for its items' new copies", state.url)))
            } else if state.removed && !state.leave && !matches!(before_deleting(client, &collection, &mut state), Ok(true)) {
                // Read on Google before it goes (review B1): kept, or shown again with a meeting.
                if state.kept == "meetings" {
                    state.save(&path).map_err(SyncError::Disk).and(Err(SyncError::Server(format!("{}: holds a meeting with others", state.url))))
                } else {
                    Ok(())
                }
            } else if state.removed || state.deleted {
                let gone = if state.leave { api.leave(&id) } else { api.delete(&id) };
                gone.map(|()| {
                    let _ = crate::files::remove_dir_all(&collection.dir);
                    let _ = crate::files::remove_file(&path);
                })
            } else if state.renamed || state.recoloured {
                (|| {
                    if state.renamed {
                        api.rename(&id, &collection.name)?;
                    }
                    if state.recoloured
                        && let Some(colour) = collection.color.as_deref()
                    {
                        api.colour(&id, colour)?;
                    }
                    state.renamed = false;
                    state.recoloured = false;
                    state.save(&path).map_err(SyncError::Disk)
                })()
            } else {
                Ok(())
            }
        } else {
            Ok(())
        };
        if let Err(e) = done {
            refused.get_or_insert(e);
        }
    }
    refused.map_or(Ok(()), Err)
}

/// Creates on the server the collections made here: a calendar or task list
/// with MKCALENDAR (RFC 4791 §5.3.1), an address book with an extended MKCOL
/// (RFC 5689), at `<home><id>/`, with its name, colour and, for a calendar,
/// what it holds. Already there (405, and one there now) counts as made. One
/// refused, the others are still made; the first refusal is returned. A
/// server that lets this account make none (403, or 405 with nothing there)
/// or has no room (507) is a normal case, said as such (`said::NO_RIGHT_TO_MAKE`,
/// `said::NO_ROOM_TO_MAKE`; the hard rule of 3 December 2026), never as a
/// failed command.
fn create_pending(client: &Client, account: &str, kind: Kind, home: &str) -> Result<(), SyncError> {
    let mut refused = None;
    for collection in vdir::collections(kind).into_iter().filter(|c| c.account == account) {
        let path = collection.state_path();
        let mut state = State::load(&path);
        if !state.pending || state.refused {
            continue;
        }
        let url = format!("{}/{}/", home.trim_end_matches('/'), url_segment(&collection.id));
        let name = format!("<d:displayname>{}</d:displayname>", xml_escape(&collection.name));
        let color = collection.color.as_deref().map(|c| format!("<ic:calendar-color>{}</ic:calendar-color>", xml_escape(c))).unwrap_or_default();
        let (method, body) = match kind {
            Kind::Calendars => {
                let comps: String = state.components.iter().map(|c| format!(r#"<c:comp name="{}"/>"#, xml_escape(c))).collect();
                let set = if comps.is_empty() { String::new() } else { format!("<c:supported-calendar-component-set>{comps}</c:supported-calendar-component-set>") };
                (
                    "MKCALENDAR",
                    format!(r#"<?xml version="1.0" encoding="utf-8"?><c:mkcalendar xmlns:d="DAV:" xmlns:c="{CALDAV}" xmlns:ic="{APPLE}"><d:set><d:prop>{name}{color}{set}</d:prop></d:set></c:mkcalendar>"#),
                )
            }
            Kind::Contacts => (
                "MKCOL",
                format!(r#"<?xml version="1.0" encoding="utf-8"?><d:mkcol xmlns:d="DAV:" xmlns:a="{CARDDAV}"><d:set><d:prop><d:resourcetype><d:collection/><a:addressbook/></d:resourcetype>{name}</d:prop></d:set></d:mkcol>"#),
            ),
        };
        let answer = client.send(method, &url, &[("Content-Type", "application/xml; charset=utf-8")], Some(&body))?;
        // A collection answered 405 is made only when one of its kind is there now (review F6, for
        // calendars too since 4 December 2026): 405 is also the answer of a server that makes none.
        let made = match answer.status {
            200..=299 => true,
            // Its check failing for a passing reason: asked again at the next sync, never refused for good (review V9).
            405 => match client.propfind_answer(&url, "0", "<d:resourcetype/>") {
                Ok((207, found)) => found.iter().any(|r| match kind {
                    Kind::Calendars => r.is(CALDAV, "calendar"),
                    Kind::Contacts => r.is(CARDDAV, "addressbook"),
                }),
                // Nothing there: not made. A passing failure (5xx, 429, the network): asked again.
                Ok((404 | 403 | 405 | 410, _)) => false,
                _ => continue,
            },
            _ => false,
        };
        // No right to make it (403, or 405 with nothing there), or no room (507): said as such,
        // in your words, its name given (the hard rule of 3 December 2026), never as a failure.
        let said = match answer.status {
            _ if made => None,
            403 | 405 => Some(SyncError::Said(crate::said::NO_RIGHT_TO_MAKE, collection.name.clone())),
            507 => Some(SyncError::Said(crate::said::NO_ROOM_TO_MAKE, collection.name.clone())),
            _ => None,
        };
        // An address book refused for good (4xx but 429): never asked again, its line says so
        // (`book-refused`); a calendar or a list without the right is asked again at each sync,
        // and said each time; a passing error (5xx, 429): asked at the next sync.
        if kind == Kind::Contacts && !made && (400..500).contains(&answer.status) && answer.status != 429 {
            state.refused = true;
            go_on(&mut refused, state.save(&path).map_err(SyncError::Disk))?;
            refused.get_or_insert(said.unwrap_or_else(|| SyncError::Server(format!("{method} {url}: {}", answer.status))));
            continue;
        }
        if let Some(said) = said {
            refused.get_or_insert(said);
            continue;
        }
        match answer.status {
            _ if made => {
                state.pending = false;
                state.url = url;
                // Made by you: yours, until the listing says otherwise.
                state.owned = Some(true);
                go_on(&mut refused, state.save(&path).map_err(SyncError::Disk))?;
            }
            status => {
                refused.get_or_insert(SyncError::Server(format!("{method} {url}: {status}")));
            }
        }
    }
    refused.map_or(Ok(()), Err)
}

/// A file of an account's address books or calendars (`kind`), as (its
/// folder id, file name); none elsewhere.
fn card_place(account: &str, kind: Kind, path: &Path) -> Option<(String, String)> {
    let rest = path.strip_prefix(kind.root().join(account)).ok()?;
    let parts: Vec<String> = rest.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect();
    match parts.as_slice() {
        [id, file] => Some((id.clone(), file.clone())),
        _ => None,
    }
}

/// Cards moved here from one address book of the account to another (a
/// batch, a merge, a card's own chooser: `vdir::move_item`), and events and
/// tasks out of one of its calendars being removed into another (since 9
/// December 2026: a calendar emptied before it goes), moved on
/// their server by WebDAV's own MOVE (RFC 4918 §9.9; RFC 6352 §6.3.2.1 and
/// RFC 4791 §5.3.2.1 hold a move into an address book or a calendar to the
/// rules of a PUT, the UID's among them; sabre/dav, Nextcloud's, schedules
/// nothing for a MOVE, where a new copy sent and the old one deleted would
/// invite and cancel a meeting's guests: docs/research.md),
/// so that the card is never in two books there, nor in none: its old copy
/// conditional on its ETag (a change made there meanwhile refuses it), the
/// new name never written over (`Overwrite: F`). Done, both books' states
/// follow at once, the new copy known by its address and its hash (its ETag
/// when the server says it, else at the pull, `ItemState::sent`), and
/// nothing waits for a deletion any more. Refused, or a server without MOVE
/// (Google says so; 405, 501 elsewhere, after which no other is tried in
/// this sync), the copy's way goes on as before: the new copy sent, then the
/// old one deleted once it is there (`deletion_waits_for`). How many moved.
fn move_on_server(client: &Client, account: &str, kind: Kind) -> Result<usize, SyncError> {
    if client.is_google() {
        return Ok(0);
    }
    let mut moved = 0;
    for (old, new) in vdir::moves_waiting() {
        let (Some((from_id, old_file)), Some((to_id, new_file))) = (card_place(account, kind, &old), card_place(account, kind, &new)) else { continue };
        if from_id == to_id || old.present() || !new.present() {
            continue;
        }
        let (from_path, to_path) = (vdir::state_path(account, kind, &from_id), vdir::state_path(account, kind, &to_id));
        let (mut from, mut to) = (State::load(&from_path), State::load(&to_path));
        // Both on the server, both written: else the copy's way (a book made here waits for its MKCOL).
        // A calendar being removed is a source still (its items moved out of it before it goes),
        // never a target.
        // Events and tasks by MOVE only out of a calendar being removed (emptied before it goes):
        // an event's calendar changed one at a time keeps the copy's way, as reviewed (R4-F).
        let leaving = kind == Kind::Calendars && from.removed && !from.leave;
        if kind == Kind::Calendars && !leaving {
            continue;
        }
        if from.url.is_empty() || to.url.is_empty() || from.pending || to.pending || from.read_only || to.read_only || (from.removed && !leaving) || to.removed {
            continue;
        }
        // Never on the server (made here since its last sync): its PUT makes it in its new book,
        // and nothing waits for a deletion there (review F23).
        let Some(at) = from.items.iter().position(|i| i.file == old_file) else {
            if !from.url.is_empty() {
                vdir::deletion_done(&old);
            }
            continue;
        };
        if to.items.iter().any(|i| i.file == new_file) || from.items[at].etag.is_empty() {
            continue;
        }
        let source = absolute(&from.url, &from.items[at].href);
        let target = format!("{}/{}", to.url.trim_end_matches('/'), url_segment(&new_file));
        let (size, mtime) = crate::files::metadata(&new).map(|m| stamp(&m)).unwrap_or_default();
        let text = read_text(&new)?;
        let (mut etag, mut agreed) = (from.items[at].etag.clone(), from.items[at].hash.clone());
        // Changed here and not sent yet (review F15): sent first, at its old place, then moved;
        // its server's word on it (an ETag) needed, else the copy's way, which sends it too.
        if vdir::content_hash(text.as_bytes()) != agreed {
            let put = client.send("PUT", &source, &[("If-Match", etag.as_str()), ("Content-Type", kind.media_type())], Some(&text))?;
            match put.etag.filter(|e| !e.is_empty()) {
                Some(new_etag) if (200..300).contains(&put.status) => {
                    etag = new_etag;
                    agreed = vdir::content_hash(text.as_bytes());
                    from.items[at].etag = etag.clone();
                    from.items[at].hash = agreed.clone();
                    from.save(&from_path).map_err(SyncError::Disk)?;
                }
                // Taken without its ETag (review V9): known as sent, its ETag (and the server's
                // own version, should it alter it) learnt at the next pull of its book; moved then.
                None if (200..300).contains(&put.status) => {
                    from.items[at].etag = String::new();
                    from.items[at].hash = vdir::content_hash(text.as_bytes());
                    from.items[at].sent = sent_hash(&text);
                    from.save(&from_path).map_err(SyncError::Disk)?;
                    continue;
                }
                _ => continue,
            }
        }
        let answer = client.send("MOVE", &source, &[("Destination", target.as_str()), ("Overwrite", "F"), ("If-Match", etag.as_str())], None)?;
        match answer.status {
            201 | 204 => {
                // What is agreed is what the server holds: the copy it moved, as last agreed (or as
                // just sent); its new ETag when said, else at the next pull (`ItemState::sent`).
                let etag = answer.etag.unwrap_or_default();
                let sent = if etag.is_empty() { sent_hash(&text) } else { String::new() };
                to.items.push(ItemState { href: path_key(&target), file: new_file, etag, hash: agreed, size, mtime, sent, made: from.items[at].made, ..ItemState::default() });
                to.save(&to_path).map_err(SyncError::Disk)?;
                from.items.remove(at);
                from.save(&from_path).map_err(SyncError::Disk)?;
                vdir::deletion_done(&old);
                moved += 1;
            }
            // This server moves nothing: the copy's way for every card.
            405 | 501 => break,
            // Not this one (its old copy changed there: 412; the new book holds its UID: 409, 403;
            // gone there: 404): the copy's way, which says each as it always did.
            _ => {}
        }
    }
    Ok(moved)
}

fn hash_of(path: &Path) -> Option<String> {
    read_item(path).ok().map(|bytes| vdir::content_hash(&bytes))
}

/// An item's file, read whole.
fn read_item(path: &Path) -> std::io::Result<Vec<u8>> {
    #[cfg(test)]
    tests::READS.with(|reads| reads.set(reads.get() + 1));
    crate::files::read(path)
}

/// An item's file as text; what cannot be read is said with its path.
fn read_text(path: &Path) -> Result<String, SyncError> {
    let fail = |e: &dyn std::fmt::Display| SyncError::Disk(format!("{}: {e}", path.display()));
    String::from_utf8(read_item(path).map_err(|e| fail(&e))?).map_err(|e| fail(&e))
}

/// A file name for an item, from its address: safe on every system, unique in its folder.
fn file_name(href: &str, extension: &str, taken: &BTreeSet<String>) -> String {
    let last = path_key(href).rsplit('/').next().unwrap_or("item").to_string();
    let stem = last.strip_suffix(&format!(".{extension}")).unwrap_or(&last);
    let stem: String = stem.chars().map(|c| if c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '@') { c } else { '_' }).take(120).collect();
    // Not hidden (folders are read without their hidden files), and not one of
    // the names Windows keeps for its devices, whatever follows them ("CON.ics").
    let mut stem = stem.trim_start_matches('.').to_string();
    let device = stem.split('.').next().unwrap_or("").to_ascii_uppercase();
    if matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (device.len() == 4 && (device.starts_with("COM") || device.starts_with("LPT")) && device.ends_with(|c: char| c.is_ascii_digit())) {
        stem.insert(0, '_');
    }
    if stem.is_empty() {
        stem = vdir::new_name();
    }
    let mut name = format!("{stem}.{extension}");
    let mut n = 2;
    while taken.contains(&name) {
        name = format!("{stem}-{n}.{extension}");
        n += 1;
    }
    name
}

/// One collection, whole: what changed here goes first, then what changed
/// there. Its state follows every answer and is kept whatever happens: what
/// was sent or brought before an error is known at the next sync, never sent twice.
#[cfg(test)]
fn sync_collection(client: &Client, account: &str, listed: &Listed, report: &mut Report) -> Result<(), SyncError> {
    sync_part(client, account, listed, report, true, None).map(|_| ())
}

/// One collection's turn (`sync_with`): on its first (`first`), what changed
/// here is sent; then what changed there is brought until `until`, batch by
/// batch. Whether it is whole now: else the next turn goes on from there.
fn sync_part(client: &Client, account: &str, listed: &Listed, report: &mut Report, first: bool, until: Option<Instant>) -> Result<bool, SyncError> {
    let kind = listed.kind;
    let dir = vdir::prepare(kind, account, &listed.id, &listed.name, listed.color.as_deref()).map_err(|e| SyncError::Disk(e.to_string()))?;
    let state_path = vdir::state_path(account, kind, &listed.id);
    let mut state = State::load(&state_path);
    state.url = listed.url.clone();
    state.read_only = listed.read_only;
    state.components = listed.components.clone();
    state.transparent = listed.transparent;
    state.transp_known = listed.transp_known;
    // Its tasks and events in the form a phone's account manager can send
    // back (`sioul_core::interop`), never in a calendar you only read: every
    // item sent in that form (`own_form_of`, at the push: one moved in from a
    // calendar of this device's own, a version put back, an older Sioul's);
    // before the first push, an event in a list of tasks only moved out; and
    // after the pull, each unchanged item still in the earlier form sent
    // rewritten over its server's copy (`upgrade`): the whole calendar until
    // none is left (`State::interop`), then what each pull brings (the
    // interop check of 49a9978, #1: a rewrite made here met a change made
    // there as changed on both sides, and an item moved in after the format
    // was said reached the server in the earlier form).
    let calendar = kind == Kind::Calendars && !listed.read_only;
    if calendar && first && state.interop < sioul_core::interop::FORMAT {
        // Its state as the guard reads it first: what the calendar may hold.
        state.save(&state_path).map_err(SyncError::Disk)?;
        let done = sioul_core::interop::migrate_folder(&dir, &listed.components, sioul_core::agenda::default_calendar().as_ref(), false);
        report.moved_out.extend(done.moved.iter().filter_map(|(_, to)| crate::files::read_to_string(to).ok()).map(|text| summary_of(&text)));
        report.problems.extend(done.problems.into_iter().map(SyncError::Disk));
    }
    let passing = report.passing;
    let synced = both_ways(client, &dir, listed, &mut state, &state_path, report, first, until);
    // Whenever the pull went through whole, a refusal at the push or not: one
    // item refused at every sync never keeps the others from their rewrite,
    // nor the form from being said done (the A5 check, L12); an item that
    // met a passing error does (the A6 check, L1).
    if calendar && matches!(synced, Ok((true, _))) {
        let whole = state.interop < sioul_core::interop::FORMAT;
        let brought: BTreeSet<String> = state.items.iter().filter(|i| report.brought.contains(&dir.join(&i.file))).map(|i| i.file.clone()).collect();
        let left = upgrade(client, &dir, listed, &mut state, (!whole).then_some(&brought), report);
        if whole && left == 0 && report.passing == passing {
            state.interop = sioul_core::interop::FORMAT;
        }
    }
    state.save(&state_path).map_err(SyncError::Disk)?;
    match synced? {
        (whole, None) => Ok(whole),
        (_, Some(refused)) => Err(refused),
    }
}

/// A calendar item in the form a phone's account manager can send back
/// (`sioul_core::interop::migrate_text`), as it is sent: a task or event
/// moved in from a calendar this device keeps alone, a version put back
/// from before 27 October 2026, an older Sioul's lines (the interop check
/// of 49a9978, #1). Never a meeting with others, written as its organizer
/// has it. The file here written so too (`vdir::write_item`, the one door),
/// so that what is kept is what is sent, but only while it still holds what
/// was read: a change saved meanwhile (a task ticked) is never written over,
/// and goes at the next push (the A5 check, L14); one that door refuses is
/// sent as it is.
fn own_form_of(kind: Kind, path: &Path, text: String) -> String {
    if kind != Kind::Calendars || sioul_core::agenda::with_others(&text) {
        return text;
    }
    let form = sioul_core::interop::migrate_text(&text).map(|(migrated, _)| migrated);
    // Signed by Sioul where a program that drops its lines wrote it last (`interop::put_back`).
    let Some(migrated) = sioul_core::interop::signed(form.as_deref().unwrap_or(&text)).or(form) else { return text };
    if !read_text(path).is_ok_and(|now| now == text) {
        return migrated;
    }
    if vdir::write_item(path, &migrated).is_ok() { migrated } else { text }
}

/// The items of a calendar unchanged here since its last sync that are still
/// in the earlier form (`sioul_core::interop::migrate_text`), each sent
/// rewritten over its server's copy (`If-Match`), and kept so here once the
/// server took it: never a change made here, so that a change made there
/// meanwhile is only a refusal (`412`), the item left for its next turn as
/// the pull brings it, never "changed on both sides". `only`: the items
/// this pull brought (the calendar's form said done); none: every one. Never
/// a meeting with others, nor an item of a kind the calendar does not hold
/// (its server refuses it, said at its push). Rewritten, said once with the
/// count (`Report::rewritten`). How many are left to try again: changed
/// there meanwhile, or cut short; one refused otherwise is said and left.
fn upgrade(client: &Client, dir: &Path, listed: &Listed, state: &mut State, only: Option<&BTreeSet<String>>, report: &mut Report) -> usize {
    let holds = |component: &str| listed.components.is_empty() || listed.components.iter().any(|c| c.eq_ignore_ascii_case(component));
    let mut left = 0;
    for i in 0..state.items.len() {
        let item = state.items[i].clone();
        if only.is_some_and(|only| !only.contains(&item.file)) || item.etag.is_empty() || item.hash.is_empty() {
            continue;
        }
        let path = dir.join(&item.file);
        let Ok(text) = read_text(&path) else { continue };
        // Changed here since: sent by the push, in its own form.
        if vdir::content_hash(text.as_bytes()) != item.hash || sioul_core::agenda::with_others(&text) || !holds(&component_of(&text)) {
            continue;
        }
        let Some((migrated, _)) = sioul_core::interop::migrate_text(&text) else { continue };
        let url = absolute(&listed.url, &item.href);
        let answer = match client.send("PUT", &url, &[("If-Match", &item.etag), ("Content-Type", Kind::Calendars.media_type())], Some(&migrated)) {
            Ok(answer) => answer,
            // The server asked to wait (429, 503: `hostclock`): passing, said, the rest left for later.
            Err(e @ SyncError::Wait { .. }) => {
                report.passing += 1;
                report.problems.push(e);
                return left + 1;
            }
            Err(_) => return left + 1,
        };
        match answer.status {
            200..=299 => {
                // The server's copy as it now holds it, its own form taken over its ETag
                // (`vdir::store_item`, as `adopt` stores one): no writer's rule applies to it,
                // and no earlier version is kept of a change of names alone. A change made here
                // while it was sent (a task ticked meanwhile) is never written over: kept, its
                // hash as before, it goes at the next push, in its own form, over the new copy.
                let etag = answer.etag.unwrap_or_default();
                let unchanged = read_text(&path).is_ok_and(|now| vdir::content_hash(now.as_bytes()) == item.hash);
                if unchanged && vdir::store_item(&path, &migrated).is_ok() {
                    report.rewritten += 1;
                    let (size, mtime) = crate::files::metadata(&path).map(|m| stamp(&m)).unwrap_or_default();
                    let sent = if etag.is_empty() { sent_hash(&migrated) } else { String::new() };
                    state.items[i] = ItemState { etag, hash: vdir::content_hash(migrated.as_bytes()), size, mtime, sent, ..item };
                } else {
                    // Not written here (a full disk), or changed here meanwhile: rewritten again at its
                    // next turn; without an ETag, the pull tells that copy by what was sent (R4-E).
                    left += usize::from(unchanged);
                    state.items[i].sent = if etag.is_empty() { sent_hash(&migrated) } else { String::new() };
                    state.items[i].etag = etag;
                }
                if state.items[i].etag.is_empty() {
                    // Without an ETag, the server changed what it stored: read again at the next pull.
                    state.sync_token = None;
                }
            }
            412 => left += 1,
            status if refused_for_good(status) => report.problems.push(refusal(listed, &migrated, &format!("PUT {url}"), status, &answer.body)),
            _ => {
                report.passing += 1;
                left += 1;
            }
        }
    }
    left
}

/// What changed here, sent (on a collection's first turn); then, unless
/// nothing changed on either side, what changed there, brought until `until`.
/// The ctag is kept once both went through whole; what the server refused of
/// an item is said once the rest is done. Whether the pull is whole, and
/// what the server refused at the push, said by the caller after the rest.
#[allow(clippy::too_many_arguments)]
fn both_ways(client: &Client, dir: &Path, listed: &Listed, state: &mut State, state_path: &Path, report: &mut Report, first: bool, until: Option<Instant>) -> Result<(bool, Option<SyncError>), SyncError> {
    let mut refetch: BTreeSet<String> = BTreeSet::new();
    let refused = if listed.read_only || !first { None } else { push(client, listed.kind, dir, listed, state, state_path, &mut refetch, report)? };
    let unchanged = state.ctag.is_some() && state.ctag == listed.ctag && refetch.is_empty() && refused.is_none();
    if !unchanged && !pull(client, dir, listed, state, state_path, &refetch, report, until)? {
        return Ok((false, None));
    }
    state.ctag = listed.ctag.clone();
    Ok((true, refused))
}

fn has_local_changes(dir: &Path, kind: Kind, state: &State) -> bool {
    let known: BTreeSet<&str> = state.items.iter().map(|i| i.file.as_str()).collect();
    let files = local_files(dir, kind);
    files.iter().any(|f| !known.contains(f.as_str())) || state.items.iter().any(|i| !unchanged(&dir.join(&i.file), i))
}

/// Whether an item's file is as last synced: by its size and time when
/// noted, else by its hash.
fn unchanged(path: &Path, item: &ItemState) -> bool {
    crate::files::metadata(path).is_ok_and(|m| as_noted(&m, item)) || hash_of(path).is_some_and(|hash| hash == item.hash)
}

/// A file's time is trusted to tell it unchanged once this old: a change made
/// within the same tick of the file system's clock (two seconds on FAT)
/// would keep it.
const SETTLED: Duration = Duration::from_secs(2);

/// A file's size and modification time (nanoseconds since 1970), noted to
/// tell it unchanged later without reading it; the time 0 (unknown) while
/// too recent, or ahead of now.
fn stamp(metadata: &crate::files::Metadata) -> (u64, i64) {
    let settled = metadata.modified().ok().filter(|m| std::time::SystemTime::now().duration_since(*m).is_ok_and(|age| age >= SETTLED));
    let mtime = settled.and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).and_then(|d| i64::try_from(d.as_nanos()).ok()).unwrap_or(0);
    (metadata.len(), mtime)
}

/// Whether a file is as noted for its item: the same size and the same settled time.
fn as_noted(metadata: &crate::files::Metadata, item: &ItemState) -> bool {
    item.mtime != 0 && stamp(metadata) == (item.size, item.mtime)
}

fn local_files(dir: &Path, kind: Kind) -> BTreeSet<String> {
    crate::files::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.ends_with(&format!(".{}", kind.extension())) && !n.starts_with('.'))
        .collect()
}

/// Sends what changed here: edits with If-Match, new items with If-None-Match,
/// deletions. The state follows each answer, so a push cut short keeps what
/// it did, and is saved after each one the server took: a write planned or
/// taken back meanwhile (`organized::plan`, `put_back`, `vdir::agreed_hash`)
/// knows its server has it (review of round 4, R4-G). What the server
/// refuses of one item, or what cannot be read of it, is returned, the
/// others sent all the same; a lost connection stops it.
#[allow(clippy::too_many_arguments)]
fn push(client: &Client, kind: Kind, dir: &Path, listed: &Listed, state: &mut State, state_path: &Path, refetch: &mut BTreeSet<String>, report: &mut Report) -> Result<Option<SyncError>, SyncError> {
    // What did not reach its server, item by item (`sioul_core::refused`): read once, its
    // changes written once at the end, also when the push stops short (a server that asked
    // to wait: the item it refused so is noted, never lost); an item kept here only, or
    // waiting after the same refusal several times, is not sent now (its refusal said all the same).
    let log = Logged::read(dir, listed);
    let mut met = Met::default();
    let pushed = push_items(client, kind, dir, listed, state, state_path, refetch, report, &log, &mut met);
    // An entry whose item is no longer here, nor known to its server, leaves by itself.
    let present: BTreeSet<String> = local_files(dir, kind).into_iter().chain(state.items.iter().map(|i| i.file.clone())).collect();
    log.write(met, &present);
    pushed
}

/// `push`'s items, one by one; what the log should keep of them in `met`.
#[allow(clippy::too_many_arguments)]
fn push_items(client: &Client, kind: Kind, dir: &Path, listed: &Listed, state: &mut State, state_path: &Path, refetch: &mut BTreeSet<String>, report: &mut Report, log: &Logged, met: &mut Met) -> Result<Option<SyncError>, SyncError> {
    let mut refused = None;
    let mut i = 0;
    while i < state.items.len() {
        let sent = report.sent;
        let file = state.items[i].file.clone();
        match log.waiting(&file) {
            Some(Some(e)) => {
                refused.get_or_insert(e);
                report.passing += usize::from(log.passing(&file));
                i += 1;
                continue;
            }
            Some(None) => {
                i += 1;
                continue;
            }
            None => {}
        }
        match send_known(client, kind, dir, listed, &state.items[i], log.mine(&file), refetch, report)? {
            Sent::Deleted => {
                met.went.push(file);
                state.items.remove(i);
                state.save(state_path).map_err(SyncError::Disk)?;
                continue;
            }
            Sent::Agreed(item) => {
                state.items[i] = item;
                if report.sent > sent {
                    state.save(state_path).map_err(SyncError::Disk)?;
                }
            }
            Sent::Kept => {}
            Sent::Refused(e) => {
                refused.get_or_insert(e);
            }
            Sent::Answered(e, refusal) => {
                met.refused.push(refusal);
                refused.get_or_insert(e);
                i += 1;
                continue;
            }
            // Its server asked to wait: noted, and the rest of this push waits with it.
            Sent::Waited(e, refusal) => {
                met.refused.push(refusal);
                return Err(e);
            }
        }
        // As its server last agreed now (sent, or the server's version taken): its entry goes.
        if log.has(&file) && unchanged(&dir.join(&file), &state.items[i]) {
            met.went.push(file);
        }
        i += 1;
    }
    let known: BTreeSet<String> = state.items.iter().map(|i| i.file.clone()).collect();
    let here = local_files(dir, kind);
    for file in here.iter().filter(|f| !known.contains(*f)).cloned() {
        let path = dir.join(&file);
        match log.waiting(&file) {
            Some(Some(e)) => {
                refused.get_or_insert(e);
                report.passing += usize::from(log.passing(&file));
                continue;
            }
            Some(None) => continue,
            None => {}
        }
        // Noted before it is read: a change made meanwhile is seen next time.
        let (size, mtime) = crate::files::metadata(&path).map(|m| stamp(&m)).unwrap_or_default();
        let text = match read_text(&path) {
            Ok(text) => own_form_of(kind, &path, text),
            Err(e) => {
                refused.get_or_insert(e);
                continue;
            }
        };
        let href = format!("{}/{}", listed.url.trim_end_matches('/'), url_segment(&file));
        if client.is_google() {
            match create_on_google(client, kind, listed, &file, &href, &text, refetch) {
                Ok(item) => {
                    state.items.push(ItemState { size, mtime, ..item });
                    report.sent += 1;
                    // Google may file it under its own name: the whole list is compared at the pull.
                    state.sync_token = None;
                }
                Err(e @ SyncError::Server(_)) => {
                    refused.get_or_insert(e);
                }
                Err(e) => return Err(e),
            }
            continue;
        }
        let answer = match client.send("PUT", &href, &[("If-None-Match", "*"), ("Content-Type", kind.media_type())], Some(&text)) {
            Ok(answer) => answer,
            // Its server asked to wait (429, 503): noted, and the rest of this push waits with it.
            Err(SyncError::Wait { host, until, status }) if status > 0 => {
                met.refused.push(logged(kind, dir, listed, &file, &text, Tried::Send, status, "", &format!("PUT {href}")));
                return Err(SyncError::Wait { host, until, status });
            }
            Err(e) => return Err(e),
        };
        // Refused because another item there holds its UID: an invitation
        // answered on another device first. That item takes this one's place.
        if matches!(answer.status, 400 | 403 | 409 | 412)
            && let Some(theirs) = same_uid_there(client, kind, listed, &href, &text, &answer.body)?
        {
            // An item moved or made another here is never replaced by its old
            // copy still there: said, and tried again (F6).
            if vdir::moved_here(&path) {
                refused.get_or_insert(SyncError::Server(format!("PUT {href}: {}: its old copy is still there", answer.status)));
                continue;
            }
            state.items.push(adopt(dir, listed, &file, &text, theirs, report)?);
            met.went.push(file);
            continue;
        }
        match answer.status {
            200..=299 => {
                met.went.push(file.clone());
                report.sent += 1;
                let etag = answer.etag.unwrap_or_default();
                if etag.is_empty() {
                    refetch.insert(path_key(&href));
                }
                let sent = if etag.is_empty() { sent_hash(&text) } else { String::new() };
                // Made on its server by this account (review 29 R29-3): the person's own.
                state.items.push(ItemState { href: path_key(&href), file, etag, hash: vdir::content_hash(text.as_bytes()), size, mtime, sent, made: true, ..ItemState::default() });
                state.save(state_path).map_err(SyncError::Disk)?;
            }
            // Already there: sent before and its answer lost, or another item
            // at that address. Known, never agreed (no ETag, no hash): what the
            // server holds comes at the pull, and yours is set aside then if it differs.
            412 => {
                refetch.insert(path_key(&href));
                met.went.push(file.clone());
                state.items.push(ItemState { href: path_key(&href), file, ..ItemState::default() });
            }
            status if refused_for_good(status) => {
                met.refused.push(logged(kind, dir, listed, &file, &text, Tried::Send, status, &answer.body, &format!("PUT {href}")));
                refused.get_or_insert(refusal(listed, &text, &format!("PUT {href}"), status, &answer.body));
            }
            // Passing (5xx, 429, 507…): not yet known there, sent again at the next sync, said by
            // its title (a task sent again at every sync on a real account, 10 December 2026: only its
            // address was said, on the account's line alone).
            status => {
                report.passing += 1;
                met.refused.push(logged(kind, dir, listed, &file, &text, Tried::Send, status, &answer.body, &format!("PUT {href}")));
                let title = summary_of(&text);
                let title = if title.is_empty() { uid_of(&text).unwrap_or_else(|| file.clone()) } else { title };
                refused.get_or_insert(SyncError::Said(crate::said::NOT_TAKEN, format!("{title} (PUT {href}: {status})")));
            }
        }
    }
    Ok(refused)
}

/// What a push of one collection met, for the log (`sioul_core::refused`).
#[derive(Default)]
struct Met {
    /// Refused by its server this time.
    refused: Vec<refused::Refusal>,
    /// Taken by its server, or agreed with it again: their entries go.
    went: Vec<String>,
}

/// The log of what did not reach its server, as one collection's push reads it.
struct Logged {
    path: PathBuf,
    place: refused::Place,
    account: String,
    collection: String,
    /// This collection's entries, by file.
    entries: BTreeMap<String, refused::Entry>,
    now: i64,
}

impl Logged {
    fn read(dir: &Path, listed: &Listed) -> Logged {
        let path = refused::Log::path(&state_dir());
        let place = if listed.kind == Kind::Contacts { refused::Place::Contacts } else { refused::Place::Calendars };
        // The folder is <kind's root>/<account>/<collection>.
        let account = dir.parent().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let entries = refused::Log::load(&path).entries.into_iter().filter(|e| e.place == place && e.account == account && e.collection == listed.id).map(|e| (e.file.clone(), e)).collect();
        Logged { path, place, account, collection: listed.id.clone(), entries, now: jiff::Timestamp::now().as_second() }
    }

    /// Not sent now: kept here only (`Some(None)`: nothing said, the person chose it), or
    /// waiting after the same refusal several times (`Some(Some(e))`: its refusal said again).
    fn waiting(&self, file: &str) -> Option<Option<SyncError>> {
        let entry = self.entries.get(file).filter(|e| !e.due(self.now))?;
        if entry.held {
            return Some(None);
        }
        let title = if entry.title.is_empty() { entry.file.clone() } else { entry.title.clone() };
        Some(Some(SyncError::Said(crate::said::WAITING, format!("{title} ({}: {})", entry.request, entry.status))))
    }

    /// Whether its last refusal was one that may pass (`refused_for_good` false).
    fn passing(&self, file: &str) -> bool {
        self.entries.get(file).is_some_and(|e| !refused_for_good(e.status))
    }

    fn has(&self, file: &str) -> bool {
        self.entries.contains_key(file)
    }

    /// "Keep mine": its change sent over the server's present version.
    fn mine(&self, file: &str) -> bool {
        self.entries.get(file).is_some_and(|e| e.mine)
    }

    /// What the push met, written once; the entries of items gone from both
    /// sides let go. Nothing to write, nothing read again.
    fn write(&self, met: Met, present: &BTreeSet<String>) {
        let stale = self.entries.keys().any(|f| !present.contains(f));
        if met.refused.is_empty() && !met.went.iter().any(|f| self.entries.contains_key(f)) && !stale {
            return;
        }
        let now = self.now;
        let done = refused::change(&self.path, |log| {
            for refusal in met.refused {
                log.refused(refusal, now);
            }
            for file in &met.went {
                log.went(&refused::key(self.place, &self.account, &self.collection, file));
            }
            log.settle(self.place, &self.account, &self.collection, |e| present.contains(&e.file));
        });
        if let Err(e) = done {
            eprintln!("sioul: what did not reach its server: {e}");
        }
    }
}

/// A refusal of one item, as the log keeps it: its type and title, what was
/// tried, the server's status and own words, and the request.
#[allow(clippy::too_many_arguments)]
fn logged(kind: Kind, dir: &Path, listed: &Listed, file: &str, text: &str, tried: Tried, status: u16, body: &str, request: &str) -> refused::Refusal {
    refused::Refusal {
        account: dir.parent().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        place: if kind == Kind::Contacts { refused::Place::Contacts } else { refused::Place::Calendars },
        collection: listed.id.clone(),
        file: file.to_string(),
        uid: uid_of(text).unwrap_or_default(),
        what: if text.is_empty() { String::new() } else { kind_word(kind, text).to_string() },
        title: if text.is_empty() { String::new() } else { title_of(kind, text) },
        tried,
        status,
        words: server_words(body).unwrap_or_default(),
        request: request.to_string(),
    }
}

/// What the server refused of an item, said plainly (never "the server
/// refused a command"): its title and why, as Sioul can tell it from the
/// item and its collection, an event where tasks only go, a task where
/// events only go, a start and a due of two kinds or the due first; else
/// the server's own words, or its status.
fn refusal(listed: &Listed, text: &str, request: &str, status: u16, body: &str) -> SyncError {
    let title = summary_of(text);
    let title = if title.is_empty() { uid_of(text).unwrap_or_default() } else { title };
    let component = component_of(text);
    let holds = |c: &str| listed.components.is_empty() || listed.components.iter().any(|h| h.eq_ignore_ascii_case(c));
    if !holds(&component) {
        let said = if component == "VEVENT" { crate::said::REFUSED_TASKS_ONLY } else { crate::said::REFUSED_EVENTS_ONLY };
        return SyncError::Said(said, title);
    }
    if component == "VTODO" && dates_refused(text) {
        return SyncError::Said(crate::said::REFUSED_DATES, title);
    }
    let words = server_words(body).unwrap_or_else(|| format!("{request}: {status}"));
    SyncError::Said(crate::said::REFUSED, format!("{title} ({words})"))
}

/// Whether a task's start and due are what a CalDAV server refuses (RFC
/// 5545 §3.8.2.3): of two value types (a day, a time), or the due before the start.
fn dates_refused(text: &str) -> bool {
    let source = sioul_core::lines::unfold(text);
    let find = |name: &str| source.iter().find(|l| sioul_core::lines::raw_name(l) == name);
    let (Some(start), Some(due)) = (find("DTSTART"), find("DUE")) else { return false };
    let is_date = |l: &str| sioul_core::lines::param(l, "VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE")) || sioul_core::lines::value(l).trim().len() == 8;
    let (s, d) = (sioul_core::lines::value(start).trim(), sioul_core::lines::value(due).trim());
    is_date(start) != is_date(due) || (s.len() == d.len() && s > d)
}

/// The words a server's refusal gives (WebDAV's error body: Sabre's
/// `s:message`, else its condition's name), short; none when it gives none.
fn server_words(body: &str) -> Option<String> {
    let doc = roxmltree::Document::parse(body).ok()?;
    let error = doc.descendants().find(|n| n.tag_name().name() == "error")?;
    let message = error.descendants().find(|n| n.tag_name().name() == "message").and_then(|n| n.text()).map(str::trim).filter(|m| !m.is_empty());
    let condition = error.children().find(|n| n.is_element() && !matches!(n.tag_name().name(), "message" | "exception" | "sabredav-version")).map(|n| n.tag_name().name().to_string());
    let words = message.map(str::to_string).or(condition)?;
    Some(words.chars().take(160).collect())
}

/// The item the server holds under the UID of `text`, a new item it refused
/// at `href` because another holds that UID (RFC 4791 §5.3.2.1 and RFC 6352
/// §6.3.2.1, `no-uid-conflict`, said with 403 or 409; Nextcloud says 400, and
/// a server may say 412): where the refusal names it, else found by a query
/// on the UID (`calendar-query`, `addressbook-query`). Its address, ETag and
/// text; None when no other item there holds that UID (a server that answers
/// no query included), and the refusal is what it was.
fn same_uid_there(client: &Client, kind: Kind, listed: &Listed, href: &str, text: &str, refusal: &str) -> Result<Option<(String, String, String)>, SyncError> {
    let Some(uid) = uid_of(text) else { return Ok(None) };
    let mut hrefs: Vec<String> = named_in_refusal(refusal).into_iter().collect();
    if hrefs.is_empty() {
        hrefs = holding_uid(client, kind, &listed.url, &uid, &component_of(text))?;
    }
    let mine = path_key(href);
    hrefs.retain(|h| path_key(&absolute(&listed.url, h)) != mine);
    if hrefs.is_empty() {
        return Ok(None);
    }
    Ok(fetch(client, kind, &listed.url, &hrefs)?.into_iter().find(|(_, _, data)| uid_of(data).as_deref() == Some(uid.as_str())))
}

/// An item's UID, as its first `UID` line says.
fn uid_of(text: &str) -> Option<String> {
    sioul_core::lines::unfold(text).iter().find(|l| sioul_core::lines::name(l) == "UID").map(|l| sioul_core::lines::value(l).trim().to_string()).filter(|uid| !uid.is_empty())
}

/// The component a calendar item holds ("VEVENT", "VTODO"…), for a query.
fn component_of(text: &str) -> String {
    sioul_core::lines::unfold(text)
        .iter()
        .filter(|l| sioul_core::lines::name(l) == "BEGIN")
        .map(|l| sioul_core::lines::value(l).trim().to_ascii_uppercase())
        .find(|c| !matches!(c.as_str(), "VCALENDAR" | "VTIMEZONE" | "STANDARD" | "DAYLIGHT" | "VALARM"))
        .unwrap_or_else(|| "VEVENT".into())
}

/// The item a `no-uid-conflict` refusal names, when it names one.
fn named_in_refusal(body: &str) -> Option<String> {
    let doc = roxmltree::Document::parse(body).ok()?;
    let clash = doc.descendants().find(|n| n.tag_name().name() == "no-uid-conflict")?;
    clash.descendants().find(|n| n.has_tag_name((DAV, "href"))).and_then(|n| n.text()).map(|h| h.trim().to_string()).filter(|h| !h.is_empty())
}

/// The items of a collection holding `uid`, by a query (RFC 4791 §7.8, RFC
/// 6352 §8.6); none from a server that answers no query.
fn holding_uid(client: &Client, kind: Kind, url: &str, uid: &str, component: &str) -> Result<Vec<String>, SyncError> {
    let (uid, component) = (xml_escape(uid), xml_escape(component));
    let body = match kind {
        Kind::Calendars => format!(
            r#"<?xml version="1.0" encoding="utf-8"?><c:calendar-query xmlns:d="DAV:" xmlns:c="{CALDAV}"><d:prop><d:getetag/></d:prop><c:filter><c:comp-filter name="VCALENDAR"><c:comp-filter name="{component}"><c:prop-filter name="UID"><c:text-match>{uid}</c:text-match></c:prop-filter></c:comp-filter></c:comp-filter></c:filter></c:calendar-query>"#
        ),
        Kind::Contacts => format!(
            r#"<?xml version="1.0" encoding="utf-8"?><a:addressbook-query xmlns:d="DAV:" xmlns:a="{CARDDAV}"><d:prop><d:getetag/></d:prop><a:filter><a:prop-filter name="UID"><a:text-match match-type="equals">{uid}</a:text-match></a:prop-filter></a:filter></a:addressbook-query>"#
        ),
    };
    let answer = client.send("REPORT", url, &[("Depth", "1"), ("Content-Type", "application/xml; charset=utf-8")], Some(&body))?;
    if answer.status != 207 {
        return Ok(Vec::new());
    }
    let Ok((responses, _)) = multistatus(&answer.body) else { return Ok(Vec::new()) };
    let collection = path_key(url);
    Ok(responses.into_iter().filter(|r| r.status.is_none_or(|s| s / 100 == 2) && path_key(&absolute(url, &r.href)) != collection).map(|r| r.href).collect())
}

/// A new item here (`file`, holding `mine`) whose UID the server holds
/// already under another address, `theirs`: that item takes its place, under
/// its file, never sent again. An invitation answered on two devices: the
/// same answers (`agenda::answers`), taken as it is; others, the server's
/// kept, and said (`Report::answered`): the organizer may have had both. An
/// item without guests (a contact, a task) that differs: yours set aside
/// first, as any item changed on both sides.
fn adopt(dir: &Path, listed: &Listed, file: &str, mine: &str, (href, etag, data): (String, String, String), report: &mut Report) -> Result<ItemState, SyncError> {
    let path = dir.join(file);
    let (ours, theirs) = (sioul_core::agenda::answers(mine), sioul_core::agenda::answers(&data));
    if ours != theirs {
        // The guest whose answer differs: you, answering on each device.
        let kept = theirs.iter().find(|(who, said)| ours.get(*who) != Some(*said)).map_or_else(String::new, |(_, said)| said.clone());
        report.answered.push((summary_of(&data), kept));
    } else if ours.is_empty() && !same_text(mine.as_bytes(), &data) {
        report.conflicts.push(set_aside(&path, mine.as_bytes())?);
    }
    let text = crlf(&data);
    // The server's copy, as it came (`vdir::store_item`): no writer's rule applies to it.
    vdir::store_item(&path, &text).map_err(SyncError::Disk)?;
    report.received += 1;
    report.brought.insert(path.clone());
    // Written now, its time not trusted yet (`SETTLED`): read once at the next sync.
    Ok(ItemState { href: path_key(&absolute(&listed.url, &href)), file: file.to_string(), etag, hash: vdir::content_hash(text.as_bytes()), ..ItemState::default() })
}

/// An event's title, as its first `SUMMARY` line says.
fn summary_of(text: &str) -> String {
    sioul_core::lines::unfold(text).iter().find(|l| sioul_core::lines::name(l) == "SUMMARY").map(|l| sioul_core::lines::unescape(sioul_core::lines::value(l).trim())).unwrap_or_default()
}

/// What became of an item known to the server, at a push.
enum Sent {
    /// Deleted there as it was here: forgotten.
    Deleted,
    /// Its state now: sent (the server's new ETag), or found unchanged (its size and time noted).
    Agreed(ItemState),
    /// As it was: unchanged, or to read again at the pull.
    Kept,
    /// Unreadable here.
    Refused(SyncError),
    /// Refused by its server: said, and kept in the log (`sioul_core::refused`).
    Answered(SyncError, refused::Refusal),
    /// Its server asked to wait (429, 503): kept in the log, the push stopped.
    Waited(SyncError, refused::Refusal),
}

/// A server's answer that asked to wait (`SyncError::Wait` with its status),
/// as the item's refusal for the log; any other error as it was.
#[allow(clippy::too_many_arguments)]
fn logged_wait(error: SyncError, kind: Kind, dir: &Path, listed: &Listed, file: &str, text: &str, tried: Tried, request: &str) -> Result<Sent, SyncError> {
    match error {
        SyncError::Wait { status, .. } if status > 0 => Ok(Sent::Waited(error, logged(kind, dir, listed, file, text, tried, status, "", request))),
        error => Err(error),
    }
}

/// One item known to the server, sent if it changed here, deleted there if
/// deleted here. A file whose size and time are as noted is not read.
/// `mine`: "Keep mine" was asked for it (`sioul_core::refused::Way::KeepMine`),
/// its change sent over the version its server holds now, read first.
#[allow(clippy::too_many_arguments)]
fn send_known(client: &Client, kind: Kind, dir: &Path, listed: &Listed, item: &ItemState, mine: bool, refetch: &mut BTreeSet<String>, report: &mut Report) -> Result<Sent, SyncError> {
    let path = dir.join(&item.file);
    let url = absolute(&listed.url, &item.href);
    let unreadable = |e: std::io::Error| Sent::Refused(SyncError::Disk(format!("{}: {e}", path.display())));
    let metadata = match crate::files::metadata(&path) {
        Ok(metadata) => metadata,
        // Deleted here: deleted there, unless it changed there meanwhile.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // Moved or made another here: its old copy goes only once the new
            // one is on its server (the review of 22 October 2026, F6).
            if vdir::deletion_waits_for(&path).is_some() {
                return Ok(Sent::Kept);
            }
            // Its ETag never said (its server changed what it stored): never an empty If-Match,
            // which a server takes as no condition at all; the pull brings it first (R3).
            if item.etag.is_empty() {
                refetch.insert(path_key(&url));
                return Ok(Sent::Kept);
            }
            let answer = match client.send("DELETE", &url, &[("If-Match", &item.etag)], None) {
                Ok(answer) => answer,
                Err(e) => return logged_wait(e, kind, dir, listed, &item.file, "", Tried::Remove, &format!("DELETE {url}")),
            };
            return Ok(match answer.status {
                200..=299 | 404 => {
                    report.sent += 1;
                    vdir::deletion_done(&path);
                    Sent::Deleted
                }
                412 => {
                    refetch.insert(path_key(&url));
                    Sent::Kept
                }
                status => Sent::Answered(SyncError::Server(format!("DELETE {url}: {status}")), logged(kind, dir, listed, &item.file, "", Tried::Remove, status, &answer.body, &format!("DELETE {url}"))),
            });
        }
        Err(e) => return Ok(unreadable(e)),
    };
    if as_noted(&metadata, item) {
        return Ok(Sent::Kept);
    }
    // Noted before it is read: a change made meanwhile is seen next time.
    let (size, mtime) = stamp(&metadata);
    let bytes = match read_item(&path) {
        Ok(bytes) => bytes,
        Err(e) => return Ok(unreadable(e)),
    };
    let hash = vdir::content_hash(&bytes);
    if hash == item.hash {
        // Unchanged, its size and time noted: not read next time.
        return Ok(if (size, mtime) == (item.size, item.mtime) { Sent::Kept } else { Sent::Agreed(ItemState { size, mtime, moved_over: false, ..item.clone() }) });
    }
    if item.hash.is_empty() || item.moved_over {
        // Never agreed: found there when sent as new; compared at the pull. Or a move taken back
        // over a change of its server's that this device set aside: compared at the pull too, and
        // kept there as any change made on both sides, never sent over it (review of f85f504, L3).
        refetch.insert(path_key(&url));
        return Ok(Sent::Kept);
    }
    if item.etag.is_empty() {
        // Sent before without its ETag said (its server changed what it stored, a meeting's
        // scheduling): never an empty If-Match, which sabre/dav takes as no condition at all,
        // so that a change made there meanwhile would be written over. The pull brings the
        // server's copy and its ETag first; this change goes at the next push (R3).
        refetch.insert(path_key(&url));
        return Ok(Sent::Kept);
    }
    let text = match String::from_utf8(bytes) {
        Ok(text) => own_form_of(kind, &path, text),
        Err(e) => return Ok(Sent::Refused(SyncError::Disk(format!("{}: {e}", path.display())))),
    };
    // What is kept is what is sent, its own form included.
    let hash = vdir::content_hash(text.as_bytes());
    // "Keep mine": over the version its server holds now, its ETag read first; none read, as last agreed.
    let etag = if mine { fetch(client, kind, &listed.url, std::slice::from_ref(&item.href))?.into_iter().map(|(_, etag, _)| etag).find(|e| !e.is_empty()).unwrap_or_else(|| item.etag.clone()) } else { item.etag.clone() };
    let answer = match client.send("PUT", &url, &[("If-Match", &etag), ("Content-Type", kind.media_type())], Some(&text)) {
        Ok(answer) => answer,
        Err(e) => return logged_wait(e, kind, dir, listed, &item.file, &text, Tried::Change, &format!("PUT {url}")),
    };
    Ok(match answer.status {
        200..=299 => {
            report.sent += 1;
            // Without an ETag, the server changed what it stored: it comes back at the pull.
            let etag = answer.etag.unwrap_or_default();
            if etag.is_empty() {
                refetch.insert(path_key(&url));
            }
            let sent = if etag.is_empty() { sent_hash(&text) } else { String::new() };
            Sent::Agreed(ItemState { etag, hash, size, mtime, sent, ..item.clone() })
        }
        // Changed on both sides: theirs comes back at the pull, and yours is set aside then.
        412 => {
            refetch.insert(path_key(&url));
            Sent::Kept
        }
        status if refused_for_good(status) => Sent::Answered(refusal(listed, &text, &format!("PUT {url}"), status, &answer.body), logged(kind, dir, listed, &item.file, &text, Tried::Change, status, &answer.body, &format!("PUT {url}"))),
        // Passing (5xx, 429, 507…): changed here still, sent again at the next sync.
        status => {
            report.passing += 1;
            Sent::Answered(SyncError::Server(format!("PUT {url}: {status}")), logged(kind, dir, listed, &item.file, &text, Tried::Change, status, &answer.body, &format!("PUT {url}")))
        }
    })
}

/// A new item on Google: no If-None-Match (it takes If-Match only), cards in
/// vCard 3.0, and a new contact by POST when its address book refuses the
/// PUT (RFC 5995). Where Google filed it (its Location) is where it is known;
/// what Google kept of it comes back at the pull.
fn create_on_google(client: &Client, kind: Kind, listed: &Listed, file: &str, href: &str, text: &str, refetch: &mut BTreeSet<String>) -> Result<ItemState, SyncError> {
    let sent = if kind == Kind::Contacts { sioul_core::contacts::as_vcard3(text) } else { text.to_string() };
    let mut answer = client.send("PUT", href, &[("Content-Type", kind.media_type())], Some(&sent))?;
    if kind == Kind::Contacts && matches!(answer.status, 403 | 405 | 409) {
        answer = client.send("POST", &listed.url, &[("Content-Type", kind.media_type())], Some(&sent))?;
    }
    if !(200..300).contains(&answer.status) {
        return Err(SyncError::Server(format!("PUT {href}: {}", answer.status)));
    }
    let at = answer.location.as_deref().map_or_else(|| path_key(href), |l| path_key(&absolute(&listed.url, l)));
    refetch.insert(at.clone());
    let etag = answer.etag.unwrap_or_default();
    let sent = if etag.is_empty() { sent_hash(text) } else { String::new() };
    Ok(ItemState { href: at, file: file.to_string(), etag, hash: vdir::content_hash(text.as_bytes()), sent, made: true, ..ItemState::default() })
}

/// A hash of an item's text as sent, without what a scheduling server
/// changes in what it stores (RFC 6638: SCHEDULE-STATUS added to its
/// people's lines, SCHEDULE-FORCE-SEND taken out once sent), its lines
/// unfolded and ended alike: the server's copy of a write it took without
/// saying its ETag hashes the same (`ItemState::sent`, R3).
fn sent_hash(text: &str) -> String {
    let lines: Vec<String> = sioul_core::lines::unfold(text)
        .into_iter()
        .map(|line| {
            if !matches!(sioul_core::lines::name(&line).as_str(), "ATTENDEE" | "ORGANIZER") {
                return line.trim_end().to_string();
            }
            // Split at its colon only when it is one: a malformed line (no colon) is its head alone.
            let value = sioul_core::lines::value(&line).to_string();
            let at = line.len().saturating_sub(value.len() + 1);
            let head = if line.as_bytes().get(at) == Some(&b':') { &line[..at] } else { line.as_str() };
            let (mut parts, mut quoted, mut start) = (Vec::new(), false, 0);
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
            let kept: Vec<&str> = parts.into_iter().filter(|p| !matches!(p.split('=').next().unwrap_or_default().trim().to_ascii_uppercase().as_str(), "SCHEDULE-STATUS" | "SCHEDULE-FORCE-SEND")).collect();
            format!("{}:{}", kept.join(";"), value.trim_end())
        })
        .filter(|line| !line.is_empty())
        .collect();
    vdir::content_hash(lines.join("\n").as_bytes())
}

/// A file name as a URL path segment.
fn url_segment(name: &str) -> String {
    name.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'@' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Your version of an item changed on both sides, kept where you can find it,
/// on a phone too: among this device's earlier versions (`history`, the part
/// `history::ACCOUNTS`, named by the item's place in the data folder), which
/// the window lists and puts back (Settings ▸ Your folder and sharing ▸ Show
/// earlier versions), sharing on or off. Until 10 October 2026 it went to
/// `$XDG_STATE_HOME/sioul/dav/conflicts`, out of reach on a phone. Not kept (a
/// full disk), the sync stops there: the server's version does not take its
/// place, and yours is never lost.
fn set_aside(path: &Path, mine: &[u8]) -> Result<PathBuf, SyncError> {
    let root = crate::history::root(&state_dir().join("share").join("memory.json"));
    let data = sioul_core::config::data_dir();
    let file = path.strip_prefix(&data).ok().map(|relative| format!("data/{}", relative.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"))).unwrap_or_else(|| format!("data/{}", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
    crate::history::keep_bytes(&root, crate::history::ACCOUNTS, &file, mine, jiff::Timestamp::now().as_millisecond()).map_err(SyncError::Disk)
}

/// An item's file, when it changed here since the server last agreed on it (or never did).
fn changed_here(path: &Path, item: &ItemState) -> Option<Vec<u8>> {
    if crate::files::metadata(path).is_ok_and(|m| as_noted(&m, item)) {
        return None;
    }
    read_item(path).ok().filter(|bytes| item.hash.is_empty() || vdir::content_hash(bytes) != item.hash)
}

/// Lines ended with CRLF, as items are written here (RFC 5545 §3.1, RFC 6350 §3.2).
fn crlf(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\n', "\r\n")
}

/// The lines a writer stamps by itself at each write (RFC 5545 §3.8.7,
/// §3.7.4; RFC 6350 §6.7.4): two copies that differ only by them say the same.
const SELF_STAMPED: [&str; 5] = ["DTSTAMP", "LAST-MODIFIED", "CREATED", "SEQUENCE", "REV"];

/// Whether two versions of an item say the same, however their lines end
/// and are folded, and whatever the stamps each writer put by itself
/// (`SELF_STAMPED`): two devices that made the same task (a UID derived the
/// same on both, as a resupply's) before either synced wrote the same thing,
/// and nothing is set aside nor said (data-loss brief 5). Every other line
/// is compared, unfolded, in its order: a real change is never hidden.
fn same_text(mine: &[u8], theirs: &str) -> bool {
    let (mine, theirs) = (crlf(&String::from_utf8_lossy(mine)), crlf(theirs));
    if mine.trim_end() == theirs.trim_end() {
        return true;
    }
    let said = |text: &str| -> Vec<String> {
        sioul_core::lines::unfold(text).into_iter().map(|l| l.trim_end().to_string()).filter(|l| !l.is_empty() && !SELF_STAMPED.contains(&sioul_core::lines::name(l).to_ascii_uppercase().as_str())).collect()
    };
    said(&mine) == said(&theirs)
}

/// Brings what changed there: by sync token, else by comparing ETags. The
/// state is kept after each batch, so a pull cut short loses one batch at
/// most; the sync token moves once everything came.
/// Brought until `until` at most (a turn among the account's collections):
/// whether all came, else the next turn goes on from what was kept.
#[allow(clippy::too_many_arguments)]
fn pull(client: &Client, dir: &Path, listed: &Listed, state: &mut State, state_path: &Path, refetch: &BTreeSet<String>, report: &mut Report, until: Option<Instant>) -> Result<bool, SyncError> {
    // When it began: once it goes through whole, what follows an appointment knows its copy is current (`moves`).
    let began = jiff::Timestamp::now().as_second();
    let key = |href: &str| path_key(&absolute(&listed.url, href));
    let by_href: BTreeMap<String, usize> = state.items.iter().enumerate().map(|(i, item)| (key(&item.href), i)).collect();
    let (changed, gone, token) = match state.sync_token.clone().and_then(|token| changes_since(client, &listed.url, &token).ok().flatten()) {
        Some(found) => found,
        None => everything(client, &listed.url, state, &by_href)?,
    };
    // Gone there: gone here. Changed here meanwhile (an edit saved during the
    // sync, or one the server refused), yours is set aside first.
    let gone: BTreeSet<String> = gone.iter().map(|h| key(h)).collect();
    let mut i = 0;
    while i < state.items.len() {
        if !gone.contains(&key(&state.items[i].href)) {
            i += 1;
            continue;
        }
        let path = dir.join(&state.items[i].file);
        if let Some(mine) = changed_here(&path, &state.items[i]) {
            report.conflicts.push(set_aside(&path, &mine)?);
        }
        let _ = crate::files::remove_file(&path);
        state.items.remove(i);
        report.removed += 1;
    }
    // Each item's ETag as the listing says it: what a fetch that says none takes (R4-D).
    let listed_etags: BTreeMap<String, String> = changed.iter().filter_map(|(href, etag)| etag.clone().filter(|e| !e.is_empty()).map(|e| (key(href), e))).collect();
    // Changed there, or to read again after a send.
    let known: BTreeMap<String, usize> = state.items.iter().enumerate().map(|(i, item)| (key(&item.href), i)).collect();
    let mut wanted: BTreeMap<String, String> = changed
        .into_iter()
        .filter_map(|(href, etag)| {
            let at = key(&href);
            let stale = known.get(&at).is_none_or(|&i| etag.as_deref().is_none_or(|e| e != state.items[i].etag));
            (stale || refetch.contains(&at)).then_some((at, href))
        })
        .collect();
    for at in refetch {
        if let Some(&i) = known.get(at) {
            wanted.entry(at.clone()).or_insert_with(|| state.items[i].href.clone());
        }
    }
    let hrefs: Vec<String> = wanted.into_values().collect();
    let mut at = 0;
    while at < hrefs.len() {
        // As many as the last answers allow (`pace`): fewer on a slow line, 50 again once it is quick.
        let batch = &hrefs[at..(at + batch_of(&listed.url)).min(hrefs.len())];
        let started = Instant::now();
        let fetched = fetch(client, listed.kind, &listed.url, batch);
        match &fetched {
            Ok(_) => pace(&listed.url, Some(started.elapsed())),
            Err(SyncError::Network(_)) => pace(&listed.url, None),
            Err(_) => {}
        }
        for (href, etag, data) in fetched? {
            // A server whose fetch says no ETag: the listing's, else an edit here could never go.
            let etag = if etag.is_empty() { listed_etags.get(&key(&href)).cloned().unwrap_or_default() } else { etag };
            store(dir, listed.kind, state, &listed.url, (&href, &etag, &data), report)?;
        }
        // A list nobody else sees: everything in it is the person's own (review 30 R30-5).
        state.mark_alone(&dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
        // Kept as it goes: cut short, the next sync goes on from here.
        state.save(state_path).map_err(SyncError::Disk)?;
        at += batch.len();
        // Its turn over: the others have theirs, then it goes on (no sync token kept before all came).
        if at < hrefs.len() && until.is_some_and(|until| Instant::now() >= until) {
            return Ok(false);
        }
    }
    state.sync_token = token.or_else(|| listed.sync_token.clone());
    state.pulled = Some(began);
    Ok(true)
}

/// RFC 6578: what changed since `token`: (changed with their ETags, gone, the new token).
/// None when the server has forgotten the token or does not keep them.
#[allow(clippy::type_complexity)]
fn changes_since(client: &Client, url: &str, token: &str) -> Result<Option<(Vec<(String, Option<String>)>, Vec<String>, Option<String>)>, SyncError> {
    let body = format!(
        r#"<?xml version="1.0" encoding="utf-8"?><d:sync-collection xmlns:d="DAV:"><d:sync-token>{}</d:sync-token><d:sync-level>1</d:sync-level><d:prop><d:getetag/></d:prop></d:sync-collection>"#,
        xml_escape(token)
    );
    let answer = client.send("REPORT", url, &[("Depth", "0"), ("Content-Type", "application/xml; charset=utf-8")], Some(&body))?;
    if answer.status != 207 {
        return Ok(None);
    }
    let (responses, new_token) = multistatus(&answer.body)?;
    let collection = path_key(url);
    let mut changed = Vec::new();
    let mut gone = Vec::new();
    for response in responses.into_iter().filter(|r| path_key(&absolute(url, &r.href)) != collection) {
        if response.status == Some(404) {
            gone.push(response.href);
        } else {
            changed.push((response.href.clone(), response.text(DAV, "getetag")));
        }
    }
    Ok(Some((changed, gone, new_token)))
}

/// Every item's ETag, compared with what is known: (changed, gone, no token).
#[allow(clippy::type_complexity)]
fn everything(client: &Client, url: &str, state: &State, known: &BTreeMap<String, usize>) -> Result<(Vec<(String, Option<String>)>, Vec<String>, Option<String>), SyncError> {
    let responses = client.propfind(url, "1", "<d:getetag/><d:resourcetype/>")?;
    let collection = path_key(url);
    let items: Vec<&Response> = responses.iter().filter(|r| path_key(&absolute(url, &r.href)) != collection && !r.is(DAV, "collection")).collect();
    let present: BTreeSet<String> = items.iter().map(|r| path_key(&absolute(url, &r.href))).collect();
    let changed = items.iter().map(|r| (r.href.clone(), r.text(DAV, "getetag"))).collect();
    let gone = known.keys().filter(|k| !present.contains(*k)).filter_map(|k| known.get(k).map(|&i| state.items[i].href.clone())).collect();
    Ok((changed, gone, None))
}

/// Text made safe in XML, between tags and between quotes (a component's `name="…"`).
pub(crate) fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Items by their addresses, with their ETags: a multiget, else one GET each.
fn fetch(client: &Client, kind: Kind, url: &str, hrefs: &[String]) -> Result<Vec<(String, String, String)>, SyncError> {
    if hrefs.is_empty() {
        return Ok(Vec::new());
    }
    let (root, ns, data) = match kind {
        Kind::Calendars => ("c:calendar-multiget", CALDAV, "calendar-data"),
        Kind::Contacts => ("a:addressbook-multiget", CARDDAV, "address-data"),
    };
    let prefix = if kind == Kind::Calendars { "c" } else { "a" };
    let list: String = hrefs.iter().map(|h| format!("<d:href>{}</d:href>", xml_escape(h))).collect();
    let body = format!(
        r#"<?xml version="1.0" encoding="utf-8"?><{root} xmlns:d="DAV:" xmlns:c="{CALDAV}" xmlns:a="{CARDDAV}"><d:prop><d:getetag/><{prefix}:{data}/></d:prop>{list}</{root}>"#
    );
    let answer = client.send("REPORT", url, &[("Depth", "1"), ("Content-Type", "application/xml; charset=utf-8")], Some(&body))?;
    if answer.status == 207 {
        let (responses, _) = multistatus(&answer.body)?;
        let found: Vec<(String, String, String)> = responses
            .iter()
            .filter_map(|r| Some((r.href.clone(), r.text(DAV, "getetag").unwrap_or_default(), r.prop(ns, data).map(|p| p.text.clone()).filter(|t| !t.trim().is_empty())?)))
            .collect();
        if !found.is_empty() || hrefs.is_empty() {
            return Ok(found);
        }
    }
    // Some servers answer multigets poorly: one GET each.
    let mut found = Vec::new();
    for href in hrefs {
        let answer = client.send("GET", &absolute(url, href), &[], None)?;
        if answer.status / 100 == 2 {
            found.push((href.clone(), answer.etag.unwrap_or_default(), answer.body));
        }
    }
    Ok(found)
}

/// Writes an item brought from the server (href, ETag, text). Your version,
/// changed here since the server last agreed on it (or never agreed), is set
/// aside first, unless it is the same. A task or an event changed on both
/// sides by the ticks of its notes' checklist alone (two devices ticking
/// different items) is merged instead, every tick kept, and the merge goes
/// back to the server at the next sync (`checklist::merge_calendar`,
/// docs/tasks.md, "Checklists"): nothing is set aside, no tick is lost.
/// With the version both last agreed on, two people's changes to different
/// lines of one thing merge too (`linemerge`, docs/tasks.md, "Two people,
/// one thing"); never a repeat, never a meeting with others.
fn store(dir: &Path, kind: Kind, state: &mut State, url: &str, (href, etag, data): (&str, &str, &str), report: &mut Report) -> Result<(), SyncError> {
    let key = path_key(&absolute(url, href));
    let position = state.items.iter().position(|i| path_key(&absolute(url, &i.href)) == key);
    let file = match position {
        Some(i) => state.items[i].file.clone(),
        None => file_name(href, kind.extension(), &state.items.iter().map(|i| i.file.clone()).chain(local_files(dir, kind)).collect()),
    };
    let path = dir.join(&file);
    // Your addresses, read only where a meeting is looked at.
    let own = || sioul_core::agenda::own_addresses();
    // The server's copy of a write it took without saying its ETag (`ItemState::sent`): a change
    // or a deletion made here since is no conflict. It stays, and goes at the next push over
    // this copy, its ETag known now (third review of the organizer's door, R3). A meeting you
    // organize was changed on a view older than that copy, what its guests were told: a force
    // its server sent already goes; a change it would not tell a guest, or an older version of
    // their times (an Undo while its write was sent), is set aside for that copy, as any change
    // made on both sides (`organizer::kept_over_its_server`; review of round 4, R4-A, R4-G).
    if let Some(i) = position
        && !state.items[i].sent.is_empty()
        && sent_hash(data) == state.items[i].sent
    {
        // None: as agreed; Some(None): deleted here; Some(Some(text)): changed here.
        let here: Option<Option<String>> = if path.present() { changed_here(&path, &state.items[i]).map(|bytes| Some(String::from_utf8_lossy(&bytes).into_owned())) } else { Some(None) };
        let kept: Option<Option<String>> = match &here {
            None => None,
            Some(Some(mine)) if kind == Kind::Calendars && sioul_core::agenda::organized_meeting_at(&path, mine, &own()) => sioul_core::organizer::kept_over_its_server(data, mine, server_tells(dir, state.owned, data, mine)).map(Some),
            Some(mine) => Some(mine.clone()),
        };
        if let Some(kept) = kept {
            if let (Some(Some(mine)), Some(kept)) = (&here, &kept)
                && kept != mine
            {
                vdir::store_item(&path, kept).map_err(SyncError::Disk)?;
            }
            state.items[i] = ItemState { href: href.to_string(), file, etag: etag.to_string(), hash: vdir::content_hash(crlf(data).as_bytes()), made: state.items[i].made, ..ItemState::default() };
            return Ok(());
        }
    }
    // Moved here, its old copy changed there before its deletion went: never in both calendars.
    // The move holds, the server's change is kept among the earlier versions and said once, and
    // the state takes the new ETag, so that the deletion goes once the new copy is there (R4-F).
    let mut gave_way = false;
    if let Some(i) = position.filter(|_| !path.present())
        && let Some(new) = vdir::moved_away(&path)
    {
        let hash = vdir::content_hash(crlf(data).as_bytes());
        let meeting = kind == Kind::Calendars && sioul_core::agenda::meeting_with_others(data, &own());
        if !meeting {
            let changed = hash != state.items[i].hash && !read_item(&new).is_ok_and(|mine| same_text(&mine, data));
            // A card someone changed there before its move reached its server (review F16):
            // both kept, never one taken off the server. Its old copy back in its old book as
            // its server holds it, the moved one in its new book; said once.
            if changed && kind == Kind::Contacts {
                vdir::store_item(&path, &crlf(data)).map_err(SyncError::Disk)?;
                vdir::deletion_done(&path);
                report.kept_both.push((kind_word(kind, data).to_string(), title_of(kind, data)));
                state.items[i] = ItemState { href: href.to_string(), file, etag: etag.to_string(), hash, made: state.items[i].made, ..ItemState::default() };
                report.received += 1;
                report.brought.insert(path.clone());
                return Ok(());
            }
            if changed {
                set_aside(&path, data.as_bytes())?;
                report.moved_changed.push((kind_word(kind, data).to_string(), title_of(kind, data)));
            }
            // Kept aside, here or since: the move taken back meets it (`ItemState::moved_over`).
            let moved_over = changed || (state.items[i].moved_over && hash == state.items[i].hash);
            state.items[i] = ItemState { href: href.to_string(), file, etag: etag.to_string(), hash, moved_over, made: state.items[i].made, ..ItemState::default() };
            return Ok(());
        }
        // It became a meeting with others there: its deletion would cancel it for its guests, which
        // no act of yours asked. The move gives way: your moved copy set aside, the meeting back.
        // Its new copy a meeting too (or anything else the one rule refuses to take out): neither
        // goes unasked. Both stay, said once, the choice yours; nothing set aside for it, and the
        // rest of this calendar goes on (review of f85f504, M7).
        if sioul_core::agenda::guard(&new, sioul_core::agenda::Change::Delete).is_ok() {
            let mine = read_item(&new).map_err(|e| SyncError::Disk(format!("{}: {e}", new.display())))?;
            report.conflicts.push(set_aside(&new, &mine)?);
            vdir::remove_item(&new).map_err(SyncError::Disk)?;
        } else {
            report.moved_both.push((kind_word(kind, data).to_string(), title_of(kind, data)));
        }
        vdir::deletion_done(&path);
        gave_way = true;
    }
    // Deleted here, changed there before the deletion reached it (its DELETE refused, 412, or
    // the file deleted while this sync ran): the server's version comes back, said once (R8).
    // Never one moved or made another here, whose old copy waits for the new one (F6).
    let undeleted = !gave_way && position.is_some() && !path.present() && vdir::deletion_waits_for(&path).is_none();
    let mut merged: Option<String> = None;
    let mut again: Option<String> = None;
    if let Some(i) = position
        && let Some(mine) = changed_here(&path, &state.items[i])
        && !same_text(&mine, data)
    {
        // The merge goes to the server at the next sync: only where the one rule of
        // every event's writer lets it (`agenda::may_change`): never into a meeting
        // with others, whose server would tell every guest, nor a calendar you only
        // read; there, yours is set aside as any item changed on both sides.
        // Merged from the version both last agreed on, when this device kept it before its change
        // (`vdir::synced_base`): a box unticked here stays unticked; where both changed the same
        // thing, the newer wins and the other side's version is kept among the earlier versions.
        let base = vdir::synced_base(&state.items[i].hash);
        let three = if kind == Kind::Calendars { std::str::from_utf8(&mine).ok().and_then(|mine| sioul_core::checklist::merge_calendar_from(base.as_deref(), mine, data)) } else { None };
        let three = three.filter(|(merged, _)| sioul_core::agenda::may_change(data, state.read_only, &sioul_core::agenda::own_addresses(), sioul_core::agenda::Change::Write(merged)).is_ok());
        if let Some((_, lost)) = &three {
            match lost {
                sioul_core::checklist::Lost::Mine => report.conflicts.push(set_aside(&path, &mine)?),
                // Yours won where both changed: the server's kept quietly, nothing of yours to put back.
                sioul_core::checklist::Lost::Theirs => {
                    set_aside(&path, data.as_bytes())?;
                }
                sioul_core::checklist::Lost::Nothing => {}
            }
        }
        merged = three.map(|(merged, _)| merged);
        if merged.is_none() {
            report.conflicts.push(set_aside(&path, &mine)?);
            // Its type changed here and its server's version holds the other: said by name (R25-3).
            if kind == Kind::Calendars && kind_word(kind, &String::from_utf8_lossy(&mine)) != kind_word(kind, data) {
                report.type_back.push((kind_word(kind, data).to_string(), title_of(kind, data)));
            }
            // A meeting you organize: what each guest still needs to hear, from the server's
            // version (review of 1e8551e, F10; its second review, N3); those a cancellation of
            // yours reached told again, one version past it, as a refused deletion does.
            if kind == Kind::Calendars
                && let Some(mine) = std::str::from_utf8(&mine).ok()
            {
                let heard = cancellation_heard(dir, state.owned, mine, data, &own());
                if let Some(mut said) = set_aside_meeting(dir, state.owned, mine, data, &own(), &heard) {
                    if !heard.is_empty()
                        && let Some((reinvited, later)) = invited_again(dir, data, heard_past(mine), heard, &drafts_config())
                    {
                        said.reinvited = reinvited;
                        again = Some(later);
                    }
                    report.meetings.push(said);
                }
            }
        }
    }
    // Changed there alone, by a program that wrote it from its own model and dropped Sioul's lines:
    // put back over its change, and sent at the next sync (`interop::put_back`). Never in a meeting
    // with others, nor a calendar you only read (`agenda::may_change`).
    if kind == Kind::Calendars
        && let Some(i) = position
        && !state.items[i].hash.is_empty()
        && let Ok(ours) = read_text(&path)
        && vdir::content_hash(ours.as_bytes()) == state.items[i].hash
        && let Some(whole) = sioul_core::interop::put_back(&ours, data)
        && !sioul_core::agenda::with_others(data)
        && sioul_core::agenda::may_change(data, state.read_only, &own(), sioul_core::agenda::Change::Write(&whole)).is_ok()
    {
        merged = Some(whole);
    }
    // Its deletion refused: a meeting you organize said with its cancellations in your Drafts
    // withdrawn while its guests are still asked there, and, for those its cancellation reached,
    // the meeting one SEQUENCE past it and an invitation drafted (`refused_deletion`); anything
    // else by its title, or its kind when it has none (review of round 4, R8-told, R4-B).
    if undeleted {
        match (kind == Kind::Calendars).then(|| refused_deletion(dir, state.owned, data, &own(), &drafts_config())).flatten() {
            Some((said, later)) => {
                report.meetings.push(said);
                again = later;
            }
            None => report.undeleted.push((kind_word(kind, data).to_string(), title_of(kind, data))),
        }
    }
    let text = crlf(data);
    // The server's as it came: what it holds now. A merge or a later version differs from it, so
    // the next sync sends it.
    let hash = vdir::content_hash(text.as_bytes());
    // A merge written: the server's version is what both now agree on, so it is the base of the
    // next merge, two people editing one thing in a row (review 26 R26-6).
    if merged.is_some() {
        vdir::keep_text_base(text.as_bytes());
    }
    let written = again.or(merged).map_or(text, |later| crlf(&later));
    // The server's copy, or the merge the rule let through: written as it is (`vdir::store_item`).
    vdir::store_item(&path, &written).map_err(SyncError::Disk)?;
    // A cancellation drafted here that this version no longer stands for: its story is over.
    if kind == Kind::Calendars {
        sioul_core::organizer::cancellations_settled(&written);
    }
    // Written now, its time not trusted yet (`SETTLED`): read once at the next sync.
    // Who made it is kept through the server's changes (review 29 R29-3).
    let item = ItemState { href: href.to_string(), file, etag: etag.to_string(), hash, made: position.is_some_and(|i| state.items[i].made), ..ItemState::default() };
    match position {
        Some(i) => state.items[i] = item,
        None => state.items.push(item),
    }
    report.received += 1;
    report.brought.insert(path);
    Ok(())
}

/// Whether the server of the calendar at `dir` tells a meeting's guests not
/// left to you (`owned`: the calendar is yours there; its organizer, from
/// `theirs` else `mine`, an address it schedules for): RFC 6638's
/// automatic scheduling, as `organized::server_for` says `Teller::Server`.
fn server_tells(dir: &Path, owned: Option<bool>, theirs: &str, mine: &str) -> bool {
    let account = dir.parent().and_then(Path::file_name).map(|a| a.to_string_lossy().to_string()).unwrap_or_default();
    let organizer = sioul_core::organizer::organizer_of(theirs).or_else(|| sioul_core::organizer::organizer_of(mine)).map(|o| o.address).unwrap_or_default();
    owned == Some(true) && crate::scheduling::schedules_for(&account, &organizer)
}

/// What kind of item a text is, as a sentence says it when it has no title:
/// "contact", "task" or "event".
fn kind_word(kind: Kind, text: &str) -> &'static str {
    match kind {
        Kind::Contacts => "contact",
        Kind::Calendars if sioul_core::lines::unfold(text).iter().any(|l| sioul_core::lines::name(l) == "BEGIN" && sioul_core::lines::value(l).trim().eq_ignore_ascii_case("VTODO")) => "task",
        Kind::Calendars => "event",
    }
}

/// An item's title, as a sentence says it: a card's name (FN), an event's
/// or a task's SUMMARY; "" when it has none (`kind_word` says it then).
fn title_of(kind: Kind, text: &str) -> String {
    match kind {
        Kind::Contacts => sioul_core::lines::unfold(text).iter().find(|l| sioul_core::lines::name(l) == "FN").map(|l| sioul_core::lines::unescape(sioul_core::lines::value(l).trim())).unwrap_or_default(),
        Kind::Calendars => summary_of(text),
    }
}

#[cfg(test)]
thread_local! {
    /// The accounts a sync's drafts go out from, for one test's thread alone:
    /// the tests beside it read no configuration.
    static DRAFTS_CONFIG_HERE: std::cell::RefCell<Option<sioul_core::config::Config>> = const { std::cell::RefCell::new(None) };
}

/// The configuration the drafts a sync makes go out by (`sending_account`).
fn drafts_config() -> sioul_core::config::Config {
    #[cfg(test)]
    if let Some(config) = DRAFTS_CONFIG_HERE.with(|here| here.borrow().clone()) {
        return config;
    }
    sioul_core::config::Config::load(&sioul_core::config::default_path()).unwrap_or_default()
}

/// The account a draft for a meeting of the calendar at `dir` goes out from:
/// that calendar's account when it sends mail, else the
/// one of the organizer's address, else the first that sends mail (as
/// `organized::sending_account`).
fn sending_account(config: &sioul_core::config::Config, dir: &Path, organizer: &str) -> Option<String> {
    let account = dir.parent().and_then(Path::file_name).map(|a| a.to_string_lossy().to_string()).unwrap_or_default();
    config
        .accounts
        .iter()
        .find(|a| a.id == account && a.syncs())
        .or_else(|| config.accounts.iter().find(|a| a.syncs() && a.address.as_deref().is_some_and(|x| x.trim().eq_ignore_ascii_case(organizer.trim()))))
        .or_else(|| config.accounts.iter().find(|a| a.syncs()))
        .map(|a| a.id.clone())
}

/// A meeting you organize whose deletion its server refused (412: it
/// changed there first; `store`, R8), `theirs` being its server's version,
/// back here: its cancellations in your Drafts withdrawn while its guests
/// are still asked there (`set_aside_meeting`). The guests your drafts tell
/// whose cancellation, drafted here (`organizer::cancellation_notes`: the
/// deletion, or the status before it), is no longer in Drafts heard it: as the
/// door's own Undo of a deletion does (`organized::undelete`), the meeting
/// comes back one SEQUENCE past that cancellation, whatever the server's
/// version holds (`organizer::told_past`, the text written here and sent at
/// the next push, a change its server sends nobody) and an invitation of it is
/// drafted for them alone, said (`MeetingSetAside::reinvited`; review of
/// round 4, R8-told; review of f85f504, M3, M4, M5). None for anything but a
/// meeting you organize.
fn refused_deletion(dir: &Path, owned: Option<bool>, theirs: &str, own: &[String], config: &sioul_core::config::Config) -> Option<(MeetingSetAside, Option<String>)> {
    use sioul_core::organizer::{self, Guest, Sender};
    if !sioul_core::agenda::organized_meeting_at(&dir.join("item.ics"), theirs, own) {
        return None;
    }
    let tells = server_tells(dir, owned, theirs, theirs);
    let drafted: Vec<Guest> = organizer::every_guest(theirs).into_iter().filter(|g| !(tells && organizer::teller(theirs, &g.address, Sender::Server) == Sender::Server)).collect();
    let uid = sioul_core::meeting_lines::uid_of(theirs);
    let notes: Vec<organizer::CancelNote> = organizer::cancellation_notes(&uid).into_iter().filter(|n| n.time.is_none()).collect();
    // Looked at before the withdrawn ones are taken out of Drafts.
    let pending = organizer::unsent_cancellations(&uid, own);
    let waits = |address: &str| pending.iter().any(|p| p.to.iter().any(|t| t.trim().eq_ignore_ascii_case(address.trim())));
    let cancelled = sioul_core::lines::unfold(theirs).iter().any(|l| sioul_core::lines::name(l) == "STATUS" && sioul_core::lines::value(l).trim().eq_ignore_ascii_case("CANCELLED"));
    let heard: Vec<Guest> = if cancelled { Vec::new() } else { drafted.into_iter().filter(|g| !waits(&g.address) && notes.iter().any(|n| n.to.iter().any(|t| t.trim().eq_ignore_ascii_case(g.address.trim())))).collect() };
    let mut said = MeetingSetAside { deleted: true, ..set_aside_meeting(dir, owned, theirs, theirs, own, &heard)? };
    if heard.is_empty() {
        return Some((said, None));
    }
    let past = notes.iter().map(|n| n.sequence).max().unwrap_or(0);
    let Some((reinvited, later)) = invited_again(dir, theirs, past, heard, config) else { return Some((said, None)) };
    said.reinvited = reinvited;
    Some((said, Some(later)))
}

/// The highest SEQUENCE a guest may have heard of `mine`, set aside for its
/// server's version: its own, and each cancellation drafted here
/// (`organizer::cancellation_notes`).
fn heard_past(mine: &str) -> i64 {
    use sioul_core::organizer;
    let noted = organizer::cancellation_notes(&sioul_core::meeting_lines::uid_of(mine)).into_iter().map(|n| n.sequence).max().unwrap_or(0);
    organizer::top_sequence(mine).max(noted)
}

/// `theirs`, one SEQUENCE past a cancellation that reached `heard` and past
/// `past`, the highest they may have heard (`organizer::told_past`; review of
/// f85f504, M4: one at a lower SEQUENCE their programs ignore), and an
/// invitation of it drafted for them: as the sentence names them, and that
/// text, written here and sent at the next push, a change its server sends
/// nobody. The one place a guest it reached is told from (M3). None when
/// nobody was invited: no account to send from, no draft saved.
fn invited_again(dir: &Path, theirs: &str, past: i64, heard: Vec<sioul_core::organizer::Guest>, config: &sioul_core::config::Config) -> Option<(Vec<String>, String)> {
    use sioul_core::organizer::{self, Guest};
    let again = organizer::told_past(theirs, past)?;
    let organizer = organizer::organizer_of(&again).map(|o| o.address).unwrap_or_default();
    let account = sending_account(config, dir, &organizer)?;
    let tr = sioul_core::agenda::translator();
    // The series' guests its whole invitation; those of some times alone, those times.
    let series = organizer::guests_of(&again);
    let (whole, apart): (Vec<Guest>, Vec<Guest>) = heard.into_iter().partition(|g| series.iter().any(|s| s.address.eq_ignore_ascii_case(&g.address)));
    let addresses: Vec<String> = apart.iter().map(|g| g.address.clone()).collect();
    let mut reinvited = Vec::new();
    for (to, ics) in [(whole, organizer::request(&again)), (apart, organizer::request_for(&again, &addresses))] {
        let Some(ics) = ics.filter(|_| !to.is_empty()) else { continue };
        let draft = organizer::draft(&account, &to, &again, ics, false, &tr);
        if sioul_core::compose::Draft::by_id(&draft.id).is_some() || draft.save().is_ok() {
            reinvited.extend(to.iter().map(Guest::said));
        }
    }
    (!reinvited.is_empty()).then_some((reinvited, again))
}

/// A meeting you organize about to be set aside for its server's version
/// (`store`), your version having cancelled it, or left out a time of it, that
/// the server's holds: those of its guests your drafts tell whom that
/// cancellation, drafted on this device, reached
/// (`organizer::cancellations_heard`), told again once its withdrawn messages
/// are out of Drafts (`invited_again`), as a refused deletion tells them.
/// Looked at before those are taken out.
fn cancellation_heard(dir: &Path, owned: Option<bool>, mine: &str, theirs: &str, own: &[String]) -> Vec<sioul_core::organizer::Guest> {
    use sioul_core::organizer::{self, Sender};
    if !sioul_core::agenda::organized_meeting_at(&dir.join("item.ics"), mine, own) {
        return Vec::new();
    }
    let tells = server_tells(dir, owned, theirs, mine);
    let drafted: Vec<organizer::Guest> = organizer::every_guest(theirs).into_iter().filter(|g| !(tells && organizer::teller(theirs, &g.address, Sender::Server) == Sender::Server)).collect();
    let uid = sioul_core::meeting_lines::uid_of(mine);
    organizer::cancellations_heard(mine, theirs, &organizer::cancellation_notes(&uid), &organizer::pending_of(&uid, own), &drafted)
}

/// A meeting you organize whose version here (`mine`) was set aside for
/// its server's (`theirs`, `store`), in the calendar at `dir` (`owned`: the
/// calendar is yours there): what each of its guests still needs to hear,
/// worked out from `theirs` (`organizer::reconcile`; second review of the
/// organizer's door, N3). Its unsent messages (invitations and cancellations
/// of its UID in your Drafts) that still say what a guest needs stay; those
/// that said your change are taken out; a guest who still needs the
/// server's version and whose message went gets an invitation of it,
/// drafted from the same account. The guests its server tells are named
/// (N8): it never had your change. None for anything else (someone else's
/// meeting; a child's event, whose invitation its own upkeep follows).
/// `own`: your addresses. For a deletion its server refused (`store`, R8),
/// `mine` is `theirs`: the cancellations in Drafts are withdrawn while its
/// guests are still asked there. `heard`: those a cancellation reached, whom
/// `invited_again` tells: never a message from here too (`organizer::reconcile`).
fn set_aside_meeting(dir: &Path, owned: Option<bool>, mine: &str, theirs: &str, own: &[String], heard: &[sioul_core::organizer::Guest]) -> Option<MeetingSetAside> {
    use sioul_core::{lines, organizer};
    if !sioul_core::agenda::organized_meeting_at(&dir.join("item.ics"), mine, own) {
        return None;
    }
    let source = lines::unfold(mine);
    let uid = source.iter().find(|l| lines::name(l) == "UID").map(|l| lines::value(l).trim().to_string()).filter(|u| !u.is_empty())?;
    let server_tells = server_tells(dir, owned, theirs, mine);
    let pending = organizer::pending_of(&uid, own);
    let got = organizer::reconcile(theirs, &pending, server_tells, heard);
    let drafts: Vec<sioul_core::compose::Draft> = pending.iter().filter_map(|p| sioul_core::compose::Draft::by_id(&p.id)).collect();
    // The account the invitation goes out from: the one its withdrawn message would have gone from.
    let from = drafts.iter().find(|d| got.withdraw.contains(&d.id)).or(drafts.first()).map(|d| d.account.clone());
    for draft in drafts.iter().filter(|d| got.withdraw.contains(&d.id)) {
        draft.discard();
    }
    let mut invited: Vec<String> = Vec::new();
    if let Some(account) = from.filter(|_| !got.invite.is_empty()) {
        let tr = sioul_core::agenda::translator();
        // The series' guests get its invitation whole; one asked to some times alone, those times.
        let series = organizer::guests_of(theirs);
        let (whole, apart): (Vec<organizer::Guest>, Vec<organizer::Guest>) = got.invite.iter().cloned().partition(|g| series.iter().any(|s| s.address.eq_ignore_ascii_case(&g.address)));
        let addresses: Vec<String> = apart.iter().map(|g| g.address.clone()).collect();
        for (to, ics) in [(whole, organizer::request(theirs)), (apart, organizer::request_for(theirs, &addresses))] {
            let Some(ics) = ics.filter(|_| !to.is_empty()) else { continue };
            let draft = organizer::draft(&account, &to, theirs, ics, false, &tr);
            // The same version for the same guests already in Drafts (another device drafted it,
            // the sharing brought it): never a second one (R5).
            if sioul_core::compose::Draft::by_id(&draft.id).is_some() || draft.save().is_ok() {
                invited.extend(to.iter().map(organizer::Guest::said));
            }
        }
    }
    let summary = source.iter().find(|l| lines::name(l) == "SUMMARY").map(|l| lines::unescape(lines::value(l).trim())).unwrap_or_default();
    Some(MeetingSetAside { summary, withdrawn: got.withdraw.len(), invited, served: got.served.iter().map(organizer::Guest::said).collect(), deleted: false, reinvited: Vec::new() })
}

/// Tests the login and finds where the account's contacts and calendars are.
pub fn test(address: &str, login: &str, password: &str, given: Option<&str>, mail_host: Option<&str>) -> Result<Homes, SyncError> {
    discover(&Client::by_person(login, password), address, given, mail_host)
}

/// Finds a Google account's calendars and contacts, once signed in.
pub fn test_google(address: &str) -> Result<Homes, SyncError> {
    discover(&Client::google(address)?, address, None, None)
}

/// Servers on this computer, for this crate's tests: a small HTTP/1.1 server,
/// a CalDAV server in memory on it with faults to inject, and the home the
/// tests write in.
#[cfg(test)]
pub(crate) mod stand_in {
    use std::collections::{BTreeMap, BTreeSet};
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
    use std::time::Duration;

    /// The tests' home: the XDG folders point into it, set once, before any
    /// test reading them goes on (each asks for the home first, and waits here
    /// while it is made): a test that writes in Sioul's folders and reads them
    /// again without asking for it could find them moved in between. Each test
    /// syncs an account of its own, so they run side by side.
    pub(crate) fn home() -> &'static Path {
        static HOME: OnceLock<PathBuf> = OnceLock::new();
        HOME.get_or_init(|| {
            forget_old_homes();
            let root = std::env::temp_dir().join(format!("sioul-sync-tests-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            for (variable, folder) in [("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"), ("XDG_STATE_HOME", "state"), ("XDG_CACHE_HOME", "cache")] {
                let dir = root.join(folder);
                // Marked as made for tests: the guard accepts no other (review of 1b6795e, M10).
                sioul_core::config::mark_stand_in(&dir).unwrap();
                // SAFETY: set once, inside this initialiser, before any test
                // that reads these folders goes on (see above).
                unsafe { std::env::set_var(variable, &dir) };
            }
            root
        })
    }

    /// The homes of earlier runs, gone: those whose run is over (no such
    /// process, where that can be told), or an hour old; a run going on beside
    /// this one keeps its own.
    fn forget_old_homes() {
        let hour_ago = std::time::SystemTime::now() - Duration::from_secs(3600);
        for entry in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().filter_map(Result::ok) {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(process) = name.strip_prefix("sioul-sync-tests-") else { continue };
            let over = cfg!(target_os = "linux") && !Path::new("/proc").join(process).exists();
            let old = entry.metadata().and_then(|m| m.modified()).is_ok_and(|t| t < hour_ago);
            if over || old {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }

    /// A request, as read.
    pub(crate) struct Request {
        pub method: String,
        /// Its path, as sent.
        pub path: String,
        headers: Vec<(String, String)>,
        pub body: String,
    }

    impl Request {
        pub fn header(&self, name: &str) -> Option<&str> {
            self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
        }
    }

    pub(crate) struct Reply {
        pub status: u16,
        pub headers: Vec<(&'static str, String)>,
        pub body: String,
    }

    impl Reply {
        pub fn new(status: u16, body: impl Into<String>) -> Reply {
            Reply { status, headers: Vec::new(), body: body.into() }
        }
    }

    /// How a server misbehaves, for one request.
    #[derive(Debug, Clone, Copy)]
    pub(crate) enum Fault {
        /// Answers this status, doing nothing.
        Status(u16),
        /// Answers this status (429, 503) with `Retry-After` in seconds when
        /// given, doing nothing: a server asking to wait.
        Busy(u16, Option<u64>),
        /// Closes the connection, doing nothing: the network dropped.
        Drop,
        /// Does it, then closes without answering: the answer was lost.
        Lost,
        /// Waits this long, then does it.
        Late(Duration),
        /// Does it, and sends the answer's body in pieces over this long.
        Trickle(Duration),
    }

    /// A stand-in: how it misbehaves for a request, if at all, and its answer, the request done.
    pub(crate) trait Server: Send + Sync + 'static {
        fn misbehaves(&self, request: &Request) -> Option<Fault>;
        fn answer(&self, request: &Request) -> Reply;
    }

    /// Serves on 127.0.0.1 until the tests end, a thread and a request per
    /// connection. Its address: "http://127.0.0.1:port".
    pub(crate) fn serve(server: Arc<dyn Server>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        sioul_core::thread_names::spawn_named("dav", move || {
            for stream in listener.incoming().filter_map(Result::ok) {
                let server = Arc::clone(&server);
                sioul_core::thread_names::spawn_named("dav", move || exchange(stream, server.as_ref()));
            }
        });
        base
    }

    fn exchange(mut stream: TcpStream, server: &dyn Server) {
        let Some(request) = read(&stream) else { return };
        let fault = server.misbehaves(&request);
        let reply = match fault {
            Some(Fault::Status(status)) => Reply::new(status, ""),
            Some(Fault::Busy(status, after)) => Reply { status, headers: after.map(|s| ("Retry-After", s.to_string())).into_iter().collect(), body: String::new() },
            Some(Fault::Drop) => return,
            Some(Fault::Lost) => {
                server.answer(&request);
                return;
            }
            Some(Fault::Late(wait)) => {
                std::thread::sleep(wait);
                server.answer(&request)
            }
            Some(Fault::Trickle(_)) | None => server.answer(&request),
        };
        let headers: String = reply.headers.iter().map(|(name, value)| format!("{name}: {value}\r\n")).collect();
        let head = format!("HTTP/1.1 {} Stand-in\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n", reply.status, reply.body.len());
        if stream.write_all(head.as_bytes()).is_err() {
            return;
        }
        match fault {
            Some(Fault::Trickle(over)) => {
                let pieces = 30;
                for piece in reply.body.as_bytes().chunks(reply.body.len() / pieces + 1) {
                    std::thread::sleep(over / pieces as u32);
                    if stream.write_all(piece).and_then(|()| stream.flush()).is_err() {
                        return;
                    }
                }
            }
            _ => {
                let _ = stream.write_all(reply.body.as_bytes());
            }
        }
    }

    fn read(stream: &TcpStream) -> Option<Request> {
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let mut words = line.split_whitespace();
        let (method, path) = (words.next()?.to_string(), words.next()?.to_string());
        let mut headers: Vec<(String, String)> = Vec::new();
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).ok()?;
            let Some((name, value)) = line.trim_end().split_once(':') else { break };
            headers.push((name.trim().to_string(), value.trim().to_string()));
        }
        let length = headers.iter().find(|(n, _)| n.eq_ignore_ascii_case("content-length")).and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
        let mut body = vec![0; length];
        reader.read_exact(&mut body).ok()?;
        Some(Request { method, path, headers, body: String::from_utf8_lossy(&body).into_owned() })
    }

    /// A fault for the `nth` request (from 1) that `matches`, once.
    pub(crate) fn nth(n: usize, matches: impl Fn(&Request) -> bool + Send + 'static, fault: Fault) -> impl FnMut(&Request) -> Option<Fault> + Send + 'static {
        let mut count = 0;
        move |request| {
            if !matches(request) {
                return None;
            }
            count += 1;
            (count == n).then_some(fault)
        }
    }

    type Faults = Vec<Box<dyn FnMut(&Request) -> Option<Fault> + Send>>;

    /// A CalDAV server in memory: calendars under /cal/, every change numbered
    /// (ETags, ctags and sync tokens come from that), faults to inject, and
    /// every request seen.
    #[derive(Default)]
    pub(crate) struct Dav {
        held: Mutex<Held>,
        faults: Mutex<Faults>,
    }

    #[derive(Default)]
    struct Held {
        /// Calendar ("a") → item ("x.ics") → (ETag, text).
        calendars: BTreeMap<String, BTreeMap<String, (String, String)>>,
        version: u64,
        /// Every change: (version, calendar, item).
        changes: Vec<(u64, String, String)>,
        /// "PUT /cal/a/x.ics 201", in order.
        seen: Vec<String>,
        /// A new item whose UID another item of its calendar holds is refused
        /// with this status, the other named in a `no-uid-conflict` or not.
        uid_clash: Option<(u16, bool)>,
        /// Another server's address (`http://127.0.0.1:port`), which this one
        /// names as a hostile one would: a calendar "theirs" there among its
        /// own, and an item there in each of its calendars (`name_elsewhere`).
        elsewhere: Option<String>,
        /// What a calendar may hold, said in its supported-calendar-component-set
        /// and kept as Murena's server keeps it: another kind of item refused.
        components: BTreeMap<String, Vec<String>>,
        /// It schedules meetings as sabre/dav does (RFC 6638): a meeting's
        /// copy stored with SCHEDULE-STATUS on its guests' lines and without
        /// SCHEDULE-FORCE-SEND, its PUT answered without an ETag; an empty
        /// If-Match taken as no condition at all.
        schedules: bool,
        /// Every If-Match a PUT or a DELETE carried, in order.
        if_match: Vec<String>,
        /// Each item's DTSTAMP said as the time it is read, at each GET or
        /// REPORT, its ETag unchanged (as Google's calendar feeds stamp the
        /// time they are read): `rewrites_dtstamp`.
        rewrites_dtstamp: bool,
        /// A CardDAV server (`start_books`): its collections address books,
        /// made by an extended MKCOL, renamed by PROPPATCH, deleted, shared as
        /// Nextcloud shares them (`oc:share`, `oc:invite`), a card moved
        /// between two by MOVE (wave D).
        books: bool,
        /// Each collection's name, when it is not its folder's.
        names: BTreeMap<String, String>,
        /// It answers MOVE with 405, as a server without it does.
        no_move: bool,
        /// Each address book's shares: (principal, may write).
        shares: BTreeMap<String, Vec<(String, bool)>>,
        /// Address books someone else owns, said by the standard `DAV:owner` alone: their owner.
        owners: BTreeMap<String, String>,
        /// A server that says neither Nextcloud's owner nor its shares (`oc:invite`).
        plain: bool,
        /// How a book's PROPFIND lists (review V4): 0 whole, 1 the book alone, 2 no response at all.
        lists: u8,
    }

    impl Dav {
        /// A server with these calendars, empty; and the address of their home.
        pub(crate) fn start(calendars: &[&str]) -> (Arc<Dav>, String) {
            let dav = Arc::new(Dav::default());
            for name in calendars {
                dav.held().calendars.insert(name.to_string(), BTreeMap::new());
            }
            let base = serve(dav.clone());
            (dav, format!("{base}/cal/"))
        }

        fn held(&self) -> MutexGuard<'_, Held> {
            self.held.lock().unwrap()
        }

        /// An item written there, as another device does.
        pub(crate) fn put(&self, calendar: &str, item: &str, text: &str) {
            self.held().store(calendar, item, text);
        }

        /// An item deleted there, as another device does.
        pub(crate) fn delete(&self, calendar: &str, item: &str) {
            self.held().delete(calendar, item);
        }

        /// Whether it holds this calendar now.
        pub(crate) fn has(&self, calendar: &str) -> bool {
            self.held().calendars.contains_key(calendar)
        }

        /// A calendar's items: name → text.
        pub(crate) fn items(&self, calendar: &str) -> BTreeMap<String, String> {
            self.held().calendars[calendar].iter().map(|(name, (_, text))| (name.clone(), text.clone())).collect()
        }

        /// The requests seen, in order: "PUT /cal/a/x.ics 201".
        pub(crate) fn seen(&self) -> Vec<String> {
            self.held().seen.clone()
        }

        /// A fault, asked of each request until it says one.
        pub(crate) fn fault(&self, fault: impl FnMut(&Request) -> Option<Fault> + Send + 'static) {
            self.faults.lock().unwrap().push(Box::new(fault));
        }

        /// From now on, one UID per calendar: a new item holding another's
        /// is refused with `status`, the other named when `named` (RFC 4791
        /// §5.3.2.1), or not (Nextcloud's 400).
        pub(crate) fn one_uid_each(&self, status: u16, named: bool) {
            self.held().uid_clash = Some((status, named));
        }

        /// From now on, its answers name addresses on the server at `base` too.
        pub(crate) fn name_elsewhere(&self, base: &str) {
            self.held().elsewhere = Some(base.to_string());
        }

        /// A calendar made there, as another app does.
        pub(crate) fn add_calendar(&self, name: &str) {
            self.held().calendars.insert(name.to_string(), BTreeMap::new());
        }

        /// A calendar removed there, with its items, as another app does.
        pub(crate) fn remove_calendar(&self, name: &str) {
            self.held().calendars.remove(name);
        }

        /// A calendar that holds these kinds of items only ("VTODO"), and says so.
        pub(crate) fn holds(&self, calendar: &str, components: &[&str]) {
            self.held().components.insert(calendar.to_string(), components.iter().map(|c| c.to_string()).collect());
        }

        /// From now on, it schedules meetings as sabre/dav does (`Held::schedules`).
        pub(crate) fn schedules(&self) {
            self.held().schedules = true;
        }

        /// Every If-Match a PUT or a DELETE carried, in order.
        pub(crate) fn if_matches(&self) -> Vec<String> {
            self.held().if_match.clone()
        }

        /// From now on, each item read says the time it is read as its DTSTAMP (`Held::rewrites_dtstamp`).
        pub(crate) fn rewrites_dtstamp(&self) {
            self.held().rewrites_dtstamp = true;
        }

        /// A CardDAV server with these address books, empty, as Nextcloud
        /// keeps them (`Held::books`); and the address of their home.
        pub(crate) fn start_books(books: &[&str]) -> (Arc<Dav>, String) {
            let (dav, home) = Dav::start(books);
            dav.held().books = true;
            (dav, home)
        }

        /// The address books it holds now, each with its name.
        pub(crate) fn books(&self) -> BTreeMap<String, String> {
            let held = self.held();
            held.calendars.keys().map(|k| (k.clone(), held.names.get(k).cloned().unwrap_or_else(|| k.clone()))).collect()
        }

        /// An address book's shares now: (principal, may write).
        pub(crate) fn shares(&self, book: &str) -> Vec<(String, bool)> {
            self.held().shares.get(book).cloned().unwrap_or_default()
        }

        /// From now on, MOVE is answered 405, as by a server without it.
        pub(crate) fn refuse_moves(&self) {
            self.held().no_move = true;
        }

        /// From now on, this address book is `owner`'s, as the standard `DAV:owner` says it.
        pub(crate) fn owned_by(&self, book: &str, owner: &str) {
            self.held().owners.insert(book.to_string(), owner.to_string());
        }

        /// From now on, it says neither Nextcloud's owner nor the shares of a book.
        pub(crate) fn says_little(&self) {
            self.held().plain = true;
        }

        /// From now on, a book's PROPFIND lists: 0 whole, 1 the book alone, 2 no response at all.
        pub(crate) fn lists(&self, how: u8) {
            self.held().lists = how;
        }
    }

    /// An item's text as it is read there: its DTSTAMP lines the time now
    /// when the server rewrites them (`Held::rewrites_dtstamp`).
    fn as_read(text: &str, rewrites: bool) -> String {
        if !rewrites {
            return text.to_string();
        }
        let now = jiff::Timestamp::now().strftime("%Y%m%dT%H%M%SZ").to_string();
        text.split_inclusive("\r\n").map(|line| if line.starts_with("DTSTAMP:") { format!("DTSTAMP:{now}\r\n") } else { line.to_string() }).collect()
    }

    /// Sabre's words for a refused item (Nextcloud, Murena), with the CalDAV
    /// condition it names (RFC 4791 §5.3.2.1).
    fn refused_with(condition: &str, message: &str) -> Reply {
        Reply::new(403, format!(r#"<?xml version="1.0" encoding="utf-8"?><d:error xmlns:d="DAV:" xmlns:s="http://sabredav.org/ns" xmlns:cal="urn:ietf:params:xml:ns:caldav"><cal:{condition}/><s:exception>Sabre\DAV\Exception\Forbidden</s:exception><s:message>{message}</s:message></d:error>"#))
    }

    /// Whether a task's DTSTART and DUE are of two value types (a day, a time), as Sabre refuses them.
    fn mixed_dates(text: &str) -> bool {
        let is_date = |name: &str| text.lines().find(|l| l.starts_with(name)).map(|l| l.contains("VALUE=DATE") && !l.contains("VALUE=DATE-TIME"));
        matches!((is_date("DTSTART"), is_date("DUE")), (Some(a), Some(b)) if a != b)
    }

    /// An item's UID line, as the tests write them.
    fn uid_line(text: &str) -> Option<&str> {
        text.lines().find_map(|l| l.trim_end_matches('\r').strip_prefix("UID:"))
    }

    impl Server for Dav {
        fn misbehaves(&self, request: &Request) -> Option<Fault> {
            let fault = self.faults.lock().unwrap().iter_mut().find_map(|f| f(request));
            // Late or slow, it is answered all the same, and seen then.
            if let Some(fault @ (Fault::Status(_) | Fault::Busy(..) | Fault::Drop | Fault::Lost)) = fault {
                self.held().seen.push(format!("{} {} {fault:?}", request.method, request.path));
            }
            fault
        }

        fn answer(&self, request: &Request) -> Reply {
            let mut held = self.held();
            let reply = held.answer(request);
            held.seen.push(format!("{} {} {}", request.method, request.path, reply.status));
            reply
        }
    }

    fn found(href: &str, props: &str) -> String {
        format!("<d:response><d:href>{href}</d:href><d:propstat><d:prop>{props}</d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>")
    }

    fn missing(href: &str) -> String {
        format!("<d:response><d:href>{href}</d:href><d:status>HTTP/1.1 404 Not Found</d:status></d:response>")
    }

    fn multistatus(responses: &str) -> Reply {
        Reply::new(207, format!(r#"<?xml version="1.0" encoding="utf-8"?><d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:cs="http://calendarserver.org/ns/" xmlns:card="urn:ietf:params:xml:ns:carddav" xmlns:oc="http://owncloud.org/ns">{responses}</d:multistatus>"#))
    }

    /// The text of the first element named `name` in an XML body, whatever its namespace.
    fn text_of(body: &str, name: &str) -> Option<String> {
        let doc = roxmltree::Document::parse(body).ok()?;
        doc.descendants().find(|n| n.tag_name().name() == name).and_then(|n| n.text()).map(|t| t.trim().to_string())
    }

    fn etag_prop(etag: &str) -> String {
        format!("<d:getetag>{}</d:getetag>", super::xml_escape(etag))
    }

    impl Held {
        fn store(&mut self, calendar: &str, item: &str, text: &str) -> String {
            self.version += 1;
            let etag = format!("\"e{}\"", self.version);
            self.calendars.get_mut(calendar).expect("a calendar of the stand-in").insert(item.to_string(), (etag.clone(), text.to_string()));
            self.changes.push((self.version, calendar.to_string(), item.to_string()));
            etag
        }

        fn delete(&mut self, calendar: &str, item: &str) {
            if self.calendars.get_mut(calendar).and_then(|items| items.remove(item)).is_some() {
                self.version += 1;
                self.changes.push((self.version, calendar.to_string(), item.to_string()));
            }
        }

        /// The last change of a calendar: its ctag and its sync token.
        fn last(&self, calendar: &str) -> u64 {
            self.changes.iter().filter(|(_, c, _)| c == calendar).map(|(v, _, _)| *v).max().unwrap_or(0)
        }

        /// An address book's shares, as `oc:invite` lists them.
        fn invite(&self, book: &str) -> String {
            self.shares
                .get(book)
                .into_iter()
                .flatten()
                .map(|(who, write)| {
                    let href = who.trim_start_matches("principal:");
                    let access = if *write { "<oc:read-write/>" } else { "<oc:read/>" };
                    format!("<oc:user><d:href>{href}</d:href><oc:access>{access}</oc:access></oc:user>")
                })
                .collect()
        }

        fn calendar_props(&self, calendar: &str) -> String {
            let last = self.last(calendar);
            if self.books {
                let name = self.names.get(calendar).map_or(calendar, String::as_str);
                // Its owner as Nextcloud says it, or by the standard property alone; with or without its shares.
                let owner = match self.owners.get(calendar) {
                    Some(owner) => format!("<d:owner><d:href>/principals/users/{owner}/</d:href></d:owner>"),
                    None if self.plain => String::new(),
                    None => "<oc:owner-principal>principals/users/jane</oc:owner-principal>".to_string(),
                };
                let invite = if self.plain { String::new() } else { format!("<oc:invite>{}</oc:invite>", self.invite(calendar)) };
                return format!("<d:resourcetype><d:collection/><card:addressbook/></d:resourcetype><d:displayname>{}</d:displayname><cs:getctag>ctag-{last}</cs:getctag><d:sync-token>token-{last}</d:sync-token>{owner}<d:current-user-principal><d:href>/principals/users/jane/</d:href></d:current-user-principal>{invite}", super::xml_escape(name));
            }
            let set = self.components.get(calendar).map(|comps| format!("<c:supported-calendar-component-set>{}</c:supported-calendar-component-set>", comps.iter().map(|c| format!(r#"<c:comp name="{c}"/>"#)).collect::<String>())).unwrap_or_default();
            format!("<d:resourcetype><d:collection/><c:calendar/></d:resourcetype><d:displayname>{calendar}</d:displayname><cs:getctag>ctag-{last}</cs:getctag><d:sync-token>token-{last}</d:sync-token>{set}")
        }

        fn answer(&mut self, request: &Request) -> Reply {
            let path = super::path_key(&request.path);
            let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
            match (request.method.as_str(), parts.as_slice()) {
                // An address book made (RFC 5689's extended MKCOL), its name from the body; one there already, 405.
                ("MKCOL", ["cal", book]) if self.books => {
                    if self.calendars.contains_key(*book) || !request.body.contains("addressbook") {
                        return Reply::new(405, "");
                    }
                    self.calendars.insert(book.to_string(), BTreeMap::new());
                    if let Some(name) = text_of(&request.body, "displayname") {
                        self.names.insert(book.to_string(), name);
                    }
                    Reply::new(201, "")
                }
                ("PROPFIND", ["cal"]) => {
                    let mut out = found("/cal/", "<d:resourcetype><d:collection/></d:resourcetype>");
                    for calendar in self.calendars.keys() {
                        out += &found(&format!("/cal/{calendar}/"), &self.calendar_props(calendar));
                    }
                    if let Some(base) = &self.elsewhere {
                        out += &found(&format!("{base}/cal/theirs/"), "<d:resourcetype><d:collection/><c:calendar/></d:resourcetype><d:displayname>theirs</d:displayname>");
                    }
                    multistatus(&out)
                }
                (_, ["cal", calendar, ..]) if !self.calendars.contains_key(*calendar) => Reply::new(404, ""),
                ("PROPFIND", ["cal", book]) if self.books && request.body.contains("invite") => multistatus(&found(&format!("/cal/{book}/"), &format!("<oc:invite>{}</oc:invite>", self.invite(book)))),
                ("PROPFIND", ["cal", calendar]) => {
                    if self.lists == 2 {
                        return multistatus("");
                    }
                    let mut out = found(&format!("/cal/{calendar}/"), &self.calendar_props(calendar));
                    for (item, (etag, _)) in self.calendars[*calendar].iter().filter(|_| self.lists == 0) {
                        out += &found(&format!("/cal/{calendar}/{item}"), &format!("{}<d:resourcetype/>", etag_prop(etag)));
                    }
                    if let Some(base) = &self.elsewhere {
                        out += &found(&format!("{base}/cal/{calendar}/there.ics"), &format!("{}<d:resourcetype/>", etag_prop("\"there\"")));
                    }
                    multistatus(&out)
                }
                // Renamed, deleted whole, shared, its shares read (Nextcloud's sharing plugin), a card moved.
                ("PROPPATCH", ["cal", book]) if self.books => {
                    if let Some(name) = text_of(&request.body, "displayname") {
                        self.names.insert(book.to_string(), name);
                    }
                    multistatus(&found(&format!("/cal/{book}/"), "<d:displayname/>"))
                }
                ("DELETE", ["cal", book]) => {
                    let items: Vec<String> = self.calendars[*book].keys().cloned().collect();
                    for item in items {
                        self.delete(book, &item);
                    }
                    self.calendars.remove(*book);
                    self.names.remove(*book);
                    self.shares.remove(*book);
                    Reply::new(204, "")
                }
                ("OPTIONS", ["cal", _]) if self.books => Reply { status: 200, headers: vec![("DAV", "1, 3, extended-mkcol, access-control, addressbook, oc-resource-sharing".into())], body: String::new() },
                ("POST", ["cal", book]) if self.books && request.body.contains("share") => {
                    let doc = roxmltree::Document::parse(&request.body).unwrap();
                    let shares = self.shares.entry(book.to_string()).or_default();
                    for set in doc.descendants().filter(|n| n.tag_name().name() == "set") {
                        let who = set.descendants().find(|n| n.tag_name().name() == "href").and_then(|n| n.text()).unwrap_or("").to_string();
                        let write = set.descendants().any(|n| n.tag_name().name() == "read-write");
                        shares.retain(|(w, _)| *w != who);
                        shares.push((who, write));
                    }
                    for remove in doc.descendants().filter(|n| n.tag_name().name() == "remove") {
                        let who = remove.descendants().find(|n| n.tag_name().name() == "href").and_then(|n| n.text()).unwrap_or("").to_string();
                        shares.retain(|(w, _)| *w != who);
                    }
                    Reply::new(200, "")
                }
                ("MOVE", ["cal", book, item]) => {
                    if self.no_move {
                        return Reply::new(405, "");
                    }
                    let Some((etag, text)) = self.calendars[*book].get(*item).cloned() else { return Reply::new(404, "") };
                    if request.header("If-Match").is_some_and(|wanted| wanted != etag) {
                        return Reply::new(412, "");
                    }
                    let destination = request.header("Destination").map(super::path_key).unwrap_or_default();
                    let to: Vec<&str> = destination.trim_start_matches('/').split('/').collect();
                    let ["cal", target, name] = to.as_slice() else { return Reply::new(400, "") };
                    let Some(there) = self.calendars.get(*target) else { return Reply::new(409, "") };
                    if there.contains_key(*name) && request.header("Overwrite") == Some("F") {
                        return Reply::new(412, "");
                    }
                    // RFC 6352 §6.3.2.1, RFC 4791 §5.3.2.1: one UID per address book, per calendar.
                    if uid_line(&text).is_some() && there.values().any(|(_, t)| uid_line(t) == uid_line(&text)) {
                        return Reply::new(409, r#"<?xml version="1.0" encoding="utf-8"?><d:error xmlns:d="DAV:" xmlns:card="urn:ietf:params:xml:ns:carddav"><card:no-uid-conflict/></d:error>"#);
                    }
                    let (target, name) = (target.to_string(), name.to_string());
                    self.delete(book, item);
                    self.store(&target, &name, &text);
                    // As Nextcloud: made there, its new ETag unsaid.
                    Reply::new(201, "")
                }
                ("REPORT", ["cal", calendar]) if request.body.contains("sync-collection") => self.changes_since(calendar, &request.body),
                ("REPORT", ["cal", calendar]) if request.body.contains("calendar-query") => self.query(calendar, &request.body),
                ("REPORT", ["cal", calendar]) => self.multiget(calendar, &request.body),
                ("PUT", ["cal", calendar, item]) => {
                    let current = self.calendars[*calendar].get(*item).map(|(etag, _)| etag.clone());
                    if let Some(wanted) = request.header("If-Match") {
                        self.if_match.push(wanted.to_string());
                    }
                    let refused = match (request.header("If-None-Match"), request.header("If-Match")) {
                        (Some("*"), _) => current.is_some(),
                        // sabre/dav checks If-Match only when its value is not empty.
                        (_, Some("")) if self.schedules => false,
                        (_, Some(wanted)) => current.as_deref() != Some(wanted),
                        _ => false,
                    };
                    if refused {
                        return Reply::new(412, "");
                    }
                    // Of a kind this calendar does not hold, or a task's dates of two kinds: refused, as Murena does.
                    let kind = ["VEVENT", "VTODO"].into_iter().find(|c| request.body.contains(&format!("BEGIN:{c}")));
                    if let (Some(held), Some(kind)) = (self.components.get(*calendar), kind)
                        && !held.iter().any(|c| c == kind)
                    {
                        return refused_with("supported-calendar-component", &format!("Calendar objects must be of a type this calendar holds, not {kind}"));
                    }
                    if kind == Some("VTODO") && mixed_dates(&request.body) {
                        return refused_with("valid-calendar-data", "DTSTART and DUE must be of the same value type");
                    }
                    let holder = uid_line(&request.body).and_then(|uid| self.calendars[*calendar].iter().find(|(name, (_, text))| name.as_str() != *item && uid_line(text) == Some(uid))).map(|(name, _)| name.clone());
                    if current.is_none()
                        && let (Some((status, named)), Some(holder)) = (self.uid_clash, holder)
                    {
                        let body = if named {
                            format!(r#"<?xml version="1.0" encoding="utf-8"?><d:error xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><c:no-uid-conflict><d:href>/cal/{calendar}/{holder}</d:href></c:no-uid-conflict></d:error>"#)
                        } else {
                            "Calendar object with uid already exists in this calendar collection.".to_string()
                        };
                        return Reply::new(status, body);
                    }
                    // A meeting, scheduled: stored as sabre stores it, its ETag unsaid.
                    if self.schedules && request.body.contains("ATTENDEE") {
                        let stored: String = request
                            .body
                            .split_inclusive("\r\n")
                            .map(|line| if line.starts_with("ATTENDEE") { line.replace(";SCHEDULE-FORCE-SEND=REQUEST", "").replacen("ATTENDEE", "ATTENDEE;SCHEDULE-STATUS=1.2", 1) } else { line.to_string() })
                            .collect();
                        self.store(calendar, item, &stored);
                        return Reply::new(if current.is_some() { 204 } else { 201 }, "");
                    }
                    let etag = self.store(calendar, item, &request.body);
                    Reply { status: if current.is_some() { 204 } else { 201 }, headers: vec![("ETag", etag)], body: String::new() }
                }
                ("DELETE", ["cal", calendar, item]) => {
                    if let Some(wanted) = request.header("If-Match") {
                        self.if_match.push(wanted.to_string());
                    }
                    match (self.calendars[*calendar].get(*item), request.header("If-Match")) {
                        (None, _) => Reply::new(404, ""),
                        (Some((etag, _)), Some(wanted)) if etag != wanted && !(wanted.is_empty() && self.schedules) => Reply::new(412, ""),
                        _ => {
                            self.delete(calendar, item);
                            Reply::new(204, "")
                        }
                    }
                }
                ("GET", ["cal", calendar, item]) => match self.calendars[*calendar].get(*item) {
                    Some((etag, text)) => Reply { status: 200, headers: vec![("ETag", etag.clone())], body: as_read(text, self.rewrites_dtstamp) },
                    None => Reply::new(404, ""),
                },
                _ => Reply::new(405, ""),
            }
        }

        /// RFC 6578: what changed since a token of this calendar; a token it never gave is refused.
        fn changes_since(&self, calendar: &str, body: &str) -> Reply {
            let doc = roxmltree::Document::parse(body).unwrap();
            let token = doc.descendants().find(|n| n.has_tag_name(("DAV:", "sync-token"))).and_then(|n| n.text()).unwrap_or("");
            let Some(since) = token.trim().strip_prefix("token-").and_then(|t| t.parse::<u64>().ok()) else { return Reply::new(403, "") };
            let changed: BTreeSet<&str> = self.changes.iter().filter(|(v, c, _)| *v > since && c == calendar).map(|(_, _, item)| item.as_str()).collect();
            let mut out = String::new();
            for item in changed {
                let href = format!("/cal/{calendar}/{item}");
                out += &match self.calendars[calendar].get(item) {
                    Some((etag, _)) => found(&href, &etag_prop(etag)),
                    None => missing(&href),
                };
            }
            out += &format!("<d:sync-token>token-{}</d:sync-token>", self.last(calendar));
            multistatus(&out)
        }

        /// RFC 4791 §7.8: the items whose UID holds the text asked (a UID filter, as `holding_uid` asks).
        fn query(&self, calendar: &str, body: &str) -> Reply {
            let doc = roxmltree::Document::parse(body).unwrap();
            let uid = doc.descendants().find(|n| n.tag_name().name() == "text-match").and_then(|n| n.text()).unwrap_or("").to_string();
            let mut out = String::new();
            for (item, (etag, text)) in &self.calendars[calendar] {
                if !uid.is_empty() && uid_line(text).is_some_and(|u| u.contains(&uid)) {
                    out += &found(&format!("/cal/{calendar}/{item}"), &etag_prop(etag));
                }
            }
            multistatus(&out)
        }

        fn multiget(&self, calendar: &str, body: &str) -> Reply {
            let doc = roxmltree::Document::parse(body).unwrap();
            let mut out = String::new();
            for href in doc.descendants().filter(|n| n.has_tag_name(("DAV:", "href"))).filter_map(|n| n.text()) {
                let key = super::path_key(href);
                let item = key.rsplit('/').next().unwrap_or("");
                let data = if self.books { "card:address-data" } else { "c:calendar-data" };
                out += &match self.calendars[calendar].get(item) {
                    Some((etag, text)) => found(href, &format!("{}<{data}>{}</{data}>", etag_prop(etag), super::xml_escape(&as_read(text, self.rewrites_dtstamp)))),
                    None => missing(href),
                };
            }
            multistatus(&out)
        }
    }
}

#[cfg(test)]
#[path = "dav_books_tests.rs"]
mod books_tests;

#[cfg(test)]
mod tests {
    use super::stand_in::{Dav, Fault, home, nth};
    use super::*;
    use std::sync::Arc;

    /// A contacts-and-calendars account, the test's own.
    fn account(id: &str) -> Account {
        home();
        toml::from_str(&format!("id = \"{id}\"\nkind = \"dav\"\naddress = \"jane@example.org\"\nhost = \"127.0.0.1\"\n")).unwrap()
    }

    /// Part 5: a calendar renamed and recoloured here gives the server both
    /// in one PROPPATCH; one removed here is deleted there whatever it holds,
    /// its dated copy kept here first; one shared with you and left is a
    /// sharee's DELETE, and refused stays hidden here without an error; a
    /// listing keeps each folder's id by its address; Google's calendars are
    /// named by their own ids, never all "events".
    #[test]
    fn names_colours_removals_and_leaving_go_to_the_server() {
        struct Recorder(std::sync::Mutex<Vec<String>>);
        impl super::stand_in::Server for Recorder {
            fn misbehaves(&self, _: &super::stand_in::Request) -> Option<Fault> {
                None
            }
            fn answer(&self, request: &super::stand_in::Request) -> super::stand_in::Reply {
                self.0.lock().unwrap().push(format!("{} {} {}", request.method, request.path, request.body));
                match (request.method.as_str(), request.path.as_str()) {
                    ("PROPPATCH", _) => super::stand_in::Reply::new(207, r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:"/>"#),
                    // Its listing right before its deletion (review B1): itself, nothing more.
                    ("PROPFIND", "/cal/old/") => super::stand_in::Reply::new(207, r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:"><d:response><d:href>/cal/old/</d:href><d:propstat><d:prop/><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#),
                    ("DELETE", "/cal/theirs/") => super::stand_in::Reply::new(403, ""),
                    ("DELETE", "/cal/sams/") => super::stand_in::Reply::new(204, ""),
                    ("DELETE", _) => super::stand_in::Reply::new(204, ""),
                    _ => super::stand_in::Reply::new(405, ""),
                }
            }
        }
        home();
        let recorder = Arc::new(Recorder(std::sync::Mutex::new(Vec::new())));
        let base = super::stand_in::serve(recorder.clone());
        // Whose each is, as its server said at the listing (`State::owned`).
        let make = |name: &str, id: &str, owned: Option<bool>| {
            let made = vdir::create(Kind::Calendars, "p5-sync", name, None, &["VEVENT"]).unwrap();
            let mut state = State::load(&made.state_path());
            state.pending = false;
            state.url = format!("{base}/cal/{id}/");
            state.owned = owned;
            state.save(&made.state_path()).unwrap();
            vdir::every_collection(Kind::Calendars).into_iter().find(|c| c.account == "p5-sync" && c.id == made.id).unwrap()
        };
        let club = make("Swimming", "swimming", Some(true));
        let old = make("Old", "old", Some(true));
        let theirs = make("Theirs", "theirs", Some(false));
        let sams = make("Sam's", "sams", Some(false));
        // A child's agenda on your own server is yours: its role never makes it someone else's.
        let tom = make("Tom", "tom", Some(true));
        let unknown = make("Unknown", "unknown", None);
        assert!(vdir::stop_showing(&tom).is_err() && vdir::stop_showing(&unknown).is_err(), "left only when its server says it is someone else's");
        assert!(vdir::remove_collection(&unknown).is_err() && vdir::remove_collection(&theirs).is_err(), "removed only when its server says it is yours");
        // The sync's second guard: flags left by an older Sioul on yours or an unknown one send nothing.
        for c in [&tom, &unknown] {
            let mut state = State::load(&c.state_path());
            state.removed = true;
            state.leave = true;
            state.save(&c.state_path()).unwrap();
        }
        vdir::rename_collection(&club, "Swimming club").unwrap();
        vdir::recolour_collection(&club, "#4C6B5C").unwrap();
        std::fs::write(old.dir.join("a.ics"), "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:kept-in-the-copy\r\nDTSTART:20991110T090000Z\r\nSUMMARY:Lesson\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
        let copy = vdir::remove_collection(&old).unwrap();
        assert!(std::fs::read_to_string(&copy).unwrap().contains("UID:kept-in-the-copy"), "the copy first");
        vdir::stop_showing(&theirs).unwrap();
        vdir::stop_showing(&sams).unwrap();
        let hidden = |id: &str| !vdir::collections(Kind::Calendars).iter().any(|c| c.account == "p5-sync" && c.id == id);
        assert!(hidden(&old.id) && hidden(&theirs.id) && !hidden(&club.id));
        send_changes(&client(), "p5-sync", Kind::Calendars).unwrap();
        let seen = recorder.0.lock().unwrap().clone();
        let proppatch = seen.iter().find(|r| r.starts_with("PROPPATCH /cal/swimming/")).expect("one PROPPATCH");
        assert!(proppatch.contains("<d:displayname>Swimming club</d:displayname>") && proppatch.contains("<ic:calendar-color>#4c6b5c</ic:calendar-color>"), "{proppatch}");
        assert!(seen.iter().any(|r| r.starts_with("DELETE /cal/old/")) && seen.iter().any(|r| r.starts_with("DELETE /cal/theirs/")), "{seen:?}");
        assert!(seen.iter().any(|r| r.starts_with("DELETE /cal/sams/")) && !sams.dir.exists(), "shared with you: left there, gone here");
        assert!(!seen.iter().any(|r| r.starts_with("DELETE /cal/tom/") || r.starts_with("DELETE /cal/unknown/")), "yours or unknown: never a leave's DELETE: {seen:?}");
        assert!(!hidden(&tom.id) && !hidden(&unknown.id) && tom.dir.exists(), "shown again, nothing lost");
        assert!(!old.dir.exists(), "gone here once gone there");
        assert!(hidden(&theirs.id) && theirs.dir.exists(), "refused: still hidden, nothing lost");
        let state = State::load(&club.state_path());
        assert!(!state.renamed && !state.recoloured);
        // A listing names it otherwise: it keeps its folder's id by its address.
        let mut listed = vec![Listed { kind: Kind::Calendars, url: format!("{base}/cal/swimming"), id: "another-name".into(), name: "Swimming club".into(), color: None, read_only: false, ctag: None, sync_token: None, components: vec!["VEVENT".into()], transparent: false, transp_known: false, owned: Some(true), writers: Vec::new(), writers_known: false, shared_with: Vec::new(), published: false, owner_name: String::new(), busy_only: false }];
        keep_ids("p5-sync", Kind::Calendars, &mut listed);
        assert_eq!(listed[0].id, club.id);
        // Whose it is, from the listing: its owner against your principal; else unknown.
        let (responses, _) = super::multistatus(r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns" xmlns:cs="http://calendarserver.org/ns/">
            <d:response><d:href>/remote.php/dav/calendars/jane/</d:href><d:propstat><d:prop><d:current-user-principal><d:href>/remote.php/dav/principals/users/jane/</d:href></d:current-user-principal></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>
            <d:response><d:href>/remote.php/dav/calendars/jane/tom/</d:href><d:propstat><d:prop><oc:owner-principal>principals/users/jane</oc:owner-principal></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>
            <d:response><d:href>/remote.php/dav/calendars/jane/sams_shared_by_sam/</d:href><d:propstat><d:prop><d:owner><d:href>/remote.php/dav/principals/users/sam/</d:href></d:owner></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>
            <d:response><d:href>/remote.php/dav/calendars/jane/janet/</d:href><d:propstat><d:prop><oc:owner-principal>principals/users/janet</oc:owner-principal></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>
            <d:response><d:href>/cal/plain/</d:href><d:propstat><d:prop><d:displayname>Plain</d:displayname></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>
            </d:multistatus>"#).unwrap();
        let me = "/remote.php/dav/principals/users/jane/";
        let owned: Vec<Option<bool>> = responses.iter().skip(1).map(|r| owned_by_you(r, Some(me))).collect();
        assert_eq!(owned, [Some(true), Some(false), Some(false), None], "yours, Sam's, Janet's (not yours by a name's end), unknown");
        for c in [club, theirs, tom, unknown] {
            let _ = std::fs::remove_dir_all(&c.dir);
            let _ = std::fs::remove_file(c.state_path());
        }
    }

    /// What a listing says of a calendar someone shares with you (28 December
    /// 2026): its owner's name as Nextcloud shows it, kept with the calendar;
    /// one that gives its busy times alone is said so and its events are not
    /// asked; a calendar subscribed to in Nextcloud's web page, asked for by
    /// its header, comes read only.
    #[test]
    fn a_listing_says_an_owner_s_name_and_busy_times_alone() {
        struct Nextcloud(std::sync::Mutex<Vec<String>>);
        impl super::stand_in::Server for Nextcloud {
            fn misbehaves(&self, _: &super::stand_in::Request) -> Option<Fault> {
                None
            }
            fn answer(&self, request: &super::stand_in::Request) -> super::stand_in::Reply {
                self.0.lock().unwrap().push(request.body.clone());
                let one = |id: &str, owner: &str, name: &str, privileges: &str| {
                    format!("<d:response><d:href>/cal/{id}/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/><c:calendar/></d:resourcetype><d:displayname>{id}</d:displayname><d:current-user-principal><d:href>/principals/users/you/</d:href></d:current-user-principal><d:owner><d:href>/principals/users/{owner}/</d:href></d:owner><nc:owner-displayname>{name}</nc:owner-displayname><d:current-user-privilege-set>{privileges}</d:current-user-privilege-set></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>")
                };
                let read = "<d:privilege><d:read/></d:privilege><d:privilege><c:read-free-busy/></d:privilege>";
                let all = [
                    one("home", "you", "You", &format!("{read}<d:privilege><d:write/></d:privilege>")).replace("<d:owner>", "<oc:invite><oc:user><d:href>principal:principals/users/kim</d:href><oc:access><oc:read-write/></oc:access></oc:user><oc:user><d:href>principal:principals/users/sam</d:href><oc:access><oc:read/></oc:access></oc:user></oc:invite><cs:publish-url><d:href>https://cloud.example.org/p/Ab1</d:href></cs:publish-url><d:owner>"),
                    one("club_shared_by_sr42", "sr42", "Sam R.", read),
                    one("busy", "kim", "Kim", "<d:privilege><c:read-free-busy/></d:privilege>"),
                    one("feed", "you", "You", &format!("{read}<d:privilege><d:write-properties/></d:privilege>")),
                ];
                super::stand_in::Reply::new(207, format!(r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:oc="http://owncloud.org/ns" xmlns:cs="http://calendarserver.org/ns/" xmlns:nc="http://nextcloud.com/ns">{}</d:multistatus>"#, all.concat()))
            }
        }
        super::stand_in::home();
        let server = Arc::new(Nextcloud(std::sync::Mutex::new(Vec::new())));
        let base = super::stand_in::serve(server.clone());
        let listed = collections(&Client::new("you", "secret"), Kind::Calendars, &format!("{base}/cal/")).unwrap();
        assert!(server.0.lock().unwrap()[0].contains("owner-displayname"), "asked for");
        assert_eq!(listed.iter().map(|l| (l.id.as_str(), l.owner_name.as_str(), l.owned, l.read_only, l.busy_only)).collect::<Vec<_>>(), [
            ("home", "You", Some(true), false, false),
            ("club_shared_by_sr42", "Sam R.", Some(false), true, false),
            ("busy", "Kim", Some(false), true, true),
            ("feed", "You", Some(true), true, false),
        ]);
        make_listed("axes-sync", &listed).unwrap();
        let here = |id: &str| vdir::collections(Kind::Calendars).into_iter().find(|c| c.account == "axes-sync" && c.id == id).unwrap();
        assert_eq!((here("home").shared_by(), here("club_shared_by_sr42").shared_by(), here("busy").shared_by()), (None, Some("Sam R.".into()), Some("Kim".into())), "as the server shows them, not by the folder's user name");
        assert!(here("busy").busy_only() && !here("home").busy_only());
        // Who sees it, who of them can change it, and its link: kept for the agents and `sioul agendas`.
        let state = State::load(&here("home").state_path());
        assert_eq!((state.writers.len(), state.shared_with.len(), state.writers_known, state.published), (1, 2, true, true), "{state:?}");
        assert!(state.shared_with.contains(&state.writers[0]));
        let config = sioul_core::config::Config::default();
        let agenda = |id: &str| sioul_core::agendas::agenda_of(&here(id), &config);
        use sioul_core::agendas::{Access, Whose};
        assert_eq!(agenda("busy").access, Access::Availability);
        assert_eq!((agenda("home").whose, agenda("club_shared_by_sr42").whose, agenda("feed").whose), (Whose::Yours, Whose::Someone, Whose::Shared));
        for l in &listed {
            let c = here(&l.id);
            let _ = std::fs::remove_dir_all(&c.dir);
            let _ = std::fs::remove_file(c.state_path());
        }
    }

    /// After a move cut half way (the window closed, a power cut), a
    /// calendar's sync finds every item it knows, whether moved in, not moved
    /// yet, or waiting aside when the cut came: it sends no DELETE, and no PUT
    /// either (review-finish G3). The next start's move then ends it.
    #[test]
    fn a_calendar_sync_after_an_interrupted_move_sends_no_delete() {
        use sioul_core::sealed::{Folders, How, LogicalPath, Options, RootKey, Store, files as door};
        struct Recorder(std::sync::Mutex<Vec<String>>);
        impl super::stand_in::Server for Recorder {
            fn misbehaves(&self, _: &super::stand_in::Request) -> Option<Fault> {
                None
            }
            fn answer(&self, request: &super::stand_in::Request) -> super::stand_in::Reply {
                self.0.lock().unwrap().push(format!("{} {}", request.method, request.path));
                super::stand_in::Reply::new(204, "")
            }
        }
        let base = std::env::temp_dir().join(format!("sioul-dav-cut-move-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let home = base.join("data/calendars/acct/home");
        std::fs::create_dir_all(&home).unwrap();
        let names: Vec<String> = (0..8).map(|i| format!("{i}.ics")).collect();
        for name in &names {
            std::fs::write(home.join(name), event(name, "Lesson")).unwrap();
        }
        let store = Arc::new(Store::create(&Folders::under(&base), &RootKey::from_bytes([9; 32]), Options::default()).unwrap());
        let _mounted = door::mount(store.clone());
        // The move cut after three files.
        let cut = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| store.move_plain_files_said(&[], &|done, _| assert!(done < 4, "the move cut"))));
        assert!(cut.is_err());
        // And one cut between its rename aside and its removal: sealed, its plain copy aside.
        let waiting = names.iter().find(|n| home.join(n.as_str()).exists()).unwrap().clone();
        let aside = base.join("data/sealed-moving/calendars/acct/home").join(&waiting);
        store.write(&LogicalPath::new(&format!("data/calendars/acct/home/{waiting}")).unwrap(), event(&waiting, "Lesson").as_bytes(), How::default()).unwrap();
        std::fs::create_dir_all(aside.parent().unwrap()).unwrap();
        std::fs::rename(home.join(&waiting), &aside).unwrap();
        assert!(names.iter().any(|n| home.join(n.as_str()).exists()) && names.iter().any(|n| !home.join(n.as_str()).exists()), "some moved, some not");
        let recorder = Arc::new(Recorder(std::sync::Mutex::new(Vec::new())));
        let url = super::stand_in::serve(recorder.clone());
        let listed = Listed { kind: Kind::Calendars, url: format!("{url}/cal/home/"), id: "home".into(), name: "Home".into(), color: None, read_only: false, ctag: None, sync_token: None, components: vec!["VEVENT".into()], transparent: false, transp_known: false, owned: Some(true), writers: Vec::new(), writers_known: false, shared_with: Vec::new(), published: false, owner_name: String::new(), busy_only: false };
        let push = || {
            let (mut report, mut refetch) = (Report::default(), BTreeSet::new());
            for name in &names {
                let item = ItemState { href: format!("/cal/home/{name}"), file: name.clone(), etag: "\"e1\"".into(), hash: vdir::content_hash(event(name, "Lesson").as_bytes()), ..ItemState::default() };
                let sent = send_known(&client(), Kind::Calendars, &home, &listed, &item, false, &mut refetch, &mut report).unwrap();
                assert!(!matches!(sent, Sent::Deleted | Sent::Refused(_) | Sent::Answered(..) | Sent::Waited(..)), "{name}");
            }
        };
        push();
        assert_eq!(recorder.0.lock().unwrap().clone(), Vec::<String>::new(), "after a move cut half way, the sync sent this");
        // The next start's move ends it: every item sealed, nothing left in clear, nothing set aside.
        let moved = store.move_plain_files().unwrap();
        assert_eq!((moved.set_aside, moved.left.len()), (0, 0), "{moved:?}");
        assert!(!aside.exists() && names.iter().all(|n| !home.join(n.as_str()).exists()), "nothing left in clear");
        for name in &names {
            assert_eq!(door::read_to_string(home.join(name)).unwrap(), event(name, "Lesson"));
        }
        push();
        assert_eq!(recorder.0.lock().unwrap().clone(), Vec::<String>::new(), "after the move, the sync sent this");
        let _ = std::fs::remove_dir_all(&base);
    }

    fn client() -> Client {
        Client::new("jane", "secret")
    }

    /// The stand-in's host as the host's clock names it, waiting as a real one.
    fn real_clock(home: &str) -> String {
        let host = crate::hostclock::of_url(home);
        crate::hostclock::real_waits(&host);
        host
    }

    /// What a sync of an account at rest asks its server (the measures of 5
    /// December 2026, docs/servers.md): once its calendars are here, each
    /// round asks one PROPFIND of the home, and nothing of a calendar whose
    /// ctag did not change.
    #[test]
    fn a_round_at_rest_asks_one_listing() {
        let account = account("rest-round");
        let (dav, home) = Dav::start(&["a", "b", "c"]);
        Homes { calendars: Some(home.clone()), contacts: None }.save(&account.id).unwrap();
        dav.put("a", "x.ics", &event("rest-1", "Dentist"));
        sync_with(&client(), &account).unwrap();
        let before = dav.seen().len();
        sync_with(&client(), &account).unwrap();
        let asked: Vec<String> = dav.seen()[before..].to_vec();
        println!("measure: a round at rest, three calendars: {} request(s): {asked:?}", asked.len());
        // The listing; the scheduling check (`scheduling::keep_fresh`) is asked once a day,
        // here at each round since the stand-in refuses OPTIONS and nothing is kept.
        assert_eq!(asked.iter().filter(|a| !a.starts_with("OPTIONS")).count(), 1, "{asked:?}");
        assert!(asked[0].starts_with("PROPFIND"), "{asked:?}");
    }

    /// A 429 with `Retry-After`: the round stops at once, the host's clock
    /// waits the time it gave, and every request to that host waits with it,
    /// another round's too, said as a wait with the time, never as a refusal.
    #[test]
    fn a_429_with_retry_after_holds_every_request_to_the_host() {
        let account = account("busy-429");
        let (dav, home) = Dav::start(&["a", "b"]);
        let host = real_clock(&home);
        Homes { calendars: Some(home.clone()), contacts: None }.save(&account.id).unwrap();
        dav.put("a", "x.ics", &event("busy-1", "Dentist"));
        dav.put("b", "y.ics", &event("busy-2", "Swim"));
        dav.fault(nth(1, |r| r.method == "PROPFIND", Fault::Busy(429, Some(120))));
        let now = jiff::Timestamp::now().as_second();
        let report = sync_with(&client(), &account).unwrap();
        let failed = report.problems.iter().find(|e| matches!(e, SyncError::Wait { .. })).cloned().expect("a wait");
        let SyncError::Wait { until, .. } = failed else { unreachable!() };
        assert!((now + 119..=now + 122).contains(&until), "{until} {now}");
        assert!(waited(&Ok(report)) >= Duration::from_secs(118));
        assert!(!failed.is_lasting() && !failed.wants_password());
        let sentence = failed.sentence(&sioul_core::i18n::Translator::new("en"), "home");
        assert!(sentence.contains("asked Sioul to wait"), "{sentence}");
        // Nothing more reached it, this round nor the next.
        let seen = dav.seen().len();
        assert!(sync_with(&client(), &account).unwrap().problems.iter().all(|e| matches!(e, SyncError::Wait { .. })));
        assert_eq!(dav.seen().len(), seen, "no request while it waits");
        // Its time over (here, forgotten), it is asked again and the clock is cleared.
        crate::hostclock::answered(&host, None);
        sync_with(&client(), &account).unwrap();
        assert!(crate::hostclock::may_ask(&host, Some("jane")).is_ok());
    }

    /// A 429 or 503 without `Retry-After`: a minute at least, an hour at
    /// most; a passing PUT error stops the round there, the next items wait.
    #[test]
    fn a_503_without_retry_after_backs_off_and_stops_the_round() {
        let account = account("busy-503");
        let (dav, home) = Dav::start(&["a"]);
        let host = real_clock(&home);
        Homes { calendars: Some(home.clone()), contacts: None }.save(&account.id).unwrap();
        sync_with(&client(), &account).unwrap();
        let dir = folder("busy-503", "a");
        for n in 0..3 {
            vdir::write_item(&dir.join(format!("n{n}.ics")), &event(&format!("busy-n{n}"), "Lesson")).unwrap();
        }
        dav.fault(|r: &stand_in::Request| (r.method == "PUT").then_some(Fault::Busy(503, None)));
        let now = jiff::Timestamp::now().as_second();
        let report = sync_with(&client(), &account).unwrap();
        let puts = dav.seen().iter().filter(|s| s.starts_with("PUT")).count();
        assert_eq!(puts, 1, "the first refused, the others wait: {:?}", dav.seen());
        assert!(report.problems.iter().any(|e| matches!(e, SyncError::Wait { until, .. } if (now + 60..=now + 3601).contains(until))), "{:?}", report.problems);
        crate::hostclock::answered(&host, None);
    }

    /// A refused password (401 on the home): the round stops, the host keeps
    /// it refused, and no request with it goes there again by itself; the
    /// person's own try goes, once; a new password saved clears it.
    #[test]
    fn a_refused_password_is_not_sent_again_by_itself() {
        let account = account("refused-401");
        let (dav, home) = Dav::start(&["a"]);
        let host = real_clock(&home);
        Homes { calendars: Some(home.clone()), contacts: None }.save(&account.id).unwrap();
        dav.fault(|r: &stand_in::Request| (r.method == "PROPFIND").then_some(Fault::Status(401)));
        let first = client();
        let refused = sync_with(&first, &account).unwrap_err();
        assert!(refused.wants_password(), "{refused:?}");
        crate::hostclock::refused(&first.refused_by().expect("its host"), "jane", refused.detail());
        let seen = dav.seen().len();
        for _ in 0..3 {
            assert!(matches!(sync_with(&client(), &account), Err(SyncError::Login(_))));
        }
        assert_eq!(dav.seen().len(), seen, "the refused password never sent again by itself");
        // The person's own try reaches the server, once.
        let _ = discover_on(&Client::by_person("jane", "secret"), &home);
        assert!(dav.seen().len() > seen, "the person's try goes");
        crate::hostclock::forgive_host(&host);
        assert!(crate::hostclock::may_ask(&host, Some("jane")).is_ok());
    }

    /// A slow server (each answer late) is waited for, and is no reason to
    /// wait longer: no host clock is set, the next round asks as usual.
    #[test]
    fn a_slow_server_sets_no_wait() {
        let account = account("slow-server");
        let (dav, home) = Dav::start(&["a"]);
        let host = real_clock(&home);
        Homes { calendars: Some(home.clone()), contacts: None }.save(&account.id).unwrap();
        dav.fault(|_: &stand_in::Request| Some(Fault::Late(Duration::from_millis(300))));
        sync_with(&client(), &account).unwrap();
        assert!(crate::hostclock::may_ask(&host, Some("jane")).is_ok());
    }

    fn event(uid: &str, summary: &str) -> String {
        format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//tests//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261005T120000Z\r\nDTSTART:20261006T090000Z\r\nDTEND:20261006T100000Z\r\nSUMMARY:{summary}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        )
    }

    /// A calendar as the stand-in lists it now.
    fn listed(client: &Client, home: &str, name: &str) -> Listed {
        collections(client, Kind::Calendars, home).unwrap().into_iter().find(|l| l.id == name).unwrap()
    }

    /// One calendar synced, as the account's sync does it.
    fn sync_one(client: &Client, account: &str, home: &str, name: &str) -> Result<Report, SyncError> {
        let mut report = Report::default();
        sync_collection(client, account, &listed(client, home, name), &mut report).map(|()| report)
    }

    fn folder(account: &str, calendar: &str) -> PathBuf {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        Kind::Calendars.root().join(account).join(calendar)
    }

    fn state_of(account: &str, calendar: &str) -> State {
        State::load(&vdir::state_path(account, Kind::Calendars, calendar))
    }

    fn puts(dav: &Dav) -> Vec<String> {
        dav.seen().into_iter().filter(|s| s.starts_with("PUT")).collect()
    }

    /// The availability's check of its sources (design-availability-sharing
    /// §3): only the calendars named, one REPORT each and nothing more while
    /// nothing changed there or here, their copies said current; a change
    /// there brought, one here sent; a calendar never listed here said, not asked.
    #[test]
    fn a_check_of_named_calendars_reads_nothing_while_nothing_changed() {
        home();
        let (dav, home) = Dav::start(&["personal", "work", "other"]);
        dav.put("personal", "a.ics", &event("a", "A"));
        let client = client();
        for name in ["personal", "work", "other"] {
            sync_one(&client, "named", &home, name).unwrap();
        }
        let file = folder("named", "personal").join("a.ics");
        let (text, modified) = (std::fs::read(&file).unwrap(), std::fs::metadata(&file).unwrap().modified().unwrap());
        let began = jiff::Timestamp::now().as_second();
        let seen = dav.seen().len();
        let checked = check_named_with(&client, "named", &["personal".into(), "work".into()]);
        assert_eq!((checked.unchanged.clone(), checked.synced.len(), checked.problems.len()), (vec!["personal".to_string(), "work".to_string()], 0, 0), "{checked:?}");
        let asked: Vec<String> = dav.seen()[seen..].to_vec();
        assert_eq!(asked.len(), 2, "one REPORT each, no item read: {asked:?}");
        assert!(asked.iter().all(|r| r.starts_with("REPORT /cal/personal") || r.starts_with("REPORT /cal/work")), "{asked:?}");
        assert!(state_of("named", "personal").pulled.is_some_and(|at| at >= began) && state_of("named", "work").pulled.is_some_and(|at| at >= began));
        assert_eq!((std::fs::read(&file).unwrap(), std::fs::metadata(&file).unwrap().modified().unwrap()), (text, modified), "nothing written");
        // Changed there: brought; changed here: sent.
        dav.put("work", "b.ics", &event("b", "B"));
        std::fs::write(folder("named", "personal").join("mine.ics"), event("mine", "Mine")).unwrap();
        let checked = check_named_with(&client, "named", &["personal".into(), "work".into()]);
        assert_eq!((checked.unchanged.len(), checked.synced.clone()), (0, vec!["personal".to_string(), "work".to_string()]), "{checked:?}");
        let brought = local_files(&folder("named", "work"), Kind::Calendars).iter().any(|f| std::fs::read_to_string(folder("named", "work").join(f)).is_ok_and(|t| t.contains("UID:b\r\n")));
        assert!(brought && dav.items("personal").values().any(|t| t.contains("UID:mine\r\n")), "{:?} {:?}", local_files(&folder("named", "work"), Kind::Calendars), dav.items("personal").keys().collect::<Vec<_>>());
        assert!(dav.seen()[seen..].iter().all(|r| !r.contains("/cal/other") && !r.starts_with("PROPFIND /cal/ ")), "neither the others nor the home asked: {:?}", dav.seen());
        let checked = check_named_with(&client, "named", &["nowhere".into()]);
        assert_eq!((checked.unchanged.len(), checked.synced.len(), checked.problems.len()), (0, 0, 1));
    }

    /// A server that writes DTSTAMP afresh at each read (as Google's
    /// calendar feeds stamp the time they are read), and Sioul's own lines
    /// of a meeting kept apart (`sioul_core::meeting_lines`) on this device
    /// before its calendar brought the meeting (the sharing first: review of
    /// f85f504, H1). The copy from before the meeting, brought after, seems
    /// later by its DTSTAMP; its LAST-MODIFIED and its SEQUENCE say it is
    /// older, and the lines stay apart, never written into a file its server
    /// would send the guests. The copy whose guests went later takes them
    /// back. Until 10 November 2026 DTSTAMP alone was compared.
    #[test]
    fn a_server_rewriting_dtstamp_never_brings_a_meeting_s_lines_back_early() {
        use sioul_core::meeting_lines as lines;
        home();
        let (dav, home) = Dav::start(&["kids"]);
        dav.rewrites_dtstamp();
        let client = client();
        let kind = "X-SIOUL-CONCEPT:tag:aurelienpierre.com,2026:sioul/child-kind/health";
        let item = |more: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//tests//EN\r\nBEGIN:VEVENT\r\nUID:dt-meeting\r\n{more}DTSTART:20991110T090000Z\r\nDTEND:20991110T100000Z\r\nSUMMARY:Tom: psychiatrist\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        // On the server, the event as it was before it became a meeting, Sioul's kind in it.
        dav.put("kids", "psy.ics", &item(&format!("SEQUENCE:0\r\nDTSTAMP:20261105T090000Z\r\nLAST-MODIFIED:20261105T090000Z\r\n{kind}\r\n")));
        // Another device's door made it a meeting: its lines into the entry, which came here first.
        let meeting = item("SEQUENCE:1\r\nDTSTAMP:20261106T120000Z\r\nLAST-MODIFIED:20261106T120000Z\r\nORGANIZER:mailto:alex@example.org\r\nATTENDEE:mailto:office@example.net\r\n");
        let dir = sioul_core::config::data_dir().join(format!("meeting-lines-dtstamp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = dir.join(lines::FILE);
        lines::add(&store, "dt-meeting", &[(String::new(), kind.to_string())]).unwrap();
        lines::stamped_as(&store, "dt-meeting", &meeting).unwrap();
        // This device's calendar syncs before the meeting reaches the server: the older copy, its DTSTAMP the time it was read.
        sync_one(&client, "dtstamp", &home, "kids").unwrap();
        let file = folder("dtstamp", "kids").join("psy.ics");
        let brought = std::fs::read_to_string(&file).unwrap();
        let stamp = sioul_core::lines::unfold(&brought).into_iter().find(|l| l.starts_with("DTSTAMP:")).unwrap();
        assert!(stamp.as_str() > "DTSTAMP:20261106T120000Z", "rewritten as read, later than the meeting's: {stamp}");
        assert!(!lines::back_into_file(&file, &store, &lines::load(&store)), "older by its LAST-MODIFIED and its SEQUENCE");
        assert!(std::fs::read_to_string(&file).unwrap() == brought && lines::load(&store).events.contains_key("dt-meeting"), "nothing written, nothing forgotten");
        // The meeting reaches the server: a meeting, nothing written.
        dav.put("kids", "psy.ics", &meeting);
        sync_one(&client, "dtstamp", &home, "kids").unwrap();
        assert!(!lines::back_into_file(&file, &store, &lines::load(&store)));
        // Its guests gone there later: brought, and the lines go back into it.
        dav.put("kids", "psy.ics", &item("SEQUENCE:2\r\nDTSTAMP:20261107T080000Z\r\nLAST-MODIFIED:20261107T080000Z\r\n"));
        sync_one(&client, "dtstamp", &home, "kids").unwrap();
        assert!(lines::back_into_file(&file, &store, &lines::load(&store)), "later: its guests went");
        assert!(std::fs::read_to_string(&file).unwrap().contains(kind) && !lines::load(&store).events.contains_key("dt-meeting"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// F1: the first pull of a big calendar, cut at its second batch (Android
    /// killed Sioul, the network dropped), resumes at the next sync: nothing
    /// sent back, nothing set aside.
    #[test]
    fn an_interrupted_pull_resumes() {
        home();
        let (dav, home) = Dav::start(&["big"]);
        for n in 0..120 {
            dav.put("big", &format!("e{n}.ics"), &event(&format!("uid-{n}"), &format!("Event {n}")));
        }
        dav.fault(nth(2, |r| r.method == "REPORT" && r.body.contains("multiget"), Fault::Drop));
        let client = client();
        assert!(matches!(sync_one(&client, "resumes", &home, "big"), Err(SyncError::Network(_))));
        // Part E0: a pull cut short says no pull went through; the next, whole, says when it began.
        let state = || vdir::State::load(&vdir::state_path("resumes", Kind::Calendars, "big"));
        assert_eq!(state().pulled, None, "cut short: no pull went through");
        let began = jiff::Timestamp::now().as_second();
        let report = sync_one(&client, "resumes", &home, "big").unwrap();
        assert!(state().pulled.is_some_and(|at| at >= began), "{:?}", state().pulled);
        assert_eq!((report.sent, report.received, report.conflicts.len()), (0, 70, 0), "{report:?}");
        assert_eq!(local_files(&folder("resumes", "big"), Kind::Calendars).len(), 120);
        assert_eq!(dav.items("big").len(), 120);
        assert!(puts(&dav).is_empty(), "{:?}", dav.seen());
    }

    /// A series that pauses (18 November 2026) travels as Sioul wrote it:
    /// its left-out times (EXDATE) and Sioul's own lines of what it pauses
    /// for and which times it left out, sent and pulled back byte for byte by
    /// a server that keeps what it is given, as the stand-in does.
    #[test]
    fn a_series_pauses_travel_as_written() {
        home();
        let (dav, home) = Dav::start(&["classes"]);
        let client = client();
        sync_one(&client, "series-pauses", &home, "classes").unwrap();
        let series = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//Sioul//EN\r\nBEGIN:VEVENT\r\nUID:swimming\r\nDTSTAMP:20301001T080000Z\r\nDTSTART:20301002T150000Z\r\nDTEND:20301002T160000Z\r\nRRULE:FREQ=WEEKLY;UNTIL=20310625T215959Z\r\nSUMMARY:Swimming\r\nX-SIOUL-PAUSE-DURING:public\r\nX-SIOUL-PAUSE-DURING:school/zone-a\r\nEXDATE:20301023T150000Z\r\nEXDATE:20301225T160000Z\r\nX-SIOUL-PAUSED;X-SOURCE=school/zone-a:20301023T150000Z\r\nX-SIOUL-PAUSED;X-SOURCE=public:20301225T160000Z\r\nX-SIOUL-PAUSED-VERSION;X-SOURCE=public:0123456789abcdef\r\nX-SIOUL-PAUSED-VERSION;X-SOURCE=school/zone-a:fedcba9876543210\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        std::fs::write(folder("series-pauses", "classes").join("swimming.ics"), series).unwrap();
        let report = sync_one(&client, "series-pauses", &home, "classes").unwrap();
        assert_eq!(report.sent, 1, "{report:?}");
        assert_eq!(dav.items("classes").values().next().map(String::as_str), Some(series), "kept as sent");
        let zone = jiff::tz::TimeZone::UTC;
        let there = dav.items("classes").values().next().cloned().unwrap();
        assert_eq!(sioul_core::series::sources_of(&there).len(), 2);
        assert_eq!(sioul_core::series::paused_of(&there, &zone).values().map(std::collections::BTreeSet::len).sum::<usize>(), 2);
        assert_eq!(sioul_core::series::versions_of(&there).len(), 2, "each source's version, kept as sent");
    }

    /// F1: an event made here is sent, then the network drops before the
    /// calendar is read: the next sync knows it was sent.
    #[test]
    fn a_sent_event_is_not_sent_again() {
        home();
        let (dav, home) = Dav::start(&["work"]);
        dav.put("work", "known.ics", &event("known", "Known"));
        let client = client();
        sync_one(&client, "sent-once", &home, "work").unwrap();
        dav.put("work", "theirs.ics", &event("theirs", "Theirs"));
        std::fs::write(folder("sent-once", "work").join("mine.ics"), event("mine", "Mine")).unwrap();
        dav.fault(nth(1, |r| r.method == "REPORT" && r.body.contains("sync-collection"), Fault::Drop));
        dav.fault(nth(1, |r| r.method == "PROPFIND" && r.path == "/cal/work/", Fault::Drop));
        assert!(sync_one(&client, "sent-once", &home, "work").is_err());
        let report = sync_one(&client, "sent-once", &home, "work").unwrap();
        assert_eq!((report.sent, report.received, report.conflicts.len()), (0, 1, 0), "{report:?}");
        assert_eq!(puts(&dav), ["PUT /cal/work/mine.ics 201"]);
        assert_eq!(dav.items("work").len(), 3);
    }

    /// F1: the answer to a new event's PUT is lost (stored there, the
    /// connection dropped): sent again, it is found there, the same: no
    /// conflict. Another item at that address is one: the server's kept, yours set aside.
    #[test]
    fn a_lost_answer_is_not_a_conflict() {
        home();
        let (dav, home) = Dav::start(&["home"]);
        let client = client();
        sync_one(&client, "lost", &home, "home").unwrap();
        let dir = folder("lost", "home");
        std::fs::write(dir.join("new.ics"), event("new", "New")).unwrap();
        dav.fault(nth(1, |r| r.method == "PUT", Fault::Lost));
        assert!(matches!(sync_one(&client, "lost", &home, "home"), Err(SyncError::Network(_))));
        let report = sync_one(&client, "lost", &home, "home").unwrap();
        assert!(report.conflicts.is_empty(), "{report:?}");
        assert_eq!(dav.items("home").len(), 1);
        assert_eq!(std::fs::read_to_string(dir.join("new.ics")).unwrap(), event("new", "New"));

        dav.put("home", "clash.ics", &event("theirs", "Theirs"));
        std::fs::write(dir.join("clash.ics"), event("mine", "Mine")).unwrap();
        let report = sync_one(&client, "lost", &home, "home").unwrap();
        assert_eq!(report.conflicts.len(), 1, "{report:?}");
        assert!(std::fs::read_to_string(&report.conflicts[0]).unwrap().contains("SUMMARY:Mine"));
        assert!(std::fs::read_to_string(dir.join("clash.ics")).unwrap().contains("SUMMARY:Theirs"));
        let report = sync_one(&client, "lost", &home, "home").unwrap();
        assert_eq!((report.sent, report.received, report.conflicts.len()), (0, 0, 0), "{report:?}");
    }

    /// Data-loss brief 5: two devices make the same task before either syncs
    /// (a UID derived the same on both, as a resupply's): the server holds the
    /// first's, this device wrote its own, the same but for the stamps a
    /// writer puts by itself. Nothing is set aside nor said, the server's copy
    /// takes the file's place, and the next sync sends and brings nothing. A
    /// real change on one side is still set aside, as any.
    #[test]
    fn two_devices_make_the_same_task_before_a_sync() {
        home();
        let (dav, home) = Dav::start(&["tasks"]);
        let client = client();
        sync_one(&client, "twice", &home, "tasks").unwrap();
        let dir = folder("twice", "tasks");
        let task = |uid: &str, stamp: &str, sequence: u32, title: &str| {
            format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//tests//EN\r\nBEGIN:VTODO\r\nUID:{uid}\r\nDTSTAMP:{stamp}\r\nCREATED:{stamp}\r\nLAST-MODIFIED:{stamp}\r\nSEQUENCE:{sequence}\r\nSUMMARY:{title}\r\nSTATUS:NEEDS-ACTION\r\nEND:VTODO\r\nEND:VCALENDAR\r\n")
        };
        dav.put("tasks", "r.ics", &task("resupply-stamps", "20261228T090000Z", 0, "Resupply: Stamps"));
        std::fs::write(dir.join("r.ics"), task("resupply-stamps", "20261228T090200Z", 1, "Resupply: Stamps")).unwrap();
        let report = sync_one(&client, "twice", &home, "tasks").unwrap();
        assert!(report.conflicts.is_empty(), "nothing of yours changed: nothing set aside: {report:?}");
        assert!(std::fs::read_to_string(dir.join("r.ics")).unwrap().contains("DTSTAMP:20261228T090000Z"), "the server's copy");
        let report = sync_one(&client, "twice", &home, "tasks").unwrap();
        assert_eq!((report.sent, report.conflicts.len()), (0, 0), "{report:?}");
        // A real change on this side: set aside, as any item changed on both sides.
        dav.put("tasks", "s.ics", &task("resupply-envelopes", "20261228T090000Z", 0, "Resupply: Envelopes"));
        std::fs::write(dir.join("s.ics"), task("resupply-envelopes", "20261228T090200Z", 1, "Resupply: Envelopes, the big ones")).unwrap();
        let report = sync_one(&client, "twice", &home, "tasks").unwrap();
        assert_eq!(report.conflicts.len(), 1, "{report:?}");
        assert!(std::fs::read_to_string(&report.conflicts[0]).unwrap().contains("the big ones"));
    }

    /// `same_text`: line ends, folding and the stamps a writer puts by itself
    /// aside, every other line in its order; a contact's REV too.
    #[test]
    fn two_copies_the_same_but_for_their_stamps_say_the_same() {
        let item = |stamp: &str, status: &str| format!("BEGIN:VCALENDAR\r\nBEGIN:VTODO\r\nUID:a\r\nDTSTAMP:{stamp}\r\nLAST-MODIFIED:{stamp}\r\nSEQUENCE:2\r\nSUMMARY:A long title that a writer folds somewhere in the middle of its words, at seventy-five octets\r\nSTATUS:{status}\r\nEND:VTODO\r\nEND:VCALENDAR\r\n");
        let mine = item("20261228T090000Z", "NEEDS-ACTION");
        assert!(same_text(mine.replace("\r\n", "\n").as_bytes(), &mine), "line ends aside");
        assert!(same_text(item("20261228T100000Z", "NEEDS-ACTION").as_bytes(), &mine), "stamps aside");
        let folded = sioul_core::lines::fold(&sioul_core::lines::unfold(&item("20261228T100000Z", "NEEDS-ACTION")));
        assert!(same_text(folded.as_bytes(), &mine), "folding aside");
        assert!(!same_text(item("20261228T100000Z", "COMPLETED").as_bytes(), &mine), "a tick is a change");
        assert!(!same_text(mine.replace("SUMMARY:", "SUMMARY:New ").as_bytes(), &mine));
        assert!(!same_text(mine.replace("STATUS:NEEDS-ACTION\r\n", "STATUS:NEEDS-ACTION\r\nPRIORITY:1\r\n").as_bytes(), &mine), "a line more");
        let card = |rev: &str| format!("BEGIN:VCARD\r\nVERSION:4.0\r\nUID:c\r\nFN:Sam Example\r\nREV:{rev}\r\nEND:VCARD\r\n");
        assert!(same_text(card("20261228T090000Z").as_bytes(), &card("20261228T100000Z")));
    }

    /// A checklist ticked on two devices (25 October 2026): the server's copy
    /// changed meanwhile by its ticks alone, the two merge, every tick kept,
    /// sent back once, nothing set aside. Its words changed on both sides:
    /// the usual conflict, yours set aside.
    #[test]
    fn ticks_on_two_devices_are_both_kept() {
        home();
        let (dav, home) = Dav::start(&["errands"]);
        let task = |marks: [char; 3], stamp: &str, title: &str| {
            format!(
                "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//tests//EN\r\nBEGIN:VTODO\r\nUID:doctor\r\nDTSTAMP:{stamp}\r\nSUMMARY:{title}\r\nDESCRIPTION:Bring:\\n- [{}] Carte Vitale\\n- [{}] Mutuelle card\\n- [{}] Blood test\r\nEND:VTODO\r\nEND:VCALENDAR\r\n",
                marks[0], marks[1], marks[2]
            )
        };
        dav.put("errands", "doctor.ics", &task([' ', ' ', ' '], "20261025T090000Z", "Doctor"));
        let client = client();
        sync_one(&client, "ticks", &home, "errands").unwrap();
        let file = folder("ticks", "errands").join("doctor.ics");
        // Here, the first item ticked; there, by another device, the second.
        std::fs::write(&file, task(['x', ' ', ' '], "20261025T100000Z", "Doctor")).unwrap();
        dav.put("errands", "doctor.ics", &task([' ', 'x', ' '], "20261025T100500Z", "Doctor"));
        let report = sync_one(&client, "ticks", &home, "errands").unwrap();
        assert!(report.conflicts.is_empty(), "{report:?}");
        let both = "- [x] Carte Vitale\\n- [x] Mutuelle card\\n- [ ] Blood test";
        // Read unfolded: written again, its notes' line is folded at 75 octets.
        let unfolded = |text: &str| sioul_core::lines::unfold(text).join("\n");
        let here = unfolded(&std::fs::read_to_string(&file).unwrap());
        assert!(here.contains(both) && here.contains("DTSTAMP:20261025T100500Z"), "the server's, both ticks: {here}");
        // Sent back at the next sync, once: the server holds both ticks too.
        let report = sync_one(&client, "ticks", &home, "errands").unwrap();
        assert_eq!((report.sent, report.conflicts.len()), (1, 0), "{report:?}");
        assert!(unfolded(&dav.items("errands")["doctor.ics"]).contains(both));
        let report = sync_one(&client, "ticks", &home, "errands").unwrap();
        assert_eq!((report.sent, report.received, report.conflicts.len()), (0, 0, 0), "{report:?}");
        // Its words changed on both sides: not a merge.
        std::fs::write(&file, task(['x', 'x', 'x'], "20261025T110000Z", "Doctor at two")).unwrap();
        dav.put("errands", "doctor.ics", &task(['x', 'x', ' '], "20261025T110500Z", "Doctor at three"));
        let report = sync_one(&client, "ticks", &home, "errands").unwrap();
        assert_eq!(report.conflicts.len(), 1, "{report:?}");
        assert!(std::fs::read_to_string(&report.conflicts[0]).unwrap().contains("Doctor at two"));
    }

    /// Regression (16 December 2026: a box unticked here came back ticked, the
    /// merge keeping "the stronger mark" without a base): the version last
    /// synced, kept by the write here (`vdir::write_item`, `keep_base`), is the
    /// merge's base. A box unticked here while another was ticked there: both
    /// kept, the unticked one unticked. The same box changed both ways: the
    /// newer wins, the other version kept among the earlier versions.
    #[test]
    fn a_box_unticked_here_stays_unticked() {
        home();
        let (dav, home) = Dav::start(&["errands"]);
        let task = |marks: [char; 3], stamp: &str| {
            format!(
                "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//tests//EN\r\nBEGIN:VTODO\r\nUID:trip\r\nDTSTAMP:{stamp}\r\nLAST-MODIFIED:{stamp}\r\nSUMMARY:Trip\r\nDESCRIPTION:Bring:\\n- [{}] Passport\\n- [{}] Tickets\\n- [{}] Charger\r\nEND:VTODO\r\nEND:VCALENDAR\r\n",
                marks[0], marks[1], marks[2]
            )
        };
        dav.put("errands", "trip.ics", &task(['x', ' ', ' '], "20261216T080000Z"));
        let client = client();
        sync_one(&client, "unticks", &home, "errands").unwrap();
        let file = folder("unticks", "errands").join("trip.ics");
        let unfolded = |text: &str| sioul_core::lines::unfold(text).join("\n");
        // Here, Passport unticked (through the one door, which keeps the base); there, Tickets ticked.
        vdir::write_item(&file, &task([' ', ' ', ' '], "20261216T090000Z")).unwrap();
        dav.put("errands", "trip.ics", &task(['x', 'x', ' '], "20261216T085000Z"));
        let report = sync_one(&client, "unticks", &home, "errands").unwrap();
        assert!(report.conflicts.is_empty(), "{report:?}");
        let here = unfolded(&std::fs::read_to_string(&file).unwrap());
        assert!(here.contains("- [ ] Passport\\n- [x] Tickets\\n- [ ] Charger"), "unticked stays unticked: {here}");
        let report = sync_one(&client, "unticks", &home, "errands").unwrap();
        assert_eq!(report.sent, 1, "{report:?}");
        assert!(unfolded(&dav.items("errands")["trip.ics"]).contains("- [ ] Passport\\n- [x] Tickets"));
        // The same box: done here (newer), skipped there: the newer wins, the server's kept aside.
        vdir::write_item(&file, &task(['x', 'x', ' '], "20261216T110000Z")).unwrap();
        dav.put("errands", "trip.ics", &task(['-', 'x', ' '], "20261216T100000Z"));
        let report = sync_one(&client, "unticks", &home, "errands").unwrap();
        assert!(report.conflicts.is_empty(), "yours won: nothing to say {report:?}");
        assert!(unfolded(&std::fs::read_to_string(&file).unwrap()).contains("- [x] Passport\\n- [x] Tickets"));
        sync_one(&client, "unticks", &home, "errands").unwrap();
        // Older here: the server's wins, yours set aside and said.
        vdir::write_item(&file, &task([' ', 'x', ' '], "20261216T120000Z")).unwrap();
        dav.put("errands", "trip.ics", &task(['-', 'x', ' '], "20261216T130000Z"));
        let report = sync_one(&client, "unticks", &home, "errands").unwrap();
        assert_eq!(report.conflicts.len(), 1, "{report:?}");
        assert!(unfolded(&std::fs::read_to_string(&file).unwrap()).contains("- [-] Passport"));
        assert!(unfolded(&std::fs::read_to_string(&report.conflicts[0]).unwrap()).contains("- [ ] Passport"));
    }

    /// Regression (review 25 R25-1: `shared_with` was saved for address books
    /// alone, so every calendar and list counted one person): a calendar and
    /// a task list listed with their sharees, through `make_listed`, count them
    /// in their audience; a listing that does not answer `oc:invite` keeps
    /// what was known.
    #[test]
    fn a_shared_calendar_s_audience_comes_from_its_listing() {
        home();
        let account = "a3-register";
        let listed = |id: &str, component: &str, known: bool, sharees: &[&str]| Listed {
            kind: Kind::Calendars,
            url: format!("https://dav.example.org/cal/{id}/"),
            id: id.into(),
            name: id.into(),
            color: None,
            read_only: false,
            ctag: None,
            sync_token: None,
            components: vec![component.into()],
            transparent: false,
            transp_known: false,
            owned: Some(true),
            writers: Vec::new(),
            writers_known: known,
            shared_with: sharees.iter().map(|s| (*s).to_string()).collect(),
            published: false,
            owner_name: String::new(),
            busy_only: false,
        };
        sioul_core::config::stand_ins_only();
        make_listed(account, &[listed("family", "VEVENT", true, &["sam@example.org"]), listed("errands", "VTODO", true, &["sam@example.org", "kim@example.org"]), listed("mine", "VTODO", true, &[])]).unwrap();
        let audience = |id: &str| vdir::collections(Kind::Calendars).into_iter().find(|c| c.account == account && c.id == id).unwrap().audience();
        assert_eq!((audience("family"), audience("errands"), audience("mine")), (2, 3, 1));
        // The next listing says nothing of its sharees: what was known stays.
        make_listed(account, &[listed("family", "VEVENT", false, &[])]).unwrap();
        assert_eq!(audience("family"), 2);
        // It says the sharing ended: one again.
        make_listed(account, &[listed("family", "VEVENT", true, &[])]).unwrap();
        assert_eq!(audience("family"), 1);
    }

    /// Regression (review 31 R31-2: `mark_alone` ran only when a pull fetched something): a
    /// task list of the person alone, its items synced before the mark existed, its ctag
    /// unchanged, has every item marked by the next listing; shared from that listing on, what
    /// it held alone stays marked and what comes later is not.
    #[test]
    fn a_quiet_list_s_items_are_marked_on_the_next_sync() {
        home();
        let account = "r31-quiet";
        let listed = |sharees: &[&str]| Listed {
            kind: Kind::Calendars,
            url: "https://dav.example.org/cal/quiet/".into(),
            id: "quiet".into(),
            name: "quiet".into(),
            color: None,
            read_only: false,
            ctag: Some("same".into()),
            sync_token: None,
            components: vec!["VTODO".into()],
            transparent: false,
            transp_known: false,
            owned: Some(true),
            writers: Vec::new(),
            writers_known: true,
            shared_with: sharees.iter().map(|s| (*s).to_string()).collect(),
            published: false,
            owner_name: String::new(),
            busy_only: false,
        };
        sioul_core::config::stand_ins_only();
        make_listed(account, &[listed(&[])]).unwrap();
        let path = vdir::state_path(account, Kind::Calendars, "quiet");
        let mut state = State::load(&path);
        state.items = vec![vdir::ItemState { href: "/cal/quiet/a.ics".into(), file: "a.ics".into(), ..Default::default() }];
        state.save(&path).unwrap();
        assert!(!State::load(&path).items[0].made, "synced before the mark");
        // Shared with someone at this listing: what it held alone is still the person's.
        make_listed(account, &[listed(&["sam@example.org"])]).unwrap();
        let state = State::load(&path);
        assert!(state.items[0].made, "marked though nothing was pulled");
        assert!(!state.alone("quiet"), "shared from now on");
        let mut state = state;
        state.items.push(vdir::ItemState { href: "/cal/quiet/b.ics".into(), file: "b.ics".into(), ..Default::default() });
        state.save(&path).unwrap();
        make_listed(account, &[listed(&["sam@example.org"])]).unwrap();
        assert!(!State::load(&path).items[1].made, "shared: a later item is not marked");
    }

    /// Shared ties A1 on the stand-in server (review 25 R25-3): a task made an
    /// appointment in a calendar that takes both goes as one PUT at its own
    /// address, with If-Match, no DELETE; the second device's copy changes
    /// type and keeps its UID. Made a task again while the other person
    /// changed the appointment first: the PUT is refused (412), the server's
    /// appointment comes back, the task is kept among the earlier versions,
    /// and the sync says so by its title.
    #[test]
    fn a_conversion_in_place_is_one_put_and_its_undoing_is_said() {
        home();
        let (dav, home) = Dav::start(&["both"]);
        let todo = |title: &str, stamp: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//tests//EN\r\nBEGIN:VTODO\r\nUID:conv-1\r\nDTSTAMP:{stamp}\r\nSUMMARY:{title}\r\nEND:VTODO\r\nEND:VCALENDAR\r\n");
        let vevent = |title: &str, stamp: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//tests//EN\r\nBEGIN:VEVENT\r\nUID:conv-1\r\nDTSTAMP:{stamp}\r\nDTSTART:20300301T090000Z\r\nDTEND:20300301T100000Z\r\nSUMMARY:{title}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        dav.put("both", "conv-1.ics", &todo("Dentist", "20261223T080000Z"));
        let client = client();
        sync_one(&client, "conv-a", &home, "both").unwrap();
        sync_one(&client, "conv-b", &home, "both").unwrap();
        let (file_a, file_b) = (folder("conv-a", "both").join("conv-1.ics"), folder("conv-b", "both").join("conv-1.ics"));
        assert!(std::fs::read_to_string(&file_b).unwrap().contains("BEGIN:VTODO"));
        // Here, made an appointment in place: the same file, the same UID.
        vdir::write_item(&file_a, &vevent("Dentist", "20261223T090000Z")).unwrap();
        let before = dav.seen().len();
        let report = sync_one(&client, "conv-a", &home, "both").unwrap();
        assert!(report.conflicts.is_empty() && report.type_back.is_empty(), "{report:?}");
        let asked: Vec<String> = dav.seen()[before..].to_vec();
        assert_eq!(asked.iter().filter(|r| r.starts_with("PUT")).count(), 1, "one PUT: {asked:?}");
        assert!(!asked.iter().any(|r| r.starts_with("DELETE")), "no DELETE: {asked:?}");
        assert!(dav.if_matches().iter().any(|m| !m.is_empty()), "sent with If-Match");
        assert!(dav.items("both")["conv-1.ics"].contains("BEGIN:VEVENT"));
        // The second device: its copy is an appointment now, of the same UID.
        sync_one(&client, "conv-b", &home, "both").unwrap();
        let there = std::fs::read_to_string(&file_b).unwrap();
        assert!(there.contains("BEGIN:VEVENT") && !there.contains("BEGIN:VTODO") && there.contains("UID:conv-1"), "{there}");
        // Made a task again here, while the other person moved the appointment first.
        vdir::write_item(&file_a, &todo("Dentist", "20261223T100000Z")).unwrap();
        dav.put("both", "conv-1.ics", &vevent("Dentist, moved", "20261223T095000Z"));
        let report = sync_one(&client, "conv-a", &home, "both").unwrap();
        assert_eq!(report.type_back, [("event".to_string(), "Dentist, moved".to_string())], "said by its title: {report:?}");
        assert_eq!(report.conflicts.len(), 1, "the task kept among the earlier versions: {report:?}");
        assert!(std::fs::read_to_string(&report.conflicts[0]).unwrap().contains("BEGIN:VTODO"));
        assert!(std::fs::read_to_string(&file_a).unwrap().contains("BEGIN:VEVENT"));
    }

    /// Two people, one shared task (merge by lines, 23 December 2026): a tie
    /// added here, another there with a new title: both ties and the new
    /// title kept, nothing set aside, the merge sent back once. A repeating
    /// task changed both ways is still set aside, and so is a change made
    /// without a kept version (a file written by another program).
    #[test]
    fn two_people_s_lines_merge_and_a_repeat_is_still_set_aside() {
        home();
        let (dav, home) = Dav::start(&["shared"]);
        let task = |stamp: &str, title: &str, extra: &[&str]| {
            let mut text = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//tests//EN\r\nBEGIN:VTODO\r\nUID:shop\r\nDTSTAMP:{stamp}\r\nLAST-MODIFIED:{stamp}\r\nSUMMARY:{title}\r\n");
            for line in extra {
                text.push_str(line);
                text.push_str("\r\n");
            }
            text + "END:VTODO\r\nEND:VCALENDAR\r\n"
        };
        let (one, two) = ("X-SIOUL-LINK;LINKREL=related;VALUE=URI:uid:meal-1", "X-SIOUL-LINK;LINKREL=related;VALUE=URI:uid:meal-2");
        dav.put("shared", "shop.ics", &task("20261223T080000Z", "Courses", &[]));
        let client = client();
        sync_one(&client, "lines", &home, "shared").unwrap();
        let file = folder("lines", "shared").join("shop.ics");
        let unfolded = |text: &str| sioul_core::lines::unfold(text);
        vdir::write_item(&file, &task("20261223T090000Z", "Courses", &[one])).unwrap();
        dav.put("shared", "shop.ics", &task("20261223T091000Z", "Courses du samedi", &[two]));
        let report = sync_one(&client, "lines", &home, "shared").unwrap();
        assert!(report.conflicts.is_empty(), "{report:?}");
        let here = unfolded(&std::fs::read_to_string(&file).unwrap());
        for line in [one, two, "SUMMARY:Courses du samedi"] {
            assert!(here.iter().any(|l| l == line), "{line}: {here:?}");
        }
        // Review 26 R26-6: the other person changes it again before the merge reached the server.
        // The merge's base is the server's version it merged with: a second merge, nothing set aside.
        let three = "X-SIOUL-LINK;LINKREL=related;VALUE=URI:uid:meal-3";
        dav.put("shared", "shop.ics", &task("20261223T092000Z", "Courses du samedi", &[two, three]));
        let report = sync_one(&client, "lines", &home, "shared").unwrap();
        assert!(report.conflicts.is_empty(), "two edits in a row merge: {report:?}");
        let here = unfolded(&std::fs::read_to_string(&file).unwrap());
        for line in [one, two, three] {
            assert!(here.iter().any(|l| l == line), "{line}: {here:?}");
        }
        let report = sync_one(&client, "lines", &home, "shared").unwrap();
        assert_eq!(report.sent, 1, "{report:?}");
        let there = unfolded(&dav.items("shared")["shop.ics"]);
        assert!(there.iter().any(|l| l == one) && there.iter().any(|l| l == two) && there.iter().any(|l| l == three), "{there:?}");
        // A repeat: a tie here, a title there: set aside, as before.
        let weekly = "RRULE:FREQ=WEEKLY";
        dav.put("shared", "shop.ics", &task("20261223T100000Z", "Courses", &[weekly]));
        sync_one(&client, "lines", &home, "shared").unwrap();
        vdir::write_item(&file, &task("20261223T110000Z", "Courses", &[weekly, one])).unwrap();
        dav.put("shared", "shop.ics", &task("20261223T111000Z", "Courses B", &[weekly]));
        let report = sync_one(&client, "lines", &home, "shared").unwrap();
        assert_eq!(report.conflicts.len(), 1, "a repeat is never merged: {report:?}");
        assert!(unfolded(&std::fs::read_to_string(&file).unwrap()).iter().any(|l| l == "SUMMARY:Courses B"));
        // Without a kept version (written behind Sioul's back): set aside, as before.
        dav.put("shared", "shop.ics", &task("20261223T120000Z", "Courses", &[]));
        sync_one(&client, "lines", &home, "shared").unwrap();
        std::fs::write(&file, task("20261223T130000Z", "Courses", &[one])).unwrap();
        dav.put("shared", "shop.ics", &task("20261223T131000Z", "Courses C", &[]));
        let report = sync_one(&client, "lines", &home, "shared").unwrap();
        assert_eq!(report.conflicts.len(), 1, "no base, no merge: {report:?}");
    }

    /// An event another program saved without Sioul's lines (Thunderbird's
    /// releases, Outlook's add-in): its change kept, the lines back here and
    /// on the server, on two devices that both saw it, nothing set aside. A
    /// line taken off in Sioul after that program wrote stays off on both.
    #[test]
    fn lines_another_program_dropped_come_back_and_one_taken_off_does_not() {
        home();
        let (dav, home) = Dav::start(&["agenda"]);
        let event = |prodid: &str, title: &str, extra: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:{prodid}\r\nBEGIN:VEVENT\r\nUID:class\r\nDTSTAMP:20261224T080000Z\r\nDTSTART:20991104T090000Z\r\nDTEND:20991104T100000Z\r\nSUMMARY:{title}\r\n{extra}END:VEVENT\r\nEND:VCALENDAR\r\n");
        let (sioul, thunderbird) = ("-//Sioul//Sioul//EN", "-//Mozilla.org/NONSGML Mozilla Calendar V1.1//EN");
        let own = "X-SIOUL-BEFORE:PT15M\r\nX-SIOUL-LINK;LINKREL=related;VALUE=URI:uid:a\r\nX-SIOUL-LINK;LINKREL=related;VALUE=URI:uid:b\r\n";
        dav.put("agenda", "class.ics", &event(sioul, "Class", own));
        let client = client();
        let sync = |account: &str| {
            let report = sync_one(&client, account, &home, "agenda").unwrap();
            assert!(report.conflicts.is_empty() && report.problems.is_empty(), "{account}: {report:?}");
            report
        };
        let here = |account: &str| std::fs::read_to_string(folder(account, "agenda").join("class.ics")).unwrap();
        let ours = |text: &str| text.matches("X-SIOUL-").count();
        sync("desk");
        sync("phone");
        dav.put("agenda", "class.ics", &event(thunderbird, "Class, room 2", "X-SIOUL-LINK;LINKREL=related;VALUE=URI:uid:b\r\n"));
        // Both see it before either sends.
        sync("desk");
        sync("phone");
        for account in ["desk", "phone"] {
            assert!(ours(&here(account)) == 3 && here(account).contains("SUMMARY:Class, room 2"), "{}", here(account));
        }
        assert_eq!(sync("desk").sent, 1);
        sync("phone");
        assert_eq!((sync("desk").sent, sync("phone").sent), (0, 0), "settled");
        assert_eq!(dav.items("agenda")["class.ics"], here("phone"));
        assert_eq!(ours(&here("phone")), 3);
        // It saves again, this time with every line; the phone then takes the last off before the desk looks.
        dav.put("agenda", "class.ics", &event(thunderbird, "Class, room 3", own));
        sync("phone");
        vdir::write_item(&folder("phone", "agenda").join("class.ics"), &event(thunderbird, "Class, room 3", "")).unwrap();
        assert_eq!(sync("phone").sent, 1);
        sync("desk");
        assert_eq!((ours(&here("desk")), sync("desk").sent), (0, 0), "{}", here("desk"));
        assert!(here("desk").contains("SUMMARY:Class, room 3") && here("desk").contains(sioul));
    }

    /// A meeting you organize (decision 7 of the event card, 5 November
    /// 2026), ticked on two devices: the sync's put-back of a merge goes
    /// through `agenda::may_change`, which refuses every meeting with
    /// others, yours too (the organizer's door is the window's alone): the
    /// server's copy is kept, yours set aside, no merge sent back; and the
    /// meeting is never rewritten in another form (`own_form_of`, `upgrade`).
    #[test]
    fn a_meeting_you_organize_is_never_put_back_by_the_sync() {
        home();
        let (dav, home) = Dav::start(&["work"]);
        let meeting = |marks: [char; 2], stamp: &str| {
            format!(
                "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//tests//EN\r\nBEGIN:VEVENT\r\nUID:planning\r\nDTSTAMP:{stamp}\r\nDTSTART:20991110T090000Z\r\nDTEND:20991110T100000Z\r\nSUMMARY:Planning\r\nORGANIZER:mailto:jane@example.org\r\nATTENDEE;PARTSTAT=NEEDS-ACTION:mailto:anne@example.net\r\nDESCRIPTION:Bring:\\n- [{}] Plans\\n- [{}] Budget\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
                marks[0], marks[1]
            )
        };
        dav.put("work", "planning.ics", &meeting([' ', ' '], "20261105T090000Z"));
        let client = client();
        sync_one(&client, "organized", &home, "work").unwrap();
        let file = folder("organized", "work").join("planning.ics");
        std::fs::write(&file, meeting(['x', ' '], "20261105T100000Z")).unwrap();
        let theirs = meeting([' ', 'x'], "20261105T100500Z");
        dav.put("work", "planning.ics", &theirs);
        let before = puts(&dav).len();
        let report = sync_one(&client, "organized", &home, "work").unwrap();
        assert_eq!(report.conflicts.len(), 1, "yours set aside, never merged: {report:?}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), theirs, "the server's copy as it came");
        let report = sync_one(&client, "organized", &home, "work").unwrap();
        assert_eq!((report.sent, report.conflicts.len()), (0, 0), "nothing put back: {report:?}");
        // Yours was tried once over its old copy, and refused (412): no merge went there.
        assert!(puts(&dav).iter().skip(before).all(|p| p.ends_with(" 412")), "no PUT of a merge: {:?}", dav.seen());
        assert_eq!(dav.items("work")["planning.ics"], theirs);
    }

    /// A meeting you organize whose move here was set aside for its
    /// server's version, in which Bob answered meanwhile (the second
    /// review's N3, its scenario turned; review of 1e8551e, F10): Anne's
    /// invitation of the version the server keeps, still unsent, stays; the
    /// move's update and Carl's cancellation (the server's version still
    /// asks Carl) go; another meeting's message, someone else's and a message
    /// of no iTIP stay; said once, the guest its server tells named (N8). A
    /// version another app moved since (a later SEQUENCE): Anne and Carl get
    /// an invitation of it, drafted from the same account. Someone else's
    /// meeting: nothing.
    #[test]
    fn a_meeting_set_aside_keeps_what_its_guests_still_need() {
        home();
        let own = vec!["jane@example.org".to_string()];
        let account = "set-aside-meeting";
        let dir = sioul_core::config::data_dir().join("calendars").join(account).join("work");
        let state = state_dir().join("dav").join(account);
        std::fs::create_dir_all(&state).unwrap();
        std::fs::write(state.join("scheduling.toml"), "auto = true\naddresses = [\"jane@example.org\"]\nchecked = 4102444800\n").unwrap();
        let agreed = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:set-aside-1\r\nDTSTAMP:20261105T090000Z\r\nSEQUENCE:0\r\nDTSTART:20991110T090000Z\r\nDTEND:20991110T100000Z\r\nSUMMARY:Planning\r\nORGANIZER:mailto:jane@example.org\r\nATTENDEE;SCHEDULE-AGENT=CLIENT:mailto:anne@example.net\r\nATTENDEE;PARTSTAT=NEEDS-ACTION:mailto:bob@example.net\r\nATTENDEE;SCHEDULE-AGENT=CLIENT:mailto:carl@example.net\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let theirs = agreed.replace("PARTSTAT=NEEDS-ACTION:mailto:bob", "PARTSTAT=ACCEPTED:mailto:bob");
        let mine = agreed.replace("DTSTART:20991110T090000Z", "DTSTART:20991110T110000Z").replace("DTEND:20991110T100000Z", "DTEND:20991110T120000Z").replace("SEQUENCE:0", "SEQUENCE:1").replace("ATTENDEE;SCHEDULE-AGENT=CLIENT:mailto:carl@example.net\r\n", "");
        let saved = |to: &str, ics: Option<String>| {
            let mut draft = sioul_core::compose::Draft::new("jane");
            draft.to = vec![to.to_string()];
            draft.calendar = ics;
            draft.save().unwrap();
            draft.id
        };
        let itip = |method: &str, uid: &str, organizer: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nMETHOD:{method}\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nORGANIZER:mailto:{organizer}\r\nATTENDEE:mailto:anne@example.net\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        let invitation = saved("Anne <anne@example.net>", sioul_core::organizer::request(agreed));
        let update = saved("Anne <anne@example.net>", sioul_core::organizer::request(&mine));
        let off = saved("carl@example.net", sioul_core::organizer::cancel(agreed, &["carl@example.net".into()], false));
        let other = saved("anne@example.net", Some(itip("REQUEST", "another", "jane@example.org")));
        let reply = saved("anne@example.net", Some(itip("REPLY", "set-aside-1", "boss@example.org")));
        let plain = saved("anne@example.net", None);
        assert_eq!(set_aside_meeting(&dir, Some(true), &mine.replace("ORGANIZER:mailto:jane", "ORGANIZER:mailto:boss"), &theirs, &own, &[]), None, "someone else's meeting");
        let said = set_aside_meeting(&dir, Some(true), &mine, &theirs, &own, &[]).unwrap();
        assert_eq!(said, MeetingSetAside { summary: "Planning".into(), withdrawn: 2, invited: Vec::new(), served: vec!["bob@example.net".into()], deleted: false, reinvited: Vec::new() });
        let here = |id: &str| sioul_core::compose::Draft::by_id(id).is_some();
        assert!(here(&invitation) && !here(&update) && !here(&off), "the invitation still true stays; the update and the cancellation go");
        assert!(here(&other) && here(&reply) && here(&plain), "the others stay");
        let drafts = |uid: &str| sioul_core::compose::Draft::all().into_iter().filter(|d| d.calendar.as_deref().is_some_and(|ics| ics.contains(&format!("UID:{uid}")) && ics.contains("METHOD:REQUEST"))).collect::<Vec<_>>();
        assert_eq!(drafts("set-aside-1").len(), 1, "nothing more drafted");
        // Moved by another app since: a version Anne and Carl did not hear.
        let update = saved("Anne <anne@example.net>", sioul_core::organizer::request(&mine));
        let off = saved("carl@example.net", sioul_core::organizer::cancel(agreed, &["carl@example.net".into()], false));
        let elsewhere = theirs.replace("DTSTART:20991110T090000Z", "DTSTART:20991110T100000Z").replace("DTEND:20991110T100000Z", "DTEND:20991110T110000Z").replace("SEQUENCE:0", "SEQUENCE:1");
        let said = set_aside_meeting(&dir, Some(true), &mine, &elsewhere, &own, &[]).unwrap();
        assert_eq!((said.withdrawn, said.invited.clone()), (3, vec!["anne@example.net".to_string(), "carl@example.net".to_string()]), "{said:?}");
        assert!(!here(&invitation) && !here(&update) && !here(&off));
        let again = drafts("set-aside-1");
        assert!(again.len() == 1 && again[0].account == "jane" && again[0].to.len() == 2 && again[0].calendar.as_deref().unwrap().contains("DTSTART:20991110T100000Z"), "{again:?}");
        for draft in again {
            draft.discard();
        }
        for id in [other, reply, plain] {
            sioul_core::compose::Draft::by_id(&id).unwrap().discard();
        }
        let _ = std::fs::remove_dir_all(&state);
    }

    /// A meeting its server took without saying its ETag (sabre schedules
    /// it: its copy holds SCHEDULE-STATUS, no SCHEDULE-FORCE-SEND), the pull
    /// that would have brought that copy cut short (the third review's R3,
    /// its scenario turned): a later change here is never sent with an empty
    /// If-Match, which sabre takes as no condition and would mail Anne the
    /// forced change again. The next pull brings the server's copy, which is
    /// that write, so the change here stays, no conflict; the push after sends
    /// it over that copy's ETag. Never an empty If-Match.
    #[test]
    fn a_write_whose_etag_was_not_said_waits_for_the_pull() {
        home();
        let (dav, home) = Dav::start(&["work"]);
        dav.schedules();
        let meeting = |place: &str, anne: &str, more: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//tests//EN\r\nBEGIN:VEVENT\r\nUID:unsaid-etag\r\nDTSTAMP:20261105T090000Z\r\nDTSTART:20991110T090000Z\r\nDTEND:20991110T100000Z\r\nSUMMARY:Planning\r\nLOCATION:{place}\r\nORGANIZER:mailto:jane@example.org\r\nATTENDEE{anne}:mailto:anne@example.net\r\n{more}END:VEVENT\r\nEND:VCALENDAR\r\n");
        dav.put("work", "planning.ics", &meeting("Room 2", "", ""));
        let client = client();
        sync_one(&client, "unsaid-etag", &home, "work").unwrap();
        let file = folder("unsaid-etag", "work").join("planning.ics");
        // The place changed, Anne's server asked to tell Anne (forced); the pull after the push cut short.
        std::fs::write(&file, meeting("Hall", ";SCHEDULE-FORCE-SEND=REQUEST", "")).unwrap();
        dav.fault(nth(1, |r| r.method == "REPORT" && r.body.contains("calendar-multiget"), Fault::Drop));
        assert!(sync_one(&client, "unsaid-etag", &home, "work").is_err(), "its pull cut short");
        assert_eq!(state_of("unsaid-etag", "work").items[0].etag, "", "taken, its ETag unsaid");
        assert!(!dav.items("work")["planning.ics"].contains("FORCE"), "the server sent it and kept no force");
        // Bob added here, Anne's force taken out (`organized::plan`, the sync agreed on that write).
        let mine = meeting("Hall", "", "ATTENDEE;SCHEDULE-AGENT=CLIENT:mailto:bob@example.net\r\n");
        std::fs::write(&file, &mine).unwrap();
        let before = puts(&dav).len();
        let report = sync_one(&client, "unsaid-etag", &home, "work").unwrap();
        assert_eq!(puts(&dav).len(), before, "nothing sent before the pull: {:?}", dav.seen());
        assert!(report.conflicts.is_empty() && report.meetings.is_empty(), "the server's copy is that write: no conflict: {report:?}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), mine, "your change stays");
        assert_ne!(state_of("unsaid-etag", "work").items[0].etag, "", "its ETag known now");
        sync_one(&client, "unsaid-etag", &home, "work").unwrap();
        assert!(puts(&dav).iter().skip(before).any(|p| p.ends_with(" 204")) && dav.items("work")["planning.ics"].contains("bob@example.net"), "sent over that copy: {:?}", dav.seen());
        assert!(dav.if_matches().iter().all(|m| !m.is_empty()), "never an empty If-Match: {:?}", dav.if_matches());
    }

    /// A meeting you organize deleted here (its cancellation to Anne in
    /// Drafts), changed on its server before the deletion reached it (Bob
    /// accepted there): the DELETE is refused (412), the meeting comes back,
    /// said once, and Anne's cancellation is withdrawn, since the server's
    /// version still asks Anne (the third review's R8). An event of no guest
    /// deleted so is said by its title. Said once: the next sync says nothing.
    #[test]
    fn a_deletion_its_server_refused_comes_back_said_once() {
        home();
        sioul_core::agenda::own_addresses_here(Some(&["jane@example.org"]));
        let (dav, home) = Dav::start(&["work"]);
        let meeting = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//tests//EN\r\nBEGIN:VEVENT\r\nUID:refused-deletion\r\nDTSTAMP:20261105T090000Z\r\nSEQUENCE:0\r\nDTSTART:20991110T090000Z\r\nDTEND:20991110T100000Z\r\nSUMMARY:Planning\r\nORGANIZER:mailto:jane@example.org\r\nATTENDEE;SCHEDULE-AGENT=CLIENT:mailto:anne@example.net\r\nATTENDEE;PARTSTAT=NEEDS-ACTION:mailto:bob@example.net\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        dav.put("work", "planning.ics", meeting);
        dav.put("work", "lunch.ics", &event("refused-lunch", "Lunch"));
        let client = client();
        sync_one(&client, "refused-deletion", &home, "work").unwrap();
        let dir = folder("refused-deletion", "work");
        let mut cancel = sioul_core::compose::Draft::new("jane");
        cancel.to = vec!["anne@example.net".into()];
        cancel.calendar = sioul_core::organizer::cancel(meeting, &[], true);
        cancel.save().unwrap();
        std::fs::remove_file(dir.join("planning.ics")).unwrap();
        std::fs::remove_file(dir.join("lunch.ics")).unwrap();
        let theirs = meeting.replace("PARTSTAT=NEEDS-ACTION:mailto:bob", "PARTSTAT=ACCEPTED:mailto:bob");
        dav.put("work", "planning.ics", &theirs);
        dav.put("work", "lunch.ics", &event("refused-lunch", "Lunch at noon"));
        let report = sync_one(&client, "refused-deletion", &home, "work").unwrap();
        sioul_core::agenda::own_addresses_here(None);
        assert_eq!(std::fs::read_to_string(dir.join("planning.ics")).unwrap(), theirs, "back as its server keeps it");
        assert!(dir.join("lunch.ics").exists() && report.conflicts.is_empty(), "{report:?}");
        assert_eq!(report.meetings, [MeetingSetAside { summary: "Planning".into(), withdrawn: 1, invited: Vec::new(), served: Vec::new(), deleted: true, reinvited: Vec::new() }], "said once, with the cancellation withdrawn");
        assert!(sioul_core::compose::Draft::by_id(&cancel.id).is_none(), "Anne's cancellation withdrawn: the meeting stands");
        assert_eq!(report.undeleted, [("event".to_string(), "Lunch at noon".to_string())]);
        let again = sync_one(&client, "refused-deletion", &home, "work").unwrap();
        assert!(again.meetings.is_empty() && again.undeleted.is_empty(), "said once: {again:?}");
    }

    // ---- The review of round 4 (ab79db0): each probe turned.

    /// A server that answers as the stand-in, its multiget without any
    /// getetag and its GET without an ETag header (`fetch`'s two ways); its
    /// listing still says them.
    struct NoEtagAtFetch(Arc<Dav>);
    impl super::stand_in::Server for NoEtagAtFetch {
        fn misbehaves(&self, r: &super::stand_in::Request) -> Option<Fault> {
            super::stand_in::Server::misbehaves(self.0.as_ref(), r)
        }
        fn answer(&self, r: &super::stand_in::Request) -> super::stand_in::Reply {
            let mut reply = super::stand_in::Server::answer(self.0.as_ref(), r);
            if r.method == "REPORT" && r.body.contains("calendar-multiget") {
                while let Some(start) = reply.body.find("<d:getetag>") {
                    let end = reply.body[start..].find("</d:getetag>").unwrap() + start + "</d:getetag>".len();
                    reply.body.replace_range(start..end, "");
                }
            }
            if r.method == "GET" {
                reply.headers.retain(|(n, _)| !n.eq_ignore_ascii_case("ETag"));
            }
            reply
        }
    }

    /// A server that answers as the stand-in, every PUT without an ETag.
    struct NoEtagAtPut(Arc<Dav>);
    impl super::stand_in::Server for NoEtagAtPut {
        fn misbehaves(&self, r: &super::stand_in::Request) -> Option<Fault> {
            super::stand_in::Server::misbehaves(self.0.as_ref(), r)
        }
        fn answer(&self, r: &super::stand_in::Request) -> super::stand_in::Reply {
            let mut reply = super::stand_in::Server::answer(self.0.as_ref(), r);
            if r.method == "PUT" {
                reply.headers.retain(|(n, _)| !n.eq_ignore_ascii_case("ETag"));
            }
            reply
        }
    }

    /// A calendar whose server schedules for jane@example.org, yours there
    /// (`server_tells`), after its first sync.
    fn scheduled_here(account: &str, calendar: &str) {
        let state = state_dir().join("dav").join(account);
        std::fs::create_dir_all(&state).unwrap();
        std::fs::write(state.join("scheduling.toml"), "auto = true\naddresses = [\"jane@example.org\"]\nchecked = 4102444800\n").unwrap();
        let path = vdir::state_path(account, Kind::Calendars, calendar);
        let mut kept = State::load(&path);
        kept.owned = Some(true);
        kept.save(&path).unwrap();
    }

    /// The PUTs' bodies, and the sync state's agreed hash of `file` when the
    /// first PUT is asked and at the first request after it; at that first
    /// PUT, `then` is written into `file` (a save made while it is sent).
    #[allow(clippy::type_complexity)]
    fn while_sent(dav: &Dav, file: &Path, then: &str) -> (Arc<std::sync::Mutex<Vec<String>>>, Arc<std::sync::Mutex<(Option<String>, Option<String>)>>) {
        let bodies: Arc<std::sync::Mutex<Vec<String>>> = Arc::default();
        let agreed: Arc<std::sync::Mutex<(Option<String>, Option<String>)>> = Arc::default();
        let (file, then, b, a) = (file.to_path_buf(), then.to_string(), bodies.clone(), agreed.clone());
        let mut step = 0;
        dav.fault(move |r: &super::stand_in::Request| {
            if r.method == "PUT" {
                b.lock().unwrap().push(r.body.clone());
            }
            match step {
                0 if r.method == "PUT" => {
                    a.lock().unwrap().0 = vdir::agreed_hash(&file);
                    std::fs::write(&file, &then).unwrap();
                    step = 1;
                }
                1 => {
                    a.lock().unwrap().1 = vdir::agreed_hash(&file);
                    step = 2;
                }
                _ => {}
            }
            None
        });
        (bodies, agreed)
    }

    fn scheduled_meeting(uid: &str, place: &str, anne: &str, more: &str) -> String {
        format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//tests//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261105T090000Z\r\nDTSTART:20991110T090000Z\r\nDTEND:20991110T100000Z\r\nSUMMARY:Planning\r\nLOCATION:{place}\r\nORGANIZER:mailto:jane@example.org\r\nATTENDEE{anne}:mailto:anne@example.net\r\n{more}END:VEVENT\r\nEND:VCALENDAR\r\n")
    }

    /// R4-A: Bob added in a second save made while the forced place change
    /// (Anne told by the server) is sent, its server answering without an
    /// ETag. The state is saved right after the PUT went (a save then sees
    /// it agreed); the second save, planned before, kept Anne's force: the
    /// pull keeps that save without it (Anne's view does not change), and
    /// the next push sends Bob alone. Anne is mailed once.
    #[test]
    fn a_save_during_the_push_never_sends_its_force_twice() {
        home();
        sioul_core::agenda::own_addresses_here(Some(&["jane@example.org"]));
        let (dav, home) = Dav::start(&["work"]);
        dav.schedules();
        dav.put("work", "planning.ics", &scheduled_meeting("r4a", "Room 2", "", ""));
        let client = client();
        sync_one(&client, "r4a-race", &home, "work").unwrap();
        scheduled_here("r4a-race", "work");
        let file = folder("r4a-race", "work").join("planning.ics");
        let forced = scheduled_meeting("r4a", "Hall", ";SCHEDULE-FORCE-SEND=REQUEST", "");
        std::fs::write(&file, &forced).unwrap();
        let second = scheduled_meeting("r4a", "Hall", ";SCHEDULE-FORCE-SEND=REQUEST", "ATTENDEE;SCHEDULE-AGENT=CLIENT:mailto:bob@example.net\r\n");
        let (bodies, agreed) = while_sent(&dav, &file, &second);
        let report = sync_one(&client, "r4a-race", &home, "work").unwrap();
        let forced_hash = vdir::content_hash(forced.as_bytes());
        assert_eq!(agreed.lock().unwrap().1.as_deref(), Some(forced_hash.as_str()), "saved right after the PUT went");
        assert!(report.conflicts.is_empty() && report.meetings.is_empty(), "{report:?}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), scheduled_meeting("r4a", "Hall", "", "ATTENDEE;SCHEDULE-AGENT=CLIENT:mailto:bob@example.net\r\n"), "the second save kept, Anne's force out");
        sync_one(&client, "r4a-race", &home, "work").unwrap();
        sioul_core::agenda::own_addresses_here(None);
        let bodies = bodies.lock().unwrap().clone();
        assert_eq!(bodies.len(), 2, "{bodies:?}");
        assert!(bodies[0].contains("SCHEDULE-FORCE-SEND=REQUEST:mailto:anne") && !bodies[1].contains("SCHEDULE-FORCE-SEND") && bodies[1].contains("bob@example.net"), "Anne asked once: {bodies:?}");
        assert!(dav.if_matches().iter().all(|m| !m.is_empty()));
    }

    /// R4-G: Undo pressed while a forced place change is sent (its server
    /// answering without an ETag), before the state said it agreed: the
    /// Undo's version (the old place, no force) would tell Anne nothing, the
    /// server not sending a place alone. It is set aside for the server's
    /// copy, which says what Anne was told, said once as a meeting set
    /// aside; nothing more is sent.
    #[test]
    fn an_undo_during_the_push_is_set_aside_for_what_the_guests_were_told() {
        home();
        sioul_core::agenda::own_addresses_here(Some(&["jane@example.org"]));
        let (dav, home) = Dav::start(&["work"]);
        dav.schedules();
        dav.put("work", "planning.ics", &scheduled_meeting("r4g", "Room 2", "", ""));
        let client = client();
        sync_one(&client, "r4g-undo", &home, "work").unwrap();
        scheduled_here("r4g-undo", "work");
        let file = folder("r4g-undo", "work").join("planning.ics");
        let before = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, scheduled_meeting("r4g", "Hall", ";SCHEDULE-FORCE-SEND=REQUEST", "")).unwrap();
        let (bodies, _) = while_sent(&dav, &file, &before);
        let report = sync_one(&client, "r4g-undo", &home, "work").unwrap();
        sioul_core::agenda::own_addresses_here(None);
        assert_eq!((report.conflicts.len(), report.meetings.len()), (1, 1), "set aside, said: {report:?}");
        assert!(std::fs::read_to_string(&file).unwrap().contains("LOCATION:Hall"), "what Anne was told");
        sync_one(&client, "r4g-undo", &home, "work").unwrap();
        assert_eq!(bodies.lock().unwrap().len(), 1, "nothing sent behind Anne's back");
        assert!(dav.items("work")["planning.ics"].contains("LOCATION:Hall"));
    }

    /// R4-B: a refused deletion of a contact is said by its name; one of an
    /// untitled event by its kind, never "“”".
    #[test]
    fn a_refused_deletion_is_said_by_its_name_or_its_kind() {
        home();
        for (kind, file, text, said) in [
            (Kind::Contacts, "anne.vcf", "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:anne\r\nFN:Anne Example\r\nTEL:01 99 00 00 00\r\nEND:VCARD\r\n", ("contact", "Anne Example")),
            (Kind::Calendars, "untitled.ics", "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:untitled\r\nDTSTAMP:20261105T090000Z\r\nDTSTART:20991110T090000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", ("event", "")),
            (Kind::Calendars, "chore.ics", "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:chore\r\nDTSTAMP:20261105T090000Z\r\nEND:VTODO\r\nEND:VCALENDAR\r\n", ("task", "")),
        ] {
            let dir = kind.root().join("r4b-undeleted").join("book");
            std::fs::create_dir_all(&dir).unwrap();
            let mut state = State::default();
            state.items.push(ItemState { href: format!("/dav/book/{file}"), file: file.into(), etag: "\"e1\"".into(), hash: "0123".into(), ..ItemState::default() });
            let mut report = Report::default();
            let href = format!("/dav/book/{file}");
            store(&dir, kind, &mut state, "http://127.0.0.1/dav/book/", (href.as_str(), "\"e2\"", text), &mut report).unwrap();
            assert_eq!(report.undeleted, [(said.0.to_string(), said.1.to_string())]);
            assert!(dir.join(file).exists());
        }
    }

    /// R4-C: a guest's line with no colon, its last letter not ASCII:
    /// hashed as it is, no panic.
    #[test]
    fn a_malformed_line_is_hashed_as_it_is() {
        let text = "BEGIN:VEVENT\r\nATTENDEE;CN=Zoé\r\nORGANIZER;CN=Léa\r\nEND:VEVENT\r\n";
        assert_eq!(sent_hash(text), sent_hash(text));
        assert_ne!(sent_hash(text), sent_hash(&text.replace("Zoé", "Zoe")));
    }

    /// R4-D: a server whose fetch says no ETag, its listing saying one: the
    /// listing's is kept, so an edit here goes over it and a deletion goes.
    #[test]
    fn a_fetch_without_its_etag_takes_the_listing_s() {
        home();
        let (dav, _) = Dav::start(&["work"]);
        let base = super::stand_in::serve(Arc::new(NoEtagAtFetch(dav.clone())));
        let home = format!("{base}/cal/");
        dav.put("work", "lunch.ics", &event("r4d-noetag", "Lunch"));
        let client = client();
        sync_one(&client, "r4d-noetag", &home, "work").unwrap();
        assert_ne!(state_of("r4d-noetag", "work").items[0].etag, "", "the listing's ETag");
        let file = folder("r4d-noetag", "work").join("lunch.ics");
        std::fs::write(&file, event("r4d-noetag", "Lunch at noon")).unwrap();
        let report = sync_one(&client, "r4d-noetag", &home, "work").unwrap();
        assert!(report.conflicts.is_empty() && dav.items("work")["lunch.ics"].contains("noon"), "{report:?} {:?}", dav.seen());
        std::fs::remove_file(&file).unwrap();
        let report = sync_one(&client, "r4d-noetag", &home, "work").unwrap();
        assert!(report.undeleted.is_empty() && !file.exists() && dav.items("work").is_empty(), "{report:?} {:?}", dav.seen());
    }

    /// R4-E: a change made here while its rewrite is sent (the upgrade),
    /// the server answering without an ETag: the pull tells the server's
    /// copy as that rewrite (`sent`), so the change stays, and goes next.
    #[test]
    fn a_change_during_a_rewrite_without_its_etag_stays() {
        home();
        let (dav, _) = Dav::start(&["tasks"]);
        let base = super::stand_in::serve(Arc::new(NoEtagAtPut(dav.clone())));
        let home = format!("{base}/cal/");
        dav.holds("tasks", &["VTODO"]);
        dav.put("tasks", "t0.ics", &old_task("t-r4e", "Task 0"));
        let client = client();
        let here = folder("r4e-during", "tasks").join("t0.ics");
        let ticked = old_task("t-r4e", "Task 0, ticked here");
        let (path, text) = (here.clone(), ticked.clone());
        let mut once = true;
        dav.fault(move |r: &super::stand_in::Request| {
            if r.method == "PUT" && std::mem::take(&mut once) {
                std::fs::write(&path, &text).unwrap();
            }
            None
        });
        sync_one(&client, "r4e-during", &home, "tasks").unwrap();
        assert_ne!(state_of("r4e-during", "tasks").items[0].sent, "", "what was sent, told at the pull");
        let report = sync_one(&client, "r4e-during", &home, "tasks").unwrap();
        assert!(report.conflicts.is_empty() && std::fs::read_to_string(&here).unwrap().contains("ticked here"), "{report:?}");
        sync_one(&client, "r4e-during", &home, "tasks").unwrap();
        assert!(dav.items("tasks")["t0.ics"].contains("ticked here"), "{:?}", dav.seen());
    }

    /// R8-told: a meeting you organize deleted here, its cancellation sent
    /// to Anne already (gone from Drafts), its deletion refused (Bob
    /// accepted there): as the door's own Undo of a deletion does, it comes
    /// back one SEQUENCE past the cancellation, an invitation of it waits in
    /// Drafts for Anne, and the line says so. Its cancellation still in
    /// Drafts: withdrawn, nobody invited.
    #[test]
    fn a_refused_deletion_whose_cancellation_went_invites_again() {
        home();
        let own = vec!["jane@example.org".to_string()];
        let dir = sioul_core::config::data_dir().join("calendars").join("r8-told").join("work");
        std::fs::create_dir_all(&dir).unwrap();
        let config: sioul_core::config::Config = toml::from_str("[[account]]\nid = \"jane\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"imap.example.org\"\n").unwrap();
        let theirs = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:r8-told\r\nDTSTAMP:20261105T090000Z\r\nSEQUENCE:0\r\nDTSTART:20991110T090000Z\r\nDTEND:20991110T100000Z\r\nSUMMARY:Planning\r\nORGANIZER:mailto:jane@example.org\r\nATTENDEE;CN=Anne;SCHEDULE-AGENT=CLIENT:mailto:anne@example.net\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let anne = [sioul_core::organizer::Guest { address: "anne@example.net".into(), name: "Anne".into() }];
        let tr = sioul_core::agenda::translator();
        let cancel = || sioul_core::organizer::draft("jane", &anne, theirs, sioul_core::organizer::cancel(theirs, &["anne@example.net".into()], true).unwrap(), true, &tr);
        // Its cancellation still in Drafts: withdrawn, nobody invited, nothing more written.
        cancel().save().unwrap();
        sioul_core::organizer::note_cancellation(cancel().calendar.as_deref().unwrap(), &["anne@example.net".into()], "");
        let (said, again) = refused_deletion(&dir, None, theirs, &own, &config).unwrap();
        assert!(said.deleted && said.withdrawn == 1 && said.reinvited.is_empty() && again.is_none(), "{said:?}");
        assert!(sioul_core::compose::Draft::by_id(&cancel().id).is_none());
        // Sent (gone from Drafts): one SEQUENCE past it, an invitation for Anne.
        let (said, again) = refused_deletion(&dir, None, theirs, &own, &config).unwrap();
        let again = again.expect("written one SEQUENCE past the cancellation");
        assert!(sioul_core::lines::unfold(&again).contains(&"SEQUENCE:2".to_string()) && said.reinvited == ["Anne"], "{said:?} {again}");
        let invitations: Vec<sioul_core::compose::Draft> = sioul_core::compose::Draft::all().into_iter().filter(|d| d.calendar.as_deref().is_some_and(|ics| ics.contains("UID:r8-told") && ics.contains("METHOD:REQUEST"))).collect();
        assert!(invitations.len() == 1 && invitations[0].account == "jane" && invitations[0].calendar.as_deref().unwrap().contains("SEQUENCE:2"), "{invitations:?}");
        invitations.iter().for_each(sioul_core::compose::Draft::discard);
        assert!(refused_deletion(&dir, None, &theirs.replace("ORGANIZER:mailto:jane", "ORGANIZER:mailto:boss"), &own, &config).is_none(), "someone else's meeting");
    }

    /// R4-F, the probe `review4_a_moved_event_changed_there_comes_back_unsaid`
    /// turned: an event moved to another calendar, its new copy refused for a
    /// while, its old copy changed on its server meanwhile. Never in both: the
    /// old copy stays gone here, and goes from its server once the new copy
    /// is there, over its new ETag. Nothing lost: what changed there is among
    /// the earlier versions. Said once, and only then.
    #[test]
    fn a_moved_event_whose_old_copy_changed_there_stays_moved_said_once() {
        let account = account("r4f-moved");
        let (dav, home) = Dav::start(&["a", "b"]);
        Homes { calendars: Some(home.clone()), contacts: None }.save(&account.id).unwrap();
        dav.put("a", "x.ics", &event("r4f", "Dentist"));
        sync_with(&client(), &account).unwrap();
        let (from, to) = (folder("r4f-moved", "a").join("x.ics"), folder("r4f-moved", "b").join("x-moved.ics"));
        vdir::move_item(&from, &to).unwrap();
        let refusing = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let refuse = Arc::clone(&refusing);
        dav.fault(move |r: &stand_in::Request| (r.method == "PUT" && r.path.starts_with("/cal/b/") && refuse.load(std::sync::atomic::Ordering::Relaxed)).then_some(Fault::Status(503)));
        let _ = sync_with(&client(), &account);
        dav.put("a", "x.ics", &event("r4f", "Dentist at 10"));
        let report = sync_with(&client(), &account).unwrap();
        assert!(!from.exists() && to.exists(), "never back in its old calendar");
        assert_eq!(report.moved_changed, [("event".to_string(), "Dentist at 10".to_string())], "{report:?}");
        assert!(report.undeleted.is_empty() && report.conflicts.is_empty() && report.meetings.is_empty(), "said once: {report:?}");
        let data = sioul_core::config::data_dir();
        let kept = format!("data/{}", from.strip_prefix(&data).unwrap().components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"));
        let root = crate::history::root(&state_dir().join("share").join("memory.json"));
        let versions = crate::history::versions(&root, crate::history::ACCOUNTS, &kept);
        assert_eq!(versions.len(), 1, "kept once, among the earlier versions");
        let Some(crate::history::Kept::Copy(copy)) = crate::history::version(&root, crate::history::ACCOUNTS, &kept, &versions[0].stamp) else { panic!("a copy") };
        assert!(std::fs::read_to_string(copy).unwrap().contains("Dentist at 10"), "the server's change");
        assert!(dav.items("a").contains_key("x.ics"), "its old copy waits for the new one");
        refusing.store(false, std::sync::atomic::Ordering::Relaxed);
        for _ in 0..3 {
            let later = sync_with(&client(), &account).unwrap();
            assert!(later.moved_changed.is_empty() && later.undeleted.is_empty() && later.conflicts.is_empty(), "said once: {later:?}");
        }
        assert!(dav.items("a").is_empty(), "gone from its old calendar: {:?}", dav.items("a"));
        assert_eq!(dav.items("b").len(), 1);
        assert!(dav.items("b").values().next().unwrap().contains("SUMMARY:Dentist\r\n"), "the move holds");
        assert!(!from.exists() && to.exists());
        assert_eq!(vdir::deletion_waits_for(&from), None);
    }

    /// R4-F, with the new copy on its server already: the old copy's DELETE
    /// refused (412, it changed there first) comes to the same: moved, its
    /// change kept and said once, its deletion gone at the next sync.
    #[test]
    fn a_moved_event_whose_deletion_was_refused_stays_moved() {
        let account = account("r4f-refused");
        let (dav, home) = Dav::start(&["z", "b"]);
        Homes { calendars: Some(home.clone()), contacts: None }.save(&account.id).unwrap();
        dav.put("z", "x.ics", &event("r4f-z", "Dentist"));
        sync_with(&client(), &account).unwrap();
        let (from, to) = (folder("r4f-refused", "z").join("x.ics"), folder("r4f-refused", "b").join("x-moved.ics"));
        vdir::move_item(&from, &to).unwrap();
        dav.put("z", "x.ics", &event("r4f-z", "Dentist at 10"));
        let mut said = Vec::new();
        for _ in 0..3 {
            let report = sync_with(&client(), &account).unwrap();
            assert!(report.undeleted.is_empty() && report.conflicts.is_empty(), "{report:?}");
            said.extend(report.moved_changed);
        }
        assert_eq!(said, [("event".to_string(), "Dentist at 10".to_string())]);
        assert!(!from.exists() && to.exists() && dav.items("z").is_empty() && dav.items("b").len() == 1, "{:?} {:?}", dav.items("z"), dav.items("b"));
    }

    /// An event added on the server after this device's last sync is never
    /// deleted with a calendar removed here unknown: the server is listed
    /// right before the DELETE, and what it gained goes into the copy set
    /// aside first (the review of agenda-crud, B1).
    #[test]
    fn a_calendar_removed_keeps_what_its_server_gained_since() {
        let account = account("crud-review-b1");
        let (dav, home) = Dav::start(&["old"]);
        Homes { calendars: Some(home.clone()), contacts: None }.save(&account.id).unwrap();
        dav.put("old", "a.ics", &event("crud-b1-a", "Swim"));
        sync_with(&client(), &account).unwrap();
        let old = vdir::every_collection(Kind::Calendars).into_iter().find(|c| c.account == "crud-review-b1" && c.id == "old").unwrap();
        let mut state = State::load(&old.state_path());
        state.owned = Some(true);
        state.save(&old.state_path()).unwrap();
        // Another device of the same person adds an event there; this one has not synced since.
        dav.put("old", "late.ics", &event("crud-b1-late", "Added on the phone"));
        let copy = vdir::remove_collection(&old).unwrap();
        let _ = sync_with(&client(), &account);
        let in_copy = std::fs::read_to_string(&copy).unwrap_or_default().contains("crud-b1-late");
        let on_server = dav.has("old") && dav.items("old").values().any(|t| t.contains("crud-b1-late"));
        let _ = std::fs::remove_file(&copy);
        assert!(in_copy || on_server, "the event added on the server is in no copy and gone from its server: {:?}", dav.seen());
    }

    /// A meeting with others its server gained after this device's last
    /// sync stops the removal: deleting the calendar would cancel it for its
    /// guests. The calendar shown again, its line saying why, never deleted.
    #[test]
    fn a_meeting_the_server_gained_stops_a_removal() {
        let account = account("crud-b1-meeting");
        let (dav, home) = Dav::start(&["old"]);
        Homes { calendars: Some(home.clone()), contacts: None }.save(&account.id).unwrap();
        dav.put("old", "a.ics", &event("crud-b1m-a", "Swim"));
        sync_with(&client(), &account).unwrap();
        let old = vdir::every_collection(Kind::Calendars).into_iter().find(|c| c.account == "crud-b1-meeting" && c.id == "old").unwrap();
        let mut state = State::load(&old.state_path());
        state.owned = Some(true);
        state.save(&old.state_path()).unwrap();
        dav.put("old", "meet.ics", &event("crud-b1m-meet", "Board").replace("END:VEVENT", "ORGANIZER:mailto:anne@example.net\r\nATTENDEE:mailto:sam@example.net\r\nEND:VEVENT"));
        let copy = vdir::remove_collection(&old).unwrap();
        let report = sync_with(&client(), &account).unwrap();
        let _ = std::fs::remove_file(&copy);
        assert!(!report.problems.is_empty(), "said: {report:?}");
        assert!(dav.has("old") && dav.items("old").len() == 2, "never deleted: {:?}", dav.seen());
        assert!(!dav.seen().iter().any(|r| r.starts_with("DELETE")), "{:?}", dav.seen());
        let state = State::load(&old.state_path());
        assert!(!state.removed && state.kept == "meetings", "{state:?}");
        assert!(vdir::collections(Kind::Calendars).iter().any(|c| c.dir == old.dir), "shown again");
    }

    /// An event moved out of a calendar then removed, changed on its server
    /// meanwhile (its MOVE refused, 412): the server's newer version is never
    /// deleted unread with the calendar; it goes into the copy first.
    #[test]
    fn a_moved_event_changed_there_is_kept_when_its_calendar_goes() {
        let account = account("crud-b1-412");
        let (dav, home) = Dav::start(&["old", "new"]);
        Homes { calendars: Some(home.clone()), contacts: None }.save(&account.id).unwrap();
        dav.put("old", "a.ics", &event("crud-412-a", "Swim"));
        sync_with(&client(), &account).unwrap();
        let find = |id: &str| vdir::every_collection(Kind::Calendars).into_iter().find(|c| c.account == "crud-b1-412" && c.id == id).unwrap();
        let mut state = State::load(&find("old").state_path());
        state.owned = Some(true);
        state.save(&find("old").state_path()).unwrap();
        assert_eq!(sioul_core::agendamoves::move_all(&find("old"), &find("new"), &[]).moved, 1);
        dav.put("old", "a.ics", &event("crud-412-a", "Swim at ten"));
        let copy = vdir::remove_collection(&find("old")).unwrap();
        for _ in 0..3 {
            let _ = sync_with(&client(), &account);
        }
        let kept = std::fs::read_to_string(&copy).unwrap_or_default().contains("Swim at ten") || dav.items("old").values().any(|t| t.contains("Swim at ten")) || dav.items("new").values().any(|t| t.contains("Swim at ten"));
        let _ = std::fs::remove_file(&copy);
        assert!(kept, "the server's newer version is in no copy and gone: {:?}", dav.seen());
    }

    /// A removal waiting on a moved item its new calendar refuses for good
    /// (403) is said after a few syncs, never waits unsaid (review S7).
    #[test]
    fn a_removal_waiting_on_a_refused_item_is_said() {
        let account = account("crud-s7");
        let (dav, home) = Dav::start(&["old", "new"]);
        Homes { calendars: Some(home.clone()), contacts: None }.save(&account.id).unwrap();
        dav.put("old", "a.ics", &event("crud-s7-a", "Swim"));
        sync_with(&client(), &account).unwrap();
        let find = |id: &str| vdir::every_collection(Kind::Calendars).into_iter().find(|c| c.account == "crud-s7" && c.id == id).unwrap();
        let mut state = State::load(&find("old").state_path());
        state.owned = Some(true);
        state.save(&find("old").state_path()).unwrap();
        dav.refuse_moves();
        dav.fault(|r: &stand_in::Request| (r.method == "PUT" && r.path.starts_with("/cal/new/")).then_some(Fault::Status(403)));
        assert_eq!(sioul_core::agendamoves::move_all(&find("old"), &find("new"), &[]).moved, 1);
        let copy = vdir::remove_collection(&find("old")).unwrap();
        let mut said = false;
        for _ in 0..WAITS_SAID {
            let problems = match sync_with(&client(), &account) {
                Ok(report) => report.problems.iter().map(ToString::to_string).collect::<Vec<_>>().join(" "),
                Err(e) => e.to_string(),
            };
            said |= problems.contains("still waits");
        }
        let _ = std::fs::remove_file(&copy);
        assert!(dav.has("old") && dav.items("old").len() == 1, "nothing lost there: {:?}", dav.seen());
        assert!(said, "said");
    }

    /// A calendar removed after its events moved into another of the same
    /// account (Remove…, "Move them to"): each moved by the server's own MOVE,
    /// its UID kept, no copy sent anew nor deleted one by one (a meeting's
    /// guests would be invited and told of a cancellation), then the emptied
    /// calendar deleted; a second sync makes nothing twice.
    #[test]
    fn a_calendar_emptied_by_move_is_deleted_once_its_items_are_there() {
        let account = account("crud-move");
        let (dav, home) = Dav::start(&["old", "new"]);
        Homes { calendars: Some(home.clone()), contacts: None }.save(&account.id).unwrap();
        dav.put("old", "a.ics", &event("crud-a", "Swim"));
        dav.put("old", "b.ics", &event("crud-b", "Piano"));
        sync_with(&client(), &account).unwrap();
        let find = |id: &str| vdir::every_collection(Kind::Calendars).into_iter().find(|c| c.account == "crud-move" && c.id == id).unwrap();
        let (old, new) = (find("old"), find("new"));
        let mut state = State::load(&old.state_path());
        state.owned = Some(true);
        state.save(&old.state_path()).unwrap();
        let moved = sioul_core::agendamoves::move_all(&old, &new, &[]);
        assert_eq!(moved.moved, 2, "{moved:?}");
        vdir::remove_collection(&find("old")).unwrap();
        sync_with(&client(), &account).unwrap();
        let seen = dav.seen();
        assert_eq!(seen.iter().filter(|r| r.starts_with("MOVE /cal/old/")).count(), 2, "{seen:?}");
        assert!(!seen.iter().any(|r| r.starts_with("PUT /cal/new/") || r.starts_with("DELETE /cal/old/a") || r.starts_with("DELETE /cal/old/b")), "never sent anew nor deleted one by one: {seen:?}");
        assert!(seen.iter().any(|r| r.starts_with("DELETE /cal/old/ ")), "{seen:?}");
        assert!(!dav.has("old"), "gone there");
        let uids: BTreeSet<String> = dav.items("new").values().filter_map(|t| t.lines().find(|l| l.starts_with("UID:")).map(str::to_string)).collect();
        assert_eq!(uids, ["UID:crud-a".to_string(), "UID:crud-b".to_string()].into());
        sync_with(&client(), &account).unwrap();
        assert_eq!(dav.items("new").len(), 2, "nothing twice");
        assert_eq!(new.items().len(), 2, "nothing twice here");
        assert!(!old.dir.exists() && vdir::moves_waiting().iter().all(|(o, _)| o.parent() != Some(old.dir.as_path())), "nothing waits for it");
    }

    /// The same, the server moving nothing (405) and refusing the new copies
    /// for a while (503): the emptied calendar is deleted only once each new
    /// copy is there, never before; nothing is lost meanwhile.
    #[test]
    fn a_calendar_emptied_waits_for_its_items_new_copies() {
        let account = account("crud-wait");
        let (dav, home) = Dav::start(&["old", "new"]);
        Homes { calendars: Some(home.clone()), contacts: None }.save(&account.id).unwrap();
        dav.put("old", "a.ics", &event("crud-wait-a", "Swim"));
        sync_with(&client(), &account).unwrap();
        let find = |id: &str| vdir::every_collection(Kind::Calendars).into_iter().find(|c| c.account == "crud-wait" && c.id == id).unwrap();
        let mut state = State::load(&find("old").state_path());
        state.owned = Some(true);
        state.save(&find("old").state_path()).unwrap();
        dav.refuse_moves();
        let refusing = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let refuse = Arc::clone(&refusing);
        dav.fault(move |r: &stand_in::Request| (r.method == "PUT" && r.path.starts_with("/cal/new/") && refuse.load(std::sync::atomic::Ordering::Relaxed)).then_some(Fault::Status(503)));
        assert_eq!(sioul_core::agendamoves::move_all(&find("old"), &find("new"), &[]).moved, 1);
        vdir::remove_collection(&find("old")).unwrap();
        let _ = sync_with(&client(), &account);
        assert!(dav.has("old") && dav.items("old").len() == 1, "kept there while its new copy is refused");
        refusing.store(false, std::sync::atomic::Ordering::Relaxed);
        let _ = sync_with(&client(), &account);
        let _ = sync_with(&client(), &account);
        assert_eq!(dav.items("new").len(), 1, "the new copy there");
        assert!(!dav.has("old"), "then the old calendar gone");
    }

    /// A calendar its server refuses to delete (its default calendar, RFC
    /// 6638 §4.3; no right to): shown again as it was, every item still
    /// here, its line saying why; never asked again by itself.
    #[test]
    fn a_calendar_its_server_will_not_delete_comes_back_as_it_was() {
        let account = account("crud-refused");
        let (dav, home) = Dav::start(&["main"]);
        Homes { calendars: Some(home.clone()), contacts: None }.save(&account.id).unwrap();
        dav.put("main", "a.ics", &event("crud-refused-a", "Swim"));
        sync_with(&client(), &account).unwrap();
        let main = vdir::every_collection(Kind::Calendars).into_iter().find(|c| c.account == "crud-refused" && c.id == "main").unwrap();
        let mut state = State::load(&main.state_path());
        state.owned = Some(true);
        state.save(&main.state_path()).unwrap();
        dav.fault(|r: &stand_in::Request| (r.method == "DELETE" && r.path == "/cal/main/").then_some(Fault::Status(403)));
        let copy = vdir::remove_collection(&main).unwrap();
        assert!(!vdir::collections(Kind::Calendars).iter().any(|c| c.dir == main.dir), "hidden while asked");
        let report = sync_with(&client(), &account).unwrap();
        assert!(!report.problems.is_empty(), "said: {report:?}");
        assert!(vdir::collections(Kind::Calendars).iter().any(|c| c.dir == main.dir), "shown again");
        let state = State::load(&main.state_path());
        assert!(!state.removed && state.kept == "refused:403", "{state:?}");
        assert_eq!(main.items().len(), 1, "nothing lost here");
        assert_eq!(dav.items("main").len(), 1, "nor there");
        let deletes = |seen: &[String]| seen.iter().filter(|r| r.starts_with("DELETE /cal/main/ ")).count();
        let before = deletes(&dav.seen());
        sync_with(&client(), &account).unwrap();
        assert_eq!(deletes(&dav.seen()), before, "never asked again by itself");
        let _ = std::fs::remove_file(copy);
    }

    /// R4-F's other edge: the old copy became a meeting with others on its
    /// server (invited from another device). Its deletion would cancel it for
    /// its guests, which no act of yours asked: the move gives way, never in
    /// both. The meeting back in its calendar, your moved copy among the
    /// earlier versions, said as any change made on both sides; no DELETE of
    /// the meeting ever asked.
    #[test]
    fn a_moved_event_that_became_a_meeting_there_comes_back_alone() {
        let account = account("r4f-meeting");
        let (dav, home) = Dav::start(&["a", "b"]);
        Homes { calendars: Some(home.clone()), contacts: None }.save(&account.id).unwrap();
        dav.put("a", "x.ics", &event("r4f-m", "Dentist"));
        sync_with(&client(), &account).unwrap();
        let (from, to) = (folder("r4f-meeting", "a").join("x.ics"), folder("r4f-meeting", "b").join("x-moved.ics"));
        vdir::move_item(&from, &to).unwrap();
        let refusing = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let refuse = Arc::clone(&refusing);
        dav.fault(move |r: &stand_in::Request| (r.method == "PUT" && r.path.starts_with("/cal/b/") && refuse.load(std::sync::atomic::Ordering::Relaxed)).then_some(Fault::Status(503)));
        let _ = sync_with(&client(), &account);
        dav.put("a", "x.ics", &event("r4f-m", "Dentist").replace("END:VEVENT", "ORGANIZER:mailto:jane@example.org\r\nATTENDEE:mailto:anne@example.net\r\nEND:VEVENT"));
        let report = sync_with(&client(), &account).unwrap();
        assert_eq!(report.conflicts.len(), 1, "{report:?}");
        assert!(report.moved_changed.is_empty() && report.undeleted.is_empty(), "{report:?}");
        assert!(from.exists() && !to.exists(), "back, and in one calendar");
        assert!(std::fs::read_to_string(&report.conflicts[0]).unwrap().contains("Dentist"), "your copy kept");
        refusing.store(false, std::sync::atomic::Ordering::Relaxed);
        for _ in 0..2 {
            sync_with(&client(), &account).unwrap();
        }
        assert!(dav.items("a").contains_key("x.ics") && dav.items("b").is_empty(), "{:?} {:?}", dav.items("a"), dav.items("b"));
        assert!(!dav.seen().iter().any(|s| s.starts_with("DELETE") && s.contains("/cal/a/")), "never deleted: {:?}", dav.seen());
    }

    /// A status and a time left out of a meeting you organize, against a
    /// server that schedules as sabre does (its copy with no ETag, its marks
    /// its own): each written once, no force, no conflict; both are changes
    /// the server sends by itself.
    #[test]
    fn a_status_and_a_time_left_out_reach_a_scheduling_server_once() {
        home();
        sioul_core::agenda::own_addresses_here(Some(&["jane@example.org"]));
        let (dav, home) = Dav::start(&["work"]);
        dav.schedules();
        dav.put("work", "weekly.ics", &scheduled_meeting("m-status", "Room 2", "", "RRULE:FREQ=WEEKLY\r\n"));
        let client = client();
        sync_one(&client, "m-status-acc", &home, "work").unwrap();
        scheduled_here("m-status-acc", "work");
        let file = folder("m-status-acc", "work").join("weekly.ics");
        let zone = sioul_core::zone::current();
        let (first, _) = sioul_core::agenda::first_times(&std::fs::read_to_string(&file).unwrap(), &zone).unwrap();
        let tentative = sioul_core::organizer::with_status(&std::fs::read_to_string(&file).unwrap(), "tentative").unwrap();
        assert!(sioul_core::organizer::significant(&std::fs::read_to_string(&file).unwrap(), &tentative));
        std::fs::write(&file, &tentative).unwrap();
        let report = sync_one(&client, "m-status-acc", &home, "work").unwrap();
        assert!(report.conflicts.is_empty() && report.meetings.is_empty(), "{report:?}");
        assert!(dav.items("work")["weekly.ics"].contains("STATUS:TENTATIVE") && dav.items("work")["weekly.ics"].contains("SEQUENCE:1"));
        sync_one(&client, "m-status-acc", &home, "work").unwrap();
        let now = std::fs::read_to_string(&file).unwrap();
        let one_time_off = sioul_core::organizer::without_time(&now, first + 7 * 86400, &zone).unwrap();
        assert!(sioul_core::organizer::significant(&now, &one_time_off));
        std::fs::write(&file, &one_time_off).unwrap();
        let before = puts(&dav).len();
        let report = sync_one(&client, "m-status-acc", &home, "work").unwrap();
        sync_one(&client, "m-status-acc", &home, "work").unwrap();
        sioul_core::agenda::own_addresses_here(None);
        assert!(report.conflicts.is_empty() && report.meetings.is_empty(), "{report:?}");
        assert_eq!(puts(&dav).len(), before + 1, "once");
        let there = dav.items("work")["weekly.ics"].clone();
        assert!(there.contains("EXDATE") && !there.contains("SCHEDULE-FORCE-SEND"), "{there}");
    }

    /// A meeting cancelled here while it changed on its server, the
    /// cancellation unsent: set aside for the server's version, its
    /// cancellation withdrawn, nothing more written. Sent (gone from Drafts):
    /// the guest heard it is off and it is not, so the server's version goes one
    /// SEQUENCE past it, an invitation for them waits in Drafts, and it is said.
    #[test]
    fn a_cancellation_set_aside_for_its_server_tells_back_those_it_reached() {
        home();
        let own = vec!["jane@example.org".to_string()];
        let dir = sioul_core::config::data_dir().join("calendars").join("cancel-kept").join("work");
        std::fs::create_dir_all(&dir).unwrap();
        let theirs = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:cancel-kept\r\nDTSTAMP:20261105T090000Z\r\nSEQUENCE:0\r\nDTSTART:20991110T090000Z\r\nDTEND:20991110T100000Z\r\nSUMMARY:Planning\r\nORGANIZER:mailto:jane@example.org\r\nATTENDEE;SCHEDULE-AGENT=CLIENT:mailto:anne@example.net\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let mine = sioul_core::organizer::with_status(theirs, "cancelled").unwrap();
        let anne = [sioul_core::organizer::Guest { address: "anne@example.net".into(), name: "Anne".into() }];
        let tr = sioul_core::agenda::translator();
        let config: sioul_core::config::Config = toml::from_str("[[account]]\nid = \"jane\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"imap.example.org\"\n").unwrap();
        let draft = sioul_core::organizer::draft("jane", &anne, theirs, sioul_core::organizer::cancel(theirs, &["anne@example.net".into()], true).unwrap(), true, &tr);
        draft.save().unwrap();
        sioul_core::organizer::note_cancellation(draft.calendar.as_deref().unwrap(), &["anne@example.net".into()], "");
        assert!(cancellation_heard(&dir, None, &mine, theirs, &own).is_empty(), "still in Drafts: nobody heard");
        let said = set_aside_meeting(&dir, None, &mine, theirs, &own, &[]).unwrap();
        assert_eq!(said.withdrawn, 1, "{said:?}");
        assert!(sioul_core::compose::Draft::by_id(&draft.id).is_none());
        // Gone from Drafts: Anne heard it is off, and it is not.
        let heard = cancellation_heard(&dir, None, &mine, theirs, &own);
        assert_eq!(heard.iter().map(|g| g.address.as_str()).collect::<Vec<_>>(), ["anne@example.net"]);
        let (reinvited, again) = invited_again(&dir, theirs, heard_past(&mine), heard, &config).expect("told again");
        assert!(reinvited == ["anne@example.net"] && sioul_core::lines::unfold(&again).contains(&"SEQUENCE:2".to_string()), "one past the cancellation (1): {reinvited:?} {again}");
        let invitations: Vec<sioul_core::compose::Draft> = sioul_core::compose::Draft::all().into_iter().filter(|d| d.calendar.as_deref().is_some_and(|ics| ics.contains("UID:cancel-kept") && ics.contains("METHOD:REQUEST"))).collect();
        assert!(invitations.len() == 1 && invitations[0].to[0].contains("anne@example.net") && invitations[0].calendar.as_deref().unwrap().contains("SEQUENCE:2"), "{invitations:?}");
        invitations.iter().for_each(sioul_core::compose::Draft::discard);
        // Its server's version cancelled too, or someone else's meeting: nothing to tell.
        assert!(cancellation_heard(&dir, None, &mine, &mine, &own).is_empty());
        assert!(cancellation_heard(&dir, None, &mine.replace("ORGANIZER:mailto:jane", "ORGANIZER:mailto:boss"), theirs, &own).is_empty());
    }

    /// The same through a sync: a meeting cancelled here, that cancellation
    /// gone from Drafts, while its server changed it: yours set aside, said
    /// once with who is told again, its server's version one SEQUENCE past
    /// the cancellation here, and sent at the next push, once.
    #[test]
    fn a_sync_writes_a_meeting_back_past_a_cancellation_it_set_aside() {
        home();
        sioul_core::agenda::own_addresses_here(Some(&["jane@example.org"]));
        let (dav, home) = Dav::start(&["work"]);
        let meeting = |title: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//tests//EN\r\nBEGIN:VEVENT\r\nUID:told-again\r\nDTSTAMP:20261105T090000Z\r\nSEQUENCE:0\r\nDTSTART:20991110T090000Z\r\nDTEND:20991110T100000Z\r\nSUMMARY:{title}\r\nORGANIZER:mailto:jane@example.org\r\nATTENDEE;SCHEDULE-AGENT=CLIENT:mailto:anne@example.net\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        dav.put("work", "planning.ics", &meeting("Planning"));
        let client = client();
        sync_one(&client, "told-again", &home, "work").unwrap();
        let file = folder("told-again", "work").join("planning.ics");
        let here = std::fs::read_to_string(&file).unwrap();
        sioul_core::organizer::note_cancellation(&sioul_core::organizer::cancel(&here, &["anne@example.net".into()], true).unwrap(), &["anne@example.net".into()], "");
        std::fs::write(&file, sioul_core::organizer::with_status(&here, "cancelled").unwrap()).unwrap();
        dav.put("work", "planning.ics", &meeting("Planning at noon"));
        let config: sioul_core::config::Config = toml::from_str("[[account]]\nid = \"told-again\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"imap.example.org\"\n").unwrap();
        DRAFTS_CONFIG_HERE.with(|here| *here.borrow_mut() = Some(config));
        let report = sync_one(&client, "told-again", &home, "work").unwrap();
        DRAFTS_CONFIG_HERE.with(|here| *here.borrow_mut() = None);
        assert_eq!((report.conflicts.len(), report.meetings.len()), (1, 1), "{report:?}");
        assert_eq!(report.meetings[0].reinvited, ["anne@example.net"], "{report:?}");
        assert!(std::fs::read_to_string(&report.conflicts[0]).unwrap().contains("STATUS:CANCELLED"), "yours kept");
        let now = sioul_core::lines::unfold(&std::fs::read_to_string(&file).unwrap()).join("\n");
        assert!(now.contains("Planning at noon") && !now.contains("STATUS:CANCELLED") && now.contains("SEQUENCE:2"), "its server's version, one past the cancellation: {now}");
        let invitations: Vec<sioul_core::compose::Draft> = sioul_core::compose::Draft::all().into_iter().filter(|d| d.calendar.as_deref().is_some_and(|ics| ics.contains("UID:told-again"))).collect();
        assert!(invitations.len() == 1 && invitations[0].calendar.as_deref().unwrap().contains("METHOD:REQUEST") && invitations[0].calendar.as_deref().unwrap().contains("SEQUENCE:2"), "{invitations:?}");
        invitations.iter().for_each(sioul_core::compose::Draft::discard);
        let before = puts(&dav).len();
        let later = sync_one(&client, "told-again", &home, "work").unwrap();
        sync_one(&client, "told-again", &home, "work").unwrap();
        sioul_core::agenda::own_addresses_here(None);
        assert!(later.conflicts.is_empty() && later.meetings.is_empty(), "said once: {later:?}");
        assert_eq!(puts(&dav).len(), before + 1, "sent at the next push, once");
        assert!(dav.items("work")["planning.ics"].contains("SEQUENCE:2"));
        assert!(sioul_core::organizer::cancellation_notes("told-again").is_empty(), "its story is over");
    }

    // ---- The review of f85f504: its probes turned.

    /// M2 (`probe_d1`): moved twice before its server heard (a to b to c),
    /// the old copy changed there: never back in a beside c. Its change kept
    /// and said once, as for one move, and a's old copy goes once c is there.
    #[test]
    fn an_event_moved_twice_stays_moved_when_its_old_copy_changes() {
        let account = account("m2-twice");
        let (dav, home) = Dav::start(&["a", "b", "c"]);
        Homes { calendars: Some(home.clone()), contacts: None }.save(&account.id).unwrap();
        dav.put("a", "x.ics", &event("m2", "Dentist"));
        sync_with(&client(), &account).unwrap();
        let (from, mid, to) = (folder("m2-twice", "a").join("x.ics"), folder("m2-twice", "b").join("x-moved.ics"), folder("m2-twice", "c").join("x-moved.ics"));
        vdir::move_item(&from, &mid).unwrap();
        vdir::move_item(&mid, &to).unwrap();
        assert_eq!((vdir::moved_away(&from).as_deref(), vdir::deletion_waits_for(&from).as_deref()), (Some(to.as_path()), Some(to.as_path())), "one note for each old copy");
        let refusing = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let refuse = Arc::clone(&refusing);
        dav.fault(move |r: &stand_in::Request| (r.method == "PUT" && refuse.load(std::sync::atomic::Ordering::Relaxed)).then_some(Fault::Status(503)));
        dav.put("a", "x.ics", &event("m2", "Dentist at 10"));
        let report = sync_with(&client(), &account).unwrap();
        assert!(!from.exists() && !mid.exists() && to.exists(), "in one calendar");
        assert_eq!(report.moved_changed, [("event".to_string(), "Dentist at 10".to_string())], "{report:?}");
        assert!(report.undeleted.is_empty() && report.conflicts.is_empty(), "{report:?}");
        assert!(dav.items("a").contains_key("x.ics"), "its old copy waits for the new one");
        refusing.store(false, std::sync::atomic::Ordering::Relaxed);
        for _ in 0..2 {
            let later = sync_with(&client(), &account).unwrap();
            assert!(later.moved_changed.is_empty() && later.undeleted.is_empty() && later.conflicts.is_empty(), "{later:?}");
        }
        assert!(dav.items("a").is_empty() && dav.items("b").is_empty() && dav.items("c").len() == 1, "{:?} {:?} {:?}", dav.items("a"), dav.items("b"), dav.items("c"));
    }

    /// M2's older part (`probe_d1b`, F6): moved twice, nothing changed there,
    /// the last PUT refused: the old copy's DELETE waits for it. The event is
    /// on some server all along, for your other devices.
    #[test]
    fn an_event_moved_twice_stays_on_a_server_until_its_last_copy_is() {
        let account = account("m2-waits");
        let (dav, home) = Dav::start(&["a", "b", "c"]);
        Homes { calendars: Some(home.clone()), contacts: None }.save(&account.id).unwrap();
        dav.put("a", "x.ics", &event("m2w", "Dentist"));
        sync_with(&client(), &account).unwrap();
        let (from, mid, to) = (folder("m2-waits", "a").join("x.ics"), folder("m2-waits", "b").join("x-moved.ics"), folder("m2-waits", "c").join("x-moved.ics"));
        vdir::move_item(&from, &mid).unwrap();
        vdir::move_item(&mid, &to).unwrap();
        let refusing = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let refuse = Arc::clone(&refusing);
        dav.fault(move |r: &stand_in::Request| (r.method == "PUT" && refuse.load(std::sync::atomic::Ordering::Relaxed)).then_some(Fault::Status(503)));
        let _ = sync_with(&client(), &account);
        assert!(dav.items("a").contains_key("x.ics"), "never gone from every server");
        refusing.store(false, std::sync::atomic::Ordering::Relaxed);
        for _ in 0..2 {
            sync_with(&client(), &account).unwrap();
        }
        assert!(dav.items("a").is_empty() && dav.items("c").len() == 1, "{:?} {:?}", dav.items("a"), dav.items("c"));
        assert_eq!(vdir::deletion_waits_for(&from), None);
    }

    /// Moved and moved back: the item is at its old place again, and nothing
    /// waits for anything: no DELETE, no PUT, its server keeps it. Moved a to b
    /// to c and back to b: a's old copy waits for b.
    #[test]
    fn a_move_taken_back_leaves_nothing_waiting() {
        let account = account("m2-back");
        let (dav, home) = Dav::start(&["a", "b", "c"]);
        Homes { calendars: Some(home.clone()), contacts: None }.save(&account.id).unwrap();
        dav.put("a", "x.ics", &event("m2b", "Dentist"));
        sync_with(&client(), &account).unwrap();
        let (from, mid, to) = (folder("m2-back", "a").join("x.ics"), folder("m2-back", "b").join("x-moved.ics"), folder("m2-back", "c").join("x-moved.ics"));
        vdir::move_item(&from, &mid).unwrap();
        vdir::move_item(&mid, &to).unwrap();
        vdir::move_item(&to, &mid).unwrap();
        assert_eq!(vdir::moved_away(&from).as_deref(), Some(mid.as_path()));
        vdir::move_item(&mid, &from).unwrap();
        assert_eq!((vdir::moved_away(&from), vdir::deletion_waits_for(&from)), (None, None));
        let report = sync_with(&client(), &account).unwrap();
        assert!(report.conflicts.is_empty() && report.undeleted.is_empty() && report.sent == 0, "{report:?}");
        assert!(from.exists() && dav.items("a").contains_key("x.ics") && dav.items("b").is_empty() && dav.items("c").is_empty());
    }

    /// M7 (`probe_d2`, `probe_d2b`). Moved, the new copy given a guest through
    /// the door, the old copy made a meeting from another device: neither can
    /// go without telling its guests. Both stay, said once, the choice yours;
    /// nothing set aside for it; no sync stopped, the rest of its old calendar
    /// comes; no DELETE ever asked of either.
    #[test]
    fn a_move_that_cannot_give_way_keeps_both_said_once() {
        home();
        sioul_core::agenda::own_addresses_here(Some(&["jane@example.org"]));
        let account = account("m7-both");
        let (dav, home_url) = Dav::start(&["a", "b"]);
        Homes { calendars: Some(home_url.clone()), contacts: None }.save(&account.id).unwrap();
        dav.put("a", "x.ics", &event("m7", "Dentist"));
        dav.put("a", "y.ics", &event("m7-y", "Lunch"));
        sync_with(&client(), &account).unwrap();
        let (from, to, other) = (folder("m7-both", "a").join("x.ics"), folder("m7-both", "b").join("x-moved.ics"), folder("m7-both", "a").join("y.ics"));
        vdir::move_item(&from, &to).unwrap();
        let refusing = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let refuse = Arc::clone(&refusing);
        dav.fault(move |r: &stand_in::Request| (r.method == "PUT" && r.path.starts_with("/cal/b/") && refuse.load(std::sync::atomic::Ordering::Relaxed)).then_some(Fault::Status(503)));
        // As the door writes it in the window (this test program never opens the door).
        let moved = std::fs::read_to_string(&to).unwrap().replace("END:VEVENT", "ORGANIZER:mailto:jane@example.org\r\nATTENDEE;SCHEDULE-AGENT=CLIENT:mailto:bob@example.net\r\nEND:VEVENT");
        std::fs::write(&to, &moved).unwrap();
        dav.put("a", "x.ics", &event("m7", "Dentist").replace("END:VEVENT", "ORGANIZER:mailto:jane@example.org\r\nATTENDEE:mailto:anne@example.net\r\nEND:VEVENT"));
        dav.put("a", "y.ics", &event("m7-y", "Lunch at one"));
        let mut said = Vec::new();
        for _ in 0..3 {
            let report = sync_with(&client(), &account).unwrap();
            assert!(report.conflicts.is_empty() && report.moved_changed.is_empty() && report.undeleted.is_empty(), "nothing set aside: {report:?}");
            assert!(report.problems.iter().all(|p| !p.to_string().contains("never deleted")), "nothing refused: {report:?}");
            said.extend(report.moved_both);
        }
        assert_eq!(said, [("event".to_string(), "Dentist".to_string())], "said once");
        assert!(std::fs::read_to_string(&other).unwrap().contains("Lunch at one"), "the rest of its calendar came");
        assert!(from.exists() && std::fs::read_to_string(&from).unwrap().contains("anne@example.net"), "the meeting of its old calendar here");
        assert_eq!(std::fs::read_to_string(&to).unwrap(), moved, "the moved copy as it was");
        refusing.store(false, std::sync::atomic::Ordering::Relaxed);
        for _ in 0..2 {
            let later = sync_with(&client(), &account).unwrap();
            assert!(later.moved_both.is_empty() && later.conflicts.is_empty(), "{later:?}");
        }
        sioul_core::agenda::own_addresses_here(None);
        assert!(dav.items("a").contains_key("x.ics") && dav.items("b").len() == 1, "{:?} {:?}", dav.items("a"), dav.items("b"));
        assert!(!dav.seen().iter().any(|s| s.starts_with("DELETE")), "never deleted: {:?}", dav.seen());
    }

    /// `probe_d6`, kept: the new copy on its server already, the old copy's
    /// DELETE refused since it became a meeting there. The move gives way on
    /// both servers, your copy set aside, said once, the meeting never deleted.
    #[test]
    fn a_move_gives_way_with_its_new_copy_on_its_server() {
        let account = account("m7-served");
        let (dav, home_url) = Dav::start(&["z", "b"]);
        Homes { calendars: Some(home_url.clone()), contacts: None }.save(&account.id).unwrap();
        dav.put("z", "x.ics", &event("m7s", "Dentist"));
        sync_with(&client(), &account).unwrap();
        let (from, to) = (folder("m7-served", "z").join("x.ics"), folder("m7-served", "b").join("x-moved.ics"));
        vdir::move_item(&from, &to).unwrap();
        dav.put("z", "x.ics", &event("m7s", "Dentist").replace("END:VEVENT", "ORGANIZER:mailto:jane@example.org\r\nATTENDEE:mailto:anne@example.net\r\nEND:VEVENT"));
        let mut said = 0;
        for _ in 0..4 {
            let report = sync_with(&client(), &account).unwrap();
            said += report.conflicts.len();
            assert!(report.moved_both.is_empty() && report.undeleted.is_empty(), "{report:?}");
        }
        assert_eq!(said, 1, "said once");
        assert!(from.exists() && !to.exists());
        assert!(dav.items("z").contains_key("x.ics") && dav.items("b").is_empty(), "{:?} {:?}", dav.items("z"), dav.items("b"));
    }

    /// L3 (`probe_d7`): a move taken back after its old copy's change was said:
    /// never sent over that change without a word. Kept as any change made on
    /// both sides: the server's version here and there, yours among the earlier
    /// versions, said once.
    #[test]
    fn a_move_taken_back_over_a_kept_change_is_a_change_on_both_sides() {
        let account = account("l3-back");
        let (dav, home_url) = Dav::start(&["a", "b"]);
        Homes { calendars: Some(home_url.clone()), contacts: None }.save(&account.id).unwrap();
        dav.put("a", "x.ics", &event("l3", "Dentist"));
        sync_with(&client(), &account).unwrap();
        let (from, to) = (folder("l3-back", "a").join("x.ics"), folder("l3-back", "b").join("x-moved.ics"));
        vdir::move_item(&from, &to).unwrap();
        let refusing = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let refuse = Arc::clone(&refusing);
        dav.fault(move |r: &stand_in::Request| (r.method == "PUT" && r.path.starts_with("/cal/b/") && refuse.load(std::sync::atomic::Ordering::Relaxed)).then_some(Fault::Status(503)));
        dav.put("a", "x.ics", &event("l3", "Dentist at 10"));
        let first = sync_with(&client(), &account).unwrap();
        assert_eq!(first.moved_changed.len(), 1);
        refusing.store(false, std::sync::atomic::Ordering::Relaxed);
        vdir::move_item(&to, &from).unwrap();
        let later = sync_with(&client(), &account).unwrap();
        assert_eq!(later.conflicts.len(), 1, "{later:?}");
        assert!(std::fs::read_to_string(&later.conflicts[0]).unwrap().contains("SUMMARY:Dentist\r\n"), "yours kept");
        assert!(dav.items("a")["x.ics"].contains("Dentist at 10"), "never overwritten");
        assert!(std::fs::read_to_string(&from).unwrap().contains("Dentist at 10") && dav.items("b").is_empty());
        let puts_before = puts(&dav).len();
        let quiet = sync_with(&client(), &account).unwrap();
        assert!(quiet.conflicts.is_empty() && quiet.moved_changed.is_empty(), "said once: {quiet:?}");
        assert_eq!(puts(&dav).len(), puts_before);
    }

    /// The moved copy still moved, its old copy changed there and said: the
    /// DELETE goes over the new ETag as before, whatever `moved_over` notes.
    /// And a move taken back to a file the same as the server's: agreed, an
    /// edit made later goes as any edit.
    #[test]
    fn a_move_back_to_what_the_server_holds_is_agreed() {
        let account = account("l3-same");
        let (dav, home_url) = Dav::start(&["a", "b"]);
        Homes { calendars: Some(home_url.clone()), contacts: None }.save(&account.id).unwrap();
        dav.put("a", "x.ics", &event("l3s", "Dentist"));
        sync_with(&client(), &account).unwrap();
        let (from, to) = (folder("l3-same", "a").join("x.ics"), folder("l3-same", "b").join("x-moved.ics"));
        vdir::move_item(&from, &to).unwrap();
        let refusing = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let refuse = Arc::clone(&refusing);
        dav.fault(move |r: &stand_in::Request| (r.method == "PUT" && r.path.starts_with("/cal/b/") && refuse.load(std::sync::atomic::Ordering::Relaxed)).then_some(Fault::Status(503)));
        let theirs = event("l3s", "Dentist at 10");
        dav.put("a", "x.ics", &theirs);
        sync_with(&client(), &account).unwrap();
        refusing.store(false, std::sync::atomic::Ordering::Relaxed);
        std::fs::write(&to, crlf(&theirs)).unwrap();
        vdir::move_item(&to, &from).unwrap();
        let report = sync_with(&client(), &account).unwrap();
        assert!(report.conflicts.is_empty() && report.sent == 0, "{report:?}");
        let edited = std::fs::read_to_string(&from).unwrap().replace("Dentist at 10", "Dentist at 11");
        std::thread::sleep(std::time::Duration::from_millis(5));
        std::fs::write(&from, &edited).unwrap();
        let report = sync_with(&client(), &account).unwrap();
        assert!(report.conflicts.is_empty() && report.sent == 1, "{report:?}");
        assert!(dav.items("a")["x.ics"].contains("Dentist at 11"));
    }

    /// M3 (`probe_d3`): retitled here (its invitation for Anne unsent), then
    /// cancelled here (its cancellation sent), the server's version changed at
    /// that invitation's SEQUENCE: Anne gets one invitation, past the
    /// cancellation they heard, and the unsent one goes.
    #[test]
    fn one_invitation_for_a_guest_a_cancellation_reached() {
        home();
        sioul_core::agenda::own_addresses_here(Some(&["jane@example.org"]));
        let (dav, home_url) = Dav::start(&["work"]);
        let meeting = |title: &str, seq: u32| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//tests//EN\r\nBEGIN:VEVENT\r\nUID:m3-one\r\nDTSTAMP:20261105T090000Z\r\nSEQUENCE:{seq}\r\nDTSTART:20991110T090000Z\r\nDTEND:20991110T100000Z\r\nSUMMARY:{title}\r\nORGANIZER:mailto:jane@example.org\r\nATTENDEE;SCHEDULE-AGENT=CLIENT:mailto:anne@example.net\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        dav.put("work", "p.ics", &meeting("Planning", 0));
        let client = client();
        sync_one(&client, "m3-one", &home_url, "work").unwrap();
        let file = folder("m3-one", "work").join("p.ics");
        let retitled = meeting("Planning retitled", 1);
        let anne = [sioul_core::organizer::Guest { address: "anne@example.net".into(), name: "Anne".into() }];
        let tr = sioul_core::agenda::translator();
        sioul_core::organizer::draft("m3-one", &anne, &retitled, sioul_core::organizer::request(&retitled).unwrap(), false, &tr).save().unwrap();
        sioul_core::organizer::note_cancellation(&sioul_core::organizer::cancel(&retitled, &["anne@example.net".into()], true).unwrap(), &["anne@example.net".into()], "");
        std::fs::write(&file, sioul_core::organizer::with_status(&retitled, "cancelled").unwrap()).unwrap();
        dav.put("work", "p.ics", &meeting("Planning at noon", 1));
        let config: sioul_core::config::Config = toml::from_str("[[account]]\nid = \"m3-one\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"imap.example.org\"\n").unwrap();
        DRAFTS_CONFIG_HERE.with(|here| *here.borrow_mut() = Some(config));
        let report = sync_one(&client, "m3-one", &home_url, "work").unwrap();
        DRAFTS_CONFIG_HERE.with(|here| *here.borrow_mut() = None);
        sioul_core::agenda::own_addresses_here(None);
        let left: Vec<sioul_core::compose::Draft> = sioul_core::compose::Draft::all().into_iter().filter(|d| d.calendar.as_deref().is_some_and(|ics| ics.contains("UID:m3-one"))).collect();
        let said: Vec<Vec<String>> = left.iter().map(|d| sioul_core::lines::unfold(d.calendar.as_deref().unwrap()).into_iter().filter(|l| l.starts_with("SEQUENCE") || l.starts_with("METHOD") || l.starts_with("SUMMARY")).collect()).collect();
        left.iter().for_each(sioul_core::compose::Draft::discard);
        assert_eq!(said.len(), 1, "one message for Anne: {said:?}");
        assert!(said[0].contains(&"METHOD:REQUEST".to_string()) && said[0].contains(&"SEQUENCE:3".to_string()) && said[0].contains(&"SUMMARY:Planning at noon".to_string()), "past the cancellation (2): {said:?}");
        assert_eq!((report.meetings[0].withdrawn, report.meetings[0].invited.len(), report.meetings[0].reinvited.len()), (1, 0, 1), "{report:?}");
        assert!(sioul_core::lines::unfold(&std::fs::read_to_string(&file).unwrap()).contains(&"SEQUENCE:3".to_string()));
    }

    /// M4 (`probe_d4`): the cancellation reached Anne at SEQUENCE 5, the
    /// server's version is at 1 (several sends here while its server was out of
    /// reach, another device there meanwhile): they are told back past 5, or
    /// their program keeps it cancelled.
    #[test]
    fn told_back_past_the_cancellation_that_was_heard() {
        home();
        let own = vec!["jane@example.org".to_string()];
        let dir = sioul_core::config::data_dir().join("calendars").join("m4-past").join("work");
        std::fs::create_dir_all(&dir).unwrap();
        let meeting = |seq: u32, title: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:m4-past\r\nDTSTAMP:20261105T090000Z\r\nSEQUENCE:{seq}\r\nDTSTART:20991110T090000Z\r\nDTEND:20991110T100000Z\r\nSUMMARY:{title}\r\nORGANIZER:mailto:jane@example.org\r\nATTENDEE;SCHEDULE-AGENT=CLIENT:mailto:anne@example.net\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        let theirs = meeting(1, "Planning at noon");
        let was = meeting(4, "Planning");
        let mine = sioul_core::organizer::with_status(&was, "cancelled").unwrap();
        sioul_core::organizer::note_cancellation(&sioul_core::organizer::cancel(&was, &["anne@example.net".into()], true).unwrap(), &["anne@example.net".into()], "");
        let config: sioul_core::config::Config = toml::from_str("[[account]]\nid = \"m4-past\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"imap.example.org\"\n").unwrap();
        let heard = cancellation_heard(&dir, None, &mine, &theirs, &own);
        let (_, again) = invited_again(&dir, &theirs, heard_past(&mine), heard, &config).expect("told again");
        sioul_core::compose::Draft::all().into_iter().filter(|d| d.calendar.as_deref().is_some_and(|ics| ics.contains("UID:m4-past"))).for_each(|d| d.discard());
        assert!(sioul_core::lines::unfold(&again).contains(&"SEQUENCE:6".to_string()), "past the cancellation (5): {again}");
        sioul_core::organizer::cancellations_settled(&again);
    }

    /// M4 through a refused deletion: its file is gone, and the note says what
    /// the server's version cannot: the cancellation went at SEQUENCE 5.
    #[test]
    fn a_refused_deletion_tells_back_past_what_was_heard() {
        home();
        let own = vec!["jane@example.org".to_string()];
        let dir = sioul_core::config::data_dir().join("calendars").join("m4-deleted").join("work");
        std::fs::create_dir_all(&dir).unwrap();
        let config: sioul_core::config::Config = toml::from_str("[[account]]\nid = \"jane\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"imap.example.org\"\n").unwrap();
        let meeting = |seq: u32| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:m4-deleted\r\nDTSTAMP:20261105T090000Z\r\nSEQUENCE:{seq}\r\nDTSTART:20991110T090000Z\r\nDTEND:20991110T100000Z\r\nSUMMARY:Planning\r\nORGANIZER:mailto:jane@example.org\r\nATTENDEE;CN=Anne;SCHEDULE-AGENT=CLIENT:mailto:anne@example.net\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        // Never drafted here (deleted here, cancelled elsewhere): nobody told again (M5).
        let (said, again) = refused_deletion(&dir, None, &meeting(1), &own, &config).unwrap();
        assert!(said.reinvited.is_empty() && again.is_none(), "{said:?}");
        sioul_core::organizer::note_cancellation(&sioul_core::organizer::cancel(&meeting(4), &["anne@example.net".into()], true).unwrap(), &["anne@example.net".into()], "");
        let (said, again) = refused_deletion(&dir, None, &meeting(1), &own, &config).unwrap();
        assert_eq!(said.reinvited, ["Anne"], "{said:?}");
        assert!(sioul_core::lines::unfold(&again.unwrap()).contains(&"SEQUENCE:6".to_string()), "past the cancellation (5)");
        sioul_core::compose::Draft::all().into_iter().filter(|d| d.calendar.as_deref().is_some_and(|ics| ics.contains("UID:m4-deleted"))).for_each(|d| d.discard());
        sioul_core::organizer::cancellations_settled(&meeting(1));
    }

    /// M5 (`probe_d5`): the meeting cancelled and on again from another device,
    /// which told Anne; this device only changed its own reminder meanwhile,
    /// and never drafted a cancellation: nothing more for Anne, nothing
    /// written past the server's version.
    #[test]
    fn no_second_message_for_what_another_device_told() {
        home();
        sioul_core::agenda::own_addresses_here(Some(&["jane@example.org"]));
        let (dav, home_url) = Dav::start(&["work"]);
        let meeting = |seq: u32, status: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//tests//EN\r\nBEGIN:VEVENT\r\nUID:m5-told\r\nDTSTAMP:20261105T090000Z\r\nSEQUENCE:{seq}\r\nDTSTART:20991110T090000Z\r\nDTEND:20991110T100000Z\r\nSUMMARY:Planning\r\nSTATUS:{status}\r\nORGANIZER:mailto:jane@example.org\r\nATTENDEE;SCHEDULE-AGENT=CLIENT:mailto:anne@example.net\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        dav.put("work", "p.ics", &meeting(1, "CANCELLED"));
        let client = client();
        sync_one(&client, "m5-told", &home_url, "work").unwrap();
        let file = folder("m5-told", "work").join("p.ics");
        let here = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, here.replace("END:VEVENT", "BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT1H\r\nEND:VALARM\r\nEND:VEVENT")).unwrap();
        dav.put("work", "p.ics", &meeting(2, "CONFIRMED"));
        let config: sioul_core::config::Config = toml::from_str("[[account]]\nid = \"m5-told\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"imap.example.org\"\n").unwrap();
        DRAFTS_CONFIG_HERE.with(|here| *here.borrow_mut() = Some(config));
        let report = sync_one(&client, "m5-told", &home_url, "work").unwrap();
        DRAFTS_CONFIG_HERE.with(|here| *here.borrow_mut() = None);
        let before = puts(&dav).len();
        sync_one(&client, "m5-told", &home_url, "work").unwrap();
        sioul_core::agenda::own_addresses_here(None);
        let left = sioul_core::compose::Draft::all().into_iter().filter(|d| d.calendar.as_deref().is_some_and(|ics| ics.contains("UID:m5-told"))).count();
        assert_eq!(left, 0, "a second message for Anne");
        assert!(report.meetings[0].reinvited.is_empty() && report.meetings[0].invited.is_empty(), "{report:?}");
        assert_eq!(report.conflicts.len(), 1, "the reminder kept among the earlier versions");
        assert!(sioul_core::lines::unfold(&std::fs::read_to_string(&file).unwrap()).contains(&"SEQUENCE:2".to_string()), "the server's version as it is");
        assert_eq!(puts(&dav).len(), before, "nothing sent for it");
    }

    /// A server that only notes what it is asked, and with what login.
    #[derive(Default)]
    struct Elsewhere {
        seen: Mutex<Vec<String>>,
    }

    impl stand_in::Server for Elsewhere {
        fn misbehaves(&self, _: &stand_in::Request) -> Option<Fault> {
            None
        }

        fn answer(&self, request: &stand_in::Request) -> stand_in::Reply {
            self.seen.lock().unwrap().push(format!("{} {} {}", request.method, request.path, request.header("Authorization").unwrap_or("")));
            stand_in::Reply::new(404, "")
        }
    }

    /// A server whose answers name another server (a calendar there, an item
    /// there, as a hostile or broken one would): the login never goes there,
    /// the sync says so, and its own calendars sync all the same.
    #[test]
    fn the_login_stays_on_the_account_s_server() {
        let account = account("kept-to");
        let elsewhere = Arc::new(Elsewhere::default());
        let there = stand_in::serve(elsewhere.clone());
        // "mine" holds an item of its own; "only-there" none but the one it names there,
        // which a multiget does not bring, so that it is asked for alone.
        let (dav, home) = Dav::start(&["mine", "only-there"]);
        Homes { calendars: Some(home.clone()), contacts: None }.save(&account.id).unwrap();
        dav.put("mine", "new.ics", &event("new", "New here"));
        dav.name_elsewhere(&there);
        let report = sync_with(&client(), &account).unwrap();
        assert!(matches!(report.problems.first(), Some(SyncError::Elsewhere(url)) if url.starts_with(&there)), "{report:?}");
        assert!(folder("kept-to", "mine").join("new.ics").exists());
        assert!(dav.seen().iter().any(|s| s.starts_with("REPORT /cal/only-there/")), "{:?}", dav.seen());
        assert!(elsewhere.seen.lock().unwrap().is_empty(), "{:?}", elsewhere.seen.lock().unwrap());
        // Said in words, with the address.
        let said = report.problems[0].sentence(&sioul_core::i18n::Translator::new("en"), "Calendars");
        assert!(said.starts_with("Calendars: the server named an address on another server") && said.contains(&there), "{said}");
        // Its own server's addresses go through, whatever their spelling.
        let kept = client();
        kept.keep_to(&Homes { calendars: Some(home.clone()), contacts: None });
        assert!(kept.mine(&format!("{home}mine/new.ics")).is_ok());
        assert!(kept.mine(&home.replacen("http://", "HTTP://", 1)).is_ok());
        assert!(kept.mine(&format!("{there}/cal/")).is_err());
        assert!(kept.mine("https://127.0.0.1/cal/").is_err());
        // Before the homes are known, finding them keeps to the domain started from.
        let pointing = stand_in::serve(Arc::new(Pointing(format!("{}/principals/jane/", there.replace("127.0.0.1", "localhost")))));
        assert!(matches!(super::home(&client(), Kind::Calendars, &format!("{pointing}/")), Err(SyncError::Elsewhere(url)) if url.contains("localhost")));
        assert!(elsewhere.seen.lock().unwrap().is_empty());
    }

    /// A server whose principal is at the address it is given.
    struct Pointing(String);

    impl stand_in::Server for Pointing {
        fn misbehaves(&self, _: &stand_in::Request) -> Option<Fault> {
            None
        }

        fn answer(&self, _: &stand_in::Request) -> stand_in::Reply {
            stand_in::Reply::new(
                207,
                format!(
                    r#"<?xml version="1.0" encoding="utf-8"?><d:multistatus xmlns:d="DAV:"><d:response><d:href>/</d:href><d:propstat><d:prop><d:current-user-principal><d:href>{}</d:href></d:current-user-principal></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#,
                    self.0
                ),
            )
        }
    }

    /// A server that holds a calendar home, wherever it is asked, and notes who asks.
    #[derive(Default)]
    struct Homed {
        seen: Mutex<Vec<String>>,
    }

    impl stand_in::Server for Homed {
        fn misbehaves(&self, _: &stand_in::Request) -> Option<Fault> {
            None
        }

        fn answer(&self, request: &stand_in::Request) -> stand_in::Reply {
            self.seen.lock().unwrap().push(request.path.clone());
            stand_in::Reply::new(
                207,
                r#"<?xml version="1.0" encoding="utf-8"?><d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:response><d:href>/me/</d:href><d:propstat><d:prop><d:current-user-principal><d:href>/me/</d:href></d:current-user-principal><c:calendar-home-set><d:href>/cal/</d:href></c:calendar-home-set></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#,
            )
        }
    }

    /// The domain's own records are asked once nothing else answered (RFC 6764 §3), and, since
    /// nothing signs them, a login goes only within the address's domain or its mail server's:
    /// any other server they name is said, and is sent nothing.
    #[test]
    fn a_domain_s_records_are_followed_within_it_alone() {
        let homed = Arc::new(Homed::default());
        let there = stand_in::serve(homed.clone());
        let named = |kind: Kind| (kind == Kind::Calendars).then(|| format!("{there}/dav"));
        let none = |_: Kind| Vec::new();
        let ours = Homes { calendars: Some(format!("{there}/cal/")), contacts: None };
        assert!(matches!(homes_from(&client(), "jane@example.org", Some("imap.example.net"), &none, &named), Err(SyncError::Elsewhere(url)) if url.starts_with(&there)));
        assert!(homed.seen.lock().unwrap().is_empty(), "no login sent to a server only the records name");
        assert_eq!(homes_from(&client(), "jane@127.0.0.1", None, &none, &named).unwrap(), ours);
        assert_eq!(homes_from(&client(), "jane@example.org", Some("127.0.0.1"), &none, &named).unwrap(), ours, "the mail server's own");
        assert_eq!(homed.seen.lock().unwrap()[0], "/dav", "at the path they give");
        let unasked = |kind: Kind| if kind == Kind::Calendars { panic!("asked after an answer") } else { None };
        assert_eq!(homes_from(&client(), "jane@example.org", None, &|kind| if kind == Kind::Calendars { vec![format!("{there}/")] } else { Vec::new() }, &unasked).unwrap(), ours);
        assert!(matches!(homes_from(&client(), "jane@example.org", None, &none, &|_| None), Err(SyncError::NotFound(domain)) if domain == "example.org"));
    }

    #[test]
    fn origins_are_scheme_host_and_port() {
        assert_eq!(origin("https://Dav.Example.org/remote.php/dav/").as_deref(), Some("https://dav.example.org:443"));
        assert_eq!(origin("https://dav.example.org:443/x"), origin("https://dav.example.org/y?z"));
        assert_ne!(origin("https://dav.example.org:8443/"), origin("https://dav.example.org/"));
        assert_ne!(origin("http://dav.example.org/"), origin("https://dav.example.org/"));
        // A login before the host is not the host.
        assert_eq!(origin("https://dav.example.org@other.example.org/").as_deref(), Some("https://other.example.org:443"));
        assert_eq!(origin("https://[2001:db8::1]:8443/").as_deref(), Some("https://[2001:db8::1]:8443"));
        assert_eq!(origin("https://[2001:db8::1]/").as_deref(), Some("https://[2001:db8::1]:443"));
        assert_eq!(origin("/cal/a/"), None);
        assert_eq!(origin("https://dav.example.org:x/"), None);
        assert_eq!(origin("ftp://dav.example.org/"), None);
    }

    /// A new task its server does not take, for a reason that may pass (a
    /// server error at its PUT, as on a real account on 10 December 2026):
    /// said by its title with the server's status, its list alone named as
    /// failed, the other calendar of the account synced and not named; sent
    /// again at the next sync, and nothing said once its server takes it.
    #[test]
    fn a_new_item_its_server_does_not_take_names_its_list_alone() {
        let account = account("not-taken");
        let (dav, home) = Dav::start(&["plan", "personal"]);
        dav.holds("plan", &["VTODO"]);
        Homes { calendars: Some(home), contacts: None }.save(&account.id).unwrap();
        sync_with(&client(), &account).unwrap();
        let task = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:not-taken-1\r\nDTSTAMP:20261030T174138Z\r\nSUMMARY:Do the laundry\r\nSTATUS:COMPLETED\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        std::fs::write(folder("not-taken", "plan").join("other-name.ics"), task).unwrap();
        let refusing = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let refuse = Arc::clone(&refusing);
        dav.fault(move |r: &stand_in::Request| (r.method == "PUT" && r.path.starts_with("/cal/plan/") && refuse.load(std::sync::atomic::Ordering::Relaxed)).then_some(Fault::Status(500)));
        let report = sync_with(&client(), &account).unwrap();
        assert_eq!(report.collections, 1, "personal synced: {report:?}");
        let [(Kind::Calendars, id, SyncError::Said(code, detail))] = report.failed.as_slice() else { panic!("{:?}", report.failed) };
        assert_eq!((id.as_str(), *code), ("plan", crate::said::NOT_TAKEN));
        assert!(detail.starts_with("Do the laundry (PUT ") && detail.ends_with(": 500)"), "{detail}");
        let fr = report.failed[0].2.sentence(&sioul_core::i18n::Translator::new("fr"), "Example");
        assert!(fr.contains("«\u{202f}Do the laundry") && !fr.contains("sync-said"), "{fr}");
        assert!(!dav.items("plan").contains_key("other-name.ics"));
        refusing.store(false, std::sync::atomic::Ordering::Relaxed);
        let later = sync_with(&client(), &account).unwrap();
        assert!(later.failed.is_empty() && later.problems.is_empty(), "{later:?}");
        assert!(dav.items("plan").contains_key("other-name.ics"), "sent again, taken");
    }

    /// What did not reach its server, item by item (`sioul_core::refused`):
    /// a new task its server answers 500 is kept in the log with its title,
    /// what was tried and the status; kept on this device only, it is not
    /// sent, even once its server would take it, and nothing is said of its
    /// list; sent as a new item, it goes under a fresh address and a fresh
    /// UID, and its line leaves the log once its server takes it.
    #[test]
    fn a_refused_item_is_logged_kept_here_and_sent_as_new() {
        let account = account("refused-log");
        let (dav, home) = Dav::start(&["plan"]);
        dav.holds("plan", &["VTODO"]);
        Homes { calendars: Some(home), contacts: None }.save(&account.id).unwrap();
        sync_with(&client(), &account).unwrap();
        let task = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:refused-1\r\nDTSTAMP:20261030T174138Z\r\nSUMMARY:Do the laundry\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        std::fs::write(folder("refused-log", "plan").join("held.ics"), task).unwrap();
        let refusing = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let puts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (refuse, counted) = (Arc::clone(&refusing), Arc::clone(&puts));
        dav.fault(move |r: &stand_in::Request| {
            let ours = r.method == "PUT" && r.path.starts_with("/cal/plan/");
            if ours {
                counted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            (ours && refuse.load(std::sync::atomic::Ordering::Relaxed)).then_some(Fault::Status(500))
        });
        sync_with(&client(), &account).unwrap();
        let log = refused::Log::load(&refused::Log::path(&state_dir()));
        let entry = log.get("calendars/refused-log/plan/held.ics").cloned().unwrap_or_else(|| panic!("{log:?}"));
        assert_eq!((entry.what.as_str(), entry.title.as_str(), entry.uid.as_str(), entry.tried, entry.status, entry.tries), ("task", "Do the laundry", "refused-1", Tried::Send, 500, 1));
        assert!(entry.request.starts_with("PUT ") && entry.request.ends_with("/cal/plan/held.ics"), "{}", entry.request);
        // Kept on this device only: never sent, nothing said, even once its server would take it.
        crate::unsent::keep_here(&entry.key(), true).unwrap();
        refusing.store(false, std::sync::atomic::Ordering::Relaxed);
        let before = puts.load(std::sync::atomic::Ordering::Relaxed);
        let report = sync_with(&client(), &account).unwrap();
        assert_eq!(puts.load(std::sync::atomic::Ordering::Relaxed), before, "kept here: not sent");
        assert!(report.failed.is_empty(), "{:?}", report.failed);
        assert!(dav.items("plan").is_empty());
        assert!(refused::Log::load(&refused::Log::path(&state_dir())).get(&entry.key()).is_some_and(|e| e.held), "its line stays, marked");
        // Sent as a new item: a fresh address and a fresh UID (a server error at a new item).
        crate::unsent::keep_here(&entry.key(), false).unwrap();
        let renewed = crate::unsent::renew(&entry.key()).unwrap();
        assert!(!renewed.from.exists() && renewed.to.exists() && renewed.to != renewed.from);
        assert_eq!(renewed.uid_was, "refused-1");
        let fresh = std::fs::read_to_string(&renewed.to).unwrap();
        assert!(!fresh.contains("UID:refused-1") && fresh.contains("SUMMARY:Do the laundry"), "{fresh}");
        let new_name = renewed.to.file_name().unwrap().to_string_lossy().into_owned();
        let report = sync_with(&client(), &account).unwrap();
        assert!(report.failed.is_empty(), "{:?}", report.failed);
        assert_eq!(dav.items("plan").keys().cloned().collect::<Vec<_>>(), [new_name.clone()], "its new address");
        assert!(refused::Log::load(&refused::Log::path(&state_dir())).entries.iter().all(|e| e.account != "refused-log"), "taken: its line left");
    }

    /// The same refusal three times, and the item waits an hour before its
    /// next try: not sent at the next sync, its list still said as failed,
    /// with the words that say it is tried less often; "Try again now" sends it.
    #[test]
    fn an_item_refused_the_same_way_waits_longer_and_is_still_said() {
        let account = account("refused-wait");
        let (dav, home) = Dav::start(&["plan"]);
        dav.holds("plan", &["VTODO"]);
        Homes { calendars: Some(home), contacts: None }.save(&account.id).unwrap();
        sync_with(&client(), &account).unwrap();
        let task = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:waits-1\r\nDTSTAMP:20261030T174138Z\r\nSUMMARY:Waits\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        std::fs::write(folder("refused-wait", "plan").join("waits.ics"), task).unwrap();
        let puts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = Arc::clone(&puts);
        dav.fault(move |r: &stand_in::Request| {
            let ours = r.method == "PUT" && r.path.starts_with("/cal/plan/");
            if ours {
                counted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            ours.then_some(Fault::Status(500))
        });
        for _ in 0..refused::PATIENCE {
            sync_with(&client(), &account).unwrap();
        }
        assert_eq!(puts.load(std::sync::atomic::Ordering::Relaxed), refused::PATIENCE as usize);
        let report = sync_with(&client(), &account).unwrap();
        assert_eq!(puts.load(std::sync::atomic::Ordering::Relaxed), refused::PATIENCE as usize, "waits: not sent");
        let [(Kind::Calendars, id, SyncError::Said(code, detail))] = report.failed.as_slice() else { panic!("{:?}", report.failed) };
        assert_eq!((id.as_str(), *code), ("plan", crate::said::WAITING));
        assert!(detail.starts_with("Waits (PUT ") && detail.ends_with(": 500)"), "{detail}");
        let key = "calendars/refused-wait/plan/waits.ics";
        let entry = refused::Log::load(&refused::Log::path(&state_dir())).get(key).cloned().unwrap();
        assert_eq!((entry.tries, entry.next - entry.last), (refused::PATIENCE, 3600));
        crate::unsent::retry(key).unwrap();
        sync_with(&client(), &account).unwrap();
        assert_eq!(puts.load(std::sync::atomic::Ordering::Relaxed), refused::PATIENCE as usize + 1, "tried again now");
    }

    /// "Refresh everything" sends every item that waits, even asked while its
    /// account's sync lock is held, and none kept on this device only; a newer
    /// Sioul sends each once more by itself, then lets it wait as usual.
    #[test]
    fn refreshing_or_a_newer_sioul_sends_what_waits() {
        use std::sync::atomic::Ordering::Relaxed;
        let account = account("refused-all");
        let (dav, home) = Dav::start(&["plan"]);
        dav.holds("plan", &["VTODO"]);
        Homes { calendars: Some(home), contacts: None }.save(&account.id).unwrap();
        sync_with(&client(), &account).unwrap();
        for name in ["one", "two", "kept"] {
            let task = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:all-{name}\r\nDTSTAMP:20261030T174138Z\r\nSUMMARY:{name}\r\nEND:VTODO\r\nEND:VCALENDAR\r\n");
            std::fs::write(folder("refused-all", "plan").join(format!("{name}.ics")), task).unwrap();
        }
        let puts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = Arc::clone(&puts);
        dav.fault(move |r: &stand_in::Request| {
            let ours = r.method == "PUT" && r.path.starts_with("/cal/plan/");
            if ours {
                counted.fetch_add(1, Relaxed);
            }
            ours.then_some(Fault::Status(500))
        });
        for _ in 0..refused::PATIENCE {
            sync_with(&client(), &account).unwrap();
        }
        let key = |name: &str| format!("calendars/refused-all/plan/{name}.ics");
        crate::unsent::keep_here(&key("kept"), true).unwrap();
        let sent = || {
            puts.store(0, Relaxed);
            sync_with(&client(), &account).unwrap();
            puts.load(Relaxed)
        };
        assert_eq!(sent(), 0, "they wait");
        let held = crate::unsent::hold_sync(&account.id, Duration::from_secs(5)).unwrap();
        assert!(crate::unsent::retry_all().unwrap() >= 2);
        drop(held);
        assert_eq!(sent(), 2, "both sent, not the one kept here");
        for _ in 1..refused::PATIENCE {
            sent();
        }
        assert_eq!(sent(), 0, "refused again, they wait again");
        // Last tried by an older Sioul, or by one that named no version.
        let by = |name: &str, version: &str| {
            refused::change(&refused::Log::path(&state_dir()), |log| log.get_mut(&key(name)).unwrap().by = version.into()).unwrap();
        };
        by("one", "0.1.0");
        by("kept", "0.1.0");
        assert_eq!(sent(), 1, "the newer Sioul tries it");
        assert_eq!(sent(), 0, "once");
        by("two", "");
        assert_eq!((sent(), sent()), (1, 0));
    }

    /// F1: a calendar the server fails on, or whose connection drops, does
    /// not keep the others from syncing.
    #[test]
    fn one_bad_calendar_does_not_stop_the_others() {
        let account = account("bad-one");
        let (dav, home) = Dav::start(&["a", "b"]);
        Homes { calendars: Some(home), contacts: None }.save(&account.id).unwrap();
        dav.put("b", "new.ics", &event("new", "New in b"));
        dav.fault(nth(1, |r| r.method == "PROPFIND" && r.path == "/cal/a/", Fault::Status(500)));
        let report = sync_with(&client(), &account).unwrap();
        assert!(matches!(report.problems.first(), Some(SyncError::Server(e)) if e.contains("/cal/a/")), "{report:?}");
        assert_eq!((report.listed, report.collections), (2, 1));
        // The one that failed is named, so that its row alone says so; b is not.
        assert!(matches!(report.failed.as_slice(), [(Kind::Calendars, id, SyncError::Server(_))] if id == "a"), "{:?}", report.failed);
        assert!(folder("bad-one", "b").join("new.ics").exists());
        dav.put("b", "newer.ics", &event("newer", "Newer in b"));
        dav.fault(nth(1, |r| r.method == "PROPFIND" && r.path == "/cal/a/", Fault::Drop));
        assert!(matches!(sync_with(&client(), &account).unwrap().problems.first(), Some(SyncError::Network(_))));
        assert!(folder("bad-one", "b").join("newer.ics").exists());
        assert_eq!(sync_with(&client(), &account).unwrap().collections, 2);
    }

    /// (Each test's calendars named apart: a batch's pace is kept by the
    /// calendar's path, in this process, `PACE`; the big one first in the
    /// server's order, which is the names'.)
    ///
    /// The phone's calendars of 21 October 2026: every calendar the server
    /// lists is made here (its folder, name and state) before any is pulled,
    /// so that each is listed, can be written to and is reached even while
    /// a big first one's pull is cut; and the big one has turns, never
    /// keeping the others waiting.
    #[test]
    fn every_listed_calendar_exists_before_any_is_pulled() {
        let account = account("listed-first");
        let (dav, home) = Dav::start(&["early", "later-a", "later-b"]);
        Homes { calendars: Some(home), contacts: None }.save(&account.id).unwrap();
        for n in 0..300 {
            dav.put("early", &format!("e{n}.ics"), &event(&format!("uid-{n}"), &format!("Event {n}")));
        }
        dav.put("later-a", "x.ics", &event("x", "In a"));
        dav.put("later-b", "y.ics", &event("y", "In b"));
        // Each of early's batches slow: its turn ends after one, the others have theirs.
        dav.fault(|r: &stand_in::Request| (r.method == "REPORT" && r.path == "/cal/early/" && r.body.contains("multiget")).then_some(Fault::Late(Duration::from_millis(200))));
        let report = sync_with(&client(), &account).unwrap();
        assert_eq!((report.listed, report.collections, report.registered), (3, 3, 3), "{report:?}");
        assert_eq!(sync_with(&client(), &account).unwrap().registered, 0, "made already: nothing new for the pages");
        let mine: Vec<_> = vdir::collections(Kind::Calendars).into_iter().filter(|c| c.account == "listed-first").collect();
        assert_eq!(mine.len(), 3, "{mine:?}");
        for name in ["early", "later-a", "later-b"] {
            assert!(vdir::state_path("listed-first", Kind::Calendars, name).exists(), "{name}: its state");
        }
        assert_eq!(local_files(&folder("listed-first", "early"), Kind::Calendars).len(), 300);
        let seen = dav.seen();
        let first_a = seen.iter().position(|s| s.starts_with("REPORT /cal/later-a/")).unwrap();
        let last_big = seen.iter().rposition(|s| s.starts_with("REPORT /cal/early/")).unwrap();
        assert!(first_a < last_big, "a waited for early's whole pull: {seen:?}");
    }

    /// A task list made on the server while Sioul runs (in another app) is made
    /// here at the next sync and counted for the pages; one removed there goes
    /// here too, counted as well (the test report of 30 November 2026).
    #[test]
    fn a_list_made_or_removed_on_the_server_follows_while_running() {
        let account = account("lists-follow");
        let (dav, home) = Dav::start(&["home"]);
        Homes { calendars: Some(home), contacts: None }.save(&account.id).unwrap();
        assert_eq!(sync_with(&client(), &account).unwrap().registered, 1);
        let mine = || vdir::collections(Kind::Calendars).into_iter().filter(|c| c.account == "lists-follow").map(|c| c.id).collect::<Vec<_>>();
        assert_eq!(mine(), vec!["home"]);
        dav.add_calendar("errands");
        dav.holds("errands", &["VTODO"]);
        dav.put("errands", "milk.ics", "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//tests//EN\r\nBEGIN:VTODO\r\nUID:milk\r\nDTSTAMP:20261130T090000Z\r\nSUMMARY:Buy milk\r\nEND:VTODO\r\nEND:VCALENDAR\r\n");
        let report = sync_with(&client(), &account).unwrap();
        assert_eq!(report.registered, 1, "the new list counted for the pages: {report:?}");
        assert_eq!(mine(), vec!["errands", "home"]);
        assert!(folder("lists-follow", "errands").join("milk.ics").exists());
        dav.remove_calendar("errands");
        let report = sync_with(&client(), &account).unwrap();
        assert_eq!(report.registered, 1, "the list gone counted for the pages: {report:?}");
        assert_eq!(mine(), vec!["home"]);
        assert_eq!(sync_with(&client(), &account).unwrap().registered, 0, "nothing new: nothing for the pages");
    }

    /// A first pull cut short (Android killed Sioul, the line dropped): the
    /// later calendars are there already, and the next sync loses nothing.
    #[test]
    fn a_killed_first_pull_does_not_hide_the_others() {
        let account = account("killed-first");
        let (dav, home) = Dav::start(&["first", "second", "third"]);
        Homes { calendars: Some(home), contacts: None }.save(&account.id).unwrap();
        for n in 0..120 {
            dav.put("first", &format!("e{n}.ics"), &event(&format!("uid-{n}"), &format!("Event {n}")));
        }
        dav.put("third", "y.ics", &event("y", "In b"));
        // Cut at first's first batch, as a process killed then would be: nothing after it ran. At
        // that moment, second and third are made already, before any pull (the root of the bug).
        let made_before = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let seen_made = Arc::clone(&made_before);
        dav.fault(move |r: &stand_in::Request| {
            if r.method == "REPORT" && r.path == "/cal/first/" && r.body.contains("multiget") && !seen_made.swap(true, std::sync::atomic::Ordering::SeqCst) {
                let made = ["second", "third"].iter().all(|name| folder("killed-first", name).join("displayname").exists()) && vdir::state_path("killed-first", Kind::Calendars, "third").exists();
                seen_made.store(made, std::sync::atomic::Ordering::SeqCst);
                return Some(Fault::Drop);
            }
            None
        });
        let report = sync_with(&client(), &account).unwrap();
        assert!(matches!(report.problems.first(), Some(SyncError::Network(_))), "{report:?}");
        assert!(["first", "second", "third"].iter().all(|name| folder("killed-first", name).is_dir()), "every calendar made before the cut");
        assert!(made_before.load(std::sync::atomic::Ordering::SeqCst), "second and third were made before first's first pull");
        assert!(folder("killed-first", "third").join("y.ics").exists());
        let report = sync_with(&client(), &account).unwrap();
        assert!(report.problems.is_empty() && report.collections == 3, "{report:?}");
        assert_eq!(local_files(&folder("killed-first", "first"), Kind::Calendars).len(), 120);
        assert!(puts(&dav).is_empty(), "nothing sent back: {:?}", dav.seen());
    }

    /// A lasting error on one calendar (a calendar shared with you refusing
    /// your login): that one alone fails, said with the counts; the others
    /// sync, and the account is not stopped.
    #[test]
    fn a_lasting_error_on_one_calendar_keeps_the_others() {
        let account = account("lasting-one");
        let (dav, home) = Dav::start(&["a", "b", "c"]);
        Homes { calendars: Some(home), contacts: None }.save(&account.id).unwrap();
        dav.put("a", "x.ics", &event("x", "In a"));
        dav.put("c", "z.ics", &event("z", "In c"));
        dav.fault(|r: &stand_in::Request| (r.path.starts_with("/cal/b/")).then_some(Fault::Status(401)));
        let report = sync_with(&client(), &account).unwrap();
        assert_eq!((report.listed, report.collections), (3, 2), "{report:?}");
        assert!(matches!(report.problems.as_slice(), [SyncError::Login(_)]), "{report:?}");
        assert!(folder("lasting-one", "a").join("x.ics").exists() && folder("lasting-one", "c").join("z.ics").exists());
        assert!(folder("lasting-one", "b").is_dir(), "listed, made, to be pulled once it answers");
    }

    /// Calendars never wait for contacts: an address book failing first, or
    /// its home refusing the login, and the calendars sync all the same.
    #[test]
    fn calendars_do_not_wait_for_contacts() {
        let account = account("contacts-first");
        let (dav, home) = Dav::start(&["a"]);
        let books = home.replace("/cal/", "/book/");
        Homes { calendars: Some(home), contacts: Some(books) }.save(&account.id).unwrap();
        dav.put("a", "x.ics", &event("x", "In a"));
        dav.fault(nth(1, |r| r.path.starts_with("/book/"), Fault::Status(500)));
        let report = sync_with(&client(), &account).unwrap();
        assert!(folder("contacts-first", "a").join("x.ics").exists(), "{report:?}");
        assert!(!report.problems.is_empty(), "the book's failure said");
        dav.put("a", "y.ics", &event("y", "Again in a"));
        dav.fault(|r: &stand_in::Request| r.path.starts_with("/book/").then_some(Fault::Status(401)));
        let result = sync_with(&client(), &account);
        assert!(matches!(result, Err(SyncError::Login(_))), "the contacts' home refused: the account's error, {result:?}");
        assert!(folder("contacts-first", "a").join("y.ics").exists(), "the calendars synced first all the same");
        let seen = dav.seen();
        let book = seen.iter().position(|s| s.contains("/book/")).unwrap();
        let calendar = seen.iter().position(|s| s.contains("/cal/a/")).unwrap();
        assert!(calendar < book, "calendars first: {seen:?}");
    }

    /// An event moved to another calendar of the same server: the new copy is
    /// sent first, and the old one deleted only once the server took it. A
    /// refused PUT leaves the old one there, on every device (the review of 22
    /// October 2026, F6).
    #[test]
    fn a_moved_event_is_deleted_there_only_once_its_new_copy_is() {
        let account = account("moved-later");
        let (dav, home) = Dav::start(&["a", "b"]);
        Homes { calendars: Some(home.clone()), contacts: None }.save(&account.id).unwrap();
        dav.put("a", "x.ics", &event("x", "Dentist"));
        sync_with(&client(), &account).unwrap();
        let (from, to) = (folder("moved-later", "a").join("x.ics"), folder("moved-later", "b").join("x-moved.ics"));
        assert!(from.exists());
        vdir::move_item(&from, &to).unwrap();
        let refusing = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let refuse = Arc::clone(&refusing);
        dav.fault(move |r: &stand_in::Request| (r.method == "PUT" && r.path.starts_with("/cal/b/") && refuse.load(std::sync::atomic::Ordering::Relaxed)).then_some(Fault::Status(403)));
        let _ = sync_with(&client(), &account);
        assert!(dav.items("a").contains_key("x.ics"), "the old copy stays while the new one is refused: {:?}", dav.seen());
        assert!(dav.items("b").is_empty());
        refusing.store(false, std::sync::atomic::Ordering::Relaxed);
        for _ in 0..2 {
            sync_with(&client(), &account).unwrap();
        }
        assert!(dav.items("a").is_empty(), "then the old one goes: {:?}", dav.seen());
        assert_eq!(dav.items("b").len(), 1);
        let seen = dav.seen();
        let put = seen.iter().position(|s| s.starts_with("PUT /cal/b/") && s.ends_with(" 201")).unwrap();
        let delete = seen.iter().position(|s| s.starts_with("DELETE /cal/a/")).unwrap();
        assert!(put < delete, "the new copy first: {seen:?}");
    }

    thread_local! {
        /// Item files read on this thread: each test syncs on its own.
        pub(super) static READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    fn reads() -> usize {
        READS.with(std::cell::Cell::get)
    }

    /// F9: a sync with nothing changed here reads no file, each known by its
    /// size and time; a file edited since is read, and sent.
    #[test]
    fn unchanged_files_are_not_read() {
        home();
        let (dav, home) = Dav::start(&["many"]);
        for n in 0..1000 {
            dav.put("many", &format!("e{n}.ics"), &event(&format!("u{n}"), "Same"));
        }
        let client = client();
        sync_one(&client, "unread", &home, "many").unwrap();
        // Written by that sync a moment ago, their times are not trusted yet; an hour later they are.
        let dir = folder("unread", "many");
        let hour_ago = std::time::SystemTime::now() - Duration::from_secs(3600);
        for file in local_files(&dir, Kind::Calendars) {
            std::fs::File::options().write(true).open(dir.join(file)).unwrap().set_modified(hour_ago).unwrap();
        }
        sync_one(&client, "unread", &home, "many").unwrap();
        let before = reads();
        assert_eq!(sync_one(&client, "unread", &home, "many").unwrap().sent, 0);
        assert_eq!(reads() - before, 0, "nothing read");
        std::fs::write(dir.join("e7.ics"), event("u7", "Edited")).unwrap();
        let before = reads();
        assert_eq!(sync_one(&client, "unread", &home, "many").unwrap().sent, 1);
        assert_eq!(reads() - before, 1, "the edited file only");
        assert!(dav.items("many")["e7.ics"].contains("SUMMARY:Edited"));
    }

    /// F7: an answer that keeps coming, however slowly, is read to its end
    /// (here over six times the stall limit); one that stops coming is given
    /// up after one stall, not after the whole budget.
    #[test]
    fn a_slow_answer_is_read_while_it_moves() {
        home();
        let (dav, home) = Dav::start(&["slow"]);
        for n in 0..40 {
            dav.put("slow", &format!("e{n}.ics"), &event(&format!("u{n}"), "Slow"));
        }
        let budget = Budget { connect: Duration::from_secs(5), stall: Duration::from_millis(500), whole: Duration::from_secs(60) };
        let client = Client { agent: agent(SAID, &budget), ..client() };
        dav.fault(nth(1, |r| r.body.contains("multiget"), Fault::Trickle(Duration::from_secs(3))));
        let started = std::time::Instant::now();
        assert_eq!(sync_one(&client, "slow", &home, "slow").unwrap().received, 40);
        assert!(started.elapsed() > Duration::from_secs(3));
        dav.put("slow", "late.ics", &event("late", "Late"));
        dav.fault(nth(1, |r| r.body.contains("sync-collection"), Fault::Late(Duration::from_secs(5))));
        dav.fault(nth(1, |r| r.method == "PROPFIND" && r.path == "/cal/slow/", Fault::Late(Duration::from_secs(5))));
        let started = std::time::Instant::now();
        assert!(matches!(sync_one(&client, "slow", &home, "slow"), Err(SyncError::Network(_))));
        assert!(started.elapsed() < Duration::from_secs(3), "{:?}", started.elapsed());
    }

    /// Item 12 of 9 October: a slow multiget halves the next batch of its
    /// collection, a cut one too (at the next sync), and quick answers grow
    /// it back, twice as large each time, to 50.
    #[test]
    fn batches_follow_the_answers() {
        home();
        let (dav, home) = Dav::start(&["paced", "cut"]);
        for n in 0..200 {
            dav.put("paced", &format!("e{n}.ics"), &event(&format!("p{n}"), "Paced"));
        }
        for n in 0..120 {
            dav.put("cut", &format!("e{n}.ics"), &event(&format!("c{n}"), "Cut"));
        }
        // How many items each multiget asks for, by calendar.
        let asked = std::sync::Arc::new(Mutex::new(Vec::<(String, usize)>::new()));
        let noted = std::sync::Arc::clone(&asked);
        dav.fault(move |r| {
            if r.body.contains("multiget") {
                noted.lock().unwrap().push((r.path.clone(), r.body.matches("<d:href>").count()));
            }
            None
        });
        let of = |calendar: &str| asked.lock().unwrap().iter().filter(|(path, _)| *path == format!("/cal/{calendar}/")).map(|(_, n)| *n).collect::<Vec<_>>();
        dav.fault(nth(1, |r| r.path == "/cal/paced/" && r.body.contains("multiget"), Fault::Late(SLOW + Duration::from_millis(300))));
        let client = client();
        assert_eq!(sync_one(&client, "paced", &home, "paced").unwrap().received, 200);
        assert_eq!(of("paced"), [50, 25, 50, 50, 25]);
        dav.fault(nth(1, |r| r.path == "/cal/cut/" && r.body.contains("multiget"), Fault::Drop));
        assert!(matches!(sync_one(&client, "paced-cut", &home, "cut"), Err(SyncError::Network(_))));
        assert_eq!(sync_one(&client, "paced-cut", &home, "cut").unwrap().received, 120);
        assert_eq!(of("cut"), [50, 25, 50, 45]);
    }

    /// Item 5 of 9 October: an invitation answered on two devices. The phone
    /// answered first: its copy is on the server. The computer's, sent as new
    /// under another name before its sync brought the phone's, meets that
    /// UID there (403 or 409 naming the other item, RFC 4791; Nextcloud's 400
    /// or a 412 naming none: found by a query): the server's item takes its
    /// place, in one file, sent no more. The same answer is said nowhere;
    /// another answer, the server's is kept, and said.
    #[test]
    fn an_invitation_answered_on_two_devices() {
        home();
        let invitation = |uid: &str, answer: &str| {
            format!(
                "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//tests//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261005T120000Z\r\nDTSTART:20261012T090000Z\r\nDTEND:20261012T100000Z\r\nSUMMARY:Review\r\nORGANIZER;CN=Jane:mailto:jane@example.org\r\nATTENDEE;CN=Me;PARTSTAT={answer}:mailto:me@example.net\r\nATTENDEE;CN=Paul:mailto:paul@example.org\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
            )
        };
        for (n, (status, named)) in [(403, true), (409, true), (400, false), (412, false)].into_iter().enumerate() {
            let (dav, home) = Dav::start(&["invited"]);
            dav.one_uid_each(status, named);
            let (client, account) = (client(), format!("invited-{n}"));
            sync_one(&client, &account, &home, "invited").unwrap();
            let dir = folder(&account, "invited");
            // Accepted on the phone, then on the computer.
            dav.put("invited", "phone.ics", &invitation("review-1", "ACCEPTED"));
            std::fs::write(dir.join("desk.ics"), invitation("review-1", "ACCEPTED")).unwrap();
            let report = sync_one(&client, &account, &home, "invited").unwrap();
            assert!(report.answered.is_empty() && report.conflicts.is_empty(), "{status}: {report:?}");
            assert_eq!(local_files(&dir, Kind::Calendars), BTreeSet::from(["desk.ics".to_string()]), "{status}: one file, under its name here");
            assert_eq!(dav.items("invited").len(), 1, "{status}");
            let again = sync_one(&client, &account, &home, "invited").unwrap();
            assert_eq!((again.sent, again.received), (0, 0), "{status}: settled: {again:?}");
            // Maybe on the phone, accepted on the computer: the phone's answer is kept here, and said.
            dav.put("invited", "phone-2.ics", &invitation("review-2", "TENTATIVE"));
            std::fs::write(dir.join("desk-2.ics"), invitation("review-2", "ACCEPTED")).unwrap();
            let report = sync_one(&client, &account, &home, "invited").unwrap();
            assert_eq!(report.answered, [("Review".to_string(), "TENTATIVE".to_string())], "{status}: {report:?}");
            assert!(report.conflicts.is_empty(), "{status}: {report:?}");
            assert!(std::fs::read_to_string(dir.join("desk-2.ics")).unwrap().contains("PARTSTAT=TENTATIVE:mailto:me@example.net"), "{status}");
            assert_eq!(local_files(&dir, Kind::Calendars).len(), 2, "{status}");
            assert!(dav.items("invited")["phone-2.ics"].contains("PARTSTAT=TENTATIVE"), "{status}: the server's left as it was");
            assert!(!puts(&dav).iter().any(|p| p.ends_with(" 201") || p.ends_with(" 204")), "{status}: nothing written there: {:?}", dav.seen());
        }
    }

    /// A2: after a refused password the watcher waits, parked, instead of
    /// ending: nudged with the same password kept, it does not try again
    /// (retries can lock an account), unless "Sync now" asks; with another
    /// password, it does at once.
    #[test]
    fn a_refused_password_parks_the_watcher() {
        let control = Control::default();
        let syncs = std::sync::atomic::AtomicUsize::new(0);
        let kept = std::sync::Mutex::new("old".to_string());
        let (said, heard) = std::sync::mpsc::channel();
        std::thread::scope(|s| {
            s.spawn(|| {
                let sync = || match syncs.fetch_add(1, std::sync::atomic::Ordering::Relaxed) {
                    0 | 1 => Err(SyncError::Login("PROPFIND: 401".into())),
                    _ => Ok(Report::default()),
                };
                watch_with(&control, Duration::from_secs(3600), sync, || Some(kept.lock().unwrap().clone()), |result| said.send(result.is_ok()).unwrap());
            });
            assert_eq!(heard.recv_timeout(Duration::from_secs(5)), Ok(false), "refused");
            control.nudge();
            assert!(heard.recv_timeout(Duration::from_millis(300)).is_err(), "the same password: parked");
            control.retry();
            assert_eq!(heard.recv_timeout(Duration::from_secs(5)), Ok(false), "Sync now: tried, refused again");
            *kept.lock().unwrap() = "new".into();
            control.nudge();
            assert_eq!(heard.recv_timeout(Duration::from_secs(5)), Ok(true), "another: synced at once");
            control.stop();
        });
        assert_eq!(syncs.load(std::sync::atomic::Ordering::Relaxed), 3);
    }

    /// F8: an event deleted there while changed here: your version is set
    /// aside before its file goes, never lost.
    #[test]
    fn a_change_to_an_item_gone_there_is_set_aside() {
        home();
        let (dav, home) = Dav::start(&["gone"]);
        dav.put("gone", "x.ics", &event("x", "Before"));
        let client = client();
        sync_one(&client, "gone-edited", &home, "gone").unwrap();
        let file = folder("gone-edited", "gone").join("x.ics");
        dav.delete("gone", "x.ics");
        std::fs::write(&file, event("x", "Edited here")).unwrap();
        let report = sync_one(&client, "gone-edited", &home, "gone").unwrap();
        assert_eq!((report.removed, report.conflicts.len()), (1, 1), "{report:?}");
        assert!(std::fs::read_to_string(&report.conflicts[0]).unwrap().contains("SUMMARY:Edited here"));
        assert!(!file.exists());
        assert!(state_of("gone-edited", "gone").items.is_empty());
    }

    /// F5: two syncs of one account at once (the window's watcher and `sioul
    /// task add`) take turns: a new event is sent once, and known once.
    #[test]
    fn one_sync_of_an_account_at_a_time() {
        let account = account("one-at-a-time");
        let (dav, home) = Dav::start(&["a"]);
        Homes { calendars: Some(home), contacts: None }.save(&account.id).unwrap();
        sync_with(&client(), &account).unwrap();
        std::fs::write(folder("one-at-a-time", "a").join("new.ics"), event("new", "New")).unwrap();
        dav.fault(|r| (r.method == "PUT").then_some(Fault::Late(Duration::from_millis(300))));
        let both: Vec<_> = (0..2)
            .map(|_| {
                let account = account.clone();
                std::thread::spawn(move || sync_with(&client(), &account))
            })
            .collect();
        for sync in both {
            sync.join().unwrap().unwrap();
        }
        assert_eq!(puts(&dav), ["PUT /cal/a/new.ics 201"]);
        assert_eq!(state_of("one-at-a-time", "a").items.iter().filter(|i| i.file == "new.ics").count(), 1);
    }

    /// F1: a push cut by the network keeps its place: the items sent before
    /// carry their new ETags, the others are still known as they were.
    #[test]
    fn a_cut_push_keeps_its_place() {
        home();
        let (dav, home) = Dav::start(&["four"]);
        for n in 0..4 {
            dav.put("four", &format!("e{n}.ics"), &event(&format!("u{n}"), "Before"));
        }
        let client = client();
        sync_one(&client, "cut-push", &home, "four").unwrap();
        let dir = folder("cut-push", "four");
        for n in 0..4 {
            std::fs::write(dir.join(format!("e{n}.ics")), event(&format!("u{n}"), "After")).unwrap();
        }
        let before = state_of("cut-push", "four").items;
        dav.fault(nth(3, |r| r.method == "PUT", Fault::Drop));
        let mut state = state_of("cut-push", "four");
        let (mut refetch, mut report) = (BTreeSet::new(), Report::default());
        let state_path = vdir::state_path("cut-push", Kind::Calendars, "four");
        assert!(push(&client, Kind::Calendars, &dir, &listed(&client, &home, "four"), &mut state, &state_path, &mut refetch, &mut report).is_err());
        assert_eq!(state.items.len(), 4, "every item still known: {:?}", state.items);
        for (now, then) in state.items.iter().zip(&before).take(2) {
            assert_ne!(now.etag, then.etag);
            assert_eq!(Some(now.hash.clone()), hash_of(&dir.join(&now.file)));
        }
        assert_eq!(state.items[2..], before[2..]);
        // Saved after each PUT its server took (review of round 4, R4-G): on disk as in memory.
        assert_eq!(state_of("cut-push", "four").items, state.items);
    }

    /// A task as Sioul wrote them up to 27 October 2026 (fiction): the RFC
    /// 9253 lines a phone's account manager on ical4j 3.2.13 crashes on, and
    /// a wait it would turn into a parent.
    fn old_task(uid: &str, summary: &str) -> String {
        format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//Sioul//EN\r\nBEGIN:VTODO\r\nUID:{uid}\r\nDTSTAMP:20261020T080000Z\r\nSEQUENCE:2\r\nSUMMARY:{summary}\r\nDTSTART;VALUE=DATE:20261028\r\nDUE;VALUE=DATE:20261030\r\nCONCEPT:tag:aurelienpierre.com,2026:sioul/task-type/online\r\nRELATED-TO;RELTYPE=DEPENDS-ON:papers\r\nLINK;LINKREL=describedby;VALUE=URI:sioul:note/admin/form.md\r\nREFID:paperwork\r\nEND:VTODO\r\nEND:VCALENDAR\r\n"
        )
    }

    /// Whether an item holds a line a phone's account manager cannot send back.
    fn crashes_the_phone(text: &str) -> bool {
        sioul_core::lines::unfold(text).iter().any(|l| ["LINK", "CONCEPT", "REFID"].contains(&sioul_core::lines::raw_name(l).as_str()) || l.starts_with("RELATED-TO;RELTYPE=DEPENDS-ON"))
    }

    /// The tasks a list on the server holds in the earlier form, as an
    /// earlier Sioul wrote them: once the pull brought them, each sent
    /// rewritten over its server's copy (`If-Match`), its SEQUENCE kept,
    /// and kept so here, never as a change made here; the list said done
    /// (`State::interop`), and nothing sent again.
    #[test]
    fn a_list_s_earlier_forms_are_rewritten_over_their_copies_once() {
        home();
        let (dav, home) = Dav::start(&["tasks"]);
        dav.holds("tasks", &["VTODO"]);
        for n in 0..3 {
            dav.put("tasks", &format!("t{n}.ics"), &old_task(&format!("t-{n}"), &format!("Task {n}")));
        }
        let client = client();
        let report = sync_one(&client, "rewritten", &home, "tasks").unwrap();
        assert_eq!((report.received, report.rewritten, report.sent, report.conflicts.len()), (3, 3, 0, 0), "{report:?}");
        assert_eq!(puts(&dav).len(), 3, "each once, over its copy: {:?}", dav.seen());
        for (name, text) in dav.items("tasks") {
            assert!(!crashes_the_phone(&text) && text.contains("X-SIOUL-LINK;LINKREL=describedby") && text.contains("SEQUENCE:2"), "{name}: {text}");
            assert_eq!(std::fs::read_to_string(folder("rewritten", "tasks").join(&name)).unwrap(), text, "kept so here");
        }
        assert_eq!(state_of("rewritten", "tasks").interop, sioul_core::interop::FORMAT);
        let report = sync_one(&client, "rewritten", &home, "tasks").unwrap();
        assert_eq!((report.sent, report.rewritten, puts(&dav).len()), (0, 0, 3), "{report:?}");
    }

    /// Two devices with the same list, the second after the first rewrote
    /// it: the second finds it rewritten, and sends nothing. A task an
    /// earlier Sioul writes again in the earlier form, then changes once
    /// more: each time rewritten over the server's copy as the pull brings
    /// it, never "changed on both sides"; a change made there between the
    /// pull and the rewrite only refuses the rewrite (`412`), which the next
    /// pull brings again (the interop check of 49a9978, #1: a rewrite made
    /// here met such a change as changed on both sides, yours set aside).
    #[test]
    fn two_devices_and_a_task_changed_there_never_set_anything_aside() {
        home();
        let (dav, home) = Dav::start(&["tasks"]);
        dav.holds("tasks", &["VTODO"]);
        for n in 0..3 {
            dav.put("tasks", &format!("t{n}.ics"), &old_task(&format!("t-{n}"), &format!("Task {n}")));
        }
        let client = client();
        let report = sync_one(&client, "desk", &home, "tasks").unwrap();
        assert_eq!((report.rewritten, report.conflicts.len()), (3, 0), "{report:?}");
        let report = sync_one(&client, "phone", &home, "tasks").unwrap();
        assert_eq!((report.sent, report.rewritten, report.conflicts.len()), (0, 0, 0), "the same lines: {report:?}");
        assert_eq!(std::fs::read_to_string(folder("phone", "tasks").join("t1.ics")).unwrap(), dav.items("tasks")["t1.ics"]);
        assert_eq!(state_of("phone", "tasks").interop, sioul_core::interop::FORMAT);
        // An earlier Sioul elsewhere writes t2 in the earlier form, then changes it.
        dav.put("tasks", "t2.ics", &old_task("t-2", "Task 2"));
        let report = sync_one(&client, "desk", &home, "tasks").unwrap();
        assert_eq!((report.rewritten, report.conflicts.len()), (1, 0), "{report:?}");
        dav.put("tasks", "t2.ics", &old_task("t-2", "Task 2, changed"));
        // Changed there once more between the pull and the rewrite: the rewrite refused, nothing set aside.
        let there = dav.clone();
        let mut once = true;
        dav.fault(move |r: &stand_in::Request| {
            (r.method == "PUT" && std::mem::take(&mut once)).then(|| {
                there.put("tasks", "t2.ics", &old_task("t-2", "Task 2, changed again"));
                Fault::Status(412)
            })
        });
        let report = sync_one(&client, "desk", &home, "tasks").unwrap();
        assert_eq!((report.rewritten, report.conflicts.len()), (0, 0), "{report:?}");
        assert!(std::fs::read_to_string(folder("desk", "tasks").join("t2.ics")).unwrap().contains("Task 2, changed"), "theirs kept here");
        let report = sync_one(&client, "desk", &home, "tasks").unwrap();
        assert_eq!((report.rewritten, report.conflicts.len()), (1, 0), "brought again, rewritten: {report:?}");
        let there = &dav.items("tasks")["t2.ics"];
        assert!(!crashes_the_phone(there) && there.contains("Task 2, changed again"), "{there}");
    }

    /// A passing error at the rewrite (503: the server busy) refuses
    /// nothing: the item stays to try again and the form is not said done;
    /// at the next sync it is rewritten, and the form said done only then
    /// (the A6 check, L1: a passing error counted as a refusal for good).
    #[test]
    fn a_passing_error_at_the_rewrite_is_tried_again_and_holds_the_form_back() {
        home();
        let (dav, home) = Dav::start(&["tasks"]);
        dav.holds("tasks", &["VTODO"]);
        dav.put("tasks", "t0.ics", &old_task("t-0", "Task 0"));
        let client = client();
        let mut once = true;
        dav.fault(move |r: &stand_in::Request| (r.method == "PUT" && std::mem::take(&mut once)).then_some(Fault::Status(503)));
        let report = sync_one(&client, "passing", &home, "tasks").unwrap();
        // A 503 asks to wait (`hostclock`): said as a wait, never as a refusal.
        assert_eq!((report.rewritten, report.passing), (0, 1), "{report:?}");
        assert!(report.problems.iter().all(|e| matches!(e, SyncError::Wait { .. })), "{report:?}");
        assert!(crashes_the_phone(&dav.items("tasks")["t0.ics"]), "not rewritten yet");
        assert!(state_of("passing", "tasks").interop < sioul_core::interop::FORMAT, "the form not said done");
        let report = sync_one(&client, "passing", &home, "tasks").unwrap();
        assert_eq!(report.rewritten, 1, "{report:?}");
        assert!(!crashes_the_phone(&dav.items("tasks")["t0.ics"]), "rewritten at the next sync");
        assert_eq!(state_of("passing", "tasks").interop, sioul_core::interop::FORMAT, "said done once rewritten");
    }

    /// A change made here while its rewrite is sent (a task ticked during
    /// the PUT) is never written over: kept as it is, it goes at the next
    /// push, in its own form, over the server's new copy, nothing set aside.
    #[test]
    fn a_change_made_here_while_its_rewrite_is_sent_stays_and_goes_next() {
        home();
        let (dav, home) = Dav::start(&["tasks"]);
        dav.holds("tasks", &["VTODO"]);
        dav.put("tasks", "t0.ics", &old_task("t-0", "Task 0"));
        let client = client();
        let here = folder("during", "tasks").join("t0.ics");
        let ticked = old_task("t-0", "Task 0, ticked here");
        let (path, text) = (here.clone(), ticked.clone());
        let mut once = true;
        dav.fault(move |r: &stand_in::Request| {
            if r.method == "PUT" && std::mem::take(&mut once) {
                std::fs::write(&path, &text).unwrap();
            }
            None
        });
        let report = sync_one(&client, "during", &home, "tasks").unwrap();
        assert_eq!((report.rewritten, report.conflicts.len()), (0, 0), "{report:?}");
        assert_eq!(std::fs::read_to_string(&here).unwrap(), ticked, "the change here kept");
        assert!(!crashes_the_phone(&dav.items("tasks")["t0.ics"]), "the server's copy rewritten");
        let report = sync_one(&client, "during", &home, "tasks").unwrap();
        assert_eq!((report.sent, report.conflicts.len()), (1, 0), "{report:?}");
        let there = &dav.items("tasks")["t0.ics"];
        assert!(!crashes_the_phone(there) && there.contains("Task 0, ticked here"), "{there}");
        assert_eq!(&std::fs::read_to_string(&here).unwrap(), there, "kept so here");
    }

    /// The push's own form (`own_form_of`) writes the file only while it
    /// holds what the push read: a tick saved in between stays as it is, and
    /// what goes is the earlier text in Sioul's form (the A5 check, L14).
    #[test]
    fn the_push_never_writes_its_own_form_over_a_change_made_meanwhile() {
        home();
        let dir = folder("own-form", "tasks");
        std::fs::create_dir_all(&dir).unwrap();
        let (path, read, ticked) = (dir.join("t.ics"), old_task("t-1", "Task 1"), old_task("t-1", "Task 1, ticked meanwhile"));
        std::fs::write(&path, &ticked).unwrap();
        let sent = own_form_of(Kind::Calendars, &path, read.clone());
        assert!(!crashes_the_phone(&sent) && sent.contains("SUMMARY:Task 1\r\n"), "{sent}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), ticked, "the change made meanwhile stays");
        // Unchanged since it was read: written in its own form, as sent.
        std::fs::write(&path, &read).unwrap();
        let sent = own_form_of(Kind::Calendars, &path, read);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), sent);
    }

    /// A server on a sabre/vobject that knows no value type UID (Murena's)
    /// refuses with a 500 any item holding `VALUE=UID`: a task and its time
    /// block tied by UID, as Sioul wrote them until 30 December 2026 and still
    /// waiting here, a new one and a change alike, are sent in the form it
    /// takes, kept so here, and name the same things.
    #[test]
    fn a_tie_by_uid_reaches_a_server_that_refuses_the_value_type() {
        home();
        let (dav, home) = Dav::start(&["ties"]);
        dav.fault(|r: &stand_in::Request| (r.method == "PUT" && sioul_core::lines::unfold(&r.body).iter().any(|l| l.contains("VALUE=UID"))).then_some(Fault::Status(500)));
        let item = |kind: &str, uid: &str, tie: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//Sioul//EN\r\nBEGIN:{kind}\r\nUID:{uid}\r\nDTSTAMP:20261224T081912Z\r\nDTSTART:20261224T090000Z\r\nSUMMARY:Errands\r\n{tie}END:{kind}\r\nEND:VCALENDAR\r\n");
        let tie = |uid: &str| format!("X-SIOUL-LINK;LINKREL=related;VALUE=UID:{uid}\r\n");
        dav.put("ties", "known.ics", &item("VTODO", "known", ""));
        let client = client();
        sync_one(&client, "ties", &home, "ties").unwrap();
        let dir = folder("ties", "ties");
        std::fs::write(dir.join("task.ics"), item("VTODO", "task", &tie("block"))).unwrap();
        std::fs::write(dir.join("block.ics"), item("VEVENT", "block", &tie("task"))).unwrap();
        std::fs::write(dir.join("known.ics"), item("VTODO", "known", &tie("block"))).unwrap();
        let report = sync_one(&client, "ties", &home, "ties").unwrap();
        assert_eq!((report.sent, report.problems.len()), (3, 0), "{report:?}");
        for (name, named) in [("task.ics", "uid:block"), ("block.ics", "uid:task"), ("known.ics", "uid:block")] {
            let there = &dav.items("ties")[name];
            let link = sioul_core::lines::unfold(there).into_iter().find(|l| sioul_core::lines::name(l) == "LINK").unwrap();
            assert_eq!(link, format!("X-SIOUL-LINK;LINKREL=related;VALUE=URI:{named}"), "{name}");
            assert_eq!(sioul_core::tasks::link_of(&link).uri, named, "{name}");
            assert_eq!(&std::fs::read_to_string(dir.join(name)).unwrap(), there, "kept so here: {name}");
        }
    }

    /// Once the list's form is said done: a task in the earlier form moved in
    /// from a list this device keeps alone, and a version put back from
    /// before 27 October 2026 over a task known there, each reach the server
    /// in their own form, and are kept so here (the interop check of 49a9978,
    /// #1: they reached it in the earlier form, and the phone's list stuck).
    #[test]
    fn an_item_moved_in_or_put_back_reaches_the_server_in_its_own_form() {
        home();
        let (dav, home) = Dav::start(&["tasks"]);
        dav.holds("tasks", &["VTODO"]);
        dav.put("tasks", "known.ics", &old_task("known", "Known"));
        let client = client();
        sync_one(&client, "moved-in", &home, "tasks").unwrap();
        assert_eq!(state_of("moved-in", "tasks").interop, sioul_core::interop::FORMAT);
        let own = vdir::create(Kind::Calendars, "moved-in-here", "Errands", None, &["VTODO"]).unwrap();
        std::fs::write(own.dir.join("errand.ics"), old_task("errand", "An errand")).unwrap();
        vdir::move_item(&own.dir.join("errand.ics"), &folder("moved-in", "tasks").join("errand.ics")).unwrap();
        std::fs::write(folder("moved-in", "tasks").join("known.ics"), old_task("known", "Known, put back")).unwrap();
        let report = sync_one(&client, "moved-in", &home, "tasks").unwrap();
        assert_eq!((report.sent, report.conflicts.len()), (2, 0), "{report:?}");
        for name in ["errand.ics", "known.ics"] {
            let there = &dav.items("tasks")[name];
            assert!(!crashes_the_phone(there) && there.contains("X-SIOUL-REFID:paperwork"), "{name}: {there}");
            assert_eq!(&std::fs::read_to_string(folder("moved-in", "tasks").join(name)).unwrap(), there, "kept so here");
        }
        let _ = std::fs::remove_dir_all(own.dir);
    }

    /// A calendar whose server refuses one item at every push (a task where
    /// events only go, another program's file): its pull goes on, its three
    /// events in the earlier form are rewritten over their copies all the
    /// same and its form said done; one an earlier Sioul writes there later
    /// is rewritten as the pull brings it, the refusal still said (the A5
    /// check, L12: the refusal kept the rewrite from ever running).
    #[test]
    fn an_item_refused_at_every_push_never_holds_back_the_others_rewrite() {
        home();
        let (dav, home) = Dav::start(&["work"]);
        dav.holds("work", &["VEVENT"]);
        let old_event = |uid: &str, summary: &str| event(uid, summary).replace("END:VEVENT", "LINK;LINKREL=describedby;VALUE=URI:sioul:note/admin/form.md\r\nREFID:paperwork\r\nEND:VEVENT");
        for n in 0..3 {
            dav.put("work", &format!("e{n}.ics"), &old_event(&format!("e-{n}"), &format!("Event {n}")));
        }
        let here = folder("held-back", "work");
        std::fs::create_dir_all(&here).unwrap();
        std::fs::write(here.join("task.ics"), "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:t-bank\r\nDTSTAMP:20261026T001800Z\r\nSUMMARY:Call the bank\r\nEND:VTODO\r\nEND:VCALENDAR\r\n").unwrap();
        let client = client();
        let refused = |said: SyncError| matches!(&said, SyncError::Said(code, title) if *code == crate::said::REFUSED_EVENTS_ONLY && title == "Call the bank");
        assert!(refused(sync_one(&client, "held-back", &home, "work").unwrap_err()));
        for n in 0..3 {
            let there = &dav.items("work")[&format!("e{n}.ics")];
            assert!(!crashes_the_phone(there) && there.contains("X-SIOUL-REFID:paperwork"), "rewritten all the same: {there}");
        }
        assert_eq!(state_of("held-back", "work").interop, sioul_core::interop::FORMAT, "its form said done");
        // An earlier Sioul elsewhere writes one more in the earlier form: rewritten as it comes, still refused beside it.
        dav.put("work", "e3.ics", &old_event("e-3", "Event 3"));
        assert!(refused(sync_one(&client, "held-back", &home, "work").unwrap_err()));
        assert!(!crashes_the_phone(&dav.items("work")["e3.ics"]), "brought and rewritten");
    }

    /// What its server refuses is said plainly, its title and why: a task in
    /// a calendar of events only; and the refusal never stops the pull: what
    /// changed there comes all the same. A task whose start and due are of
    /// two kinds (written by another application) is mended as it is sent
    /// (`own_form_of`), never refused; said plainly if a server refused it.
    #[test]
    fn a_refused_item_is_said_and_the_pull_goes_on() {
        home();
        let (dav, home) = Dav::start(&["work", "tasks"]);
        dav.holds("work", &["VEVENT"]);
        dav.holds("tasks", &["VTODO"]);
        let client = client();
        sync_one(&client, "refused", &home, "work").unwrap();
        sync_one(&client, "refused", &home, "tasks").unwrap();
        let task = |uid: &str, summary: &str, dates: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:{uid}\r\nDTSTAMP:20261026T001800Z\r\nSUMMARY:{summary}\r\n{dates}END:VTODO\r\nEND:VCALENDAR\r\n");
        // Another program's files, beside Sioul's writers (which refuse them).
        std::fs::write(folder("refused", "work").join("task.ics"), task("t-bank", "Call the bank", "")).unwrap();
        let mixed = task("t-mixed", "Send the form", "DTSTART;VALUE=DATE:20261028\r\nDUE:20261030T150000Z\r\n");
        std::fs::write(folder("refused", "tasks").join("mixed.ics"), &mixed).unwrap();
        dav.put("work", "new.ics", &event("new", "Dentist"));
        let refused = sync_one(&client, "refused", &home, "work").unwrap_err();
        assert!(matches!(&refused, SyncError::Said(code, title) if *code == crate::said::REFUSED_EVENTS_ONLY && title == "Call the bank"), "{refused:?}");
        assert!(folder("refused", "work").join("new.ics").exists(), "the pull went on");
        sync_one(&client, "refused", &home, "tasks").unwrap();
        let sent = &dav.items("tasks")["mixed.ics"];
        assert!(!sent.contains("DTSTART") && sent.contains("X-SIOUL-START;VALUE=DATE:20261028"), "mended as sent: {sent}");
        let said = refusal(&listed(&client, &home, "tasks"), &mixed, "PUT mixed.ics", 403, "");
        assert!(matches!(&said, SyncError::Said(code, title) if *code == crate::said::REFUSED_DATES && title == "Send the form"), "{said:?}");
        let fr = said.sentence(&sioul_core::i18n::Translator::new("fr"), "Murena");
        assert!(fr.contains("«\u{202f}Send the form\u{202f}»") && !fr.contains("sync-said"), "{fr}");
    }

    /// Shared ties A3: a calendar's `oc:invite` gives everyone it is shared with,
    /// readers included; its writers stay those who may write.
    #[test]
    fn a_calendar_s_sharees_include_its_readers() {
        let xml = r#"<?xml version="1.0"?>
<d:multistatus xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns">
 <d:response><d:href>/dav/calendars/jane/family/</d:href>
  <d:propstat><d:prop><oc:invite>
   <oc:user><d:href>principal:principals/users/sam</d:href><oc:access><oc:read/></oc:access></oc:user>
   <oc:user><d:href>principal:principals/groups/kids/</d:href><oc:access><oc:read-write/></oc:access></oc:user>
  </oc:invite></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>
</d:multistatus>"#;
        let (responses, _) = multistatus(xml).unwrap();
        let invite = responses[0].prop(OWNCLOUD, "invite").unwrap();
        assert_eq!(invite.sharees, ["sam", "group:kids"]);
        assert_eq!(invite.writers, ["group:kids"]);
    }

    #[test]
    fn reads_a_multistatus() {
        let xml = r#"<?xml version="1.0"?>
<d:multistatus xmlns:d="DAV:" xmlns:cal="urn:ietf:params:xml:ns:caldav" xmlns:x="http://apple.com/ns/ical/">
 <d:response><d:href>/dav/calendars/jane/personal/</d:href>
  <d:propstat><d:prop><d:resourcetype><d:collection/><cal:calendar/></d:resourcetype><d:displayname>Personal</d:displayname>
   <x:calendar-color>#4C6B5CFF</x:calendar-color><cal:supported-calendar-component-set><cal:comp name="VEVENT"/></cal:supported-calendar-component-set>
   <d:current-user-privilege-set><d:privilege><d:read/></d:privilege></d:current-user-privilege-set>
   <cal:schedule-calendar-transp><cal:transparent/></cal:schedule-calendar-transp></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>
  <d:propstat><d:prop><d:getctag/></d:prop><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat></d:response>
 <d:response><d:href>/dav/calendars/jane/personal/gone.ics</d:href><d:status>HTTP/1.1 404 Not Found</d:status></d:response>
 <d:sync-token>http://example.org/sync/42</d:sync-token>
</d:multistatus>"#;
        let (responses, token) = multistatus(xml).unwrap();
        assert_eq!(token.as_deref(), Some("http://example.org/sync/42"));
        assert!(responses[0].is(CALDAV, "calendar"));
        assert_eq!(responses[0].text(DAV, "displayname").as_deref(), Some("Personal"));
        assert_eq!(responses[0].prop(CALDAV, "supported-calendar-component-set").unwrap().comps, vec!["VEVENT"]);
        // A calendar that takes none of your time as a whole (RFC 6638 §9.1), as `collections` reads it.
        assert!(responses[0].prop(CALDAV, "schedule-calendar-transp").is_some_and(|p| p.children.iter().any(|(n, k)| n == CALDAV && k == "transparent")));
        assert_eq!(calendar_mark(&responses[0]), Some(true), "its server keeps the mark: transparent");
        // Opaque is a mark kept too; a 404 for it (a server without scheduling) is none.
        let opaque = xml.replace("<cal:transparent/>", "<cal:opaque/>");
        assert_eq!(calendar_mark(&multistatus(&opaque).unwrap().0[0]), Some(false));
        let none = xml.replace("<cal:schedule-calendar-transp><cal:transparent/></cal:schedule-calendar-transp>", "").replace("<d:getctag/>", "<d:getctag/><cal:schedule-calendar-transp/>");
        assert_eq!(calendar_mark(&multistatus(&none).unwrap().0[0]), None);
        assert!(responses[0].prop(CALSERVER, "getctag").is_none());
        assert_eq!(responses[1].status, Some(404));
    }

    #[test]
    fn addresses_and_names() {
        assert_eq!(absolute("https://h.example/remote.php/dav/", "/remote.php/dav/principals/jane/"), "https://h.example/remote.php/dav/principals/jane/");
        assert_eq!(absolute("https://h.example/a/b/", "c.ics"), "https://h.example/a/b/c.ics");
        assert_eq!(path_key("https://h.example/a%20b/c.ics"), "/a b/c.ics");
        assert_eq!(path_key("/a/b/"), "/a/b");
        let taken: BTreeSet<String> = ["abc.ics".to_string()].into_iter().collect();
        assert_eq!(file_name("/cal/abc.ics", "ics", &taken), "abc-2.ics");
        assert_eq!(file_name("/cal/a%20b:c.ics", "ics", &BTreeSet::new()), "a_b_c.ics");
        assert_eq!(file_name("/cal/..hidden.ics", "ics", &BTreeSet::new()), "hidden.ics", "never a hidden file");
        assert_eq!(file_name("/book/CON.vcf", "vcf", &BTreeSet::new()), "_CON.vcf", "nor a name Windows keeps");
        assert_eq!(file_name("/book/com1.x.vcf", "vcf", &BTreeSet::new()), "_com1.x.vcf");
        assert_eq!(url_segment("sioul-1.vcf"), "sioul-1.vcf");
        assert!(allowed("http://example.org/").is_err());
        // Redirects carry the password: followed within the domain asked only.
        assert_eq!(domain("https://caldav.example.org:8443/dav/"), domain("https://example.org/.well-known/caldav"));
        assert_ne!(domain("https://parking.example.net/x"), domain("https://example.org/.well-known/caldav"));
        assert_eq!(xml_escape(r#"a<"b"&"#), "a&lt;&quot;b&quot;&amp;");
    }
}

/// Starred people on a server that keeps a favourite per card
/// (`keep_stars`), against a stand-in of Nextcloud's contacts (its property
/// `{http://nextcloud.com/ns}favorite` as cdav-library writes it) and one of
/// a server that keeps none. Untested against a real Nextcloud.
#[cfg(test)]
mod stars_tests {
    use super::stand_in::{Fault, Reply, Request, Server, home, serve};
    use super::*;
    use sioul_core::everywhere::{People, Person};
    use std::sync::Arc;

    /// These tests clear and fill the one list of people of the tests' home: one at a
    /// time, or one reads what another just cleared.
    static LIST: Mutex<()> = Mutex::new(());

    /// An address book of two cards, each with its favourite, kept per card
    /// when `keeps`; every PROPPATCH counted.
    struct Book {
        keeps: bool,
        favourites: Mutex<BTreeMap<String, bool>>,
        patches: Mutex<usize>,
        /// Its PROPFIND names its cards; false: the collection alone (a proxy that drops the depth).
        names: std::sync::atomic::AtomicBool,
        /// Every PROPFIND counted.
        propfinds: std::sync::atomic::AtomicUsize,
    }

    const BOOK: &str = "/remote.php/dav/addressbooks/users/alex/contacts/";

    impl Server for Book {
        fn misbehaves(&self, _: &Request) -> Option<Fault> {
            None
        }

        fn answer(&self, request: &Request) -> Reply {
            match request.method.as_str() {
                "PROPFIND" => {
                    self.propfinds.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let named: &[&str] = if self.names.load(std::sync::atomic::Ordering::Relaxed) { &["claire.vcf", "fred.vcf"] } else { &[] };
                    let cards: String = named
                        .iter()
                        .map(|card| {
                            let href = format!("{BOOK}{card}");
                            let favourite = self.keeps && self.favourites.lock().unwrap().get(&href).copied().unwrap_or(false);
                            let (found, missing) = if favourite { ("<nc:favorite>1</nc:favorite>", "") } else { ("", "<nc:favorite/>") };
                            let missing = if missing.is_empty() { String::new() } else { format!("<d:propstat><d:prop>{missing}</d:prop><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat>") };
                            format!(r#"<d:response><d:href>{href}</d:href><d:propstat><d:prop><d:getetag>"1"</d:getetag>{found}</d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>{missing}</d:response>"#)
                        })
                        .collect();
                    Reply::new(207, format!(r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:" xmlns:nc="http://nextcloud.com/ns"><d:response><d:href>{BOOK}</d:href><d:propstat><d:prop><d:getetag/></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>{cards}</d:multistatus>"#))
                }
                "PROPPATCH" => {
                    *self.patches.lock().unwrap() += 1;
                    let doc = roxmltree::Document::parse(&request.body).unwrap();
                    let only = doc.descendants().filter(|n| n.is_element() && n.parent().is_some_and(|p| p.has_tag_name((DAV, "prop")))).all(|n| n.has_tag_name((NEXTCLOUD, "favorite")));
                    assert!(only, "the favourite alone: {}", request.body);
                    let on = doc.descendants().find(|n| n.has_tag_name((NEXTCLOUD, "favorite"))).and_then(|n| n.text()) == Some("1");
                    let status = if self.keeps {
                        self.favourites.lock().unwrap().insert(request.path.clone(), on);
                        "200 OK"
                    } else {
                        "403 Forbidden"
                    };
                    Reply::new(207, format!(r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:" xmlns:nc="http://nextcloud.com/ns"><d:response><d:href>{}</d:href><d:propstat><d:prop><nc:favorite/></d:prop><d:status>HTTP/1.1 {status}</d:status></d:propstat></d:response></d:multistatus>"#, request.path))
                }
                _ => Reply::new(405, ""),
            }
        }
    }

    /// The book's cards on disk, as a sync left them, for `account`.
    fn synced(account: &str, base: &str) -> Listed {
        let id = "contacts";
        let dir = vdir::prepare(Kind::Contacts, account, id, "Contacts", None).unwrap();
        let mut state = State { url: format!("{base}{BOOK}"), ..State::default() };
        for (file, name, phone) in [("claire.vcf", "Claire", "01 99 00 00 06"), ("fred.vcf", "Fred", "01 99 00 00 02")] {
            std::fs::write(dir.join(file), format!("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:{name}\r\nFN:{name}\r\nTEL:{phone}\r\nEND:VCARD\r\n")).unwrap();
            state.items.push(ItemState { href: format!("{BOOK}{file}"), file: file.to_string(), etag: "\"1\"".into(), hash: String::new(), size: 0, mtime: 0, ..ItemState::default() });
        }
        state.save(&vdir::state_path(account, Kind::Contacts, id)).unwrap();
        Listed { kind: Kind::Contacts, url: format!("{base}{BOOK}"), id: id.into(), name: "Contacts".into(), color: None, read_only: false, ctag: None, sync_token: None, components: Vec::new(), transparent: false, transp_known: false, owned: Some(true), writers: Vec::new(), writers_known: true, shared_with: Vec::new(), published: false, owner_name: String::new(), busy_only: false }
    }

    /// A favourite added; someone on the list marked; unmarked there, off
    /// the list; taken off in Sioul, unmarked there; the property alone,
    /// never the card. A book with no favourite yet, and a server that keeps
    /// none: nothing written, known by reading only, said on the page.
    #[test]
    fn nextcloud_s_favourites_kept_in_step() {
        let _one = LIST.lock().unwrap_or_else(|held| held.into_inner());
        let _ = home();
        let list = People::default_path();
        sioul_core::everywhere::change_people(&list, |people| {
            people.people.clear();
            people.add(Person { name: "Fred".into(), phones: vec!["01 99 00 00 02".into()], ..Person::default() }, None);
        })
        .unwrap();
        let client = Client::new("alex", "secret");
        // A Nextcloud with no favourite yet: it cannot be told from a server that keeps none; nothing written.
        let quiet = Arc::new(Book { keeps: true, favourites: Mutex::new(BTreeMap::new()), patches: Mutex::new(0), names: std::sync::atomic::AtomicBool::new(true), propfinds: std::sync::atomic::AtomicUsize::new(0) });
        let listed = synced("stars-unmarked", &serve(quiet.clone()));
        assert!(!keep_stars(&client, "stars-unmarked", &listed, 1_800_000_000).unwrap());
        assert_eq!(*quiet.patches.lock().unwrap(), 0, "never written to learn");
        assert_eq!(sioul_core::stars::Memory::load(&sioul_core::stars::folder().join("stars-unmarked").join("contacts.json")).kept, None);
        let server = Arc::new(Book { keeps: true, favourites: Mutex::new([(format!("{BOOK}claire.vcf"), true)].into_iter().collect()), patches: Mutex::new(0), names: std::sync::atomic::AtomicBool::new(true), propfinds: std::sync::atomic::AtomicUsize::new(0) });
        let base = serve(server.clone());
        let listed = synced("stars-nextcloud", &base);
        let client = Client::new("alex", "secret");
        let mut now = 1_800_000_000;
        assert!(keep_stars(&client, "stars-nextcloud", &listed, now).unwrap());
        let names = || People::load(&list).people.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(), ["Fred", "Claire"], "a favourite adds its person");
        assert_eq!(server.favourites.lock().unwrap().get(&format!("{BOOK}fred.vcf")), Some(&true), "someone on the list marked");
        assert!(People::load(&list).people.iter().all(|p| p.starred.get("book:stars-nextcloud/contacts").map(String::as_str) == Some("starred")));
        // Within the quarter of an hour, nothing changed: not asked again.
        let patches = *server.patches.lock().unwrap();
        assert!(!keep_stars(&client, "stars-nextcloud", &listed, now + 60).unwrap());
        // Claire unmarked in Nextcloud: that favourite was set by hand, so Claire stays (H3).
        server.favourites.lock().unwrap().insert(format!("{BOOK}claire.vcf"), false);
        now += STARS_EVERY;
        keep_stars(&client, "stars-nextcloud", &listed, now).unwrap();
        assert_eq!(names(), ["Fred", "Claire"], "a favourite of the person's own, unmarked, takes nobody off");
        assert_eq!(*server.patches.lock().unwrap(), patches, "nothing written for it");
        // Fred's, which Sioul wrote, unmarked in Nextcloud: off the list.
        server.favourites.lock().unwrap().insert(format!("{BOOK}fred.vcf"), false);
        now += STARS_EVERY;
        assert!(keep_stars(&client, "stars-nextcloud", &listed, now).unwrap());
        assert_eq!(names(), ["Claire"]);
        // Claire taken off in Sioul, then put back and marked by Sioul, then taken off again: unmarked there.
        sioul_core::everywhere::change_people(&list, |people| people.people.clear()).unwrap();
        sioul_core::everywhere::change_people(&list, |people| {
            people.add(Person { name: "Claire".into(), phones: vec!["01 99 00 00 06".into()], ..Person::default() }, None);
        })
        .unwrap();
        now += STARS_EVERY;
        keep_stars(&client, "stars-nextcloud", &listed, now).unwrap();
        assert_eq!(server.favourites.lock().unwrap().get(&format!("{BOOK}claire.vcf")), Some(&true), "marked by Sioul");
        sioul_core::everywhere::change_people(&list, |people| people.people.clear()).unwrap();
        now += STARS_EVERY;
        keep_stars(&client, "stars-nextcloud", &listed, now).unwrap();
        assert_eq!(server.favourites.lock().unwrap().get(&format!("{BOOK}claire.vcf")), Some(&false), "Sioul's own favourite, its person taken off in Sioul: unmarked");
        assert!(names().is_empty(), "and nobody added back");

        // A server that keeps none: read, never written to, nothing added nor marked.
        sioul_core::everywhere::change_people(&list, |people| {
            people.add(Person { name: "Fred".into(), phones: vec!["01 99 00 00 02".into()], ..Person::default() }, None);
        })
        .unwrap();
        let plain = Arc::new(Book { keeps: false, favourites: Mutex::new(BTreeMap::new()), patches: Mutex::new(0), names: std::sync::atomic::AtomicBool::new(true), propfinds: std::sync::atomic::AtomicUsize::new(0) });
        let listed = synced("stars-plain", &serve(plain.clone()));
        keep_stars(&client, "stars-plain", &listed, now).unwrap();
        let asked = plain.propfinds.load(std::sync::atomic::Ordering::Relaxed);
        keep_stars(&client, "stars-plain", &listed, now + 2 * STARS_EVERY).unwrap();
        assert_eq!(plain.propfinds.load(std::sync::atomic::Ordering::Relaxed), asked, "not known to keep favourites: asked once a day (L11)");
        keep_stars(&client, "stars-plain", &listed, now + STARS_UNKNOWN_EVERY).unwrap();
        assert_eq!(plain.propfinds.load(std::sync::atomic::Ordering::Relaxed), asked + 1);
        assert_eq!(*plain.patches.lock().unwrap(), 0, "nothing written there");
        let memory = sioul_core::stars::Memory::load(&sioul_core::stars::folder().join("stars-plain").join("contacts.json"));
        assert_eq!((memory.kept, memory.looked > 0), (None, true), "looked at, not known to keep favourites");
        assert!(People::load(&list).people.iter().all(|p| !p.starred.contains_key("book:stars-plain/contacts")), "never shown as a place to be starred in");
        // A book shared with you is left.
        let shared = Listed { owned: Some(false), ..synced("stars-shared", &base) };
        assert!(!keep_stars(&client, "stars-shared", &shared, now).unwrap());
    }

    /// An answer that names no card removes nobody and writes nothing
    /// (review of `phones`, H4; the reviewer's sketch): Claire marked, Fred
    /// marked by Sioul; then the server answers the collection alone.
    #[test]
    fn an_answer_that_names_no_card_changes_nothing() {
        let _one = LIST.lock().unwrap_or_else(|held| held.into_inner());
        let _ = home();
        let list = People::default_path();
        sioul_core::everywhere::change_people(&list, |people| {
            people.people.clear();
            people.add(Person { name: "Fred".into(), phones: vec!["01 99 00 00 02".into()], ..Person::default() }, None);
        })
        .unwrap();
        let server = Arc::new(Book { keeps: true, favourites: Mutex::new([(format!("{BOOK}claire.vcf"), true)].into_iter().collect()), patches: Mutex::new(0), names: std::sync::atomic::AtomicBool::new(true), propfinds: std::sync::atomic::AtomicUsize::new(0) });
        let listed = synced("stars-unnamed", &serve(server.clone()));
        let client = Client::new("alex", "secret");
        let now = 1_800_000_000;
        keep_stars(&client, "stars-unnamed", &listed, now).unwrap();
        let names = || People::load(&list).people.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(), ["Fred", "Claire"]);
        let patches = *server.patches.lock().unwrap();
        let memory_path = sioul_core::stars::folder().join("stars-unnamed").join("contacts.json");
        let written = sioul_core::stars::Memory::load(&memory_path).written;
        assert!(written.contains_key(&format!("{BOOK}fred.vcf")), "Fred marked by Sioul");
        server.names.store(false, std::sync::atomic::Ordering::Relaxed);
        assert!(!keep_stars(&client, "stars-unnamed", &listed, now + STARS_EVERY).unwrap());
        assert_eq!(names(), ["Fred", "Claire"], "nobody leaves the list");
        assert_eq!(*server.patches.lock().unwrap(), patches, "nothing written");
        assert_eq!(sioul_core::stars::Memory::load(&memory_path).written, written, "the memory kept");
    }

    /// The book, its PROPFIND failing on demand (a 503 with no listing).
    struct Failing {
        book: Arc<Book>,
        fails: std::sync::atomic::AtomicBool,
    }

    impl Server for Failing {
        fn misbehaves(&self, request: &Request) -> Option<Fault> {
            (request.method == "PROPFIND" && self.fails.load(std::sync::atomic::Ordering::Relaxed)).then_some(Fault::Status(503))
        }

        fn answer(&self, request: &Request) -> Reply {
            self.book.answer(request)
        }
    }

    /// A failed answer concludes nothing (review of `phones`, H4), through
    /// the PROPFIND that the address books' own rules share (`Client::propfind`,
    /// review of `contacts`, F1): an error, nobody taken off the list, nothing
    /// written there, the memory kept.
    #[test]
    fn a_failed_answer_changes_nothing() {
        let _one = LIST.lock().unwrap_or_else(|held| held.into_inner());
        let _ = home();
        let list = People::default_path();
        sioul_core::everywhere::change_people(&list, |people| {
            people.people.clear();
            people.add(Person { name: "Fred".into(), phones: vec!["01 99 00 00 02".into()], ..Person::default() }, None);
        })
        .unwrap();
        let book = Arc::new(Book { keeps: true, favourites: Mutex::new([(format!("{BOOK}claire.vcf"), true)].into_iter().collect()), patches: Mutex::new(0), names: std::sync::atomic::AtomicBool::new(true), propfinds: std::sync::atomic::AtomicUsize::new(0) });
        let server = Arc::new(Failing { book: book.clone(), fails: std::sync::atomic::AtomicBool::new(false) });
        let listed = synced("stars-failed", &serve(server.clone()));
        let client = Client::new("alex", "secret");
        let now = 1_800_000_000;
        keep_stars(&client, "stars-failed", &listed, now).unwrap();
        let names = || People::load(&list).people.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(), ["Fred", "Claire"]);
        let patches = *book.patches.lock().unwrap();
        let memory_path = sioul_core::stars::folder().join("stars-failed").join("contacts.json");
        let memory = std::fs::read(&memory_path).unwrap();
        server.fails.store(true, std::sync::atomic::Ordering::Relaxed);
        assert!(keep_stars(&client, "stars-failed", &listed, now + STARS_EVERY).is_err(), "a 503 is an error, not an empty book");
        assert_eq!(names(), ["Fred", "Claire"], "nobody leaves the list");
        assert_eq!(*book.patches.lock().unwrap(), patches, "nothing written");
        assert_eq!(std::fs::read(&memory_path).unwrap(), memory, "the memory kept");
    }
}

