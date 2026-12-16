// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A picture beside the people who write (docs/client.md, "Pictures"): in
//! the mail's lists, on an open message and in Texts. Found in this order:
//! the photo of their contact card; their picture on Gravatar, asked by the
//! SHA-256 hash of their address (Mail's settings switch it off); the icon of
//! their domain's site, unless the domain is a mail provider millions share;
//! else nothing, and the window draws their initials on a coloured disc.
//!
//! Nothing here reads a message's content: an address alone is ever asked
//! about. What comes from the web is kept in the cache's `faces` folder: a
//! Gravatar picture a month, a "none there" a week, a site's icon a week
//! (`sioul_sync::favicon::FRESH`). This module only reads what is kept and
//! says what is missing; the window's side fetches it, off its thread, over
//! the networks Mail's settings allow.
//!
//! A site's icon is asked of the sender's own host, then of its registrable
//! domain (`sioul_sync::favicon::fetch_domain`: each with and without
//! `www.`), once a week per domain, whoever wrote: nothing of a message is
//! in the request, neither the address nor when it came, so the site
//! learns nothing of the mail. A provider millions share gives no icon for
//! the people who write from it, but does for its own service mail (an
//! address holding an automatic sender's word, `noreply@` and the like).
//! When neither has a site that gives an icon, the site the message's own
//! links point to stands for it (`linked_domain`): a sender whose mail is
//! verified only, never a link shortener, a click tracker or a social
//! network, never another brand's site. That choice is kept per sender's
//! domain (`site_mark`), so the next message needs no guess. Spam, forged and hostile mail, and mail
//! in a Junk or Trash folder, ask nothing (the window's `faces::asks`), so
//! that Sioul never fetches from a spammer's host. On a sealed profile the
//! `faces` folder is sealed like the rest (the hashes and the domains in
//! its names with it), and a picture reaches the window as its bytes (a
//! `data:` URL), never as a file in clear (review of 10 December, F5).

use crate::files::Probe as _;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A Gravatar picture is asked again after this long.
pub const PICTURE_FRESH: Duration = Duration::from_secs(30 * 24 * 3600);
/// "None there" (Gravatar's 404, a site without an icon) is believed this long.
pub const NONE_FRESH: Duration = Duration::from_secs(7 * 24 * 3600);
/// A site's icon is asked again after this long (`sioul_sync::favicon::FRESH`).
pub const ICON_FRESH: Duration = Duration::from_secs(7 * 24 * 3600);
/// The kinds of picture kept, by file extension.
const KINDS: [&str; 7] = ["png", "jpg", "gif", "webp", "ico", "bmp", "svg"];

/// The largest picture given to the window as its bytes (a sealed profile's);
/// the icons' search keeps nothing larger (`sioul_sync::favicon`).
pub const LARGEST_SHOWN: usize = 256 * 1024;

/// Where the senders' pictures (Gravatar's, their sites' icons) and the
/// "none there" marks are kept: sealed with the profile.
pub fn folder() -> PathBuf {
    crate::config::cache_dir().join("faces")
}

/// Where your sites' icons are kept, by host (`sites.rs`): in clear by rule
/// (`sealed::files::stays_plain`), and never a sender's.
pub fn icons_folder() -> PathBuf {
    crate::config::cache_dir().join("favicons")
}

/// An address as Gravatar hashes it: trimmed, lower case.
pub fn normal(address: &str) -> String {
    address.trim().to_lowercase()
}

