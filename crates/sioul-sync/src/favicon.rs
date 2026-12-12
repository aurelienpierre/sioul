// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A site's own icon, for the list of sites (docs/sites.md, "The list") and
//! beside the people who write (`sioul_core::faces`): asked of the site
//! itself, never of an icon service that would learn which sites you keep.
//! Its page is read for the icons it names (`<link rel="icon">`, about 32 to
//! 64 pixels first), else `/favicon.ico`; the icon is kept in the cache
//! folder, by name, and asked again after a week. Only a picture the window
//! can show is kept: an icon file is cut down to its one picture nearest
//! 64 pixels (`ico`), and any other picture too large is passed by for the
//! next icon the site names.
//!
//! An answer counts as an icon only when it is one: a Content-Type saying
//! HTML, or bytes that are no picture, never do. Many sites answer
//! `/favicon.ico` with their home page or a sign-in page: that page is then
//! read for the icons it names, as the site's own page is. Redirects are
//! followed here, one at a time, so that the icons a page names are read
//! against the address it was finally served from.

#[allow(unused_imports)]
use crate::files::Probe as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Asked again after this long.
pub const FRESH: Duration = Duration::from_secs(7 * 24 * 3600);
/// Larger than this is no icon.
const LARGEST: u64 = 512 * 1024;
/// A page is read up to this much.
const PAGE: u64 = 2 * 1024 * 1024;
/// At most this many redirects for one address.
const REDIRECTS: usize = 8;
/// At most this many addresses asked for one icon, pages and icons together.
const ASKS: usize = 24;
/// Sioul says who it is. It once said it was Firefox, but its client (ureq)
/// writes its headers' names in lower case, as no browser does over HTTP/1.1:
/// a site's bot guard (Cloudflare's) refuses that mismatch with a 403, and
/// a question site's icon never came (12 December 2026). Tried by hand on
/// 298 home pages of senders' domains, this name was refused nowhere the
/// browser's was answered, and answered on eight that refused the browser's.
const AGENT: &str = concat!("Sioul/", env!("CARGO_PKG_VERSION"));

/// Where a site's icon is kept: `<dir>/<host>.<png|ico|svg|…>`, if it is.
pub fn cached(dir: &Path, host: &str) -> Option<PathBuf> {
    ["png", "ico", "svg", "gif", "jpg", "webp", "bmp"].iter().map(|ext| dir.join(format!("{}.{ext}", safe(host)))).find(|p| p.present_file())
}

/// Whether the icon kept for `host` is missing or older than a week.
pub fn stale(dir: &Path, host: &str) -> bool {
    cached(dir, host).and_then(|p| crate::files::metadata(p).ok()).and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_none_or(|age| age > FRESH)
}

fn safe(host: &str) -> String {
    host.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-').collect()
}

/// One answer of the web, its redirect not followed.
#[derive(Debug, Clone, Default)]
struct Raw {
    status: u16,
    /// Its `Location`, for a redirect.
    location: Option<String>,
    content_type: String,
    body: Vec<u8>,
}

/// Why an address gave no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Miss {
    /// Its host did not answer in time: it is not asked again in this search.
    Late,
    /// No such host, a refused connection, a body too long: what the client said.
    Failed(String),
}

/// What asks the web: the network, or a test's stand-in sites.
trait Web {
    /// The answer to a GET of `url`, its body up to `limit` bytes.
    fn get(&self, url: &str, accept: &str, limit: u64) -> Result<Raw, Miss>;
    /// Whether `host` may be asked over plain HTTP: a name of the public
    /// Internet, never a device of your network.
    fn public(&self, host: &str) -> bool;
}

/// A host that does not answer is given this long to connect, its whole
/// answer `WHOLE`: a site that answers at all answers well within them.
const CONNECT: Duration = Duration::from_secs(4);
const WHOLE: Duration = Duration::from_secs(10);

/// The network. Redirects are followed by `follow`, so that each step is
/// checked: HTTPS always; plain HTTP only where `follow` allows it.
struct Net {
    https: ureq::Agent,
    plain: ureq::Agent,
}

impl Net {
    fn new() -> Net {
        let agent = |https_only: bool| -> ureq::Agent {
            ureq::Agent::config_builder()
                .timeout_global(Some(WHOLE))
                .timeout_connect(Some(CONNECT))
                .http_status_as_error(false)
                .max_redirects(0)
                .https_only(https_only)
                .build()
                .into()
        };
        Net { https: agent(true), plain: agent(false) }
    }
}

/// A timeout is `Miss::Late`; anything else `Miss::Failed`.
fn miss(error: &ureq::Error) -> Miss {
    match error {
        ureq::Error::Timeout(_) | ureq::Error::BodyStalled => Miss::Late,
        ureq::Error::Io(e) if e.kind() == std::io::ErrorKind::TimedOut => Miss::Late,
        other => Miss::Failed(other.to_string()),
    }
}

impl Web for Net {
    fn get(&self, url: &str, accept: &str, limit: u64) -> Result<Raw, Miss> {
        let agent = if url.starts_with("https://") { &self.https } else { &self.plain };
        let mut answer = agent.get(url).header("User-Agent", AGENT).header("Accept", accept).header("Accept-Language", "en;q=0.8, *;q=0.5").call().map_err(|e| miss(&e))?;
        let header = |name: &str| answer.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
        let (location, content_type) = (header("location"), header("content-type").unwrap_or_default());
        let status = answer.status().as_u16();
        let body = if (200..300).contains(&status) { answer.body_mut().with_config().limit(limit).read_to_vec().map_err(|e| miss(&e))? } else { Vec::new() };
        Ok(Raw { status, location, content_type, body })
    }

