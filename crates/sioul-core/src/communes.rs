// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! France's communes, shipped with Sioul (`data/communes-FR.tsv.gz`): each
//! commune's official code (INSEE's "code officiel géographique"), its name,
//! its postal codes and, where the table holds it, its centre, one line each,
//! `code<TAB>name<TAB>postcodes<TAB>latitude,longitude`. Made
//! on 15 December 2026 (the centres on 30 December, to about a hundred metres)
//! from geo.api.gouv.fr's `/communes` (INSEE's code
//! officiel géographique and La Poste's base officielle des codes postaux,
//! both under Licence Ouverte 2.0); 34,969 communes, 520 KB compressed.
//!
//! A town named by a task, an appointment or a card becomes its commune's
//! code here, on the device: the State's directory of public services is
//! then asked by that code alone, never by the town's name
//! (`publicservices`, docs/tasks.md "Public services' hours").

use std::io::Read;

/// The table, compressed.
const TABLE: &[u8] = include_bytes!("../data/communes-FR.tsv.gz");

/// One commune.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Commune {
    /// Its official code, five characters: "38185", "2A004".
    pub code: String,
    pub name: String,
    pub postcodes: Vec<String>,
    /// Its centre, latitude and longitude: a town, never a street (`itinerary`).
    pub centre: Option<crate::itinerary::Point>,
}

impl Commune {
    /// Its département's code: "38", "2A", "971" overseas.
    pub fn department(&self) -> &str {
        let digits = if self.code.starts_with("97") { 3 } else { 2 };
        self.code.get(..digits).unwrap_or(&self.code)
    }
}

/// Every commune, read from the shipped table each time it is asked (a few
/// milliseconds): asked only when a lookup is about to be made, never kept
/// in the program.
pub fn all() -> Vec<Commune> {
    let mut text = String::new();
    if flate2::read::GzDecoder::new(TABLE).read_to_string(&mut text).is_err() {
        return Vec::new();
    }
    read(&text)
}

/// The table's lines read.
pub fn read(text: &str) -> Vec<Commune> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let code = parts.next()?.trim();
            let name = parts.next()?.trim();
            let postcodes = parts.next().unwrap_or("").split(',').map(str::trim).filter(|p| !p.is_empty()).map(String::from).collect();
            let centre = parts.next().and_then(|c| c.split_once(',')).and_then(|(lat, lon)| crate::itinerary::Point::at(lat.trim().parse().ok()?, lon.trim().parse().ok()?, true));
            (!code.is_empty() && !name.is_empty()).then(|| Commune { code: code.to_string(), name: name.to_string(), postcodes, centre })
        })
        .collect()
}

/// A name as it is compared: folded (capitals and accents aside), every run
/// of what is no letter nor digit one space: "Saint-Malo" and "saint malo",
/// "L'Haÿ-les-Roses" and "l hay les roses" are one.
pub fn key(text: &str) -> String {
    let folded: String = crate::text::fold(text).into_iter().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    folded.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The communes of this name (`key`), those with this postal code when one is
/// given; with a département given, those of it when there are several.
pub fn named<'a>(all: &'a [Commune], name: &str, postcode: Option<&str>, department: Option<&str>) -> Vec<&'a Commune> {
    let wanted = key(name);
    if wanted.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<&Commune> = all.iter().filter(|c| key(&c.name) == wanted).collect();
    if let Some(code) = postcode {
        let with: Vec<&Commune> = found.iter().copied().filter(|c| c.postcodes.iter().any(|p| p == code)).collect();
        if !with.is_empty() {
            found = with;
        }
    }
    narrowed(found, department)
}

/// The communes of a postal code; of those, the one named so when a name is given.
pub fn of_postcode<'a>(all: &'a [Commune], postcode: &str, name: Option<&str>) -> Vec<&'a Commune> {
    let found: Vec<&Commune> = all.iter().filter(|c| c.postcodes.iter().any(|p| p == postcode)).collect();
    match name.map(key).filter(|n| !n.is_empty()) {
        Some(wanted) => {
            let same: Vec<&Commune> = found.iter().copied().filter(|c| key(&c.name) == wanted).collect();
            if same.is_empty() { found } else { same }
        }
        None => found,
    }
}

/// Several communes of one name: those of the département given, when that
/// leaves any.
fn narrowed<'a>(found: Vec<&'a Commune>, department: Option<&str>) -> Vec<&'a Commune> {
    match department {
        Some(department) if found.len() > 1 => {
            let here: Vec<&Commune> = found.iter().copied().filter(|c| c.department() == department).collect();
            if here.is_empty() { found } else { here }
        }
        _ => found,
    }
}

