// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Where postal addresses are, to show contacts on a map. An address is asked
//! once, when you allow it, of OpenStreetMap's geocoder; the answer (or that
//! there is none) is kept here (`$XDG_STATE_HOME/sioul/places.toml`), which
//! travels with the settings to your other devices (sioul-sync's
//! `share::PLACES`), so an address leaves your devices once at most. Until
//! 29 December 2026 each device kept its own in its cache folder
//! (`Places::former_path`): read beside the state folder's until the first
//! save here, which moves what it holds and takes it out.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A point on the map.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub lat: f64,
    pub lon: f64,
}

/// What is known of each address asked: its place, or that none was found.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Places {
    #[serde(default)]
    found: BTreeMap<String, Place>,
    /// Asked, and not found: not asked again. Kept as "missed" since the
    /// services that suggest addresses are asked after Nominatim (8 November
    /// 2026): the addresses Nominatim alone missed, kept as "unknown" before,
    /// are asked once more.
    #[serde(default, rename = "missed")]
    unknown: Vec<String>,
}

/// An address as it is asked and kept: its lines joined, spaces tidied.
pub fn normalize(address: &str) -> String {
    address.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(", ")
}

/// The places' file name, in the state folder (and, before, in the cache folder).
pub const FILE: &str = "places.toml";

impl Places {
    /// `$XDG_STATE_HOME/sioul/places.toml`, shared with your other devices.
    pub fn default_path() -> PathBuf {
        crate::config::state_dir().join(FILE)
    }

    /// Where this device kept its places before they travelled: its cache folder.
    pub fn former_path() -> PathBuf {
        crate::config::cache_dir().join(FILE)
    }

    pub fn load(path: &Path) -> Places {
        crate::files::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    /// This device's places (`load_beside` of its two places). Nothing written.
    pub fn load_here() -> Places {
        Places::load_beside(&Places::default_path(), &Places::former_path())
    }

    /// The places of `path`, with those of `former` (the cache folder's file
    /// from before) that it does not know: a point kept at `path` wins.
    /// Nothing written.
    pub fn load_beside(path: &Path, former: &Path) -> Places {
        let mut places = Places::load(path);
        let before = Places::load(former);
        for (key, place) in before.found {
            places.found.entry(key).or_insert(place);
        }
        for key in before.unknown {
            if !places.found.contains_key(&key) && !places.unknown.contains(&key) {
                places.unknown.push(key);
            }
        }
        places
    }

    /// `change` made to this device's places and written (`change_beside`).
    pub fn change_here(change: impl FnOnce(&mut Places)) -> Result<(), String> {
        Places::change_beside(&Places::default_path(), &Places::former_path(), change)
    }

    /// `change` made to the places at `path` (with what `former` still keeps,
    /// `load_beside`) and written there, under the file's lock, which the
    /// sharing takes too: a place another device's exchange brought meanwhile
    /// stays. Once written, `former` is taken out: all it held is at `path`.
    /// Nothing changed: nothing written.
    pub fn change_beside(path: &Path, former: &Path, change: impl FnOnce(&mut Places)) -> Result<(), String> {
        crate::filelock::with_lock(path, || {
            let mut places = Places::load_beside(path, former);
            let before = places.clone();
            change(&mut places);
            if places == before {
                return Ok(());
            }
            places.save(path)?;
            match crate::files::remove_file(former) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", former.display())),
                _ => Ok(()),
            }
        })
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        // Sioul's own: a file that does not read is moved aside whole, and this one written new (review 40 R40-2).
        crate::filelock::set_aside_if_unreadable::<Places>(path, crate::filelock::Form::Toml)?;
        let fail = |e: std::io::Error| format!("{}: {e}", path.display());
        if let Some(parent) = path.parent() {
            crate::files::create_dir_all(parent).map_err(fail)?;
        }
        let temporary = path.with_extension("toml.new");
        crate::files::write(&temporary, toml::to_string(self).map_err(|e| e.to_string())?).map_err(fail)?;
        crate::files::rename(&temporary, path).map_err(fail)
    }

    /// The place of an address, when found.
    pub fn get(&self, address: &str) -> Option<Place> {
        self.found.get(&normalize(address)).copied()
    }

    /// Whether the address was asked already, found or not.
    pub fn asked(&self, address: &str) -> bool {
        let key = normalize(address);
        self.found.contains_key(&key) || self.unknown.contains(&key)
    }

