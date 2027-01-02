// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Two devices' changes to one bookmark, in one text (docs/bookmarks.md,
//! "Between devices"): what each changed since the last content both held
//! stands, field by field, and its categories and ties one by one. A field
//! both changed otherwise stays as the later version says, and is told by
//! `apart`: the other version is then among the earlier ones alone, since no
//! page would show a file kept beside.

use super::{Bookmark, valid_id};
use toml::{Table, Value};

/// Two versions in one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged {
    pub text: String,
    /// Both changed a same field, each its way.
    pub apart: bool,
}

/// The bookmark a file of the bookmarks' folder is (`marks/<id>.toml`).
pub fn mark_of(in_the_folder: &str) -> Option<&str> {
    in_the_folder.strip_prefix("marks/")?.strip_suffix(".toml").filter(|id| valid_id(id))
}

/// The bookmark whose file or capture this is (`files/<id>/…`, `captures/<id>/…`).
pub fn held_by(in_the_folder: &str) -> Option<&str> {
    let (id, _) = in_the_folder.strip_prefix("files/").or_else(|| in_the_folder.strip_prefix("captures/"))?.split_once('/')?;
    valid_id(id).then_some(id)
}

/// `mine` and `theirs`, the later, both changed since `base`; None when one does not read as this bookmark.
pub fn merged(id: &str, base: &str, mine: &str, theirs: &str) -> Option<Merged> {
    let read = |text: &str| toml::from_str::<Bookmark>(text).ok().filter(|mark| mark.id == id).and_then(|_| toml::from_str::<Table>(text).ok());
    let (base, mine, their) = (read(base)?, read(mine)?, read(theirs)?);
    let mut out = their.clone();
    let mut apart = false;
    for key in mine.keys().chain(base.keys()) {
        let (was, m, t) = (base.get(key), mine.get(key), their.get(key));
        if m == was || m == t {
            continue;
        }
        let stands = match (key.as_str(), m, t) {
            // When it was changed last: the later of the two.
            ("changed", ..) => if when(m) > when(t) { m.cloned() } else { t.cloned() },
            _ if t == was => m.cloned(),
            ("categories" | "links", Some(Value::Array(m)), Some(Value::Array(t))) => Some(Value::Array(both_lists(was, m, t))),
            _ => {
                apart = true;
                t.cloned()
            }
        };
        match stands {
            Some(value) => _ = out.insert(key.clone(), value),
            None => _ = out.remove(key),
        }
    }
    let text = if out == their { theirs.to_string() } else { toml::to_string(&out).ok()? };
    read(&text)?;
    Some(Merged { text, apart })
}

fn when(value: Option<&Value>) -> Option<jiff::Timestamp> {
    value.and_then(Value::as_str)?.parse().ok()
}

/// The words of a list changed on both: theirs, less those taken out here, then those added here.
fn both_lists(was: Option<&Value>, mine: &[Value], theirs: &[Value]) -> Vec<Value> {
    let was = was.and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let mut out: Vec<Value> = theirs.iter().filter(|word| mine.contains(word) || !was.contains(word)).cloned().collect();
    for word in mine.iter().filter(|word| !was.contains(word)) {
        if !out.contains(word) {
            out.push(word.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "abcdefghijklmnop";
    const BASE: &str = "format = 1\nid = \"abcdefghijklmnop\"\ntitle = \"Rules\"\nfolder = \"Town\"\ncategories = [\"a\", \"b\"]\nnote = \"\"\nlinks = []\nmade = \"2026-12-01T10:00:00+01:00\"\nchanged = \"2026-12-01T10:00:00+01:00\"\n";

    #[test]
    fn what_each_device_changed_of_a_bookmark_stands() {
        let noted = BASE.replace("note = \"\"", "note = \"Chapter 3\"").replace("[\"a\", \"b\"]", "[\"b\", \"c\"]").replace("changed = \"2026-12-01T10:00", "changed = \"2026-12-03T10:00");
        let moved = BASE.replace("Town", "Home").replace("[\"a\", \"b\"]", "[\"a\", \"b\", \"d\"]") + "colour = \"red\"\n";
        for (mine, theirs) in [(&noted, &moved), (&moved, &noted)] {
            let out = merged(ID, BASE, mine, theirs).unwrap();
            let table: Table = toml::from_str(&out.text).unwrap();
            let words = |key: &str| table[key].as_array().unwrap().iter().filter_map(Value::as_str).collect::<std::collections::BTreeSet<_>>();
            assert_eq!((table["note"].as_str(), table["folder"].as_str(), table["colour"].as_str(), out.apart), (Some("Chapter 3"), Some("Home"), Some("red"), false), "{}", out.text);
            assert_eq!(words("categories"), ["b", "c", "d"].into());
            assert_eq!(table["changed"].as_str(), Some("2026-12-03T10:00:00+01:00"));
        }
        // A same field changed twice: the later one's, and it is said. One side alone: its text, as it is.
        let out = merged(ID, BASE, &BASE.replace("Rules", "One"), &BASE.replace("Rules", "Two")).unwrap();
        assert!(out.apart && out.text.contains("Two"));
        assert_eq!(merged(ID, BASE, BASE, &moved).unwrap().text, moved);
        // What does not read, or is another bookmark's, merges with nothing.
        assert!(merged(ID, BASE, "title = ", BASE).is_none() && merged("aaaaaaaaaaaaaaaa", BASE, BASE, BASE).is_none());
        assert_eq!((mark_of("marks/abcdefghijklmnop.toml"), mark_of("folders.toml")), (Some(ID), None));
        assert_eq!((held_by("files/abcdefghijklmnop/file"), held_by("captures/abcdefghijklmnop/20261231T080000/001.md"), held_by("marks/abcdefghijklmnop.toml")), (Some(ID), Some(ID), None));
    }
}
