// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Tags' looks (docs/looks.md): the icon and the colour a tag may take, one
//! model for every type of thing a person sorts, each type with a set of its
//! own: mail's topics, tasks' and events' categories, notes' tags,
//! bookmarks' categories, contacts' groups, supplies' categories, papers'
//! and letters' tags.
//!
//! - **Monochrome by default**: a tag shows its name alone, in the text's
//!   colour. An icon and a colour are each a choice, made in the tag's
//!   editing block; the colour stays a choice, so the colours that already
//!   mean something (an address's, a calendar's) keep their meaning.
//! - **Kept in the shared settings** (`config.toml`, `[looks.<type>.<tag>]`,
//!   `icon` and `colour`), so every device shows the same: the sharing
//!   carries each key apart, and a Sioul before them passes over the table
//!   and keeps it as it is, both when it reads and when it writes the file
//!   (`toml_edit` keeps what it does not know).
//! - **Keyed** by a topic's id (renaming a topic changes its name only, its
//!   look stays) and by the tag's name for the others, as `CATEGORIES`,
//!   a note's tags and a bookmark's categories carry them, compared without
//!   case: "Admin" and "admin" share one look.
//! - **Suggested**: a topic started from a preset (Bank, Orders…) shows a
//!   suggested icon until its look is set (`suggested`); nothing is written.
//! - **The icons**: Breeze's whole set, bundled (tools/bundle-tag-icons.py),
//!   searched by the words of their names, their Breeze folder and a few
//!   French words (`search_icons`; the index is made at build time).

use crate::config::{Config, mark_format, read_document, write_document};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;
use toml_edit::{Item, Table, value};

/// Mail's topics, keyed by their ids.
pub const TOPIC: &str = "topic";
/// Tasks' and events' categories (iCalendar's `CATEGORIES`): one set for both.
pub const CATEGORY: &str = "category";
/// Notes' tags.
pub const NOTE: &str = "note";
/// Bookmarks' categories.
pub const BOOKMARK: &str = "bookmark";
/// Contacts' groups (vCard's `CATEGORIES`).
pub const GROUP: &str = "group";
/// Supplies' categories (a supply's one `category`).
pub const SUPPLY: &str = "supply";
/// Papers' tags (the wallet's `tags`).
pub const PAPER: &str = "paper";
/// Letters' tags (the letters' file's `tags`).
pub const LETTER: &str = "letter";
/// Every type whose tags may take a look, each with a set of its own.
pub const KINDS: &[&str] = &[TOPIC, CATEGORY, NOTE, BOOKMARK, GROUP, SUPPLY, PAPER, LETTER];

/// A tag's look (`[looks.<type>.<tag>]`): no icon and no colour by default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct TagLook {
    /// The icon shown before the tag's name: a Breeze icon's name ("view-bank"); none if unset.
    #[serde(default)]
    pub icon: Option<String>,
    /// The colour that tints the tag's chip, "#rrggbb"; the text's colour (monochrome) if unset.
    #[serde(default)]
    pub colour: Option<String>,
}

impl TagLook {
    /// Neither an icon nor a colour: the default, never written.
    pub fn is_plain(&self) -> bool {
        self.icon.is_none() && self.colour.is_none()
    }
}

/// The key a tag's look is kept under: a topic's id as it is; any other tag's
/// name trimmed and in lower case, as names differing in case are one tag.
pub fn key(kind: &str, name: &str) -> String {
    if kind == TOPIC { name.trim().to_string() } else { name.trim().to_lowercase() }
}

/// Tags as a person writes them, "Car, home, car": each trimmed, each once
/// (compared without case, the first spelling kept), in the order written.
pub fn tags_written(text: &str) -> Vec<String> {
    tags_kept(text.split(',').map(str::to_string))
}

/// `names` each trimmed, each once (compared without case), none empty.
pub fn tags_kept(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    names.into_iter().map(|n| n.trim().to_string()).filter(|n| !n.is_empty() && seen.insert(n.to_lowercase())).collect()
}

/// The tags of a type in use, as its ⚙ lists them: each once, sorted
/// without case.
pub fn tags_in_use(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out = tags_kept(names);
    out.sort_by_key(|n| n.to_lowercase());
    out
}

