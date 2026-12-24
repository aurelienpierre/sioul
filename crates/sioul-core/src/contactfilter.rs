// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The Contacts page's filters, combined (wave D, 18 November 2026): by
//! address book (one, several or all), by group (several, or in none: a card
//! in any one of those ticked stays, as categories never exclude each other,
//! the owner's rule of 22 December 2026), whether a
//! card has or lacks a phone number, an e-mail address, a postal address or a
//! title (`contacts::has_title`), and its name containing a text (the search
//! field: the name, the organisation, the addresses and numbers, as
//! `contacts::search` reads them). Decided here, tested here; the page only
//! draws. Kept on this device, `$XDG_STATE_HOME/sioul/contacts-view.toml`, as
//! the other pages keep their view: never shared, an older Sioul ignores it.
//!
//! An address book filters what is shown, nothing more: who may reach you is
//! decided by a card's groups (porch.rs), never by its book (but for the
//! trust a book someone else can write needs, `addressbooks::groups_count`).

use crate::contacts::{self, Contact};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Has, lacks, or either.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Want {
    #[default]
    Any,
    Has,
    Lacks,
}

impl Want {
    fn is_any(&self) -> bool {
        *self == Want::Any
    }

    /// Whether a card with (`has`) or without it stays.
    fn keeps(self, has: bool) -> bool {
        match self {
            Want::Any => true,
            Want::Has => has,
            Want::Lacks => !has,
        }
    }
}

/// The filters, as chosen on this device.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Filter {
    /// The address books shown, by place ("account/id"); none: all of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub books: Vec<String>,
    /// The groups shown (categories, as written): a card in any one of them
    /// stays; none named and not `ungrouped`: any card.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<String>,
    /// The one group a Sioul before 0.6.0 kept here: read into `groups`
    /// (`fitted`, `load`), never written again.
    #[serde(default, skip_serializing)]
    pub group: String,
    /// The cards in no group stay too (alone: only them).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ungrouped: bool,
    #[serde(default, skip_serializing_if = "Want::is_any")]
    pub phone: Want,
    #[serde(default, skip_serializing_if = "Want::is_any")]
    pub email: Want,
    #[serde(default, skip_serializing_if = "Want::is_any")]
    pub address: Want,
    #[serde(default, skip_serializing_if = "Want::is_any")]
    pub title: Want,
    /// What the search field holds: for this run of the window only, never
    /// written to disk (review F23: the last name looked for is no one's business).
    #[serde(default, skip_serializing)]
    pub name: String,
    /// The list's order: "" or "name", by name; "changed", the card changed
    /// last first (REV), cards that say no date last.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sort: String,
    /// The order reversed (by name: Z to A; by change: the oldest first, the undated still last).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reverse: bool,
}

impl Filter {
    /// `$XDG_STATE_HOME/sioul/contacts-view.toml`.
    pub fn default_path() -> PathBuf {
        crate::config::state_dir().join("contacts-view.toml")
    }

    /// As kept on this device; nothing kept, or unreadable: no filter.
    pub fn load(path: &Path) -> Filter {
        let mut kept: Filter = crate::files::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
        kept.name.clear();
        kept.take_old_group();
        kept
    }

    /// The one `group` of a Sioul before 0.6.0, or of a page that still says
    /// one, moved into `groups`.
    pub fn take_old_group(&mut self) {
        let old = std::mem::take(&mut self.group);
        let key = contacts::category_key(&old);
        if !key.is_empty() && !self.groups.iter().any(|g| contacts::category_key(g) == key) {
            self.groups.push(old);
        }
    }