    /// Not an address of a device (`192.168.1.1`, `[::1]`), nor a name of
    /// your network (`router.lan`, `nas.local`), nor a name that leads to one.
    fn public(&self, host: &str) -> bool {
        use std::net::{IpAddr, ToSocketAddrs};
        if !public_name(host) {
            return false;
        }
        let Ok(addresses) = (host, 80).to_socket_addrs() else { return false };
        let addresses: Vec<IpAddr> = addresses.map(|a| a.ip()).collect();
        !addresses.is_empty()
            && addresses.iter().all(|ip| match ip {
                IpAddr::V4(v4) => !(v4.is_private() || v4.is_loopback() || v4.is_link_local() || v4.is_unspecified() || v4.is_broadcast() || v4.octets()[0] == 100 && (64..128).contains(&v4.octets()[1])),
                IpAddr::V6(v6) => !(v6.is_loopback() || v6.is_unspecified() || (v6.segments()[0] & 0xfe00) == 0xfc00 || (v6.segments()[0] & 0xffc0) == 0xfe80),
            })
    }
}

/// A host's name that may stand for a public site: with a dot, not an
/// address, not a name kept for a local network.
pub(crate) fn public_name(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    host.contains('.')
        && host.parse::<std::net::IpAddr>().is_err()
        && !host.starts_with('[')
        && ![".local", ".lan", ".home", ".internal", ".localdomain", ".localhost", ".home.arpa", ".intranet", ".corp"].iter().any(|end| host.ends_with(end))
}

fn host_of(url: &str) -> String {
    url.split("://").nth(1).unwrap_or("").split(['/', '?', '#']).next().unwrap_or("").rsplit('@').next().unwrap_or("").split(':').next().unwrap_or("").to_ascii_lowercase()
}

/// What one icon's search has met so far.
#[derive(Debug, Default)]
struct Search {
    /// The icons' addresses asked, at most `ASKS`.
    asked: Vec<String>,
    /// Hosts that did not answer in time: never asked again in this search,
    /// over HTTPS or plain HTTP (a host that does not answer costs its
    /// connection's time once, not once per address).
    late: Vec<String>,
    /// Some address answered over HTTPS, whatever it said: plain HTTP is
    /// then not asked.
    https_answered: bool,
    /// The hosts the pages asked were finally served from, after their redirects.
    reached: Vec<String>,
}

/// `url` asked, its redirects followed one at a time: the final address and
/// its answer. HTTPS always; plain HTTP only when `plain` allows it and the
/// host is public (`Web::public`), at the first step as at any redirect.
fn follow(web: &dyn Web, search: &mut Search, url: &str, accept: &str, limit: u64, plain: bool) -> Option<(String, Raw)> {
    let mut url = url.to_string();
    for _ in 0..=REDIRECTS {
        let host = host_of(&url);
        let allowed = url.starts_with("https://") || (plain && url.starts_with("http://") && web.public(&host));
        if !allowed || search.late.contains(&host) {
            return None;
        }
        let raw = match web.get(&url, accept, limit) {
            Ok(raw) => raw,
            Err(Miss::Late) => {
                search.late.push(host);
                return None;
            }
            Err(Miss::Failed(_)) => return None,
        };
        search.https_answered |= url.starts_with("https://");
        if matches!(raw.status, 301 | 302 | 303 | 307 | 308)
            && let Some(to) = raw.location.as_deref()
        {
            url = join(&url, to);
            continue;
        }
        return Some((url, raw));
    }
    None
}

/// What an address gave, read as a page's HTML, an icon or nothing.
enum Found {
    Icon(Vec<u8>, &'static str),
    /// A page, by its final address and its HTML (empty when it refused).
    Page(String, String),
}

fn is_html(raw: &Raw) -> bool {
    let head = String::from_utf8_lossy(&raw.body[..raw.body.len().min(512)]).trim_start().to_ascii_lowercase();
    raw.content_type.to_ascii_lowercase().contains("html") || head.starts_with("<!doctype html") || head.starts_with("<html") || head.starts_with("<head")
}

/// `url`'s answer: an icon when its bytes are one and it does not say it is
/// HTML; a page when it is HTML; nothing else.
fn ask(web: &dyn Web, search: &mut Search, url: &str, accept: &str, limit: u64, plain: bool) -> Option<Found> {
    let (at, raw) = follow(web, search, url, accept, limit, plain)?;
    if !(200..300).contains(&raw.status) {
        // A page that refuses (a site's guard against programs, a 403) still
        // says where its redirects led: its `/favicon.ico` is asked there
        // (paypal.fr leads to www.paypal.com, whose page refuses and whose icon does not).
        return Some(Found::Page(at, String::new()));
    }
    if is_html(&raw) {
        return Some(Found::Page(at, String::from_utf8_lossy(&raw.body).into_owned()));
    }
    kind_of(&raw.body).map(|kind| Found::Icon(raw.body, kind))
}
/// One attribute of a tag's text: `rel="icon"`, `href='/i.png'`, `sizes=32x32`.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(at) = lower[from..].find(name).map(|i| i + from) {
        from = at + name.len();
        // A whole attribute name: after a space, before "=".
        let before_ok = at > 0 && lower.as_bytes()[at - 1].is_ascii_whitespace();
        let rest = lower[from..].trim_start();
        if !before_ok || !rest.starts_with('=') {
            continue;
        }
        let start = tag.len() - rest.len() + 1;
        let value = tag[start..].trim_start();
        let value = match value.chars().next()? {
            q @ ('"' | '\'') => value[1..].split(q).next()?.to_string(),
            _ => value.split(|c: char| c.is_whitespace() || c == '>').next()?.to_string(),
        };
        return Some(value);
    }
    None
}

/// How well a declared size suits a picture beside a row: 32 to 64 pixels
/// first (64 before 32, for screens of high density), then larger up to 256
/// (the smaller first), an icon of no declared size, then smaller than 32,
/// larger than 256 last. Lower is better.
fn size_rank(size: Option<i64>) -> (u8, i64) {
    match size {
        Some(s @ 32..=64) => (0, -s),
        Some(s @ 65..=256) => (1, s),
        None => (2, 0),
        Some(s) if s < 32 => (3, -s),
        Some(s) => (4, s),
    }
}