/// A paper's or a letter's tags as its file holds them: a list of words, or
/// one line of words separated by commas, as a hand may write it; anything
/// else, none.
pub fn tags_of(item: Option<&toml::Value>) -> Vec<String> {
    match item {
        Some(toml::Value::Array(list)) => tags_kept(list.iter().filter_map(toml::Value::as_str).map(str::to_string)),
        Some(toml::Value::String(line)) => tags_written(line),
        _ => Vec::new(),
    }
}

/// `tags_of` for a record serde reads (`papers::Paper`): never a reason the
/// whole file fails to read.
pub fn tags_lenient<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let item = Option::<toml::Value>::deserialize(d).unwrap_or(None);
    Ok(tags_of(item.as_ref()))
}

/// Tags as a file writes them, none when there are none (the key left out).
pub fn tags_array(tags: &[String]) -> Option<toml_edit::Array> {
    let kept = tags_kept(tags.iter().cloned());
    (!kept.is_empty()).then(|| kept.iter().map(String::as_str).collect())
}

/// A colour a look may take: "#rrggbb".
pub fn valid_colour(colour: &str) -> bool {
    colour.len() == 7 && colour.starts_with('#') && colour[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// An icon a look may take: a bundled Breeze icon's name.
pub fn valid_icon(icon: &str) -> bool {
    icon_entry(icon).is_some()
}

/// The icon suggested for a topic started from a preset (presets/topics.json),
/// still in the text's colour; shown until the topic's look is set.
pub fn suggested(preset: &str) -> Option<&'static str> {
    SUGGESTED.iter().find(|(id, _)| *id == preset).map(|(_, icon)| *icon)
}

/// The icons suggested for the preset topics (docs/looks.md lists them).
pub const SUGGESTED: &[(&str, &str)] = &[
    ("bank", "view-bank"),
    ("taxes", "taxes-finances"),
    ("health", "love"),
    ("insurance", "view-certificate"),
    ("housing", "go-home"),
    ("phone-internet", "smartphone"),
    ("school", "applications-education-symbolic"),
    ("administration", "document-sign"),
    ("sign-in", "lock"),
    ("orders", "package"),
    ("travel", "transport-mode-flight"),
    ("online", "globe"),
    ("social", "social"),
    ("newsletters", "view-pim-news"),
];

/// A tag's look as the settings keep it; for a topic started from a preset
/// and never given a look, its suggested icon.
pub fn look(config: &Config, kind: &str, name: &str) -> TagLook {
    let key = key(kind, name);
    if let Some(look) = config.looks.get(kind).and_then(|set| set.get(&key).or_else(|| set.iter().find(|(k, _)| self::key(kind, k) == key).map(|(_, l)| l))) {
        return clean(look.clone());
    }
    if kind == TOPIC
        && let Some(icon) = config.topics.iter().find(|t| t.id == key).and_then(|t| t.preset.as_deref()).and_then(suggested)
    {
        return TagLook { icon: Some(icon.to_string()), colour: None };
    }
    TagLook::default()
}

/// Every look of one type, by key (the suggested icons of preset topics included).
pub fn looks(config: &Config, kind: &str) -> BTreeMap<String, TagLook> {
    let mut all = BTreeMap::new();
    if kind == TOPIC {
        for topic in &config.topics {
            if let Some(icon) = topic.preset.as_deref().and_then(suggested) {
                all.insert(topic.id.clone(), TagLook { icon: Some(icon.to_string()), colour: None });
            }
        }
    }
    if let Some(set) = config.looks.get(kind) {
        for (name, look) in set {
            all.insert(key(kind, name), clean(look.clone()));
        }
    }
    all
}

/// What the file says, without what Sioul would not show: an unknown icon
/// (a newer Breeze's, on an older device) or a colour it cannot read.
fn clean(mut look: TagLook) -> TagLook {
    look.icon = look.icon.filter(|i| valid_icon(i));
    look.colour = look.colour.filter(|c| valid_colour(c)).map(|c| c.to_lowercase());
    look
}

/// Sets a tag's look in the settings (`[looks.<type>.<tag>]`): the icon and
/// the colour each written when given, taken out when not; a look with
/// neither goes, and the table with its last look. A preset topic's look set
/// to nothing is kept as `icon = ""`, so its suggested icon stays away.
pub fn set(path: &Path, kind: &str, name: &str, look: &TagLook) -> Result<(), String> {
    if !KINDS.contains(&kind) {
        return Err(format!("looks: no tags of type “{kind}”"));
    }
    let key = key(kind, name);
    if key.is_empty() {
        return Err("looks: a tag has a name".into());
    }
    let icon = look.icon.as_deref().map(str::trim).filter(|i| !i.is_empty());
    if let Some(icon) = icon
        && !valid_icon(icon)
    {
        return Err(format!("looks: no icon named “{icon}”"));
    }
    let colour = look.colour.as_deref().map(str::trim).filter(|c| !c.is_empty()).map(str::to_lowercase);
    if let Some(colour) = &colour
        && !valid_colour(colour)
    {
        return Err(format!("looks: “{colour}” is not a colour (#rrggbb)"));
    }
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        let config: Config = toml::from_str(&doc.to_string()).unwrap_or_default();
        let preset = kind == TOPIC && config.topics.iter().any(|t| t.id == key && t.preset.as_deref().and_then(suggested).is_some());
        let looks = doc.entry("looks").or_insert(Item::Table(Table::new()));
        let looks = looks.as_table_mut().ok_or("looks: `looks` is not a table")?;
        looks.set_implicit(true);
        let set = looks.entry(kind).or_insert(Item::Table(Table::new()));
        let set = set.as_table_mut().ok_or_else(|| format!("looks: `looks.{kind}` is not a table"))?;
        set.set_implicit(true);
        // The same tag written in another case before: one look, under its key.
        let others: Vec<String> = set.iter().map(|(k, _)| k.to_string()).filter(|k| k != &key && self::key(kind, k) == key).collect();
        for other in others {
            set.remove(&other);
        }
        if icon.is_none() && colour.is_none() && !preset {
            set.remove(&key);
        } else {
            let entry = set.entry(&key).or_insert(Item::Table(Table::new()));
            let entry = entry.as_table_mut().ok_or_else(|| format!("looks: `looks.{kind}.{key}` is not a table"))?;
            match icon {
                Some(icon) => entry["icon"] = value(icon),
                // A preset topic's suggested icon taken away: said, so it stays away.
                None if preset => entry["icon"] = value(""),
                None => {
                    entry.remove("icon");
                }
            }
            match &colour {
                Some(colour) => entry["colour"] = value(colour.as_str()),
                None => {
                    entry.remove("colour");
                }
            }
        }
        if set.is_empty() {
            looks.remove(kind);
        }
        if looks.is_empty() {
            doc.remove("looks");
        }
        mark_format(&mut doc);
        write_document(path, &doc)
    })
}