/// Gravatar's name for an address: the SHA-256 of the address trimmed and in
/// lower case, in hexadecimal (docs.gravatar.com, "Creating the hash").
pub fn gravatar_hash(address: &str) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(normal(address).as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// Where Gravatar gives the picture of `hash`, 96 pixels wide, a 404 when
/// it has none (`d=404`), never a picture made up.
pub fn gravatar_url(hash: &str) -> String {
    format!("https://gravatar.com/avatar/{hash}?s=96&d=404")
}

/// The site an address's domain stands for, for its icon: its registrable
/// domain, none for a mail provider whose domain millions share (their
/// icon would say nothing of the person), nor for an address without one.
/// `automatic`: the automatic senders' words (`words::SenderWords::automatic`),
/// with which a shared provider's own service mail still has its icon.
pub fn icon_domain(address: &str, shared: &[String], automatic: &[String]) -> Option<String> {
    icon_domains(address, shared, automatic).pop()
}

/// The sites asked for an address's icon, in order: its own host first
/// (`notifications.example.com`, "www." left out), then its registrable
/// domain (`example.com`) when the host has none; one name when both are the
/// same. None for an address without one, nor for a person at a shared
/// provider's domain; the provider's own service mail (`noreply@`, an
/// address holding one of the `automatic` words) has the provider's icon.
pub fn icon_domains(address: &str, shared: &[String], automatic: &[String]) -> Vec<String> {
    let Some((local, host)) = normal(address).rsplit_once('@').map(|(l, d)| (l.to_string(), d.trim_end_matches('.').to_string())) else {
        return Vec::new();
    };
    let host = host.strip_prefix("www.").unwrap_or(&host).to_string();
    let domain = crate::spam::tokenize::registrable(&host);
    if !plain_name(&domain) || !plain_name(&host) {
        return Vec::new();
    }
    if shared.iter().any(|s| s.eq_ignore_ascii_case(&domain)) && !service_mail(&local, automatic) {
        return Vec::new();
    }
    if host == domain { vec![domain] } else { vec![host, domain] }
}

/// A name that may be a site's: with a dot, letters, digits, dots and hyphens alone.
fn plain_name(name: &str) -> bool {
    !name.is_empty() && name.contains('.') && name.parse::<std::net::IpAddr>().is_err() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

/// Whether an address's local part is a service's, not a person's: it holds
/// one of the automatic senders' words, folded (`noreply`, `ne-pas-repondre`).
fn service_mail(local: &str, automatic: &[String]) -> bool {
    let local = crate::words::folded(local);
    automatic.iter().map(|w| crate::words::folded(w)).any(|w| !w.is_empty() && local.contains(&w))
}

/// Hosts a message's links pass through that stand for no sender's site:
/// link shorteners, click trackers and mail senders' hosts, social networks,
/// stores and the web's common furniture. Their registrable domains.
const NOT_A_SITE: &[&str] = &[
    // Link shorteners.
    "bit.ly", "t.co", "tinyurl.com", "goo.gl", "ow.ly", "buff.ly", "lnkd.in", "is.gd", "rebrand.ly", "t.ly", "cutt.ly", "shorturl.at", "tiny.cc", "s.id", "urlz.fr",
    // Click trackers, mailing services, safe-link wrappers.
    "list-manage.com", "mailchi.mp", "mcusercontent.com", "mailchimp.com", "sendgrid.net", "sendgrid.com", "mandrillapp.com", "mailgun.org", "mailgun.net", "sparkpostmail.com",
    "exacttarget.com", "exct.net", "rs6.net", "hubspotlinks.com", "hubspotemail.net", "hs-sites.com", "hubspot.com", "aweber.com", "sendinblue.com", "brevo.com", "sendibt2.com",
    "sendibt3.com", "sendibm1.com", "sendibm2.com", "mjt.lu", "mailjet.com", "createsend.com", "createsend1.com", "cmail19.com", "cmail20.com", "awstrack.me", "amazonses.com",
    "sailthru.com", "klaviyo.com", "klclick.com", "klclick1.com", "klclick2.com", "mlsend.com", "mailerlite.com", "emltrk.com", "doubleclick.net", "google-analytics.com",
    "urldefense.com", "proofpoint.com", "mimecast.com", "safelinks.protection.outlook.com", "selligent.com", "slgnt.eu", "emsecure.net", "neolane.net", "messagegears.net",
    "responsys.net", "e-i.com", "mailinblue.com", "substack.com", "beehiiv.com", "convertkit.com", "ck.page", "constantcontact.com", "campaign-archive.com", "eepurl.com",
    // Hosting and the web's furniture.
    "cloudfront.net", "amazonaws.com", "azureedge.net", "akamaized.net", "googleusercontent.com", "googleapis.com", "gstatic.com", "w3.org", "schema.org",
    // Social networks, stores and maps: a footer's links, not the sender's site.
    "facebook.com", "fb.com", "fb.me", "twitter.com", "x.com", "instagram.com", "linkedin.com", "youtube.com", "youtu.be", "tiktok.com", "pinterest.com", "pinterest.fr",
    "snapchat.com", "whatsapp.com", "wa.me", "telegram.org", "t.me", "mastodon.social", "threads.net", "bsky.app", "apple.com", "google.com", "microsoft.com", "app.link",
    "onelink.me", "adjust.com",
];

/// The site a message's own links point to most, by its registrable
/// domain, to stand for a sender whose domain gives no icon: the HTML's
/// `<a href>`, else the text's addresses (a mailing service rewrites every
/// link of the HTML through its click tracker, the text's often not). Never
/// the sender's own domain (asked already), a shared provider's, one of
/// `NOT_A_SITE`, nor a brand's site when the sender is not that brand
/// (`brands`, `words::BrandWords`): a message linking to a bank's site does
/// not get the bank's icon. A site of the sender's own name
/// (`same_name`: "example" in `example.email` and `example.com`) is the
/// same brand, and comes first.
pub fn linked_domain(raw: &[u8], sender: &str, shared: &[String], brands: &crate::words::Named) -> Option<String> {
    let message = mail_parser::MessageParser::default().parse(raw)?;
    let from = crate::spam::tokenize::registrable(normal(sender).rsplit_once('@')?.1);
    let brand_of = |domain: &str| brands.iter().filter(|(_, domains)| domains.iter().any(|d| d.eq_ignore_ascii_case(domain))).map(|(name, _)| name.as_str()).collect::<Vec<_>>();
    let senders_brands = brand_of(&from);
    let choose = |urls: Vec<String>| -> Option<String> {
        let mut counted: Vec<(String, usize, bool)> = Vec::new();
        for url in urls {
            let host = url.split("://").nth(1).unwrap_or("").split(['/', '?', '#']).next().unwrap_or("").rsplit('@').next().unwrap_or("").split(':').next().unwrap_or("").to_ascii_lowercase();
            let domain = crate::spam::tokenize::registrable(&host);
            if !plain_name(&domain) || domain == from || NOT_A_SITE.iter().any(|n| domain == *n || host == *n) || shared.iter().any(|s| s.eq_ignore_ascii_case(&domain)) {
                continue;
            }
            let own_name = same_name(&domain, &from);
            let theirs = brand_of(&domain);
            if !own_name && !theirs.is_empty() && !theirs.iter().any(|b| senders_brands.contains(b)) {
                continue;
            }
            match counted.iter_mut().find(|(d, _, _)| *d == domain) {
                Some((_, n, _)) => *n += 1,
                None => counted.push((domain, 1, own_name)),
            }
        }
        // The sender's own name first; then the most frequent; the first met among equals.
        let best = counted.iter().map(|(_, n, own)| (*own, *n)).max()?;
        counted.into_iter().find(|(_, n, own)| (*own, *n) == best).map(|(d, _, _)| d)
    };
    let html = message.body_html(0).map(|html| anchors(&html)).unwrap_or_default();
    choose(html).or_else(|| choose(message.body_text(0).map(|text| bare_urls(&text)).unwrap_or_default()))
}

/// Whether two registrable domains bear the same name, their first label
/// (`example.email` and `example.com`), four letters or more: one brand's
/// sites under two endings. A sender's own domain may serve any icon it
/// likes, so this lends it nothing it could not take itself.
pub fn same_name(domain: &str, other: &str) -> bool {
    let name = |d: &str| d.split('.').next().unwrap_or_default().to_string();
    let first = name(domain);
    first.len() >= 4 && first == name(other)
}

/// The web addresses of an HTML body's links (`<a href>`).
fn anchors(html: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = lower[from..].find("<a").map(|i| i + from) {
        from = at + 2;
        if !lower[from..].starts_with(|c: char| c.is_ascii_whitespace()) {
            continue;
        }
        let end = lower[from..].find('>').map_or(lower.len(), |e| from + e);
        let tag = &lower[from..end];
        from = end;
        let Some(at) = tag.find("href").filter(|i| *i > 0 && tag.as_bytes()[i - 1].is_ascii_whitespace()) else { continue };
        let value = tag[at + 4..].trim_start();
        let Some(value) = value.strip_prefix('=').map(str::trim_start) else { continue };
        let value = match value.chars().next() {
            Some(q @ ('"' | '\'')) => value[1..].split(q).next().unwrap_or(""),
            _ => value.split(|c: char| c.is_whitespace()).next().unwrap_or(""),
        };
        let value = value.trim();
        if value.starts_with("https://") || value.starts_with("http://") {
            found.push(value.to_string());
        }
    }
    found
}

/// The web addresses written in a text.
fn bare_urls(text: &str) -> Vec<String> {
    text.split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | '(' | ')' | '[' | ']'))
        .filter_map(|word| word.find("http").map(|i| &word[i..]))
        .filter(|word| word.starts_with("https://") || word.starts_with("http://"))
        .map(str::to_string)
        .collect()
}

