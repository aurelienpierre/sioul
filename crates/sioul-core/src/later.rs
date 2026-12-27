// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What a later version of Sioul writes in a record this version reads and
//! writes back whole (review 6, R6-1, 22 December 2026): kept as it is.
//!
//! A record read into a struct and written back loses every key the struct
//! does not name. When one device still runs an older Sioul (or an MCP
//! server started from an older program is still alive), its next write of
//! the file (a month of time noted, `own-time.toml`) drops the newer
//! fields of every record in it, and the sharing then carries the loss to
//! every device. A struct that flattens `Later` into itself keeps those keys
//! and writes them back unchanged, so the next field added is safe even from
//! this version on (`persons::Person::other` and `everywhere::Device::other`
//! do the same with a bare table).

use serde::{Deserialize, Serialize};

/// The keys a later version wrote, as they were (`#[serde(flatten)]`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Later(pub toml::Table);

// The structs that hold it compare whole (`Eq`); a float that is not a
// number is the one value unequal to itself, and only another program
// would write one there.
impl Eq for Later {}

impl Later {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The keys kept, by name.
    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.0.keys()
    }

    /// The keys kept, written into `table` (a record a writer builds key by
    /// key with `toml_edit`: papers, contracts, bank lines; security audit,
    /// second pass, B-5), each one the writer did not write itself, as it was.
    pub fn write_into(&self, table: &mut toml_edit::Table) {
        if self.0.is_empty() {
            return;
        }
        let Ok(doc) = toml::to_string(&self.0).map_err(|e| e.to_string()).and_then(|text| text.parse::<toml_edit::DocumentMut>().map_err(|e| e.to_string())) else { return };
        for (key, item) in doc.iter() {
            if table.contains_key(key) {
                continue;
            }
            // Inline, a table or a list of tables too: a header of its own (`[paper.x]`) would be
            // placed by the parsed document's positions, under another record perhaps.
            let mut item = item.clone();
            item.make_value();
            if !item.is_none() {
                table.insert(key, item);
            }
        }
    }

    /// The keys of `table` none of `known` names, as they are: what a later
    /// version wrote in a record this version reads by hand (the bank's lines).
    pub fn of(table: &toml::Table, known: &[&str]) -> Later {
        Later(table.iter().filter(|(key, _)| !known.contains(&key.as_str())).map(|(key, value)| (key.clone(), value.clone())).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    struct Record {
        #[serde(default)]
        known: String,
        #[serde(flatten)]
        other: Later,
    }

    /// A key this version does not know reads into `other` and is written
    /// back as it was, tables and dates included; none written adds nothing.
    #[test]
    fn what_a_later_version_wrote_is_written_back() {
        let text = "known = \"a\"\nlater = \"kept\"\nwhen = 2026-12-22\n\n[deeper]\nx = 1\n";
        let read: Record = toml::from_str(text).unwrap();
        assert_eq!(read.known, "a");
        let mut keys: Vec<String> = read.other.keys().cloned().collect();
        keys.sort();
        assert_eq!(keys, ["deeper", "later", "when"]);
        let again: Record = toml::from_str(&toml::to_string(&read).unwrap()).unwrap();
        assert_eq!(again, read);
        assert_eq!(toml::to_string(&Record { known: "b".into(), ..Record::default() }).unwrap(), "known = \"b\"\n");
    }

    /// A writer that builds its records key by key (`write_into`): the kept keys
    /// written after its own, never over one, tables inline; read back as they were.
    #[test]
    fn a_writer_by_hand_writes_them_back() {
        let read: Record = toml::from_str("known = \"a\"\nlater = \"kept\"\nwhen = 2026-12-22\n\n[deeper]\nx = 1\n\n[[many]]\ny = 2\n").unwrap();
        let mut doc = toml_edit::DocumentMut::new();
        let mut list = toml_edit::ArrayOfTables::new();
        for later in ["mine", "theirs"] {
            let mut table = toml_edit::Table::new();
            table["known"] = toml_edit::value("b");
            table["later"] = toml_edit::value(later);
            read.other.write_into(&mut table);
            list.push(table);
        }
        doc.insert("record", toml_edit::Item::ArrayOfTables(list));
        let text = doc.to_string();
        #[derive(Deserialize)]
        struct File {
            record: Vec<Record>,
        }
        let back: File = toml::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}"));
        assert_eq!(back.record.len(), 2, "{text}");
        for (record, later) in back.record.iter().zip(["mine", "theirs"]) {
            assert_eq!(record.known, "b");
            assert_eq!(record.other.0.get("later").and_then(toml::Value::as_str), Some(later), "the writer's own key stays: {text}");
            assert_eq!(record.other.0.get("deeper").and_then(|d| d.get("x")).and_then(toml::Value::as_integer), Some(1), "{text}");
            assert_eq!(record.other.0.get("many").and_then(toml::Value::as_array).map(Vec::len), Some(1), "{text}");
            assert!(record.other.0.get("when").is_some_and(toml::Value::is_datetime), "{text}");
        }
        let of = Later::of(&toml::from_str::<toml::Table>("id = 1\nnew = true\n").unwrap(), &["id"]);
        assert_eq!(of.keys().collect::<Vec<_>>(), ["new"]);
    }
}