/// The icons a page names, best first (`size_rank`, PNG before ICO at the
/// same rank); SVG last, as some draw nothing outside a browser.
fn named_icons(html: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut found: Vec<((u8, (u8, i64), u8), String)> = Vec::new();
    let mut from = 0;
    while let Some(at) = lower[from..].find("<link").map(|i| i + from) {
        let end = lower[at..].find('>').map_or(lower.len(), |e| at + e);
        let tag = &html[at..end];
        from = end;
        let Some(rel) = attribute(tag, "rel").map(|r| r.to_ascii_lowercase()) else { continue };
        // mask-icon is one colour, for Safari's tabs: not an icon to show.
        if !rel.split_whitespace().any(|w| w == "icon" || w == "apple-touch-icon" || w == "apple-touch-icon-precomposed") || rel.contains("mask-icon") {
            continue;
        }
        let Some(href) = attribute(tag, "href").filter(|h| !h.trim().is_empty() && !h.starts_with("data:")) else { continue };
        let declared = attribute(tag, "sizes").and_then(|s| s.split_whitespace().filter_map(|one| one.split(['x', 'X']).next()?.trim().parse::<i64>().ok()).min_by_key(|n| size_rank(Some(*n))));
        let size = declared.or(rel.contains("apple-touch-icon").then_some(180));
        let kind = href.to_ascii_lowercase();
        let svg = u8::from(kind.contains(".svg") || attribute(tag, "type").is_some_and(|t| t.contains("svg")));
        let format = if kind.contains(".png") { 0 } else if kind.contains(".ico") { 1 } else { 2 };
        found.push(((svg, size_rank(size), format), href));
    }
    found.sort_by_key(|(rank, _)| *rank);
    found.into_iter().map(|(_, href)| href).collect()
}

/// `href` read from the page at `base`.
pub(crate) fn join(base: &str, href: &str) -> String {
    let href = href.trim().replace("&amp;", "&");
    if href.starts_with("https://") || href.starts_with("http://") {
        return href;
    }
    let scheme = base.split("://").next().unwrap_or("https");
    if let Some(rest) = href.strip_prefix("//") {
        return format!("{scheme}://{rest}");
    }
    let after = base.split("://").nth(1).unwrap_or("");
    let host = after.split(['/', '?', '#']).next().unwrap_or("");
    if href.starts_with('/') {
        return format!("{scheme}://{host}{href}");
    }
    let path = after[host.len()..].split(['?', '#']).next().unwrap_or("/");
    let dir = path.rfind('/').map_or("/", |i| &path[..=i]);
    format!("{scheme}://{host}{dir}{href}")
}

/// What an icon's bytes are, by their first bytes: its file extension; None for no image.
fn kind_of(bytes: &[u8]) -> Option<&'static str> {
    let head = &bytes[..bytes.len().min(512)];
    if head.starts_with(b"\x89PNG") {
        Some("png")
    } else if head.starts_with(&[0, 0, 1, 0]) {
        Some("ico")
    } else if head.starts_with(b"GIF8") {
        Some("gif")
    } else if head.starts_with(&[0xff, 0xd8]) {
        Some("jpg")
    } else if head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP") {
        Some("webp")
    } else if is_bmp(bytes) {
        // A bitmap served as /favicon.ico (a bank's, 11 December 2026).
        Some("bmp")
    } else {
        // An error page drawing its logo in SVG is still a page, not an icon.
        let text = String::from_utf8_lossy(head).to_ascii_lowercase();
        (text.contains("<svg") && !text.contains("<html") && !text.contains("<!doctype html")).then_some("svg")
    }
}

/// A Windows bitmap: "BM", its own length as its header says, and one of
/// the known header sizes, so that a text starting with "BM" is none.
fn is_bmp(bytes: &[u8]) -> bool {
    let word = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    bytes.starts_with(b"BM") && word(2) == u32::try_from(bytes.len()).ok() && matches!(word(14), Some(12 | 40 | 52 | 56 | 108 | 124))
}

/// The icons a page names as addresses, raster first, then SVG.
fn icons_of(base: &str, html: &str) -> (Vec<String>, Vec<String>) {
    named_icons(html).iter().map(|h| join(base, h)).partition(|u| !u.to_ascii_lowercase().contains(".svg"))
}

/// The icon of the first of `pages` that gives one: each page read for the
/// icons it names, then its `/favicon.ico` (where its redirects led, then
/// where it was asked), SVG last. An icon address that answers with a page
/// has that page read too. A page that no one answers is passed by. An icon
/// is taken only as a picture the window can show (`fit`): else the next.
fn find(web: &dyn Web, search: &mut Search, pages: &[String], plain: bool) -> Option<(Vec<u8>, &'static str)> {
    for page in pages {
        let Some(Found::Page(base, html)) = ask(web, search, page, "text/html,application/xhtml+xml;q=0.9,*/*;q=0.8", PAGE, plain) else { continue };
        let reached = host_of(&base);
        if !search.reached.contains(&reached) {
            search.reached.push(reached);
        }
        let (raster, mut svg) = icons_of(&base, &html);
        let mut queue: Vec<String> = raster.into_iter().chain([join(&base, "/favicon.ico"), join(page, "/favicon.ico")]).collect();
        let mut at = 0;
        while at < queue.len() && search.asked.len() < ASKS {
            let url = queue[at].clone();
            at += 1;
            if search.asked.contains(&url) {
                continue;
            }
            search.asked.push(url.clone());
            match ask(web, search, &url, "image/avif,image/webp,image/png,image/svg+xml,image/*;q=0.8,*/*;q=0.5", LARGEST, plain) {
                Some(Found::Icon(bytes, kind)) => {
                    if let Some(shown) = fit(bytes, kind) {
                        return Some(shown);
                    }
                }
                Some(Found::Page(other, html)) if !html.is_empty() => {
                    // An HTML answer where an icon was asked: look in that page.
                    let (raster, more_svg) = icons_of(&other, &html);
                    queue.extend(raster.into_iter().chain([join(&other, "/favicon.ico")]));
                    svg.extend(more_svg);
                }
                _ => {}
            }
        }
        for url in svg {
            if search.asked.len() >= ASKS || search.asked.contains(&url) {
                continue;
            }
            search.asked.push(url.clone());
            if let Some(Found::Icon(bytes, kind)) = ask(web, search, &url, "image/svg+xml,image/*;q=0.8", LARGEST, plain)
                && let Some(shown) = fit(bytes, kind)
            {
                return Some(shown);
            }
        }
    }
    None
}

