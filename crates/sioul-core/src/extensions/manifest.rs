// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The manifest of the extensions' repository (docs/extensions.md, "The
//! manifest"): what is offered, each extension's hosts, sign-in and file
//! with its hash. Read only from its origin ([`super::origin`]).
//! Everything an extension will be given is read from here, never from the
//! extension itself: its hosts, whether it signs in and what it watches for.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The form of manifest Sioul reads.
pub const FORMAT: u32 = 1;
/// The most hosts an extension may name.
const MOST_HOSTS: usize = 64;

/// A fixed kind of credential field an extension may ask for through Sioul's
/// own form (never free text): its label and framing are Sioul's, the kind
/// alone comes from the manifest. The set is closed: an offer asking
/// for an unknown kind is left out (`parse`), the rest of the list kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CredField {
    Email,
    Username,
    Password,
    Server,
    OneTimeCode,
    /// A link the person pastes, such as a calendar's private feed: shown
    /// plain, hidden from the log as every value is.
    WebAddress,
    /// An access token the person makes on the service's own site and pastes
    /// (GitHub's fine-grained token): masked as a password. Added in version
    /// 1; a Sioul before it leaves out an offer that asks for one.
    Token,
}

impl CredField {
    /// The kebab word the call's JSON keys the value by (`email`, `password`…).
    pub fn tag(self) -> &'static str {
        match self {
            Self::Email => "email",
            Self::Username => "username",
            Self::Password => "password",
            Self::Server => "server",
            Self::OneTimeCode => "one-time-code",
            Self::WebAddress => "web-address",
            Self::Token => "token",
        }
    }

    /// Whether Sioul masks this field as it is typed: a password or a token.
    pub fn masked(self) -> bool {
        matches!(self, Self::Password | Self::Token)
    }
}

/// The most credential fields a sign-in may ask for.
const MOST_CREDS: usize = 4;

/// The methods of web request Sioul's host sends for an extension
/// (`engine::web_answer`), in the order an offer's `methods` is kept in.
/// PUT and DELETE since 28 December 2026, and only in an act's call
/// (`Grants::for_call`).
pub const METHODS: &[&str] = &["GET", "POST", "PUT", "DELETE"];

/// What an offer without `methods` is given, as every offer was before the
/// field: GET and POST, never PUT nor DELETE.
pub fn every_method() -> BTreeSet<String> {
    ["GET", "POST"].iter().map(|m| m.to_string()).collect()
}

/// The acts on its service an extension may offer (`Offer::acts`), each the
/// person's own, done from Sioul's window when they press it, never by
/// Sioul alone: `finalize` an invoice's draft at the service (it is
/// numbered there and can no longer change), `delete` a draft there.
pub const ACTS: &[&str] = &["finalize", "delete"];

/// The most senders whose mail wakes an extension.
const MOST_WOKEN_BY: usize = 4;

/// Words in both of Sioul's languages (either may be left out: the other shows).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Words {
    pub en: String,
    pub fr: String,
}

impl Words {
    /// Neither language holds words.
    pub fn is_empty(&self) -> bool {
        self.en.trim().is_empty() && self.fr.trim().is_empty()
    }

    /// In French when `french`, else in English; the other when that one is empty.
    pub fn said(&self, french: bool) -> &str {
        let (first, other) = if french { (&self.fr, &self.en) } else { (&self.en, &self.fr) };
        if first.trim().is_empty() { other } else { first }
    }
}

/// One extension offered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub id: String,
    pub version: String,
    pub interface: u32,
    pub name: Words,
    pub about: Words,
    /// One short sentence of what it does (`summary = { en = "…", fr = "…" }`,
    /// 29 December 2026), shown on its card on Settings ▸ Extensions, `about`
    /// then folded under « More about it ». Optional: absent, the card shows
    /// `about`'s first sentence. One that does not read is passed over
    /// (`words_read`), never the offer. A Sioul before it passes it over.
    #[serde(default, skip_serializing_if = "Words::is_empty", deserialize_with = "words_read")]
    pub summary: Words,
    /// What its tasks are, in one short sentence (`tasks_are = { en = "…", fr = "…" }`,
    /// 29 December 2026), shown on its card in place of Sioul's own general
    /// words when it brings `tasks`: "tasks" alone reads as the service's
    /// tasks, when they may be one reminder of the extension's. Optional, and
    /// read as `summary` is.
    #[serde(default, skip_serializing_if = "Words::is_empty", deserialize_with = "words_read")]
    pub tasks_are: Words,
    pub brings: Vec<String>,
    #[serde(default)]
    pub hosts: Vec<String>,
    /// The beginning of the address a sign-in returns to; none: it keeps no sign-in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_in: Option<String>,
    /// The fixed credential fields a sign-in asks for through Sioul's own
    /// form, in the order the form shows them; empty: no credentials sign-in.
    /// With a redirect `sign_in` too (28 December 2026), the form comes first
    /// and the service's page during the same call (a bank's consent, asked
    /// with the person's own application's key).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub credentials: Vec<CredField>,
    /// The publisher's own words for a credential field, by its kind
    /// (`[extension.fields.web-address]`): its label, in place of Sioul's word
    /// for the kind, and a line of help under it (where the service shows that
    /// link, say). Optional; one that does not read, or is longer than its
    /// bound, is passed over (`FieldWords::label_in`, `help_in`), never the
    /// offer. A Sioul before 26 November 2026 passes the whole key over and
    /// shows its own words.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", deserialize_with = "fields_read")]
    pub fields: BTreeMap<String, FieldWords>,
    /// Where the person makes the access token a `token` field asks for: an
    /// `https` address on a host of `hosts` or a domain one is under
    /// (`github.com` for `api.github.com`), opened in the system's browser by
    /// a button of Sioul's form. Only with a `token` field. A Sioul before it
    /// passes it over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub make_token: Option<String>,
    /// The senders whose mail, proven by its signature, makes Sioul refresh
    /// the extension soon (`notifications@github.com`): nothing of the
    /// message is handed over. Each on a host of `hosts` or a domain one is
    /// under; four at most. A Sioul before it passes it over.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub woken_by: Vec<String>,
    /// How fast its service lets it ask (`pace = { requests = 25, seconds = 5 }`):
    /// Sioul's host makes a web request wait, within the call's time, rather
    /// than let the service answer 429, since an extension cannot sleep. None:
    /// no wait but the call's own limits. Asks for nothing more. A Sioul
    /// before it passes it over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pace: Option<Pace>,
    /// The methods its web requests may use: `methods = ["GET"]` says it
    /// only reads, whatever its sign-in's token would allow. Absent: GET and
    /// POST, as every offer before the field. Read in any case and kept in
    /// upper case, in `METHODS`' order; a method this Sioul does not send is
    /// passed over and never widens anything; a value that is not a list of
    /// words reads as no method at all. An offer left with none is not usable
    /// here (`usable`): it is shown as needing a newer Sioul. Kept in this
    /// device's record of the offer the person accepted (`grants`): the host
    /// refuses any other method before anything is sent (`refused("method")`),
    /// and an update that asks for a method not accepted waits for the
    /// person's yes (`Grants::asks_more_than`). A Sioul before it passes it
    /// over, but none of those runs an offer that brings invoices, the first
    /// to declare it.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "methods_read")]
    pub methods: Option<Vec<String>>,
    /// The acts it offers on its service (`acts = ["finalize", "delete"]`,
    /// those of `ACTS`, in its order; an unknown one passed over, anything
    /// else read as none): each is a call of its own (`act`), made only when
    /// the person presses its button and has let Sioul write to that service
    /// (`[extensions.writes]`). An extension that offers acts reads alone in
    /// every other call, GET only, whatever its methods (`Grants::for_call`),
    /// and an update that offers a new act asks again. A Sioul before it
    /// passes it over and offers no act.
    #[serde(default, skip_serializing_if = "Vec::is_empty", deserialize_with = "acts_read")]
    pub acts: Vec<String>,
    /// An `https` address, or a name beside the manifest.
    pub file: String,
    pub sha256: String,
}