/// Where the site chosen from a message's links for a sender's domain is
/// kept (`linked_domain`): the site's name; empty when the links named none,
/// believed `NONE_FRESH`.
pub fn site_mark(folder: &Path, domain: &str) -> PathBuf {
    // ".site2" since 12 December 2026: the links then came from the text
    // when the HTML's all went through a mailing service's tracker, and a
    // site of the sender's own name came first, so every choice made before
    // is made again, once.
    folder.join(format!("{domain}.site2"))
}

/// The site kept for a sender's domain: `Some(Some(site))` once chosen,
/// `Some(None)` when its links named none lately, `None` when not asked yet.
pub fn linked_site(folder: &Path, domain: &str) -> Option<Option<String>> {
    let mark = site_mark(folder, domain);
    if !mark.present_file() {
        return None;
    }
    let site = crate::files::read(&mark).ok().map(|b| String::from_utf8_lossy(&b).trim().to_string()).unwrap_or_default();
    if plain_name(&site) {
        Some(Some(site))
    } else if older_than(&mark, NONE_FRESH) {
        None
    } else {
        Some(None)
    }
}

/// The site chosen from a message's links for a sender's domain, kept; `None`: its links named none.
pub fn note_site(folder: &Path, domain: &str, site: Option<&str>) {
    let _ = crate::files::create_dir_all(folder);
    let _ = crate::files::write(site_mark(folder, domain), site.unwrap_or_default().as_bytes());
}

/// What is still to ask for an address, in the order pictures are chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wanted {
    /// Its picture on Gravatar, by its hash.
    Gravatar(String),
    /// Its domain's icon, asked of the domain's site, once a week per domain
    /// (`sioul_sync::favicon::fetch_domain`).
    Icon(String),
    /// Neither its host nor its registrable domain (this one) gave an icon:
    /// the site its message's links point to is asked (`linked_domain`),
    /// for a verified sender's message only.
    Links(String),
}

/// What is known of the people's pictures: their contacts' photos, and the
/// folders where the web's are kept.
#[derive(Debug, Clone, Default)]
pub struct Faces {
    /// Each contact's photo by address (lower case), as a file URL.
    pub photos: BTreeMap<String, String>,
    /// The same by phone number, by its key (`porch::number_key`), for Texts.
    pub numbers: BTreeMap<String, String>,
    /// Where the web's pictures are kept (`folder`).
    pub folder: PathBuf,
    /// Gravatar asked (Mail's switch).
    pub gravatar: bool,
    /// The mail providers millions share (`words::BrandWords::shared`).
    pub shared: Vec<String>,
    /// The automatic senders' words (`words::SenderWords::automatic`): a
    /// shared provider's own service mail has its icon (`icon_domains`).
    pub automatic: Vec<String>,
    /// The brands and their domains (`words::BrandWords::brands`): no sender
    /// gets another brand's icon from its links (`linked_domain`).
    pub brands: crate::words::Named,
    /// The pictures of a sealed profile as `data:` URLs, by file, read once.
    pub shown: Arc<Mutex<BTreeMap<PathBuf, String>>>,
    /// Your sites, as `site_of` matches a sender to one: each one's name,
    /// its registrable domain and the domains whose mail announces it.
    pub sites: Vec<(String, String, Vec<String>)>,
}

impl Faces {
    /// Your contacts' photos and the cache's folders, Gravatar as Mail's settings say.
    pub fn new(contacts: &[crate::contacts::Contact], gravatar: bool, shared: Vec<String>, region: Option<&crate::phones::Region>) -> Faces {
        let (mut photos, mut numbers) = (BTreeMap::new(), BTreeMap::new());
        for contact in contacts.iter().filter(|c| !c.photo.is_empty()) {
            for email in &contact.emails {
                photos.entry(normal(&email.value)).or_insert_with(|| contact.photo.clone());
            }
            for phone in &contact.phones {
                if let Some(key) = crate::porch::number_key(&phone.value, region) {
                    numbers.entry(key).or_insert_with(|| contact.photo.clone());
                }
            }
        }
        Faces { photos, numbers, folder: folder(), gravatar, shared, shown: Arc::default(), ..Faces::default() }
    }