/// An icon as a picture the window shows beside a row, at most
/// `sioul_core::faces::LARGEST_SHOWN` bytes: an icon file cut down to its
/// entry nearest 64 pixels (`ico::shown`), any other picture as it is; none
/// when it cannot be made that small, so that the next icon is asked.
fn fit(bytes: Vec<u8>, kind: &'static str) -> Option<(Vec<u8>, &'static str)> {
    let largest = sioul_core::faces::LARGEST_SHOWN;
    if kind == "ico" {
        return crate::ico::shown(&bytes, largest);
    }
    (bytes.len() <= largest).then_some((bytes, kind))
}

/// `bytes` kept as `name`'s icon in `dir`, an older one of another format removed.
fn keep(dir: &Path, name: &str, bytes: Vec<u8>, kind: &str) -> Result<PathBuf, String> {
    crate::files::create_dir_all(dir).map_err(|e| e.to_string())?;
    if let Some(old) = cached(dir, name) {
        let _ = crate::files::remove_file(old);
    }
    let path = dir.join(format!("{}.{kind}", safe(name)));
    crate::files::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// The icon of the site at `url`, asked of the site over HTTPS and kept in
/// `dir` by its host (your sites' list); its file.
pub fn fetch(url: &str, dir: &Path) -> Result<PathBuf, String> {
    fetch_with(&Net::new(), url, dir)
}

fn fetch_with(web: &dyn Web, url: &str, dir: &Path) -> Result<PathBuf, String> {
    let host = host_of(url);
    if host.is_empty() {
        return Err("no host".into());
    }
    let (bytes, kind) = find(web, &mut Search::default(), &[url.to_string()], false).ok_or_else(|| format!("{host}: no icon"))?;
    keep(dir, &host, bytes, kind)
}

/// The pages asked for a domain's icon, in order: `https://<domain>/`, then
/// `https://www.<domain>/`; then the same over plain HTTP, as some small
/// sites answer only there (the icon then fetched as that page names it).
fn domain_pages(domain: &str) -> (Vec<String>, Vec<String>) {
    let www = format!("www.{domain}");
    (vec![format!("https://{domain}/"), format!("https://{www}/")], vec![format!("http://{domain}/"), format!("http://{www}/")])
}

/// The icon of a sender's domain (`sioul_core::faces`), kept in `dir` under
/// the domain's name whichever of its pages gave it; its file. The domain is
/// asked over HTTPS first, with and without `www.`; then the main domain its
/// pages' redirects led to (`example.email` leads to `email.example.com`:
/// `example.com` is asked); then, only when
/// nothing answered over HTTPS, over plain HTTP: only a public name, never a
/// device of your network. A host that does not answer in time is not asked again.
pub fn fetch_domain(domain: &str, dir: &Path) -> Result<PathBuf, String> {
    fetch_domain_with(&Net::new(), domain, dir)
}

fn fetch_domain_with(web: &dyn Web, domain: &str, dir: &Path) -> Result<PathBuf, String> {
    let domain = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    if !public_name(&domain) || safe(&domain) != domain {
        return Err(format!("{domain}: not a site's name"));
    }
    let (secure, plain) = domain_pages(&domain);
    let mut search = Search::default();
    let found = find(web, &mut search, &secure, false)
        .or_else(|| {
            let own = sioul_core::spam::tokenize::registrable(&domain);
            let mut led: Vec<String> = Vec::new();
            for host in &search.reached {
                let main = sioul_core::spam::tokenize::registrable(host);
                if main != own && main != domain && public_name(&main) && safe(&main) == main && !led.contains(&main) {
                    led.push(main);
                }
            }
            let pages: Vec<String> = led.iter().flat_map(|main| domain_pages(main).0).collect();
            find(web, &mut search, &pages, false)
        })
        .or_else(|| if search.https_answered { None } else { find(web, &mut search, &plain, true) });
    let (bytes, kind) = found.ok_or_else(|| format!("{domain}: no icon"))?;
    keep(dir, &domain, bytes, kind)
}

/// The icon of a sender's domain as `fetch_domain` asks it, and each address
/// asked on the way with its answer, for a person to see why a domain gives
/// none (`sioul mail icons --steps`): its status, kind, length and redirect,
/// or that it did not answer, and why.
pub fn fetch_domain_steps(domain: &str, dir: &Path) -> (Result<PathBuf, String>, Vec<String>) {
    let net = Net::new();
    let traced = Traced { web: &net, steps: std::cell::RefCell::default() };
    let result = fetch_domain_with(&traced, domain, dir);
    (result, traced.steps.into_inner())
}

/// A web whose every answer is written down, as one line each.
struct Traced<'a> {
    web: &'a dyn Web,
    steps: std::cell::RefCell<Vec<String>>,
}

impl Web for Traced<'_> {
    fn get(&self, url: &str, accept: &str, limit: u64) -> Result<Raw, Miss> {
        let started = std::time::Instant::now();
        let answer = self.web.get(url, accept, limit);
        let took = started.elapsed().as_millis();
        self.steps.borrow_mut().push(match &answer {
            Ok(raw) => format!("{url} → {} {} {} B{} ({took} ms)", raw.status, raw.content_type, raw.body.len(), raw.location.as_deref().map(|to| format!(" → {to}")).unwrap_or_default()),
            Err(Miss::Late) => format!("{url} → … ({took} ms)"),
            Err(Miss::Failed(why)) => format!("{url} → ✗ {why} ({took} ms)"),
        });
        answer
    }

    fn public(&self, host: &str) -> bool {
        self.web.public(host)
    }
}

/// HTTPS only, redirects included: Gravatar's address.
fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).http_status_as_error(false).https_only(true).build().into()
}