/// How fast an extension's service lets it ask (`Offer::pace`): `requests`
/// in any `seconds`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pace {
    pub requests: u32,
    pub seconds: u32,
}

/// The bounds of a pace: 1 to 100 requests (a call's own most), in 1 second to an hour.
const MOST_PACE_REQUESTS: u32 = 100;
const MOST_PACE_SECONDS: u32 = 3_600;

/// The most characters a credential field's label from the manifest holds
/// (a phone's form gives it one line); past it, Sioul's own word shows.
pub const MOST_LABEL: usize = 40;
/// The most characters a credential field's help holds; past it, none shows.
pub const MOST_HELP: usize = 400;

/// The publisher's words for one credential field (`Offer::fields`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct FieldWords {
    pub label: Words,
    pub help: Words,
}

/// Words of the manifest made one plain line: control characters and the
/// marks that turn a line around taken out, spaces trimmed; none when empty
/// or longer than `most` characters.
fn one_line(text: &str, most: usize) -> Option<String> {
    let kept: String = text.chars().filter(|c| !c.is_control() && !matches!(c, '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')).collect();
    let kept = kept.trim();
    (!kept.is_empty() && kept.chars().count() <= most).then(|| kept.to_string())
}

impl FieldWords {
    /// Its label in the language asked (`Words::said`), when it is one line
    /// of `MOST_LABEL` characters at most.
    pub fn label_in(&self, french: bool) -> Option<String> {
        one_line(self.label.said(french), MOST_LABEL)
    }

    /// Its help, when it is one line of `MOST_HELP` characters at most.
    pub fn help_in(&self, french: bool) -> Option<String> {
        one_line(self.help.said(french), MOST_HELP)
    }
}

/// `Offer::fields` read leniently: each field's words that read kept, the
/// others passed over, never the offer refused for them.
fn fields_read<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<BTreeMap<String, FieldWords>, D::Error> {
    let raw = BTreeMap::<String, toml::Value>::deserialize(deserializer).unwrap_or_default();
    Ok(raw.into_iter().filter_map(|(kind, words)| Some((kind, words.try_into().ok()?))).collect())
}

/// `Offer::acts` read leniently: the words of `ACTS` a list names, once each,
/// in its order; anything else reads as no act.
fn acts_read<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
    let words: Vec<String> = match toml::Value::deserialize(deserializer) {
        Ok(toml::Value::Array(items)) => items.iter().filter_map(|item| item.as_str().map(str::to_ascii_lowercase)).collect(),
        _ => Vec::new(),
    };
    Ok(ACTS.iter().filter(|a| words.iter().any(|w| w == *a)).map(|a| a.to_string()).collect())
}

/// `Offer::methods` read leniently: a list of words, each in any case, those
/// this Sioul sends kept once each in `METHODS`' order, the others passed
/// over; anything else reads as no method at all, never as every method.
/// Words read leniently (`Offer::summary`, `Offer::tasks_are`): anything but a table of texts reads as none.
fn words_read<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Words, D::Error> {
    Ok(toml::Value::deserialize(deserializer).ok().and_then(|found| found.try_into::<Words>().ok()).unwrap_or_default())
}

fn methods_read<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<Vec<String>>, D::Error> {
    let words: Option<Vec<String>> = match toml::Value::deserialize(deserializer) {
        Ok(toml::Value::Array(items)) => items.iter().map(|item| item.as_str().map(str::to_ascii_uppercase)).collect(),
        _ => None,
    };
    let words = words.unwrap_or_default();
    Ok(Some(METHODS.iter().filter(|m| words.iter().any(|w| w == *m)).map(|m| m.to_string()).collect()))
}

/// What an extension is given beyond the time and its log: the hosts it may
/// ask, the methods its requests may use, and the sign-in it may watch for
/// (and with it its secret). Its default gives no method at all.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Grants {
    pub hosts: BTreeSet<String>,
    /// The methods its web requests may use, in upper case (`Offer::methods_given`).
    #[serde(default)]
    pub methods: BTreeSet<String>,
    pub sign_in: Option<String>,
    /// The credential fields its form may ask for (the manifest's order kept).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub credentials: Vec<CredField>,
    /// The acts it may do on its service (`Offer::acts`).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub acts: BTreeSet<String>,
}

impl Offer {
    pub fn grants(&self) -> Grants {
        Grants { hosts: self.hosts.iter().map(|h| h.to_ascii_lowercase()).collect(), methods: self.methods_given(), sign_in: self.sign_in.clone(), credentials: self.credentials.clone(), acts: self.acts.iter().cloned().collect() }
    }

    /// The methods its requests may use: every one this Sioul sends when its
    /// manifest names none (`every_method`), else those it names that this
    /// Sioul sends, upper case; never one outside `METHODS`.
    pub fn methods_given(&self) -> BTreeSet<String> {
        match &self.methods {
            None => every_method(),
            Some(named) => METHODS.iter().filter(|m| named.iter().any(|n| n.eq_ignore_ascii_case(m))).map(|m| m.to_string()).collect(),
        }
    }

    /// Whether its requests only read: GET is the one method it is given.
    pub fn only_reads(&self) -> bool {
        let given = self.methods_given();
        given.len() == 1 && given.contains("GET")
    }

    /// The methods it is still given under `listed`, the manifest's offer of
    /// it now: those both give; none named (`None`) only while neither names any.
    pub fn methods_under(&self, listed: &Offer) -> Option<Vec<String>> {
        if self.methods.is_none() && listed.methods.is_none() {
            return None;
        }
        let (mine, theirs) = (self.methods_given(), listed.methods_given());
        Some(METHODS.iter().filter(|m| mine.contains(**m) && theirs.contains(**m)).map(|m| m.to_string()).collect())
    }

    /// Whether it keeps a sign-in: a redirect's (`sign_in`) or a credentials
    /// form's (`credentials`). Such an extension runs only once signed in on
    /// this device: before, a refresh could only say "no sign-in kept".
    pub fn signs_in(&self) -> bool {
        self.sign_in.is_some() || !self.credentials.is_empty()
    }