/// Moves a tag's look to its new name, when the tag is renamed (a category,
/// a note's tag): a topic's look stays with its id and needs no move.
pub fn rename(path: &Path, kind: &str, old: &str, new: &str) -> Result<(), String> {
    if kind == TOPIC || key(kind, old) == key(kind, new) {
        return Ok(());
    }
    let config = Config::load(path)?;
    let look = look(&config, kind, old);
    if look.is_plain() {
        return Ok(());
    }
    set(path, kind, new, &look)?;
    set(path, kind, old, &TagLook::default())
}

/// One icon of the bundled set (made at build time from data/breeze-icons.tsv).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconEntry {
    /// Breeze's name: "view-bank".
    pub name: &'static str,
    /// Breeze's folder: "actions", "places", "status", "apps"…
    pub folder: &'static str,
    /// Drawn in colours of its own (an application's); else in one, which the window tints.
    pub coloured: bool,
    /// The words searched: those of its name, and its folder.
    pub words: &'static [&'static str],
}

include!(concat!(env!("OUT_DIR"), "/icon-index.rs"));

/// The bundled icon of that name.
pub fn icon_entry(name: &str) -> Option<&'static IconEntry> {
    ICONS.binary_search_by(|entry| entry.name.cmp(name)).ok().map(|i| &ICONS[i])
}