    /// The same, knowing the automatic senders' words and the brands' domains (`words::Words`).
    pub fn with_words(self, words: &crate::words::Words) -> Faces {
        Faces { automatic: words.senders.automatic.clone(), brands: words.brands.brands.clone(), ..self }
    }

    /// The same, knowing your sites (`crate::sites::sites`): a sender whose
    /// own domain gives no icon gets its site's (`site_of`).
    pub fn with_sites(self, sites: &[crate::sites::Site]) -> Faces {
        let sites = sites
            .iter()
            .map(|site| (site.name.clone(), crate::spam::tokenize::registrable(&crate::sites::host_of(&site.url)), site.announced_by.clone()))
            .filter(|(_, domain, _)| plain_name(domain))
            .collect();
        Faces { sites, ..self }
    }

    /// The registrable domain of your site that `address` stands for, when
    /// neither its host nor its domain gives an icon: the site whose mail
    /// it announces, else the one whose name or domain reads as the
    /// sender's domain, letters alone ("mutualone.example" and the site
    /// "Mutual One" at la-mutual-one.example; a mailing
    /// service's host whose links all go through itself). Never for a shared
    /// provider's address, nor a name shorter than five letters.
    pub fn site_of(&self, address: &str) -> Option<String> {
        let host = normal(address).rsplit_once('@')?.1.to_string();
        let domain = crate::spam::tokenize::registrable(&host);
        if self.shared.iter().any(|s| s.eq_ignore_ascii_case(&domain)) {
            return None;
        }
        let announced = self.sites.iter().find(|(_, _, by)| by.iter().any(|b| crate::spam::tokenize::registrable(&b.trim_start_matches('@').to_ascii_lowercase()) == domain));
        let letters = |text: &str| -> String {
            crate::text::fold(text).into_iter().filter(char::is_ascii_alphanumeric).collect::<String>()
        };
        let label = |domain: &str| letters(domain.split('.').next().unwrap_or_default());
        let own = label(&domain);
        let named = || (own.len() >= 5).then(|| self.sites.iter().find(|(name, site, _)| letters(name) == own || label(site) == own)).flatten();
        announced.or_else(named).map(|(_, site, _)| site.clone()).filter(|site| *site != domain)
    }

    /// The sites asked for `address`'s icon (`icon_domains`), as these words say.
    pub fn domains(&self, address: &str) -> Vec<String> {
        icon_domains(address, &self.shared, &self.automatic)
    }

    /// The site its message's links chose for `address`'s domain, if any (`linked_site`).
    fn linked(&self, address: &str) -> Option<String> {
        self.domains(address).pop().and_then(|domain| linked_site(&self.folder, &domain)).flatten()
    }

    /// A kept picture as the window shows it: its file's URL, or on a sealed
    /// profile its bytes (`data:`), read once while this `Faces` lives; none
    /// past `LARGEST_SHOWN` or unreadable.
    fn url_of(&self, path: &Path) -> String {
        if !crate::files::is_sealed(path) {
            return crate::notes::file_url(path);
        }
        if let Some(url) = self.shown.lock().ok().and_then(|shown| shown.get(path).cloned()) {
            return url;
        }
        let url = crate::files::read(path).ok().filter(|bytes| bytes.len() <= LARGEST_SHOWN).map(|bytes| data_url(path, &bytes)).unwrap_or_default();
        if let Ok(mut shown) = self.shown.lock() {
            shown.insert(path.to_path_buf(), url.clone());
        }
        url
    }

    /// The photo of the contact whose number this is (Texts), "" for none:
    /// a number asks nothing of the web.
    pub fn picture_of_number(&self, number: &str, region: Option<&crate::phones::Region>) -> String {
        crate::porch::number_key(number, region).and_then(|key| self.numbers.get(&key).cloned()).unwrap_or_default()
    }

    /// The picture to show beside `address`, as a file URL; "" for none yet
    /// (the initials then).
    pub fn picture(&self, address: &str) -> String {
        let address = normal(address);
        if address.is_empty() {
            return String::new();
        }
        if let Some(photo) = self.photos.get(&address) {
            return photo.clone();
        }
        let shown = |name: &str| kept(&self.folder, name).map(|p| self.url_of(&p)).filter(|url| !url.is_empty());
        if self.gravatar
            && let Some(url) = shown(&gravatar_hash(&address))
        {
            return url;
        }
        // The first kept that can be shown: one too large (kept by an older
        // Sioul) lets the next one show while it is asked again.
        self.domains(&address).into_iter().chain(self.site_of(&address)).chain(self.linked(&address)).find_map(|d| shown(&d)).unwrap_or_default()
    }

    /// What to ask the web for `address`, first what would be shown first;
    /// nothing once a picture shows that nothing asked would replace.
    pub fn wanted(&self, address: &str) -> Option<Wanted> {
        let address = normal(address);
        if address.is_empty() || !address.contains('@') || self.photos.contains_key(&address) {
            return None;
        }
        if self.gravatar {
            let hash = gravatar_hash(&address);
            match kept(&self.folder, &hash) {
                Some(path) if !older_than(&path, PICTURE_FRESH) => return None,
                Some(_) => return Some(Wanted::Gravatar(hash)),
                None if !said_none(&self.folder, &hash) => return Some(Wanted::Gravatar(hash)),
                None => {}
            }
        }
        // The sender's own host first, then its registrable domain when the
        // host has none: the first one kept or not yet asked decides.
        let domains = self.domains(&address);
        for domain in &domains {
            if let Some(wanted) = self.icon_wanted(domain) {
                return wanted;
            }
        }
        // Neither gave an icon: your site it stands for (`site_of`), then the
        // site its links point to, chosen once.
        if let Some(site) = self.site_of(&address)
            && let Some(wanted) = self.icon_wanted(&site)
        {
            return wanted;
        }
        let domain = domains.last()?;
        match linked_site(&self.folder, domain) {
            None => Some(Wanted::Links(domain.clone())),
            Some(Some(site)) => self.icon_wanted(&site).flatten(),
            Some(None) => None,
        }
    }