/// The picture Gravatar keeps for an address's hash (`sioul_core::faces`),
/// written into `dir` as `<hash>.<kind>`: `Ok(None)` when Gravatar has none
/// (its 404, asked with `d=404`), `Err` when it could not be asked. Only the
/// hash leaves this device: no cookie, no referrer, nothing of a message.
pub fn gravatar(hash: &str, dir: &Path) -> Result<Option<PathBuf>, String> {
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("not a hash".into());
    }
    let url = sioul_core::faces::gravatar_url(hash);
    let mut answer = agent().get(&url).header("User-Agent", AGENT).header("Accept", "image/*").call().map_err(|e| e.to_string())?;
    if answer.status().as_u16() == 404 {
        return Ok(None);
    }
    if !answer.status().is_success() {
        return Err(format!("Gravatar: {}", answer.status()));
    }
    let bytes = answer.body_mut().with_config().limit(LARGEST).read_to_vec().map_err(|e| e.to_string())?;
    let kind = kind_of(&bytes).filter(|k| *k != "svg").ok_or("Gravatar: no picture")?;
    crate::files::create_dir_all(dir).map_err(|e| e.to_string())?;
    if let Some(old) = sioul_core::faces::kept(dir, hash) {
        let _ = crate::files::remove_file(old);
    }
    let path = dir.join(format!("{hash}.{kind}"));
    crate::files::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Some(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_a_page_names() {
        let html = r#"<head><link rel="stylesheet" href="/s.css"><link rel="icon" type="image/png" sizes="32x32" href="/i32.png"><LINK REL='shortcut icon' href=/favicon.ico><link rel="apple-touch-icon" href="https://cdn.example.org/touch.png"><link rel="mask-icon" href="/mask.svg"><link rel="icon" href="data:image/png;base64,AAAA"></head>"#;
        assert_eq!(named_icons(html), vec!["/i32.png", "https://cdn.example.org/touch.png", "/favicon.ico"]);
        assert_eq!(join("https://www.example.org/a/b?x=1", "/i.png"), "https://www.example.org/i.png");
        assert_eq!(join("https://www.example.org/a/b", "i.png"), "https://www.example.org/a/i.png");
        assert_eq!(join("https://www.example.org/", "//cdn.example.net/i.png"), "https://cdn.example.net/i.png");
        assert_eq!(join("https://www.example.org/", "/i.png?v=1&amp;x=2"), "https://www.example.org/i.png?v=1&x=2");
        assert_eq!(kind_of(b"\x89PNG\r\n"), Some("png"));
        assert_eq!(kind_of(b"<?xml version=\"1.0\"?><svg xmlns"), Some("svg"));
        assert_eq!(kind_of(b"<html>not found</html>"), None, "an error page is no icon");
        // A bitmap served as /favicon.ico: its length and header size as a bank's (11 December 2026).
        let mut bmp = vec![0u8; 2102];
        bmp[..2].copy_from_slice(b"BM");
        bmp[2..6].copy_from_slice(&2102u32.to_le_bytes());
        bmp[14..18].copy_from_slice(&40u32.to_le_bytes());
        assert_eq!(kind_of(&bmp), Some("bmp"));
        assert_eq!(kind_of(b"BMW owners' club: our new page"), None, "a text starting with BM is none");
        assert_eq!(kind_of(b"<!DOCTYPE html><body><svg viewBox=\"0 0 9 9\"></svg>Not found</body>"), None, "nor one with a drawing in it");
        assert_eq!(attribute(r#"<link data-rel="x" rel="icon""#, "rel").as_deref(), Some("icon"), "a whole attribute name");
        // About 32 to 64 pixels first, then larger, then smaller; a list of sizes read whole.
        let html = r#"<link rel="icon" sizes="196x196" href="/f196.png"><link rel="icon" sizes="16x16" href="/f16.png"><link rel="icon" sizes="160x160" href="/f160.png"><link rel="icon" sizes="96x96" href="/f96.png"><link rel="icon" sizes="32x32" href="/f32.png"><link rel="icon" sizes="any" type="image/svg+xml" href="/f.svg"><link rel="icon" sizes="16x16 48x48" href="/multi.ico">"#;
        assert_eq!(named_icons(html), vec!["/multi.ico", "/f32.png", "/f96.png", "/f160.png", "/f196.png", "/f16.png", "/f.svg"]);
        assert!(public_name("www.example.org") && !public_name("192.168.1.1") && !public_name("router.lan") && !public_name("nas.local") && !public_name("localhost"));
    }

    /// Stand-in sites: each address's answer, as the test sets it. A host
    /// with no address set does not answer at all; a host that answers
    /// gives its 404 page for any other path.
    #[derive(Default)]
    struct Sites {
        answers: std::collections::BTreeMap<String, Raw>,
        /// Hosts that lead to a device of your network.
        private: Vec<String>,
        /// Hosts that do not answer in time.
        late: Vec<String>,
        asked: std::cell::RefCell<Vec<String>>,
    }

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n-png";
    /// An icon file of one 16-pixel picture, as kept.
    fn ico() -> Vec<u8> {
        crate::ico::tests::file(&[(16, crate::ico::tests::bitmap(16, [10, 20, 30, 255]))])
    }
    const SVG: &[u8] = b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>";

    impl Sites {
        fn page(mut self, url: &str, html: &str) -> Sites {
            self.answers.insert(url.into(), Raw { status: 200, location: None, content_type: "text/html; charset=utf-8".into(), body: html.as_bytes().to_vec() });
            self
        }
        fn file(mut self, url: &str, content_type: &str, bytes: &[u8]) -> Sites {
            self.answers.insert(url.into(), Raw { status: 200, location: None, content_type: content_type.into(), body: bytes.to_vec() });
            self
        }
        fn moved(mut self, url: &str, to: &str) -> Sites {
            self.answers.insert(url.into(), Raw { status: 302, location: Some(to.into()), content_type: "text/html".into(), body: Vec::new() });
            self
        }
        fn status(mut self, url: &str, status: u16) -> Sites {
            self.answers.insert(url.into(), Raw { status, location: None, content_type: "text/html".into(), body: Vec::new() });
            self
        }
        fn asked(&self, url: &str) -> bool {
            self.asked.borrow().iter().any(|a| a == url)
        }
    }

    impl Web for Sites {
        fn get(&self, url: &str, _accept: &str, limit: u64) -> Result<Raw, Miss> {
            self.asked.borrow_mut().push(url.to_string());
            if self.late.contains(&host_of(url)) {
                return Err(Miss::Late);
            }
            let origin = |u: &str| u.split('/').take(3).collect::<Vec<_>>().join("/");
            let raw = match self.answers.get(url) {
                Some(raw) => raw.clone(),
                None if self.answers.keys().any(|k| origin(k) == origin(url)) => Raw { status: 404, location: None, content_type: "text/html".into(), body: b"<html>Not found</html>".to_vec() },
                None => return Err(Miss::Failed("no such host".into())),
            };
            if u64::try_from(raw.body.len()).unwrap_or(u64::MAX) <= limit { Ok(raw) } else { Err(Miss::Failed("too long".into())) }
        }
        fn public(&self, host: &str) -> bool {
            public_name(host) && !self.private.iter().any(|p| p == host)
        }
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-favicon-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn kept_bytes(path: &Path) -> Vec<u8> {
        std::fs::read(path).unwrap()
    }

    /// A sender's host whose `/favicon.ico` answers with an HTML page, and
    /// whose page leads to the main site: that page's own icon is kept,
    /// under the sender's host, and never the HTML.
    #[test]
    fn an_html_answer_is_read_as_a_page_never_kept() {
        let dir = folder("html");
        let web = Sites::default()
            .moved("https://notif.post.example/", "https://www.post.example/")
            .page("https://notif.post.example/favicon.ico", "<html><head><title>Home</title></head></html>")
            .page("https://www.post.example/", r#"<html><head><link rel="icon" type="image/x-icon" href="/shop/favicon.ico"></head></html>"#)
            .page("https://www.post.example/favicon.ico", "<!DOCTYPE html><html>a sign-in page</html>")
            .file("https://www.post.example/shop/favicon.ico", "image/x-icon", &ico());
        let path = fetch_domain_with(&web, "notif.post.example", &dir).unwrap();
        assert_eq!(path, dir.join("notif.post.example.ico"));
        assert_eq!(kept_bytes(&path), ico());

        // A page served where the icon is asked, naming the icon: read too.
        let web = Sites::default()
            .status("https://parcels.example/", 403)
            .page("https://parcels.example/favicon.ico", r#"<html><head><link rel="icon" sizes="32x32" href="/assets/icon-32.png"></head><body>home</body></html>"#)
            .file("https://parcels.example/assets/icon-32.png", "image/png", PNG);
        assert_eq!(kept_bytes(&fetch_domain_with(&web, "parcels.example", &dir).unwrap()), PNG);

        // HTML that says it is an icon, or an icon's bytes that say they are HTML: never kept.
        let web = Sites::default()
            .page("https://empty.example/", "<html></html>")
            .file("https://empty.example/favicon.ico", "image/x-icon", b"<html>Not here</html>")
            .file("https://www.empty.example/favicon.ico", "text/html", &ico());
        assert!(fetch_domain_with(&web, "empty.example", &dir).is_err());
        assert!(cached(&dir, "empty.example").is_none(), "nothing kept");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The icon named only in the page, the page reached after a redirect to
    /// a sign-in page, `/favicon.ico` a 404: the page's own address resolves
    /// the icon's, an absolute path as a relative one.
    #[test]
    fn the_icon_named_by_a_page_after_its_redirects() {
        let dir = folder("redirect");
        let web = Sites::default()
            .moved("https://cloud.example/", "https://cloud.example/auth/realms/one/login?client=x")
            .page("https://cloud.example/auth/realms/one/login?client=x", r#"<html><head><link rel="icon" href="/auth/resources/4k/login/theme/img/favicon.ico"></head></html>"#)
            .file("https://cloud.example/auth/resources/4k/login/theme/img/favicon.ico", "image/x-icon", &ico());
        assert_eq!(kept_bytes(&fetch_domain_with(&web, "cloud.example", &dir).unwrap()), ico());

        let web = Sites::default()
            .moved("https://desk.example/", "https://login.desk.example/auth/login/")
            .page("https://login.desk.example/auth/login/", r#"<link rel="shortcut icon" href="img/icon.png">"#)
            .file("https://login.desk.example/auth/login/img/icon.png", "image/png", PNG);
        assert_eq!(kept_bytes(&fetch_domain_with(&web, "desk.example", &dir).unwrap()), PNG);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A sender's host that does not answer; its registrable domain sends to
    /// `www.`, whose page refuses programs (a 403) while its `/favicon.ico`
    /// answers; the bare domain's `/favicon.ico` sends to the home page. The
    /// host gives nothing, the domain gives the icon found where its page's
    /// redirects led, kept under the domain's name.
    #[test]
    fn a_refusing_page_after_a_redirect_still_gives_its_icon() {
        let dir = folder("refusing");
        let web = Sites::default()
            .moved("https://postbank-one.example/", "https://www.postbank-one.example/")
            .moved("https://postbank-one.example/favicon.ico", "https://www.postbank-one.example/")
            .status("https://www.postbank-one.example/", 403)
            .file("https://www.postbank-one.example/favicon.ico", "image/x-icon", &ico());
        assert!(fetch_domain_with(&web, "messages.postbank-one.example", &dir).is_err(), "the host does not answer");
        assert!(cached(&dir, "messages.postbank-one.example").is_none());
        let path = fetch_domain_with(&web, "postbank-one.example", &dir).unwrap();
        assert_eq!(path, dir.join("postbank-one.example.ico"));
        assert_eq!(kept_bytes(&path), ico());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The domain itself does not answer; `www.` does, its page naming icons
    /// of several sizes, its `/favicon.ico` sending to another site's page:
    /// the 32 to 64 pixel one is kept.
    #[test]
    fn only_www_answers() {
        let dir = folder("www");
        let web = Sites::default()
            .page("https://www.mobile-co.example/", r#"<link rel="icon" type="image/png" sizes="196x196" href="/static/favicons/favicon-196x196.png"><link rel="icon" type="image/png" sizes="160x160" href="/static/favicons/favicon-160x160.png"><link rel="icon" type="image/png" sizes="96x96" href="/static/favicons/favicon-96x96.png"><link rel="icon" type="image/png" sizes="32x32" href="/static/favicons/favicon-32x32.png"><link rel="icon" type="image/png" sizes="16x16" href="/static/favicons/favicon-16x16.png">"#)
            .moved("https://www.mobile-co.example/favicon.ico", "https://mobile.other-brand.example/")
            .page("https://mobile.other-brand.example/", "<html>another site</html>")
            .file("https://www.mobile-co.example/static/favicons/favicon-32x32.png", "image/png", b"\x89PNG-32")
            .file("https://www.mobile-co.example/static/favicons/favicon-196x196.png", "image/png", b"\x89PNG-196");
        let path = fetch_domain_with(&web, "mobile-co.example", &dir).unwrap();
        assert_eq!(path, dir.join("mobile-co.example.png"), "kept under the domain, not under www.");
        assert_eq!(kept_bytes(&path), b"\x89PNG-32");
        assert!(web.asked("https://mobile-co.example/"), "the domain itself first");
        assert!(!web.asked("http://mobile-co.example/"), "plain HTTP only when HTTPS gave nothing");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A small site that answers over plain HTTP only: its page is read
    /// there, the icon fetched as the page names it. Never a device of your
    /// network, and never for your sites' list, which stays on HTTPS.
    #[test]
    fn plain_http_last_and_only_for_a_public_name() {
        let dir = folder("http");
        let web = Sites::default()
            .page("http://club.example/", r#"<link rel="icon" href="http://club.example/wp-content/logo-colours-150x150.png" sizes="32x32">"#)
            .file("http://club.example/wp-content/logo-colours-150x150.png", "image/png", PNG);
        assert_eq!(kept_bytes(&fetch_domain_with(&web, "club.example", &dir).unwrap()), PNG);
        let order: Vec<String> = web.asked.borrow().iter().take(3).cloned().collect();
        assert_eq!(order, ["https://club.example/", "https://www.club.example/", "http://club.example/"]);

        let web = Sites { private: vec!["box.example".into(), "www.box.example".into()], ..Sites::default() }.page("http://box.example/", r#"<link rel="icon" href="/i.png">"#).file("http://box.example/i.png", "image/png", PNG);
        assert!(fetch_domain_with(&web, "box.example", &dir).is_err());
        assert!(!web.asked("http://box.example/"), "a name that leads to a device of your network is never asked");
        assert!(fetch_domain_with(&web, "192.168.1.1", &dir).is_err() && fetch_domain_with(&web, "router.lan", &dir).is_err());

        // HTTPS that sends to plain HTTP: followed for a sender's domain's last round only, never for your sites.
        let web = Sites::default().moved("https://shop.example/", "http://shop.example/home").page("http://shop.example/home", r#"<link rel="icon" href="/i.png">"#).file("http://shop.example/i.png", "image/png", PNG);
        assert!(fetch_with(&web, "https://shop.example/", &dir).is_err());
        assert!(!web.asked("http://shop.example/home"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A page that names an SVG alone: kept as SVG; beside a PNG, the PNG.
    #[test]
    fn svg_when_nothing_else() {
        let dir = folder("svg");
        let web = Sites::default().page("https://tax.example/", r#"<link rel="icon" href="/libraries/dsfr/favicon/favicon.svg" type="image/svg+xml">"#).file("https://tax.example/libraries/dsfr/favicon/favicon.svg", "image/svg+xml", SVG);
        assert_eq!(fetch_domain_with(&web, "tax.example", &dir).unwrap(), dir.join("tax.example.svg"));
        let web = Sites::default()
            .page("https://both.example/", r#"<link rel="icon" href="/f.svg" type="image/svg+xml"><link rel="icon" href="/f.png">"#)
            .file("https://both.example/f.svg", "image/svg+xml", SVG)
            .file("https://both.example/f.png", "image/png", PNG);
        assert_eq!(fetch_domain_with(&web, "both.example", &dir).unwrap(), dir.join("both.example.png"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An icon too large to be shown beside a row is never kept as it is
    /// (12 December 2026: five kept icons over 256 KB showed nothing): an
    /// icon file is cut down to its picture nearest 64 pixels, a PNG too
    /// large is passed by for the next icon the page names.
    #[test]
    fn an_icon_too_large_is_cut_down_or_passed_by() {
        use crate::ico::tests::{bitmap, file, png};
        let dir = folder("large");
        let generator = file(&[(16, bitmap(16, [1, 1, 1, 255])), (32, bitmap(32, [2, 2, 2, 255])), (48, bitmap(48, [3, 3, 3, 255])), (256, bitmap(256, [4, 4, 4, 255]))]);
        let web = Sites::default()
            .page("https://chat.example/", r#"<link href="https://cdn.example/icon-1.png" rel="shortcut icon" type="image/x-icon"/><link href="https://cdn.example/touch.ico" rel="apple-touch-icon"/>"#)
            .file("https://cdn.example/touch.ico", "image/x-icon", &generator)
            .file("https://cdn.example/icon-1.png", "image/png", PNG);
        let path = fetch_domain_with(&web, "chat.example", &dir).unwrap();
        assert_eq!(path, dir.join("chat.example.ico"));
        let kept = kept_bytes(&path);
        assert_eq!(kept, file(&[(48, bitmap(48, [3, 3, 3, 255]))]), "the 48-pixel picture alone");
        assert!(kept.len() <= sioul_core::faces::LARGEST_SHOWN);

        // A huge apple-touch PNG first by rank: passed by for the page's own icon.
        let web = Sites::default()
            .page("https://music.example/", r#"<link rel="shortcut icon" href="/logos/round@400px.png"/><link rel="apple-touch-icon" href="/logos/square@2048px.png"/>"#)
            .file("https://music.example/logos/square@2048px.png", "image/png", &png(2048, 360_962))
            .file("https://music.example/logos/round@400px.png", "image/png", &png(400, 34_986));
        assert_eq!(kept_bytes(&fetch_domain_with(&web, "music.example", &dir).unwrap()), png(400, 34_986));
        assert!(web.asked("https://music.example/logos/square@2048px.png"), "the larger asked first, as ranked");
        // Nothing small enough anywhere: nothing kept.
        let web = Sites::default().page("https://huge.example/", r#"<link rel="icon" href="/i.png">"#).file("https://huge.example/i.png", "image/png", &png(2048, 300_000));
        assert!(fetch_domain_with(&web, "huge.example", &dir).is_err());
        assert!(cached(&dir, "huge.example").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A sender's domain that redirects to a host of another main domain,
    /// whose page names no icon and whose `/favicon.ico` is a 404 (a
    /// question site's mail domain leads to its `email.` host): that main
    /// domain is asked next, and its icon kept under the sender's domain.
    #[test]
    fn the_main_domain_a_redirect_led_to_is_asked() {
        let dir = folder("led");
        let web = Sites::default()
            .moved("https://qa-site.email/", "https://email.qa-site.example/")
            .moved("https://qa-site.email/favicon.ico", "https://email.qa-site.example/favicon.ico")
            .page("https://email.qa-site.example/", "<html><head><title>Mail</title></head></html>")
            .status("https://email.qa-site.example/favicon.ico", 404)
            .moved("https://qa-site.example/", "https://qa-site.example/questions")
            .page("https://qa-site.example/questions", "<html>questions</html>")
            .moved("https://qa-site.example/favicon.ico", "https://qa-site.example/img/favicon.ico?v=1")
            .file("https://qa-site.example/img/favicon.ico?v=1", "image/x-icon", &ico());
        let path = fetch_domain_with(&web, "qa-site.email", &dir).unwrap();
        assert_eq!(path, dir.join("qa-site.email.ico"), "kept under the sender's domain");
        assert_eq!(kept_bytes(&path), ico());
        assert!(!web.asked("http://qa-site.email/"), "HTTPS answered: no plain HTTP");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A host that does not answer in time costs its wait once: neither its
    /// other addresses nor plain HTTP ask it again, while `www.` is still
    /// asked. Plain HTTP is asked only when nothing answered over HTTPS.
    #[test]
    fn a_late_host_is_asked_once() {
        let dir = folder("late");
        let web = Sites { late: vec!["slow.example".into()], ..Sites::default() }.page("https://www.slow.example/", r#"<link rel="icon" href="/i.png">"#).file("https://www.slow.example/i.png", "image/png", PNG);
        assert_eq!(kept_bytes(&fetch_domain_with(&web, "slow.example", &dir).unwrap()), PNG);
        assert_eq!(web.asked.borrow().iter().filter(|u| host_of(u) == "slow.example").count(), 1, "{:?}", web.asked.borrow());

        let web = Sites { late: vec!["mail.dead.example".into()], ..Sites::default() };
        assert!(fetch_domain_with(&web, "mail.dead.example", &dir).is_err());
        assert_eq!(web.asked.borrow().iter().filter(|u| host_of(u) == "mail.dead.example").count(), 1, "not over plain HTTP either: {:?}", web.asked.borrow());
        assert!(web.asked("http://www.mail.dead.example/"), "another host, still asked");

        // HTTPS answered, if only with a 404: plain HTTP is never asked.
        let web = Sites::default().status("https://plain-too.example/", 404).page("http://plain-too.example/", r#"<link rel="icon" href="/i.png">"#).file("http://plain-too.example/i.png", "image/png", PNG);
        assert!(fetch_domain_with(&web, "plain-too.example", &dir).is_err());
        assert!(!web.asked("http://plain-too.example/"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Sioul says who it is, never a browser it is not (a bot guard refuses
    /// a browser's name on a client whose headers no browser writes).
    #[test]
    fn sioul_says_who_it_is() {
        assert!(AGENT.starts_with("Sioul/") && !AGENT.contains("Mozilla") && !AGENT.contains("Firefox"), "{AGENT}");
    }

    /// Each address asked is written down with its answer, a late host and
    /// one that is not there included, for `sioul mail icons --steps`.
    #[test]
    fn the_steps_are_written_down() {
        let dir = folder("steps");
        let sites = Sites { late: vec!["late.example".into()], ..Sites::default() }.moved("https://www.late.example/", "https://late-home.example/").page("https://late-home.example/", r#"<link rel="icon" href="/i.png">"#).file("https://late-home.example/i.png", "image/png", PNG);
        let traced = Traced { web: &sites, steps: std::cell::RefCell::default() };
        assert!(fetch_domain_with(&traced, "late.example", &dir).is_ok());
        let steps = traced.steps.into_inner();
        assert!(steps[0].starts_with("https://late.example/ → … ("), "{steps:?}");
        assert!(steps[1].starts_with("https://www.late.example/ → 302 text/html 0 B → https://late-home.example/ ("), "{steps:?}");
        assert!(steps[2].starts_with("https://late-home.example/ → 200 text/html; charset=utf-8 "), "{steps:?}");
        assert!(steps[3].starts_with("https://late-home.example/i.png → 200 image/png 12 B ("), "{steps:?}");
        let traced = Traced { web: &sites, steps: std::cell::RefCell::default() };
        assert!(fetch_domain_with(&traced, "gone.example", &dir).is_err());
        assert!(traced.steps.into_inner()[0].starts_with("https://gone.example/ → ✗ no such host ("));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Icons of three real sites, kept in a folder of their own. Run by hand: it asks the sites.
    #[test]
    #[ignore]
    fn real_sites_give_their_icons() {
        let dir = std::env::temp_dir().join(format!("sioul-favicons-{}", std::process::id()));
        for url in ["https://app.element.io/", "https://www.urssaf.fr/accueil/se-connecter.html", "https://discord.com/app"] {
            let path = fetch(url, &dir).unwrap();
            assert!(std::fs::metadata(&path).unwrap().len() > 0, "{url}");
            println!("{url} → {}", path.display());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
