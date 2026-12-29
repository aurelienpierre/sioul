// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Private lists beside the repository's (docs/extensions.md, "Private
//! lists"): a list of extensions that the repository's list does not hold (a
//! shop's own, say), read from an address the person pasted and trusted on
//! this device, apart from every other list. Only the decisions live here,
//! with no network: which offers of a list may stand (ids are unique across
//! lists), where a list's files may come from, and how a list is named.
//!
//! - **Ids are unique across lists.** An id names a keyring entry, the UIDs
//!   of the events an extension writes and the marks of its cards: two lists
//!   offering one id would share them. A private list's entry whose id the
//!   repository's list offers, an earlier trusted list offers, or another
//!   list installed here, is left out with its reason; an entry of the
//!   repository's list whose id is installed here from a private list waits.
//! - **A list's files come from its own host** (or sit beside a list kept on
//!   this device), each checked against its SHA-256 as the repository's are.
//! - **Its serial is its own** (`state::State::accept_from`): `LOWEST_SERIAL`
//!   binds the repository's list alone.

use super::manifest::Offer;
use super::origin;
use super::state::State;
use std::collections::BTreeSet;

/// Why an offer of a private list does not stand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeftOut {
    /// The repository's list offers its id.
    Repository,
    /// The repository's list has not been read yet: no id is known to be
    /// free, so nothing new is taken (installed ones stand).
    RepositoryUnread,
    /// An earlier trusted list (its address) offers its id.
    Earlier(String),
    /// It is installed here from another list (its address, "" the repository's).
    InstalledFrom(String),
    /// Its file is not on the list's own host.
    FileElsewhere,
}

impl std::fmt::Display for LeftOut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Repository => write!(f, "its id is one the repository's list offers"),
            Self::RepositoryUnread => write!(f, "the repository's list has not been read yet"),
            Self::Earlier(list) => write!(f, "its id is one another private list offers ({})", host_of(list)),
            Self::InstalledFrom(list) if list.is_empty() => write!(f, "its id is installed here from the repository's list"),
            Self::InstalledFrom(list) => write!(f, "its id is installed here from another private list ({})", host_of(list)),
            Self::FileElsewhere => write!(f, "its file is not on the list's own host"),
        }
    }
}

/// The offers of the private list `list` that stand, and those left out
/// with why. `claimed`: the ids the repository's list offers (as last read
/// or accepted here), None while they are not known: then only what is
/// installed here from this very list stands (R-RL-9); `earlier`: the ids
/// the private lists trusted before this one offer (each with its list), in
/// their order; `state`: what is installed here, and from which list.
pub fn standing<'a>(list: &str, offers: &'a [Offer], claimed: Option<&BTreeSet<String>>, earlier: &[(String, String)], state: &State) -> (Vec<&'a Offer>, Vec<(String, LeftOut)>) {
    let list = list.trim();
    let mut stand = Vec::new();
    let mut out = Vec::new();
    for offer in offers {
        let installed_elsewhere = state.get(&offer.id).filter(|i| i.list != list).map(|i| i.list.clone());
        let ours = state.get(&offer.id).is_some_and(|i| i.list == list);
        let why = if claimed.is_some_and(|c| c.contains(&offer.id)) {
            Some(LeftOut::Repository)
        } else if claimed.is_none() && !ours {
            Some(LeftOut::RepositoryUnread)
        } else if let Some((_, other)) = earlier.iter().find(|(id, other)| *id == offer.id && other != list) {
            Some(LeftOut::Earlier(other.clone()))
        } else if let Some(other) = installed_elsewhere {
            Some(LeftOut::InstalledFrom(other))
        } else if !file_allowed(list, &super::manifest::file_address(list, &offer.file)) {
            Some(LeftOut::FileElsewhere)
        } else {
            None
        };
        match why {
            Some(why) => out.push((offer.id.clone(), why)),
            None => stand.push(offer),
        }
    }
    (stand, out)
}

/// The private list an offer of the repository's list waits for: its id is
/// installed here from that list (its address). None: it stands.
pub fn waits_for(state: &State, id: &str) -> Option<String> {
    state.get(id).filter(|i| !i.list.is_empty()).map(|i| i.list.clone())
}

/// Whether a private list's file may be fetched from `file`: on the list's
/// own host, over `https` (a list on this device: a file on this device).
pub fn file_allowed(list: &str, file: &str) -> bool {
    if origin::is_local(list) {
        return origin::is_local(file);
    }
    match (origin::https_host(list), origin::https_host(file)) {
        (Some(own), Some(host)) => own == host,
        _ => false,
    }
}

/// How a list is named to the person: its host ("shop.example.org"), or its
/// address when it has none (a file on this device).
pub fn host_of(address: &str) -> String {
    origin::https_host(address.trim()).unwrap_or_else(|| address.trim().to_string())
}