    /// For one site: `Some(None)` when its icon is kept and fresh, nothing to
    /// ask; `Some(Some(Icon))` to ask it; `None` when it said lately it has none.
    /// An icon too large to be shown counts as none kept, so it is asked
    /// again (an older Sioul kept icons of 285 KB); an icon a week old whose
    /// asking again found nothing lately stays shown, not asked at each round.
    fn icon_wanted(&self, domain: &str) -> Option<Option<Wanted>> {
        let none = said_none(&self.folder, domain);
        match kept(&self.folder, domain).filter(|path| fits(path)) {
            Some(path) if !older_than(&path, ICON_FRESH) || none => Some(None),
            _ if !none => Some(Some(Wanted::Icon(domain.to_string()))),
            _ => None,
        }
    }
}

/// A picture's bytes as a `data:` URL, its kind by its name.
fn data_url(path: &Path, bytes: &[u8]) -> String {
    use base64::Engine as _;
    let mime = match path.extension().and_then(|e| e.to_str()).unwrap_or_default() {
        "jpg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        _ => "image/png",
    };
    format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// Whether a kept picture is small enough to be shown (`LARGEST_SHOWN`).
fn fits(path: &Path) -> bool {
    crate::files::metadata(path).is_ok_and(|m| usize::try_from(m.len()).is_ok_and(|len| len <= LARGEST_SHOWN))
}

/// The picture kept under `name` in `folder`, of any kind.
pub fn kept(folder: &Path, name: &str) -> Option<PathBuf> {
    KINDS.iter().map(|kind| folder.join(format!("{name}.{kind}"))).find(|p| p.present_file())
}

/// Whether the web said lately that `name` has no picture (a Gravatar hash, a domain).
pub fn said_none(folder: &Path, name: &str) -> bool {
    let mark = none_mark(folder, name);
    mark.present_file() && !older_than(&mark, NONE_FRESH)
}

/// The mark kept when the web said `name` has no picture.
pub fn none_mark(folder: &Path, name: &str) -> PathBuf {
    // ".none5" since 12 December 2026: the icons' search then learned to
    // cut an icon file down to the picture a row shows, to pass by a picture
    // too large for the next one, and to ask the main domain a redirect led
    // to, so every "none" written before is asked again, once. (".none4"
    // came the evening of 11 December, when it learned to keep a BMP served
    // as /favicon.ico, a bank's; ".none3" that
    // morning, when it learned to read an HTML answer as a page, to try
    // "www." and plain HTTP, and a shared provider's own service mail got its
    // icon; ".none2" on 10 December, when it learned to follow a refusing
    // page's redirects.)
    folder.join(format!("{name}.none5"))
}

fn older_than(path: &Path, age: Duration) -> bool {
    crate::files::metadata(path).ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_none_or(|elapsed| elapsed > age)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gravatar's own example (docs.gravatar.com): the address trimmed and in
    /// lower case before its SHA-256, asked for a 404 rather than a made-up picture.
    #[test]
    fn gravatar_hashes_as_it_says() {
        let hash = gravatar_hash("  MyEmailAddress@example.com ");
        assert_eq!(hash, "84059b07d4be67b806386c0aad8070a23f18836bbaae342275dc0a83414c32ee");
        assert_eq!(hash, gravatar_hash("myemailaddress@example.com"));
        assert_eq!(gravatar_url(&hash), format!("https://gravatar.com/avatar/{hash}?s=96&d=404"));
    }

    /// A sender whose own domain gives no icon gets the icon of your site
    /// it stands for: the site its mail announces, else the one whose name
    /// or domain reads as its domain, letters alone (a mutual insurer's
    /// mailing host; 11 December 2026). Never a shared provider's, nor a
    /// name of fewer than five letters, nor its own domain again.
    #[test]
    fn a_sender_gets_the_icon_of_your_site_it_stands_for() {
        let faces = Faces {
            sites: vec![
                ("Mutual One".into(), "la-mutual-one.example".into(), vec![]),
                ("Bank".into(), "bank.example".into(), vec!["@notify-bank.example".into()]),
                ("ABC".into(), "abc-portal.example".into(), vec![]),
                ("Gmail".into(), "google.example".into(), vec![]),
            ],
            shared: vec!["gmail.com".into()],
            ..Faces::default()
        };
        assert_eq!(faces.site_of("noreply@info.mutualone.example").as_deref(), Some("la-mutual-one.example"));
        assert_eq!(faces.site_of("x@notify-bank.example").as_deref(), Some("bank.example"));
        assert_eq!(faces.site_of("jane@gmail.com"), None, "a shared provider's address");
        assert_eq!(faces.site_of("a@abc.example"), None, "too short a name");
        assert_eq!(faces.site_of("x@la-mutual-one.example"), None, "its own domain, asked already");
        assert_eq!(faces.site_of("x@other.example"), None);
    }

    /// A provider millions share gives no icon; a company's own domain does, by its registrable part.
    #[test]
    fn a_domain_s_icon_only_for_its_own_people() {
        let shared = vec!["gmail.com".to_string(), "orange.fr".to_string()];
        let automatic = vec!["noreply".to_string(), "ne-pas-repondre".to_string()];
        assert_eq!(icon_domain("jane@gmail.com", &shared, &automatic), None);
        assert_eq!(icon_domain("Jane@Orange.FR", &shared, &automatic), None);
        assert_eq!(icon_domain("billing@mail.example.org", &shared, &automatic).as_deref(), Some("example.org"));
        assert_eq!(icon_domain("x@impots.gouv.fr", &shared, &automatic).as_deref(), Some("impots.gouv.fr"));
        assert_eq!(icon_domain("nobody", &shared, &automatic), None);
        assert_eq!(icon_domain("x@localhost", &shared, &automatic), None);
        assert_eq!(icon_domain("x@192.168.1.1", &shared, &automatic), None);
    }

    /// A shared provider's own service mail (a no-reply address there) has
    /// the provider's icon; a person writing from the provider has none.
    #[test]
    fn a_shared_provider_s_own_mail_has_its_icon() {
        let shared = vec!["mail-cloud.example".to_string()];
        let automatic = vec!["noreply".to_string(), "ne-pas-repondre".to_string()];
        assert_eq!(icon_domains("noreply@mail-cloud.example", &shared, &automatic), ["mail-cloud.example"]);
        assert_eq!(icon_domains("NE-PAS-REPONDRE@mail-cloud.example", &shared, &automatic), ["mail-cloud.example"]);
        assert!(icon_domains("jane@mail-cloud.example", &shared, &automatic).is_empty(), "a person there: no icon");
        assert!(icon_domains("noreply@mail-cloud.example", &shared, &[]).is_empty(), "no automatic words, none either");
        let faces = Faces { shared, automatic, ..Faces::default() };
        assert_eq!(faces.domains("no-reply-noreply@mail-cloud.example"), ["mail-cloud.example"]);
    }

    /// A mailbox provider only the brand data's list names (MISP's, merged
    /// into `brands.shared`, 15 December 2026): a person writing from there
    /// has no icon of the provider's, its own service mail has.
    #[test]
    fn a_provider_only_the_brand_data_names_is_shared_too() {
        let words = crate::words::Words::builtin();
        let (shared, automatic) = (&words.brands.shared, &words.senders.automatic);
        assert!(icon_domains("ami@freenet.de", shared, automatic).is_empty(), "a person there: no icon");
        assert_eq!(icon_domains("noreply@freenet.de", shared, automatic), ["freenet.de"]);
        assert_eq!(icon_domain("Jane@Orange.FR", shared, automatic), None, "the packs' own still");
        let faces = Faces { shared: shared.clone(), automatic: automatic.clone(), ..Faces::default() };
        assert_eq!(faces.site_of("ami@freenet.de"), None);
    }

    fn message(html: &str, text: &str) -> Vec<u8> {
        let mut raw = String::from("From: News <news@info.mutual-one.example>\r\nTo: you@example.org\r\nSubject: Hello\r\nMIME-Version: 1.0\r\n");
        if html.is_empty() {
            raw.push_str(&format!("Content-Type: text/plain; charset=utf-8\r\n\r\n{text}\r\n"));
        } else {
            raw.push_str(&format!("Content-Type: text/html; charset=utf-8\r\n\r\n{html}\r\n"));
        }
        raw.into_bytes()
    }

    /// The site a message's links point to most stands for its sender:
    /// never a shortener, a click tracker, a social network, a shared
    /// provider, the sender's own domain, nor another brand's site.
    #[test]
    fn the_site_a_message_links_to() {
        let shared = vec!["gmail.com".to_string()];
        let brands: crate::words::Named = vec![("Bank One".into(), vec!["bank-one.example".into()]), ("Mutual One".into(), vec!["mutual-one.example".into(), "la-mutual-one.example".into()])];
        let html = r#"<p><a href="https://www.la-mutual-one.example/contracts">Your contract</a> <a href='https://la-mutual-one.example/help'>help</a>
            <a class="x" href="https://bit.ly/abc">short</a> <a href="https://click.list-manage.com/t?u=1">tracked</a> <a href="https://bit.ly/def">short</a> <a href="https://bit.ly/ghi">short</a>
            <a href="https://www.facebook.com/x">f</a><a href="https://www.facebook.com/y">f</a><a href="https://www.facebook.com/z">f</a>
            <a href="https://info.mutual-one.example/unsubscribe">unsubscribe</a><a href="https://info.mutual-one.example/view">view</a><a href="https://info.mutual-one.example/v2">view</a>
            <a href="mailto:help@la-mutual-one.example">mail</a><a href="https://gmail.com/">g</a></p>"#;
        let raw = message(html, "");
        // Its own brand's other domain: allowed (the same brand).
        assert_eq!(linked_domain(&raw, "news@info.mutual-one.example", &shared, &brands).as_deref(), Some("la-mutual-one.example"));
        // Another brand's site: never, however many links point there.
        let html = r#"<a href="https://www.bank-one.example/login">1</a><a href="https://www.bank-one.example/login">2</a><a href="https://secure-check.example/x">3</a>"#;
        assert_eq!(linked_domain(&message(html, ""), "alerts@secure-check-mail.example", &shared, &brands).as_deref(), Some("secure-check.example"));
        // A text message's addresses.
        let raw = message("", "Your tax return: https://www.tax-portal.example/account (or https://tax-portal.example/help). Follow us https://twitter.com/x");
        assert_eq!(linked_domain(&raw, "ne-pas-repondre@dgx.finance.gov.example", &shared, &brands).as_deref(), Some("tax-portal.example"));
        // Nothing but trackers: none.
        assert_eq!(linked_domain(&message(r#"<a href="https://bit.ly/a">a</a>"#, ""), "x@shop.example", &shared, &brands), None);
    }

    /// A mailing service that sends every link of the HTML through its
    /// click tracker: the text's addresses stand in. A site of the sender's
    /// own name ("qa-site" in `qa-site.email` and `qa-site.example`) comes
    /// first and is the same brand, even when the brands list names it.
    #[test]
    fn the_text_s_links_and_the_sender_s_own_name() {
        let shared = vec!["gmail.com".to_string()];
        let brands: crate::words::Named = vec![("QA Site".into(), vec!["qa-site.example".into()])];
        let raw = "From: QA <do-not-reply@qa-site.email>\r\nTo: you@example.org\r\nSubject: 1 new item\r\nMIME-Version: 1.0\r\nContent-Type: multipart/alternative; boundary=\"b1\"\r\n\r\n--b1\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nSee all: https://qa-network.example/users/1?tab=inbox\r\nContact: https://qa-network.example/contact\r\nPrivacy: https://qa-site.example/legal/privacy\r\n\r\n--b1\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<a href=\"https://u1.ct.sendgrid.net/ls/click?upn=a\">all</a><a href=\"https://u1.ct.sendgrid.net/ls/click?upn=b\">privacy</a>\r\n\r\n--b1--\r\n";
        assert_eq!(linked_domain(raw.as_bytes(), "do-not-reply@qa-site.email", &shared, &brands).as_deref(), Some("qa-site.example"), "its own name, before a site linked twice");
        // Without a site of its name: the most frequent of the text's.
        let raw = raw.replace("qa-site.example", "qa-legal.example");
        assert_eq!(linked_domain(raw.as_bytes(), "do-not-reply@qa-site.email", &shared, &brands).as_deref(), Some("qa-network.example"));
        assert!(same_name("qa-site.example", "qa-site.email") && !same_name("abc.example", "abc.email") && !same_name("qa-site.example", "qa-sites.email"));
    }

    /// When neither the host nor the registrable domain gave an icon, the
    /// links' site is asked once, kept per sender's domain, and its icon shown.
    #[test]
    fn the_links_site_stands_in_once_chosen() {
        let root = std::env::temp_dir().join(format!("sioul-faces-links-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("faces");
        std::fs::create_dir_all(&folder).unwrap();
        let faces = Faces { folder: folder.clone(), ..Faces::default() };
        let who = "news@info.mutual-one.example";
        assert_eq!(faces.wanted(who), Some(Wanted::Icon("info.mutual-one.example".into())));
        std::fs::write(none_mark(&folder, "info.mutual-one.example"), b"").unwrap();
        std::fs::write(none_mark(&folder, "mutual-one.example"), b"").unwrap();
        assert_eq!(faces.wanted(who), Some(Wanted::Links("mutual-one.example".into())), "both said none: the links next");
        note_site(&folder, "mutual-one.example", Some("la-mutual-one.example"));
        assert_eq!(faces.wanted(who), Some(Wanted::Icon("la-mutual-one.example".into())));
        assert_eq!(faces.wanted("other@mutual-one.example"), Some(Wanted::Icon("la-mutual-one.example".into())), "kept for the whole domain");
        std::fs::write(folder.join("la-mutual-one.example.ico"), b"\0\0\x01\0").unwrap();
        assert_eq!(faces.wanted(who), None);
        assert!(faces.picture(who).ends_with("/faces/la-mutual-one.example.ico"));
        // Links that named no site: believed a week, nothing asked meanwhile.
        std::fs::write(none_mark(&folder, "plain-shop.example"), b"").unwrap();
        note_site(&folder, "plain-shop.example", None);
        assert_eq!(faces.wanted("a@plain-shop.example"), None);
        assert_eq!(faces.picture("a@plain-shop.example"), "");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A kept icon too large to be shown (an older Sioul kept icon files of
    /// 285 KB) is asked again; when its search finds nothing better, the next
    /// step comes. An icon a week old whose asking again found nothing lately
    /// stays shown, and is not asked again at every round.
    #[test]
    fn an_icon_too_large_is_asked_again() {
        let root = std::env::temp_dir().join(format!("sioul-faces-large-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("faces");
        std::fs::create_dir_all(&folder).unwrap();
        let faces = Faces { folder: folder.clone(), ..Faces::default() };
        std::fs::write(folder.join("big.example.ico"), vec![0u8; LARGEST_SHOWN + 1]).unwrap();
        assert_eq!(faces.wanted("news@big.example"), Some(Wanted::Icon("big.example".into())));
        std::fs::write(none_mark(&folder, "big.example"), b"").unwrap();
        assert_eq!(faces.wanted("news@big.example"), Some(Wanted::Links("big.example".into())), "nothing better found: the next step");

        let old = folder.join("old.example.png");
        std::fs::write(&old, b"\x89PNG").unwrap();
        std::fs::File::options().write(true).open(&old).unwrap().set_modified(std::time::SystemTime::now() - Duration::from_secs(8 * 24 * 3600)).unwrap();
        assert_eq!(faces.wanted("a@old.example"), Some(Wanted::Icon("old.example".into())), "a week old: asked again");
        std::fs::write(none_mark(&folder, "old.example"), b"").unwrap();
        assert_eq!(faces.wanted("a@old.example"), None, "asked in vain lately: not at every round");
        assert!(faces.picture("a@old.example").ends_with("/faces/old.example.png"), "and still shown");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The order: the contact's photo, then Gravatar's picture, then the
    /// domain's icon; what is still to ask, once each; Gravatar switched off
    /// is never asked nor shown.
    #[test]
    fn pictures_come_in_their_order() {
        let root = std::env::temp_dir().join(format!("sioul-faces-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("faces");
        std::fs::create_dir_all(&folder).unwrap();
        let mut faces = Faces { folder: folder.clone(), gravatar: true, shared: vec!["gmail.com".into()], ..Faces::default() };
        faces.photos.insert("ann@example.org".into(), "file:///photos/ann.jpeg".into());
        assert_eq!(faces.picture("Ann@Example.org"), "file:///photos/ann.jpeg");
        assert_eq!(faces.wanted("ann@example.org"), None, "a contact's photo needs nothing");

        let bob = gravatar_hash("bob@example.org");
        assert_eq!(faces.picture("bob@example.org"), "");
        assert_eq!(faces.wanted("bob@example.org"), Some(Wanted::Gravatar(bob.clone())));
        // Gravatar has none: the domain's icon is asked next, then shown.
        std::fs::write(none_mark(&folder, &bob), b"").unwrap();
        assert_eq!(faces.wanted("bob@example.org"), Some(Wanted::Icon("example.org".into())));
        std::fs::write(folder.join("example.org.png"), b"\x89PNG").unwrap();
        assert_eq!(faces.wanted("bob@example.org"), None);
        assert!(faces.picture("bob@example.org").ends_with("/faces/example.org.png"));
        // Gravatar's picture comes before the icon.
        std::fs::write(folder.join(format!("{bob}.jpg")), b"\xff\xd8").unwrap();
        assert!(faces.picture("bob@example.org").ends_with(&format!("/faces/{bob}.jpg")));
        // Switched off: never asked, never shown.
        faces.gravatar = false;
        assert!(faces.picture("bob@example.org").ends_with("/faces/example.org.png"));
        assert_eq!(faces.wanted("carol@gmail.com"), None, "a shared provider's address: nothing to ask once Gravatar is off");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Every sender's site is asked for its icon, a stranger's too (the
    /// owner's word of 10 December: an icon at a domain's root tells nothing
    /// of the mail): a one-to-one stranger, a newsletter, a no-reply address.
    /// Its own host first, then its registrable domain when the host has
    /// none; each asked once a week, whoever of it wrote, and never of
    /// a provider millions share. Gravatar is asked as its switch says.
    #[test]
    fn every_sender_s_site_is_asked_once_per_domain() {
        let root = std::env::temp_dir().join(format!("sioul-faces-stranger-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("faces")).unwrap();
        let faces = Faces { folder: root.join("faces"), gravatar: false, shared: vec!["gmail.com".into()], ..Faces::default() };
        for (address, host, what) in [("jane@studio.example.net", "studio.example.net", "a stranger writing to you alone"), ("news@letters.example.net", "letters.example.net", "a newsletter"), ("no-reply@example.net", "example.net", "a no-reply address")] {
            assert_eq!(faces.wanted(address), Some(Wanted::Icon(host.into())), "{what}: its own host's icon first");
        }
        // A host with no icon: its registrable domain is asked next, and shown.
        std::fs::write(none_mark(&faces.folder, "letters.example.net"), b"").unwrap();
        assert_eq!(faces.wanted("news@letters.example.net"), Some(Wanted::Icon("example.net".into())), "the main domain when the subdomain has none");
        assert_eq!(faces.wanted("someone@gmail.com"), None, "a shared provider: never its icon");
        std::fs::write(root.join("faces").join("example.net.ico"), b"\0\0\x01\0").unwrap();
        assert_eq!(faces.wanted("other@example.net"), None, "kept for the week: asked once for the whole domain");
        assert!(faces.picture("no-reply@example.net").ends_with("/faces/example.net.ico"));
        // Gravatar first, as its switch says; its "none" lets the icon come next.
        let faces = Faces { gravatar: true, ..faces };
        let hash = gravatar_hash("jane@studio.example.org");
        assert_eq!(faces.wanted("jane@studio.example.org"), Some(Wanted::Gravatar(hash.clone())));
        std::fs::write(none_mark(&faces.folder, &hash), b"").unwrap();
        assert_eq!(faces.wanted("jane@studio.example.org"), Some(Wanted::Icon("studio.example.org".into())));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// On a sealed profile the pictures are sealed with it, names and all,
    /// and reach the window as their bytes: no file in clear for Qt to read
    /// (review of 10 December, F5).
    #[test]
    fn a_sealed_profile_s_pictures_stay_sealed() {
        let base = std::env::temp_dir().join(format!("sioul-faces-sealed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let store = Arc::new(crate::sealed::Store::create(&crate::sealed::Folders::under(&base.join("sealed")), &crate::sealed::RootKey::test(), crate::sealed::Options::default()).unwrap());
        let mounted = crate::sealed::files::mount(store);
        let folder = base.join("sealed").join("cache").join("faces");
        let mut faces = Faces { folder: folder.clone(), gravatar: true, ..Faces::default() };
        let bob = gravatar_hash("bob@example.org");
        crate::files::write(folder.join(format!("{bob}.jpg")), b"\xff\xd8\xff").unwrap();
        crate::files::write(folder.join("example.org.png"), b"\x89PNG").unwrap();
        assert!(crate::files::is_sealed(&folder.join(format!("{bob}.jpg"))));
        assert_eq!(faces.picture("bob@example.org"), "data:image/jpeg;base64,/9j/");
        faces.gravatar = false;
        assert_eq!(faces.picture("bob@example.org"), "data:image/png;base64,iVBORw==");
        // A picture too large to be shown lets the next one show.
        crate::files::write(folder.join("mail.big.example.ico"), vec![0u8; LARGEST_SHOWN + 1]).unwrap();
        crate::files::write(folder.join("big.example.png"), b"\x89PNG").unwrap();
        assert_eq!(faces.picture("x@mail.big.example"), "data:image/png;base64,iVBORw==");
        assert!(!folder.join("example.org.png").exists() && !folder.join(format!("{bob}.jpg")).exists(), "no file of that name in clear");
        fn names(dir: &Path, out: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                out.push(entry.file_name().to_string_lossy().into_owned());
                names(&entry.path(), out);
            }
        }
        let mut on_disk = Vec::new();
        names(&base, &mut on_disk);
        assert!(!on_disk.iter().any(|n| n.contains("example.org") || n.contains(&bob)), "neither the domain nor the hash in a name on disk: {on_disk:?}");
        drop(mounted);
        let _ = std::fs::remove_dir_all(&base);
    }
}