/// Every bundled icon.
pub fn icons() -> &'static [IconEntry] {
    ICONS
}

/// A word without its accents, in lower case: "Impôts" → "impots".
fn plain(word: &str) -> String {
    word.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'ÿ' => 'y',
            other => other,
        })
        .collect()
}

/// The bundled icons whose words begin with every word searched for, a word
/// standing for its French equivalents too ("facture" for financial,
/// receipt…): the exact name first, then icons in one colour, shorter names
/// first; at most `limit`. An empty search gives nothing.
pub fn search_icons(query: &str, limit: usize) -> Vec<&'static IconEntry> {
    let words: Vec<String> = query.split(|c: char| c.is_whitespace() || c == '-' || c == '_' || c == ',').filter(|w| !w.is_empty()).map(plain).collect();
    if words.is_empty() {
        return Vec::new();
    }
    // Each word searched for, with the English words it stands for.
    let meant: Vec<Vec<String>> = words
        .iter()
        .map(|word| {
            let mut all = vec![word.clone()];
            for (french, english) in FRENCH {
                if *french == word.as_str() || (word.len() >= 4 && french.starts_with(word.as_str())) {
                    all.extend(english.iter().map(|e| e.to_string()));
                }
            }
            all
        })
        .collect();
    let whole = words.join("-");
    let mut found: Vec<&'static IconEntry> = ICONS
        .iter()
        .filter(|icon| meant.iter().all(|any| any.iter().any(|w| icon.words.iter().any(|iw| iw.starts_with(w.as_str())) || (w.contains('-') && icon.name.contains(w.as_str())))))
        .collect();
    found.sort_by_key(|icon| (icon.name != whole, icon.coloured, icon.words.len(), icon.name.len(), icon.name));
    found.truncate(limit);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-looks-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("config.toml")
    }

    /// Each type keeps its own set: a look given to a contacts' group, a
    /// supply's category, a paper's or a letter's tag is that type's alone;
    /// a note's tag of the same name keeps its own. An unknown type is refused.
    #[test]
    fn each_type_keeps_its_own_set() {
        let path = scratch("sets");
        std::fs::write(&path, "language = \"en\"\n").unwrap();
        for kind in [GROUP, SUPPLY, PAPER, LETTER] {
            set(&path, kind, "Family", &TagLook { icon: Some("go-home".into()), colour: None }).unwrap();
        }
        let config = Config::load(&path).unwrap();
        for kind in [GROUP, SUPPLY, PAPER, LETTER] {
            assert_eq!(look(&config, kind, "family").icon.as_deref(), Some("go-home"), "{kind}");
        }
        assert!(look(&config, NOTE, "Family").is_plain(), "a note's tag of that name keeps its own look");
        assert!(set(&path, "garden", "Family", &TagLook::default()).is_err());
    }

    /// Tags as typed, as a file holds them and as a ⚙ lists them: each
    /// trimmed, each once without regard to case, the first spelling kept.
    #[test]
    fn tags_are_each_kept_once() {
        assert_eq!(tags_written(" Car, home,, car ,Home"), ["Car", "home"]);
        assert_eq!(tags_in_use(["school".to_string(), "Admin".into(), "admin".into(), " ".into()]), ["Admin", "school"]);
        assert_eq!(tags_of(Some(&toml::Value::Array(vec!["a".into(), toml::Value::Integer(3), "A".into()]))), ["a"]);
        assert!(tags_of(Some(&toml::Value::Integer(3))).is_empty() && tags_of(None).is_empty());
        assert!(tags_array(&[" ".to_string()]).is_none());
        assert_eq!(tags_array(&["Car".to_string(), "car".into()]).unwrap().to_string(), "[\"Car\"]");
    }

    /// No look said: no icon, no colour, the text's colour.
    #[test]
    fn a_tag_is_monochrome_without_an_icon_by_default() {
        let config: Config = toml::from_str("[[topic]]\nid = \"t1\"\nname = \"Garden\"\n").unwrap();
        assert_eq!(look(&config, TOPIC, "t1"), TagLook::default());
        assert_eq!(look(&config, CATEGORY, "Admin"), TagLook::default());
        assert!(look(&config, NOTE, "recipes").is_plain());
    }

    /// A look set is read back, and the rest of the file stays as it was.
    #[test]
    fn a_look_is_written_read_and_taken_out() {
        let path = scratch("write");
        std::fs::write(&path, "# mine\nlanguage = \"fr\"\n\n[[topic]]\nid = \"t1\"\nname = \"Garden\"\n").unwrap();
        set(&path, TOPIC, "t1", &TagLook { icon: Some("emblem-favorite".into()), colour: Some("#3DAEE9".into()) }).unwrap();
        let config = Config::load(&path).unwrap();
        assert_eq!(look(&config, TOPIC, "t1"), TagLook { icon: Some("emblem-favorite".into()), colour: Some("#3daee9".into()) });
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# mine\nlanguage = \"fr\""), "{text}");
        set(&path, TOPIC, "t1", &TagLook { icon: Some("emblem-favorite".into()), colour: None }).unwrap();
        assert_eq!(look(&Config::load(&path).unwrap(), TOPIC, "t1").colour, None);
        set(&path, TOPIC, "t1", &TagLook::default()).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("looks"), "nothing left of a plain look: {text}");
        assert!(set(&path, TOPIC, "t1", &TagLook { icon: Some("no-such-icon-anywhere".into()), colour: None }).is_err());
        assert!(set(&path, TOPIC, "t1", &TagLook { icon: None, colour: Some("red".into()) }).is_err());
        assert!(set(&path, "weather", "t1", &TagLook::default()).is_err());
    }

    /// Categories that differ in case only are one tag, with one look.
    #[test]
    fn categories_differing_in_case_share_one_look() {
        let path = scratch("case");
        set(&path, CATEGORY, "Admin", &TagLook { icon: Some("document-sign".into()), colour: None }).unwrap();
        let config = Config::load(&path).unwrap();
        assert_eq!(look(&config, CATEGORY, "admin"), look(&config, CATEGORY, "ADMIN "));
        assert_eq!(look(&config, CATEGORY, "admin").icon.as_deref(), Some("document-sign"));
        // Written by hand in another case: still found, and set again under one key.
        std::fs::write(&path, "[looks.category.Work]\nicon = \"folder\"\n").unwrap();
        assert_eq!(look(&Config::load(&path).unwrap(), CATEGORY, "work").icon.as_deref(), Some("folder"));
        set(&path, CATEGORY, "WORK", &TagLook { icon: Some("go-home".into()), colour: None }).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("Work") && text.contains("[looks.category.work]"), "{text}");
    }

    /// A renamed topic keeps its look: it is kept under its id. A renamed
    /// category takes its look along.
    #[test]
    fn a_renamed_tag_keeps_its_look() {
        let path = scratch("rename");
        std::fs::write(&path, "[[topic]]\nid = \"t1\"\nname = \"Garden\"\n").unwrap();
        set(&path, TOPIC, "t1", &TagLook { icon: Some("emblem-favorite".into()), colour: None }).unwrap();
        crate::topics::rename(&path, "t1", "Allotment").unwrap();
        let config = Config::load(&path).unwrap();
        assert_eq!(config.topics[0].name, "Allotment");
        assert_eq!(look(&config, TOPIC, "t1").icon.as_deref(), Some("emblem-favorite"));
        set(&path, CATEGORY, "Errands", &TagLook { icon: Some("package".into()), colour: Some("#27ae60".into()) }).unwrap();
        rename(&path, CATEGORY, "Errands", "Shopping").unwrap();
        let config = Config::load(&path).unwrap();
        assert_eq!(look(&config, CATEGORY, "shopping").icon.as_deref(), Some("package"));
        assert!(look(&config, CATEGORY, "errands").is_plain());
    }

    /// A preset topic shows its suggested icon, in the text's colour, until
    /// its look is set; taken away, it stays away.
    #[test]
    fn a_preset_topic_has_a_suggested_icon_until_set() {
        let path = scratch("preset");
        std::fs::write(&path, "[[topic]]\nid = \"bank\"\nname = \"Bank\"\npreset = \"bank\"\n").unwrap();
        let config = Config::load(&path).unwrap();
        assert_eq!(look(&config, TOPIC, "bank"), TagLook { icon: Some("view-bank".into()), colour: None });
        assert_eq!(looks(&config, TOPIC).get("bank").and_then(|l| l.icon.as_deref()), Some("view-bank"));
        set(&path, TOPIC, "bank", &TagLook::default()).unwrap();
        assert!(look(&Config::load(&path).unwrap(), TOPIC, "bank").is_plain());
        // Every suggested icon is bundled, and every preset has one.
        for (_, icon) in SUGGESTED {
            assert!(valid_icon(icon), "{icon} is bundled");
            assert!(!icon_entry(icon).unwrap().coloured, "{icon} is drawn in one colour, the text's");
        }
        let presets: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../presets/topics.json")).unwrap()).unwrap();
        for preset in presets["topics"].as_array().unwrap() {
            let id = preset["id"].as_str().unwrap();
            assert!(suggested(id).is_some(), "the preset {id} has a suggested icon");
        }
    }

    /// The look's keys, written by a newer Sioul, are kept by every write of
    /// the settings an older one makes (it edits the file in place and never
    /// rewrites what it does not know): here a topic added and renamed.
    #[test]
    fn an_older_writer_keeps_the_looks() {
        let path = scratch("older");
        std::fs::write(&path, "[[topic]]\nid = \"t1\"\nname = \"Garden\"\n\n[looks.topic.t1]\nicon = \"emblem-favorite\"\ncolour = \"#27ae60\"\n\n[looks.category.admin]\nicon = \"document-sign\"\n").unwrap();
        crate::topics::rename(&path, "t1", "Allotment").unwrap();
        crate::config::set_preset(&path, "some-preset", &crate::config::PresetSettings { on: Some(true), ..Default::default() }).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("[looks.topic.t1]\nicon = \"emblem-favorite\"\ncolour = \"#27ae60\""), "{text}");
        assert!(text.contains("[looks.category.admin]\nicon = \"document-sign\""), "{text}");
        // An icon this device does not bundle (a newer Breeze's) is not shown, and stays written.
        std::fs::write(&path, "[looks.note.x]\nicon = \"a-newer-icon\"\n").unwrap();
        assert!(look(&Config::load(&path).unwrap(), NOTE, "x").is_plain());
        assert!(std::fs::read_to_string(&path).unwrap().contains("a-newer-icon"));
    }

    /// Every icon of the index is bundled in the window (tag-icons/tags.qrc), and only those.
    #[test]
    fn every_icon_of_the_index_is_bundled() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../sioul-app/tag-icons");
        let qrc = std::fs::read_to_string(folder.join("tags.qrc")).unwrap();
        for icon in icons() {
            assert!(qrc.contains(&format!("<file>{}.svg</file>", icon.name)), "{} listed", icon.name);
            assert!(folder.join(format!("{}.svg", icon.name)).is_file(), "{} bundled", icon.name);
        }
        assert_eq!(qrc.matches("<file>").count(), icons().len());
        assert!(folder.join("COPYING-ICONS").is_file(), "Breeze's licence goes along");
    }

    /// The icon search finds what a person types: "bank", "package", and in
    /// French "facture" and "colis".
    #[test]
    fn the_icon_search_finds_bank_package_and_facture() {
        assert!(icons().len() > 5000, "Breeze's whole set: {}", icons().len());
        assert!(icons().windows(2).all(|w| w[0].name < w[1].name), "sorted, for icon_entry");
        let names = |q: &str| search_icons(q, 200).iter().map(|i| i.name).collect::<Vec<_>>();
        assert!(names("bank").contains(&"view-bank"), "{:?}", names("bank"));
        assert_eq!(names("package").first(), Some(&"package"));
        assert!(names("facture").iter().any(|n| n.contains("financial")), "{:?}", names("facture"));
        assert!(names("colis").contains(&"package"), "{:?}", names("colis"));
        assert!(names("Impôts").contains(&"taxes-finances"), "{:?}", names("Impôts"));
        assert!(names("").is_empty() && names("zzzzqqq").is_empty());
        assert!(search_icons("a", 30).len() <= 30);
    }
}