    /// Whether this Sioul can run it: an interface it speaks, data it takes.
    pub fn usable(&self) -> bool {
        self.interface == super::INTERFACE && !self.brings.is_empty() && self.brings.iter().all(|b| super::BRINGS.contains(&b.as_str())) && !self.methods_given().is_empty()
    }
}

impl Grants {
    /// Whether `self` asks for more than `accepted`: a host not accepted, a
    /// method not accepted (POST where only GET was), a sign-in where there
    /// was none or another one, or a credential field not among those
    /// accepted (a new field, or credentials where there were none).
    pub fn asks_more_than(&self, accepted: &Grants) -> bool {
        let credentials = !self.credentials.iter().all(|c| accepted.credentials.contains(c));
        !self.hosts.is_subset(&accepted.hosts) || !self.methods.is_subset(&accepted.methods) || (self.sign_in.is_some() && self.sign_in != accepted.sign_in) || credentials || !self.acts.is_subset(&accepted.acts)
    }

    /// What one call is given: an act's call (`acting`, the person's own act
    /// on the service) every method accepted; any other call never PUT nor
    /// DELETE, and GET alone for an extension that offers acts, so that a
    /// token able to write is used for reading alone until the person acts.
    pub fn for_call(&self, acting: bool) -> Grants {
        if acting {
            return self.clone();
        }
        let reading: &[&str] = if self.acts.is_empty() { &["GET", "POST"] } else { &["GET"] };
        Grants { methods: self.methods.iter().filter(|m| reading.contains(&m.as_str())).cloned().collect(), ..self.clone() }
    }
}

/// A manifest read and checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// Grows with each manifest published (`state::State::serial`).
    pub serial: u64,
    /// The SHA-256 of its exact bytes, hexadecimal: two manifests under one serial differ by it.
    pub sha256: String,
    pub offers: Vec<Offer>,
    /// The entries this Sioul cannot use, each with its reason: left out
    /// alone, the rest of the list stands.
    pub left_out: Vec<String>,
    /// The ids of those entries, when they give one: still this list's, so
    /// that no other list may offer them (`lists::standing`).
    pub left_out_ids: Vec<String>,
}

/// Fields this Sioul does not know are passed over: it grants only what it knows.
/// Each entry is read on its own, so one this Sioul cannot read (a credential
/// kind from a newer Sioul, say) is left out alone.
#[derive(Deserialize)]
struct Raw {
    format: u32,
    serial: u64,
    #[serde(default, rename = "extension")]
    extensions: Vec<toml::Value>,
}

/// The manifest's text read, each offer checked. The whole file is refused
/// only when it does not read or is of another form; an offer at fault is
/// left out alone with its reason, and a second offer of one id is left out.
pub fn parse(text: &str) -> Result<Manifest, String> {
    let raw: Raw = toml::from_str(text).map_err(|e| format!("the manifest does not read: {e}"))?;
    if raw.format != FORMAT {
        return Err(format!("a manifest of form {} (this Sioul reads {FORMAT})", raw.format));
    }
    let mut seen = BTreeSet::new();
    let (mut offers, mut left_out, mut left_out_ids) = (Vec::new(), Vec::new(), Vec::new());
    for (n, entry) in raw.extensions.into_iter().enumerate() {
        let id = entry.get("id").and_then(|id| id.as_str()).map(str::to_string).filter(|id| !id.trim().is_empty());
        let named = id.clone().unwrap_or_else(|| format!("entry {}", n + 1));
        let mut offer: Offer = match entry.try_into() {
            Ok(offer) => offer,
            Err(e) => {
                left_out.push(format!("{named}: it does not read: {}", e.to_string().trim()));
                left_out_ids.extend(id);
                continue;
            }
        };
        if let Err(fault) = check(&offer) {
            left_out.push(fault);
            left_out_ids.extend(id);
            continue;
        }
        if !seen.insert(offer.id.clone()) {
            left_out.push(format!("{}: offered twice, the first kept", offer.id));
            continue;
        }
        // A name always shows: the id when none is given.
        if offer.name.en.trim().is_empty() && offer.name.fr.trim().is_empty() {
            offer.name.en = offer.id.clone();
        }
        offers.push(offer);
    }
    use sha2::Digest;
    let sha256 = sha2::Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    Ok(Manifest { serial: raw.serial, sha256, offers, left_out, left_out_ids })
}

/// An offer checked as the manifest's own are: also each offer this device
/// kept in its record, which nothing signs (`state::load`).
pub fn check(offer: &Offer) -> Result<(), String> {
    let id = &offer.id;
    if !super::valid_id(id) {
        return Err(format!("an id that is not one: {id:?}"));
    }
    let fault = |what: &str| Err(format!("{id}: {what}"));
    if offer.version.is_empty() || offer.version.len() > 32 || !offer.version.bytes().all(|b| b.is_ascii_alphanumeric() || b".-+".contains(&b)) {
        return fault("a version that is not one");
    }
    // Its name and what it does are never a fault: any length, and a
    // language left empty shows the other (`Words::said`).
    if offer.hosts.len() > MOST_HOSTS || !offer.hosts.iter().all(|h| host_name(h)) {
        return fault("a host that is not a name");
    }
    if let Some(prefix) = &offer.sign_in
        && !watched(prefix)
        && !https_return(prefix, &|host| offer.hosts.iter().any(|h| h.eq_ignore_ascii_case(host)))
    {
        return fault("a sign-in's return that cannot be watched for");
    }
    if !offer.credentials.is_empty() {
        // A credentials form, alone or before a redirect sign-in in the same call (28 December 2026).
        if offer.credentials.len() > MOST_CREDS {
            return fault("more credential fields than a sign-in asks for");
        }
        let mut seen = BTreeSet::new();
        for field in &offer.credentials {
            if !seen.insert(*field) {
                return fault("a credential field asked for twice");
            }
        }
        // A password or a token is always among them: Sioul shows no credentials form without one.
        if !offer.credentials.iter().any(|c| matches!(c, CredField::Password | CredField::Token)) {
            return fault("a credentials sign-in without a password or a token");
        }
    }
    if let Some(make) = &offer.make_token
        && (!offer.credentials.contains(&CredField::Token) || !make_token_named(make, &offer.hosts))
    {
        return fault("a page to make a token that is not one of its hosts', or no token asked");
    }
    if offer.woken_by.len() > MOST_WOKEN_BY || !offer.woken_by.iter().all(|address| sender_named(address, &offer.hosts)) {
        return fault("a sender to wake it that is not one of its hosts'");
    }
    if offer.pace.is_some_and(|p| !(1..=MOST_PACE_REQUESTS).contains(&p.requests) || !(1..=MOST_PACE_SECONDS).contains(&p.seconds)) {
        return fault("a pace out of bounds (1 to 100 requests in 1 second to an hour)");
    }
    if offer.sha256.len() != 64 || !offer.sha256.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return fault("a SHA-256 that is not 64 lower-case hexadecimal digits");
    }
    if !file_named(&offer.file) {
        return fault("a file that is neither an https address nor a name beside the manifest");
    }
    Ok(())
}

