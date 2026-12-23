// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Sioul 0.5.4's readers of a domain (tag v0.5.4): `areas::Area` with its
// `parse` and its strict `Deserialize`, as released, and the part of
// `appnotes::AppChoice` and `appnotes::Choices` that reads an app's area
// (`app-notes.toml`), its `kind` read as words in place of that release's
// `AppKind`, the other fields left out (serde passes over what a struct does
// not name). Compiled into sioul-core's tests alone (`areas::tests`), so that
// what that release does with `household` stays pinned whatever this Sioul's
// own code becomes (journeys-chores B6, step M2).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Area {
    pub work: bool,
    pub admin: bool,
    pub leisure: bool,
}

impl Area {
    pub fn parse(text: &str) -> Option<Area> {
        let mut area = Area::default();
        for word in text.split(['+', ',', ' ', '/']).map(str::trim).filter(|w| !w.is_empty()) {
            match word.to_lowercase().as_str() {
                "work" | "travail" | "pro" => area.work = true,
                "admin" | "démarches" | "demarches" => area.admin = true,
                "leisure" | "loisirs" | "fun" | "rest" => area.leisure = true,
                "personal" | "perso" | "personnel" => (area.admin, area.leisure) = (true, true),
                "creative" | "créatif" | "creatif" | "créative" | "artistic" | "artistique" => area.leisure = true,
                "mixed" => (area.work, area.admin) = (true, true),
                _ => {}
            }
        }
        (!area.is_empty()).then_some(area)
    }

    pub fn id(self) -> String {
        [(self.work, "work"), (self.admin, "admin"), (self.leisure, "leisure")].iter().filter(|(on, _)| *on).map(|(_, w)| *w).collect::<Vec<_>>().join("+")
    }

    pub fn is_empty(self) -> bool {
        !(self.work || self.admin || self.leisure)
    }
}

impl Serialize for Area {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.id())
    }
}

impl<'de> serde::Deserialize<'de> for Area {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Area, D::Error> {
        let text = String::deserialize(deserializer)?;
        Area::parse(&text).ok_or_else(|| serde::de::Error::custom(format!("{text}: work, admin, leisure, joined by +")))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppChoice {
    #[serde(default)]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<Area>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choices {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub app: BTreeMap<String, AppChoice>,
}

impl Choices {
    /// As 0.5.4's `Choices::load`: what does not read is no choice at all.
    pub fn load(text: &str) -> Choices {
        toml::from_str(text).ok().unwrap_or_default()
    }
}
