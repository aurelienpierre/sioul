// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A view's filter that takes several values (docs/qt-quick.md, rule 14):
//! what matches any one of them shows; none ticked, every value ticked by
//! the drop-down's « Tout », or an empty value: no filter. Read from one
//! value too, as the views asked before 22 December 2026, so that a page or
//! an agent that still sends one keeps working (the owner's rule of 22
//! December 2026: several ticked show what matches at least one).

use serde::{Deserialize, Deserializer};

/// The values ticked, any of which matches.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AnyOf(pub Vec<String>);

impl AnyOf {
    /// Whether `value` shows: no value ticked (or only empty ones), or one of them.
    pub fn holds(&self, value: &str) -> bool {
        self.is_open() || self.0.iter().any(|v| v == value)
    }

    /// No filter: nothing ticked, or nothing but empty values.
    pub fn is_open(&self) -> bool {
        self.0.iter().all(|v| v.is_empty())
    }
}

impl From<&str> for AnyOf {
    fn from(one: &str) -> AnyOf {
        AnyOf(if one.is_empty() { Vec::new() } else { vec![one.to_string()] })
    }
}

impl<'de> Deserialize<'de> for AnyOf {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<AnyOf, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Said {
            One(String),
            Many(Vec<String>),
            Nothing(()),
        }
        Ok(match Said::deserialize(deserializer)? {
            Said::One(one) => AnyOf::from(one.as_str()),
            Said::Many(many) => AnyOf(many.into_iter().filter(|v| !v.is_empty()).collect()),
            Said::Nothing(()) => AnyOf::default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One value as before, several (any matches), none, null, or every
    /// value empty: read alike; several ticked show what matches at least one.
    #[test]
    fn one_or_several_values_any_of_which_matches() {
        let read = |text: &str| serde_json::from_str::<AnyOf>(text).unwrap();
        assert!(read("\"\"").is_open() && read("[]").is_open() && read("null").is_open() && read("[\"\"]").is_open());
        let one = read("\"paid\"");
        assert!(one.holds("paid") && !one.holds("draft"));
        let two = read("[\"paid\", \"draft\"]");
        assert!(two.holds("paid") && two.holds("draft") && !two.holds("sent"));
        assert!(read("[]").holds("anything"));
        assert_eq!(AnyOf::from("Lumen"), AnyOf(vec!["Lumen".into()]));
    }
}
