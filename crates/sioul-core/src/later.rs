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
}