/// A five-digit postal code on a line of a place, and the town after it:
/// "99999 Exempleville" gives ("99999", "Exempleville").
pub fn postcode_in(place: &str) -> Option<(String, String)> {
    place.split(['\n', ',']).map(str::trim).find_map(|part| {
        let mut words = part.split_whitespace();
        while let Some(word) = words.next() {
            if word.len() == 5 && word.chars().all(|c| c.is_ascii_digit()) {
                return Some((word.to_string(), words.collect::<Vec<_>>().join(" ")));
            }
        }
        None
    })
}

/// The commune that free words of a place name (`itinerary`): by its postal code, the town after it
/// choosing among several; else, in the département `home` alone, the longest run of whole words
/// that is one commune's name. None when nothing says it, or several could be meant: many communes
/// bear a common word.
pub fn town_in<'a>(all: &'a [Commune], words: &str, home: Option<&str>) -> Option<&'a Commune> {
    let one = |found: Vec<&'a Commune>| if let [one] = found.as_slice() { Some(*one) } else { None };
    if let Some((code, town)) = postcode_in(words) {
        return one(of_postcode(all, &code, Some(town.as_str()).filter(|t| !t.trim().is_empty())));
    }
    let home = home?;
    let said = key(words);
    let said: Vec<&str> = said.split_whitespace().collect();
    let names: Vec<(String, &Commune)> = all.iter().filter(|c| c.department() == home).map(|c| (key(&c.name), c)).collect();
    for n in (1..=said.len()).rev() {
        let runs: Vec<String> = said.windows(n).map(|run| run.join(" ")).collect();
        let mut found: Vec<&Commune> = names.iter().filter(|(name, _)| runs.contains(name)).map(|(_, c)| *c).collect();
        found.dedup_by(|a, b| a.code == b.code);
        if !found.is_empty() {
            return one(found);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_table_reads() {
        let all = all();
        assert!(all.len() > 34_000, "{}", all.len());
        let grenoble = named(&all, "grenoble", None, None);
        assert_eq!(grenoble.len(), 1);
        assert_eq!(grenoble[0].code, "38185");
        assert_eq!(grenoble[0].department(), "38");
        // Its centre, and nearly every other's.
        assert!(grenoble[0].centre.is_some_and(|p| p.coarse && crate::itinerary::Point::at(45.19, 5.72, false).is_some_and(|there| p.metres(there) < 5000.0)));
        assert!(all.iter().filter(|c| c.centre.is_some()).count() > 34_900);
        // Hyphens, apostrophes and accents aside.
        assert!(!named(&all, "SAINT ETIENNE", None, None).is_empty());
        assert_eq!(key("L’Haÿ-les-Roses"), "l hay les roses");
    }

    #[test]
    fn one_name_several_communes() {
        let table = "01001\tExempleville\t01400\n02001\tExempleville\t02100\n03001\tAutreville\t03100,03200\n";
        let all = read(table);
        assert_eq!(named(&all, "Exempleville", None, None).len(), 2, "two of one name: no choice made");
        assert_eq!(named(&all, "exempleville", Some("02100"), None)[0].code, "02001", "the postal code chooses");
        assert_eq!(named(&all, "Exempleville", None, Some("01"))[0].code, "01001", "your département chooses");
        assert_eq!(of_postcode(&all, "03200", None)[0].code, "03001");
        assert_eq!(of_postcode(&all, "01400", Some("Exempleville")).len(), 1);
        assert_eq!(postcode_in("1 place de l'Exemple\n99999 Exempleville"), Some(("99999".into(), "Exempleville".into())));
        assert_eq!(postcode_in("12 rue de l'Exemple, 99999 Exempleville"), Some(("99999".into(), "Exempleville".into())));
        assert_eq!(postcode_in("Exempleville"), None);
    }

    /// A town in free words: by its postal code anywhere, by its name in the home's département
    /// alone, the longest run of words; several of one name give none.
    #[test]
    fn a_town_in_free_words() {
        let all = read("01001\tExempleville\t01400\t45.5,5.25\n01002\tExempleville sur Test\t01410\n02001\tOrange\t02100\n01003\tDoublon\t01420\n01004\tDoublon\t01430\n");
        let town = |words: &str| town_in(&all, words, Some("01")).map(|c| c.code.as_str());
        assert_eq!(town("La Boutique, Exempleville"), Some("01001"));
        assert_eq!(town("La Boutique à Exempleville-sur-Test"), Some("01002"));
        assert_eq!(town("La Boutique, 02100 Orange"), Some("02001"));
        assert_eq!((town("La carte orange"), town("Doublon"), town("La Boutique")), (None, None, None));
        assert_eq!(town_in(&all, "Exempleville", None), None, "no département said");
        assert_eq!((all[0].centre, all[1].centre), (crate::itinerary::Point::at(45.5, 5.25, true), None));
    }
}
