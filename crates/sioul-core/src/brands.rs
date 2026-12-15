// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The brand data for forged mail (docs/words.md, "Brands"):
//! `data/brands.json`, made before each release by `tools/brands/generate.py`
//! from the word packs, Sioul's seeds and public sources (Wikidata,
//! Phishpedia, Zenodo 8041387, DINUM, MISP, public DNS; `tools/brands/README.md`).
//!
//! Each brand has the names a forged message may borrow (`claim_names`),
//! those that are everyday words too (`everyday_names`: borrowed only alone
//! or beside the words of a service), the domains it sends mail from, the
//! countries it is of, and how sure the sources are (`confidence`). Sioul
//! reads every brand of the file, and its other names that hold one of its
//! own (`alias_names`); `words::Words` merges them after the packs, whose
//! own entry of a name stands, and before the person's changes, with the
//! file's mailbox providers (`shared`). Only a brand of high confidence of
//! the person's countries or a worldwide one (`in_use`) moves mail into the
//! folder for forged mail: the names of the others, another country's
//! brands and the aliases go to `brands.marks_only`, whose claims are marked
//! and stay where they are (`forged::plan`).
//!
//! Nothing is fetched while Sioul runs: the file is built into the program.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// The format this Sioul reads; a later one is left aside, whole.
pub const FORMAT: u32 = 1;

/// The most bytes the shipped file may hold: Sioul carries it in every
/// program, the phone's included (tools/brands/README.md, "The file").
pub const MOST_BYTES: usize = 512 * 1024;

/// The file as shipped.
pub const SHIPPED: &str = include_str!("../data/brands.json");

/// How sure the sources are of a brand: only `High` moves mail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    Low,
    Medium,
    High,
}

impl Confidence {
    pub fn as_str(self) -> &'static str {
        match self {
            Confidence::Low => "low",
            Confidence::Medium => "medium",
            Confidence::High => "high",
        }
    }
}

/// One source the file was made from: its address or what it is, its licence, its attribution, the date it was read.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Source {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub what: Option<String>,
    pub licence: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attribution: Option<String>,
    pub read: String,
}

/// A domain a brand sends mail from, or its own top-level domain (`tld`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Domain {
    pub domain: String,
    /// A top-level domain of the brand's own ("leclerc"): every name under it is the brand's.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tld: bool,
    /// It can send mail: an MX record, or an SPF record other than "v=spf1 -all".
    pub sends: bool,
    /// Its DMARC policy, when it publishes one: "reject", "quarantine", "none".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dmarc: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bimi: bool,
    /// The sending services its SPF record names (tools/brands/esps.toml).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub esps: Vec<String>,
    pub sources: Vec<String>,
    /// From 0 to 1 (tools/brands/README.md, "How it decides").
    pub confidence: f64,
}

/// One brand of the file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Brand {
    pub id: String,
    /// The only names the detector reads.
    pub claim_names: Vec<String>,
    /// Those that are everyday words too: borrowed alone or beside a service's words only.
    pub everyday_names: Vec<String>,
    /// Those that are first names people sign with too ("Alan", "Lydia"):
    /// borrowed beside a service's words or the brand's domain only, never
    /// standing alone (review 2, SF5).
    pub first_names: Vec<String>,
    /// Its other names by language, kept, never matched.
    pub names: BTreeMap<String, Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// ISO 3166 codes ("FR").
    pub countries: Vec<String>,
    /// Read whatever the person's countries.
    pub worldwide: bool,
    pub wikidata: Vec<String>,
    pub domains: Vec<Domain>,
    pub phished_in: Vec<String>,
    pub sources: Vec<String>,
    pub confidence: Option<Confidence>,
    /// Its other names (`names`) that hold one of its `claim_names` as whole
    /// words and say more ("Apple Inc.", "Groupe Darty"), none of them
    /// another brand's name: worked out when the file is read (`Data::parse`,
    /// `aliases`), never written in it. Borrowed like an everyday name, alone
    /// or beside a service's words, and they only mark
    /// (`words::with_brand_data`).
    #[serde(skip_deserializing, skip_serializing_if = "Vec::is_empty")]
    pub alias_names: Vec<String>,
}

impl Brand {
    /// Whether it moves mail: only a brand of high confidence does.
    pub fn moves(&self) -> bool {
        self.confidence == Some(Confidence::High)
    }

    /// Whether a person of these countries reads it: one of its countries, or worldwide.
    pub fn read_in(&self, countries: &[String]) -> bool {
        self.worldwide || self.countries.iter().any(|c| countries.iter().any(|mine| mine.eq_ignore_ascii_case(c)))
    }
}

