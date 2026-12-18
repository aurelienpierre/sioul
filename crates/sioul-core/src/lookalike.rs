// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Senders who borrow a name: "lnfos PrimeVlDEO <info@unrelated.example>".
//!
//! A signature proves the domain, not the name shown before it. Phishing
//! writes a brand or a public service in the display name, often with
//! lookalike letters (l for I, 0 for O, rn for m, Cyrillic а for a), and sends
//! from any domain. Names are compared by their skeleton, as Unicode's
//! confusable detection does (UTS #39 §4): both sides are reduced to one
//! prototype per family of lookalike letters. A brand named by a sender
//! outside its own domains is an impersonation. A brand whose name is also
//! an everyday word or a place (`BrandWords::everyday`: Orange, Apple, La
//! Poste…) is borrowed only when its name stands alone, or beside the words
//! of a service ("Apple Support", "Amazon.com"), so that "Orange County
//! Library" or "Apple Pie Bakery" borrow nothing; any other brand counts
//! anywhere in a name ("Crédit Agricole Nord de France", "PayPal Kundendienst").

//!
//! Three places carry a claim (docs/porch.md, "Forged mail"): the display
//! name, its words apart or run together ("ServiceExemple", "lnfoAmeIi": a
//! brand and the words of a service written as one); a domain or an address
//! written in the display name that is not the sender's ("Exemple.gouv.example"
//! from elsewhere); and the subject's leading tag (`[EXEMPLE] …`, `Exemple: …`).
//! A brand named later in a subject is no claim: genuine mail names other
//! brands all the time ("your payment at Exemple").

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, OnceLock};

use crate::words::BrandWords;

/// A display name claiming a brand, or one of your own domains, that its address does not belong to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Impersonation {
    pub brand: String,
    pub domain: String,
    /// Where the claim was read.
    pub claim: Claim,
}

/// Where a message claims an identity that is not its sender's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim {
    /// Its display name names a brand or one of your domains.
    Name,
    /// Its display name shows another domain, or an address at one.
    NameDomain,
    /// Its subject opens with a brand's tag: `[Exemple] …`, `Exemple: …`.
    Subject,
}

impl Claim {
    /// The word naming it, for messages and the command line: "name", "name-domain", "subject".
    pub fn as_str(self) -> &'static str {
        match self {
            Claim::Name => "name",
            Claim::NameDomain => "name-domain",
            Claim::Subject => "subject",
        }
    }
}

/// The domains of your own addresses that can be impersonated: not those of
/// mail providers millions share (`shared`, `words::BrandWords::shared`),
/// where an address makes the domain nobody's own.
pub fn own_domains<'a>(shared: &[String], addresses: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut domains: Vec<String> = addresses
        .into_iter()
        .filter_map(|a| a.rsplit_once('@').map(|(_, d)| d.to_ascii_lowercase()))
        .filter(|d| !shared.iter().any(|s| s.trim().eq_ignore_ascii_case(d)))
        .collect();
    domains.sort();
    domains.dedup();
    domains
}

/// Whether a sender's display name claims a brand, or one of `own` (your domains),
/// from outside its domains. `brands`: the brands and public services, by the
/// words of their name, and their domains (a sender in one of them or below
/// it is genuine), and the words of a service, which a fake name wraps a brand
/// or a domain in ("PayPal Service", "janedoe.example Mail Admin";
/// `words::BrandWords`). A brand is claimed when its words are in the name
/// (`names`), apart or run together with words of a service ("ServiceExemple");
/// an everyday one, when its name stands alone or beside such words only
/// (`borrows`). A name that shows a domain, or an address at one, whose
/// registered domain is not the sender's claims that domain (`written_domain`).
pub fn impersonation(brands: &crate::words::BrandWords, name: Option<&str>, domain: Option<&str>, own: &[String]) -> Option<Impersonation> {
    let name = name?;
    let domain = domain?.to_ascii_lowercase();
    let raw = words(name);
    let words: Vec<String> = raw.iter().map(|w| skeleton(w)).collect();
    let tables = Index::tables(brands);
    let brand = tables
        .named(&words)
        .into_iter()
        .map(|at| &brands.brands[at])
        .filter(|(brand, domains)| claims_brand(brands, &tables, brand, domains, &raw, &words))
        .find(|(_, domains)| !inside(&domain, domains))
        .map(|(brand, _)| Impersonation { brand: brand.to_string(), domain: domain.clone(), claim: Claim::Name });
    brand
        .or_else(|| {
            own.iter()
                .find(|mine| !inside(&domain, std::slice::from_ref(mine)) && claims_own(&brands.service_words, &words, mine))
                .map(|mine| Impersonation { brand: mine.clone(), domain: domain.clone(), claim: Claim::Name })
        })
        .or_else(|| written_domain(brands, name, &domain).map(|written| Impersonation { brand: written, domain: domain.clone(), claim: Claim::NameDomain }))
}

/// `impersonation`, then the subject's leading tag (`subject_claim`): what the
/// Porch asks of a stranger's message. Mail of a mailing list (`list`)
/// claims by its name's words alone: a list writes its posters' addresses
/// in its names ("'jane@corp.example' via Group") and its own tag at the
/// start of every subject, neither of which is the list claiming anyone.
pub fn claimed(brands: &crate::words::BrandWords, name: Option<&str>, subject: &str, domain: Option<&str>, own: &[String], list: bool) -> Option<Impersonation> {
    if list {
        let named = impersonation(brands, name, domain, own)?;
        return (named.claim == Claim::Name).then_some(named);
    }
    impersonation(brands, name, domain, own).or_else(|| {
        let domain = domain?.to_ascii_lowercase();
        subject_claim(brands, subject, &domain).map(|brand| Impersonation { brand, domain, claim: Claim::Subject })
    })
}

/// A stranger's display name that is one of your own addresses: the whole
/// address written in it, or, as one word, its part before the "@" (dots
/// and the like aside, six letters or digits at least: "janedoe42",
/// "jane.doe.42"), from an address that is not yours (`from`). The fake
/// "your account will be deleted" signs with your own name at a provider
/// millions share, where your domain is nobody's. A name of several words
/// ("Jane Doe") is a person's, never a claim.
pub fn own_address_claimed(name: Option<&str>, from: Option<&str>, own_addresses: &[String]) -> Option<Impersonation> {
    let name = name?.trim();
    let from = from?.trim().to_ascii_lowercase();
    let domain = from.rsplit_once('@').map(|(_, d)| d.to_string())?;
    if name.is_empty() || own_addresses.iter().any(|a| a.trim().eq_ignore_ascii_case(&from)) {
        return None;
    }
    let lower = name.to_lowercase();
    let compact = |text: &str| -> String { skeleton(&text.chars().filter(|c| c.is_alphanumeric()).collect::<String>()) };
    let one_word = !name.chars().any(char::is_whitespace);
    own_addresses
        .iter()
        .map(|a| a.trim().to_ascii_lowercase())
        .find(|mine| {
            let local = mine.rsplit_once('@').map_or("", |(l, _)| l);
            let local = compact(local);
            lower.contains(mine.as_str()) || (one_word && local.chars().count() >= 6 && compact(name) == local)
        })
        .map(|mine| Impersonation { brand: mine, domain, claim: Claim::Name })
}