    /// Kept, the search left out, only when it changed: written beside, then moved in.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        // Never over a file that does not read: what it holds would be lost (the audit of 24 December 2026).
        crate::filelock::writable_over::<Filter>(path, crate::filelock::Form::Toml)?;
        if Filter::load(path) == (Filter { name: String::new(), ..self.clone() }) {
            return Ok(());
        }
        if let Some(dir) = path.parent() {
            crate::files::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let text = toml::to_string(self).map_err(|e| e.to_string())?;
        crate::filelock::replace(path, text.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Fitted to what exists now: books gone dropped (none left, all shown),
    /// groups no card has any more dropped (none left, all shown, as the
    /// page's group filter fell back to all), each group's spelling the one
    /// in use, each once.
    pub fn fitted(&self, places: &[String], groups: &[String]) -> Filter {
        let mut fitted = self.clone();
        fitted.take_old_group();
        fitted.books.retain(|b| places.contains(b));
        fitted.books.dedup();
        let mut kept: Vec<String> = Vec::new();
        for wanted in fitted.groups.iter().map(|g| contacts::category_key(g)).filter(|k| !k.is_empty()) {
            if let Some(found) = groups.iter().find(|g| contacts::category_key(g) == wanted)
                && !kept.contains(found)
            {
                kept.push(found.clone());
            }
        }
        fitted.groups = kept;
        fitted
    }

    /// Whether anything but the search narrows the list.
    pub fn narrows(&self) -> bool {
        self.narrows_by_group() || self.narrows_beyond_groups()
    }

    /// Whether the groups narrow the list (some named, or in none).
    pub fn narrows_by_group(&self) -> bool {
        !self.groups.is_empty() || !self.group.is_empty() || self.ungrouped
    }

    /// Whether anything but the search and the groups narrows the list.
    pub fn narrows_beyond_groups(&self) -> bool {
        !self.books.is_empty() || [self.phone, self.email, self.address, self.title].iter().any(|w| !w.is_any())
    }

    /// Whether a card's groups keep it: in any one of those named, or in none
    /// while `ungrouped` (several ticked never exclude each other).
    fn keeps_by_group(&self, contact: &Contact) -> bool {
        if !self.narrows_by_group() {
            return true;
        }
        (self.ungrouped && contact.categories.is_empty())
            || self.groups.iter().chain(std::iter::once(&self.group)).any(|g| !g.trim().is_empty() && contacts::in_category(contact, g))
    }

    /// Whether a card stays.
    pub fn keeps(&self, contact: &Contact) -> bool {
        (self.books.is_empty() || self.books.contains(&contact.place))
            && self.keeps_by_group(contact)
            && self.phone.keeps(!contact.phones.is_empty())
            && self.email.keeps(!contact.emails.is_empty())
            && self.address.keeps(!contact.addresses.is_empty())
            && self.title.keeps(contacts::has_title(contact))
    }

    /// The cards that stay, in the order chosen (`sort`, `reverse`): by name
    /// as the cards come (sorted by name), or by their last change.
    pub fn apply<'a>(&self, all: &'a [Contact]) -> Vec<&'a Contact> {
        let mut kept: Vec<&Contact> = contacts::search(all, &self.name).into_iter().filter(|c| self.keeps(c)).collect();
        if self.sort == "changed" {
            let (mut dated, undated): (Vec<&Contact>, Vec<&Contact>) = kept.into_iter().partition(|c| !contacts::changed_key(&c.changed).is_empty());
            dated.sort_by_key(|c| std::cmp::Reverse(contacts::changed_key(&c.changed)));
            if self.reverse {
                dated.reverse();
            }
            dated.extend(undated);
            kept = dated;
        } else if self.reverse {
            kept.reverse();
        }
        kept
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contacts::Labeled;

    fn card(name: &str, place: &str, groups: &[&str], phone: bool, email: bool, address: bool, prefix: &str) -> Contact {
        let one = |on: bool, value: &str| if on { vec![Labeled { label: String::new(), value: value.into() }] } else { Vec::new() };
        Contact {
            key: format!("/{place}/{name}.vcf"),
            name: name.into(),
            place: place.into(),
            categories: groups.iter().map(|g| g.to_string()).collect(),
            phones: one(phone, "+33 1 99 00 00 00"),
            emails: one(email, "someone@example.org"),
            addresses: one(address, "1 rue de l'Exemple\n69000 Lyon"),
            prefix: prefix.into(),
            ..Contact::default()
        }
    }

    fn names(filter: &Filter, all: &[Contact]) -> Vec<String> {
        filter.apply(all).into_iter().map(|c| c.name.clone()).collect()
    }

    /// By name as the cards come, reversed Z to A; by their last change (REV, in
    /// either of its forms), the newest first, a card without REV last, reversed
    /// the oldest first with the undated still last; kept on this device as chosen.
    #[test]
    fn the_order_by_name_or_by_last_change() {
        let stamped = |name: &str, rev: &str| Contact { changed: rev.into(), ..card(name, "local/home", &[], false, false, false, "") };
        let all = [stamped("Ada", "20261001T120000Z"), stamped("Bea", ""), stamped("Cleo", "2026-12-03T08:00:00Z"), stamped("Dan", "20250101T000000Z")];
        let by = |sort: &str, reverse: bool| names(&Filter { sort: sort.into(), reverse, ..Filter::default() }, &all);
        assert_eq!(by("", false), ["Ada", "Bea", "Cleo", "Dan"]);
        assert_eq!(by("name", true), ["Dan", "Cleo", "Bea", "Ada"]);
        assert_eq!(by("changed", false), ["Cleo", "Ada", "Dan", "Bea"], "newest first, the undated last");
        assert_eq!(by("changed", true), ["Dan", "Ada", "Cleo", "Bea"], "oldest first, the undated still last");
        assert_eq!(crate::contacts::changed_key("2026-12-03T08:00:00Z"), crate::contacts::changed_key("20261203T080000Z"));
        let dir = std::env::temp_dir().join(format!("sioul-contactfilter-order-{}", std::process::id()));
        let path = dir.join("contacts-view.toml");
        let kept = Filter { sort: "changed".into(), reverse: true, ..Filter::default() };
        kept.save(&path).unwrap();
        assert_eq!(Filter::load(&path), kept, "the order kept on this device");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Each filter alone, then combined: one book or several, a group or
    /// none, has or lacks, the name; what is gone falls back to all.
    #[test]
    fn each_filter_and_their_combinations() {
        let all = [
            card("Mme Jeanne Martin", "cloud/contacts", &["Clients"], true, true, false, ""),
            card("Paul Exemple", "cloud/contacts", &[], true, false, true, ""),
            card("Lou Exemple", "cloud/pro", &["Clients", "Fournisseurs"], false, true, true, "Dr"),
            card("Sam Exemple", "local/home", &["Famille"], false, false, false, ""),
        ];
        let none = Filter::default();
        assert_eq!(names(&none, &all).len(), 4);
        assert!(!none.narrows());
        let f = |change: &dyn Fn(&mut Filter)| {
            let mut filter = Filter::default();
            change(&mut filter);
            names(&filter, &all)
        };
        assert_eq!(f(&|x| x.books = vec!["cloud/contacts".into()]), ["Mme Jeanne Martin", "Paul Exemple"]);
        assert_eq!(f(&|x| x.books = vec!["cloud/pro".into(), "local/home".into()]), ["Lou Exemple", "Sam Exemple"]);
        assert_eq!(f(&|x| x.groups = vec!["clients".into()]), ["Mme Jeanne Martin", "Lou Exemple"], "case aside");
        assert_eq!(f(&|x| x.ungrouped = true), ["Paul Exemple"]);
        // Several groups, or a group and « in none », never exclude each other: a card
        // in any one of them stays (the owner's rule of 22 December 2026).
        assert_eq!(f(&|x| x.groups = vec!["Famille".into(), "Fournisseurs".into()]), ["Lou Exemple", "Sam Exemple"]);
        assert_eq!(
            f(&|x| {
                x.groups = vec!["Famille".into()];
                x.ungrouped = true;
            }),
            ["Paul Exemple", "Sam Exemple"]
        );
        assert_eq!(f(&|x| x.group = "famille".into()), ["Sam Exemple"], "the one group of an older Sioul still read");
        assert_eq!(f(&|x| x.phone = Want::Has), ["Mme Jeanne Martin", "Paul Exemple"]);
        assert_eq!(f(&|x| x.phone = Want::Lacks), ["Lou Exemple", "Sam Exemple"]);
        assert_eq!(f(&|x| x.email = Want::Lacks), ["Paul Exemple", "Sam Exemple"]);
        assert_eq!(f(&|x| x.address = Want::Has), ["Paul Exemple", "Lou Exemple"]);
        assert_eq!(f(&|x| x.title = Want::Has), ["Mme Jeanne Martin", "Lou Exemple"], "at the start of the name, or in its field");
        assert_eq!(f(&|x| x.title = Want::Lacks), ["Paul Exemple", "Sam Exemple"]);
        assert_eq!(f(&|x| x.name = "exemple".into()), ["Paul Exemple", "Lou Exemple", "Sam Exemple"]);
        // Combined: every one must hold.
        assert_eq!(
            f(&|x| {
                x.groups = vec!["Clients".into()];
                x.email = Want::Has;
                x.title = Want::Has;
                x.books = vec!["cloud/pro".into()];
            }),
            ["Lou Exemple"]
        );
        assert_eq!(
            f(&|x| {
                x.phone = Want::Has;
                x.address = Want::Lacks;
                x.name = "jeanne".into();
            }),
            ["Mme Jeanne Martin"]
        );
        assert!(f(&|x| {
            x.ungrouped = true;
            x.phone = Want::Lacks;
        })
        .is_empty());
        // Fitted to what exists: a book gone and a group gone fall back to all.
        let kept = Filter { books: vec!["gone/book".into(), "cloud/pro".into()], groups: vec!["CLIENTS".into(), "Voisins".into(), "clients".into()], ..Filter::default() };
        let fitted = kept.fitted(&["cloud/pro".into(), "cloud/contacts".into()], &["Clients".into()]);
        assert_eq!((fitted.books.clone(), fitted.groups.clone()), (vec!["cloud/pro".to_string()], vec!["Clients".to_string()]), "a group gone dropped, the spelling in use, once");
        let gone = Filter { books: vec!["gone/book".into()], groups: vec!["Voisins".into()], ..Filter::default() }.fitted(&["cloud/pro".into()], &["Clients".into()]);
        assert!(!gone.narrows() && names(&gone, &all).len() == 4);
        // An older Sioul's one group, fitted: moved into the list, with « in none » kept beside it.
        let old = Filter { group: "clients".into(), ungrouped: true, ..Filter::default() }.fitted(&[], &["Clients".into(), "Famille".into()]);
        assert_eq!((old.groups.clone(), old.group.as_str(), old.ungrouped), (vec!["Clients".to_string()], "", true));
    }

    /// Kept on this device, written only when it changed; an unreadable file is no filter.
    #[test]
    fn kept_on_this_device() {
        let dir = std::env::temp_dir().join(format!("sioul-contact-filter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("contacts-view.toml");
        assert_eq!(Filter::load(&path), Filter::default());
        let filter = Filter { books: vec!["cloud/pro".into()], title: Want::Has, phone: Want::Lacks, name: "Martin".into(), ..Filter::default() };
        filter.save(&path).unwrap();
        assert_eq!(Filter::load(&path), Filter { name: String::new(), ..filter.clone() }, "the search is never kept");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("title = \"has\"") && text.contains("phone = \"lacks\"") && !text.contains("email") && !text.contains("Martin"), "{text}");
        // The one group an older Sioul kept is read into the list, and never written again.
        std::fs::write(&path, "group = \"Clients\"\nungrouped = true\n").unwrap();
        let old = Filter::load(&path);
        assert_eq!((old.groups.clone(), old.group.as_str(), old.ungrouped), (vec!["Clients".to_string()], "", true));
        old.save(&path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "group = \"Clients\"\nungrouped = true\n", "read the same: nothing written");
        Filter { phone: Want::Has, ..old }.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("groups = [\"Clients\"]") && !text.contains("group ="), "{text}");
        std::fs::write(&path, "books = 12").unwrap();
        assert_eq!(Filter::load(&path), Filter::default());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