/// The whole file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Data {
    pub format: u32,
    pub generated: String,
    pub generator: String,
    pub licence: String,
    pub sources: BTreeMap<String, Source>,
    /// Mailbox providers anyone can use, from MISP's list: merged into
    /// `brands.shared` after the packs' own (`words::with_brand_data`), so
    /// that an address there is nobody's own domain, a dealing with one
    /// address there vouches for no other, and neither a face nor a rule
    /// names the whole domain (docs/words.md, "Brands").
    pub shared: Vec<String>,
    pub brands: Vec<Brand>,
}

impl Data {
    /// A file's text read; a later format, or text that does not read, is an error said in a sentence.
    pub fn parse(text: &str) -> Result<Data, String> {
        let mut data: Data = serde_json::from_str(text).map_err(|e| format!("the brand data does not read: {e}"))?;
        if data.format > FORMAT {
            return Err(format!("the brand data is of format {}, this Sioul reads {FORMAT}", data.format));
        }
        let claimed: Vec<(usize, String)> = data.brands.iter().enumerate().flat_map(|(i, b)| b.claim_names.iter().map(move |n| (i, crate::words::folded(n)))).filter(|(_, n)| !n.is_empty()).collect();
        for (i, brand) in data.brands.iter_mut().enumerate() {
            let others: Vec<&str> = claimed.iter().filter(|(j, _)| *j != i).map(|(_, n)| n.as_str()).collect();
            brand.alias_names = aliases(brand, &others);
        }
        Ok(data)
    }

    /// The brands a person of these countries reads: theirs and the worldwide ones, in the file's order.
    pub fn in_use<'a, 'b>(&'a self, countries: &'b [String]) -> impl Iterator<Item = &'a Brand> {
        self.brands.iter().filter(move |b| b.read_in(countries))
    }

    /// The brand that claims this name, one of its `claim_names` or of its
    /// `alias_names`, compared folded.
    pub fn claiming(&self, name: &str) -> Option<&Brand> {
        let name = crate::words::folded(name);
        self.brands.iter().find(|b| b.claim_names.iter().chain(&b.alias_names).any(|n| crate::words::folded(n) == name))
    }
}

/// The other names of `brand` it may be borrowed by (`Brand::alias_names`):
/// each holds one of its `claim_names` as whole words, and more words than
/// that name ("Apple Inc." for "Apple"), and holds none of `others` (every
/// other brand's claim names, folded), so that an alias never joins another
/// brand's name ("La Poste", an alias of a Swiss brand, stays France's) nor
/// makes the brand's own mail claim another ("BRED Banque Populaire" from
/// bred.fr would claim Banque Populaire). Wikidata's other names that hold
/// none of its own (a description, an old name, a common phrase: "Point
/// Relais", "Allocations familiales") are left out: a stranger's genuine
/// mail may bear them.
fn aliases(brand: &Brand, others: &[&str]) -> Vec<String> {
    let words = |text: &str| text.split(|c: char| !crate::text::is_word_char(c)).filter(|w| !w.is_empty()).count();
    let own: Vec<(String, usize)> = brand.claim_names.iter().map(|n| (crate::words::folded(n), words(n.as_str()))).filter(|(n, _)| !n.is_empty()).collect();
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for name in brand.names.values().flatten() {
        let name = name.trim();
        let key = crate::words::folded(name);
        if key.is_empty() || seen.contains(&key) || own.iter().any(|(n, _)| *n == key) {
            continue;
        }
        let folded: Vec<char> = key.chars().collect();
        let count = words(name);
        if own.iter().any(|(n, w)| count > *w && crate::text::find_word(&folded, n, 0).is_some()) && !others.iter().any(|n| crate::text::find_word(&folded, n, 0).is_some()) {
            seen.push(key);
            out.push(name.to_string());
        }
    }
    out
}

