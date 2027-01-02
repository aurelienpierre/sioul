// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What clients and invoices write the same way: a postal address, an
//! identifier, who is billed (`Party`), and the one table of countries
//! (docs/clients.md, "The door with invoices"). It depends on neither side,
//! and both name it. In a file these are written as they always were: a
//! client's `[billing]`, a profile, a draft and an issued record keep the
//! same keys in the same order.

use serde::{Deserialize, Serialize};

/// A postal address, structured (BG-5, BG-8, BG-15), with its ISO 3166-1 country.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Address {
    /// Street lines.
    #[serde(default)]
    pub lines: Vec<String>,
    #[serde(default)]
    pub postcode: String,
    #[serde(default)]
    pub city: String,
    #[serde(default)]
    pub country: String,
}

impl Address {
    /// An address written on lines, as an envelope has it: kept as lines.
    pub fn from_text(text: &str) -> Address {
        Address { lines: text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect(), ..Address::default() }
    }

    pub fn is_empty(&self) -> bool {
        self.lines.iter().all(|l| l.trim().is_empty()) && self.postcode.trim().is_empty() && self.city.trim().is_empty()
    }

    /// The address on lines: its street, then postcode and city; its
    /// country, when it is not `home`'s, by its name in `language` (G17).
    pub fn text(&self, home: &str, language: &str) -> String {
        let mut out: Vec<String> = self.lines.iter().filter(|l| !l.trim().is_empty()).cloned().collect();
        let town = [self.postcode.trim(), self.city.trim()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
        if !town.is_empty() {
            out.push(town);
        }
        if !self.country.trim().is_empty() && !self.country.trim().eq_ignore_ascii_case(home.trim()) {
            out.push(country(&self.country).map_or_else(|| self.country.trim().to_uppercase(), |c| c.name(language).to_string()));
        }
        out.join("\n")
    }
}

/// An identifier: its kind (a preset's: "siren", "vat", "steuernummer"), its
/// value, and whether it is printed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Identifier {
    pub kind: String,
    pub value: String,
    #[serde(default = "printed")]
    pub printed: bool,
}

fn printed() -> bool {
    true
}

/// Who is billed: what a client's billing identity gives, and what an
/// invoice freezes at issue (BG-7).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
// What a file that does not read is said with: as it was before the type had this name.
#[serde(expecting = "struct Client")]
pub struct Party {
    /// "business", "consumer", "public".
    #[serde(default = "business")]
    pub kind: String,
    /// As printed; an organisation and a person on two lines.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub address: Address,
    /// Where goods go, when not the address (BG-15).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery: Option<Address>,
    #[serde(default)]
    pub ids: Vec<Identifier>,
    /// Where its invoices are mailed.
    #[serde(default)]
    pub email: String,
}

fn business() -> String {
    "business".into()
}

impl Party {
    pub fn id(&self, kind: &str) -> Option<&str> {
        self.ids.iter().find(|i| i.kind == kind && !i.value.trim().is_empty()).map(|i| i.value.as_str())
    }

    /// Billed as a business (or a public body): the late-payment lines apply.
    pub fn is_business(&self) -> bool {
        self.kind != "consumer"
    }

    /// Its first line: the organisation, else the person.
    pub fn first_line(&self) -> &str {
        self.name.lines().next().unwrap_or("")
    }
}

/// Whether an address without a country says none Sioul can read: its last
/// line is no postal line (no digit, so no postcode), and names no country
/// Sioul knows ("Narnia", "Québec"): where it is cannot be told. An address
/// whose last line is postal is written for the issuer's own post.
pub fn country_unsaid(address: &Address) -> bool {
    if !address.country.trim().is_empty() || !address.postcode.trim().is_empty() || !address.city.trim().is_empty() {
        return false;
    }
    address.lines.iter().rev().find(|l| !l.trim().is_empty()).is_some_and(|last| !last.chars().any(|c| c.is_ascii_digit()) && country(last).is_none())
}

/// A country invoices know (ISO 3166-1): its code, and its name in English and in French.
#[derive(Debug, PartialEq, Eq)]
pub struct Country {
    pub code: &'static str,
    pub en: &'static str,
    pub fr: &'static str,
}

impl Country {
    /// Its name as an invoice in `language` prints it: French, else English.
    pub fn name(&self, language: &str) -> &'static str {
        if language.starts_with("fr") { self.fr } else { self.en }
    }
}

/// Every country with its names (`data/countries.tsv`, from the iso-codes
/// project): code, English name, French name, other names.
const COUNTRIES: &str = include_str!("../data/countries.tsv");

/// The country `text` names: a code ("BE", "BEL"), or a name in English,
/// French, German, Spanish, Italian, Dutch, Portuguese or the country's own
/// languages ("Belgique", "Deutschland", "Maroc", "日本"); None for any other
/// text. The one table of countries: an invoice's checks, its zone and its
/// Factur-X data read it too.
pub fn country(text: &str) -> Option<&'static Country> {
    static TABLE: std::sync::OnceLock<(Vec<Country>, std::collections::HashMap<String, usize>)> = std::sync::OnceLock::new();
    let (list, names) = TABLE.get_or_init(|| {
        let mut list = Vec::new();
        let mut names = std::collections::HashMap::new();
        for line in COUNTRIES.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
            let mut fields = line.split('\t');
            let (Some(code), Some(en), Some(fr)) = (fields.next(), fields.next(), fields.next()) else { continue };
            let others = fields.next().unwrap_or("");
            let at = list.len();
            for name in [code, en, fr].into_iter().chain(others.split('|')) {
                names.entry(folded_name(name)).or_insert(at);
            }
            list.push(Country { code, en, fr });
        }
        (list, names)
    });
    let key = folded_name(text);
    if key.is_empty() {
        return None;
    }
    names.get(&key).map(|at| &list[*at])
}

/// A name as countries are looked up: folded, its ends' spaces and dots taken off.
fn folded_name(text: &str) -> String {
    let folded: String = crate::text::fold(text.trim()).into_iter().collect();
    folded.split_whitespace().collect::<Vec<_>>().join(" ").trim_matches(|c: char| c == '.' || c.is_whitespace()).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Who is billed, in a file: the bytes written before this type was of
    /// neither side, read and written again the same; a kind is not asked of
    /// a file that gives none, an identifier is printed unless it says no.
    #[test]
    fn a_party_is_written_as_it_always_was() {
        let text = r#"kind = "consumer"
name = """
Studio Lumen
Anna Exemple"""
email = "anna@example.org"

[address]
lines = ["1 rue de l’Exemple"]
postcode = "75002"
city = "Paris"
country = "FR"

[delivery]
lines = []
postcode = ""
city = "Lyon"
country = ""

[[ids]]
kind = "siren"
value = "904 123 452"
printed = false
"#;
        let party: Party = toml::from_str(text).unwrap();
        assert_eq!(toml::to_string(&party).unwrap(), text);
        assert_eq!((party.first_line(), party.is_business(), party.ids[0].printed, party.delivery.as_ref().map(|d| d.city.as_str())), ("Studio Lumen", false, false, Some("Lyon")));
        let bare: Party = toml::from_str("ids = [{ kind = \"siren\", value = \"1\" }]").unwrap();
        assert_eq!((bare.kind.as_str(), bare.ids[0].printed, bare.delivery), ("business", true, None));
        assert!(toml::from_str::<std::collections::BTreeMap<String, Party>>("client = \"x\"").unwrap_err().to_string().contains("expected struct Client"), "said as before");
    }
}