    pub fn set(&mut self, address: &str, place: Option<Place>) {
        let key = normalize(address);
        match place {
            Some(place) => {
                self.unknown.retain(|k| *k != key);
                self.found.insert(key, place);
            }
            None => {
                if !self.unknown.contains(&key) {
                    self.unknown.push(key);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Places {
        fn with(mut self, address: &str, place: Option<Place>) -> Places {
            self.set(address, place);
            self
        }
    }

    #[test]
    fn an_address_is_asked_once() {
        let mut places = Places::default();
        let address = "12 rue de l'Exemple\n  69000   Lyon\nFrance";
        assert_eq!(normalize(address), "12 rue de l'Exemple, 69000 Lyon, France");
        assert!(!places.asked(address));
        places.set(address, Some(Place { lat: 45.76, lon: 4.83 }));
        places.set("Nowhere 1", None);
        assert!(places.asked("12 rue de l'Exemple, 69000 Lyon, France") && places.asked("Nowhere 1"));
        let dir = std::env::temp_dir().join(format!("sioul-places-{}", std::process::id()));
        let path = dir.join("places.toml");
        places.save(&path).unwrap();
        let read = Places::load(&path);
        assert_eq!(read.get(address), Some(Place { lat: 45.76, lon: 4.83 }));
        assert!(read.asked("Nowhere 1") && read.get("Nowhere 1").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The places kept in the cache folder before they travelled are read
    /// beside the state folder's (a point there wins), nothing written; the
    /// first change writes them all into the state folder and takes the
    /// cache's file out; a change that changes nothing writes nothing.
    #[test]
    fn the_places_move_from_the_cache_at_their_first_save() {
        let dir = std::env::temp_dir().join(format!("sioul-places-moved-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (path, former) = (dir.join("state").join(FILE), dir.join("cache").join(FILE));
        let mut cached = Places::default();
        cached.set("1 rue de l'Exemple, 99999 Exempleville", Some(Place { lat: 45.5, lon: 4.5 }));
        cached.set("2 rue de l'Exemple, 99999 Exempleville", Some(Place { lat: 45.0, lon: 4.0 }));
        cached.set("Nowhere 1", None);
        cached.save(&former).unwrap();
        let mut shared = Places::default();
        shared.set("2 rue de l'Exemple, 99999 Exempleville", Some(Place { lat: 45.25, lon: 4.25 }));
        shared.save(&path).unwrap();
        let read = Places::load_beside(&path, &former);
        assert_eq!(read.get("1 rue de l'Exemple, 99999 Exempleville"), Some(Place { lat: 45.5, lon: 4.5 }), "the cache's place is read");
        assert_eq!(read.get("2 rue de l'Exemple, 99999 Exempleville"), Some(Place { lat: 45.25, lon: 4.25 }), "the state folder's point wins");
        assert!(read.asked("Nowhere 1"));
        assert!(former.exists(), "a read writes nothing");
        Places::change_beside(&path, &former, |places| places.set("1 rue de l'Exemple, 99999 Exempleville", Some(Place { lat: 45.5, lon: 4.5 }))).unwrap();
        assert!(former.exists(), "nothing changed: nothing written, the cache's file kept");
        Places::change_beside(&path, &former, |places| places.set("3 rue de l'Exemple, 99999 Exempleville", None)).unwrap();
        assert!(!former.exists(), "moved: the cache's file is out");
        let moved = Places::load(&path);
        assert_eq!(moved, read.clone().with("3 rue de l'Exemple, 99999 Exempleville", None), "every place the cache held is in the state folder");
        assert_eq!(Places::load_beside(&path, &former), moved);
        // Written again with the cache's file gone: nothing missing.
        Places::change_beside(&path, &former, |places| places.set("Nowhere 2", None)).unwrap();
        assert!(Places::load(&path).asked("Nowhere 1") && Places::load(&path).asked("Nowhere 2"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The addresses Nominatim alone missed, kept as "unknown" before the
    /// services that suggest addresses were asked too, are asked once more.
    #[test]
    fn an_address_missed_before_the_fuzzy_services_is_asked_again() {
        let older: Places = toml::from_str("unknown = [\"La Salle, boulevard des Exemples, Exempleville\"]\n").unwrap();
        assert!(!older.asked("La Salle, boulevard des Exemples, Exempleville"));
        let mut places = Places::default();
        places.set("Nowhere at all", None);
        let kept = toml::to_string(&places).unwrap();
        assert!(kept.contains("missed"), "{kept}");
        assert!(toml::from_str::<Places>(&kept).unwrap().asked("Nowhere at all"));
    }
}