/// The file built in. One that does not read (it is checked by the tests and
/// by `tools/brands/test_generate.py`) gives no brand, said once on stderr:
/// the packs' brands still count.
pub fn shipped() -> &'static Data {
    static DATA: LazyLock<Data> = LazyLock::new(|| {
        Data::parse(SHIPPED).unwrap_or_else(|e| {
            eprintln!("sioul: {e}");
            Data::default()
        })
    });
    &DATA
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The file shipped reads, in this Sioul's format, and stays under its
    /// bound (`MOST_BYTES`, tools/brands/README.md).
    #[test]
    fn the_shipped_file_stays_small() {
        assert!(SHIPPED.len() < MOST_BYTES, "{} bytes", SHIPPED.len());
        let data = Data::parse(SHIPPED).unwrap();
        assert_eq!(data.format, FORMAT);
        assert!(data.brands.len() > 100, "{}", data.brands.len());
        assert!(data.brands.iter().all(|b| !b.claim_names.is_empty() && !b.domains.is_empty() && b.confidence.is_some()));
    }

    /// The sources it was made from are shippable, each with its licence
    /// and the date it was read, attributed where the licence asks.
    #[test]
    fn its_sources_are_shippable_and_attributed() {
        let data = shipped();
        for never in ["phishtank", "tranco", "openphish", "apwg"] {
            assert!(!SHIPPED.to_lowercase().contains(never), "{never}");
        }
        for key in ["wikidata", "phishpedia", "zenodo", "dinum", "misp", "dns"] {
            let source = data.sources.get(key).unwrap_or_else(|| panic!("{key}"));
            assert!(!source.licence.is_empty() && !source.read.is_empty(), "{key}");
        }
        assert!(data.sources["zenodo"].attribution.as_deref().unwrap_or("").contains("Putra"));
        assert!(data.sources["dinum"].attribution.as_deref().unwrap_or("").contains("DINUM"));
    }

    /// A person of France reads France's brands and the worldwide ones,
    /// never another country's alone.
    #[test]
    fn the_brands_of_your_countries_and_the_worldwide_ones() {
        let data = shipped();
        let france = vec!["FR".to_string()];
        let used: Vec<&Brand> = data.in_use(&france).collect();
        assert!(used.iter().any(|b| b.claim_names.iter().any(|n| n == "Leclerc")), "a French retailer");
        assert!(used.iter().any(|b| b.worldwide && !b.countries.iter().any(|c| c == "FR")), "a worldwide brand of another country");
        assert!(used.iter().all(|b| b.worldwide || b.countries.iter().any(|c| c == "FR")));
        let none: Vec<String> = Vec::new();
        assert!(data.in_use(&none).all(|b| b.worldwide));
    }

    /// A brand's other names that hold one of its own and say more are its
    /// aliases ("Apple Inc."), found by `claiming`; never one that holds
    /// another brand's name ("La Poste", an alias of a Swiss brand, "BRED
    /// Banque Populaire"), nor a phrase that holds none of its own, nor its
    /// own name again (15 December 2026).
    #[test]
    fn a_brand_s_aliases_hold_its_own_name_and_no_other() {
        let data = shipped();
        let apple = data.claiming("Apple").unwrap();
        assert!(apple.alias_names.iter().any(|n| n == "Apple Inc."), "{:?}", apple.alias_names);
        assert_eq!(data.claiming("apple inc.").map(|b| b.id.as_str()), Some(apple.id.as_str()));
        assert!(data.claiming("La Poste").unwrap().countries.iter().any(|c| c == "FR"), "France's, not the Swiss alias's");
        for brand in &data.brands {
            for alias in &brand.alias_names {
                let alias = crate::words::folded(alias);
                assert!(alias != "la poste" && !alias.contains("bred banque populaire"), "{}: {alias}", brand.id);
            }
        }
        let one = Data::parse(r#"{"format": 1, "brands": [
            {"id": "exemple", "claim_names": ["Exemple"], "names": {"en": ["Exemple", "Exemple SA", "Groupe Exemple Autre", "Point Relais"], "fr": ["EXEMPLE SA", "Exempleur Groupe"]}, "domains": [{"domain": "exemple.example", "sends": true}], "confidence": "high"},
            {"id": "autre", "claim_names": ["Autre"], "domains": [{"domain": "autre.example", "sends": true}], "confidence": "high"}]}"#).unwrap();
        assert_eq!(one.brands[0].alias_names, ["Exemple SA"]);
        assert!(one.brands[1].alias_names.is_empty());
        assert_eq!(one.claiming("exemple sa").map(|b| b.id.as_str()), Some("exemple"));
        assert!(!serde_json::to_string(&one.brands[1]).unwrap().contains("alias_names"), "never written when there is none");
    }

    /// A later format is left aside whole; a text that does not read is an error.
    #[test]
    fn a_later_format_is_left_aside() {
        assert!(Data::parse(r#"{"format": 2, "brands": []}"#).is_err());
        assert!(Data::parse("not json").is_err());
        let one = Data::parse(r#"{"format": 1, "brands": [{"id": "exemple", "claim_names": ["Exemple"], "domains": [{"domain": "exemple.example", "sends": true}], "confidence": "medium"}]}"#).unwrap();
        assert!(!one.brands[0].moves());
        assert_eq!(one.claiming("EXEMPLE").map(|b| b.id.as_str()), Some("exemple"));
    }
}