/// Why an address cannot be a private list, before anything is read: the
/// repository's own (it is read already), a plain `http` one or one with a
/// user or another port, an empty one. None: it may be read.
pub fn refused(address: &str) -> Option<&'static str> {
    let address = address.trim();
    if address.is_empty() {
        return Some("empty");
    }
    if origin::is_repository(address) {
        return Some("repository");
    }
    if !origin::is_local(address) && origin::https_host(address).is_none() {
        return Some("not-https");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extensions::manifest::{self, Offer};
    use crate::extensions::state::Installed;

    const SHOP: &str = "https://shop.example.org/sioul/0123456789abcdef0123456789abcdef/manifest.toml";

    fn offer(id: &str, file: &str) -> Offer {
        Offer { id: id.into(), file: file.into(), ..manifest::parse(manifest::SAMPLE).unwrap().offers.remove(0) }
    }

    /// An id is one list's: one the repository's list offers, one an earlier
    /// private list offers, one installed here from another list is left out
    /// with its reason; the others stand.
    #[test]
    fn an_id_stands_in_one_list_alone() {
        let offers = vec![offer("gift-cards", "gift-cards.wasm"), offer("planity", "planity.wasm"), offer("passes", "passes.wasm"), offer("timetable", "timetable.wasm")];
        let claimed: BTreeSet<String> = ["planity".to_string()].into();
        let earlier = vec![("passes".to_string(), "https://studio.example.org/list.toml".to_string())];
        let mut state = State::default();
        state.extensions.push(Installed::new(offer("timetable", "x.wasm")));
        let (stand, out) = standing(SHOP, &offers, Some(&claimed), &earlier, &state);
        assert_eq!(stand.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(), vec!["gift-cards"]);
        assert_eq!(out, vec![("planity".into(), LeftOut::Repository), ("passes".into(), LeftOut::Earlier("https://studio.example.org/list.toml".into())), ("timetable".into(), LeftOut::InstalledFrom(String::new()))]);
        assert_eq!(out[1].1.to_string(), "its id is one another private list offers (studio.example.org)");
        // Installed from this very list: it stands.
        let mut ours = State::default();
        ours.extensions.push(Installed::from_list(offer("gift-cards", "gift-cards.wasm"), SHOP));
        let (stand, out) = standing(SHOP, &offers[..1], Some(&BTreeSet::new()), &[], &ours);
        assert_eq!((stand.len(), out.len()), (1, 0));
        // The repository's entry of that id waits for the private list.
        assert_eq!(waits_for(&ours, "gift-cards").as_deref(), Some(SHOP));
        assert_eq!(waits_for(&state, "timetable"), None, "installed from the repository's: it stands");
    }

    /// While the repository's list has not been read (offline at start, its
    /// server down), no id is known to be free: a private list offers
    /// nothing new, and what is installed here from it keeps standing
    /// (review R-RL-9).
    #[test]
    fn a_private_list_offers_nothing_new_while_the_repository_s_list_is_unread() {
        let offers = vec![offer("gift-cards", "gift-cards.wasm"), offer("planity", "planity.wasm")];
        let mut ours = State::default();
        ours.extensions.push(Installed::from_list(offer("gift-cards", "gift-cards.wasm"), SHOP));
        let (stand, out) = standing(SHOP, &offers, None, &[], &ours);
        assert_eq!(stand.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(), vec!["gift-cards"]);
        assert_eq!(out, vec![("planity".into(), LeftOut::RepositoryUnread)]);
        assert_eq!(out[0].1.to_string(), "the repository's list has not been read yet");
    }

    /// A private list's files come from its own host: beside it, or at an
    /// address on that host; elsewhere (GitHub, another host, plain http) left out.
    #[test]
    fn a_private_list_s_files_come_from_its_own_host() {
        assert!(file_allowed(SHOP, &manifest::file_address(SHOP, "gift-cards-0.1.0.wasm")));
        assert!(file_allowed(SHOP, "https://shop.example.org/elsewhere/x.wasm"));
        assert!(!file_allowed(SHOP, "https://github.com/x/releases/download/x.wasm"));
        assert!(!file_allowed(SHOP, "https://shop.example.org.example.net/x.wasm"));
        assert!(!file_allowed(SHOP, "http://shop.example.org/x.wasm"));
        let offers = [offer("gift-cards", "https://cdn.example.net/x.wasm")];
        let (stand, out) = standing(SHOP, &offers, Some(&BTreeSet::new()), &[], &State::default());
        assert!(stand.is_empty() && out == vec![("gift-cards".into(), LeftOut::FileElsewhere)]);
        let here = if cfg!(windows) { r"C:\lists\manifest.toml" } else { "/home/x/lists/manifest.toml" };
        assert!(file_allowed(here, &manifest::file_address(here, "x.wasm")));
        assert!(!file_allowed(here, "https://shop.example.org/x.wasm"));
    }

    /// A list is named by its host; an address that cannot be a private list
    /// is refused before anything is read.
    #[test]
    fn a_list_is_named_by_its_host_and_checked_before_it_is_read() {
        assert_eq!(host_of(SHOP), "shop.example.org");
        assert_eq!(refused(SHOP), None);
        assert_eq!(refused("  "), Some("empty"));
        assert_eq!(refused(crate::config::EXTENSIONS_MANIFEST), Some("repository"));
        assert_eq!(refused("http://shop.example.org/l.toml"), Some("not-https"));
        assert_eq!(refused("https://user@shop.example.org/l.toml"), Some("not-https"));
        assert_eq!(refused("https://shop.example.org:8443/l.toml"), Some("not-https"));
    }
}
