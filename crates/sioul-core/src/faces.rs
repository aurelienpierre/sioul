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
//! about. What comes from the web is kept in the cache folder: a Gravatar
//! picture a month, a "none there" a week, a site's icon a week
//! (`sioul_sync::favicon::FRESH`). This module only reads what is kept and
//! says what is missing; the window's side fetches it, off its thread, over
//! the networks Mail's settings allow.

use crate::files::Probe as _;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A Gravatar picture is asked again after this long.
pub const PICTURE_FRESH: Duration = Duration::from_secs(30 * 24 * 3600);
/// "None there" (Gravatar's 404, a site without an icon) is believed this long.
pub const NONE_FRESH: Duration = Duration::from_secs(7 * 24 * 3600);
/// A site's icon is asked again after this long (`sioul_sync::favicon::FRESH`).
pub const ICON_FRESH: Duration = Duration::from_secs(7 * 24 * 3600);
/// The kinds of picture kept, by file extension.
const KINDS: [&str; 6] = ["png", "jpg", "gif", "webp", "ico", "svg"];

/// Where Gravatar's pictures and the "none there" marks are kept.
pub fn folder() -> PathBuf {
    crate::config::cache_dir().join("faces")
}

/// Where sites' icons are kept, by host: the list of sites' own (`sites.rs`).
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
    let domain = normal(address).rsplit_once('@').map(|(_, d)| d.trim_end_matches('.').to_string())?;
    let domain = crate::spam::tokenize::registrable(&domain);
    let plain = !domain.is_empty() && domain.contains('.') && domain.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    (plain && !shared.iter().any(|s| s.eq_ignore_ascii_case(&domain))).then_some(domain)
}

/// What is still to ask for an address, in the order pictures are chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wanted {
    /// Its picture on Gravatar, by its hash.
    Gravatar(String),
    /// Its domain's icon, asked of `https://<domain>/`.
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
    pub folder: PathBuf,
    pub icons: PathBuf,
    /// Gravatar asked (Mail's switch).
    pub gravatar: bool,
    /// The mail providers millions share (`words::BrandWords::shared`).
    pub shared: Vec<String>,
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
        Faces { photos, numbers, folder: folder(), icons: icons_folder(), gravatar, shared }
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
            return crate::notes::file_url(&kept);
        }
        icon_domain(&address, &self.shared).and_then(|d| kept(&self.icons, &d)).map(|p| crate::notes::file_url(&p)).unwrap_or_default()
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
        let domain = icon_domain(&address, &self.shared)?;
        let fresh = kept(&self.icons, &domain).is_some_and(|p| !older_than(&p, ICON_FRESH));
        (!fresh && !said_none(&self.folder, &domain)).then_some(Wanted::Icon(domain))
    }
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
    folder.join(format!("{name}.none"))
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
        let (folder, icons) = (root.join("faces"), root.join("favicons"));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir_all(&icons).unwrap();
        let mut faces = Faces { photos: BTreeMap::new(), numbers: BTreeMap::new(), folder: folder.clone(), icons: icons.clone(), gravatar: true, shared: vec!["gmail.com".into()] };
        faces.photos.insert("ann@example.org".into(), "file:///photos/ann.jpeg".into());
        assert_eq!(faces.picture("Ann@Example.org"), "file:///photos/ann.jpeg");
        assert_eq!(faces.wanted("ann@example.org"), None, "a contact's photo needs nothing");

        let bob = gravatar_hash("bob@example.org");
        assert_eq!(faces.picture("bob@example.org"), "");
        assert_eq!(faces.wanted("bob@example.org"), Some(Wanted::Gravatar(bob.clone())));
        // Gravatar has none: the domain's icon is asked next, then shown.
        std::fs::write(none_mark(&folder, &bob), b"").unwrap();
        assert_eq!(faces.wanted("bob@example.org"), Some(Wanted::Icon("example.org".into())));
        std::fs::write(icons.join("example.org.png"), b"\x89PNG").unwrap();
        assert_eq!(faces.wanted("bob@example.org"), None);
        assert!(faces.picture("bob@example.org").ends_with("/favicons/example.org.png"));
        // Gravatar's picture comes before the icon.
        std::fs::write(folder.join(format!("{bob}.jpg")), b"\xff\xd8").unwrap();
        assert!(faces.picture("bob@example.org").ends_with(&format!("/faces/{bob}.jpg")));
        // Switched off: never asked, never shown.
        faces.gravatar = false;
        assert!(faces.picture("bob@example.org").ends_with("/favicons/example.org.png"));
        assert_eq!(faces.wanted("carol@gmail.com"), None, "a shared provider's address: nothing to ask once Gravatar is off");
        let _ = std::fs::remove_dir_all(&root);
    }
}