/// The known identity whose own domain `domain` is, by its name: a brand's
/// or a public service's (`brands`), else the domain of one of your
/// addresses (your provider's, your own: `own_addresses`). A check that
/// fails on such a domain usurps that identity (the owner's decision of 16
/// December 2026, question 28), while a failure on anyone else's domain is
/// only "not confirmed": servers set up wrongly, forwards and lists cause it
/// too. None for any other domain.
pub fn identity_of(brands: &crate::words::BrandWords, domain: Option<&str>, own_addresses: &[String]) -> Option<String> {
    let domain = domain?.trim().trim_end_matches('.').to_ascii_lowercase();
    if domain.is_empty() {
        return None;
    }
    if let Some(at) = Index::tables(brands).at_domain(&domain).first() {
        return Some(brands.brands[*at].0.clone());
    }
    own_addresses.iter().filter_map(|a| a.trim().rsplit_once('@').map(|(_, d)| d.to_ascii_lowercase())).find(|d| inside(&domain, std::slice::from_ref(d)))
}

/// Whether a name (`raw`: its words as written; `words`: their skeletons)
/// claims `brand`, whose domains are `domains`: a brand whose name is also an
/// everyday word or a place (`BrandWords::everyday`) only alone or beside the
/// words of a service (`borrows`); a brand whose name is also a first name
/// people sign with (`BrandWords::first_names`: "Alan", "Lydia") only beside
/// those words or a label of its domains, never alone, since a stranger who
/// signs "Lydia" is a person (review 2, SF5); any other brand anywhere in the
/// name (`names`).
fn claims_brand(brands: &crate::words::BrandWords, tables: &Tables, brand: &str, domains: &[String], raw: &[String], words: &[String]) -> bool {
    let service = tables.service.as_slice();
    let fillers = fillers_for(brands, brand, domains, service, words);
    let named = crate::words::folded(brand);
    if tables.first_names.contains(&named) {
        let wanted = words_of_brand(brand);
        let alone = words == wanted.as_slice() || (words.len() == 1 && words[0] == wanted.concat());
        !alone && borrows(raw, words, brand, domains, service, &fillers)
    } else if tables.everyday.contains(&named) {
        borrows(raw, words, brand, domains, service, &fillers)
    } else {
        names(words, brand, &fillers)
    }
}

/// The brands in hash tables: by the words of their names, by their domains,
/// and the lists that say how a name is claimed. Made once for the words in use
/// (`BrandWords::index`), so that a message looks its sender up instead of going
/// through every brand (18 December 2026: 74 ms a message on a real profile).
#[derive(Debug, Default)]
struct Tables {
    /// What the tables were made from (`size`): made again once the lists changed.
    size: [usize; 5],
    /// Each brand's name as one skeleton, and the brands so named, by their place in the list.
    names: HashMap<String, Vec<usize>>,
    /// The longest of them, in bytes, and the most words one has.
    longest: usize,
    most_words: usize,
    /// Each domain, and the brands it is of.
    domains: HashMap<String, Vec<usize>>,
    first_names: HashSet<String>,
    everyday: HashSet<String>,
    /// The words of a service, as skeletons.
    service: Vec<String>,
}

impl Tables {
    fn size(brands: &BrandWords) -> [usize; 5] {
        [brands.brands.len(), brands.brands.iter().map(|(_, domains)| domains.len()).sum(), brands.first_names.len(), brands.everyday.len(), brands.service_words.len()]
    }

    fn of(brands: &BrandWords) -> Tables {
        let set = |list: &[String]| list.iter().map(|b| crate::words::folded(b)).collect();
        let mut tables = Tables { size: Tables::size(brands), first_names: set(&brands.first_names), everyday: set(&brands.everyday), service: brands.service_words.iter().map(|w| skeleton(w)).collect(), ..Tables::default() };
        for (at, (brand, domains)) in brands.brands.iter().enumerate() {
            let words = words_of_brand(brand);
            let joined = words.concat();
            if !joined.is_empty() {
                tables.longest = tables.longest.max(joined.len());
                tables.most_words = tables.most_words.max(words.len());
                tables.names.entry(joined).or_default().push(at);
            }
            for domain in domains.iter().map(|d| d.trim().to_ascii_lowercase()).filter(|d| !d.is_empty()) {
                tables.domains.entry(domain).or_default().push(at);
            }
        }
        tables
    }

    /// The brands a name (`words`, skeletons) holds, in the list's order: their words one
    /// after the other, or run together inside a word. `claims_brand` then judges each.
    fn named(&self, words: &[String]) -> BTreeSet<usize> {
        let mut found = BTreeSet::new();
        let mut look = |text: &str| found.extend(self.names.get(text).into_iter().flatten().copied());
        for start in 0..words.len() {
            let mut joined = words[start].clone();
            for word in words[start + 1..].iter().take(self.most_words.saturating_sub(1)) {
                joined.push_str(word);
                look(&joined);
            }
        }
        for word in words {
            let ends: Vec<usize> = word.char_indices().map(|(at, _)| at).chain([word.len()]).collect();
            for (n, &from) in ends.iter().enumerate() {
                for &to in ends[n + 1..].iter().take_while(|&&to| to - from <= self.longest) {
                    look(&word[from..to]);
                }
            }
        }
        found
    }

    /// The brands `domain` is of, itself or a domain above it, in the list's order.
    fn at_domain(&self, domain: &str) -> BTreeSet<usize> {
        std::iter::successors(Some(domain), |d| d.split_once('.').map(|(_, above)| above)).filter_map(|d| self.domains.get(d)).flatten().copied().collect()
    }
}

/// The brands' tables, kept beside the words they are made from: a copy of the
/// words makes its own, and they count for nothing when two words are compared.
#[derive(Debug, Default)]
pub struct Index(OnceLock<Arc<Tables>>);

impl Index {
    fn tables(brands: &BrandWords) -> Arc<Tables> {
        let kept = brands.index.0.get_or_init(|| Arc::new(Tables::of(brands)));
        if kept.size == Tables::size(brands) { Arc::clone(kept) } else { Arc::new(Tables::of(brands)) }
    }
}

