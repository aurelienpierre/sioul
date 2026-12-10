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
//! A site's icon is asked of the root of the sender's registrable domain
//! (`https://<domain>/`), once a week per domain, whoever wrote: nothing of
//! a message is in the request, neither the address nor when it came, so the
//! site learns nothing of the mail. Spam, forged and hostile mail, and mail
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
const KINDS: [&str; 6] = ["png", "jpg", "gif", "webp", "ico", "svg"];

/// The largest picture given to the window as its bytes (a sealed profile's).
const LARGEST_SHOWN: usize = 256 * 1024;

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
pub fn icon_domain(address: &str, shared: &[String]) -> Option<String> {
    icon_domains(address, shared).pop()
}

/// The sites asked for an address's icon, in order: its own host first
/// (`notifications.example.com`, "www." left out), then its registrable
/// domain (`example.com`) when the host has none; one name when both are the
/// same. None for a shared provider's domain, nor for an address without one.
pub fn icon_domains(address: &str, shared: &[String]) -> Vec<String> {
    let Some(host) = normal(address).rsplit_once('@').map(|(_, d)| d.trim_end_matches('.').to_string()) else {
        return Vec::new();
    };
    let host = host.strip_prefix("www.").unwrap_or(&host).to_string();
    let domain = crate::spam::tokenize::registrable(&host);
    let plain = |d: &str| !d.is_empty() && d.contains('.') && d.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    if !plain(&domain) || !plain(&host) || shared.iter().any(|s| s.eq_ignore_ascii_case(&domain)) {
        return Vec::new();
    }
    if host == domain { vec![domain] } else { vec![host, domain] }
}

/// What is still to ask for an address, in the order pictures are chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wanted {
    /// Its picture on Gravatar, by its hash.
    Gravatar(String),
    /// Its domain's icon, asked of `https://<domain>/`, once a week per domain.
    Icon(String),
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
    /// The pictures of a sealed profile as `data:` URLs, by file, read once.
    pub shown: Arc<Mutex<BTreeMap<PathBuf, String>>>,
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
        Faces { photos, numbers, folder: folder(), gravatar, shared, shown: Arc::default() }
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
        if self.gravatar
            && let Some(kept) = kept(&self.folder, &gravatar_hash(&address))
        {
            return self.url_of(&kept);
        }
        icon_domains(&address, &self.shared).iter().find_map(|d| kept(&self.folder, d)).map(|p| self.url_of(&p)).unwrap_or_default()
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
        for domain in icon_domains(&address, &self.shared) {
            match kept(&self.folder, &domain) {
                Some(path) if !older_than(&path, ICON_FRESH) => return None,
                Some(_) => return Some(Wanted::Icon(domain)),
                None if !said_none(&self.folder, &domain) => return Some(Wanted::Icon(domain)),
                None => {}
            }
        }
        None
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
        "svg" => "image/svg+xml",
        _ => "image/png",
    };
    format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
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
    // ".none2" since 10 December 2026: the icons' search then learned to follow a
    // refusing page's redirects and to try a sender's own host first, so every
    // "none" written before (".none") is asked again, once.
    folder.join(format!("{name}.none2"))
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

    /// A provider millions share gives no icon; a company's own domain does, by its registrable part.
    #[test]
    fn a_domain_s_icon_only_for_its_own_people() {
        let shared = vec!["gmail.com".to_string(), "orange.fr".to_string()];
        assert_eq!(icon_domain("jane@gmail.com", &shared), None);
        assert_eq!(icon_domain("Jane@Orange.FR", &shared), None);
        assert_eq!(icon_domain("billing@mail.example.org", &shared).as_deref(), Some("example.org"));
        assert_eq!(icon_domain("x@impots.gouv.fr", &shared).as_deref(), Some("impots.gouv.fr"));
        assert_eq!(icon_domain("nobody", &shared), None);
        assert_eq!(icon_domain("x@localhost", &shared), None);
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