/// Whether `domain` is one of `hosts`, or the organisational domain one of
/// them is under (`github.com` for `api.github.com`): never a public suffix
/// (`com`, `co.uk`, `github.io` for `x.github.io`), whose names belong to
/// whoever registered them (`trust::organisational`).
fn under_hosts(domain: &str, hosts: &[String]) -> bool {
    let domain = domain.to_ascii_lowercase();
    host_name(&domain) && hosts.iter().any(|host| {
        let host = host.to_ascii_lowercase();
        host == domain || (host.ends_with(&format!(".{domain}")) && crate::trust::organisational(&host).as_deref() == Some(domain.as_str()))
    })
}

/// A page to make a token: `https`, 1,024 characters at most, no user name,
/// no space, its host one of `hosts`, a domain one of them is under, or
/// another host of the same organisational domain (since 29 December 2026:
/// `connect.garmin.com` beside `personal.connectapi.garmin.com`, a service
/// whose settings and API are two hosts of one name, `trust::aligned`).
pub fn make_token_named(address: &str, hosts: &[String]) -> bool {
    let Some(rest) = address.strip_prefix("https://") else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    address.len() <= 1024 && !authority.contains('@') && !authority.contains(':') && !address.bytes().any(|b| b.is_ascii_whitespace() || b.is_ascii_control()) && host_name(authority) && hosts.iter().any(|host| crate::trust::aligned(authority, host))
}

/// The host of a page to make a token, as Sioul's button says it ("github.com").
pub fn make_token_site(address: &str) -> String {
    address.strip_prefix("https://").and_then(|rest| rest.split(['/', '?', '#']).next()).unwrap_or("").to_ascii_lowercase()
}

/// A sender whose mail wakes an extension: `local@domain` in lower case, the
/// domain one of `hosts` or a domain one of them is under.
fn sender_named(address: &str, hosts: &[String]) -> bool {
    let Some((local, domain)) = address.split_once('@') else { return false };
    address.len() <= 254 && !local.is_empty() && address == address.to_ascii_lowercase() && local.bytes().all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b)) && under_hosts(domain, hosts)
}

/// A host's name, exactly: labels of letters, digits and `-`, a dot between
/// them, at least two; no port, no pattern, no address.
pub fn host_name(host: &str) -> bool {
    let labels: Vec<&str> = host.split('.').collect();
    host.len() <= 253
        && labels.len() >= 2
        && labels.iter().all(|l| !l.is_empty() && l.len() <= 63 && !l.starts_with('-') && !l.ends_with('-') && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
        && labels.last().is_some_and(|tld| tld.bytes().any(|b| b.is_ascii_alphabetic()))
}

/// A sign-in's return that may be watched for: an address of a scheme that
/// no web page loads (an application's own), with something after `://`.
/// Never `http`, `https`, `file`, `data`, `javascript`, `about`, `blob`.
pub fn watched(prefix: &str) -> bool {
    let Some((scheme, rest)) = prefix.split_once("://") else { return false };
    let scheme_ok = !scheme.is_empty() && scheme.bytes().next().is_some_and(|b| b.is_ascii_lowercase()) && scheme.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"+-.".contains(&b));
    let forbidden = ["http", "https", "file", "data", "javascript", "about", "blob", "content", "intent", "ftp", "ws", "wss", "mailto"];
    scheme_ok && !forbidden.contains(&scheme) && !rest.is_empty() && prefix.len() <= 200 && !prefix.bytes().any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
}

/// Whether `prefix` is an `https` address a sign-in may return to and Sioul
/// stops at, never loading it (28 December 2026): a service that accepts no
/// application scheme, a bank's consent under PSD2, returns to a page of the
/// application's own site. A host name and a path of its own (`https://<host>/<path>`,
/// no query, no fragment, no user, no port), on a host that is not one of the
/// manifest's (`named`): the pages of the sign-in itself are never stopped at.
pub fn https_return(prefix: &str, named: &dyn Fn(&str) -> bool) -> bool {
    let Some(rest) = prefix.strip_prefix("https://") else { return false };
    let Some((host, path)) = rest.split_once('/') else { return false };
    let path_ok = !path.is_empty() && path.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~/".contains(&b));
    host_name(host) && !named(host) && path_ok && prefix.len() <= 200
}

/// Whether `address` is the address a sign-in watches for: it begins with
/// `watch`, and what follows ends its scheme and host (nothing, a path, a
/// query, a fragment): `app://cb.other.example/…` is not `app://cb` (D3).
/// The engine, the window's `returned`, SignInSite.qml and SignIn.java hold the same rule.
pub fn returns_to(address: &str, watch: &str) -> bool {
    !watch.is_empty() && address.strip_prefix(watch).is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '?', '#']))
}