impl Clone for Index {
    fn clone(&self) -> Self {
        Index::default()
    }
}

impl PartialEq for Index {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// Whether `domain` is one of `domains` or below one.
fn inside(domain: &str, domains: &[String]) -> bool {
    domains.iter().map(|d| d.trim().to_ascii_lowercase()).any(|d| !d.is_empty() && (domain == d || domain.ends_with(&format!(".{d}"))))
}

/// `fillers`, only where a word of the name holds the brand's name with
/// more around it: nothing to make for the other brands.
fn fillers_for(brands: &crate::words::BrandWords, brand: &str, domains: &[String], service: &[String], words: &[String]) -> Vec<String> {
    let joined = words_of_brand(brand).concat();
    let inside_a_word = !joined.is_empty() && words.iter().any(|w| w.len() > joined.len() && w.contains(&joined));
    if inside_a_word { fillers(brands, domains, service) } else { Vec::new() }
}

/// What may stand run together with a brand's name in one word: the words
/// of a service of four letters or more ("info", "support", "service"; a
/// shorter one would make "Amelia" Ameli and "a"), and the names of the
/// brands that share its domains ("PrimeAMZ": both Amazon's), as skeletons.
fn fillers(brands: &crate::words::BrandWords, domains: &[String], service: &[String]) -> Vec<String> {
    let mut fillers: Vec<String> = service.iter().filter(|w| w.chars().count() >= 4).cloned().collect();
    let shares = |theirs: &[String]| theirs.iter().any(|d| domains.iter().any(|m| m.trim().eq_ignore_ascii_case(d.trim())));
    fillers.extend(brands.brands.iter().filter(|(_, theirs)| shares(theirs)).map(|(name, _)| words_of_brand(name).concat()).filter(|n| !n.is_empty()));
    fillers.sort();
    fillers.dedup();
    fillers
}

/// Whether `word` is `brand` and `fillers` written as one, the brand at least
/// once, a run of digits anywhere ("ServiceExemple", "lnfoAmeIi",
/// "Exemple24"; 0, 1 and 5 are letters to the skeleton): "Amélie" is not
/// Ameli, "Orangescrum" not Orange.
fn run_together(word: &str, brand: &str, fillers: &[String]) -> bool {
    if brand.is_empty() || word.len() <= brand.len() || !word.contains(brand) {
        return false;
    }
    // Reached at each byte: without the brand yet, and with it.
    let mut reached = vec![[false, false]; word.len() + 1];
    reached[0][0] = true;
    for at in 0..word.len() {
        for seen in [false, true] {
            if !reached[at][usize::from(seen)] {
                continue;
            }
            let rest = &word[at..];
            if rest.starts_with(brand) {
                reached[at + brand.len()][1] = true;
            }
            for filler in fillers.iter().filter(|f| !f.is_empty() && rest.starts_with(f.as_str())) {
                reached[at + filler.len()][usize::from(seen)] = true;
            }
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            if digits > 0 {
                reached[at + digits][usize::from(seen)] = true;
            }
        }
    }
    reached[word.len()][1]
}

/// The identity a display name claims by writing one of its domains, or an
/// address at one, when the sender is outside that identity's domains:
/// "Antai.gouv.example" from elsewhere claims the identity listing
/// `antai.gouv.example`. A domain no identity lists claims nothing ("Shop.com"
/// sending from the shop's new name, "Ansel.photos" from its host, one of
/// your own domains: about you, not a claim), and the identity that lists
/// the sender's domain too clears it ("impots.gouv.example" from
/// `dgfip.finances.gouv.example`, both its own). Only a name under a known
/// public suffix counts ("Mr.Smith" is a name), never one whose first label
/// is one letter ("E.Exemple": an initial).
fn written_domain(brands: &crate::words::BrandWords, name: &str, domain: &str) -> Option<String> {
    name.split(|c: char| c.is_whitespace() || "<>()[]{}|,;\"'«»".contains(c))
        .map(|token| token.rsplit('@').next().unwrap_or(token).trim_matches(|c: char| c == '.' || c == ':' || c == '!').to_lowercase())
        .filter(|token| looks_like_domain(token) && !inside(domain, std::slice::from_ref(token)))
        .find_map(|written| Index::tables(brands).at_domain(&written).into_iter().map(|at| &brands.brands[at]).find(|(_, theirs)| !inside(domain, theirs)).map(|(brand, _)| brand.clone()))
}

/// Labels of letters, digits and hyphens joined by dots, under a suffix the
/// Public Suffix List knows, the first label longer than one letter.
fn looks_like_domain(token: &str) -> bool {
    let labels: Vec<&str> = token.split('.').collect();
    labels.len() >= 2
        && labels.iter().all(|l| !l.is_empty() && l.len() <= 63 && l.chars().all(|c| c.is_alphanumeric() || c == '-') && !l.starts_with('-') && !l.ends_with('-'))
        && labels[0].chars().count() > 1
        && labels.last().is_some_and(|top| top.chars().any(char::is_alphabetic))
        && psl::suffix(token.as_bytes()).is_some_and(|s| s.is_known())
}

/// The brand a subject's leading tag claims from outside its domains: text
/// in brackets at its start (`[EXEMPLE] Votre compte`), or a few words
/// before a colon ("Exemple: votre boîte mail", "EXEMPLE : avis"), after any
/// spam tag your provider wrote ("***SPAM*** "). A reply's or a forward's
/// prefix ("Re:", "Fwd:") is no brand, and a brand named further on claims
/// nothing.
pub fn subject_claim(brands: &crate::words::BrandWords, subject: &str, domain: &str) -> Option<String> {
    let tag = leading_tag(subject)?;
    let raw = words(&tag);
    let words: Vec<String> = raw.iter().map(|w| skeleton(w)).collect();
    let tables = Index::tables(brands);
    tables
        .named(&words)
        .into_iter()
        .map(|at| &brands.brands[at])
        .filter(|(brand, domains)| claims_brand(brands, &tables, brand, domains, &raw, &words))
        .find(|(_, domains)| !inside(domain, domains))
        .map(|(brand, _)| brand.clone())
}

/// The subject's leading tag (`subject_claim`): its text, or none.
fn leading_tag(subject: &str) -> Option<String> {
    let mut rest = subject.trim_start();
    // A provider's spam tag first: "***SPAM*** ", "***Potentiel-SPAM*** ".
    while let Some(after) = rest.strip_prefix('*') {
        let stars = after.trim_start_matches('*');
        let close = stars.find('*')?;
        rest = stars[close..].trim_start_matches('*').trim_start();
    }
    if let Some(inside) = rest.strip_prefix('[') {
        let close = inside.find(']')?;
        return (close <= 60).then(|| inside[..close].to_string());
    }
    // "Exemple: …" is a sender naming itself; "Exemple : …", French typography's space
    // before the colon, is how French headlines and notes name a topic ("Apple : la
    // keynote", "URSSAF : échéance du 5"): no claim.
    let colon = rest.find(':')?;
    let spaced = rest[..colon].ends_with(char::is_whitespace);
    let head = rest[..colon].trim();
    let fits = !spaced && !head.is_empty() && head.len() <= 40 && head.split_whitespace().count() <= 4 && !head.contains(['[', ']', '(', ')']);
    fits.then(|| head.to_string())
}

/// A name made of nothing but your domain and service words: "janedoe",
/// "Mail Admin janedoe.example". Your own name in full ("Jane Doe") is not
/// your domain run together, and a name with any other word is someone's.
fn claims_own(service_words: &[String], words: &[String], domain: &str) -> bool {
    let labels: Vec<String> = domain.split('.').map(skeleton).collect();
    let main = &labels[0];
    let generic: Vec<String> = service_words.iter().map(|w| skeleton(w)).collect();
    words.iter().any(|w| w == main) && words.iter().all(|w| labels.contains(w) || generic.contains(w))
}

/// Whether the brand's words appear in the name: one after the other, run
/// together, or run together with `fillers` (`run_together`: "ServiceExemple").
fn names(words: &[String], brand: &str, fillers: &[String]) -> bool {
    let wanted: Vec<String> = words_of_brand(brand);
    if wanted.is_empty() {
        return false;
    }
    let joined = wanted.concat();
    let as_sequence = words.windows(wanted.len()).any(|w| w == wanted.as_slice());
    let together = words.iter().any(|w| *w == joined || run_together(w, &joined, fillers));
    as_sequence || together
}

/// Whether a name claims an everyday brand: its words are there, one after the other
/// or run together, and every other word of the name is a word of a service
/// (`service`, skeletons: "Support", "Service client", "Infos"), a number
/// ("Microsoft 365"), or a label of the brand's own domains ("Amazon.com",
/// "PayPal.fr"). The brand's name standing among other words ("Orange County
/// Library", "Apple Pie Bakery", "Café de la Poste") is someone else's name.
/// `raw`: the name's words as written; `words`: their skeletons.
fn borrows(raw: &[String], words: &[String], brand: &str, domains: &[String], service: &[String], fillers: &[String]) -> bool {
    let wanted: Vec<String> = words_of_brand(brand);
    if wanted.is_empty() {
        return false;
    }
    let joined = wanted.concat();
    // The words that are the brand's, wherever it is named.
    let mut theirs = vec![false; words.len()];
    let mut at = 0;
    while at < words.len() {
        if words[at..].starts_with(&wanted) {
            theirs[at..at + wanted.len()].iter_mut().for_each(|t| *t = true);
            at += wanted.len();
        } else {
            theirs[at] |= words[at] == joined || run_together(&words[at], &joined, fillers);
            at += 1;
        }
    }
    if !theirs.contains(&true) {
        return false;
    }
    let labels: Vec<String> = domains.iter().flat_map(|d| d.split('.').map(skeleton).collect::<Vec<_>>()).filter(|l| !l.is_empty()).collect();
    words.iter().zip(raw).zip(&theirs).all(|((word, written), &brand)| brand || service.contains(word) || labels.contains(word) || written.chars().all(|c| c.is_ascii_digit()))
}

fn words_of_brand(brand: &str) -> Vec<String> {
    words(brand).iter().map(|w| skeleton(w)).collect()
}

/// Words of a name, split on everything that is not a letter or a digit.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// One prototype per family of lookalike letters, lowercase and without accents:
/// "PrimeVlDEO" and "Prime Video" share "prlmevldeo".
fn skeleton(word: &str) -> String {
    let lower: String = word.chars().map(crate::text::fold_char).flat_map(char::to_lowercase).map(prototype).collect();
    lower.replace("rn", "m").replace("vv", "w")
}

fn prototype(c: char) -> char {
    match c {
        'i' | 'l' | '1' | '|' | 'ı' | 'ӏ' | 'і' | 'ι' => 'l',
        '0' | 'о' | 'ο' => 'o',
        'а' | 'α' => 'a',
        'е' | 'ε' => 'e',
        'р' | 'ρ' => 'p',
        'с' | 'ϲ' => 'c',
        'у' => 'y',
        'х' | 'χ' => 'x',
        'ѕ' => 's',
        'ԁ' => 'd',
        'ν' => 'v',
        '5' => 's',
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the packs built in (French and English, France).
    fn impersonation(name: Option<&str>, domain: Option<&str>, own: &[String]) -> Option<Impersonation> {
        super::impersonation(&crate::words::Words::builtin().brands, name, domain, own)
    }

    fn own_domains<'a>(addresses: impl IntoIterator<Item = &'a str>) -> Vec<String> {
        super::own_domains(&crate::words::Words::builtin().brands.shared, addresses)
    }

    #[test]
    fn a_brand_of_yours_added() {
        let config: crate::config::Config = toml::from_str("[words]\nlanguages = [\"en\"]\ncountries = []\n[words.brands.brands]\nadd = { \"Banque Exemple\" = [\"banque-exemple.example\"] }\n").unwrap();
        let yours = crate::words::Words::of(&config);
        assert!(impersonation(Some("Banque Exemple"), Some("phish.example"), &[]).is_none());
        assert!(super::impersonation(&yours.brands, Some("Banque Exemple Sécurité"), Some("phish.example"), &[]).is_some());
        assert!(super::impersonation(&yours.brands, Some("Banque Exemple"), Some("mail.banque-exemple.example"), &[]).is_none());
        // Without France among your countries, its public bodies are still read, to mark
        // (the owner's word of 15 December 2026: "use all available data").
        assert!(super::impersonation(&yours.brands, Some("Assurance Maladie"), Some("remboursement.example"), &[]).is_some());
    }

    /// Each message asks this of every brand: a folder's rows wait for it. the brands'
    /// lists were once folded whole for each brand and each message. The bound is wide, for a slow
    /// machine's debug build.
    #[test]
    fn many_messages_are_judged_at_once() {
        let words = crate::words::Words::builtin();
        let started = std::time::Instant::now();
        for n in 0..300 {
            let name = format!("Jane Doe {n}");
            assert!(super::claimed(&words.brands, Some(&name), "Le compte rendu: la suite", Some("example.org"), &[], false).is_none());
        }
        println!("300 messages judged in {:?}", started.elapsed());
        assert!(started.elapsed() < std::time::Duration::from_secs(8), "{:?}", started.elapsed());
    }

    /// The tables follow lists changed after they were made, in place or in a copy.
    #[test]
    fn a_brand_added_later_is_known() {
        let mut brands = crate::words::Words::builtin().brands.clone();
        let claimed = |brands: &crate::words::BrandWords| super::claimed(brands, Some("Zorvex"), "", Some("web.example"), &[], false).map(|i| i.brand);
        assert_eq!(claimed(&brands), None);
        brands.brands.insert(0, ("Zorvex".into(), vec!["zorvex.example".into()]));
        assert_eq!(claimed(&brands), Some("Zorvex".into()));
        assert_eq!(claimed(&brands.clone()), Some("Zorvex".into()));
        assert_eq!(super::identity_of(&brands, Some("mail.zorvex.example"), &[]), Some("Zorvex".into()));
    }

    /// The tables find every brand going through the whole list would: each brand's name
    /// alone, among other words, run together with others, and its domains.
    #[test]
    fn the_tables_find_what_the_whole_list_holds() {
        let words = crate::words::Words::builtin();
        let brands = &words.brands;
        let tables = super::Index::tables(brands);
        for (brand, domains) in &brands.brands {
            let joined = super::words_of_brand(brand).concat();
            for name in [brand.clone(), format!("Service {brand} Info"), format!("Service{joined}24")] {
                let name: Vec<String> = super::words(&name).iter().map(|w| super::skeleton(w)).collect();
                let whole: Vec<usize> = (0..brands.brands.len())
                    .filter(|at| {
                        let wanted = super::words_of_brand(&brands.brands[*at].0);
                        let one = wanted.concat();
                        !wanted.is_empty() && (name.windows(wanted.len()).any(|w| w == wanted.as_slice()) || name.iter().any(|w| w.contains(&one)))
                    })
                    .collect();
                let found = tables.named(&name);
                assert!(!whole.is_empty() && whole.iter().all(|at| found.contains(at)), "{name:?}");
            }
            for domain in domains {
                let below = format!("mail.{}", domain.trim().to_ascii_lowercase());
                let whole: Vec<usize> = (0..brands.brands.len()).filter(|at| super::inside(&below, &brands.brands[*at].1)).collect();
                assert_eq!(tables.at_domain(&below).into_iter().collect::<Vec<_>>(), whole, "{below}");
            }
        }
    }

    #[test]
    fn borrowed_names_are_caught() {
        let fake = impersonation(Some("lnfos PrimeVlDEO"), Some("unrelated.example"), &[]).unwrap();
        assert_eq!(fake.brand, "Prime Video");
        assert!(impersonation(Some("PayPaI Service"), Some("pay-secure.example"), &[]).is_some());
        assert!(impersonation(Some("Аmazon"), Some("deals.example"), &[]).is_some(), "Cyrillic А");
        assert!(impersonation(Some("Assurance Maladie"), Some("remboursement.example"), &[]).is_some());
    }

    #[test]
    fn your_own_domain_borrowed() {
        let own = own_domains(["jean@jeanexemple.example", "jean.exemple@gmail.com"]);
        assert_eq!(own, vec!["jeanexemple.example".to_string()]);
        let fake = impersonation(Some("jeanexemple"), Some("sales.example"), &own).unwrap();
        assert_eq!((fake.brand.as_str(), fake.domain.as_str()), ("jeanexemple.example", "sales.example"));
        assert!(impersonation(Some("Mail Admin jeanexemple.example"), Some("sales.example"), &own).is_some());
        // Your host's own mail, your full name, your own server: not impersonations.
        assert_eq!(impersonation(Some("Hosting Co - jeanexemple.example"), Some("host.example"), &own), None);
        assert_eq!(impersonation(Some("Jean Exemple"), Some("sales.example"), &own), None);
        assert_eq!(impersonation(Some("cPanel on jeanexemple.example"), Some("jeanexemple.example"), &own), None);
    }

    /// Every regional bank of Crédit Agricole mails from its own domain, and
    /// names the group: not a borrowed name (the France pack lists them all).
    #[test]
    fn a_regional_bank_names_its_group() {
        for domain in ["ca-norddefrance.fr", "mail.ca-languedoc.fr", "ca-reunion.fr", "ca-paris.fr", "credit-agricole.com"] {
            assert_eq!(impersonation(Some("Crédit Agricole"), Some(domain), &[]), None, "{domain}");
        }
        assert!(impersonation(Some("Credit Agricole"), Some("ca-securite.example"), &[]).is_some());
        assert!(impersonation(Some("Crédit Agricole Nord de France"), Some("ca-nordest.fr"), &[]).is_some(), "a domain that sends no mail is not one of theirs");
    }

    /// A brand whose name is an everyday word or a place counts alone, or
    /// beside the words of a service only; among other words, it is someone
    /// else's name. Any other brand counts anywhere in a name.
    #[test]
    fn an_everyday_brand_counts_alone_or_with_its_service() {
        // The true impersonations: an everyday brand alone, with service words, with its own domain's labels.
        for name in ["Apple", "Apple Support", "Amazon.com", "Amazon Customer Service", "Service client Orange", "Orange - Votre espace client", "UPS Delivery Notification", "Outlook Team", "Infos La Poste", "Service des Impôts des Particuliers"] {
            assert!(impersonation(Some(name), Some("phish.example"), &[]).is_some(), "{name}");
        }
        // Any other brand, anywhere in the name, as before.
        for name in ["Crédit Agricole Nord de France", "PayPal Kundendienst", "Microsoft 365", "Netflix Billing", "PayPal.fr Sécurité", "Mon conseiller BNP Paribas"] {
            assert!(impersonation(Some(name), Some("phish.example"), &[]).is_some(), "{name}");
        }
        // Everyday words and places, from their own domains.
        for name in ["Orange County Library", "Apple Pie Bakery", "Amazon Rainforest Trust", "Weekly Outlook", "Ups and Downs Club", "Café de la Poste", "Jean Orange", "Cabinet Martin, conseil en impôts", "Société Générale de Transports"] {
            assert_eq!(impersonation(Some(name), Some("their-own.example"), &[]), None, "{name}");
        }
        // Yours to mark: a brand of yours made everyday spares a name it stands in.
        let config: crate::config::Config = toml::from_str("[words]\nlanguages = [\"en\"]\ncountries = []\n[words.brands.brands]\nadd = { \"Banque Exemple\" = [\"banque-exemple.example\"] }\n[words.brands.everyday]\nadd = [\"Banque Exemple\"]\n").unwrap();
        let yours = crate::words::Words::of(&config);
        assert!(super::impersonation(&yours.brands, Some("Banque Exemple Bakery"), Some("bakery.example"), &[]).is_none());
        assert!(super::impersonation(&yours.brands, Some("Banque Exemple Support"), Some("phish.example"), &[]).is_some());
    }

    /// An invented brand, "Exemple", and its short name "XMPL" (an everyday
    /// one, sharing its domains), as a pack gives them; French and English
    /// words of a service.
    fn exemple() -> std::sync::Arc<crate::words::Words> {
        let config: crate::config::Config = toml::from_str(
            "[words]\nlanguages = [\"en\", \"fr\"]\ncountries = []\n[words.brands.brands]\nadd = { Exemple = [\"exemple.example\"], XMPL = [\"exemple.example\"], \"Banque Exemple\" = [\"banque-exemple.example\"], \"Agence Exemple\" = [\"agence.example.org\", \"finances.example.net\"] }\n[words.brands.everyday]\nadd = [\"XMPL\"]\n",
        )
        .unwrap();
        crate::words::Words::of(&config)
    }

    /// Run-together names: a brand written as one word with the words of a
    /// service, or with a short name of its own ("ExempleXMPL"), is claimed;
    /// a brand that is only the start of another word ("Exempleton",
    /// "Exemplea": a letter or two more is a name) is not.
    #[test]
    fn run_together_names_claim_a_brand() {
        let words = exemple();
        let claim = |name: &str| super::impersonation(&words.brands, Some(name), Some("phish.example"), &[]);
        // Digits that read as letters (0, 1, 5) are letters to the skeleton: "Exemple24" holds none.
        for name in ["ServiceExemple", "ExempleSupportTeam", "lnfoExempIe", "ExempleXMPL", "Exemple24", "Service Exemple"] {
            let found = claim(name).unwrap_or_else(|| panic!("{name}"));
            assert!(matches!(found.brand.as_str(), "Exemple" | "XMPL") && found.claim == Claim::Name, "{name}: {found:?}");
        }
        for name in ["Exempleton Bakery", "Exemplea Durand", "Exemplary Club"] {
            assert_eq!(claim(name), None, "{name}");
        }
        // From the brand's own domain: genuine.
        assert_eq!(super::impersonation(&words.brands, Some("ExempleSupportTeam"), Some("news.exemple.example"), &[]), None);
    }

    /// A short name that is an everyday word counts alone or beside the words
    /// of a service only, run together too: "Client XMPL", "XMPL Actu",
    /// "ServiceXMPL" are claims; "XMPL d'activité" (another meaning of the
    /// word) is not.
    #[test]
    fn an_everyday_short_name_counts_with_service_words_only() {
        let words = exemple();
        let claim = |name: &str| super::impersonation(&words.brands, Some(name), Some("phish.example"), &[]);
        for name in ["XMPL", "Client XMPL", "XMPL Actu", "ServiceXMPL", "XMPL Membership Service", "XMPL France"] {
            assert!(claim(name).is_some(), "{name}");
        }
        for name in ["XMPL d'activité", "XMPL Logistics", "Jean XMPL"] {
            assert_eq!(claim(name), None, "{name}");
        }
    }

    /// A domain, or an address, that an identity lists, written in the
    /// display name of a sender outside that identity's domains, claims the
    /// identity; a domain no identity lists claims nothing ("Shop.example.com"
    /// from the shop's other name, a host's "Ansel.photos"); the identity's
    /// own other domain clears it; an initial or a dotted name is no domain.
    #[test]
    fn a_domain_written_in_the_name_is_a_claim() {
        let words = exemple();
        let claim = |name: &str, from: &str| super::impersonation(&words.brands, Some(name), Some(from), &[]);
        let found = claim("Notices.Agence.Example.org", "mailer.unrelated.example").unwrap();
        assert_eq!((found.brand.as_str(), found.claim), ("Agence Exemple", Claim::NameDomain));
        assert_eq!(claim("contact@agence.example.org", "floral.example").map(|f| f.brand), Some("Agence Exemple".to_string()));
        assert_eq!(claim("Avis <agence.example.org>", "relay.example").map(|f| f.claim), Some(Claim::NameDomain));
        for (name, from) in [
            ("Shop.example.com", "newname.example"),
            ("Ansel.photos", "server.host.example"),
            ("Agence.example.org", "dgfip.finances.example.net"),
            ("J.Net Durand", "shop.example"),
            ("Jean.Exemplaire", "shop.example"),
            ("Example.org", "news.example.org"),
            ("billing@example.com", "example.com"),
        ] {
            assert_eq!(claim(name, from), None, "{name} from {from}");
        }
        // Your own domain written by your host is about you: left to the stricter rule of your own domains.
        let own = vec!["example.com".to_string()];
        assert_eq!(super::impersonation(&words.brands, Some("Hosting Co - example.com"), Some("host.example"), &own), None);
        assert!(super::impersonation(&words.brands, Some("example.com Mail Admin"), Some("host.example"), &own).is_some());
    }

    /// The subject's leading tag claims a brand (`[EXEMPLE] …`, `Exemple: …`,
    /// after a provider's "***SPAM***"); a brand named further on, a reply's
    /// prefix, or the brand's own domain, claim nothing.
    #[test]
    fn the_subject_s_leading_tag_is_a_claim() {
        let words = exemple();
        let tag = |subject: &str, from: &str| super::subject_claim(&words.brands, subject, from);
        for subject in ["[EXEMPLE] Votre domaine expire", "[SAS-EXEMPLE] Votre certificat a expiré", "Exemple: votre boîte mail expire bientôt", "***SPAM*** [Exemple] Votre compte", "XMPL: votre abonnement"] {
            assert_eq!(tag(subject, "phish.example").as_deref().map(|b| b == "Exemple" || b == "XMPL"), Some(true), "{subject}");
        }
        // French typography's space before the colon names a topic, as headlines and notes do.
        for subject in ["Votre crédit en 4 fois chez EXEMPLE", "Re: Exemple: la facture", "XMPL Bakery: new bread", "Exemple newsletter", "[Club] Exemple de menu", "EXEMPLE : avis de recouvrement", "XMPL : votre abonnement", "Exemple : ce qu'il faut retenir de la keynote"] {
            assert_eq!(tag(subject, "phish.example"), None, "{subject}");
        }
        assert_eq!(tag("[EXEMPLE] Votre facture", "mail.exemple.example"), None);
        // With a name that claims no one ("service client"), the subject decides.
        let found = super::claimed(&words.brands, Some("service client"), "[SAS-EXEMPLE] Votre domaine", Some("web.example"), &[], false).unwrap();
        assert_eq!((found.brand.as_str(), found.claim), ("Exemple", Claim::Subject));
        assert_eq!(super::claimed(&words.brands, Some("service client"), "Votre domaine", Some("web.example"), &[], false), None);
        // A mailing list's tag and its posters' addresses in its names claim nothing; its name's words still do.
        assert_eq!(super::claimed(&words.brands, Some("service client"), "[SAS-EXEMPLE] Votre domaine", Some("web.example"), &[], true), None);
        assert_eq!(super::claimed(&words.brands, Some("'jean@agence.example.org' via Groupe"), "Réunion", Some("groups.example"), &[], true), None);
        assert!(super::claimed(&words.brands, Some("Exemple Support"), "Votre compte", Some("web.example"), &[], true).is_some());
    }

    /// One of your own addresses as a stranger's name: its part before the
    /// "@" as one word, or the whole address; never your own mail, nor a
    /// name of several words, nor a short part.
    #[test]
    fn your_own_address_as_a_name() {
        let own = vec!["jean.exemple.42@gmail.com".to_string(), "jo@jeanexemple.example".to_string()];
        let found = own_address_claimed(Some("jeanexemple42"), Some("x@random.example"), &own).unwrap();
        assert_eq!((found.brand.as_str(), found.domain.as_str()), ("jean.exemple.42@gmail.com", "random.example"));
        assert!(own_address_claimed(Some("Jean.Exemple.42"), Some("x@random.example"), &own).is_some());
        assert!(own_address_claimed(Some("Support jean.exemple.42@gmail.com"), Some("x@random.example"), &own).is_some());
        assert_eq!(own_address_claimed(Some("Jean Exemple 42"), Some("x@random.example"), &own), None, "a person's name");
        assert_eq!(own_address_claimed(Some("jo"), Some("x@random.example"), &own), None, "too short to be yours alone");
        assert_eq!(own_address_claimed(Some("jeanexemple42"), Some("jean.exemple.42@gmail.com"), &own), None, "your own mail");
        assert_eq!(own_address_claimed(Some("Lettre"), Some("x@random.example"), &own), None);
    }

    /// A name that claims no identity ("Ma Banque", "Cloud Storage") is no
    /// claim: no identity to compare with (left to the spam filter).
    #[test]
    fn a_generic_name_claims_no_one() {
        let words = exemple();
        for name in ["Ma Banque", "Cloud Storage", "Service client"] {
            assert_eq!(super::claimed(&words.brands, Some(name), "Avis de virement", Some("phish.example"), &[], false), None, "{name}");
        }
    }

    /// The mail host of an account is an identity (`words::mail_hosts`): its
    /// name in a subject's tag from elsewhere is a claim, its own servers'
    /// mail is genuine; a shared provider's server is no identity of yours.
    #[test]
    fn your_mail_host_is_an_identity() {
        let config: crate::config::Config = toml::from_str(
            "[words]\nlanguages = [\"fr\"]\ncountries = []\n[[account]]\nid = \"home\"\naddress = \"me@me.example\"\nhost = \"imap.hostexemple.example\"\n[[account]]\nid = \"g\"\naddress = \"me@gmail.com\"\nhost = \"imap.gmail.com\"\n",
        )
        .unwrap();
        let words = crate::words::Words::of(&config);
        assert!(words.brands.brands.iter().any(|(n, d)| n == "hostexemple" && d == &["hostexemple.example".to_string()]), "{:?}", words.brands.brands.iter().map(|(n, _)| n).collect::<Vec<_>>());
        assert!(!words.brands.brands.iter().any(|(n, _)| n == "gmail"), "a shared provider is no host of yours");
        let found = super::claimed(&words.brands, Some("service client"), "Hostexemple: votre boîte mail expire", Some("web.example"), &[], false).unwrap();
        assert_eq!(found.brand, "hostexemple");
        assert_eq!(super::claimed(&words.brands, Some("Hostexemple"), "[Let's Encrypt SSL] renewed", Some("server1.hostexemple.example"), &[], false), None);
        // A host on your own domain is you, never another's brand (review of dde0aba0, B4).
        let mine: crate::config::Config = toml::from_str("[words]\nlanguages = [\"en\"]\ncountries = []\n[[account]]\nid = \"home\"\naddress = \"me@janedoe.example\"\nhost = \"mail.janedoe.example\"\n").unwrap();
        let words = crate::words::Words::of(&mine);
        assert!(!words.brands.brands.iter().any(|(n, _)| crate::words::folded(n) == "janedoe"), "{:?}", words.brands.brands.iter().map(|(n, _)| n).collect::<Vec<_>>());
        assert_eq!(super::claimed(&words.brands, Some("GitHub"), "[janedoe/project] Run failed: build", Some("notifications.github.example"), &[], false), None);
    }

    /// The brand data's brands (docs/words.md, "Brands"; tools/brands/):
    /// a fake from elsewhere claims them, their own domains are genuine.
    #[test]
    fn the_brand_data_s_brands_are_claimed() {
        for (name, from) in [("Temu", "deals.example"), ("Doctolib", "rappel.example"), ("Mondial Relay", "colis.example"), ("Bank of America", "secure.example")] {
            assert!(impersonation(Some(name), Some(from), &[]).is_some(), "{name}");
        }
        assert_eq!(impersonation(Some("Temu"), Some("mail.temu.com"), &[]), None);
        assert_eq!(impersonation(Some("Doctolib"), Some("doctolib.fr"), &[]), None);
    }

    /// A brand's own top-level domain is the brand's: mail from a name under
    /// ".leclerc" is Leclerc's own. The first list generated for the brand
    /// data dropped such domains, and a retailer's genuine mail from its own
    /// top-level domain was taken for a borrowed name (13 December 2026).
    #[test]
    fn a_brand_top_level_domain_is_the_brand_s() {
        for from in ["serviceclients.leclerc", "news.e.leclerc", "leclerc.fr"] {
            assert_eq!(impersonation(Some("E.Leclerc"), Some(from), &[]), None, "{from}");
        }
        for from in ["promo-leclerc.example", "leclerc.example", "e-leclerc.shop.example"] {
            assert!(impersonation(Some("E.Leclerc"), Some(from), &[]).is_some(), "{from}");
        }
    }

    /// A brand's own mail never claims another of its names: packs and brand
    /// data merge brand by brand, each name holding all of its brand's
    /// domains. "RED by SFR" from its own domain claimed SFR when they merged
    /// name by name (review 2, SF4).
    #[test]
    fn every_brand_s_own_domains_are_genuine() {
        let builtin = crate::words::Words::builtin();
        for (name, domains) in &builtin.brands.brands {
            for domain in domains {
                assert_eq!(impersonation(Some(name), Some(domain), &[]), None, "{name} from {domain}");
            }
        }
        for (name, from) in [("RED by SFR", "red-by-sfr.fr"), ("La Banque Postale", "laposte.fr"), ("Banque Postale", "colissimo.fr"), ("Microsoft 365", "live.com"), ("Sosh", "orange.fr")] {
            assert_eq!(impersonation(Some(name), Some(from), &[]), None, "{name} from {from}");
        }
        assert!(impersonation(Some("RED by SFR"), Some("red-promo.example"), &[]).is_some());
    }

    /// A first name people sign with that is also a brand ("Lydia", "Alan")
    /// claims nothing standing alone: a stranger who signs so is a person,
    /// caught each time otherwise, and "It is genuine" never vouches for a
    /// provider millions share. Beside the words of a service, or written
    /// with the brand's domain, it still claims (review 2, SF5).
    #[test]
    fn a_first_name_alone_is_a_person() {
        for (name, from) in [("Lydia", "gmail.example"), ("LYDIA", "mail.example"), ("Alan", "outlook.example"), ("Lydia Martin", "school.example")] {
            assert_eq!(impersonation(Some(name), Some(from), &[]), None, "{name}");
        }
        for name in ["Lydia Support", "Service client Lydia", "LydiaSupport", "Alan.com", "Alan Support"] {
            assert!(impersonation(Some(name), Some("phish.example"), &[]).is_some(), "{name}");
        }
        let builtin = crate::words::Words::builtin();
        assert_eq!(super::subject_claim(&builtin.brands, "Lydia: on se voit demain ?", "gmail.example"), None);
        // Yours to change: a first name of yours, and one taken back.
        let config: crate::config::Config = toml::from_str("[words]\nlanguages = [\"fr\"]\ncountries = [\"FR\"]\n[words.brands.brands]\nadd = { Camille = [\"camille-banque.example\"] }\n[words.brands.first_names]\nadd = [\"Camille\"]\nremove = [\"Lydia\"]\n").unwrap();
        let yours = crate::words::Words::of(&config);
        assert_eq!(super::impersonation(&yours.brands, Some("Camille"), Some("gmail.example"), &[]), None);
        assert!(super::impersonation(&yours.brands, Some("Camille Support"), Some("gmail.example"), &[]).is_some());
        assert!(super::impersonation(&yours.brands, Some("Lydia"), Some("gmail.example"), &[]).is_some(), "an everyday name again: alone, it claims");
    }

    /// The common-word guard holds for the brand data's names: an everyday
    /// word ("Free", "Visa", "Action", "Orange") claims alone or beside the
    /// words of a service only; and a brand's other names (Wikidata's,
    /// `brands::Brand::names`) are never matched, only its `claim_names`.
    #[test]
    fn the_common_word_guard_holds_for_the_brand_data() {
        for name in ["Free", "Service client Free", "Visa Support", "Action Service client", "Orange", "Leclerc"] {
            assert!(impersonation(Some(name), Some("phish.example"), &[]).is_some(), "{name}");
        }
        for name in ["Free Software Foundation", "Action contre la Faim", "Visa pour l'Image", "Orange County Library", "Leclerc Drive Bakery", "Jean Leclerc"] {
            assert_eq!(impersonation(Some(name), Some("their-own.example"), &[]), None, "{name}");
        }
        let data = crate::brands::shipped();
        let poste = data.claiming("La Poste").unwrap();
        assert!(poste.names.values().flatten().any(|n| n == "Efiposte"), "a name of Wikidata's, kept");
        assert!(data.claiming("Efiposte").is_none());
        for name in ["Efiposte", "Caisse nationale d'épargne", "Quiestlemoinscher.com"] {
            assert_eq!(impersonation(Some(name), Some("phish.example"), &[]), None, "{name}: never every alias");
        }
    }

    /// The false positives the review found, with the brand data merged in
    /// (review of dde0aba0, S3; brand data of 13 December 2026):
    /// none comes back with the larger list. A brand's other domain written
    /// as its name, a headline's "Brand : topic", a later mention, a name
    /// that claims no one; and ZoomInfo's notice from its second domain,
    /// read where its country is.
    #[test]
    fn the_review_s_false_positives_stay_away_with_the_brand_data() {
        for (name, from) in [("Vente-privee.com", "veepee.fr"), ("impots.gouv.fr", "dgfip.finances.gouv.fr"), ("Amazon.fr", "marketplace.amazon.fr"), ("Ma Banque", "phish.example"), ("Doctolib", "doctolib.fr")] {
            assert_eq!(impersonation(Some(name), Some(from), &[]), None, "{name} from {from}");
        }
        let builtin = crate::words::Words::builtin();
        let brands = &builtin.brands;
        for (subject, from) in [("Doctolib : rappel", "doctolib.fr"), ("Apple : ce qu'il faut retenir de la keynote", "newsletter.example"), ("EDF : votre facture", "edf-oa.fr"), ("Votre crédit chez AMAZON", "shop.example"), ("Temu : les soldes", "presse.example")] {
            assert_eq!(super::subject_claim(brands, subject, from), None, "{subject}");
        }
        let us: crate::config::Config = toml::from_str("[words]\nlanguages = [\"en\"]\ncountries = [\"US\"]\n").unwrap();
        let us = crate::words::Words::of(&us);
        assert_eq!(super::impersonation(&us.brands, Some("ZoomInfo Notification"), Some("zoominfo-notifications.com"), &[]), None);
        assert!(super::impersonation(&us.brands, Some("ZoomInfo Notification"), Some("phish.example"), &[]).is_some());
    }

    #[test]
    fn genuine_senders_and_other_names_pass() {
        assert_eq!(impersonation(Some("PayPal"), Some("news.paypal.com"), &[]), None);
        assert_eq!(impersonation(Some("Votre Assurance Maladie"), Some("app.ameli.fr"), &[]), None);
        assert_eq!(impersonation(Some("service@paypal.fr"), Some("paypal.fr"), &[]), None);
        assert_eq!(impersonation(Some("Médfrance"), Some("example.org"), &[]), None);
        assert_eq!(impersonation(Some("Freedom Mobile Club"), Some("example.org"), &[]), None);
        assert_eq!(impersonation(Some("Jean Exemple"), Some("example.org"), &[]), None);
        assert_eq!(impersonation(None, Some("example.org"), &[]), None);
    }
}