/// An `https` address, or a plain file name beside the manifest.
fn file_named(file: &str) -> bool {
    if let Some(rest) = file.strip_prefix("https://") {
        return rest.split(['/', '?', '#']).next().is_some_and(|host| host_name(host)) && !file.bytes().any(|b| b.is_ascii_whitespace());
    }
    !file.is_empty() && file.len() <= 128 && !file.starts_with('.') && file.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// Where a file named by the manifest is: as it is when an `https` address;
/// else beside the manifest, whose own address (or folder) is `manifest`.
pub fn file_address(manifest: &str, file: &str) -> String {
    file_address_on(manifest, file, cfg!(windows))
}

/// The same, said for one system: on Windows a manifest read from this
/// device may end its folder with `\`, which is a name's character elsewhere.
fn file_address_on(manifest: &str, file: &str, windows: bool) -> String {
    if file.starts_with("https://") {
        return file.to_string();
    }
    let end = if windows && !manifest.starts_with("https://") { manifest.rfind(['/', '\\']) } else { manifest.rfind('/') };
    match end {
        Some(end) => format!("{}/{file}", &manifest[..end]),
        None => file.to_string(),
    }
}

/// A manifest of one extension, for the tests of this module and its neighbours.
#[cfg(test)]
pub(crate) const SAMPLE: &str = r#"
format = 1
serial = 7

[[extension]]
id = "timetable"
version = "0.1.0"
interface = 1
name = { en = "A timetable", fr = "Un emploi du temps" }
about = { en = "Lessons.", fr = "Des cours." }
brings = ["agenda"]
hosts = ["api.example.org", "sso.example.org"]
sign_in = "example-app://sign-in-callback"
file = "timetable-0.1.0.wasm"
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
"#;

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn a_manifest_reads_and_each_offer_is_checked() {
        let manifest = parse(SAMPLE).unwrap();
        assert_eq!(manifest.serial, 7);
        let offer = &manifest.offers[0];
        assert!(offer.usable());
        assert_eq!(offer.name.said(true), "Un emploi du temps");
        assert_eq!(file_address("https://example.org/ext/manifest.toml", &offer.file), "https://example.org/ext/timetable-0.1.0.wasm");
        assert_eq!(file_address("/home/x/ext/manifest.toml", &offer.file), "/home/x/ext/timetable-0.1.0.wasm");
        // Windows' own separator ends the folder there, and only there.
        assert_eq!(file_address_on(r"C:\Users\x\ext\manifest.toml", &offer.file, true), r"C:\Users\x\ext/timetable-0.1.0.wasm");
        assert_eq!(file_address_on(r"/home/x/ext/a\manifest.toml", &offer.file, false), "/home/x/ext/timetable-0.1.0.wasm");
        assert_eq!(file_address_on(r"https://example.org/ext/a\manifest.toml", &offer.file, true), "https://example.org/ext/timetable-0.1.0.wasm");
        // Another form refuses the whole file.
        assert!(parse(&SAMPLE.replace("format = 1", "format = 2")).is_err());
        // An offer at fault is left out alone, with its reason.
        for (from, to) in [
            (r#"id = "timetable""#, r#"id = "../x""#),
            (r#""sso.example.org""#, r#""*.example.org""#),
            (r#""sso.example.org""#, r#""192.168.1.1""#),
            (r#""sso.example.org""#, r#""sso.example.org:8443""#),
            // An https return is a page of another host with a path of its own (28 December 2026):
            // one of the manifest's own hosts, or plain http, is still refused.
            ("example-app://sign-in-callback", "https://sso.example.org/back"),
            ("example-app://sign-in-callback", "http://example.org/back"),
            ("example-app://sign-in-callback", "javascript://x"),
            (r#"file = "timetable-0.1.0.wasm""#, r#"file = "../timetable.wasm""#),
            (r#"file = "timetable-0.1.0.wasm""#, r#"file = "http://example.org/t.wasm""#),
            ("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef", "0123"),
            ("interface = 1", r#"interface = "one""#),
        ] {
            let read = parse(&SAMPLE.replace(from, to)).unwrap();
            assert!(read.offers.is_empty() && read.left_out.len() == 1, "{to}");
        }
        let twice = format!("{SAMPLE}\n{}", &SAMPLE[SAMPLE.find("[[extension]]").unwrap()..]);
        let read = parse(&twice).unwrap();
        assert_eq!((read.offers.len(), read.left_out.len()), (1, 1), "an id offered twice: the first kept");
        // One offer at fault beside a good one: the good one stands.
        let bad = SAMPLE[SAMPLE.find("[[extension]]").unwrap()..].replace(r#"id = "timetable""#, r#"id = "other""#).replace(r#""sso.example.org""#, r#""*.example.org""#);
        let read = parse(&format!("{SAMPLE}\n{bad}")).unwrap();
        assert_eq!(read.offers.len(), 1);
        assert_eq!(read.offers[0].id, "timetable");
        assert!(read.left_out[0].starts_with("other:"), "{:?}", read.left_out);
        // Its name and what it does: any length, one language enough, none at all the id.
        let long = "x".repeat(2000);
        let read = parse(&SAMPLE.replace(r#"fr = "Des cours.""#, &format!("fr = \"{long}\""))).unwrap();
        assert_eq!(read.offers[0].about.said(true), long);
        let read = parse(&SAMPLE.replace(r#"fr = "Un emploi du temps""#, r#"fr = """#)).unwrap();
        assert_eq!(read.offers[0].name.said(true), "A timetable");
        let read = parse(&SAMPLE.replace(r#"en = "A timetable", fr = "Un emploi du temps""#, r#"en = "", fr = """#)).unwrap();
        assert_eq!(read.offers[0].name.said(false), "timetable");
        // An interface this Sioul does not speak is listed, not usable.
        assert!(!parse(&SAMPLE.replace("interface = 1", "interface = 2")).unwrap().offers[0].usable());
        // Its summary: optional; one language enough; one that does not read passed over, the offer kept.
        assert!(parse(SAMPLE).unwrap().offers[0].summary.is_empty());
        let summed = SAMPLE.replace("brings = [", "summary = { en = \"A pupil's lessons.\" }\nbrings = [");
        let read = parse(&summed).unwrap();
        assert_eq!((read.offers[0].summary.said(false), read.offers[0].summary.said(true)), ("A pupil's lessons.", "A pupil's lessons."));
        let read = parse(&SAMPLE.replace("brings = [", "summary = 3\nbrings = [")).unwrap();
        assert_eq!(read.offers.len(), 1, "{:?}", read.left_out);
        assert!(read.offers[0].summary.is_empty());
        // Kept in this device's record and read back with it; none is not written.
        let kept = toml::to_string(&parse(&summed).unwrap().offers[0]).unwrap();
        assert_eq!(toml::from_str::<Offer>(&kept).unwrap().summary.said(false), "A pupil's lessons.");
        assert!(!toml::to_string(&parse(SAMPLE).unwrap().offers[0]).unwrap().contains("summary"));
        // What its tasks are: the same.
        let named = SAMPLE.replace("brings = [", "tasks_are = { en = \"A reminder.\", fr = \"Un rappel.\" }\nbrings = [");
        let offer = parse(&named).unwrap().offers.remove(0);
        assert_eq!((offer.tasks_are.said(false), offer.tasks_are.said(true)), ("A reminder.", "Un rappel."));
        assert_eq!(toml::from_str::<Offer>(&toml::to_string(&offer).unwrap()).unwrap().tasks_are, offer.tasks_are);
        let read = parse(&SAMPLE.replace("brings = [", "tasks_are = 3\nbrings = [")).unwrap();
        assert!(read.offers.len() == 1 && read.offers[0].tasks_are.is_empty(), "{:?}", read.left_out);
    }

    #[test]
    fn the_address_watched_for_ends_its_scheme_and_host() {
        for (address, watched) in [("app://cb", true), ("app://cb/x", true), ("app://cb?code=1", true), ("app://cb#y", true), ("app://cbx", false), ("app://cb.other.example/?code=1", false), ("app://c", false)] {
            assert_eq!(returns_to(address, "app://cb"), watched, "{address}");
        }
        assert!(!returns_to("app://cb", ""));
    }

    #[test]
    fn an_update_asks_more_by_a_host_or_a_sign_in() {
        let offer = parse(SAMPLE).unwrap().offers.remove(0);
        let accepted = offer.grants();
        assert!(!accepted.asks_more_than(&accepted));
        let mut fewer = accepted.clone();
        fewer.hosts.remove("sso.example.org");
        fewer.sign_in = None;
        assert!(!fewer.asks_more_than(&accepted), "less is never more");
        let mut host = accepted.clone();
        host.hosts.insert("other.example.org".into());
        assert!(host.asks_more_than(&accepted));
        let mut sign_in = fewer.clone();
        sign_in.sign_in = Some("example-app://sign-in-callback".into());
        assert!(sign_in.asks_more_than(&fewer), "a sign-in where there was none");
        let mut other = accepted.clone();
        other.sign_in = Some("example-app://elsewhere".into());
        assert!(other.asks_more_than(&accepted), "another sign-in");
    }

    /// A credentials sign-in: its manifest has `credentials` and no redirect
    /// `sign_in`. Built by replacing SAMPLE's sign-in line.
    fn credentials_sample(credentials: &str) -> String {
        SAMPLE.replace(r#"sign_in = "example-app://sign-in-callback""#, &format!("credentials = [{credentials}]"))
    }

    /// A credential field may carry the publisher's words (26 November 2026:
    /// Planity's "iCal private link" and where it is found): read by kind,
    /// in either language; one too long, or that does not read, is passed
    /// over and Sioul's own word shows, never the offer refused; a manifest
    /// without them reads as before.
    #[test]
    fn a_credential_field_may_carry_the_publishers_words() {
        let sample = credentials_sample(r#""email", "password", "web-address""#);
        let with = |fields: &str| parse(&format!("{sample}{fields}")).unwrap();
        let read = with("\n[extension.fields.web-address]\nlabel = { en = \"iCal private link\", fr = \"Lien iCal privé\" }\nhelp = { en = \"In the service: Admin, then « Sync ».\", fr = \"Dans le service : Admin, puis « Synchroniser ».\" }\n");
        assert!(read.left_out.is_empty(), "{:?}", read.left_out);
        let words = &read.offers[0].fields["web-address"];
        assert_eq!((words.label_in(false).as_deref(), words.label_in(true).as_deref()), (Some("iCal private link"), Some("Lien iCal privé")));
        assert_eq!(words.help_in(true).as_deref(), Some("Dans le service : Admin, puis « Synchroniser »."));
        // One language alone: the other shows it.
        let english = with("\n[extension.fields.web-address]\nlabel = { en = \"iCal private link\" }\n");
        assert_eq!(english.offers[0].fields["web-address"].label_in(true).as_deref(), Some("iCal private link"));
        assert_eq!(english.offers[0].fields["web-address"].help_in(false), None);
        // Too long, a line break: Sioul's word instead; words that do not read: passed over, the offer kept.
        let long = with(&format!("\n[extension.fields.web-address]\nlabel = {{ en = \"{}\" }}\nhelp = {{ en = \"{}\" }}\n", "l".repeat(MOST_LABEL + 1), "h".repeat(MOST_HELP + 1)));
        assert_eq!((long.offers[0].fields["web-address"].label_in(false), long.offers[0].fields["web-address"].help_in(false)), (None, None));
        assert_eq!(with("\n[extension.fields.web-address]\nlabel = { en = \"Link\\n\\u202Eknil\" }\n").offers[0].fields["web-address"].label_in(false).as_deref(), Some("Linkknil"));
        let odd = with("\n[extension.fields]\nweb-address = 7\nemail = { label = { en = \"Salon email\" } }\n");
        assert_eq!(odd.offers.len(), 1, "{:?}", odd.left_out);
        assert_eq!(odd.offers[0].fields.keys().collect::<Vec<_>>(), vec!["email"]);
        let numbered = parse(&format!("{sample}\nfields = 3\n")).unwrap();
        assert!(numbered.offers.len() == 1 && numbered.offers[0].fields.is_empty(), "words that do not read: none, the offer kept");
        // None given: none, and the record of the offer is written without them.
        let bare = parse(&sample).unwrap();
        assert!(bare.offers[0].fields.is_empty());
        assert!(!toml::to_string(&bare.offers[0]).unwrap().contains("fields"));
        // Their words ask for nothing more: no question before an update that only words them.
        assert!(!read.offers[0].grants().asks_more_than(&bare.offers[0].grants()));
    }

    #[test]
    fn a_credentials_sign_in_is_read_and_checked() {
        let manifest = parse(&credentials_sample(r#""email", "password""#)).unwrap();
        let offer = &manifest.offers[0];
        assert_eq!(offer.credentials, vec![CredField::Email, CredField::Password]);
        assert!(offer.sign_in.is_none());
        // It keeps a sign-in as a redirect's does: it runs only once signed in.
        assert!(offer.signs_in() && parse(SAMPLE).unwrap().offers[0].signs_in());
        assert!(!parse(&SAMPLE.replace(r#"sign_in = "example-app://sign-in-callback""#, "")).unwrap().offers[0].signs_in());
        assert_eq!(offer.grants().credentials, vec![CredField::Email, CredField::Password]);
        assert_eq!(CredField::OneTimeCode.tag(), "one-time-code");
        assert!(CredField::Password.masked() && !CredField::Email.masked());
        // A pasted link: its own kind, shown plain.
        let link = parse(&credentials_sample(r#""email", "password", "web-address""#)).unwrap();
        assert_eq!(link.offers[0].credentials, vec![CredField::Email, CredField::Password, CredField::WebAddress]);
        assert_eq!(link.offers[0].grants().credentials, vec![CredField::Email, CredField::Password, CredField::WebAddress]);
        assert_eq!(CredField::WebAddress.tag(), "web-address");
        assert!(!CredField::WebAddress.masked(), "a link is shown as it is pasted");
        // Each tag is the word serde reads and writes (the call's key, the state's row).
        for field in [CredField::Email, CredField::Username, CredField::Password, CredField::Server, CredField::OneTimeCode, CredField::WebAddress] {
            assert_eq!(serde_json::to_value(field).unwrap(), field.tag(), "{field:?}");
        }
        // Each kind reads; all six, within the four-field cap.
        assert!(parse(&credentials_sample(r#""username", "password", "server", "one-time-code""#)).is_ok());
        assert!(parse(&credentials_sample(r#""web-address", "password""#)).is_ok());
        // Unknown kind, no password, a field twice, more than four, and both a
        // redirect sign-in and credentials: each leaves the offer out. A link counts in the four.
        for credentials in [
            r#""api-key", "password""#,
            r#""web_address", "password""#,
            r#""email", "username""#,
            r#""password", "password""#,
            r#""web-address", "web-address", "password""#,
            r#""email", "username", "server", "one-time-code", "password""#,
            r#""email", "username", "web-address", "one-time-code", "password""#,
        ] {
            let read = parse(&credentials_sample(credentials)).unwrap();
            assert!(read.offers.is_empty() && read.left_out.len() == 1, "{credentials}");
        }
        // SAMPLE keeps its redirect sign_in; credentials beside it ask the form first, then the page (28 December 2026).
        let both = SAMPLE.replace(r#"file = "timetable-0.1.0.wasm""#, "credentials = [\"token\"]\nfile = \"timetable-0.1.0.wasm\"");
        let read = parse(&both).unwrap();
        assert_eq!((read.offers.len(), read.offers[0].credentials.clone(), read.offers[0].sign_in.is_some()), (1, vec![CredField::Token], true), "a redirect sign-in and credentials together");
    }

    /// A sign-in that returns to an `https` page Sioul stops at: a host and a
    /// path of their own, never one of the manifest's hosts, never a bare host,
    /// a query or a user; any other scheme as before.
    #[test]
    fn a_sign_in_may_return_to_an_https_page_of_another_host() {
        let named = |host: &str| ["api.example.org", "sso.example.org"].contains(&host);
        assert!(https_return("https://app.example.net/bank-return", &named));
        assert!(https_return("https://app.example.net/a/b-c_d", &named));
        for refused in ["https://api.example.org/return", "https://app.example.net", "https://app.example.net/", "https://app.example.net/r?x=1", "https://user@app.example.net/r", "https://app.example.net:8443/r", "http://app.example.net/r", "https://app.example.net/r#x"] {
            assert!(!https_return(refused, &named), "{refused}");
        }
        let returning = |prefix: &str| SAMPLE.replace(r#"sign_in = "example-app://sign-in-callback""#, &format!("sign_in = \"{prefix}\""));
        assert_eq!(parse(&returning("https://app.example.net/bank-return")).unwrap().offers.len(), 1);
        assert!(parse(&returning("https://sso.example.org/return")).unwrap().offers.is_empty(), "a page of the sign-in itself");
        assert!(parse(&returning("https://")).unwrap().offers.is_empty(), "any page at all");
    }

    /// A token sign-in: `token` alone is enough, masked; its page to make one
    /// is on a host of the list or a domain one is under, and only beside a
    /// token; the senders that wake it likewise.
    #[test]
    fn a_token_its_page_and_its_senders_are_read_and_checked() {
        let github = |more: &str| {
            SAMPLE
                .replace(r#"sign_in = "example-app://sign-in-callback""#, &format!("credentials = [\"token\"]\n{more}"))
                .replace(r#"hosts = ["api.example.org", "sso.example.org"]"#, r#"hosts = ["api.example.org"]"#)
                .replace(r#"brings = ["agenda"]"#, r#"brings = ["tasks"]"#)
        };
        let read = parse(&github(r#"make_token = "https://example.org/settings/tokens/new?name=Sioul&issues=read"
woken_by = ["notifications@example.org"]"#))
        .unwrap();
        let offer = &read.offers[0];
        assert_eq!(offer.credentials, vec![CredField::Token]);
        assert!(CredField::Token.masked() && CredField::Token.tag() == "token");
        assert_eq!(serde_json::to_value(CredField::Token).unwrap(), "token");
        assert!(offer.usable(), "tasks are a kind this Sioul takes");
        assert_eq!(make_token_site(offer.make_token.as_deref().unwrap()), "example.org");
        assert_eq!(offer.woken_by, vec!["notifications@example.org".to_string()]);
        assert!(parse(&github("")).unwrap().offers.len() == 1, "neither is needed");
        for (more, why) in [
            (r#"make_token = "https://elsewhere.example.com/new""#, "another host"),
            (r#"make_token = "https://org/new""#, "a top-level domain alone"),
            (r#"make_token = "https://example.org.uk/new""#, "not the host's own domain"),
            (r#"make_token = "http://example.org/new""#, "not https"),
            (r#"make_token = "https://user@example.org/new""#, "a user name"),
            (r#"make_token = "https://example.org:8443/new""#, "a port"),
            (r#"woken_by = ["notifications@elsewhere.example.com"]"#, "a sender of another host"),
            (r#"woken_by = ["Notifications@example.org"]"#, "not in lower case"),
            (r#"woken_by = ["a@example.org", "b@example.org", "c@example.org", "d@example.org", "e@example.org"]"#, "five senders"),
        ] {
            let read = parse(&github(more)).unwrap();
            assert!(read.offers.is_empty() && read.left_out.len() == 1, "{why}");
        }
        // A page to make a token without a token field: a fault.
        let password = SAMPLE.replace(r#"sign_in = "example-app://sign-in-callback""#, "credentials = [\"password\"]\nmake_token = \"https://api.example.org/new\"");
        assert!(parse(&password).unwrap().offers.is_empty());
        // A public suffix is never a domain the hosts are under.
        assert!(!make_token_named("https://github.io/new", &["octo--x.github.io".to_string()]));
        assert!(!make_token_named("https://co.uk/new", &["api.example.co.uk".to_string()]));
        assert!(make_token_named("https://example.co.uk/new", &["api.example.co.uk".to_string()]));
        // Another host of the same organisational domain: a service's settings beside its API.
        assert!(make_token_named("https://connect.garmin.com/app/settings/personalApiToken", &["personal.connectapi.garmin.com".to_string()]));
        assert!(!make_token_named("https://garmin.example.com/new", &["personal.connectapi.garmin.com".to_string()]));
        assert!(!make_token_named("https://someone.github.io/new", &["octo--x.github.io".to_string()]), "two people's names under a public suffix");
        // A token beside a password is fine.
        assert_eq!(parse(&credentials_sample(r#""username", "token""#)).unwrap().offers.len(), 1);
    }

    #[test]
    fn an_update_asks_more_by_a_credential_field() {
        let accepted = parse(&credentials_sample(r#""email", "password""#)).unwrap().offers.remove(0).grants();
        assert!(!accepted.asks_more_than(&accepted));
        // Fewer fields: never more.
        let mut fewer = accepted.clone();
        fewer.credentials = vec![CredField::Password];
        assert!(!fewer.asks_more_than(&accepted));
        // A new field: more.
        let mut more = accepted.clone();
        more.credentials.push(CredField::OneTimeCode);
        assert!(more.asks_more_than(&accepted), "a field not accepted before");
        // A link newly asked for beside the email and the password: more.
        let mut link = accepted.clone();
        link.credentials.push(CredField::WebAddress);
        assert!(link.asks_more_than(&accepted), "a web address not accepted before");
        assert!(!accepted.asks_more_than(&link), "dropping the link is less");
        // Credentials where there were none.
        let none = Grants::default();
        assert!(accepted.asks_more_than(&none), "credentials where there were none");
    }

    /// The methods an offer's requests may use (the review of 15 December
    /// 2026, B1). Absent: GET and POST, as before the field. Named: those this
    /// Sioul sends, in any case, once each, in `METHODS`' order; a method it
    /// does not send never widens anything. A list that is empty, names none
    /// it sends, or does not read gives no method at all, and such an offer is
    /// listed but not usable here. Kept in this device's record as read; a
    /// record written before the field gives GET and POST. An update that asks
    /// for POST where GET alone was accepted asks again; one that narrows does
    /// not; what an accepted offer is still given under a newer list is what
    /// both give.
    #[test]
    fn an_offer_s_methods_are_read_kept_and_never_widened() {
        let with = |methods: &str| SAMPLE.replace(r#"brings = ["agenda"]"#, &format!("brings = [\"agenda\"]\n{methods}"));
        let read = |methods: &str| parse(&with(methods)).unwrap().offers.remove(0);
        let before = parse(SAMPLE).unwrap().offers.remove(0);
        assert_eq!(before.methods, None);
        assert_eq!(before.grants().methods, every_method());
        assert!(!before.only_reads() && before.usable());
        let get = read(r#"methods = ["GET"]"#);
        assert_eq!(get.methods, Some(vec!["GET".to_string()]));
        assert_eq!(get.grants().methods, BTreeSet::from(["GET".to_string()]));
        assert!(get.only_reads() && get.usable());
        for same in [r#"methods = ["get"]"#, r#"methods = ["Get", "GET"]"#, r#"methods = ["GET", "TRACE", "PATCH"]"#, r#"methods = ["patch", "get"]"#] {
            assert_eq!(read(same).methods, get.methods, "{same}");
            assert!(read(same).only_reads(), "{same}");
        }
        assert_eq!(read(r#"methods = ["post", "GET"]"#).methods, Some(vec!["GET".to_string(), "POST".to_string()]), "kept in METHODS' order");
        for none in ["methods = []", r#"methods = ["PATCH"]"#, r#"methods = "GET""#, "methods = [1]", "methods = { GET = true }"] {
            let parsed = parse(&with(none)).unwrap();
            assert_eq!(parsed.offers.len(), 1, "{none}: listed, {:?}", parsed.left_out);
            let offer = &parsed.offers[0];
            assert!(offer.grants().methods.is_empty(), "{none}: no method at all, never every method");
            assert!(!offer.usable() && !offer.only_reads(), "{none}");
        }
        // Kept in this device's record as read; a record written before the field gives GET and POST.
        let kept: Offer = toml::from_str(&toml::to_string(&get).unwrap()).unwrap();
        assert_eq!(kept.methods, get.methods);
        let empty = read("methods = []");
        let kept_empty: Offer = toml::from_str(&toml::to_string(&empty).unwrap()).unwrap();
        assert!(kept_empty.grants().methods.is_empty(), "no method stays no method");
        assert!(!toml::to_string(&before).unwrap().contains("methods"));
        let older: Offer = toml::from_str(&toml::to_string(&before).unwrap()).unwrap();
        assert_eq!(older.grants().methods, every_method());
        // Asks for more: POST where GET alone was accepted, or every method after GET alone; less never asks.
        assert!(before.grants().asks_more_than(&get.grants()));
        assert!(read(r#"methods = ["GET", "POST"]"#).grants().asks_more_than(&get.grants()));
        assert!(!get.grants().asks_more_than(&before.grants()), "reading alone after GET and POST is less");
        assert!(!read(r#"methods = ["GET", "PATCH"]"#).grants().asks_more_than(&get.grants()), "an unknown method asks for nothing");
        assert!(read(r#"methods = ["GET", "DELETE"]"#).grants().asks_more_than(&get.grants()), "DELETE asks again");
        // What an accepted offer is still given under a newer list.
        assert_eq!(before.methods_under(&before), None);
        assert_eq!(before.methods_under(&get), Some(vec!["GET".to_string()]));
        assert_eq!(get.methods_under(&before), Some(vec!["GET".to_string()]), "accepted reading alone stays reading alone");
        // A record a newer Sioul could write by hand with a method this one does not send: none given.
        let odd = Offer { methods: Some(vec!["PATCH".into()]), ..before.clone() };
        assert!(odd.grants().methods.is_empty() && !odd.usable());
    }

    /// The acts an offer names (28 December 2026): those Sioul knows, once
    /// each, in its order; anything else none. An offer that names acts reads
    /// alone outside an act's call, GET only, whatever its methods; one with
    /// none never sends PUT nor DELETE outside it either; an act's call is
    /// given every method accepted. An update that offers a new act asks
    /// again; an offer without methods is given GET and POST, never PUT nor
    /// DELETE. Kept in this device's record as read.
    #[test]
    fn an_offer_s_acts_are_read_and_its_other_calls_only_read() {
        let with = |lines: &str| SAMPLE.replace(r#"brings = ["agenda"]"#, &format!("brings = [\"agenda\"]\n{lines}"));
        let read = |lines: &str| parse(&with(lines)).unwrap().offers.remove(0);
        let before = parse(SAMPLE).unwrap().offers.remove(0);
        assert!(before.acts.is_empty() && !before.grants().methods.contains("PUT") && !before.grants().methods.contains("DELETE"), "no methods: GET and POST alone");
        let acting = read("methods = [\"GET\", \"POST\", \"PUT\", \"DELETE\"]\nacts = [\"delete\", \"Finalize\", \"send\", \"delete\"]");
        assert_eq!(acting.acts, vec!["finalize".to_string(), "delete".to_string()], "known ones, once, in ACTS' order");
        for none in ["acts = \"finalize\"", "acts = [1]", "acts = []", "acts = [\"send\"]"] {
            assert!(read(none).acts.is_empty(), "{none}");
        }
        let grants = acting.grants();
        assert_eq!(grants.for_call(true).methods, BTreeSet::from(["GET", "POST", "PUT", "DELETE"].map(String::from)), "an act: every method accepted");
        assert_eq!(grants.for_call(false).methods, BTreeSet::from(["GET".to_string()]), "any other call reads alone");
        let plain = read("methods = [\"GET\", \"POST\", \"DELETE\"]").grants();
        assert_eq!(plain.for_call(false).methods, BTreeSet::from(["GET", "POST"].map(String::from)), "no acts: never DELETE outside an act");
        assert_eq!(before.grants().for_call(false), before.grants(), "an offer of before is given what it was");
        // A new act asks again; fewer do not.
        let finalizing = read("methods = [\"GET\", \"PUT\"]\nacts = [\"finalize\"]");
        assert!(acting.grants().asks_more_than(&finalizing.grants()));
        assert!(!finalizing.grants().asks_more_than(&acting.grants()));
        // Kept as read; a record of before has none.
        let kept: Offer = toml::from_str(&toml::to_string(&acting).unwrap()).unwrap();
        assert_eq!(kept.acts, acting.acts);
        assert!(!toml::to_string(&before).unwrap().contains("acts"));
    }

    /// A pace is read and bounded; an offer without one has none; it asks for nothing more.
    #[test]
    fn a_pace_is_read_and_bounded() {
        let paced = |pace: &str| SAMPLE.replace(r#"brings = ["agenda"]"#, &format!("brings = [\"agenda\"]\npace = {pace}"));
        let read = parse(&paced("{ requests = 25, seconds = 5 }")).unwrap();
        assert_eq!(read.offers[0].pace, Some(Pace { requests: 25, seconds: 5 }));
        assert_eq!(parse(SAMPLE).unwrap().offers[0].pace, None);
        for wrong in ["{ requests = 0, seconds = 5 }", "{ requests = 101, seconds = 5 }", "{ requests = 25, seconds = 0 }", "{ requests = 25, seconds = 3601 }", "{ requests = 25 }", "\"fast\""] {
            let read = parse(&paced(wrong)).unwrap();
            assert!(read.offers.is_empty() && read.left_out.len() == 1, "{wrong}");
        }
        let offer = parse(&paced("{ requests = 25, seconds = 5 }")).unwrap().offers.remove(0);
        assert!(!offer.grants().asks_more_than(&parse(SAMPLE).unwrap().offers[0].grants()), "a pace asks for nothing more");
        // Kept in this device's record as read.
        let kept: Offer = toml::from_str(&toml::to_string(&offer).unwrap()).unwrap();
        assert_eq!(kept.pace, offer.pace);
    }
}
