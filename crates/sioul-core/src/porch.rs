// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The Porch: where new mail waits, checked and sorted, until you look.
//!
//! Every message gets one lane and the reasons for it. The order of the checks
//! is the order of what protects you most: forged mail first, then spam, then
//! the short-lived codes that cannot wait, then projects, then the rest
//! (docs/porch.md). The core returns facts; the sentences are the
//! translator's (`i18n`), in your language.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::card::Card;
use crate::projects::{ProjectStore, RouteMatch};
use crate::codes::{self, CodeKind, OneTimeCode};
use crate::config::{Priority, Source};
use crate::lookalike;
use crate::maildir;
use crate::state::PorchState;
use crate::trust::{self, Proof, Trust};
use std::path::{Path, PathBuf};

/// Where a message waits.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Lane {
    /// A one-time code, a password, a reset, a link you asked for: shown at
    /// once, the one exception to the windows (with a warning when its sender is not verified).
    RightNow,
    /// Blocked, or flagged as spam by your provider: set aside, never deleted.
    SetAside,
    /// Not from who it claims to be (docs/porch.md, "Forged mail"): its
    /// domain disowns it (DMARC fails under a policy that says so), or it
    /// borrows an identity (a brand, a public service, your mail host, your
    /// own domain) from outside that identity's domains. Never notified,
    /// never counted, never deleted; moved into the account's forged-mail
    /// folder once you chose one (`forged`).
    Forged,
    /// It belongs to a project (its id).
    Project(String),
    /// From someone new: it waits until you let them in.
    Screener,
    /// Newsletters and automatic notifications: filed, readable anytime.
    Filed,
    /// From people you know, outside any project.
    People,
    /// From an account you ranked below the others: folded at the bottom.
    Low,
    /// To a shielded public address (its account), from someone you have not let in.
    Public(String),
    /// To a shielded address, and hostile: set aside, its words never shown.
    Hostile,
    /// What your own spam filter flagged, or moved into a Junk folder, as
    /// you chose for its verdict (`spam::Actions`): waiting for your word,
    /// Spam or Not spam, folded, never notified.
    Review,
}

/// Why a message is where it is.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub enum Reason {
    /// A shielded address's message read as hostile: insults, harassment, threats.
    Hostile,
    /// A shielded address's message, calm or rude, and what it is about.
    Public(crate::shield::Topic),
    /// Why the sender is believed or not.
    Trust(Proof),
    Forged,
    Spam { source: &'static str, score: Option<f32> },
    /// Sioul's own filter finds it probably spam: how likely, from 0 to 1.
    LearnedSpam { p: f32 },
    /// Sioul's own filter finds it maybe spam.
    Unsure { p: f32 },
    /// Sioul's own filter finds it probably not spam (flagged or moved only
    /// when you chose so for such mail).
    LearnedHam { p: f32 },
    /// Your own filter moved it into its account's Junk folder: "Not spam" brings it back.
    MovedToJunk,
    /// You blocked the sender: set aside for good, never shown.
    Blocked,
    /// The name shown claims a brand the address does not belong to.
    Impersonation { brand: String, domain: String },
    /// A code, password, reset or link: shown at once.
    ExpiresSoon(CodeKind),
    /// It looks like a code, but its sender is not verified: shown at once, with a warning.
    UnverifiedCode(CodeKind),
    /// Verified, from one of your own addresses to another: always let in.
    /// Said too of your verified mail a project took (its lane the
    /// project's): never told as new mail (`mailnote::never`).
    FromYourself,
    /// From one of your own addresses, not verified and not forged, with its
    /// copy kept in one of your Sent folders (`yours_by_sent_copy`: unsigned,
    /// or its signature broken by a provider's Subject tag). Never told as
    /// new mail, its lane what a stranger's would be.
    OwnAddress,
    Project { project_id: String, matched: Vec<RouteMatch> },
    /// It answers or cites a message of a project's conversation, from a
    /// sender who neither wrote nor received that message
    /// (`ProjectStore::cited`): it keeps its own lane, and « Link to… »
    /// opens on that project to bring it in.
    CitesProject { project_id: String },
    Newsletter,
    Automatic,
    FirstMessage,
    /// SPF and DKIM both failed, and nothing else vouches for it
    /// (`trust::authenticated`): its sender counts as nobody you know,
    /// whoever its address is.
    NotAuthenticated,
    KnownPerson,
    /// It came through an account you ranked below the others.
    LowPriority,
}

/// A reason as the triages kept for the next start write it (`Reason`'s
/// own shape), read back: the spam verdict's source as a name of its own
/// (`Reason` holds it as one of the names Sioul reads, `&'static str`, which
/// a reading cannot borrow for good).
#[derive(serde::Deserialize)]
enum ReasonKept {
    Hostile,
    Public(crate::shield::Topic),
    Trust(Proof),
    Forged,
    Spam { source: String, score: Option<f32> },
    LearnedSpam { p: f32 },
    Unsure { p: f32 },
    LearnedHam { p: f32 },
    MovedToJunk,
    Blocked,
    Impersonation { brand: String, domain: String },
    ExpiresSoon(CodeKind),
    UnverifiedCode(CodeKind),
    FromYourself,
    OwnAddress,
    Project { project_id: String, matched: Vec<RouteMatch> },
    CitesProject { project_id: String },
    Newsletter,
    Automatic,
    FirstMessage,
    NotAuthenticated,
    KnownPerson,
    LowPriority,
}

impl From<ReasonKept> for Reason {
    fn from(kept: ReasonKept) -> Reason {
        match kept {
            ReasonKept::Hostile => Reason::Hostile,
            ReasonKept::Public(topic) => Reason::Public(topic),
            ReasonKept::Trust(proof) => Reason::Trust(proof),
            ReasonKept::Forged => Reason::Forged,
            // The names `trust::read_spam_verdict` gives; another reads as SpamAssassin's, the usual one.
            ReasonKept::Spam { source, score } => Reason::Spam { source: if source == "rspamd" { "rspamd" } else { "SpamAssassin" }, score },
            ReasonKept::LearnedSpam { p } => Reason::LearnedSpam { p },
            ReasonKept::Unsure { p } => Reason::Unsure { p },
            ReasonKept::LearnedHam { p } => Reason::LearnedHam { p },
            ReasonKept::MovedToJunk => Reason::MovedToJunk,
            ReasonKept::Blocked => Reason::Blocked,
            ReasonKept::Impersonation { brand, domain } => Reason::Impersonation { brand, domain },
            ReasonKept::ExpiresSoon(kind) => Reason::ExpiresSoon(kind),
            ReasonKept::UnverifiedCode(kind) => Reason::UnverifiedCode(kind),
            ReasonKept::FromYourself => Reason::FromYourself,
            ReasonKept::OwnAddress => Reason::OwnAddress,
            ReasonKept::Project { project_id, matched } => Reason::Project { project_id, matched },
            ReasonKept::CitesProject { project_id } => Reason::CitesProject { project_id },
            ReasonKept::Newsletter => Reason::Newsletter,
            ReasonKept::Automatic => Reason::Automatic,
            ReasonKept::FirstMessage => Reason::FirstMessage,
            ReasonKept::NotAuthenticated => Reason::NotAuthenticated,
            ReasonKept::KnownPerson => Reason::KnownPerson,
            ReasonKept::LowPriority => Reason::LowPriority,
        }
    }
}

impl<'de> serde::Deserialize<'de> for Reason {
    fn deserialize<D: serde::Deserializer<'de>>(reading: D) -> Result<Reason, D::Error> {
        <ReasonKept as serde::Deserialize>::deserialize(reading).map(Reason::from)
    }
}

impl Reason {
    /// A spam verdict, your provider's or Sioul's own filter's: what "Not
    /// spam" answers, for good (`spam::labels::said_ham`).
    pub fn is_spam(&self) -> bool {
        matches!(self, Reason::Spam { .. } | Reason::LearnedSpam { .. })
    }

    /// Sioul's own filter's verdict: its class and how likely spam.
    pub fn learned(&self) -> Option<(crate::spam::Class, f32)> {
        use crate::spam::Class;
        match self {
            Reason::LearnedSpam { p } => Some((Class::Spam, *p)),
            Reason::Unsure { p } => Some((Class::Unsure, *p)),
            Reason::LearnedHam { p } => Some((Class::Ham, *p)),
            _ => None,
        }
    }

    /// The reason your own filter gives for a class.
    pub fn of_class(class: crate::spam::Class, p: f32) -> Reason {
        use crate::spam::Class;
        match class {
            Class::Spam => Reason::LearnedSpam { p },
            Class::Unsure => Reason::Unsure { p },
            Class::Ham => Reason::LearnedHam { p },
        }
    }
}

/// A message with its lane and the reasons, as the Porch shows it.
#[derive(Debug, Clone)]
pub struct Triaged {
    pub card: Card,
    pub lane: Lane,
    pub trust: Trust,
    pub code: Option<OneTimeCode>,
    pub reasons: Vec<Reason>,
    /// The priority of the account it came through.
    pub priority: Priority,
    /// The checks the verdict rests on: Sioul's, else the provider's.
    pub checks: Option<trust::AuthResults>,
    /// For a shielded address: its tone and topic.
    pub assessment: Option<crate::shield::Assessment>,
}

/// A list of who may reach you, one entry per line, `#` for comments: an
/// address, or a pattern holding `*` for any run of characters
/// (`*@example.org`: everyone there; `*@*.example.org`: its subdomains;
/// `news*@example.org`; `@example.org` and a bare `example.org` stand for
/// `*@example.org`); a phone number, `tel:+33465711234`, however written, or
/// a prefix with `*` (`tel:+3319900*`); a contact card, `contact:<its UID>`: all
/// its addresses and numbers, now and later; a category of your contacts,
/// `category:Friends`. Five such lists exist: the senders you let in (the
/// screener's), and who is safe, neutral, restricted or blocked (`Senders`).
#[derive(Debug, Clone, Default)]
pub struct SenderList {
    /// Patterns, lower case, as `normalize` writes them.
    patterns: Vec<String>,
    /// Categories of your contacts, as written (`category:Friends`).
    categories: Vec<String>,
    /// Phone numbers and prefixes, as written after `tel:`: compared by their key (`number_key`).
    numbers: Vec<String>,
    /// Contact cards, by their UID (`contact:…`).
    cards: Vec<String>,
}

/// What starts a line naming a category of your contacts: `category:Friends`.
/// Never a pattern: a pattern has no `:`.
pub const CATEGORY: &str = "category:";
/// What starts a line naming a phone number: `tel:+33465711234`.
pub const TEL: &str = "tel:";
/// What starts a line naming a contact card by its UID: `contact:…`.
pub const CONTACT: &str = "contact:";

/// What follows `head` at the start of a line, case aside; none when empty.
fn after<'a>(line: &'a str, head: &str) -> Option<&'a str> {
    let line = line.trim();
    let start = line.get(..head.len())?;
    start.eq_ignore_ascii_case(head).then(|| line[head.len()..].trim()).filter(|rest| !rest.is_empty())
}

/// The category a line names ("category:Friends" → "Friends"), as written;
/// none for an address or a pattern.
pub fn category_of(line: &str) -> Option<&str> {
    after(line, CATEGORY)
}

/// The card a line names, by its UID ("contact:…").
pub fn card_of(line: &str) -> Option<&str> {
    after(line, CONTACT)
}

/// The number a line names: after `tel:`, or a line that is only a number
/// ("+33 4 65 71 12 34", "04.65.71.12.34", a prefix "+3319900*"); none for
/// anything else.
pub fn number_of(line: &str) -> Option<&str> {
    if let Some(number) = after(line, TEL) {
        return Some(number);
    }
    let line = line.trim();
    let digits = line.chars().filter(char::is_ascii_digit).count();
    (digits >= 3 && line.chars().all(|c| c.is_ascii_digit() || "+*-./() \u{a0}\u{202f}".contains(c))).then_some(line)
}

/// A number's key, as `phones::key` reads it; a prefix keeps its `*`, its
/// digits in the international form when they say their country ("+33 1 99 00*",
/// "003319900*", or "019900*" read in France: "+3319900*"). None when empty.
pub fn number_key(number: &str, region: Option<&crate::phones::Region>) -> Option<String> {
    let number = number.trim();
    let number = after(number, TEL).unwrap_or(number);
    let Some((head, _)) = number.split_once('*') else {
        let key = crate::phones::key(number, region);
        return (!key.is_empty()).then_some(key);
    };
    let digits: String = head.chars().filter(char::is_ascii_digit).collect();
    let key = if head.trim_start().starts_with('+') {
        format!("+{digits}")
    } else if let Some(abroad) = digits.strip_prefix("00") {
        format!("+{abroad}")
    } else if let Some(national) = region.filter(|r| !r.trunk.is_empty()).and_then(|r| digits.strip_prefix(r.trunk).map(|n| (r, n))) {
        format!("+{}{}", national.0.calling, national.1)
    } else {
        digits
    };
    (!key.is_empty()).then(|| format!("{key}*"))
}

/// A category's name as categories are compared: trimmed, without case or
/// accents ("Amis", " amis " and "AMIS" are one), as contacts.rs compares them.
pub fn category_key(name: &str) -> String {
    crate::text::fold(name.trim()).into_iter().collect()
}

/// The senders you let in: they skip the screener.
pub type KnownSenders = SenderList;

/// An entry as a pattern: lower case; `@domain` and `domain` as `*@domain`.
/// None for what cannot be an address or a pattern.
pub fn normalize(entry: &str) -> Option<String> {
    let entry = entry.trim().to_ascii_lowercase();
    // A `:` is a category's, a card's or a number's line, never an address.
    if entry.is_empty() || entry.chars().any(|c| c.is_whitespace() || c == ',' || c == ';' || c == '<' || c == '>' || c == ':') {
        return None;
    }
    let pattern = match entry.strip_prefix('@') {
        Some(domain) => format!("*@{domain}"),
        None if !entry.contains('@') => format!("*@{entry}"),
        None => entry,
    };
    let (local, domain) = pattern.rsplit_once('@')?;
    (!local.is_empty() && !domain.is_empty() && !domain.contains('@')).then_some(pattern)
}

/// What one line of a list names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// An address, or a pattern of addresses (`normalize`).
    Address(String),
    /// A phone number's key (`phones::key`), or a prefix of keys ending with `*`.
    Number(String),
    /// A contact card, by its UID: all its addresses and numbers.
    Card(String),
    /// A category of your contacts, as written.
    Category(String),
}

impl Entry {
    /// What a line, or an entry typed, names: `category:…`, `contact:…`,
    /// a number (`tel:…`, or digits alone), else an address or a pattern.
    /// `region` reads numbers written without their country.
    pub fn read(text: &str, region: Option<&crate::phones::Region>) -> Option<Entry> {
        if let Some(name) = category_of(text) {
            return Some(Entry::Category(name.to_string()));
        }
        if let Some(uid) = card_of(text) {
            return Some(Entry::Card(uid.to_string()));
        }
        if let Some(number) = number_of(text) {
            return number_key(number, region).map(Entry::Number);
        }
        normalize(text).map(Entry::Address)
    }

    /// As a list's file writes it.
    pub fn line(&self) -> String {
        match self {
            Entry::Address(pattern) => pattern.clone(),
            Entry::Number(key) => format!("{TEL}{key}"),
            Entry::Card(uid) => format!("{CONTACT}{uid}"),
            Entry::Category(name) => format!("{CATEGORY}{name}"),
        }
    }

    /// As said to you: a domain without its "*@", a number as its key, a category by its name.
    pub fn shown(&self) -> String {
        match self {
            Entry::Address(pattern) => pattern.trim_start_matches("*@").to_string(),
            Entry::Number(key) => key.clone(),
            Entry::Card(uid) => uid.clone(),
            Entry::Category(name) => name.clone(),
        }
    }

    /// The same entry: categories compared without case or accents.
    pub fn same(&self, other: &Entry) -> bool {
        match (self, other) {
            (Entry::Category(a), Entry::Category(b)) => category_key(a) == category_key(b),
            (a, b) => a == b,
        }
    }
}

/// Whether `text` fits `pattern`, `*` standing for any run of characters.
fn fits(pattern: &str, text: &str) -> bool {
    let (p, t): (Vec<char>, Vec<char>) = (pattern.chars().collect(), text.chars().collect());
    let (mut i, mut j, mut star, mut mark) = (0, 0, None, 0);
    while j < t.len() {
        if i < p.len() && p[i] != '*' && p[i] == t[j] {
            i += 1;
            j += 1;
        } else if i < p.len() && p[i] == '*' {
            star = Some(i);
            mark = j;
            i += 1;
        } else if let Some(s) = star {
            i = s + 1;
            mark += 1;
            j = mark;
        } else {
            return false;
        }
    }
    p[i..].iter().all(|&c| c == '*')
}

/// How precise a pattern is: an address beats any pattern; between patterns,
/// the one with more written characters.
fn precision(pattern: &str) -> usize {
    let written = pattern.chars().filter(|&c| c != '*').count();
    if pattern.contains('*') { written } else { 10_000 + written }
}

impl SenderList {
    pub fn parse(text: &str) -> Self {
        let mut list = SenderList::default();
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            if let Some(name) = category_of(line) {
                if !list.categories.iter().any(|c| category_key(c) == category_key(name)) { // groups: a list's own lines
                    list.categories.push(name.to_string()); // groups: a list's own lines
                }
            } else if let Some(uid) = card_of(line) {
                if !list.cards.iter().any(|c| c == uid) {
                    list.cards.push(uid.to_string());
                }
            } else if let Some(number) = number_of(line) {
                if !list.numbers.iter().any(|n| n == number) {
                    list.numbers.push(number.to_string());
                }
            } else if let Some(pattern) = normalize(line)
                && !list.patterns.contains(&pattern)
            {
                list.patterns.push(pattern);
            }
        }
        list
    }

    /// The categories of your contacts it names, as written.
    pub fn categories(&self) -> &[String] {
        &self.categories // groups: a list's own lines
    }

    /// The numbers and prefixes it names, as written after `tel:`.
    pub fn numbers(&self) -> &[String] {
        &self.numbers
    }

    /// The contact cards it names, by their UID.
    pub fn cards(&self) -> &[String] {
        &self.cards
    }

    /// The first of `keys` (categories as compared, `category_key`) it names, as written.
    fn names_category(&self, keys: &[String]) -> Option<&str> {
        self.categories.iter().find(|c| keys.contains(&category_key(c))).map(String::as_str) // groups: a list's own lines
    }

    /// Whether it names this card (its UID).
    fn names_card(&self, uid: &str) -> bool {
        !uid.is_empty() && self.cards.iter().any(|c| c == uid)
    }

    /// Whether it holds this very address (not a pattern that fits it).
    fn holds(&self, address: &str) -> bool {
        self.patterns.iter().any(|p| !p.contains('*') && p == address)
    }

    /// Whether it holds this very number (`key`, as `number_key` reads it), not a prefix that fits it.
    fn holds_number(&self, key: &str, region: Option<&crate::phones::Region>) -> bool {
        self.numbers.iter().filter(|n| !n.contains('*')).any(|n| number_key(n, region).as_deref() == Some(key))
    }

    /// Its prefixes, keyed (`tel:+3319900*`).
    fn prefixes(&self, region: Option<&crate::phones::Region>) -> Vec<String> {
        self.numbers.iter().filter(|n| n.contains('*')).filter_map(|n| number_key(n, region)).collect()
    }

    /// How precisely the list names an address: its most precise entry that fits it.
    pub fn names(&self, address: &str) -> Option<usize> {
        let address = address.trim().to_ascii_lowercase();
        if address.is_empty() {
            return None;
        }
        self.patterns.iter().filter(|p| fits(p, &address)).map(|p| precision(p)).max()
    }

    pub fn knows(&self, card: &Card) -> bool {
        card.from_address.as_deref().is_some_and(|a| self.names(a).is_some())
    }

    /// Reads the file; the list is empty when it does not exist yet.
    pub fn load(path: &Path) -> SenderList {
        SenderList::parse(&crate::files::read_to_string(path).unwrap_or_default())
    }

    /// Every address and pattern: addresses, then patterns, each sorted.
    pub fn entries(&self) -> Vec<String> {
        let mut addresses: Vec<String> = self.patterns.iter().filter(|p| !p.contains('*')).cloned().collect();
        let mut patterns: Vec<String> = self.patterns.iter().filter(|p| p.contains('*')).cloned().collect();
        addresses.sort();
        patterns.sort();
        addresses.into_iter().chain(patterns).collect()
    }

    /// The file's lines but those `gone` names, written beside, then moved: a
    /// crash halfway never empties a list, which would let every blocked
    /// sender back in. Nothing is written when no line goes.
    /// Read and written under the file's lock, which the sharing takes too.
    fn rewrite(path: &Path, gone: impl Fn(&str) -> bool) -> Result<(), String> {
        crate::filelock::with_lock(path, || {
            let fail = |e: std::io::Error| format!("{}: {e}", path.display());
            let text = match crate::files::read_to_string(path) {
                Ok(text) => text,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(e) => return Err(fail(e)),
            };
            let kept: Vec<&str> = text.lines().filter(|l| !gone(l)).collect();
            if kept.len() == text.lines().count() {
                return Ok(());
            }
            let temporary = path.with_extension("txt.new");
            crate::files::write(&temporary, kept.join("\n") + "\n").and_then(|()| crate::files::rename(&temporary, path)).map_err(fail)
        })
    }

    /// A line at the end of the file, the file made if needed.
    fn append(path: &Path, line: &str) -> Result<(), String> {
        use std::io::Write;
        let fail = |e: std::io::Error| format!("{}: {e}", path.display());
        if let Some(parent) = path.parent() {
            crate::files::create_dir_all(parent).map_err(fail)?;
        }
        let mut file = crate::files::OpenOptions::new().create(true).append(true).open(path).map_err(fail)?;
        writeln!(file, "{line}").map_err(fail)
    }

    /// Takes an address or a pattern out of the file, keeping the other lines
    /// and the comments; `@example.org` and `*@example.org` are the same entry.
    pub fn remove(path: &Path, entry: &str) -> Result<(), String> {
        let entry = normalize(entry);
        SenderList::rewrite(path, |l| normalize(l).is_some() && normalize(l) == entry)
    }

    /// Takes a category's line out of the file, the other lines and the comments kept.
    pub fn remove_category(path: &Path, name: &str) -> Result<(), String> {
        let key = category_key(name);
        SenderList::rewrite(path, |l| category_of(l).is_some_and(|c| category_key(c) == key))
    }

    /// Takes an entry out of the file, however its line writes it (a number
    /// with or without spaces, a category without case or accents), the other
    /// lines and the comments kept.
    pub fn remove_entry(path: &Path, entry: &Entry, region: Option<&crate::phones::Region>) -> Result<(), String> {
        SenderList::rewrite(path, |l| !l.trim().starts_with('#') && Entry::read(l, region).is_some_and(|e| e.same(entry)))
    }

    /// Adds an entry at the end of the file, as `Entry::line` writes it; nothing when it is already there.
    pub fn add_entry(path: &Path, entry: &Entry, region: Option<&crate::phones::Region>) -> Result<(), String> {
        if let Entry::Category(name) = entry {
            return SenderList::add_category(path, name);
        }
        // Looked at and added under the file's lock, which the sharing takes too.
        crate::filelock::with_lock(path, || {
            let text = crate::files::read_to_string(path).unwrap_or_default();
            if text.lines().filter(|l| !l.trim().starts_with('#')).any(|l| Entry::read(l, region).is_some_and(|e| e.same(entry))) {
                return Ok(());
            }
            SenderList::append(path, &entry.line())
        })
    }

    /// Adds a category's line at the end of the file, as written; nothing when it is already there.
    pub fn add_category(path: &Path, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() || name.contains(['\n', '\r']) {
            return Err(format!("{name}: not a category"));
        }
        crate::filelock::with_lock(path, || {
            if SenderList::load(path).names_category(&[category_key(name)]).is_some() {
                return Ok(());
            }
            SenderList::append(path, &format!("{CATEGORY}{name}"))
        })
    }

    /// Adds an address or a pattern at the end of the file: lets a sender in, or
    /// marks them; nothing when it is already there.
    pub fn let_in(path: &Path, entry: &str) -> Result<(), String> {
        let pattern = normalize(entry).ok_or_else(|| format!("{}: not an address", entry.trim()))?;
        crate::filelock::with_lock(path, || {
            if SenderList::load(path).patterns.contains(&pattern) {
                return Ok(());
            }
            SenderList::append(path, &pattern)
        })
    }
}

/// The four lists (docs/porch.md, "Who may reach you, and when"): where an
/// entry is written. Who someone is (`reach::Who`) adds strangers, who are on
/// none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Standing {
    /// Friends, chosen colleagues, chosen family: by default, at any time.
    Safe,
    /// By your word, where a broader entry would say otherwise; anyone in your
    /// address books is neutral without it.
    Neutral,
    /// Those you hear from only at chosen times: by default, in working hours.
    Restricted,
    /// Spam, harassment: never, on any channel.
    Blocked,
}

impl Standing {
    /// The four, in the order the lists are shown.
    pub const ALL: [Standing; 4] = [Standing::Safe, Standing::Neutral, Standing::Restricted, Standing::Blocked];

    pub fn read(text: &str) -> Option<Standing> {
        match text {
            "safe" => Some(Standing::Safe),
            "neutral" => Some(Standing::Neutral),
            "restricted" => Some(Standing::Restricted),
            "blocked" => Some(Standing::Blocked),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Standing::Safe => "safe",
            Standing::Neutral => "neutral",
            Standing::Restricted => "restricted",
            Standing::Blocked => "blocked",
        }
    }
}

/// What decided who someone is, the most precise first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum By {
    /// Their own address, on a list.
    Address,
    /// Their own number, on a list.
    Number,
    /// Their card, on a list (`contact:<UID>`): your choice for the person.
    Card,
    /// A category their card is in.
    Category,
    /// A pattern their address fits: a domain, `news*@`.
    Domain,
    /// A prefix their number starts with.
    Prefix,
    /// You let them in through the screener: neutral.
    LetIn,
    /// In your address books, on no list: neutral.
    Book,
    /// Nobody: a stranger.
    Default,
    /// Their card is one of your people's (`persons::Circle`): safe
    /// everywhere but in what reaches you (`Judged::circle`).
    Circle,
}

/// Who someone is, and why.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Judged {
    pub who: crate::reach::Who,
    pub by: By,
    /// What decided: the address or the number, the card's name, the category
    /// as the list writes it, the pattern, the name of the person of Your
    /// people the card is; "" when nothing did.
    pub name: String,
    /// Their card's name when they are in your address books, whatever decided; "" otherwise.
    pub card: String,
    /// Their card is one of your people's (`By::Circle`): who reads `who`
    /// sees them as safe; what reaches you reads the row Your people
    /// (`attention::Person::of`).
    pub circle: bool,
}

impl Judged {
    /// Nobody names them: a stranger.
    pub fn stranger() -> Judged {
        Judged { who: crate::reach::Who::Stranger, by: By::Default, name: String::new(), card: String::new(), circle: false }
    }

    /// Their row in what reaches you (`attention::Person::of`): Your people's when they are one of them.
    pub fn row(&self) -> crate::attention::Person {
        crate::attention::Person::of(self.who, self.circle)
    }
}

/// A name as chat senders are matched to cards: its words, one space between
/// them, without case. Accents count: "Hélène" is not "Helene".
pub fn name_key(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// The groups of a card that decide who may reach the person: its own,
/// unless its address book is one whose groups are held back (a book
/// someone else can write, its groups not said to count:
/// `addressbooks::groups_held_back`). The one reading of a card's groups for
/// the lists (review V2): their index (`Book::trusting`), "Add everyone on
/// the Safe list" (`everywhere::from_safe`) and what a move or a group says
/// it does to who may reach the person (`Senders::standing_by_groups`, the
/// question of each act) all go through it.
/// `nothing_else_reads_a_card_s_groups_to_decide_a_list` checks it.
pub fn deciding_groups<'a>(contact: &'a crate::contacts::Contact, held: &std::collections::BTreeSet<String>) -> &'a [String] {
    if held.contains(&contact.place) { &[] } else { &contact.categories } // groups: deciding
}

/// Whether a card is in a group, as the lists read its groups (`deciding_groups`).
pub fn in_deciding_group(contact: &crate::contacts::Contact, category: &str, held: &std::collections::BTreeSet<String>) -> bool {
    let wanted = category_key(category);
    !wanted.is_empty() && deciding_groups(contact, held).iter().any(|c| category_key(c) == wanted)
}

/// A card of your address books, as who may reach you needs it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BookCard {
    pub uid: String,
    /// Its file (`contacts::Contact::key`).
    pub key: String,
    pub name: String,
    /// Its categories, as compared (`category_key`).
    pub categories: Vec<String>,
    /// Its addresses, lower case.
    pub addresses: Vec<String>,
    /// It is in a book whose groups are held back (`Book::trusting`'s
    /// `held`: someone else can write it): its link to one of your people
    /// puts nobody in the circle by itself (review L8).
    pub held: bool,
}

/// Your address books, as who may reach you needs them (docs/porch.md, "Who
/// may reach you, and when"): who is in them, by address, number, name and
/// card, with each card's categories. Read from every address book, on a
/// server or on this device only, read-only ones too.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Book {
    cards: Vec<BookCard>,
    /// Address, lower case → its cards.
    by_address: std::collections::HashMap<String, Vec<usize>>,
    /// A number's key (`phones::key`) → its cards.
    by_number: std::collections::HashMap<String, Vec<usize>>,
    /// A name as compared (`name_key`) → its cards.
    by_name: std::collections::HashMap<String, Vec<usize>>,
    /// Every category in use, as compared → as first written.
    names: std::collections::BTreeMap<String, String>,
    /// The country numbers written without one were read as.
    region: Option<&'static crate::phones::Region>,
    /// What it holds, hashed (`Book::seal`).
    seal: u64,
}

fn push_once(slot: &mut Vec<usize>, index: usize) {
    if !slot.contains(&index) {
        slot.push(index);
    }
}

impl Book {
    /// From contacts; `region` reads their numbers written without a country.
    pub fn of(contacts: &[crate::contacts::Contact], region: Option<&'static crate::phones::Region>) -> Book {
        Book::trusting(contacts, region, &std::collections::BTreeSet::new())
    }

    /// From contacts, the groups of the cards of the books in `held` (by
    /// place, "account/id") held back: a book someone else can write, its
    /// groups not said to count (`addressbooks::groups_count`). Such a card
    /// is still in your address books, by its UID, addresses, numbers and
    /// name; no list reads its groups.
    pub fn trusting(contacts: &[crate::contacts::Contact], region: Option<&'static crate::phones::Region>, held: &std::collections::BTreeSet<String>) -> Book {
        let mut book = Book { region, ..Book::default() };
        for contact in contacts {
            let index = book.cards.len();
            let mut keys: Vec<String> = Vec::new();
            // Every group in use is named (shown); only the deciding ones are the card's for the lists.
            for name in contact.categories.iter().map(|c| c.trim()).filter(|c| !c.is_empty()) { // groups: shown
                book.names.entry(category_key(name)).or_insert_with(|| name.to_string());
            }
            for name in deciding_groups(contact, held).iter().map(|c| c.trim()).filter(|c| !c.is_empty()) {
                let key = category_key(name);
                if !keys.contains(&key) {
                    keys.push(key);
                }
            }
            let addresses: Vec<String> = contact
                .emails
                .iter()
                .map(|e| e.value.trim().strip_prefix("mailto:").unwrap_or(e.value.trim()).trim().to_ascii_lowercase())
                .filter(|a| !a.is_empty())
                .collect();
            for address in &addresses {
                push_once(book.by_address.entry(address.clone()).or_default(), index);
            }
            book.cards.push(BookCard { uid: contact.uid.trim().to_string(), key: contact.key.clone(), name: contact.name.trim().to_string(), categories: keys, addresses, held: held.contains(&contact.place) });
            for phone in &contact.phones {
                let key = crate::phones::key(&phone.value, region);
                if !key.is_empty() {
                    push_once(book.by_number.entry(key).or_default(), index);
                }
            }
            let name = name_key(&contact.name);
            if !name.is_empty() {
                push_once(book.by_name.entry(name).or_default(), index);
            }
        }
        book.seal = {
            use std::hash::{Hash, Hasher};
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            let mut numbers: Vec<_> = book.by_number.iter().collect();
            numbers.sort();
            (format!("{:?}", book.cards), numbers, region.map(|r| r.code)).hash(&mut hash);
            hash.finish()
        };
        book
    }

    /// What the books hold, hashed: each card's names, addresses, numbers and
    /// categories, and the country numbers were read in. Two books with the
    /// same seal judge every sender alike: what a verdict kept on them rests
    /// on (`Gate`), never the address the book sits at in memory, which
    /// another book can take once it is freed.
    pub fn seal(&self) -> u64 {
        self.seal
    }

    /// The cards holding this address.
    pub fn cards_of_address(&self, address: &str) -> &[usize] {
        self.by_address.get(&address.trim().to_ascii_lowercase()).map_or(&[], Vec::as_slice)
    }

    /// The cards holding this number, by its key.
    pub fn cards_of_number(&self, key: &str) -> &[usize] {
        self.by_number.get(key).map_or(&[], Vec::as_slice)
    }

    /// The cards with this very name (`name_key`).
    pub fn cards_named(&self, name: &str) -> &[usize] {
        self.by_name.get(&name_key(name)).map_or(&[], Vec::as_slice)
    }

    /// A card, by its place.
    pub fn card(&self, index: usize) -> Option<&BookCard> {
        self.cards.get(index)
    }

    /// A card's place, by its UID or its file.
    pub fn find(&self, id: &str) -> Option<usize> {
        let id = id.trim();
        (!id.is_empty()).then(|| self.cards.iter().position(|c| c.uid == id || c.key == id)).flatten()
    }

    /// The categories of these cards, as compared, each once.
    pub fn categories_of(&self, cards: &[usize]) -> Vec<String> {
        let mut keys: Vec<String> = Vec::new();
        for key in cards.iter().filter_map(|i| self.cards.get(*i)).flat_map(|c| c.categories.iter()) { // groups: the index's, already deciding_groups'
            if !keys.contains(key) {
                keys.push(key.clone());
            }
        }
        keys
    }

    /// The categories of the cards holding this address, as compared.
    pub fn of_address(&self, address: &str) -> Vec<String> {
        self.categories_of(self.cards_of_address(address))
    }

    /// Every category in use, as first written, in order.
    pub fn names(&self) -> Vec<String> {
        self.names.values().cloned().collect()
    }

    /// Every number on a card, by its key.
    pub fn numbers(&self) -> impl Iterator<Item = &str> {
        self.by_number.keys().map(String::as_str)
    }

    /// The numbers of one card, by their keys.
    pub fn numbers_of_card(&self, index: usize) -> Vec<String> {
        // Sorted: never a map's order (review of part 6, F2).
        let mut keys: Vec<String> = self.by_number.iter().filter(|(_, cards)| cards.contains(&index)).map(|(key, _)| key.clone()).collect();
        keys.sort();
        keys
    }

    /// How many cards.
    pub fn len(&self) -> usize {
        self.cards.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    /// The country numbers written without one were read as.
    pub fn region(&self) -> Option<&'static crate::phones::Region> {
        self.region
    }

    /// From every address book, kept while their files do not change: read
    /// again only when one is added, changed or taken away, the country
    /// numbers are read in changes, or the books whose groups are held back
    /// change (`held`, `addressbooks::groups_held_back`); never per message or per call.
    pub fn load(region: Option<&'static crate::phones::Region>, held: &std::collections::BTreeSet<String>) -> std::sync::Arc<Book> {
        static KEPT: std::sync::Mutex<Option<(u64, std::sync::Arc<Book>)>> = std::sync::Mutex::new(None);
        // One pass (`files::Pass`), each card's size and time from its book's listing: each view
        // of texts and calls asked them one by one (perf, 16 December 2026: some 5 000 stats).
        let pass = crate::files::Pass::new();
        let books = crate::vdir::collections_in(crate::vdir::Kind::Contacts, &pass);
        // Each book's place, and each card's name, size and time; the country.
        let mut seal: u64 = 0xcbf2_9ce4_8422_2325;
        let mut mix = |bytes: &[u8]| {
            for b in bytes {
                seal = (seal ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
            }
        };
        mix(region.map_or("", |r| r.code).as_bytes());
        for place in held {
            mix(b"held:");
            mix(place.as_bytes());
        }
        for book in &books {
            mix(book.dir.to_string_lossy().as_bytes());
            for (item, meta) in book.items_with_metadata_in(&pass) {
                mix(item.to_string_lossy().as_bytes());
                mix(&meta.len().to_le_bytes());
                let time = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
                mix(&time.to_le_bytes());
            }
        }
        let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((known, index)) = kept.as_ref()
            && *known == seal
        {
            return std::sync::Arc::clone(index);
        }
        let index = std::sync::Arc::new(Book::trusting(&crate::contacts::all(), region, held));
        *kept = Some((seal, std::sync::Arc::clone(&index)));
        index
    }
}

/// The four lists of who may reach you: safe, neutral, restricted and
/// blocked, with your address books, their cards and categories, and the
/// senders you let in (docs/porch.md, "Who may reach you, and when"). The most
/// precise entry decides: the person's own address or number; then their
/// card (`contact:<UID>`); then its categories; then patterns (a domain, a
/// prefix), the more precise first; then, neutral: let in through the
/// screener, or in your address books; else a stranger. A card of one of
/// your people (`circle`) is safe, its row Your people, over all of these
/// but what restricts or blocks (`circled`; docs/attention.md, §1.2). At one level, blocked
/// before restricted before neutral before safe. An address marked safe stays
/// safe in a domain you blocked; a friend you put on neutral stays neutral in
/// a category you marked safe. Lists judge the sender's address only, after
/// forged mail was set aside: a message whose sender is not verified never
/// changes them (porch.rs, trust.rs), and nobody is judged by the server or
/// the domain another sender shares.
#[derive(Debug, Clone, Default)]
pub struct Senders {
    pub safe: SenderList,
    pub neutral: SenderList,
    pub restricted: SenderList,
    pub blocked: SenderList,
    /// The senders you let in through the screener: neutral, never strangers.
    pub known: SenderList,
    /// Your address books: who is in them, their cards' categories.
    pub contacts: std::sync::Arc<Book>,
    /// The circle Your people, by card (`persons::Circle`): a card of one
    /// of your people answers it, after its own entry and before its groups.
    /// Empty: nobody tied, as before.
    pub circle: std::sync::Arc<crate::persons::Circle>,
}

/// Each list's file, in the order ties are decided: blocked, restricted, neutral, safe.
fn list_paths(config: &crate::config::Config) -> [(Standing, PathBuf); 4] {
    [
        (Standing::Blocked, config.blocked_senders_path()),
        (Standing::Restricted, config.restricted_senders_path()),
        (Standing::Neutral, config.neutral_senders_path()),
        (Standing::Safe, config.safe_senders_path()),
    ]
}

impl Senders {
    /// The lists, the senders you let in, and every address book (kept while their files do not change).
    pub fn load(config: &crate::config::Config) -> Senders {
        Senders {
            safe: SenderList::load(&config.safe_senders_path()),
            neutral: SenderList::load(&config.neutral_senders_path()),
            restricted: SenderList::load(&config.restricted_senders_path()),
            blocked: SenderList::load(&config.blocked_senders_path()),
            known: SenderList::load(&config.known_senders_path()),
            contacts: Book::load(crate::reach::region(config), &crate::addressbooks::groups_held_back(config)),
            circle: std::sync::Arc::new(crate::persons::Circle::now()),
        }
    }

    /// The lists, in the order ties are decided.
    fn lists(&self) -> [(Standing, &SenderList); 4] {
        [(Standing::Blocked, &self.blocked), (Standing::Restricted, &self.restricted), (Standing::Neutral, &self.neutral), (Standing::Safe, &self.safe)]
    }

    /// The country numbers written without one are read as.
    pub fn region(&self) -> Option<&'static crate::phones::Region> {
        self.contacts.region()
    }

    /// The list that names this category, if any (as compared, `category_key`).
    pub fn category_standing(&self, name: &str) -> Option<Standing> {
        let key = [category_key(name)];
        self.lists().into_iter().find(|(_, list)| list.names_category(&key).is_some()).map(|(standing, _)| standing)
    }

    /// The list that names this card itself (`contact:<UID>`), if any.
    pub fn card_standing(&self, uid: &str) -> Option<Standing> {
        self.lists().into_iter().find(|(_, list)| list.names_card(uid.trim())).map(|(standing, _)| standing)
    }

    /// A card's own list: its `contact:<UID>` line; else the one list that
    /// holds every address of it, which is how "Their mail" chose for a
    /// person before cards were on the lists themselves.
    fn card_choice(&self, card: &BookCard) -> Option<Standing> {
        self.card_standing(&card.uid).or_else(|| {
            let first = card.addresses.first()?;
            let (standing, list) = self.lists().into_iter().find(|(_, list)| list.holds(first))?;
            card.addresses.iter().all(|a| list.holds(a)).then_some(standing)
        })
    }

    /// A person's own list, by their card's UID or file (`card_choice`): what their card's chooser shows.
    pub fn person_standing(&self, id: &str) -> Option<Standing> {
        self.card_choice(self.contacts.card(self.contacts.find(id)?)?)
    }

    /// The name of the first of these cards.
    fn card_name(&self, cards: &[usize]) -> String {
        cards.first().and_then(|i| self.contacts.card(*i)).map(|c| c.name.clone()).unwrap_or_default()
    }

    /// One of these cards on a list, the one whose list comes first in the order ties are decided.
    fn by_card(&self, cards: &[usize]) -> Option<Judged> {
        let chosen: Vec<(Standing, &BookCard)> = cards.iter().filter_map(|i| self.contacts.card(*i)).filter_map(|c| self.card_choice(c).map(|s| (s, c))).collect();
        let order = [Standing::Blocked, Standing::Restricted, Standing::Neutral, Standing::Safe];
        let (standing, card) = order.into_iter().find_map(|standing| chosen.iter().find(|(s, _)| *s == standing).copied())?;
        Some(Judged { who: crate::reach::Who::of(standing), by: By::Card, name: card.name.clone(), card: card.name.clone(), circle: false })
    }

    /// The list a card stands on through these groups, as the lists' own step
    /// for groups decides it (`by_category`: the first list, in the order
    /// ties are decided, naming one of them), for any one of its addresses
    /// or numbers that nothing more precise decides first. The lists judge
    /// each address and each number apart (`judge`, `judge_number`): its own
    /// entry on a list, then the card's own choice (`contact:<UID>`, or one
    /// list holding every address of it, `card_choice`), then the groups; so
    /// a card with one address on a list by itself still has its other
    /// addresses and its numbers let through by its group (review L1). None
    /// when its groups decide none of them. With the group that decided.
    /// What each act that moves a card or gives it a group counts with, so
    /// that what it says is what the lists will do (review V1).
    pub fn standing_by_groups(&self, contact: &crate::contacts::Contact, groups: &[String]) -> Option<(Standing, String)> {
        let region = self.region();
        let keys: Vec<String> = groups.iter().map(|g| category_key(g)).filter(|k| !k.is_empty()).collect();
        if keys.is_empty() {
            return None;
        }
        let addresses: Vec<String> = contact.emails.iter().map(|e| e.value.trim().strip_prefix("mailto:").unwrap_or(e.value.trim()).trim().to_ascii_lowercase()).filter(|a| !a.is_empty()).collect();
        let numbers: Vec<String> = contact.phones.iter().filter_map(|p| number_key(&p.value, region)).filter(|k| !k.contains('*')).collect();
        // One of your people's card: the circle decides before its groups, but a group that blocks (review L2).
        let circled = self.circle.holds(&contact.uid);
        // The card's own choice decides every address and number its own entries leave.
        let every_address_on_one = !addresses.is_empty() && self.lists().iter().any(|(_, l)| addresses.iter().all(|a| l.holds(a)));
        if self.card_standing(&contact.uid).is_some() || every_address_on_one {
            return None;
        }
        // Each address and each number apart: one its own entry leaves is the groups' to decide.
        let left_to_groups = addresses.iter().any(|a| !self.lists().iter().any(|(_, l)| l.holds(a))) || numbers.iter().any(|k| !self.lists().iter().any(|(_, l)| l.holds_number(k, region)));
        if !left_to_groups && !(addresses.is_empty() && numbers.is_empty()) {
            return None;
        }
        self.lists().into_iter().find_map(|(standing, list)| list.names_category(&keys).map(|name| (standing, name.to_string()))).filter(|(standing, _)| !circled || *standing == Standing::Blocked)
    }

    /// A category of these cards on a list.
    fn by_category(&self, cards: &[usize]) -> Option<Judged> {
        let keys = self.contacts.categories_of(cards);
        if keys.is_empty() {
            return None;
        }
        let (standing, name) = self.lists().into_iter().find_map(|(standing, list)| list.names_category(&keys).map(|name| (standing, name.to_string())))?;
        Some(Judged { who: crate::reach::Who::of(standing), by: By::Category, name, card: self.card_name(cards), circle: false })
    }

    /// In your address books on no list: neutral, by their card's name.
    fn by_book(&self, cards: &[usize]) -> Option<Judged> {
        (!cards.is_empty()).then(|| {
            let name = self.card_name(cards);
            Judged { who: crate::reach::Who::Neutral, by: By::Book, name: name.clone(), card: name, circle: false }
        })
    }

    /// Whether something blocks at a step the circle would pass over: a
    /// blocked group of one of these cards, a blocked pattern that fits the
    /// address, a blocked prefix that fits the number (`key`). The circle
    /// never lifts what blocks at any step (docs/attention.md, §1.2; review
    /// L6: a card in a restricted group at a blocked domain stays as the
    /// lists judge it).
    fn blocks(&self, cards: &[usize], address: Option<&str>, key: Option<&str>) -> bool {
        let groups = self.contacts.categories_of(cards);
        (!groups.is_empty() && self.blocked.names_category(&groups).is_some())
            || address.is_some_and(|a| self.blocked.patterns.iter().any(|p| p.contains('*') && fits(p, a)))
            || key.is_some_and(|k| self.blocked.prefixes(self.region()).iter().any(|p| fits(p, k)))
    }

    /// One of these cards is one of your people's (`persons::Circle`)
    /// (docs/attention.md, §1.2; review M1): the blocked, at any step
    /// (`blocks` for the steps after the one that decided), stay as the lists
    /// judge them; an address's, a number's or a card's own entry that
    /// restricts (Restricted, Blocked) wins over the circle, the card's even
    /// where a more precise entry decided; Safe and Your contacts set so by
    /// hand give way to it, as do the card's groups, the patterns, the
    /// senders let in and the address books. A card of a book someone else
    /// can write puts nobody in it by its link alone (`BookCard::held`,
    /// review L8).
    fn circled(&self, judged: Judged, cards: &[usize], blocks: bool) -> Judged {
        use crate::reach::Who;
        if judged.who == Who::Blocked || blocks || (judged.who == Who::Restricted && matches!(judged.by, By::Address | By::Number | By::Card)) {
            return judged;
        }
        let restricts = |card: &BookCard| matches!(self.card_choice(card), Some(Standing::Restricted | Standing::Blocked));
        match cards.iter().filter_map(|i| self.contacts.card(*i)).filter(|c| !c.held && !restricts(c)).find_map(|c| self.circle.person(&c.uid)) {
            Some(person) => Judged { who: Who::Safe, by: By::Circle, name: person.to_string(), card: self.card_name(cards), circle: true },
            None => judged,
        }
    }

    /// Who an address is, and why: its own entry that restricts; else its
    /// card's that restricts; else your people's circle (`circled`); else
    /// its own entry, its card's, the card's categories, the most precise
    /// pattern; else neutral when you let it in or a card holds it; else a
    /// stranger. At one level, blocked before restricted before neutral
    /// before safe; blocked at any step stays blocked.
    pub fn judge(&self, address: &str) -> Judged {
        let address = address.trim().to_ascii_lowercase();
        if address.is_empty() {
            return Judged::stranger();
        }
        let cards = self.contacts.cards_of_address(&address);
        self.circled(self.judge_listed(&address, cards), cards, self.blocks(cards, Some(&address), None))
    }

    /// `judge` without the circle: the lists and the address books alone.
    fn judge_listed(&self, address: &str, cards: &[usize]) -> Judged {
        let address = address.to_string();
        if let Some((standing, _)) = self.lists().into_iter().find(|(_, list)| list.holds(&address)) {
            return Judged { who: crate::reach::Who::of(standing), by: By::Address, name: address, card: self.card_name(cards), circle: false };
        }
        if let Some(judged) = self.by_card(cards).or_else(|| self.by_category(cards)) {
            return judged;
        }
        let pattern = self
            .lists()
            .into_iter()
            .flat_map(|(standing, list)| list.patterns.iter().filter(|p| p.contains('*') && fits(p, &address)).map(move |p| (precision(p), standing, p)))
            // The most precise; at equal precision, the first in the order ties are decided.
            .fold(None, |best: Option<(usize, Standing, &String)>, (p, standing, pattern)| match best {
                Some((b, _, _)) if b >= p => best,
                _ => Some((p, standing, pattern)),
            });
        if let Some((_, standing, pattern)) = pattern {
            return Judged { who: crate::reach::Who::of(standing), by: By::Domain, name: pattern.clone(), card: self.card_name(cards), circle: false };
        }
        if self.known.names(&address).is_some() {
            return Judged { who: crate::reach::Who::Neutral, by: By::LetIn, name: String::new(), card: self.card_name(cards), circle: false };
        }
        self.by_book(cards).unwrap_or_else(Judged::stranger)
    }

    /// Who an address is.
    pub fn who(&self, address: &str) -> crate::reach::Who {
        self.judge(address).who
    }

    /// Who a message's sender is; one without an address is a stranger.
    pub fn who_of(&self, card: &Card) -> crate::reach::Who {
        card.from_address.as_deref().map_or(crate::reach::Who::Stranger, |a| self.who(a))
    }

    /// Who a phone number is, and why: as an address is (`judge`), the
    /// longest prefix on a list in place of a pattern; else neutral when a
    /// card holds it; else a stranger.
    /// A number Sioul cannot read, or none (a hidden number), is a stranger
    /// here: calls give hidden numbers their own row (`attention::Person::Hidden`).
    pub fn judge_number(&self, number: &str) -> Judged {
        let region = self.region();
        let Some(key) = number_key(number, region).filter(|k| !k.contains('*')) else {
            return Judged::stranger();
        };
        let cards = self.contacts.cards_of_number(&key);
        let blocks = self.blocks(cards, None, Some(&key));
        self.circled(self.judge_number_listed(key, cards), cards, blocks)
    }

    /// `judge_number` without the circle.
    fn judge_number_listed(&self, key: String, cards: &[usize]) -> Judged {
        let region = self.region();
        if let Some((standing, _)) = self.lists().into_iter().find(|(_, list)| list.holds_number(&key, region)) {
            return Judged { who: crate::reach::Who::of(standing), by: By::Number, name: key, card: self.card_name(cards), circle: false };
        }
        if let Some(judged) = self.by_card(cards).or_else(|| self.by_category(cards)) {
            return judged;
        }
        let prefix = self
            .lists()
            .into_iter()
            .flat_map(|(standing, list)| list.prefixes(region).into_iter().filter(|p| fits(p, &key)).map(move |p| (precision(&p), standing, p)))
            .fold(None, |best: Option<(usize, Standing, String)>, (p, standing, prefix)| match best {
                Some((b, _, _)) if b >= p => best,
                _ => Some((p, standing, prefix)),
            });
        if let Some((_, standing, prefix)) = prefix {
            return Judged { who: crate::reach::Who::of(standing), by: By::Prefix, name: prefix, card: self.card_name(cards), circle: false };
        }
        self.by_book(cards).unwrap_or_else(Judged::stranger)
    }

    /// Who a name is, for messages whose sender is known by name only (a chat
    /// app's notification): a card with this very name (`name_key`), its own
    /// entry, else its categories, else neutral; between two cards of one
    /// name, the one whose list comes first in the order ties are decided.
    /// None when no card has that name: the caller decides. Never the circle
    /// Your people: a name anyone can take (an SMS's sender id, a chat's
    /// title) proves no one; a number or an address does (review L1).
    pub fn judge_name(&self, name: &str) -> Option<Judged> {
        let cards = self.contacts.cards_named(name);
        if cards.is_empty() {
            return None;
        }
        self.by_card(cards).or_else(|| self.by_category(cards)).or_else(|| self.by_book(cards))
    }

    /// Who a card is, by its UID or its file: its own entry, else its
    /// categories, else neutral. None for a card no address book holds.
    pub fn judge_card(&self, id: &str) -> Option<Judged> {
        self.judge_card_at(self.contacts.find(id)?)
    }

    /// Who the card at this place of the address books is (`Book::card`), as
    /// `judge_card` judges it: for a caller that found its place once for many cards.
    pub fn judge_card_at(&self, index: usize) -> Option<Judged> {
        self.contacts.card(index)?;
        let index = [index];
        self.by_card(&index).or_else(|| self.by_category(&index)).or_else(|| self.by_book(&index)).map(|judged| self.circled(judged, &index, self.blocks(&index, None, None)))
    }

    /// A person's own rows a sender may have (`attention::person_row`), the
    /// card's first: each card holding one of these numbers or addresses
    /// (`contact:<UID>`), then each number (`tel:<key>`), then each address.
    /// Ids only, never a name (decision 16 of 18 October 2026).
    pub fn person_rows(&self, numbers: &[String], addresses: &[String]) -> Vec<String> {
        let region = self.region();
        let keys: Vec<String> = numbers.iter().filter_map(|n| number_key(n, region)).filter(|k| !k.contains('*')).collect();
        let addresses: Vec<String> = addresses.iter().map(|a| a.trim().strip_prefix("mailto:").unwrap_or(a.trim()).trim().to_ascii_lowercase()).filter(|a| !a.is_empty() && !a.contains(char::is_whitespace)).collect();
        let mut cards: Vec<usize> = Vec::new();
        for index in keys.iter().flat_map(|k| self.contacts.cards_of_number(k)).chain(addresses.iter().flat_map(|a| self.contacts.cards_of_address(a))) {
            if !cards.contains(index) {
                cards.push(*index);
            }
        }
        let mut out: Vec<String> = cards.iter().filter_map(|i| self.contacts.card(*i)).filter(|c| !c.uid.is_empty()).map(|c| crate::attention::person_row(&format!("contact:{}", c.uid))).collect();
        out.extend(keys.iter().map(|k| crate::attention::person_row(&format!("tel:{k}"))));
        out.extend(addresses.iter().map(|a| crate::attention::person_row(a)));
        out.retain(|id| crate::attention::is_person(id));
        out.dedup();
        out
    }

    /// A person's own rows for a sender known by name alone, as the phone's
    /// address book names people (`appnotes::Sender::Named`, `book`): the cards of that very name.
    pub fn person_rows_named(&self, name: &str) -> Vec<String> {
        self.contacts.cards_named(name).iter().filter_map(|i| self.contacts.card(*i)).filter(|c| !c.uid.is_empty()).map(|c| crate::attention::person_row(&format!("contact:{}", c.uid))).filter(|id| crate::attention::is_person(id)).collect()
    }

    /// The numbers a person's own row covers, by their keys: a card's every
    /// number (`contact:<UID>`), or the one number (`tel:<key>`); an address none.
    pub fn numbers_of_person(&self, who: &str) -> Vec<String> {
        let who = who.trim();
        if let Some(uid) = who.strip_prefix("contact:") {
            return self.contacts.find(uid).map(|i| self.contacts.numbers_of_card(i)).unwrap_or_default();
        }
        who.strip_prefix("tel:").and_then(|n| number_key(n, self.region())).filter(|k| !k.contains('*')).into_iter().collect()
    }

    /// Every whole number known, on a card or on a list, by its key, with who
    /// it is (`judge_number`: its row with `Judged::row`); prefixes aside
    /// (`prefixes`). Strangers are not among them: a number nobody knows is one.
    pub fn numbers(&self) -> Vec<(String, Judged)> {
        let region = self.region();
        let mut keys: std::collections::BTreeSet<String> = self.contacts.numbers().map(str::to_string).collect();
        for (_, list) in self.lists() {
            keys.extend(list.numbers.iter().filter(|n| !n.contains('*')).filter_map(|n| number_key(n, region)));
        }
        keys.into_iter().map(|key| {
            let judged = self.judge_number(&key);
            (key, judged)
        }).collect()
    }

    /// The prefixes on the lists (`tel:+3319900*`), each with the list it is on:
    /// for a number no card and no entry of its own names.
    pub fn prefixes(&self) -> Vec<(String, crate::reach::Who)> {
        let region = self.region();
        let mut out: Vec<(String, crate::reach::Who)> = Vec::new();
        for (standing, list) in self.lists() {
            for prefix in list.prefixes(region) {
                if !out.iter().any(|(p, _)| *p == prefix) {
                    out.push((prefix, crate::reach::Who::of(standing)));
                }
            }
        }
        out
    }
}

/// Puts an entry in one list and out of the three others: an address or a
/// pattern, a number (`tel:…`, or digits alone), a card (`contact:<UID>`), or
/// a category; your own choice for it, whatever its card, its categories or
/// its domain say.
pub fn set_standing(config: &crate::config::Config, entry: &str, standing: Standing) -> Result<(), String> {
    let region = crate::reach::region(config);
    let entry = Entry::read(entry, region).ok_or_else(|| format!("{}: not an address", entry.trim()))?;
    if let Entry::Category(name) = &entry {
        return set_category(config, name, Some(standing));
    }
    for (_, path) in &list_paths(config) {
        SenderList::remove_entry(path, &entry, region)?;
    }
    let path = list_paths(config).into_iter().find(|(s, _)| *s == standing).map(|(_, p)| p).unwrap_or_default();
    SenderList::add_entry(&path, &entry, region)?;
    // Blocked beats Always through, and one list takes them off the other (docs/attention.md, Q3).
    if standing == Standing::Blocked {
        let people = crate::everywhere::People::default_path();
        if people.present() {
            let (addresses, numbers, card) = match &entry {
                Entry::Address(address) => (vec![address.clone()], Vec::new(), String::new()),
                Entry::Number(key) => (Vec::new(), vec![key.clone()], String::new()),
                Entry::Card(uid) => (Vec::new(), Vec::new(), uid.clone()),
                Entry::Category(_) => (Vec::new(), Vec::new(), String::new()),
            };
            // The block holds whatever the list's file says: one that does not read is left alone.
            if let Err(e) = crate::everywhere::change_people(&people, |list| {
                crate::everywhere::take_off(list, &addresses, &numbers, &card, region);
            }) {
                eprintln!("sioul: {e}");
            }
        }
    }
    Ok(())
}

/// Someone put on Always through comes off the blocked list (docs/attention.md,
/// Q3: one list takes them off the other): their addresses', numbers' and
/// card's own lines there taken out. Whether any was.
pub fn unblock_person(config: &crate::config::Config, addresses: &[String], numbers: &[String], card: &str) -> Result<bool, String> {
    let region = crate::reach::region(config);
    let path = config.blocked_senders_path();
    let before = crate::files::read_to_string(&path).unwrap_or_default();
    // An address as written ("Alice <alice@example.org>", "mailto:…"): its address part.
    let address = |a: &str| {
        let a = a.trim();
        let inner = a.rsplit_once('<').map_or(a, |(_, rest)| rest.trim_end_matches('>'));
        inner.trim().trim_start_matches("mailto:").to_string()
    };
    let mut entries: Vec<Entry> = addresses.iter().filter_map(|a| Entry::read(&address(a), region)).filter(|e| matches!(e, Entry::Address(_))).collect();
    entries.extend(numbers.iter().filter_map(|n| number_key(n, region)).filter(|k| !k.contains('*')).map(Entry::Number));
    if !card.trim().is_empty() {
        entries.push(Entry::Card(card.trim().to_string()));
    }
    for entry in &entries {
        SenderList::remove_entry(&path, entry, region)?;
    }
    Ok(crate::files::read_to_string(&path).unwrap_or_default() != before)
}

/// Takes an entry's own line out of every list: its card, its categories,
/// else its domain, decide ("As their categories say").
pub fn clear_standing(config: &crate::config::Config, entry: &str) -> Result<(), String> {
    let region = crate::reach::region(config);
    let entry = Entry::read(entry, region).ok_or_else(|| format!("{}: not an address", entry.trim()))?;
    if let Entry::Category(name) = &entry {
        return set_category(config, name, None);
    }
    for (_, path) in &list_paths(config) {
        SenderList::remove_entry(path, &entry, region)?;
    }
    Ok(())
}

/// Unblocks an entry: out of the blocked list; still blocked by its card, a
/// category or a broader pattern, it is written neutral, so that it is not.
pub fn unblock(config: &crate::config::Config, entry: &str) -> Result<(), String> {
    let region = crate::reach::region(config);
    let entry = Entry::read(entry, region).ok_or_else(|| format!("{}: not an address", entry.trim()))?;
    SenderList::remove_entry(&config.blocked_senders_path(), &entry, region)?;
    let senders = Senders::load(config);
    let blocked = crate::reach::Who::Blocked;
    let still = match &entry {
        Entry::Address(pattern) => senders.who(&pattern.replace('*', "x")) == blocked,
        Entry::Number(key) => senders.judge_number(&key.replace('*', "0")).who == blocked,
        Entry::Card(uid) => senders.judge_card(uid).is_some_and(|j| j.who == blocked),
        Entry::Category(_) => false,
    };
    if still {
        return set_standing(config, &entry.line(), Standing::Neutral);
    }
    Ok(())
}

/// Puts a category of your contacts on one list and out of the three others;
/// none: on no list, each person as their own entry or their domain says.
pub fn set_category(config: &crate::config::Config, name: &str, standing: Option<Standing>) -> Result<(), String> {
    for (_, path) in &list_paths(config) {
        SenderList::remove_category(path, name)?;
    }
    match standing.and_then(|s| list_paths(config).into_iter().find(|(l, _)| *l == s)) {
        Some((_, path)) => SenderList::add_category(&path, name),
        None => Ok(()),
    }
}

/// A person's state, for all their addresses and numbers (a contact card's
/// chooser): their card on one list (`contact:<UID>`), or on none
/// (`standing` none: their categories decide), and the own entries of their
/// addresses and numbers taken out, so that the card decides for all of
/// them. A card without a UID gets its addresses and numbers written one by
/// one instead.
pub fn set_person(config: &crate::config::Config, uid: &str, addresses: &[String], numbers: &[String], standing: Option<Standing>) -> Result<(), String> {
    let entries = own_entries(config, addresses, numbers);
    let card = uid.trim();
    if card.is_empty() {
        for entry in &entries {
            match standing {
                Some(standing) => set_standing(config, entry, standing)?,
                None => clear_standing(config, entry)?,
            }
        }
        return Ok(());
    }
    for entry in &entries {
        clear_standing(config, entry)?;
    }
    let line = format!("{CONTACT}{card}");
    match standing {
        Some(standing) => set_standing(config, &line, standing),
        None => clear_standing(config, &line),
    }
}

/// The lists' lines of a person's own addresses and numbers, as
/// `set_person` writes and clears them: each address, each number's key.
fn own_entries(config: &crate::config::Config, addresses: &[String], numbers: &[String]) -> Vec<String> {
    let region = crate::reach::region(config);
    addresses.iter().filter_map(|a| Entry::read(a.trim().strip_prefix("mailto:").unwrap_or(a.trim()), region)).filter(|e| matches!(e, Entry::Address(_))).chain(numbers.iter().filter_map(|n| number_key(n, region)).filter(|k| !k.contains('*')).map(Entry::Number)).map(|e| e.line()).collect()
}

/// Every line `set_person` may write or clear for this person: their card's
/// (`contact:<UID>`, when it has one) and their addresses' and numbers' own.
pub fn person_entries(config: &crate::config::Config, uid: &str, addresses: &[String], numbers: &[String]) -> Vec<String> {
    let mut entries = own_entries(config, addresses, numbers);
    if !uid.trim().is_empty() {
        entries.push(format!("{CONTACT}{}", uid.trim()));
    }
    entries
}

/// What the lists say of each of these lines now: the standing of the list
/// that holds it, none when no list does. Taken before a change of standing,
/// it is what `put_standings_back` writes again (the Undo of a block from a
/// card, decided 26 November 2026). A line that is no entry is left out.
pub fn standings_of(config: &crate::config::Config, entries: &[String]) -> Vec<(String, Option<Standing>)> {
    let region = crate::reach::region(config);
    entries
        .iter()
        .filter_map(|line| {
            let entry = Entry::read(line, region)?;
            let held = list_paths(config).into_iter().find(|(_, path)| {
                let text = crate::files::read_to_string(path).unwrap_or_default();
                text.lines().filter(|l| !l.trim().starts_with('#')).any(|l| Entry::read(l, region).is_some_and(|e| e.same(&entry)))
            });
            Some((line.clone(), held.map(|(standing, _)| standing)))
        })
        .collect()
}

/// Each line put back on the list it was on (`standings_of`), or on none.
pub fn put_standings_back(config: &crate::config::Config, before: &[(String, Option<Standing>)]) -> Result<(), String> {
    for (line, standing) in before {
        match standing {
            Some(standing) => set_standing(config, line, *standing)?,
            None => clear_standing(config, line)?,
        }
    }
    Ok(())
}

/// What the triage needs to know beyond the message.
pub struct Context<'a> {
    pub projects: Option<&'a ProjectStore>,
    pub known: &'a SenderList,
    /// Who is safe, neutral or blocked; the blocked are set aside for good.
    pub senders: &'a Senders,
    /// The authserv-ids of the provider that delivered the message.
    pub trusted_ids: &'a [String],
    /// Now, as Unix seconds, to hide codes that have expired; none keeps every code.
    pub now: Option<i64>,
    /// The priority of the account the mail came through.
    pub priority: Priority,
    /// The domains of your own addresses, which a fake "your provider" borrows (`lookalike::own_domains`).
    pub own_domains: &'a [String],
    /// The address is public and shielded (`shield`).
    pub shielded: bool,
    /// What an AI made of shielded mail, under `shield::ai_key`, when you allowed it (read with `shield::reading`).
    pub assessments: Option<&'a std::collections::BTreeMap<String, crate::shield::Assessment>>,
    /// The words looked for (codes, automatic senders, brands…), as your
    /// configuration makes them (`words::Words::of`); none, the built-in ones.
    pub words: Option<&'a crate::words::Words>,
    /// Your own addresses, every account's: what you send yourself is let in.
    pub own_addresses: &'a [String],
    /// Sioul's own spam filter (`Source::spam`); none, no learned verdict.
    pub spam: Option<&'a crate::spam::Filter>,
}

/// Who sent a message, as every rule of its triage reads it: judged once (`Context::sender`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sender {
    /// Its row in who may reach you when.
    who: crate::reach::Who,
    /// Known: a sender you let in, or marked safe, or named for themselves
    /// (their address on a list, their card, its categories, your address
    /// books). A domain alone does not make a sender known: a borrowed name
    /// is still looked for in their mail, and a shielded address still sends
    /// it to its own lane.
    knows: bool,
    /// Named on one of your lists by their domain alone (neutral or
    /// restricted; a safe domain makes them known), and the message proven to
    /// come from that domain (`Trust::Verified`: DMARC passed aligned, or a
    /// DKIM signature of that domain passed, as Sioul's own checks and your
    /// provider's say them): past the screener, since putting the domain
    /// there was your choice (decided 26 November 2026), at the times its
    /// list says. Anyone's server can pass SPF for itself while showing the
    /// domain in From: without that proof, the screener as before.
    listed: bool,
    /// The message is not authenticated: nothing proves it comes from the address it shows.
    unproven: bool,
}

impl Sender {
    /// Nobody you know: what spam verdicts may judge.
    fn stranger(self) -> bool {
        self.who == crate::reach::Who::Stranger && !self.knows
    }
}

impl Context<'_> {
    /// Who sent a message: your lists, your address books and the senders
    /// you let in judge the address it shows (`Senders::judge`), unless the
    /// message is not authenticated (`trust::authenticated`): then nothing
    /// proves it comes from that address, and its sender is a stranger,
    /// whoever the address is: no People lane, a stranger's times, no
    /// protection from spam. A blocked address stays blocked: keeping someone
    /// out asks for no proof.
    fn sender(&self, card: &Card, authenticated: bool, trust: Trust) -> Sender {
        let judged = card.from_address.as_deref().map_or_else(Judged::stranger, |a| self.senders.judge(a));
        if judged.who == crate::reach::Who::Blocked {
            return Sender { who: judged.who, knows: false, listed: false, unproven: false };
        }
        // A domain that disowns its message proves nothing either (« Non confirmé », 16 December 2026).
        if !authenticated || trust == Trust::Forged {
            return Sender { who: crate::reach::Who::Stranger, knows: false, listed: false, unproven: true };
        }
        let knows = self.known.knows(card) || judged.who == crate::reach::Who::Safe || matches!(judged.by, By::Address | By::Card | By::Category | By::Book | By::LetIn);
        let listed = judged.by == By::Domain && judged.who != crate::reach::Who::Stranger && trust == Trust::Verified;
        Sender { who: judged.who, knows, listed, unproven: false }
    }

    /// Sent from one of your own addresses, and verified: a file sent from
    /// one device to another. A forged "from yourself" is a phishing trick,
    /// hence the proof asked.
    fn from_yourself(&self, card: &Card, trust: Trust) -> bool {
        trust == Trust::Verified && self.own_address(card)
    }

    /// Its sender's address is one of your own, proven or not.
    fn own_address(&self, card: &Card) -> bool {
        card.from_address.as_deref().is_some_and(|from| self.own_addresses.iter().any(|own| own.eq_ignore_ascii_case(from.trim())))
    }
}

/// Whose ARC seal vouches for mail that failed on its way (`trust::sealers`).
fn sealers(trusted_ids: &[String], own_domains: &[String]) -> trust::Sealers {
    trust::sealers(trusted_ids, own_domains)
}

impl Context<'_> {
    /// The words looked for: the configuration's, else the built-in ones.
    pub fn words(&self) -> &crate::words::Words {
        match self.words {
            Some(words) => words,
            None => crate::words::Words::builtin_ref(),
        }
    }
}

/// What the Porch reads of a message before it gives it a lane: who sent it,
/// how far that is believed, and what protects it.
struct Checks {
    auth: Option<trust::AuthResults>,
    trust: Trust,
    proof: Proof,
    /// A code still valid.
    code: Option<OneTimeCode>,
    /// For a shielded address: its tone and topic.
    assessment: Option<crate::shield::Assessment>,
    sender: Sender,
    /// No spam verdict touches it (`protected`).
    protected: bool,
}

fn checks(card: &Card, ctx: &Context) -> Checks {
    let auth = trust::read_auth_results(&card.headers, ctx.trusted_ids);
    // Bulk headers never rule a code out: they only narrow where it is read (`codes::detect_message`).
    let detected = codes::detect_message(&ctx.words().codes, card);
    checks_with(card, ctx, auth, detected)
}

/// `checks`, the results and the code already read (`detected`).
fn checks_with(card: &Card, ctx: &Context, auth: Option<trust::AuthResults>, detected: Option<OneTimeCode>) -> Checks {
    // A triage reads your words on spam and your dealings where Sioul keeps
    // them: a test's never are the person's own (review of 1a2c6a2, C4).
    #[cfg(test)]
    crate::config::stand_ins_only();
    // A proof counts for the domain of the address shown, never for another one.
    // A mailing list excuses a DMARC failure (it rewrites what it relays) when a
    // trusted seal or its own signature answers for it (`trust::list_excused`), but
    // no list relays your codes: a code failing DMARC is forged, list headers or not.
    let excused = (card.is_list && detected.is_none()).then(|| trust::list_excused(auth.as_ref(), &card.headers, &sealers(ctx.trusted_ids, ctx.own_domains))).flatten();
    let (trust, proof) = trust::judge_sender(auth.as_ref(), excused.as_ref(), card.sender_domain());
    let code = detected.filter(|c| !expired(c, sent(card), ctx.now));
    // A shielded address's mail is read before anything else is decided.
    let assessment = ctx.shielded.then(|| crate::shield::reading(card, ctx.assessments));
    // Who sent it, judged once: a stranger when nothing authenticates it.
    let authenticated = trust::authenticated(auth.as_ref(), &card.headers, &sealers(ctx.trusted_ids, ctx.own_domains));
    let sender = ctx.sender(card, authenticated, trust);
    // Spam is said of strangers' mail only: Sioul's own filter reads nothing protected.
    let protected = protected(card, ctx, trust, code.as_ref(), sender);
    Checks { auth, trust, proof, code, assessment, sender, protected }
}

/// Whether a project may take a message, as the Porch decides it: the one
/// check behind every place that ties mail to a project (the Porch's lanes, a
/// project's page and its line of time, the mail tied when a project's routes
/// change, the agents' `list_projects`), so that none of them shows what the
/// Porch would not.
#[derive(Debug, Clone, PartialEq)]
pub enum Admission {
    /// Set aside before any lane, with the lane and why: a blocked sender,
    /// forged, a borrowed name, spam (never mail a route takes), hostile. No
    /// project takes it: no route, no conversation, no tie Sioul makes.
    Refused(Lane, Reason),
    /// Nothing authenticates it (`trust::authenticated`): nothing proves it
    /// comes from the address it shows, so a route on its sender's address or
    /// domain does not take it; one on its subject, its text or an attachment,
    /// or a tie of its own, still do; its conversation does not (only its
    /// proven people bring mail in, `ProjectStore::in_conversation`).
    Unproven,
    /// Its domain disowns it, a known identity's or not (a check failed when
    /// it arrived: « Non confirmé », the owner's decisions of 16 December
    /// 2026): it keeps its ordinary lane, never set aside, but no project
    /// takes it (no route, no conversation, no tie Sioul makes), as forged
    /// mail before: a forger writes a client's address.
    Disowned,
    /// Any route may take it.
    Admitted,
}

impl Admission {
    /// The card as a project's routes may read it: none when it is set
    /// aside; without its sender when nothing authenticates it.
    pub fn for_routes(&self, card: &Card) -> Option<Card> {
        match self {
            Admission::Refused(..) | Admission::Disowned => None,
            Admission::Unproven => Some(Card { from_address: None, ..card.clone() }),
            Admission::Admitted => Some(card.clone()),
        }
    }

    /// Set aside by the Porch.
    pub fn refused(&self) -> bool {
        matches!(self, Admission::Refused(..))
    }
}

fn admission_of(card: &Card, ctx: &Context, checks: &Checks) -> Admission {
    let refused = set_aside(card, ctx, checks.trust, checks.sender, checks.protected)
        .or_else(|| checks.assessment.as_ref().filter(|a| a.tone == crate::shield::Tone::Hostile).map(|_| (Lane::Hostile, Reason::Hostile)));
    match refused {
        Some((lane, reason)) => Admission::Refused(lane, reason),
        None if checks.trust == Trust::Forged => Admission::Disowned,
        None if checks.sender.unproven => Admission::Unproven,
        None => Admission::Admitted,
    }
}

/// Whether a project may take a message (`Admission`), as `triage` decides
/// it. Its code is looked for only where a code could change the verdict (it
/// is what reading the whole text costs): a mailing list's message failing
/// DMARC (no list relays your codes), or one your provider calls spam (a code
/// protects it). Elsewhere the verdict is the same without it.
pub fn admission(card: &Card, ctx: &Context) -> Admission {
    let auth = trust::read_auth_results(&card.headers, ctx.trusted_ids);
    let list_failing = card.is_list && auth.as_ref().is_some_and(|r| r.dmarc == Some(trust::Outcome::Fail));
    let spam = trust::read_spam_verdict(&card.headers).is_some_and(|s| s.flagged);
    let detected = if list_failing || spam { codes::detect_message(&ctx.words().codes, card) } else { None };
    admission_of(card, ctx, &checks_with(card, ctx, auth, detected))
}

/// Gives one message its lane and its reasons.
pub fn triage(card: Card, ctx: &Context) -> Triaged {
    #[cfg(test)]
    TRIAGES.with(|n| n.set(n.get() + 1));
    let checks = checks(&card, ctx);
    let admission = admission_of(&card, ctx, &checks);
    // Its features read Sioul's own checks first, your provider's second, as the training reads the corpus's (`spam::features::auth_results`).
    let learned = if checks.protected { None } else { ctx.spam.and_then(|filter| filter.judge(&card, ctx.trusted_ids).map(|verdict| (filter, verdict))) };
    let (lane, reason) = choose_lane(&card, ctx, &checks, &admission, learned);
    let Checks { auth, trust, proof, code, assessment, sender, .. } = checks;
    let mut reasons = vec![Reason::Trust(proof), reason];
    // Why its sender counts as nobody you know: in place of "the first
    // message" in the screener (letting them in would change nothing), else
    // beside its lane's reason. Forged mail says so itself, set aside.
    if sender.unproven && lane != Lane::Forged {
        match reasons.iter_mut().find(|r| **r == Reason::FirstMessage) {
            Some(first) => *first = Reason::NotAuthenticated,
            None => reasons.push(Reason::NotAuthenticated),
        }
    }
    // Your own mail, whatever lane took it (a project's comes first): said, so
    // that it is never told as new mail (`mailnote::never`). Proven here;
    // unproven (unsigned, its signature broken by a provider's Subject tag,
    // DMARC failed under "none"), it is yours only with its copy in one of
    // your Sent folders (`yours_by_sent_copy`): anyone can write your address
    // in a From (review of 10 December, F1). Forged mail borrowing your
    // address is set aside, and says so.
    if trust == Trust::Verified && !reasons.contains(&Reason::FromYourself) && ctx.own_address(&card) {
        reasons.push(Reason::FromYourself);
    }
    // The warning goes with a code shown at once, not with one set aside or folded.
    if let Some(c) = &code
        && trust != Trust::Verified
        && lane == Lane::RightNow
    {
        reasons.push(Reason::UnverifiedCode(c.kind));
    }
    // A message citing a project's conversation it does not belong to: said before its lane's
    // reason, so that « Link to… » brings it in at one press (hostile mail keeps to itself).
    if !matches!(lane, Lane::Project(_) | Lane::Hostile)
        && let Some(project) = ctx.projects.and_then(|store| store.cited(&card))
    {
        reasons.insert(1.min(reasons.len()), Reason::CitesProject { project_id: project.id.clone() });
    }
    Triaged { card, lane, trust, code, reasons, priority: ctx.priority, checks: auth, assessment }
}

/// A code past its validity is no longer a code to show: its message goes to its lane.
fn expired(code: &OneTimeCode, sent: Option<i64>, now: Option<i64>) -> bool {
    let minutes = i64::from(code.lasts_minutes());
    matches!((sent, now), (Some(sent), Some(now)) if now - sent > minutes * 60)
}

/// When a message was sent, for its code's validity: its Date, never later than
/// it reached your provider (its file's time, `maildir::store`), so that a
/// message dated in the future, or not dated, cannot keep a code on top for good.
/// The phone's home screen card hides a code at the same time (sioul-app's `homecard`).
pub fn sent(card: &Card) -> Option<i64> {
    let arrived = card
        .path
        .as_ref()
        .and_then(|path| crate::files::metadata(path).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|since| i64::try_from(since.as_secs()).ok());
    match (card.date, arrived) {
        (Some(date), Some(arrived)) => Some(date.min(arrived)),
        (date, arrived) => date.or(arrived),
    }
}

/// The lanes are decided in this order: set aside; for a shielded address,
/// hostile (both `admission`); what your own spam filter flagged or would
/// move, as you chose (`review`); codes; projects; what you sent yourself; a
/// shielded address's own lane; addresses ranked below; newsletters and
/// automatic senders; the screener; people you know.
fn choose_lane(card: &Card, ctx: &Context, checks: &Checks, admission: &Admission, learned: Option<(&crate::spam::Filter, crate::spam::Verdict)>) -> (Lane, Reason) {
    let (trust, sender) = (checks.trust, checks.sender);
    if let Admission::Refused(lane, reason) = admission {
        return (lane.clone(), reason.clone());
    }
    review(learned)
        // A code from a domain that disowns its message never comes first (« Non confirmé »).
        .or_else(|| (trust != Trust::Forged).then(|| right_now(checks.code.as_ref())).flatten())
        .or_else(|| (*admission != Admission::Disowned).then(|| in_project(card, ctx, *admission == Admission::Unproven)).flatten())
        .or_else(|| ctx.from_yourself(card, trust).then_some((Lane::People, Reason::FromYourself)))
        .or_else(|| public(card, checks.assessment.as_ref(), sender))
        .or_else(|| (ctx.priority == Priority::Below).then_some((Lane::Low, Reason::LowPriority)))
        .or_else(|| filed(card, ctx))
        .or_else(|| screener(sender))
        .unwrap_or((Lane::People, Reason::KnownPerson))
}

/// A shielded address's mail from someone you have not let in: its own lane.
fn public(card: &Card, assessment: Option<&crate::shield::Assessment>, sender: Sender) -> Option<(Lane, Reason)> {
    let assessment = assessment.filter(|_| !sender.knows)?;
    Some((Lane::Public(card.account.clone().unwrap_or_default()), Reason::Public(assessment.topic)))
}

/// What no spam verdict touches, your provider's or Sioul's own filter's (the
/// decision taken; docs/porch.md, "Set aside"): mail from anyone but a
/// stranger (safe, neutral or restricted: in your address books, on a list,
/// let in), a code or a password, mail a project's routes take, your own; and
/// a message you said is not spam, here, on another device or in another
/// mail client (`spam::labels::said_ham`). Blocked and forged mail, and a
/// stranger borrowing a name, are set aside before this is asked.
fn protected(card: &Card, ctx: &Context, trust: Trust, code: Option<&OneTimeCode>, sender: Sender) -> bool {
    code.is_some() || ctx.from_yourself(card, trust) || !sender.stranger() || in_project(card, ctx, sender.unproven).is_some() || crate::spam::labels::said_ham(card)
}

/// Blocked, forged, borrowing a brand's name, or spam: set aside, never deleted.
/// A sender you let in keeps the name they use. Spam here is your provider's
/// word; it never reaches what is `protected`. Sioul's own filter's verdicts
/// go to the review queue instead (`review`).
fn set_aside(card: &Card, ctx: &Context, trust: Trust, sender: Sender, protected: bool) -> Option<(Lane, Reason)> {
    if sender.who == crate::reach::Who::Blocked {
        return Some((Lane::SetAside, Reason::Blocked));
    }
    // Your word that it is wanted ("It is genuine", Not spam, Not junk, `$NotJunk`
    // in another mail app), here or on another device: no forged verdict comes
    // over it (review of dde0aba0, B2; design: your own word > blocked > forged).
    let wanted = crate::spam::labels::said_ham(card);
    if let Some(reason) = usurped(card, trust, sender.knows, wanted, ctx.words(), ctx.own_domains, ctx.own_addresses) {
        return Some((Lane::Forged, reason));
    }
    // Your own mail, proven yours: never taken for spam.
    if ctx.from_yourself(card, trust) {
        return None;
    }
    // Someone you know, a code, a project's, said not spam by you: never spam, whoever says it.
    if protected {
        return None;
    }
    let spam = trust::read_spam_verdict(&card.headers).filter(|s| s.flagged)?;
    provider_sets_aside(card, trust, spam, &crate::spam::vouched::current())
}

/// Not from who it claims to be: the one verdict on usurped mail
/// (docs/porch.md, "Forged mail"), which the Porch's Forged lane
/// (`set_aside`) and the mailbox's rows (`mailbox::World::usurped`: out of
/// All and Unread, no dot, never a verified shield) both ask. Forged when
/// its domain disowns it (`trust`, DMARC), unless you said it is wanted
/// (`wanted`: "It is genuine", Not spam, `$NotJunk`). Else, for a sender
/// you do not know (`knows`, as `Context::sender` judges it: never for mail
/// nothing authenticates), a borrowed name: a brand's, a public service's,
/// your mail host's, one of your domains (`own_domains`;
/// `lookalike::claimed`) or one of your addresses (`own_addresses`;
/// `lookalike::own_address_claimed`), whatever its servers' checks say: a
/// forger signs with its own domain. Your own mail, proven yours, borrows
/// nothing. A borrowed name in a reply to one of your messages is cleared
/// after (`reply_clears`).
pub fn usurped(card: &Card, trust: Trust, knows: bool, wanted: bool, words: &crate::words::Words, own_domains: &[String], own_addresses: &[String]) -> Option<Reason> {
    if wanted {
        return None;
    }
    // A domain that disowns its message usurps only a known identity's (a brand, a public service,
    // your provider, yourself); anyone else's is "not confirmed" (`unconfirmed`), kept with its
    // picture in its ordinary lane, since servers set up wrongly, forwards and lists cause it too
    // (the owner's decisions of 16 December 2026, questions 26 and 28). A borrowed name still counts below.
    if trust == Trust::Forged && lookalike::identity_of(&words.brands, card.sender_domain(), own_addresses).is_some() {
        return Some(Reason::Forged);
    }
    let yours = trust == Trust::Verified && card.from_address.as_deref().is_some_and(|from| own_addresses.iter().any(|own| own.eq_ignore_ascii_case(from.trim())));
    if knows || yours {
        return None;
    }
    lookalike::claimed(&words.brands, card.from_name.as_deref(), &card.subject, card.sender_domain(), own_domains, card.is_list)
        // A list echoes your own messages under your address: never taken for a claim there.
        .or_else(|| (!card.is_list).then(|| lookalike::own_address_claimed(card.from_name.as_deref(), card.from_address.as_deref(), own_addresses)).flatten())
        .map(|fake| Reason::Impersonation { brand: fake.brand, domain: fake.domain })
}

/// The domain whose check failed when the message arrived, gently said
/// (« Non confirmé »): its domain disowns it (`Trust::Forged`, DMARC under
/// a strict rule, late checks aside: `trust::read_auth_results`), it is not
/// usurped (`usurped`: that domain is no known identity's, no name is
/// borrowed) and you did not say it is wanted. None for any other message.
pub fn unconfirmed(card: &Card, trust: Trust, usurped: bool, wanted: bool) -> Option<String> {
    (trust == Trust::Forged && !usurped && !wanted).then(|| card.sender_domain().map(str::to_ascii_lowercase)).flatten()
}

/// Whether a `usurped` verdict falls for a reply to one of your messages
/// (`replies_are_not_borrowed`): a borrowed name only, never a domain that
/// disowns its message. `sent`: the ids kept in your Sent folders, bare
/// (`sent_ids`).
pub fn reply_clears(reason: &Reason, card: &Card, sent: &std::collections::BTreeSet<String>) -> bool {
    matches!(reason, Reason::Impersonation { .. }) && crate::forged::replies_to_yours(card, sent)
}

/// Your provider's spam verdict (`spam`), which sets a stranger's mail aside,
/// but never on its word alone proven mail from someone you deal with
/// (`spam::vouched`, part 2 of 4 November 2026): that takes its own lane.
pub(crate) fn provider_sets_aside(card: &Card, trust: Trust, spam: trust::SpamVerdict, dealings: &crate::spam::vouched::Dealings) -> Option<(Lane, Reason)> {
    (!crate::spam::vouched::vouched(card, trust, dealings)).then_some((Lane::SetAside, Reason::Spam { source: spam.source, score: spam.score }))
}

/// A stranger's message your own filter judged (`learned`: only of mail no
/// protection covers), whose class you chose to flag or to move into the
/// Junk folder: the review queue, where it waits for your word, never
/// notified. A message to move stays there until it is moved, once fetched
/// (sioul-app's `spam::after_fetch`). "Do nothing": its lane, as if unjudged.
fn review(learned: Option<(&crate::spam::Filter, crate::spam::Verdict)>) -> Option<(Lane, Reason)> {
    let (filter, verdict) = learned?;
    (filter.action(verdict) != crate::spam::Action::Nothing).then(|| (Lane::Review, Reason::of_class(filter.class(verdict.p), verdict.p)))
}

/// What you just asked a site for, from its automatic address too: at once.
/// A forged one was set aside before; one not verified says so (`triage`).
fn right_now(code: Option<&OneTimeCode>) -> Option<(Lane, Reason)> {
    Some((Lane::RightNow, Reason::ExpiresSoon(code?.kind)))
}

/// A project's mail, as its routes say. Mail nothing
/// authenticates is read as from nobody: a route that names a sender's
/// address or domain takes it no more; one by its subject, its text or an
/// attachment still does.
fn in_project(card: &Card, ctx: &Context, unproven: bool) -> Option<(Lane, Reason)> {
    let projects = ctx.projects?;
    let routing = if unproven { projects.route(&Card { from_address: None, ..card.clone() }) } else { projects.route(card) }.into_iter().next()?;
    let id = routing.project.id.clone();
    Some((Lane::Project(id.clone()), Reason::Project { project_id: id, matched: routing.matched }))
}

fn filed(card: &Card, ctx: &Context) -> Option<(Lane, Reason)> {
    let address = card.from_address.as_deref().unwrap_or("");
    // Automatic senders, as Virtual Secretary's notification filter listed them first (`words::SenderWords`).
    let address = crate::words::folded(address);
    let automatic = ctx.words().senders.automatic.iter().map(|a| crate::words::folded(a)).any(|a| !a.is_empty() && address.contains(&a));
    let reason = if card.is_list { Reason::Newsletter } else { Reason::Automatic };
    (card.is_list || automatic).then_some((Lane::Filed, reason))
}

/// A stranger's mail, or mail nothing proves the sender of: the screener.
/// A sender a domain on one of your lists names skips it.
fn screener(sender: Sender) -> Option<(Lane, Reason)> {
    (!sender.knows && !sender.listed).then_some((Lane::Screener, Reason::FirstMessage))
}

/// What decides every message's triage beside its file and the clock,
/// hashed: each account's place, address, ids, priority, words (by what
/// they hold, `words_seal`) and spam filter (its table by its size and
/// time), the projects with their routes, your addresses and domains. What
/// decides one message only is its own (`own_inputs`). The clock is in
/// neither: a message whose code is still valid is never kept (`TRIAGED`).
fn triage_seal(sources: &[Source], projects: Option<&ProjectStore>, own_addresses: &[String], own_domains: &[String]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    for src in sources {
        (&src.account, &src.address, &src.folder, &src.trusted_ids, src.shielded, format!("{:?}", src.priority)).hash(&mut hash);
        words_seal(&src.words).hash(&mut hash);
        format!("{:?}", src.spam).hash(&mut hash);
        if let Some(meta) = src.spam.as_ref().and_then(|filter| crate::files::metadata(&filter.table).ok()) {
            (meta.len(), meta.modified().ok()).hash(&mut hash);
        }
    }
    format!("{:?}", projects.map(|s| &s.projects)).hash(&mut hash);
    (own_addresses, own_domains).hash(&mut hash);
    hash.finish()
}

/// What decides one message's triage beside the seal (`triage_seal`), as
/// it stands now, hashed: how your lists and address books judge its
/// sender and whether you let them in (`Context::sender`), the project a tie
/// gives its conversation (`ProjectStore::route`), the AI's reading of it at
/// a shielded address, your word on it as spam, here, on another device or
/// in another mail client (`spam::labels::said_ham`), and, for mail your
/// provider calls spam only, whether you deal with its sender
/// (`spam::vouched`). A sender let in, a tie, a reading, a word, a dealing
/// triages again only the messages it is about (review of 1a2c6a2, C3:
/// until 10 November 2026 each of them emptied every message's triage, and
/// every making gathered the dealings).
fn own_inputs(card: &Card, ctx: &Context) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    let judged = card.from_address.as_deref().map(|address| ctx.senders.judge(address));
    (judged.map(|j| (j.who, j.by)), ctx.known.knows(card)).hash(&mut hash);
    let tie = ctx.projects.filter(|store| !store.ties.is_empty()).and_then(|store| crate::threads::ids_of(card).into_iter().find_map(|id| store.ties.get(&id).cloned()));
    tie.hash(&mut hash);
    if ctx.shielded {
        let reading = crate::shield::ai_key(card).and_then(|key| ctx.assessments?.get(&key));
        format!("{reading:?}").hash(&mut hash);
    }
    crate::spam::labels::said_ham(card).hash(&mut hash);
    if trust::read_spam_verdict(&card.headers).is_some_and(|s| s.flagged) {
        card.from_address.as_deref().is_some_and(|from| crate::spam::vouched::current().of(from).is_some()).hash(&mut hash);
    }
    hash.finish()
}

#[cfg(test)]
thread_local! {
    /// The triages made in this test's thread (`triage`).
    static TRIAGES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// What a message's triage found, but the message itself (`Triaged` less its card).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Verdict {
    lane: Lane,
    trust: Trust,
    reasons: Vec<Reason>,
    priority: Priority,
    checks: Option<trust::AuthResults>,
    assessment: Option<crate::shield::Assessment>,
    /// What decided it of the message's own, as it stood (`own_inputs`).
    own: u64,
    /// The last making that met its file (`cards_making`).
    met: u64,
}

/// Each inbox message's triage as the Porch last made it, by its file (its
/// path, which holds its flags, its size, its time and its inode:
/// `file_key`), under one seal of what decides every message
/// (`triage_seal`), emptied when the seal changes, and beside what decides
/// it alone (`own_inputs`). The Porch is made again at each mail report,
/// each change made here or come from another device, and each triage reads
/// a message's text for its codes and its sender against every lookalike:
/// with some thousands of messages in the inboxes, a second or two each
/// time. A message is read again (its card, never its triage) while it
/// stays as it was; one whose file, flags, own inputs or seal changed is
/// triaged again, and one with a one-time code still valid is never kept,
/// its lane moving with the clock. A triage is kept while one of the last
/// `CARDS_MAKINGS` makings met its file: each look at the mail makes the
/// Porch (what you closed it on left out, every message since kept) and then
/// the money lines (every message kept, the first fortnight of an address
/// you never closed the Porch on), which meet different messages; until 11
/// November 2026 each making kept the triages of the messages it met alone,
/// and each look triaged again what the other making had taken out.
static TRIAGED: std::sync::Mutex<Option<(u64, std::collections::HashMap<FileKey, Verdict>)>> = std::sync::Mutex::new(None);

/// The triages kept (`TRIAGED`) as a copy for the next start (`triages_copy`,
/// `restore_triages`): the build that made them, which reads them back alone
/// (another may triage otherwise), the seal they were made under, and each
/// message's verdict by its file (its times as text, which JSON numbers do not hold).
#[derive(serde::Serialize, serde::Deserialize)]
struct TriagesKept {
    version: u32,
    build: String,
    seal: u64,
    verdicts: Vec<((String, u64, String, u64, String), Verdict)>,
}

/// The shape of `TriagesKept`: another, and a copy is not read.
const TRIAGES_KEPT_VERSION: u32 = 1;

fn key_kept(key: &FileKey) -> Option<(String, u64, String, u64, String)> {
    Some((key.0.to_str()?.to_string(), key.1, key.2.to_string(), key.3, key.4.to_string()))
}

fn key_back((path, size, time, inode, changed): (String, u64, String, u64, String)) -> Option<FileKey> {
    Some((PathBuf::from(path), size, time.parse().ok()?, inode, changed.parse().ok()?))
}

/// The triages kept now (`TRIAGED`), as a copy for the next start
/// (`restore_triages`): the Porch's first making after a start triaged every
/// inbox message again, some seconds on a phone (16 December 2026: 2.8 and
/// 5.4 s). None when none is kept.
pub fn triages_copy() -> Option<Vec<u8>> {
    let copy = {
        let kept = TRIAGED.lock().ok()?;
        let (seal, all) = kept.as_ref()?;
        TriagesKept { version: TRIAGES_KEPT_VERSION, build: crate::build::DESCRIBED.to_string(), seal: *seal, verdicts: all.iter().filter_map(|(key, verdict)| Some((key_kept(key)?, verdict.clone()))).collect() }
    };
    serde_json::to_vec(&copy).ok()
}

/// The triages a copy holds (`triages_copy`), taken as this run's when the
/// copy is this build's and was made under the seal this run keeps (or none
/// is kept yet), beside the triages this run made already (another making,
/// the phone's card, a mail report's, may come first): the next making then
/// triages only the messages whose file, own inputs or seal changed since,
/// as any later making does. Whether it was taken.
pub fn restore_triages(bytes: &[u8]) -> bool {
    let Ok(copy) = serde_json::from_slice::<TriagesKept>(bytes) else { return false };
    if copy.version != TRIAGES_KEPT_VERSION || copy.build != crate::build::DESCRIBED {
        return false;
    }
    let Ok(mut kept) = TRIAGED.lock() else { return false };
    // A making of this run under another seal (what decides every triage changed since): theirs stand.
    if kept.as_ref().is_some_and(|(seal, _)| *seal != copy.seal) {
        return false;
    }
    let (_, all) = kept.get_or_insert_with(|| (copy.seal, std::collections::HashMap::new()));
    for (key, mut verdict) in copy.verdicts {
        let Some(key) = key_back(key) else { continue };
        // Met by no making of this run yet: the next keeps those it meets. A triage this run made stays.
        verdict.met = 0;
        all.entry(key).or_insert(verdict);
    }
    true
}

/// Messages' triages kept at most (`TRIAGED`): past them, the memory starts
/// again. Each making keeps those the last makings met (`gather`): a file
/// renamed, moved or closed on leaves within `CARDS_MAKINGS` makings.
const TRIAGED_KEPT: usize = 200_000;

/// Each inbox message's card as the Porch last read it (`maildir::read_one`),
/// by its file (`file_key`: its path, size, time, inode and the inode's change
/// time), under the id Sioul's own checks are written under (`CardsKept`): a
/// message whose file did not change is not read and parsed again at each
/// making (its quoted-printable and base64 decoded, its HTML turned to text),
/// which made most of a making whose triages were all kept (10 November
/// 2026: 34 ms of 2,000 inbox messages' cards for each making, the triages
/// kept). A card holds the message's headers and the start of its text
/// (`card::EXCERPT_LIMIT`), never its whole body. Only a file whose time and
/// change time are `CARD_SETTLES` old is kept: a write in the same tick of a
/// coarse clock as the look would not show. A card is kept while one of the
/// last `CARDS_MAKINGS` makings read its file (each look at the mail makes
/// the Porch, then the money lines with every message kept, closed on or
/// not: each reads files the other does not), `TRIAGED_KEPT` at most and
/// `CARDS_BYTES` in weight at most.
static CARDS: std::sync::Mutex<Option<CardsKept>> = std::sync::Mutex::new(None);

/// The cards kept (`CARDS`), each with the last making that read its file
/// and what it weighs (`card_weight`), their weight together, the makings
/// counted, and the id of Sioul's own checks they were read under
/// (`trust::own_stamp_id`, which a card's subject depends on).
struct CardsKept {
    stamp_id: Option<String>,
    making: u64,
    cards: std::collections::HashMap<FileKey, (Card, u64, usize)>,
    bytes: usize,
}

impl CardsKept {
    fn new(stamp_id: Option<String>, making: u64) -> CardsKept {
        CardsKept { stamp_id, making, cards: std::collections::HashMap::new(), bytes: 0 }
    }

    /// Within `limit` bytes, at `making`: the cards no later making read go
    /// first; still over, all of them, as `TRIAGED` starts again when full.
    fn fit(&mut self, making: u64, limit: usize) {
        if self.bytes <= limit {
            return;
        }
        self.cards.retain(|_, (_, read, _)| *read >= making);
        self.bytes = self.cards.values().map(|(_, _, weight)| weight).sum();
        if self.bytes > limit {
            self.cards.clear();
            self.bytes = 0;
        }
    }
}

/// What the cards kept may weigh at most (`card_weight`), beside their count
/// (`TRIAGED_KEPT`): 32 MB on a computer, 8 MB on a phone. A real message's
/// card weighs some 5 to 15 kB (docs/building.md, "Each message's triage
/// kept"): some 2,000 to 6,000 messages' cards on a computer.
const CARDS_BYTES: usize = if cfg!(target_os = "android") { 8 << 20 } else { 32 << 20 };

#[cfg(test)]
thread_local! {
    /// Tests only: another weight than `CARDS_BYTES` for the cards kept, in this test's thread; 0: `CARDS_BYTES`.
    static CARDS_BYTES_HERE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn cards_bytes() -> usize {
    #[cfg(test)]
    if let n @ 1.. = CARDS_BYTES_HERE.with(std::cell::Cell::get) {
        return n;
    }
    CARDS_BYTES
}

/// What a card weighs in memory, roughly: its headers, the start of its text
/// and its other words, each with what a string and a list cost beside, and
/// a fixed part for the rest.
fn card_weight(card: &Card) -> usize {
    const STRING: usize = 24;
    let text = |s: &str| s.len() + STRING;
    let optional = |s: &Option<String>| s.as_deref().map_or(0, text);
    let headers: usize = card.headers.fields().map(|(name, value)| text(name) + text(value)).sum();
    let lists: usize = card.to.iter().chain(&card.attachments).map(|s| text(s)).sum::<usize>() + card.shape.parts.iter().map(|(a, b)| text(a) + text(b)).sum::<usize>();
    headers + lists + text(&card.excerpt) + text(&card.subject) + optional(&card.from_name) + optional(&card.from_address) + optional(&card.message_id) + optional(&card.account) + card.path.as_ref().map_or(0, |p| p.as_os_str().len() + STRING) + 256
}

/// What the Porch keeps in memory between its makings (`CARDS`, `TRIAGED`,
/// `VERDICTS`), for the window's memory line: counts, and bytes as
/// `card_weight` and `verdict_weight` estimate them.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct KeptWeight {
    pub cards: usize,
    pub card_bytes: usize,
    pub triages: usize,
    pub triage_bytes: usize,
    /// The gate's verdicts on files (`Gate::admission_of_file`).
    pub verdicts: usize,
}

/// What a kept triage weighs in memory, roughly: its file's key, the
/// verdict, its reasons and checks' words, and what a map's entry costs.
fn verdict_weight(key: &FileKey, verdict: &Verdict) -> usize {
    const STRING: usize = 24;
    let checks = verdict.checks.as_ref().map_or(0, |c| c.authserv_id.len() + c.dkim_domain.as_deref().map_or(0, str::len) + c.dkim_passed.iter().map(|d| d.len() + STRING).sum::<usize>() + std::mem::size_of::<trust::AuthResults>());
    let assessment = verdict.assessment.as_ref().map_or(0, |a| a.summary.len() + a.words.iter().map(|w| w.len() + STRING).sum::<usize>());
    std::mem::size_of::<(FileKey, Verdict)>() + key.0.as_os_str().len() + verdict.reasons.capacity() * std::mem::size_of::<Reason>() + checks + assessment + 16
}

/// What the Porch keeps now (`KeptWeight`).
pub fn kept_weight() -> KeptWeight {
    let mut weight = KeptWeight::default();
    if let Ok(kept) = CARDS.lock()
        && let Some(k) = kept.as_ref()
    {
        weight.cards = k.cards.len();
        weight.card_bytes = k.bytes;
    }
    if let Ok(kept) = TRIAGED.lock()
        && let Some((_, all)) = kept.as_ref()
    {
        weight.triages = all.len();
        weight.triage_bytes = all.iter().map(|(key, verdict)| verdict_weight(key, verdict)).sum();
    }
    if let Ok(kept) = VERDICTS.lock() {
        weight.verdicts = kept.as_ref().map_or(0, |(_, all)| all.len());
    }
    weight
}

/// How many makings a card is kept after the last that read its file (`CARDS`).
const CARDS_MAKINGS: u64 = 4;

/// A making begins (`CARDS`): its number.
fn cards_making() -> u64 {
    let Ok(mut kept) = CARDS.lock() else { return 0 };
    let kept = kept.get_or_insert_with(|| CardsKept::new(None, 0));
    kept.making += 1;
    kept.making
}

/// A making ended (`CARDS`): the cards that none of the last makings read go.
fn cards_made(making: u64) {
    if let Ok(mut kept) = CARDS.lock()
        && let Some(k) = kept.as_mut()
    {
        k.cards.retain(|_, (_, read, _)| making.saturating_sub(*read) < CARDS_MAKINGS);
        k.bytes = k.cards.values().map(|(_, _, weight)| weight).sum();
    }
}

/// How old a message file's time and change time are before its card is kept (`CARDS`).
const CARD_SETTLES: std::time::Duration = std::time::Duration::from_secs(2);

/// The card of the message at `path` (`key`, its `file_key`) as kept
/// (`CARDS`), now said read by `making`; none when it is not kept.
fn card_kept(key: &FileKey, stamp_id: &Option<String>, making: u64) -> Option<Card> {
    CARDS.lock().ok().and_then(|mut kept| {
        let (card, read, _) = kept.as_mut().filter(|k| k.stamp_id == *stamp_id)?.cards.get_mut(key)?;
        *read = (*read).max(making);
        Some(card.clone())
    })
}

/// The card of the message at `path` (`key`, its `file_key`): as kept
/// (`CARDS`), else read now, and kept once its file has settled.
fn kept_card(path: &Path, key: &FileKey, stamp_id: &Option<String>, making: u64, listed: (&crate::files::Metadata, &crate::files::Pass)) -> Option<Card> {
    if let Some(card) = card_kept(key, stamp_id, making) {
        return Some(card);
    }
    let card = maildir::read_one_listed(path, listed.0, listed.1)?;
    keep_card(key, stamp_id, making, &card);
    Some(card)
}

/// A card read now kept (`CARDS`) once both its file's times, the file's and
/// its inode's change (`file_key`), are `CARD_SETTLES` old.
fn keep_card(key: &FileKey, stamp_id: &Option<String>, making: u64, card: &Card) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as i128);
    let changed = (key.2 as i128).max(key.4);
    if now - changed >= CARD_SETTLES.as_nanos() as i128
        && let Ok(mut kept) = CARDS.lock()
    {
        let at = kept.as_ref().map_or(0, |k| k.making);
        if kept.as_ref().is_none_or(|k| k.stamp_id != *stamp_id || k.cards.len() >= TRIAGED_KEPT) {
            *kept = Some(CardsKept::new(stamp_id.clone(), at));
        }
        if let Some(k) = kept.as_mut() {
            let weight = card_weight(card);
            if let Some((_, _, before)) = k.cards.insert(key.clone(), (card.clone(), making, weight)) {
                k.bytes -= before;
            }
            k.bytes += weight;
            k.fit(making, cards_bytes());
        }
    }
}

/// The cards of the files listed that are kept nowhere (neither `CARDS` nor
/// this thread's `maildir::CardsKept`), read and parsed at once on the
/// process's pool (`pool::map`; perf plan of 24 December 2026, change 1: a
/// start read its 491 inbox cards one after the other, 969 ms), then taken
/// on this thread in the listing's order: each kept as `kept_card` keeps what
/// it reads, and counted as parsed here. By the listing's index; a file that
/// does not read or parse is there as none. Read in the making's `pass`, as
/// one after the other reads (`maildir::read_one_listed`): its folder's list
/// and what lies on the way asked once, not three `stat`s a card on a sealed
/// profile (review 44, R44-2); the pass is shared by the pool's threads.
fn cards_read_at_once(listed: &[(PathBuf, crate::files::Metadata, FileKey)], stamp_id: &Option<String>, making: u64, pass: &crate::files::Pass) -> std::collections::HashMap<usize, Option<Card>> {
    let mut found = std::collections::HashMap::new();
    let mut missing = Vec::new();
    for (i, (path, meta, key)) in listed.iter().enumerate() {
        if let Some(card) = card_kept(key, stamp_id, making) {
            found.insert(i, Some(card));
        } else if let Some(card) = maildir::kept_listed(path, meta) {
            keep_card(key, stamp_id, making, &card);
            found.insert(i, Some(card));
        } else {
            missing.push(i);
        }
    }
    // None: not read (gone since the listing); Some(None): read, and it did not parse.
    let read = crate::pool::map(&missing, |&i| {
        let path = &listed[i].0;
        pass.read(path).ok().map(|raw| maildir::card_of_raw(path, &raw))
    });
    for (i, read) in missing.into_iter().zip(read) {
        let (path, meta, key) = &listed[i];
        // Counted as parsed only once its bytes were read, as one after the other counts
        // (`maildir::read_one_listed`): a file gone meanwhile is no parse (review 44, R44-7).
        let card = read.and_then(|card| {
            maildir::keep_listed(path, meta, card.as_ref());
            card
        });
        if let Some(card) = &card {
            keep_card(key, stamp_id, making, card);
        }
        found.insert(i, card);
    }
    found
}

/// The messages of a folder (its `new` and `cur`, else the folder itself)
/// whose origin passes `keep` and whose card passes `take`, oldest first,
/// each with its triage: kept from an earlier making while its file, its
/// own inputs and the seal stay (`TRIAGED`), else made now. As `maildir::read_messages_where`
/// then `triage` would give them, the card's account set first. `making`:
/// this making's number (`cards_making`), said of each card and triage it
/// meets; `at_once`: the cards kept nowhere read at once on the pool
/// (`cards_read_at_once`), else one after the other as they come (the tests' measure).
fn triaged_in(dir: &Path, account: Option<&String>, keep: impl Fn(Option<crate::card::ImapOrigin>) -> bool, take: impl Fn(&Card) -> bool, ctx: &Context, (seal, making, at_once): (u64, u64, bool), times: &std::cell::Cell<GatherTimes>) -> Vec<Triaged> {
    let stamp_id = trust::own_stamp_id();
    // One pass (`files::Pass`), each message's size and time from its folder's listing: a
    // metadata each, at every making of the Porch, before (perf, 16 December 2026).
    let pass = crate::files::Pass::new();
    let maildir = [dir.join("new"), dir.join("cur")];
    let folders: Vec<PathBuf> = if maildir.iter().any(|d| pass.is_dir(d)) { maildir.into_iter().filter(|d| pass.is_dir(d)).collect() } else { vec![dir.to_path_buf()] };
    let mut out = Vec::new();
    // Every message file first, as listed; then the cards kept nowhere, read at once.
    let mut listed = Vec::new();
    for folder in folders {
        for entry in pass.read_dir(&folder).into_iter().flatten().filter_map(Result::ok) {
            let path = entry.path();
            let hidden = path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with('.'));
            let metadata = match entry.file_type() {
                Ok(kind) if kind.is_symlink() => pass.metadata(&path),
                _ => entry.metadata(),
            };
            let Ok(meta) = metadata else { continue };
            if !meta.present_file() || hidden || !keep(maildir::origin_of(&path)) {
                continue;
            }
            let key = file_key(&path, &meta);
            listed.push((path, meta, key));
        }
    }
    let kept_before = listed.iter().filter(|(_, _, key)| CARDS.lock().ok().is_some_and(|kept| kept.as_ref().is_some_and(|k| k.stamp_id == stamp_id && k.cards.contains_key(key)))).count();
    let reading = std::time::Instant::now();
    let mut cards = if at_once { cards_read_at_once(&listed, &stamp_id, making, &pass) } else { std::collections::HashMap::new() };
    let mut counted = times.get();
    counted.messages += listed.len();
    counted.cards_read += listed.len() - kept_before;
    counted.read += reading.elapsed();
    times.set(counted);
    for (i, (path, meta, key)) in listed.into_iter().enumerate() {
        let card = match cards.remove(&i) {
            Some(card) => card,
            None => {
                // One after the other (or a card let go since): its reading timed as it comes.
                let reading = std::time::Instant::now();
                let card = kept_card(&path, &key, &stamp_id, making, (&meta, &pass));
                let mut counted = times.get();
                counted.read += reading.elapsed();
                times.set(counted);
                card
            }
        };
        let Some(mut card) = card else { continue };
        card.account = account.cloned();
        if !take(&card) {
            continue;
        }
        let own = own_inputs(&card, ctx);
        let kept = TRIAGED.lock().ok().and_then(|mut kept| {
            let v = kept.as_mut().filter(|(at, _)| *at == seal)?.1.get_mut(&key).filter(|v| v.own == own)?;
            v.met = v.met.max(making);
            Some(v.clone())
        });
        if let Some(v) = kept {
            out.push(Triaged { card, lane: v.lane, trust: v.trust, code: None, reasons: v.reasons, priority: v.priority, checks: v.checks, assessment: v.assessment });
            continue;
        }
        let triaging = std::time::Instant::now();
        let triaged = triage(card, ctx);
        let mut counted = times.get();
        counted.triaged += 1;
        counted.triage += triaging.elapsed();
        times.set(counted);
        // Kept only when what decided it was what its stamp says: your
        // words on spam are read again every two seconds at most
        // (`spam::labels::kept`), and a log come between the stamp and
        // the triage would keep a verdict made on what the stamp does not
        // say (review of 1a2c6a2, C1).
        if triaged.code.is_none()
            && own_inputs(&triaged.card, ctx) == own
            && let Ok(mut kept) = TRIAGED.lock()
        {
            if kept.as_ref().is_none_or(|(at, all)| *at != seal || all.len() >= TRIAGED_KEPT) {
                *kept = Some((seal, std::collections::HashMap::new()));
            }
            if let Some((_, all)) = kept.as_mut() {
                let t = &triaged;
                all.insert(key, Verdict { lane: t.lane.clone(), trust: t.trust, reasons: t.reasons.clone(), priority: t.priority, checks: t.checks.clone(), assessment: t.assessment.clone(), own, met: making });
            }
        }
        out.push(triaged);
    }
    out.sort_by_key(|t| t.card.date.unwrap_or(0));
    out
}

/// Everything waiting in the Porch, from every source, minus what you closed it on.
/// Messages already done are skipped by their file name, without being read.
/// Mail from senders you blocked is left out: never shown, never counted.
pub fn gather(sources: &[Source], projects: Option<&ProjectStore>, known: &SenderList, senders: &Senders, state: &PorchState, now: i64) -> Vec<Triaged> {
    gather_timed(sources, projects, known, senders, state, now).0
}

/// What one making of the Porch met, read and decided (`gather_timed`):
/// counts and times only, for the window's timing line.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GatherTimes {
    /// The inbox messages met.
    pub messages: usize,
    /// Their cards read and parsed now (not kept from an earlier making, `CARDS`), and in what time.
    pub cards_read: usize,
    pub read: std::time::Duration,
    /// Their triages made now (not kept, `TRIAGED`), and in what time.
    pub triaged: usize,
    pub triage: std::time::Duration,
}

/// `gather`, with what it met, read and decided (`GatherTimes`).
pub fn gather_timed(sources: &[Source], projects: Option<&ProjectStore>, known: &SenderList, senders: &Senders, state: &PorchState, now: i64) -> (Vec<Triaged>, GatherTimes) {
    gather_timed_as(sources, projects, known, senders, state, now, true)
}

/// `gather_timed`, the cards kept nowhere read at once (`at_once`) or one
/// after the other (the tests' measure of the same answer, and its time).
fn gather_timed_as(sources: &[Source], projects: Option<&ProjectStore>, known: &SenderList, senders: &Senders, state: &PorchState, now: i64, at_once: bool) -> (Vec<Triaged>, GatherTimes) {
    #[cfg(test)]
    crate::config::stand_ins_only();
    let times = std::cell::Cell::new(GatherTimes::default());
    let own = own_domains(sources);
    let own_addresses = own_addresses(sources);
    let own_domains = own.as_slice();
    let assessments = crate::shield::AiCache::load_all();
    let seal = triage_seal(sources, projects, &own_addresses, own_domains);
    // What your filter moved, here or on another device, waiting for your word: read once.
    let root = crate::spam::labels::state();
    let moved = crate::spam::labels::read_moved_in(&root);
    let said = if moved.is_empty() { Vec::new() } else { crate::spam::labels::read_all_in(&root) };
    let making = cards_making();
    let mut items: Vec<Triaged> = sources
        .iter()
        .flat_map(|src| {
            let account = src.account.as_deref();
            let ctx = Context { projects, known, senders, trusted_ids: &src.trusted_ids, now: Some(now), priority: src.priority, own_domains, shielded: src.shielded, assessments: Some(&assessments), words: Some(&src.words), own_addresses: &own_addresses, spam: src.spam.as_ref() };
            // An account the Porch was never closed on shows its first window only:
            // all your mail is kept, the Porch is not an archive.
            let fresh = account.is_some_and(|a| !state.done.contains_key(a));
            let since = now - i64::from(crate::config::DEFAULT_SYNC_DAYS) * 86_400;
            let take = |card: &Card| (!fresh || card.date.is_none_or(|d| d >= since)) && senders.who_of(card) != crate::reach::Who::Blocked;
            triaged_in(&src.folder, src.account.as_ref(), |origin| !state.is_done(account, origin), take, &ctx, (seal, making, at_once), &times)
                .into_iter()
                .chain(flagged_since(src, &ctx, state, senders, now))
                .chain(account.filter(|_| !moved.is_empty()).map_or_else(Vec::new, |a| moved_items(src, &ctx, &crate::folders::saved(a), &moved, &said)))
                .chain(account.map_or_else(Vec::new, |a| forged_folder_items(src, &ctx, &crate::folders::saved(a), now)))
                .collect::<Vec<_>>()
        })
        .collect();
    // What none of the last makings met is not kept (review of 1a2c6a2,
    // C5): a message read or flagged elsewhere leaves its old name behind,
    // one moved or closed on leaves for good. The Porch's making and the money
    // lines' meet different messages: neither takes the other's out.
    if let Ok(mut kept) = TRIAGED.lock()
        && let Some((at, all)) = kept.as_mut()
        && *at == seal
    {
        all.retain(|_, v| making.saturating_sub(v.met) < CARDS_MAKINGS);
    }
    cards_made(making);
    yours_by_sent_copy(&mut items, &own_addresses, || sent_ids(sources));
    replies_are_not_borrowed(&mut items, || sent_ids(sources));
    follow_conversations(&mut items);
    items.sort_by_key(|t| t.card.date.unwrap_or(0));
    (items, times.get())
}

/// How long a message your filter flagged waits in the review queue after
/// you closed the Porch on it: the Porch's two weeks.
const REVIEW_DAYS: i64 = crate::config::DEFAULT_SYNC_DAYS as i64;

/// When a stored message was stored here: the start of its file's name.
fn stored_at(path: &Path) -> Option<i64> {
    path.file_name()?.to_str()?.split('.').next()?.parse().ok()
}

/// The files of a Maildir folder, `new/` and `cur/`.
fn files_in(dir: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    let dir = dir.to_path_buf();
    ["new", "cur"].into_iter().flat_map(move |sub| crate::files::read_dir(dir.join(sub)).into_iter().flatten().filter_map(Result::ok).map(|e| e.path()))
}

/// What your filter flagged in `src`'s inbox, closed on since: the review
/// queue waits for your word whatever you close, two weeks at most. Only the
/// files stored here in that time are read.
fn flagged_since(src: &Source, ctx: &Context, state: &PorchState, senders: &Senders, now: i64) -> Vec<Triaged> {
    let account = src.account.as_deref();
    // Nothing flags without a table, nor when nothing is done with any verdict.
    if ctx.spam.is_none_or(|filter| filter.actions.idle() || !filter.table.present()) || account.is_none_or(|a| !state.done.contains_key(a)) {
        return Vec::new();
    }
    let since = now - REVIEW_DAYS * 86_400;
    files_in(&src.folder)
        .filter(|path| state.is_done(account, maildir::origin_of(path)) && stored_at(path).is_some_and(|at| at >= since))
        .filter_map(|path| maildir::read_one(&path))
        .filter(|card| senders.who_of(card) != crate::reach::Who::Blocked)
        .map(|mut card| {
            card.account = src.account.clone();
            triage(card, ctx)
        })
        .filter(|t| t.lane == Lane::Review)
        .collect()
}

/// Mail your own filter moved into a Junk folder of `src`'s account (among
/// `folders`, as its server last listed them), here or on another device
/// (`moved`, every device's log), still there and waiting for your word
/// (`said`: no label about it since, and neither `$Junk` nor `$NotJunk` set
/// on it in another mail client): in the review queue, as moved. Only the
/// files fetched into the Junk folder after the move are read.
fn moved_items(src: &Source, ctx: &Context, folders: &[crate::folders::Folder], moved: &[crate::spam::labels::Moved], said: &[crate::spam::labels::Entry]) -> Vec<Triaged> {
    let Some(account) = src.account.as_deref() else { return Vec::new() };
    let waiting: std::collections::HashMap<&str, &crate::spam::labels::Moved> =
        moved.iter().filter(|m| m.account == account && crate::spam::labels::unreviewed(m, said)).filter_map(|m| Some((m.message_id.as_deref()?, m))).collect();
    let Some(since) = waiting.values().map(|m| m.at).min() else { return Vec::new() };
    // Stored here after the move: a day's margin for the clocks of other devices.
    folders
        .iter()
        .filter(|f| f.role == crate::folders::Role::Junk && !f.local.is_empty())
        .flat_map(|f| files_in(&src.folder.join(&f.local)))
        .filter(|path| maildir::origin_of(path).is_some() && stored_at(path).is_some_and(|at| at >= since - 86_400))
        .filter_map(|path| maildir::read_one(&path))
        .filter_map(|mut card| {
            let id = crate::mailindex::bare_id(card.message_id.as_deref()?);
            let moved = waiting.get(id.as_str())?;
            let keywords = card.path.as_deref().map(maildir::keywords_of).unwrap_or_default();
            if keywords.junk || keywords.not_junk {
                return None;
            }
            card.account = src.account.clone();
            Some(moved_item(card, ctx, moved.class))
        })
        .collect()
}

/// Forged mail moved into the folder for it of `src`'s account (among
/// `folders`, as its server last listed them; `folders::Role::Forged`), by
/// Sioul or on your word, stored here in the last two weeks: still in the
/// Forged lane, where "It is genuine" brings it back, never told nor
/// counted (review of dde0aba0, B1). A message put there by hand has no
/// forged verdict of its own: the folder says it. One whose newest word of
/// yours is "It is genuine", said on a device before another moved it, is
/// in its own lane instead, where its reader offers to bring it back
/// (review of the second build, SF3).
fn forged_folder_items(src: &Source, ctx: &Context, folders: &[crate::folders::Folder], now: i64) -> Vec<Triaged> {
    let since = now - REVIEW_DAYS * 86_400;
    folders
        .iter()
        .filter(|f| f.role == crate::folders::Role::Forged && !f.local.is_empty())
        .flat_map(|f| files_in(&src.folder.join(&f.local)))
        .filter(|path| stored_at(path).is_some_and(|at| at >= since))
        .filter_map(|path| maildir::read_one(&path))
        .map(|mut card| {
            card.account = src.account.clone();
            let mut judged = triage(card, ctx);
            if !crate::spam::labels::said_ham(&judged.card) {
                judged.lane = Lane::Forged;
            }
            judged
        })
        .collect()
}

/// A message your filter moved, as the review queue shows it: who sent it,
/// as for any message, and that your filter moved it.
fn moved_item(card: Card, ctx: &Context, class: crate::spam::Class) -> Triaged {
    let auth = trust::read_auth_results(&card.headers, ctx.trusted_ids);
    let excused = card.is_list.then(|| trust::list_excused(auth.as_ref(), &card.headers, &sealers(ctx.trusted_ids, ctx.own_domains))).flatten();
    let (trust, proof) = trust::judge_sender(auth.as_ref(), excused.as_ref(), card.sender_domain());
    // How likely spam, judged again by the table in place; as its class says without one.
    let p = ctx.spam.and_then(|filter| filter.judge(&card, ctx.trusted_ids)).map_or(
        match class {
            crate::spam::Class::Spam => 1.0,
            crate::spam::Class::Unsure => 0.5,
            crate::spam::Class::Ham => 0.0,
        },
        |verdict| verdict.p,
    );
    Triaged { card, lane: Lane::Review, trust, code: None, reasons: vec![Reason::Trust(proof), Reason::of_class(class, p), Reason::MovedToJunk], priority: ctx.priority, checks: auth, assessment: None }
}

/// A message in the conversation of one of a project's goes to that project, unless
/// it was set aside, is a code or is hostile: those lanes come first. Only from that
/// conversation's own people: a proven sender who wrote or received one of the
/// project's proven messages there (`projects::people_of_card`); anyone else
/// citing it keeps its lane, the screener or the review queue included.
fn follow_conversations(items: &mut [Triaged]) {
    let groups = crate::threads::group(&items.iter().map(|t| &t.card).collect::<Vec<_>>());
    let mut project_of: std::collections::HashMap<usize, (String, std::collections::BTreeSet<String>)> = std::collections::HashMap::new();
    let unproven = |item: &Triaged| item.trust == Trust::Forged || item.reasons.contains(&Reason::NotAuthenticated);
    for (item, group) in items.iter().zip(&groups) {
        if let Lane::Project(id) = &item.lane {
            let (project, people) = project_of.entry(*group).or_insert_with(|| (id.clone(), std::collections::BTreeSet::new()));
            // A message nothing proves is never where the conversation's people come from.
            if project == id && !unproven(item) {
                people.extend(crate::projects::people_of_card(&item.card));
            }
        }
    }
    for (item, group) in items.iter_mut().zip(&groups) {
        let Some((id, people)) = project_of.get(group) else { continue };
        let from = item.card.from_address.as_deref().map(|a| a.trim().to_ascii_lowercase()).unwrap_or_default();
        if unproven(&*item) || !people.contains(&from) {
            continue;
        }
        // Flagged by your filter, yes; moved into a Junk folder, it stays there until you say.
        let flagged = item.lane == Lane::Review && !item.reasons.contains(&Reason::MovedToJunk);
        if flagged || matches!(item.lane, Lane::People | Lane::Screener | Lane::Filed | Lane::Low | Lane::Public(_)) {
            item.lane = Lane::Project(id.clone());
            // In the project now: no longer a message that only cites it.
            item.reasons.retain(|r| !matches!(r, Reason::CitesProject { .. }));
            let reason = Reason::Project { project_id: id.clone(), matched: vec![crate::projects::RouteMatch { field: crate::projects::RouteField::Thread, value: String::new() }] };
            match item.reasons.iter_mut().find(|r| !matches!(r, Reason::Trust(_) | Reason::UnverifiedCode(_) | Reason::NotAuthenticated)) {
                Some(slot) => *slot = reason,
                None => item.reasons.push(reason),
            }
            // A project's conversation is protected: the filter's word on it goes.
            item.reasons.retain(|r| r.learned().is_none());
        }
    }
}

/// Judges files just fetched as the Porch would, each with its account's trusted ids.
pub fn judge(paths: &[PathBuf], sources: &[Source], projects: Option<&ProjectStore>, known: &SenderList, senders: &Senders, now: i64) -> Vec<Triaged> {
    let own = own_domains(sources);
    let own_addresses = own_addresses(sources);
    // The AI's answers, as `gather` reads them: a message it found hostile is hostile here too.
    let assessments = sources.iter().any(|src| src.shielded).then(crate::shield::AiCache::load_all);
    let mut judged = paths
        .iter()
        .filter_map(|path| {
            let src = sources.iter().find(|src| path.starts_with(&src.folder))?;
            let mut card = maildir::read_one(path).filter(|card| senders.who_of(card) != crate::reach::Who::Blocked)?;
            card.account = src.account.clone();
            let ctx = Context { projects, known, senders, trusted_ids: &src.trusted_ids, now: Some(now), priority: src.priority, own_domains: &own, shielded: src.shielded, assessments: assessments.as_ref(), words: Some(&src.words), own_addresses: &own_addresses, spam: src.spam.as_ref() };
            Some(triage(card, &ctx))
        })
        .collect::<Vec<_>>();
    yours_by_sent_copy(&mut judged, &own_addresses, || sent_ids(sources));
    replies_are_not_borrowed(&mut judged, || sent_ids(sources));
    follow_conversations(&mut judged);
    judged
}

/// Your own mail known by its Sent copy (review of 10 December, F1): a
/// message from one of your addresses that its checks do not prove (a
/// provider's Subject tag broke its signature, DMARC "none" let a failure
/// through) is yours when one of your accounts' Sent folders keeps a copy of
/// it, found by its Message-ID across accounts: said `OwnAddress`, never told
/// as new mail. Without that copy it stays a stranger's: anyone can write
/// your address in a From. Forged mail stays set aside. `sent` is asked only
/// when a message needs it.
pub fn yours_by_sent_copy(judged: &mut [Triaged], own: &[String], sent: impl FnOnce() -> std::collections::BTreeSet<String>) {
    let mut sent = Some(sent);
    let mut ids: Option<std::collections::BTreeSet<String>> = None;
    for t in judged.iter_mut() {
        let own_from = t.card.from_address.as_deref().is_some_and(|f| own.iter().any(|o| o.eq_ignore_ascii_case(f.trim())));
        if !own_from || t.trust == Trust::Forged || t.reasons.iter().any(|r| matches!(r, Reason::FromYourself | Reason::OwnAddress)) {
            continue;
        }
        let Some(id) = t.card.message_id.as_deref().map(crate::mailindex::bare_id).filter(|id| !id.is_empty()) else { continue };
        let ids = ids.get_or_insert_with(|| sent.take().map(|f| f()).unwrap_or_default());
        if ids.contains(&id) {
            t.reasons.push(Reason::OwnAddress);
        }
    }
}

/// A reply to one of your messages is no borrowed identity (review of
/// dde0aba0, S3): a brand's help desk answering a ticket you wrote sends from
/// its platform under the brand's name, and a fake can hardly guess your own
/// message's id (`forged::replies_to_yours`). Such a message leaves the Forged
/// lane for the screener, a stranger's as before; a domain that disowns its
/// message (DMARC) stays forged. `sent` is asked only when a message needs it.
pub fn replies_are_not_borrowed(judged: &mut [Triaged], sent: impl FnOnce() -> std::collections::BTreeSet<String>) {
    let mut sent = Some(sent);
    let mut ids: Option<std::collections::BTreeSet<String>> = None;
    for t in judged.iter_mut() {
        let Some(borrowed) = t.reasons.iter().find(|r| matches!(r, Reason::Impersonation { .. })).filter(|_| t.lane == Lane::Forged && t.trust != Trust::Forged) else {
            continue;
        };
        let ids = ids.get_or_insert_with(|| sent.take().map(|f| f()).unwrap_or_default());
        if reply_clears(borrowed, &t.card, ids) {
            t.lane = Lane::Screener;
            t.reasons.retain(|r| !matches!(r, Reason::Impersonation { .. }));
        }
    }
}

/// The Message-IDs kept in every Sent folder of `sources`' accounts, bare
/// (`mailindex::bare_id`), from the folders' indexes (`mailcache`).
pub fn sent_ids(sources: &[Source]) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    for src in sources {
        let Some(account) = src.account.as_deref() else { continue };
        for folder in crate::folders::saved(account).into_iter().filter(|f| f.role == crate::folders::Role::Sent) {
            for (_, line) in crate::mailcache::folder(account, &src.folder, &folder.local) {
                if let Some(id) = line.message_id.as_deref().map(crate::mailindex::bare_id).filter(|id| !id.is_empty()) {
                    out.insert(id);
                }
            }
        }
    }
    out
}

/// The Porch's checks for mail already kept (`admission`), read from its
/// file with what the Porch reads beside it: every account's trusted ids and
/// words, your projects and the mail tied to them, who may reach you, your
/// own addresses, the AI's readings of shielded mail. A project's page, the
/// mail tied when a project's routes change, the agents' consent and their
/// `list_projects` ask it before a project takes a message.
///
/// What it says of a file is remembered for the life of the process
/// (`VERDICTS`), by the file's path, size, time and inode, under the seal of what
/// the gate read (`Gate::seal`): an agent's tools make a gate at each call,
/// and each message is read once, until a list, a project, a tie, the words,
/// an AI reading or the ten minutes now falls in change.
pub struct Gate {
    sources: Vec<Source>,
    store: Option<ProjectStore>,
    known: SenderList,
    senders: Senders,
    own_domains: Vec<String>,
    own_addresses: Vec<String>,
    assessments: Option<std::collections::BTreeMap<String, crate::shield::Assessment>>,
    /// Now, Unix seconds: a code past its validity protects nothing.
    now: i64,
    /// What the verdicts rest on, hashed (`Gate::seal`).
    seal: u64,
}

impl std::fmt::Debug for Gate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Gate").field("sources", &self.sources.len()).field("seal", &self.seal).finish_non_exhaustive()
    }
}

/// A file's verdict, by its path, size and modification time (nanoseconds),
/// and its inode and the time its inode last changed (on Windows its file
/// index and change time: `filelock::identity`).
type FileKey = (PathBuf, u64, u128, u64, i128);

/// The key of the file at `path` (`meta`, its metadata): a message rewritten
/// in place under the same name, size and time (`sioul verify --again`
/// writes it through `tmp/` and a rename, then sets its time back) is
/// another file, its inode another; one rewritten without a rename changed
/// its inode's time.
fn file_key(path: &Path, meta: &crate::files::Metadata) -> FileKey {
    let time = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
    let (inode, changed) = crate::filelock::identity(path, meta);
    (path.to_path_buf(), meta.len(), time, inode, changed)
}

/// The words looked for, hashed by what they hold, once for each set made
/// (`words::Words::of` makes one for each configuration). The set is held
/// here beside its seal, so that no other set takes its place in memory and
/// passes for it (until 10 November 2026 the seals took the set's address,
/// which a set made later could be given once the first was freed).
fn words_seal(words: &std::sync::Arc<crate::words::Words>) -> u64 {
    use std::hash::{Hash, Hasher};
    type Seals = std::sync::Mutex<Vec<(std::sync::Arc<crate::words::Words>, u64)>>;
    static SEALS: Seals = std::sync::Mutex::new(Vec::new());
    let mut seals = SEALS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, seal)) = seals.iter().find(|(held, _)| std::sync::Arc::ptr_eq(held, words)) {
        return *seal;
    }
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    format!("{:?}", **words).hash(&mut hash);
    let seal = hash.finish();
    seals.insert(0, (std::sync::Arc::clone(words), seal));
    seals.truncate(8);
    seal
}

/// The verdicts on files remembered, under one gate's seal; emptied when the seal changes.
static VERDICTS: std::sync::Mutex<Option<(u64, std::collections::HashMap<FileKey, Option<Admission>>)>> = std::sync::Mutex::new(None);

/// Verdicts remembered at most: past them, the memory starts again.
const VERDICTS_KEPT: usize = 200_000;

impl Gate {
    pub fn new(sources: Vec<Source>, store: Option<ProjectStore>, known: SenderList, senders: Senders, now: i64) -> Gate {
        let own_domains = own_domains(&sources);
        let own_addresses = own_addresses(&sources);
        let assessments = sources.iter().any(|src| src.shielded).then(crate::shield::AiCache::load_all);
        let mut gate = Gate { sources, store, known, senders, own_domains, own_addresses, assessments, now, seal: 0 };
        gate.seal = gate.seal();
        gate
    }

    /// What its verdicts rest on, hashed: each account's place, address, ids
    /// and words (by what they hold, `words_seal`), the projects with their
    /// routes and ties, the lists, the address books (by what they hold,
    /// `Book::seal`), the AI's readings, and the ten minutes now falls in (a
    /// code's validity).
    fn seal(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        for src in &self.sources {
            (&src.account, &src.address, &src.folder, &src.trusted_ids, src.shielded, format!("{:?}", src.priority)).hash(&mut hash);
            words_seal(&src.words).hash(&mut hash);
        }
        format!("{:?}", self.store.as_ref().map(|s| (&s.projects, &s.ties))).hash(&mut hash);
        format!("{:?}", (&self.known, &self.senders.safe, &self.senders.neutral, &self.senders.restricted, &self.senders.blocked, &self.senders.known)).hash(&mut hash);
        self.senders.contacts.seal().hash(&mut hash);
        format!("{:?}", self.assessments).hash(&mut hash);
        (self.now / 600).hash(&mut hash);
        hash.finish()
    }

    /// Forgets every verdict remembered: the next gate reads each file again.
    pub fn forget_verdicts() {
        if let Ok(mut kept) = VERDICTS.lock() {
            *kept = None;
        }
    }

    /// As the configuration says: its accounts, its projects with the mail
    /// tied to them (`links.toml`), the senders you let in, the four lists.
    pub fn load(config: &crate::config::Config, now: i64) -> Gate {
        let ties = crate::links::LocalLinks::load(&crate::links::LocalLinks::default_path());
        let store = config.places().and_then(|places| ProjectStore::open(&places).ok()).map(|s| s.with_ties(&ties).with_people(config));
        Gate::new(config.mail_sources(), store, SenderList::load(&config.known_senders_path()), Senders::load(config), now)
    }

    /// Whether a project may take this message, read from one of the
    /// accounts' folders (`card.path`); none when it is in none of them.
    pub fn admission(&self, card: &Card) -> Option<Admission> {
        let path = card.path.as_deref()?;
        let src = self.sources.iter().find(|src| path.starts_with(&src.folder))?;
        // Its account, as the Porch gives it: what you said of it there (`spam::labels::said_ham`).
        let card = &Card { account: src.account.clone(), ..card.clone() };
        let ctx = Context {
            projects: self.store.as_ref(),
            known: &self.known,
            senders: &self.senders,
            trusted_ids: &src.trusted_ids,
            now: Some(self.now),
            priority: src.priority,
            own_domains: &self.own_domains,
            shielded: src.shielded,
            assessments: self.assessments.as_ref(),
            words: Some(&src.words),
            own_addresses: &self.own_addresses,
            spam: None,
        };
        Some(admission(card, &ctx))
    }

    /// Your own addresses, as the accounts give them.
    pub fn own_addresses(&self) -> &[String] {
        &self.own_addresses
    }

    /// Whether this device's copies of the message `id` show more than one
    /// sender (`projects::People::contested`): then no tie by that id
    /// counts on a project's page either.
    pub fn contested(&self, id: &str) -> bool {
        self.store.as_ref().is_some_and(|store| store.people.contested(id))
    }

    /// Whether a project may take the message stored in this file; none
    /// when it cannot be read, or is in none of the accounts' folders.
    /// Remembered by the file's path, size, time and inode (`VERDICTS`).
    pub fn admission_of_file(&self, path: &Path) -> Option<Admission> {
        let meta = crate::files::metadata(path).ok()?;
        let key = file_key(path, &meta);
        if let Ok(kept) = VERDICTS.lock()
            && let Some((seal, verdicts)) = kept.as_ref()
            && *seal == self.seal
            && let Some(verdict) = verdicts.get(&key)
        {
            return verdict.clone();
        }
        let verdict = self.admission(&maildir::read_one(path)?);
        if let Ok(mut kept) = VERDICTS.lock() {
            let fresh = kept.as_ref().is_none_or(|(seal, verdicts)| *seal != self.seal || verdicts.len() >= VERDICTS_KEPT);
            if fresh {
                *kept = Some((self.seal, std::collections::HashMap::new()));
            }
            if let Some((_, verdicts)) = kept.as_mut() {
                verdicts.insert(key, verdict.clone());
            }
        }
        verdict
    }

    /// The Message-IDs, among the messages stored in `files`, that one of
    /// `routes` takes as the Porch would (`Admission::for_routes`): what to
    /// tie to their project when its routes change.
    pub fn routed<'a>(&self, routes: &[&crate::projects::Route], files: impl IntoIterator<Item = &'a Path>) -> Vec<String> {
        let takes = |card: &Card| routes.iter().any(|r| r.explain(card).is_some());
        files
            .into_iter()
            .filter_map(maildir::read_one)
            // Routes first, cheap; then the checks, on the few they take.
            .filter(|card| card.message_id.is_some() && takes(card))
            .filter(|card| self.admission(card).and_then(|a| a.for_routes(card)).is_some_and(|seen| takes(&seen)))
            .filter_map(|card| card.message_id)
            .collect()
    }
}

/// The domains of the sources' own addresses (see `lookalike::own_domains`),
/// with the sources' words (the same for every source of a configuration).
fn own_domains(sources: &[Source]) -> Vec<String> {
    let words = sources.first().map_or_else(crate::words::Words::builtin, |s| s.words.clone());
    lookalike::own_domains(&words.brands.shared, sources.iter().filter_map(|s| s.address.as_deref()))
}

/// The sources' own addresses.
pub fn own_addresses(sources: &[Source]) -> Vec<String> {
    sources.iter().filter_map(|s| s.address.as_deref()).map(|a| a.trim().to_lowercase()).filter(|a| a.contains('@')).collect()
}

/// What came, as counts: the translator turns it into a few calm sentences.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    pub total: usize,
    pub codes: usize,
    /// Each project with messages, in order of first appearance, and how many.
    pub projects: Vec<(String, usize)>,
    pub people: usize,
    pub screener: usize,
    pub filed: usize,
    pub set_aside: usize,
    /// Not from who it claims to be: never counted in the total, never said.
    pub forged: usize,
    /// From accounts ranked below the others: said once, at the end, and not in the total.
    pub low: usize,
    /// Waiting for your word in the review queue: never counted, never said.
    pub review: usize,
}

/// Counts what came, lane by lane.
pub fn summarise(items: &[Triaged]) -> Summary {
    let count = |lane: Lane| items.iter().filter(|t| t.lane == lane).count();
    let mut projects: Vec<(String, usize)> = Vec::new();
    for t in items {
        if let Lane::Project(id) = &t.lane {
            match projects.iter_mut().find(|(c, _)| c == id) {
                Some((_, n)) => *n += 1,
                None => projects.push((id.clone(), 1)),
            }
        }
    }
    Summary {
        total: items.len() - count(Lane::Low) - count(Lane::Review) - count(Lane::Forged),
        codes: count(Lane::RightNow),
        projects,
        people: count(Lane::People),
        screener: count(Lane::Screener),
        filed: count(Lane::Filed),
        set_aside: count(Lane::SetAside),
        forged: count(Lane::Forged),
        low: count(Lane::Low),
        review: count(Lane::Review),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The address books' index (`Book::load`), stamped from the books'
    /// listings in one pass, is read again once a card is added or changed:
    /// a card written now is known at the next look (perf, 16 December 2026).
    #[test]
    fn the_books_index_follows_a_card_written_from_the_listing() {
        crate::config::stand_ins_only();
        use crate::vdir::Kind;
        let dir = crate::vdir::prepare(Kind::Contacts, "stamped-books", "people", "People", None).unwrap();
        let address = "noa.linden.stamped@example.org";
        let _ = Book::load(None, &std::collections::BTreeSet::new());
        std::fs::write(dir.join("noa.vcf"), format!("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:noa-stamped\r\nFN:Noa Linden\r\nEMAIL:{address}\r\nEND:VCARD\r\n")).unwrap();
        let book = Book::load(None, &std::collections::BTreeSet::new());
        assert!(!book.cards_of_address(address).is_empty(), "the card written is known");
        let _ = std::fs::remove_dir_all(Kind::Contacts.root().join("stamped-books"));
    }

    /// The triages kept for the next start read back as they were written:
    /// each reason, the spam verdict's source among them, its lane, trust and
    /// checks; each message's file by its key, its times as text; a copy of
    /// another build, another shape, or none, is not taken.
    #[test]
    fn the_triages_kept_read_back_as_written() {
        let reasons = vec![
            Reason::Trust(Proof::DmarcFailList { by: "lists.example.org".into(), sealed: true }),
            Reason::Spam { source: "rspamd", score: Some(7.5) },
            Reason::Spam { source: "SpamAssassin", score: None },
            Reason::Impersonation { brand: "Banque Exemple".into(), domain: "example.net".into() },
            Reason::ExpiresSoon(CodeKind::SignInLink),
            Reason::Public(crate::shield::Topic::Work),
            Reason::Project { project_id: "garden".into(), matched: vec![RouteMatch { field: crate::projects::RouteField::Subject, value: "seeds".into() }] },
            Reason::LearnedHam { p: 0.25 },
            Reason::LowPriority,
        ];
        let verdict = Verdict { lane: Lane::Project("garden".into()), trust: Trust::Verified, reasons: reasons.clone(), priority: Priority::Below, checks: Some(trust::AuthResults { authserv_id: "mx.example.org".into(), dkim: Some(trust::Outcome::Pass), ..Default::default() }), assessment: None, own: 42, met: 3 };
        let key: FileKey = (PathBuf::from("/stand-in/mail/a/cur/1797000000.M1P1.here:2,S"), 1234, 1_797_000_000_123_456_789, 77, -5);
        let copy = TriagesKept { version: TRIAGES_KEPT_VERSION, build: crate::build::DESCRIBED.to_string(), seal: 9, verdicts: vec![(key_kept(&key).unwrap(), verdict)] };
        let text = serde_json::to_vec(&copy).unwrap();
        let back: TriagesKept = serde_json::from_slice(&text).unwrap();
        let ((kept_key, kept), seal) = (back.verdicts.into_iter().next().unwrap(), back.seal);
        assert_eq!(key_back(kept_key), Some(key), "the file's key, its times whole");
        assert_eq!((seal, kept.lane, kept.trust, kept.priority, kept.own), (9, Lane::Project("garden".into()), Trust::Verified, Priority::Below, 42));
        assert_eq!(kept.reasons, reasons, "every reason as it was, the spam's source too");
        assert_eq!(kept.checks.map(|c| (c.authserv_id, c.dkim)), Some(("mx.example.org".to_string(), Some(trust::Outcome::Pass))));
        // Another build's copy, or another shape: not taken (nothing kept changes).
        let other = TriagesKept { version: TRIAGES_KEPT_VERSION, build: "0.0.0 (another)".into(), seal: 9, verdicts: Vec::new() };
        assert!(!restore_triages(&serde_json::to_vec(&other).unwrap()));
        let shape = TriagesKept { version: TRIAGES_KEPT_VERSION + 1, build: crate::build::DESCRIBED.to_string(), seal: 9, verdicts: Vec::new() };
        assert!(!restore_triages(&serde_json::to_vec(&shape).unwrap()));
        assert!(!restore_triages(b"not a copy"));
    }

    fn triaged(from: &str, known: &SenderList, blocked: &SenderList) -> Triaged {
        let raw = format!("From: {from}\r\nSubject: Votre abonnement\r\nDate: Thu, 01 Oct 2026 10:00:00 +0200\r\n\r\nVotre abonnement a été renouvelé : 69,90 €.\r\n");
        let card = Card::from_bytes(raw.as_bytes()).unwrap();
        let senders = Senders { blocked: blocked.clone(), ..Senders::default() };
        triage(card, &Context { projects: None, known, senders: &senders, trusted_ids: &[], now: None, priority: Priority::Average, own_domains: &[], shielded: false, assessments: None, words: None, own_addresses: &[], spam: None })
    }

    /// Your own mail is known by its Sent copy, across accounts, by its
    /// Message-ID (review of 10 December, F1): sent from one of your
    /// addresses to another, its signature broken by the receiving
    /// provider's Subject tag, it is yours and never told. A spoof of the
    /// same address with no Sent copy (DMARC "none") stays a stranger's.
    /// The Porch and new mail's judging read it alike.
    #[test]
    fn your_mail_is_known_by_its_sent_copy() {
        crate::config::stand_ins_only();
        // `gather` keeps one Porch's triage: one test at a time.
        let _turn = GATHERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let pid = std::process::id();
        let base = crate::config::data_dir().join(format!("sent-copy-{pid}"));
        let _ = std::fs::remove_dir_all(&base);
        let now = jiff::Timestamp::now().as_second();
        let date = jiff::Timestamp::from_second(now - 60).unwrap().strftime("%a, %d %b %Y %H:%M:%S +0000").to_string();
        let mut sources = Vec::new();
        for name in ["work", "home"] {
            let id = format!("sentcopy{name}{pid}");
            let root = base.join(&id);
            for local in ["", ".Sent"] {
                for sub in ["tmp", "new", "cur"] {
                    std::fs::create_dir_all(root.join(local).join(sub)).unwrap();
                }
            }
            std::fs::create_dir_all(crate::folders::saved_path(&id).parent().unwrap()).unwrap();
            std::fs::write(crate::folders::saved_path(&id), "[[folder]]\nname = 'INBOX'\ndisplay = 'Inbox'\nrole = 'inbox'\nlocal = ''\n\n[[folder]]\nname = 'Sent'\ndisplay = 'Sent'\nrole = 'sent'\nlocal = '.Sent'\n").unwrap();
            sources.push(Source { account: Some(id), address: Some(format!("me@{name}.example.net")), folder: root, trusted_ids: vec!["mx.example.net".into()], priority: Priority::Average, shielded: false, words: crate::words::Words::builtin(), spam: None });
        }
        let put = |src: &Source, local: &str, uid: u32, id: &str, checks: &str, subject: &str| {
            let path = src.folder.join(local).join("cur").join(format!("{}.U1-{uid}.sioul{}2,", now - 60, maildir::INFO));
            std::fs::write(&path, format!("From: Me <me@work.example.net>\r\nTo: me@home.example.net\r\nMessage-ID: <{id}>\r\nDate: {date}\r\n{checks}Subject: {subject}\r\n\r\nA test.\r\n")).unwrap();
            path
        };
        // Sent from work, kept in work's Sent; arrived at home, its DKIM broken by the tag.
        put(&sources[0], ".Sent", 1, "hop@work.example.net", "", "test");
        let broken = "Authentication-Results: mx.example.net; dkim=fail header.d=work.example.net; spf=softfail smtp.mailfrom=work.example.net\r\n";
        let arrived = put(&sources[1], "", 2, "hop@work.example.net", broken, "***Potentiel-SPAM*** test");
        let spoof = put(&sources[1], "", 3, "spoof@elsewhere.example.org", "Authentication-Results: mx.example.net; dmarc=fail (p=none) header.from=work.example.net\r\n", "I hacked your account");
        let (senders, known) = (Senders::default(), SenderList::default());
        let judged = judge(&[arrived.clone(), spoof.clone()], &sources, None, &known, &senders, now);
        let of = |all: &[Triaged], path: &Path| all.iter().find(|t| t.card.path.as_deref() == Some(path)).cloned().unwrap();
        let (mine, other) = (of(&judged, &arrived), of(&judged, &spoof));
        assert!(mine.reasons.contains(&Reason::OwnAddress) && crate::mailnote::never(&mine, true, crate::words::Words::builtin_ref()), "{:?}", mine.reasons);
        assert!(!other.reasons.iter().any(|r| matches!(r, Reason::OwnAddress | Reason::FromYourself)), "{:?}", other.reasons);
        let porch = gather(&sources, None, &known, &senders, &PorchState::default(), now);
        assert!(of(&porch, &arrived).reasons.contains(&Reason::OwnAddress), "the Porch the same");
        assert!(!of(&porch, &spoof).reasons.contains(&Reason::OwnAddress));
        // Without its Sent copy, the same message is a stranger's.
        std::fs::remove_file(sources[0].folder.join(".Sent").join("cur").join(format!("{}.U1-1.sioul{}2,", now - 60, maildir::INFO))).unwrap();
        let alone = judge(std::slice::from_ref(&arrived), &sources, None, &known, &senders, now);
        assert!(!alone[0].reasons.contains(&Reason::OwnAddress) && !crate::mailnote::never(&alone[0], true, crate::words::Words::builtin_ref()), "{:?}", alone[0].reasons);
        for src in &sources {
            let _ = std::fs::remove_file(crate::folders::saved_path(src.account.as_deref().unwrap()));
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn who_may_write_and_when() {
        use crate::reach::Who;
        let senders = Senders {
            safe: SenderList::parse("jane@example.org\n*@family.example"),
            neutral: SenderList::parse("cousin@family.example"),
            blocked: SenderList::parse("@example.org\nnews*@shop.example"),
            ..Senders::default()
        };
        // The most precise entry decides.
        assert_eq!(senders.who("jane@example.org"), Who::Safe);
        assert_eq!(senders.who("JOHN@example.org"), Who::Blocked);
        assert_eq!(senders.who("aunt@family.example"), Who::Safe);
        assert_eq!(senders.who("cousin@family.example"), Who::Neutral);
        assert_eq!(senders.who("newsletter@shop.example"), Who::Blocked);
        // Nobody named, in no address book: strangers, no longer neutral.
        assert_eq!(senders.who("orders@shop.example"), Who::Stranger);
        assert_eq!(senders.judge("someone@elsewhere.example"), Judged::stranger());
        assert!(fits("*@*.example.org", "a@mail.example.org") && !fits("*@*.example.org", "a@example.org"));
        assert_eq!(normalize("@Example.org"), Some("*@example.org".into()));
        assert_eq!(normalize("example.org"), Some("*@example.org".into()));
        assert_eq!(normalize("two words@x"), None);
        // A safe sender skips the screener; a forged message from them is still set aside.
        let none = SenderList::default();
        let ctx = Context { projects: None, known: &none, senders: &senders, trusted_ids: &[], now: None, priority: Priority::Average, own_domains: &[], shielded: false, assessments: None, words: None, own_addresses: &[], spam: None };
        let card = |from: &str| Card::from_bytes(format!("From: {from}\r\nSubject: Hello\r\n\r\nHi.\r\n").as_bytes()).unwrap();
        assert_eq!(triage(card("Jane <jane@example.org>"), &ctx).lane, Lane::People);
        assert_eq!(triage(card("Someone <someone@elsewhere.example>"), &ctx).lane, Lane::Screener);
        // Their own entry makes them known.
        assert_eq!(triage(card("Cousin <cousin@family.example>"), &ctx).lane, Lane::People);
        let forged = Card::from_bytes(b"From: Jane <jane@example.org>\r\nAuthentication-Results: mx.example.net; dmarc=fail policy.dmarc=reject header.from=example.org\r\nSubject: Hello\r\n\r\nHi.\r\n").unwrap();
        let trusted = ["mx.example.net".to_string()];
        let strict = Context { trusted_ids: &trusted, ..ctx };
        // A person's domain that disowns it: « Non confirmé », never a safe sender's lane (the owner's decision
        // of 16 December 2026, question 26); a known identity's domain: usurped, set aside (question 28).
        let judged = triage(forged.clone(), &strict);
        assert!(judged.lane != Lane::Forged && judged.lane != Lane::People, "{:?}", judged.lane);
        assert_eq!(unconfirmed(&judged.card, judged.trust, false, false).as_deref(), Some("example.org"));
        let bank = Card::from_bytes(b"From: PayPal <service@paypal.com>\r\nAuthentication-Results: mx.example.net; dmarc=fail policy.dmarc=reject header.from=paypal.com\r\nSubject: Hello\r\n\r\nHi.\r\n").unwrap();
        assert_eq!(triage(bank, &strict).lane, Lane::Forged);
        let own = ["me@example.org".to_string()];
        assert_eq!(triage(forged, &Context { own_addresses: &own, ..strict }).lane, Lane::Forged, "your own domain is a known identity");
    }

    /// A sender named only by a domain on one of your lists (neutral or
    /// restricted) skips the screener, at its list's times, when the message
    /// is proven to come from that domain (DMARC aligned, or the domain's own
    /// DKIM signature): putting the domain there was your choice (decided 26
    /// November 2026). Mail that only passes SPF for some other server waits
    /// as before. The domain does not make them known otherwise: a borrowed
    /// name in their mail is still set aside.
    #[test]
    fn a_domain_on_a_list_skips_the_screener() {
        use crate::reach::Who;
        let senders = Senders { neutral: SenderList::parse("@partner.example"), restricted: SenderList::parse("*@client.example"), ..Senders::default() };
        let none = SenderList::default();
        let trusted = ["mx.example.net".to_string()];
        let ctx = Context { projects: None, known: &none, senders: &senders, trusted_ids: &trusted, now: None, priority: Priority::Average, own_domains: &[], shielded: false, assessments: None, words: None, own_addresses: &[], spam: None };
        let mail = |from: &str, auth: &str| Card::from_bytes(format!("{auth}From: {from}\r\nSubject: Hello\r\n\r\nHi.\r\n").as_bytes()).unwrap();
        let passed = |domain: &str| format!("Authentication-Results: mx.example.net; spf=pass smtp.mailfrom={domain}; dkim=pass header.d={domain}; dmarc=pass header.from={domain}\r\n");
        let neutral = triage(mail("Ops <ops@partner.example>", &passed("partner.example")), &ctx);
        assert_eq!((neutral.lane.clone(), neutral.reasons.last()), (Lane::People, Some(&Reason::KnownPerson)), "{:?}", neutral.reasons);
        assert_eq!(senders.who("boss@client.example"), Who::Restricted);
        assert_eq!(triage(mail("Boss <boss@client.example>", &passed("client.example")), &ctx).lane, Lane::People);
        // A stranger still waits; so does mail nothing proves comes from the listed domain.
        assert_eq!(triage(mail("Someone <someone@elsewhere.example>", &passed("elsewhere.example")), &ctx).lane, Lane::Screener);
        let failed = "Authentication-Results: mx.example.net; spf=fail smtp.mailfrom=partner.example; dkim=fail header.d=partner.example; dmarc=none header.from=partner.example\r\n";
        let unproven = triage(mail("Ops <ops@partner.example>", failed), &ctx);
        assert_eq!(unproven.lane, Lane::Screener, "{:?}", unproven.reasons);
        assert!(unproven.reasons.contains(&Reason::NotAuthenticated), "{:?}", unproven.reasons);
        // Passing SPF for someone's own server, nothing aligned with the listed domain: the screener.
        let not_aligned = "Authentication-Results: mx.example.net; spf=pass smtp.mailfrom=attacker.example; dkim=none; dmarc=none header.from=partner.example\r\n";
        let spoofed = triage(mail("Ops <anyone@partner.example>", not_aligned), &ctx);
        assert_eq!(spoofed.lane, Lane::Screener, "{:?}", spoofed.reasons);
        // A DKIM signature of the domain itself, without DMARC: proven, past the screener.
        let signed = "Authentication-Results: mx.example.net; spf=pass smtp.mailfrom=partner.example; dkim=pass header.d=partner.example; dmarc=none header.from=partner.example\r\n";
        assert_eq!(triage(mail("Ops <ops@partner.example>", signed), &ctx).lane, Lane::People);
        // A borrowed name is still looked for: the domain alone does not make the sender known.
        let borrowed = triage(mail("PayPal <service@partner.example>", &passed("partner.example")), &ctx);
        assert_eq!(borrowed.lane, Lane::Forged, "{:?}", borrowed.reasons);
    }

    /// An invitation (iMIP: a text/calendar part, METHOD:REQUEST) from a
    /// person you know is shown among the people you know, as any message of
    /// theirs;
    /// from an address you have not let in, it waits in the screener with its
    /// reason ("the first message"), never lost and never set aside for
    /// being an invitation.
    #[test]
    fn an_invitation_from_someone_you_know_is_shown() {
        let senders = Senders { safe: SenderList::parse("jane@example.org"), ..Senders::default() };
        let none = SenderList::default();
        let ctx = Context { projects: None, known: &none, senders: &senders, trusted_ids: &[], now: None, priority: Priority::Average, own_domains: &[], shielded: false, assessments: None, words: None, own_addresses: &[], spam: None };
        let invitation = |from: &str| {
            let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nMETHOD:REQUEST\r\nBEGIN:VEVENT\r\nUID:lunch-1\r\nDTSTART:20991110T120000Z\r\nDTEND:20991110T130000Z\r\nSUMMARY:Lunch\r\nORGANIZER:mailto:jane@example.org\r\nATTENDEE:mailto:sam@example.net\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
            Card::from_bytes(format!("From: {from}\r\nTo: sam@example.net\r\nSubject: Invitation: Lunch\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"m\"\r\n\r\n--m\r\nContent-Type: multipart/alternative; boundary=\"a\"\r\n\r\n--a\r\nContent-Type: text/plain\r\n\r\nLunch on the 10th?\r\n--a\r\nContent-Type: text/calendar; method=REQUEST; charset=utf-8\r\n\r\n{ics}--a--\r\n--m\r\nContent-Type: application/ics; name=invite.ics\r\nContent-Disposition: attachment; filename=invite.ics\r\n\r\n{ics}--m--\r\n").as_bytes()).unwrap()
        };
        let known = triage(invitation("Jane <jane@example.org>"), &ctx);
        assert_eq!((known.lane, known.reasons.last()), (Lane::People, Some(&Reason::KnownPerson)), "{:?}", known.reasons);
        let stranger = triage(invitation("Jane <jane.other@elsewhere.example>"), &ctx);
        assert_eq!(stranger.lane, Lane::Screener, "{:?}", stranger.reasons);
        assert!(stranger.reasons.iter().any(|r| matches!(r, Reason::FirstMessage | Reason::NotAuthenticated)), "said why: {:?}", stranger.reasons);
    }

    fn contact(categories: &[&str], emails: &[&str]) -> crate::contacts::Contact {
        crate::contacts::Contact {
            categories: categories.iter().map(|c| c.to_string()).collect(),
            emails: emails.iter().map(|e| crate::contacts::Labeled { label: String::new(), value: e.to_string() }).collect(),
            ..crate::contacts::Contact::default()
        }
    }

    fn person(uid: &str, name: &str, emails: &[&str], phones: &[&str], categories: &[&str]) -> crate::contacts::Contact {
        crate::contacts::Contact {
            uid: uid.into(),
            key: format!("/books/{uid}.vcf"),
            name: name.into(),
            phones: phones.iter().map(|p| crate::contacts::Labeled { label: String::new(), value: p.to_string() }).collect(),
            ..contact(categories, emails)
        }
    }

    /// Review V2, L3: one reading of a card's groups for the lists. Outside
    /// their tests, the programs read groups (any `.categories`, and
    /// `contacts::in_category`) only in the files named here, each with why
    /// it never decides who may reach the person; in porch.rs, only on lines
    /// that say which reading they are (`// groups:`), `deciding_groups`
    /// among them. A new reader anywhere else fails this test (checked by
    /// hand on 19 November 2026: a reader added to calls.rs failed it).
    #[test]
    fn nothing_else_reads_a_card_s_groups_to_decide_a_list() {
        let allowed = [
            ("sioul-app/src/agenda.rs", "events' categories, shown on their card and rows"),
            ("sioul-app/src/batch.rs", "tasks' and events' categories in their batch bar"),
            ("sioul-app/src/contactimport.rs", "the file's groups, said and asked before they are kept"),
            ("sioul-app/src/duplicates.rs", "a card's groups, shown in Duplicates' view"),
            ("sioul-app/src/everywhere.rs", "the Safe list's own lines, not a card's"),
            ("sioul-app/src/reaches.rs", "a list's groups counted for its line on What reaches you: shown, never deciding"),
            ("sioul-app/src/sites.rs", "the sites' categories"),
            ("sioul-app/src/thingsearch.rs", "events' categories, searched"),
            ("sioul-app/src/topics.rs", "the topics' seeds, shown"),
            ("sioul-app/src/work.rs", "tasks' categories, and contacts' categories listed for their looks; never who reaches"),
            ("sioul-cli/src/dav.rs", "a card written back as it is"),
            ("sioul-cli/src/mcp/items.rs", "a task's tags, for an agent"),
            ("sioul-cli/src/mcp/fields.rs", "tasks' and events' categories, read and written field by field for an agent; never who reaches"),
            ("sioul-cli/src/mcp/contacts.rs", "a card's groups, read and written field by field for an agent as the card's form writes them; never who reaches"),
            ("sioul-cli/src/mcp/read.rs", "a card shown to an agent"),
            ("sioul-cli/src/tasks.rs", "tasks' tags"),
            ("sioul-core/src/wiring/items.rs", "a task's tags, which a rule's condition reads"),
            ("sioul-core/src/addressbooks.rs", "what an act does, counted through Senders::standing_by_groups, the lists' own step"),
            ("sioul-core/src/agenda.rs", "events' categories"),
            ("sioul-core/src/appointments.rs", "tasks' tags"),
            ("sioul-core/src/areas.rs", "tasks' categories for their areas"),
            ("sioul-core/src/viewdisplay.rs", "the categories ticked in a view's head, kept on this device: never a card's groups"),
            ("sioul-app/src/viewdisplays.rs", "the same ticks, held for the window: never a card's groups"),
            ("sioul-core/src/calls_line.rs", "a phone's card: the groups offered a row, by name (`Book::names`), shown; who is in a group's row is read in calls.rs through the index (`calls::group_rows`)"),
            ("sioul-core/src/capabilities.rs", "what a task's server keeps"),
            ("sioul-core/src/capture.rs", "a task's tags, typed"),
            ("sioul-core/src/composed.rs", "a step's categories"),
            ("sioul-app/src/bookmarks.rs", "the bookmarks' categories, shown"),
            ("sioul-cli/src/mcp/bookmarks.rs", "the bookmarks' categories, listed for agents"),
            ("sioul-cli/src/mcp/shared.rs", "the sites' categories, listed and written for agents; never who reaches"),
            ("sioul-core/src/bookmarks/mod.rs", "the bookmarks' categories"),
            ("sioul-core/src/bookmarks/browser.rs", "the bookmarks' categories, written as the tags of a browser's file; never who reaches"),
            ("sioul-core/src/bookmarks/tests.rs", "the bookmarks' categories, tested"),
            ("sioul-core/src/contactfilter.rs", "the Contacts page's filter: shows, never decides"),
            ("sioul-core/src/contactimport.rs", "a file's groups, imported, said, kept only when asked"),
            ("sioul-core/src/contacts.rs", "where a card's groups are read from its file and written"),
            ("sioul-core/src/duplicates.rs", "two cards merged: the other's groups taken only when asked"),
            ("sioul-core/src/exceptions.rs", "the deciding lists' own lines that name a group, shown on What reaches you; who is in a group is decided by porch::deciding_groups"),
            ("sioul-core/src/health.rs", "tasks' categories"),
            ("sioul-core/src/pause.rs", "tasks' categories"),
            ("sioul-core/src/plan.rs", "tasks' categories"),
            ("sioul-core/src/quiet.rs", "tasks' categories"),
            ("sioul-core/src/settings.rs", "a sender list's own lines"),
            ("sioul-core/src/sites.rs", "the sites' categories"),
            ("sioul-app/src/things.rs", "the sites' categories and the contacts' categories in use offered as choices on their cards; never who reaches"),
            ("sioul-core/src/tasks.rs", "tasks' categories"),
            ("sioul-core/src/taskview.rs", "tasks' categories"),
            ("sioul-app/src/taskhead.rs", "tasks' categories, ticked in the head of Tasks"),
            ("sioul-core/src/own_time.rs", "an event's categories kept in the person's own file; never who reaches"),
            ("sioul-core/src/event_categories.rs", "an event's categories, written and shown through their one door; never who reaches"),
            ("sioul-app/src/organized.rs", "a meeting's categories kept in the person's own file as it is tidied; never who reaches"),
            ("sioul-cli/src/mcp/tests.rs", "MCP's tests of events' categories"),
            ("sioul-core/src/thingsearch.rs", "tasks' and events' categories, searched"),
            ("sioul-core/src/topics/mod.rs", "the topics' seeds"),
            ("sioul-core/src/topics/rules.rs", "a sender's groups as the lists' index gives them"),
            ("sioul-core/src/view.rs", "a card's groups, shown"),
            ("sioul-core/src/wiring/objects.rs", "the rules' conditions on tasks', events' and cards' categories; they never decide who reaches"),
            ("sioul-core/src/routines.rs", "the routines tab's filter by a task's categories, as the person ticks them; never who reaches"),
            ("sioul-core/src/linemerge.rs", "a thing's CATEGORIES line merged value by value at a sync; never who reaches"),
            ("sioul-core/src/wiring/kept.rs", "a rule's tag, category or group added and taken back; never who reaches"),
            ("sioul-core/src/wiring/moments.rs", "a bookmark's categories, read and given by a rule; never who reaches"),
            ("sioul-core/src/bank.rs", "a bank line's merchant category (MCC), kept beside the line; never a card's groups, never who reaches"),
            ("sioul-core/src/extensions/money.rs", "the merchant category (MCC) of a line a bank's feed brings; never a card's groups, never who reaches"),
            ("sioul-learn/src/topics.rs", "topics learn words from groups to sort mail; they never decide who reaches"),
            ("sioul-learn/src/topics/model.rs", "the same, learnt"),
        ];
        fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).into_iter().flatten().filter_map(Result::ok) {
                let path = entry.path();
                if path.is_dir() {
                    files(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs") && !path.to_string_lossy().ends_with("_tests.rs") {
                    out.push(path);
                }
            }
        }
        // Any read of `.categories` (not `categories_of`, `categories_line`…), and `in_category(`.
        let reads = |line: &str| {
            line.contains("in_category(")
                || line.match_indices(".categories").any(|(at, word)| line[at + word.len()..].chars().next().is_none_or(|c| !(c.is_alphanumeric() || c == '_')))
        };
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut sources = Vec::new();
        for krate in std::fs::read_dir(crates).unwrap().filter_map(Result::ok) {
            files(&krate.path().join("src"), &mut sources);
        }
        assert!(sources.len() > 50, "the sources found");
        let mut readers = Vec::new();
        for path in sources {
            let name = path.strip_prefix(crates).unwrap().to_string_lossy().replace('\\', "/");
            let text = std::fs::read_to_string(&path).unwrap();
            let code = text.split("\n#[cfg(test)]\nmod tests").next().unwrap_or("");
            for (n, line) in code.lines().enumerate() {
                if !reads(line) || line.trim_start().starts_with("//") || allowed.iter().any(|(f, _)| *f == name) {
                    continue;
                }
                // In porch.rs, only the readings that say what they are.
                if name == "sioul-core/src/porch.rs" && line.contains("// groups:") {
                    continue;
                }
                readers.push(format!("{name}:{}: {}", n + 1, line.trim()));
            }
        }
        assert!(readers.is_empty(), "read groups apart from porch::deciding_groups and the files named:\n{}", readers.join("\n"));
    }

    /// The owner's answer of 18 November 2026: a card's groups decide who may
    /// reach the person in a book only the person can write; in a book a
    /// co-worker can write, only once the person says so for that book, and
    /// again not when its writers change. A card's own line counts whatever
    /// its book; and its groups still name it in your address books.
    #[test]
    fn a_group_counts_in_a_book_only_you_write_or_once_you_trust_its_writers() {
        use crate::reach::Who;
        use crate::vdir::{Kind, State};
        crate::config::stand_ins_only();
        let account = "porch-trust";
        let _ = std::fs::remove_dir_all(Kind::Contacts.root().join(account));
        let state = |id: &str, writers: &[&str]| State { url: format!("https://dav.example.org/{id}/"), owned: Some(true), writers: writers.iter().map(|w| w.to_string()).collect(), ..State::default() }.save(&crate::vdir::state_path(account, Kind::Contacts, id)).unwrap();
        for id in ["mine", "team"] {
            let dir = crate::vdir::prepare(Kind::Contacts, account, id, id, None).unwrap();
            std::fs::write(dir.join("c.vcf"), format!("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:{id}-1\r\nFN:Lou {id}\r\nEMAIL:{id}@example.org\r\nCATEGORIES:Clients\r\nEND:VCARD\r\n")).unwrap();
        }
        state("mine", &[]);
        state("team", &["sam"]);
        let judged = |config: &crate::config::Config, safe: &str| {
            let cards: Vec<crate::contacts::Contact> = crate::contacts::all().into_iter().filter(|c| c.place.starts_with("porch-trust/")).collect();
            let senders = Senders { safe: SenderList::parse(safe), contacts: std::sync::Arc::new(Book::trusting(&cards, None, &crate::addressbooks::groups_held_back(config))), ..Senders::default() };
            (senders.judge("mine@example.org").who, senders.judge("team@example.org").who)
        };
        let unsaid = crate::config::Config::default();
        assert_eq!(judged(&unsaid, "category:Clients"), (Who::Safe, Who::Neutral), "a co-worker can write the team's book: its card is yours, its group held back");
        let trusted: crate::config::Config = toml::from_str("[contacts.books.\"porch-trust/team\"]\ngroups = true\nwriters = [\"sam\"]\n").unwrap();
        assert_eq!(judged(&trusted, "category:Clients"), (Who::Safe, Who::Safe), "switched on for sam");
        state("team", &["office", "sam"]);
        assert_eq!(judged(&trusted, "category:Clients"), (Who::Safe, Who::Neutral), "its writers changed: off again until said");
        assert_eq!(judged(&unsaid, "contact:team-1"), (Who::Neutral, Who::Safe), "the card's own line still counts");
        let mine_off: crate::config::Config = toml::from_str("[contacts.books.\"porch-trust/mine\"]\ngroups = false\n").unwrap();
        assert_eq!(judged(&mine_off, "category:Clients").0, Who::Neutral, "turned off for a book only you write");
        let _ = std::fs::remove_dir_all(Kind::Contacts.root().join(account));
    }

    /// Your people (decision of 20 November 2026; review M1): the blocked, at
    /// any step, stay as the lists judge them, a blocked domain, prefix or
    /// group after the step that decided included (L6); an address's, a
    /// number's or a card's own entry that restricts wins; Safe and Your
    /// contacts set so by hand give way to the circle, as do the card's
    /// groups, the patterns and the address books; one of your people is
    /// safe to everything else of Sioul. A child's other parent, someone
    /// whose relation ended, a person with no card tied and a card of a book
    /// someone else can write (L8) are not recognised by it; acts on cards
    /// say what the circle decides, never a group it passes over (L2).
    #[test]
    fn your_people_come_after_what_restricts_them_and_before_their_groups() {
        use crate::persons::{Circle, Person as Someone, Persons};
        use crate::reach::Who;
        let france = crate::phones::region_named("FR");
        let today = jiff::civil::date(2026, 11, 20);
        let mut persons = Persons::default();
        let mut add = |name: &str, relation: &str, until: Option<jiff::civil::Date>, cards: &[&str]| {
            persons.put(Someone { name: name.into(), relation: relation.into(), until, cards: cards.iter().map(|c| c.to_string()).collect(), ..Someone::default() });
        };
        add("Léa", "child", None, &["lea-1"]);
        add("Maud", "", None, &["maud-1"]);
        add("Noé", "kin", None, &["noe-1"]);
        add("Sam", "other-parent", None, &["sam-1"]);
        add("Old", "partner", Some(jiff::civil::date(2026, 11, 19)), &["old-1"]);
        add("Alix", "helped", None, &[]);
        add("Ines", "kin", None, &["ines-1"]);
        add("Ugo", "kin", None, &["ugo-1"]);
        add("Vic", "kin", None, &["vic-1"]);
        let shared = crate::contacts::Contact { place: "nextcloud/shared".into(), ..person("vic-1", "Vic", &["vic@example.org"], &["01 99 00 00 31"], &[]) };
        let contacts = vec![
            person("lea-1", "Léa Martin", &["lea@example.org", "lea.school@example.org"], &["01 99 00 00 01", "01 99 00 00 02"], &["Famille"]),
            person("maud-1", "Maud", &["maud@company.example"], &["01 99 00 00 03"], &["Clients"]),
            person("noe-1", "Noé", &["noe@example.org"], &[], &["Bloqués"]),
            person("sam-1", "Sam", &["sam@example.org"], &["01 99 00 00 05"], &[]),
            person("old-1", "Old", &["old@example.org"], &[], &[]),
            person("alix-1", "Alix", &["alix@example.org"], &[], &[]),
            person("ines-1", "Ines", &["ines@spam.example"], &["08 99 00 00 11"], &["Clients"]),
            person("ugo-1", "Ugo", &["ugo@example.org"], &["01 99 00 00 21"], &[]),
            shared,
        ];
        let held: std::collections::BTreeSet<String> = ["nextcloud/shared".to_string()].into();
        let senders = Senders {
            restricted: SenderList::parse("lea.school@example.org\ncategory:Clients\n*@company.example"),
            safe: SenderList::parse("tel:+33199000002\nugo@example.org"),
            neutral: SenderList::parse("tel:+33199000021"),
            blocked: SenderList::parse("category:Bloqués\n*@spam.example\ntel:+33899*"),
            contacts: std::sync::Arc::new(Book::trusting(&contacts, france, &held)),
            circle: std::sync::Arc::new(Circle::of(&persons, today)),
            ..Senders::default()
        };
        let row = |j: &Judged| (j.who, j.by, j.circle, j.row());
        use crate::attention::Person::{Neutral, People, Restricted, Safe as SafeRow};
        let circle = (Who::Safe, By::Circle, true, People);
        // The card of one of your people, nothing that restricts: the circle, by mail and by number.
        let lea = senders.judge("Lea@Example.org");
        assert_eq!(row(&lea), circle);
        assert_eq!((lea.name.as_str(), lea.card.as_str()), ("Léa", "Léa Martin"), "the person, for the reason said");
        assert_eq!(row(&senders.judge_number("+33 1 99 00 00 01")), circle);
        // M1: Safe set by hand on a number, an address, or the card gives way to the circle; Your contacts too.
        assert_eq!(row(&senders.judge_number("01 99 00 00 02")), circle, "a number on Safe by hand");
        assert_eq!(row(&senders.judge("ugo@example.org")), circle, "an address on Safe by hand");
        assert_eq!(row(&senders.judge_number("01 99 00 00 21")), circle, "a number on Your contacts by hand");
        let chosen = Senders { safe: SenderList::parse("contact:maud-1"), ..senders.clone() };
        assert_eq!(row(&chosen.judge("maud@company.example")), circle, "the card on Safe by hand");
        let every = Senders { safe: SenderList::parse("lea@example.org\nlea.school@example.org"), restricted: SenderList::default(), ..senders.clone() };
        assert_eq!(row(&every.judge_number("01 99 00 00 01")), circle, "every address of the card on Safe: the card's choice, Safe, gives way");
        // M1: an entry that restricts wins: an address's, then the card's.
        assert_eq!(row(&senders.judge("lea.school@example.org")), (Who::Restricted, By::Address, false, Restricted));
        let chosen = Senders { restricted: SenderList::parse("contact:lea-1"), ..senders.clone() };
        assert_eq!(row(&chosen.judge("lea@example.org")), (Who::Restricted, By::Card, false, Restricted));
        assert_eq!(row(&chosen.judge_number("01 99 00 00 02")), (Who::Safe, By::Number, false, SafeRow), "a number of the restricted card on Safe by hand: its own entry, as before");
        let restricted_number = Senders { restricted: SenderList::parse("tel:+33199000001"), ..senders.clone() };
        assert_eq!(row(&restricted_number.judge_number("01 99 00 00 01")), (Who::Restricted, By::Number, false, Restricted));
        // The circle before the card's groups and the patterns: Maud's group and domain are restricted.
        assert_eq!(row(&senders.judge("maud@company.example")), circle);
        assert_eq!(row(&senders.judge_number("01 99 00 00 03")), circle);
        // The blocked stay blocked, at any step: a blocked group holds Noé; blocked by hand, the card or a number.
        assert_eq!(row(&senders.judge("noe@example.org")), (Who::Blocked, By::Category, false, crate::attention::Person::Blocked));
        let blocked = Senders { blocked: SenderList::parse("contact:lea-1"), ..senders.clone() };
        assert_eq!(blocked.judge_number("01 99 00 00 01").who, Who::Blocked);
        // L6: what blocks a later step keeps the lists' judgment: Ines's group (restricted) decided before the
        // blocked domain and prefix; never the circle, never louder than before.
        assert_eq!(row(&senders.judge("ines@spam.example")), (Who::Restricted, By::Category, false, Restricted));
        assert_eq!(row(&senders.judge_number("08 99 00 00 11")), (Who::Restricted, By::Category, false, Restricted));
        let blocked_group = Senders { blocked: SenderList::parse("category:Famille"), safe: SenderList::parse("contact:lea-1"), ..senders.clone() };
        assert_eq!(row(&blocked_group.judge("lea@example.org")), (Who::Safe, By::Card, false, SafeRow), "a blocked group after a Safe card: as before, never the circle");
        // A child's other parent, a relation ended, a card tied to nobody: as before.
        for address in ["sam@example.org", "old@example.org", "alix@example.org"] {
            assert_eq!(row(&senders.judge(address)), (Who::Neutral, By::Book, false, Neutral), "{address}");
        }
        // L8: a card of a book someone else can write puts nobody in the circle by its link alone.
        assert_eq!(row(&senders.judge("vic@example.org")), (Who::Neutral, By::Book, false, Neutral));
        assert_eq!(row(&senders.judge_number("01 99 00 00 31")), (Who::Neutral, By::Book, false, Neutral));
        // By card and by name, as chats and a person's sheet judge them.
        assert_eq!(senders.judge_card("lea-1").map(|j| row(&j)), Some(circle));
        assert_eq!(senders.judge_name("Maud").map(|j| row(&j)), Some((Who::Restricted, By::Category, false, Restricted)), "a name alone proves no one of your people (L1): as the lists judge it");
        assert_eq!(chosen.judge_card("lea-1").map(|j| row(&j)), Some((Who::Restricted, By::Card, false, Restricted)));
        // Everywhere else they are safe; the numbers carry their row for the calls' table.
        assert_eq!(senders.who("lea@example.org"), Who::Safe);
        let numbers: Vec<(String, crate::attention::Person)> = senders.numbers().into_iter().map(|(k, j)| (k, j.row())).collect();
        assert!(numbers.contains(&("+33199000001".to_string(), People)) && numbers.contains(&("+33199000002".to_string(), People)) && numbers.contains(&("+33199000005".to_string(), Neutral)), "{numbers:?}");
        // L2: acts on cards say what the circle decides: a group it passes over decides nothing, a blocked one still does.
        assert_eq!(senders.standing_by_groups(&contacts[1], &contacts[1].categories), None, "Maud's restricted group: the circle decides");
        assert_eq!(senders.standing_by_groups(&contacts[0], &["Bloqués".to_string()]).map(|(s, _)| s), Some(Standing::Blocked));
        assert_eq!(senders.standing_by_groups(&contacts[3], &["Clients".to_string()]).map(|(s, _)| s), Some(Standing::Restricted), "Sam, no one of your people: as before");
        // Nobody tied: as before the circle.
        let before = Senders { circle: std::sync::Arc::new(Circle::default()), ..senders.clone() };
        assert_eq!(row(&before.judge("lea@example.org")), (Who::Neutral, By::Book, false, Neutral));
        assert_eq!(row(&before.judge("maud@company.example")), (Who::Restricted, By::Category, false, Restricted));
        assert_eq!(row(&before.judge_number("01 99 00 00 02")), (Who::Safe, By::Number, false, SafeRow));
    }

    /// Decision 16 of 18 October 2026: a sender's own rows by ids alone, the
    /// card's first, then each number, then each address; never a name; a
    /// card's row covers all its numbers.
    #[test]
    fn a_person_s_own_rows_name_nobody() {
        let france = crate::phones::region_named("FR");
        let contacts = vec![person("noa-1", "Noa", &["noa@example.org"], &["01 99 00 12 34", "06 39 98 99 03"], &[]), person("", "Sans fiche", &[], &["02 61 91 00 05"], &[])];
        let senders = Senders { contacts: std::sync::Arc::new(Book::of(&contacts, france)), ..Senders::default() };
        let rows = senders.person_rows(&["+33 1 99 00 12 34".into()], &["Noa@Example.org".into()]);
        assert_eq!(rows, ["person.contact:noa-1", "person.tel:+33199001234", "person.noa@example.org"]);
        assert!(rows.iter().all(|r| !r.contains("Noa") && !r.contains("noa-1 ")), "{rows:?}");
        assert_eq!(senders.person_rows(&["02 61 91 00 05".into()], &[]), ["person.tel:+33261910005"], "a card without its UID: by its number");
        assert_eq!(senders.person_rows_named("Noa"), ["person.contact:noa-1"]);
        let mut numbers = senders.numbers_of_person("contact:noa-1");
        numbers.sort();
        assert_eq!(numbers, ["+262639989903", "+33199001234"], "a card's every number");
        assert_eq!(senders.numbers_of_person("tel:01 99 00 12 34"), ["+33199001234"]);
        assert!(senders.numbers_of_person("noa@example.org").is_empty());
    }

    #[test]
    fn from_the_person_to_the_group() {
        use crate::reach::Who;
        // Friends and family on safe, a work domain restricted, one friend demoted to neutral.
        let contacts = [
            contact(&["Amis"], &["Lea@Example.org", "lea.home@mail.example"]),
            contact(&["amis"], &["paul@company.example"]),
            contact(&["Famille", "Pénibles"], &["oncle@family.example"]),
            contact(&["  AMIS "], &["sam@company.example"]),
            contact(&[], &["mailto:Nina@Example.net"]),
        ];
        let senders = Senders {
            safe: SenderList::parse("category:Amis\ncategory:Famille"),
            neutral: SenderList::parse("sam@company.example"),
            restricted: SenderList::parse("*@company.example"),
            blocked: SenderList::parse("category:penibles"),
            contacts: std::sync::Arc::new(Book::of(&contacts, None)),
            ..Senders::default()
        };
        // A category beats a domain: a friend at the company is safe; a colleague no category names is restricted.
        let judged = senders.judge("paul@company.example");
        assert_eq!((judged.who, judged.by, judged.name.as_str()), (Who::Safe, By::Category, "Amis"));
        assert_eq!(senders.judge("boss@company.example"), Judged { who: Who::Restricted, by: By::Domain, name: "*@company.example".into(), card: String::new(), circle: false });
        // The person's own entry beats the category: one friend on neutral, the others safe.
        assert_eq!((senders.judge("Sam@Company.example").who, senders.judge("Sam@Company.example").by), (Who::Neutral, By::Address));
        // Every address of a card carries its categories, case aside.
        assert_eq!((senders.who("lea@example.org"), senders.who("LEA.HOME@mail.example")), (Who::Safe, Who::Safe));
        // In two categories on two lists, the blocked one wins; names compared without case or accents.
        assert_eq!((senders.judge("oncle@family.example").who, senders.judge("oncle@family.example").name.as_str()), (Who::Blocked, "penibles"));
        // In an address book, on no list: neutral. Nobody: a stranger.
        assert_eq!((senders.judge("nina@example.net").who, senders.judge("nina@example.net").by), (Who::Neutral, By::Book));
        assert_eq!(senders.judge("someone@elsewhere.example"), Judged::stranger());
        assert_eq!(senders.category_standing("AMIS"), Some(Standing::Safe));
        assert_eq!(senders.category_standing("Collègues"), None);
        assert_eq!(senders.contacts.names(), vec!["Amis".to_string(), "Famille".into(), "Pénibles".into()]);
        assert_eq!((category_key(" Équipe "), category_of("Category: Close friends"), category_of("jane@example.org")), ("equipe".to_string(), Some("Close friends"), None));
        assert_eq!(normalize("category:friends"), None, "never a pattern");
    }

    #[test]
    fn numbers_cards_and_names() {
        use crate::reach::Who;
        let france = crate::phones::region_named("FR");
        let contacts = [
            person("dr", "Cabinet du Dr Martin", &["accueil@cabinet.example"], &["01 99 00 00 01"], &["Soins"]),
            person("mum", "Maman", &["maman@example.org"], &["+33 4 65 71 12 34", "05 36 49 00 00"], &[]),
            person("boss", "Le patron", &["boss@company.example"], &["02 61 91 33 44"], &[]),
            person("pest", "Untel", &[], &["03 53 01 00 07"], &["Famille"]),
            person("twin", "Marie", &[], &["06 39 98 99 01"], &[]),
            person("twin2", "Marie", &[], &["06 39 98 99 02"], &[]),
        ];
        let senders = Senders {
            safe: SenderList::parse("contact:mum\ncategory:Soins\ncategory:Famille\ncontact:twin"),
            restricted: SenderList::parse("contact:boss\ntel:+33 3 53 01 00 07\ncontact:twin2"),
            blocked: SenderList::parse("tel:0899*\n02 61 91 33 44"),
            contacts: std::sync::Arc::new(Book::of(&contacts, france)),
            ..Senders::default()
        };
        // A card on a list holds for all its numbers and addresses, however the number is written.
        let mum = senders.judge_number("0465711234");
        assert_eq!((mum.who, mum.by, mum.name.as_str(), mum.card.as_str()), (Who::Safe, By::Card, "Maman", "Maman"));
        assert_eq!((senders.judge_number("+33536490000").who, senders.who("Maman@example.org")), (Who::Safe, Who::Safe));
        // A category of the card: the doctor's office rings as care does.
        assert_eq!((senders.judge_number("+33 1 99 00 00 01").who, senders.judge_number("+33 1 99 00 00 01").by), (Who::Safe, By::Category));
        // The number's own entry beats the card's: the boss's number is blocked, his address restricted.
        assert_eq!((senders.judge_number("02 61 91 33 44").who, senders.judge_number("02 61 91 33 44").by), (Who::Blocked, By::Number));
        assert_eq!(senders.who("boss@company.example"), Who::Restricted);
        // A number's own entry beats a safe category.
        assert_eq!(senders.judge_number("0353010007").who, Who::Restricted);
        // A prefix names every number it starts; a number on no card and no list is a stranger, and so is no number.
        let premium = senders.judge_number("08 99 12 34 56");
        assert_eq!((premium.who, premium.by, premium.name.as_str()), (Who::Blocked, By::Prefix, "+33899*"));
        assert_eq!(senders.judge_number("05 36 49 55 55"), Judged::stranger());
        assert_eq!(senders.judge_number(""), Judged::stranger());
        // Names, for chats: the very name, case and spaces aside; two cards of one name, the stricter.
        assert_eq!(senders.judge_name("  maman ").map(|j| j.who), Some(Who::Safe));
        assert_eq!(senders.judge_name("Marie").map(|j| j.who), Some(Who::Restricted));
        assert_eq!(senders.judge_name("Mama"), None, "no card has that name: the caller decides");
        assert_eq!(senders.judge_card("mum").map(|j| j.who), Some(Who::Safe));
        assert_eq!(senders.judge_card("/books/pest.vcf").map(|j| (j.who, j.by)), Some((Who::Safe, By::Category)), "by its file too");
        assert_eq!(senders.judge_card("nobody"), None);
        // Every number known, with who it is; the prefixes apart.
        let numbers: Vec<(String, Who)> = senders.numbers().into_iter().map(|(key, judged)| (key, judged.who)).collect();
        assert!(numbers.contains(&("+33465711234".to_string(), Who::Safe)) && numbers.contains(&("+33261913344".to_string(), Who::Blocked)), "{numbers:?}");
        assert!(numbers.iter().all(|(_, who)| *who != Who::Stranger) && numbers.len() == 7, "{numbers:?}");
        assert_eq!(senders.prefixes(), vec![("+33899*".to_string(), Who::Blocked)]);
        // Lines: what each names.
        assert_eq!(Entry::read("tel:+33 4 65 71 12 34", france), Some(Entry::Number("+33465711234".into())));
        assert_eq!(Entry::read("04.65.71.12.34", france), Some(Entry::Number("+33465711234".into())));
        assert_eq!(Entry::read("0033 1 99 00*", france), Some(Entry::Number("+3319900*".into())));
        assert_eq!(Entry::read("Contact: ABC-1", france), Some(Entry::Card("ABC-1".into())));
        assert_eq!(Entry::read("@Example.org", france), Some(Entry::Address("*@example.org".into())));
        assert_eq!(Entry::Number("+33465711234".into()).line(), "tel:+33465711234");
        assert!(Entry::Category("Amis".into()).same(&Entry::Category(" AMIS".into())));
    }

    #[test]
    fn a_card_whose_addresses_share_a_list_stands_on_it() {
        use crate::reach::Who;
        let france = crate::phones::region_named("FR");
        // "Their mail" put every address of a card on a list, before cards were on the lists themselves.
        let contacts = [
            person("gran", "Mamie", &["mamie@example.org", "Mamie.Home@example.org"], &["02 61 91 22 33"], &["Voisins"]),
            person("half", "Paul", &["paul@example.org", "paul@work.example"], &["06 39 98 12 12"], &[]),
        ];
        let senders = Senders {
            safe: SenderList::parse("mamie@example.org\nmamie.home@example.org\npaul@example.org"),
            restricted: SenderList::parse("category:Voisins"),
            contacts: std::sync::Arc::new(Book::of(&contacts, france)),
            ..Senders::default()
        };
        // Her number follows her addresses' list, before her card's categories.
        assert_eq!((senders.judge_number("+33 2 61 91 22 33").who, senders.judge_number("+33 2 61 91 22 33").by), (Who::Safe, By::Card));
        assert_eq!((senders.person_standing("gran"), senders.card_standing("gran")), (Some(Standing::Safe), None));
        // One address of two on a list: no choice for the card; his number is as the address book says.
        assert_eq!((senders.judge_number("06 39 98 12 12").who, senders.judge_number("06 39 98 12 12").by), (Who::Neutral, By::Book));
        assert_eq!(senders.person_standing("half"), None);
    }

    #[test]
    fn numbers_and_cards_written() {
        use crate::reach::Who;
        let dir = std::env::temp_dir().join(format!("sioul-numbers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let blocked = dir.join("blocked-senders.txt");
        let safe = dir.join("safe-senders.txt");
        let france = crate::phones::region_named("FR");
        std::fs::write(&blocked, "# Mine.\ntel:04 65 71 12 34\njane@example.org\n").unwrap();
        // However the line writes the number, it is the one taken out; the rest stays.
        SenderList::remove_entry(&blocked, &Entry::Number("+33465711234".into()), france).unwrap();
        assert_eq!(std::fs::read_to_string(&blocked).unwrap(), "# Mine.\njane@example.org\n");
        SenderList::add_entry(&safe, &Entry::Card("mum".into()), france).unwrap();
        SenderList::add_entry(&safe, &Entry::Card("mum".into()), france).unwrap();
        SenderList::add_entry(&safe, &Entry::Number("+33465711234".into()), france).unwrap();
        assert_eq!(std::fs::read_to_string(&safe).unwrap(), "contact:mum\ntel:+33465711234\n");
        let list = SenderList::load(&safe);
        assert_eq!((list.cards(), list.numbers(), list.entries()), (&["mum".to_string()][..], &["+33465711234".to_string()][..], Vec::<String>::new()));
        let senders = Senders { safe: list, ..Senders::default() };
        assert_eq!(senders.judge_number("+33 4 65 71 12 34").who, Who::Safe);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A block from a card put back as it was (decided 26 November 2026: one
    /// click, Undo for ten seconds): what the lists said of the card and of
    /// each of its addresses and numbers before (`standings_of`) is written
    /// again (`put_standings_back`), an address that was Safe on its own
    /// Safe again, the card off the blocked list.
    #[test]
    fn a_block_from_a_card_is_put_back_as_it_was() {
        crate::config::stand_ins_only();
        let config = crate::config::Config::default();
        let (uid, address, number) = ("undo-card-7f3c", "undo-ann@example.org", "+33 1 99 00 00 31");
        set_standing(&config, address, Standing::Safe).unwrap();
        let entries = person_entries(&config, uid, &[address.to_string()], &[number.to_string()]);
        assert_eq!(entries.len(), 3, "{entries:?}");
        let before = standings_of(&config, &entries);
        let said = |all: &[(String, Option<Standing>)], line: &str| all.iter().find(|(l, _)| l == line).map(|(_, s)| *s);
        assert_eq!(said(&before, address), Some(Some(Standing::Safe)));
        assert_eq!(said(&before, &format!("{CONTACT}{uid}")), Some(None));
        set_person(&config, uid, &[address.to_string()], &[number.to_string()], Some(Standing::Blocked)).unwrap();
        let blocked = standings_of(&config, &entries);
        assert_eq!((said(&blocked, address), said(&blocked, &format!("{CONTACT}{uid}"))), (Some(None), Some(Some(Standing::Blocked))), "the card decides for all");
        put_standings_back(&config, &before).unwrap();
        assert_eq!(standings_of(&config, &entries), before, "as it was");
        put_standings_back(&config, &before.iter().map(|(l, _)| (l.clone(), None)).collect::<Vec<_>>()).unwrap();
    }

    #[test]
    fn category_lines_kept_as_written() {
        let dir = std::env::temp_dir().join(format!("sioul-categories-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("safe-senders.txt");
        std::fs::write(&path, "# Mine.\ncategory:Close friends\njane@example.org\n").unwrap();
        let list = SenderList::load(&path);
        assert_eq!((list.categories(), list.entries()), (&["Close friends".to_string()][..], vec!["jane@example.org".to_string()]));
        // An address taken out keeps the category's line as written; one added after it.
        SenderList::remove(&path, "jane@example.org").unwrap();
        SenderList::add_category(&path, "Famille").unwrap();
        SenderList::add_category(&path, "famille").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# Mine.\ncategory:Close friends\ncategory:Famille\n");
        SenderList::remove_category(&path, "CLOSE FRIENDS").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# Mine.\ncategory:Famille\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Your word that a message is wanted ("It is genuine", Not spam), here
    /// or on another device, comes before any forged verdict: a message its
    /// domain disowns, or one that borrows a name, keeps its own lane then
    /// (review of dde0aba0, B2).
    #[test]
    fn your_word_comes_before_a_forged_verdict() {
        let trusted = ["mx.example.net".to_string()];
        let none = SenderList::default();
        let senders = Senders::default();
        let ctx = Context { projects: None, known: &none, senders: &senders, trusted_ids: &trusted, now: None, priority: Priority::Average, own_domains: &[], shielded: false, assessments: None, words: None, own_addresses: &[], spam: None };
        let mail = |id: &str, from: &str, results: &str| {
            let mut card = Card::from_bytes(format!("Authentication-Results: mx.example.net; {results}\r\nFrom: {from}\r\nMessage-ID: <{id}>\r\nSubject: Votre compte\r\n\r\nx\r\n").as_bytes()).unwrap();
            card.account = Some("home".into());
            card
        };
        // A known identity's own domain that disowns its message (question 28 of 16 December 2026).
        let disowned = || mail("dmarc-1@paypal.com", "PayPal <news@paypal.com>", "dmarc=fail policy.dmarc=reject header.from=paypal.com");
        let borrowed = || mail("name-1@survey.example", "PayPal <survey@survey.example>", "dkim=pass header.d=survey.example; spf=pass smtp.mailfrom=survey.example; dmarc=pass header.from=survey.example");
        assert_eq!(triage(disowned(), &ctx).lane, Lane::Forged);
        assert_eq!(triage(borrowed(), &ctx).lane, Lane::Forged);
        let log = crate::spam::labels::own_log(&crate::spam::labels::state(), "porch-genuine");
        for (uid, id) in [(1, "dmarc-1@paypal.com"), (2, "name-1@survey.example")] {
            let said = crate::spam::labels::Entry { at: 100, account: "home".into(), folder: "Usurpations".into(), uidvalidity: 1, uid, message_id: Some(id.into()), label: crate::spam::labels::Label::Ham, source: crate::spam::labels::Source::Genuine };
            crate::spam::labels::append_to(&log, &said).unwrap();
        }
        // The logs' folder is looked at again after two seconds at most (`spam::labels::kept`).
        std::thread::sleep(std::time::Duration::from_millis(2100));
        let (disowned, borrowed) = (triage(disowned(), &ctx), triage(borrowed(), &ctx));
        let _ = std::fs::remove_file(&log);
        assert_ne!(disowned.lane, Lane::Forged, "{:?}", disowned.reasons);
        assert_ne!(borrowed.lane, Lane::Forged, "{:?}", borrowed.reasons);
    }

    /// The review's cases of dde0aba0 (B4, S3): ordinary mail that names a
    /// brand or a public body, or your own domain, is not forged. French
    /// headlines and notes ("Marque : titre"), a mailing list's tag and its
    /// posters' addresses, a domain no identity lists written as a name, and
    /// your own domain as your mail host: GitHub's subject naming your
    /// repository, your host's cPanel notice, your post echoed by a list.
    #[test]
    fn the_review_s_ordinary_mail_is_not_forged() {
        let none = SenderList::default();
        let senders = Senders::default();
        let ctx = Context { projects: None, known: &none, senders: &senders, trusted_ids: &[], now: None, priority: Priority::Average, own_domains: &[], shielded: false, assessments: None, words: None, own_addresses: &[], spam: None };
        let mail = |head: &str, subject: &str| Card::from_bytes(format!("{head}\r\nSubject: {subject}\r\n\r\nBonjour.\r\n").as_bytes()).unwrap();
        let list = "List-Id: <news.tech.example>\r\nList-Unsubscribe: <mailto:leave@tech.example>\r\n";
        for (head, subject) in [
            (format!("{list}From: Tech Hebdo <news@tech.example>"), "Apple : ce qu'il faut retenir de la keynote"),
            ("From: Le Journal <redaction@journal.example>".to_string(), "Orange : la panne expliquée"),
            ("From: Le Journal <redaction@journal.example>".to_string(), "Netflix : les nouveautés"),
            ("From: Le Journal <redaction@journal.example>".to_string(), "Free Mobile : le forfait baisse"),
            ("From: Cabinet Exemple <compta@cabinet.example>".to_string(), "URSSAF : échéance du 5"),
            ("From: Cabinet Exemple <compta@cabinet.example>".to_string(), "Impôts : votre acompte"),
            ("From: Cabinet Exemple <compta@cabinet.example>".to_string(), "CAF : prime de Noël"),
            ("From: Obligation d'achat <contact@oa-energie.example>".to_string(), "EDF : votre facture"),
            ("From: Boutique-exemple.com <news@nouveaunom.example>".to_string(), "Les soldes"),
            ("List-Id: <groupe.groups.example>\r\nFrom: 'jeanne@corp.example' via Groupe <groupe@groups.example>".to_string(), "Réunion de jeudi"),
        ] {
            let t = triage(mail(&head, subject), &ctx);
            assert_ne!(t.lane, Lane::Forged, "{subject} ({head}): {:?}", t.reasons);
        }
        // Your own domain as your mail host (B4).
        let config: crate::config::Config = toml::from_str("[words]\nlanguages = [\"en\"]\ncountries = []\n[[account]]\nid = \"home\"\naddress = \"me@janedoe.example\"\nhost = \"mail.janedoe.example\"\n").unwrap();
        let words = crate::words::Words::of(&config);
        let own_domains = vec!["janedoe.example".to_string()];
        let own_addresses = vec!["me@janedoe.example".to_string()];
        let mine = Context { words: Some(&*words), own_domains: &own_domains, own_addresses: &own_addresses, ..ctx };
        let signed = |domain: &str| format!("Authentication-Results: mx.example.net; dkim=pass header.d={domain}; spf=pass smtp.mailfrom={domain}; dmarc=pass header.from={domain}\r\n");
        for (head, subject) in [
            (format!("{}From: GitHub <notifications@github.example>", signed("github.example")), "[janedoe/project] Run failed: build"),
            (format!("{}From: cPanel on janedoe.example <cpanel@server.host.example>", signed("server.host.example")), "[Let's Encrypt SSL] renewed"),
            ("List-Id: <club.lists.example>\r\nFrom: 'me@janedoe.example' via Club <club@lists.example>".to_string(), "Re: la sortie"),
        ] {
            let t = triage(mail(&head, subject), &mine);
            assert_ne!(t.lane, Lane::Forged, "{subject} ({head}): {:?}", t.reasons);
        }
    }

    /// A reply to one of your messages leaves the Forged lane for the
    /// screener (a help desk answering your ticket under the brand's name);
    /// without your Sent copy, or forged by its own domain, it stays.
    #[test]
    fn a_reply_to_yours_is_no_borrowed_identity() {
        let borrowed = |id: &str, trust: Trust, reasons: Vec<Reason>| {
            let card = Card::from_bytes(format!("From: Exemple Support <help@desk.example>\r\nIn-Reply-To: <{id}>\r\nSubject: Re: ma commande\r\n\r\nx\r\n").as_bytes()).unwrap();
            Triaged { card, lane: Lane::Forged, trust, code: None, reasons, priority: Priority::Average, checks: None, assessment: None }
        };
        let claim = || vec![Reason::Impersonation { brand: "Exemple".into(), domain: "desk.example".into() }];
        let mut items = vec![borrowed("ticket@me.example", Trust::Verified, claim()), borrowed("other@me.example", Trust::Verified, claim()), borrowed("ticket@me.example", Trust::Forged, vec![Reason::Forged])];
        replies_are_not_borrowed(&mut items, || ["ticket@me.example".to_string()].into());
        assert_eq!(items.iter().map(|t| t.lane.clone()).collect::<Vec<_>>(), vec![Lane::Screener, Lane::Forged, Lane::Forged]);
        assert!(!items[0].reasons.iter().any(|r| matches!(r, Reason::Impersonation { .. })));
    }

    /// A borrowed identity read in the subject's tag, or one of your own
    /// addresses as a stranger's name, lands in the Forged lane, apart from
    /// Set aside; a brand named later in a subject claims nothing; a sender
    /// you let in keeps the name they use.
    #[test]
    fn forged_mail_has_a_lane_of_its_own() {
        let config: crate::config::Config = toml::from_str("[words]\nlanguages = [\"fr\"]\ncountries = []\n[words.brands.brands]\nadd = { Exemple = [\"exemple.example\"] }\n").unwrap();
        let words = crate::words::Words::of(&config);
        let own = vec!["jeanexemple42@mail.example".to_string()];
        let none = SenderList::default();
        let senders = Senders::default();
        let ctx = Context { projects: None, known: &none, senders: &senders, trusted_ids: &[], now: None, priority: Priority::Average, own_domains: &[], shielded: false, assessments: None, words: Some(&*words), own_addresses: &own, spam: None };
        let mail = |from: &str, subject: &str| Card::from_bytes(format!("From: {from}\r\nSubject: {subject}\r\n\r\nRenouvelez votre abonnement.\r\n").as_bytes()).unwrap();
        let tagged = triage(mail("service client <client@web.example>", "[SAS-EXEMPLE] Votre domaine expire"), &ctx);
        assert_eq!((tagged.lane.clone(), tagged.reasons.last()), (Lane::Forged, Some(&Reason::Impersonation { brand: "Exemple".into(), domain: "web.example".into() })));
        let mine = triage(mail("jeanexemple42 <alert@random.example>", "Your photos will be deleted"), &ctx);
        assert_eq!(mine.lane, Lane::Forged, "{:?}", mine.reasons);
        let later = triage(mail("Jean <jean@friend.example>", "Votre crédit chez EXEMPLE"), &ctx);
        assert_ne!(later.lane, Lane::Forged, "a brand named later in a subject claims nothing");
        assert_eq!(summarise(&[tagged, mine, later]).forged, 2);
        let known = SenderList::parse("client@web.example");
        let let_in = Context { known: &known, ..ctx };
        assert_ne!(triage(mail("service client <client@web.example>", "[SAS-EXEMPLE] Votre domaine expire"), &let_in).lane, Lane::Forged, "someone you let in");
    }

    #[test]
    fn borrowed_names_and_blocked_senders_are_set_aside() {
        let none = SenderList::default();
        let fake = triaged("lnfos PrimeVlDEO <info@unrelated.example>", &none, &none);
        assert_eq!(fake.lane, Lane::Forged);
        assert_eq!(fake.reasons.last(), Some(&Reason::Impersonation { brand: "Prime Video".into(), domain: "unrelated.example".into() }));
        // Blocked comes first, whatever the name.
        let blocked = SenderList::parse("@unrelated.example");
        assert_eq!(triaged("lnfos PrimeVlDEO <info@unrelated.example>", &none, &blocked).reasons.last(), Some(&Reason::Blocked));
        // A sender you let in keeps the name they use.
        let known = SenderList::parse("info@unrelated.example");
        assert_ne!(triaged("lnfos PrimeVlDEO <info@unrelated.example>", &known, &none).lane, Lane::Forged);
        assert_eq!(blocked.entries(), vec!["*@unrelated.example".to_string()]);
    }

    #[test]
    fn an_account_ranked_below_waits_folded() {
        let none = SenderList::default();
        let raw = "From: Social <notify@social.example>\r\nSubject: Someone liked your post\r\nDate: Thu, 01 Oct 2026 10:00:00 +0200\r\n\r\nHello.\r\n";
        let low = Context { projects: None, known: &none, senders: &Senders::default(), trusted_ids: &[], now: None, priority: Priority::Below, own_domains: &[], shielded: false, assessments: None, words: None, own_addresses: &[], spam: None };
        let t = triage(Card::from_bytes(raw.as_bytes()).unwrap(), &low);
        assert_eq!((t.lane.clone(), t.reasons.last()), (Lane::Low, Some(&Reason::LowPriority)));
        let summary = summarise(&[t]);
        assert_eq!((summary.total, summary.low), (0, 1));
    }

    #[test]
    fn an_entry_taken_out_keeps_the_rest() {
        let path = std::env::temp_dir().join(format!("sioul-senders-{}.txt", std::process::id()));
        std::fs::write(&path, "# mine\njane@example.org\n@shop.example\n").unwrap();
        SenderList::remove(&path, "*@shop.example").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# mine\njane@example.org\n");
        SenderList::remove(&path, "nobody@example.org").unwrap();
        assert_eq!(SenderList::load(&path).entries(), vec!["jane@example.org".to_string()]);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_code_set_aside_is_not_offered() {
        let none = SenderList::default();
        let raw = "From: PayPal <service@unrelated.example>\r\nSubject: Your security code\r\n\r\nYour security code is 482913.\r\n";
        let ctx = Context { projects: None, known: &none, senders: &Senders::default(), trusted_ids: &[], now: None, priority: Priority::Average, own_domains: &[], shielded: false, assessments: None, words: None, own_addresses: &[], spam: None };
        let t = triage(Card::from_bytes(raw.as_bytes()).unwrap(), &ctx);
        assert_eq!(t.lane, Lane::Forged);
        assert!(!t.reasons.iter().any(|r| matches!(r, Reason::UnverifiedCode(_))), "{:?}", t.reasons);
    }

    #[test]
    fn a_code_dated_in_the_future_still_expires() {
        let dir = std::env::temp_dir().join(format!("sioul-porch-code-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("code.eml");
        std::fs::write(&path, "From: Bank <codes@bank.example>\r\nSubject: Your verification code\r\nDate: Thu, 01 Oct 2099 10:00:00 +0200\r\n\r\nYour verification code: 482913\r\n").unwrap();
        // It reached the server two hours ago: a code lasts half an hour.
        let arrived = std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 3600);
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(arrived).unwrap();
        let now = i64::try_from(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()).unwrap();
        let none = SenderList::default();
        let ctx = Context { projects: None, known: &none, senders: &Senders::default(), trusted_ids: &[], now: Some(now), priority: Priority::Average, own_domains: &[], shielded: false, assessments: None, words: None, own_addresses: &[], spam: None };
        let t = triage(maildir::read_one(&path).unwrap(), &ctx);
        assert!(t.code.is_none() && t.lane != Lane::RightNow, "{:?}", t.lane);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Your own mail says it is yours whatever lane takes it (9 December
    /// 2026): verified and taken by a project, `FromYourself` beside the
    /// project; forged, set aside and nothing more. Unproven mail (unsigned,
    /// checks failed, or no server you trust checked) is not yours by its
    /// From: a stranger's, told as such, unless a Sent copy says otherwise
    /// (`your_mail_is_known_by_its_sent_copy`; review of 10 December, F1).
    #[test]
    fn own_mail_says_so_in_every_lane() {
        use crate::projects::{Project, ProjectStore, Route};
        let card = |headers: &str, subject: &str| Card::from_bytes(format!("From: Me <me@example.net>\r\n{headers}Subject: {subject}\r\nTo: me@example.net\r\n\r\nText.\r\n").as_bytes()).unwrap();
        let none = SenderList::default();
        let senders = Senders::default();
        let trusted = ["mx.example.net".to_string()];
        let own = ["me@example.net".to_string()];
        let mine = Project { id: "mine".into(), title: "Mine".into(), routes: vec![Route { subject_contains: vec!["invoice".into()], ..Route::default() }], ..Project::default() };
        let store = ProjectStore { root: PathBuf::from("."), notes: PathBuf::from("."), projects: vec![mine], ties: Default::default(), people: Default::default() };
        let ctx = Context { projects: Some(&store), known: &none, senders: &senders, trusted_ids: &trusted, now: None, priority: Priority::Average, own_domains: &[], shielded: false, assessments: None, words: None, own_addresses: &own, spam: None };
        let pass = "Authentication-Results: mx.example.net; dmarc=pass header.from=example.net\r\n";
        let in_project = triage(card(pass, "The invoice"), &ctx);
        assert_eq!(in_project.lane, Lane::Project("mine".into()));
        assert!(in_project.reasons.contains(&Reason::FromYourself), "{:?}", in_project.reasons);
        let plain = triage(card(pass, "A file"), &ctx);
        assert_eq!((plain.lane.clone(), plain.reasons.iter().filter(|r| **r == Reason::FromYourself).count()), (Lane::People, 1), "said once");
        let unsigned = triage(card("Authentication-Results: mx.example.net; spf=none smtp.mailfrom=example.net; dkim=none\r\n", "Sent from my other address"), &ctx);
        assert!(!unsigned.reasons.iter().any(|r| matches!(r, Reason::OwnAddress | Reason::FromYourself)), "unsigned, no Sent copy: {:?}", unsigned.reasons);
        // Your address in the From of mail whose checks failed, or that nobody checked: not yours.
        for (headers, what) in [
            ("Authentication-Results: mx.example.net; dmarc=fail (p=none) header.from=example.net\r\n", "DMARC failed under p=none"),
            ("Authentication-Results: mx.example.net; spf=fail smtp.mailfrom=example.net; dkim=fail header.d=example.net\r\n", "both failed"),
            ("", "no results"),
        ] {
            let spoofed = triage(card(headers, "I hacked your account"), &ctx);
            assert!(!spoofed.reasons.iter().any(|r| matches!(r, Reason::OwnAddress | Reason::FromYourself)), "{what}: {:?}", spoofed.reasons);
        }
        let forged = triage(card("Authentication-Results: mx.example.net; dmarc=fail (p=reject) header.from=example.net\r\n", "Pay now"), &ctx);
        assert_eq!(forged.lane, Lane::Forged);
        assert!(!forged.reasons.iter().any(|r| matches!(r, Reason::OwnAddress | Reason::FromYourself)), "{:?}", forged.reasons);
    }

    /// Spam, your provider's word or Sioul's filter's, never reaches someone you
    /// know, a code, a project's mail, a message said not spam.
    #[test]
    fn spam_never_touches_who_you_know() {
        use crate::projects::{Project, ProjectStore, Route};
        // Your provider wrote its verdict above the line where the message came in.
        let flagged = |from: &str, subject: &str, body: &str| {
            let raw = format!("X-Spam-Flag: YES\r\nReceived: from mail.sender.example (mail.sender.example [203.0.112.9]) by mx.provider.example with ESMTPS\r\nFrom: {from}\r\nSubject: {subject}\r\n\r\n{body}\r\n");
            Card::from_bytes(raw.as_bytes()).unwrap()
        };
        let senders = Senders { safe: SenderList::parse("jane@example.org"), neutral: SenderList::parse("@partner.example"), ..Senders::default() };
        let none = SenderList::default();
        let taxes = Project { id: "taxes".into(), title: "Taxes".into(), routes: vec![Route { from_domains: vec!["finances.example".into()], ..Route::default() }], ..Project::default() };
        let store = ProjectStore { root: PathBuf::from("."), notes: PathBuf::from("."), projects: vec![taxes], ties: Default::default(), people: Default::default() };
        let ctx = Context { projects: Some(&store), known: &none, senders: &senders, trusted_ids: &[], now: None, priority: Priority::Average, own_domains: &[], shielded: false, assessments: None, words: None, own_addresses: &[], spam: None };
        let stranger = triage(flagged("Prize <win@lottery.test>", "You won", "Claim it."), &ctx);
        assert_eq!((stranger.lane.clone(), stranger.reasons.last()), (Lane::SetAside, Some(&Reason::Spam { source: "SpamAssassin", score: None })));
        assert!(stranger.reasons.last().is_some_and(Reason::is_spam));
        // A safe sender, a domain on a list, a code, a project's route: their lanes.
        assert_eq!(triage(flagged("Jane <jane@example.org>", "Lunch", "Tomorrow?"), &ctx).lane, Lane::People);
        // Its domain on a list, nothing proving it comes from there: the screener, never spam.
        assert_eq!(triage(flagged("Ops <ops@partner.example>", "Hello", "Hi."), &ctx).lane, Lane::Screener);
        assert_eq!(triage(flagged("Shop <codes@shop.example>", "Your verification code", "Your verification code: 482913"), &ctx).lane, Lane::RightNow);
        assert_eq!(triage(flagged("Avis <avis@dgfip.finances.example>", "Avis", "Votre avis."), &ctx).lane, Lane::Project("taxes".into()));
        // A name it borrows ("Impots") is set aside before: borrowing comes first, as it did.
        assert_eq!(triage(flagged("Impots <avis@dgfip.finances.example>", "Avis", "Votre avis."), &ctx).lane, Lane::Forged);
        // Said not spam: its `$NotJunk` keyword kept in the file's name.
        let mut said = flagged("Prize <win@lottery.test>", "You won", "Claim it.");
        said.path = Some(PathBuf::from(format!("/mail/home/cur/1759400000.U7-1.sioul{}2,S{}", maildir::INFO, maildir::NOT_JUNK)));
        assert_eq!(triage(said, &ctx).lane, Lane::Screener);
    }

    /// A message citing a project's conversation enters that project only
    /// from the conversation's own people: a stranger proven as
    /// itself stays in the screener and, flagged by the provider, is set
    /// aside (no shelter); one who received the cited message enters, its
    /// provider's flag aside; one nothing proves does not. In one making, a
    /// stranger's flagged message citing a project's message stays in the
    /// review queue, while your own answer follows the project; a project's
    /// message nothing proves gives no one its people.
    #[test]
    fn a_conversation_brings_in_only_its_own_people() {
        use crate::projects::{People, Project, ProjectStore};
        let mail = |n: u32, from: &str, extra: &str| {
            let raw = format!("{extra}Received: from mail.sender.example (mail.sender.example [203.0.112.9]) by mx.provider.example with ESMTPS\r\nFrom: {from}\r\nSubject: Re: the quote\r\nMessage-ID: <c{n}@x.example>\r\nReferences: <q1@lumen.example.net>\r\n\r\nHi.\r\n");
            Card::from_bytes(raw.as_bytes()).unwrap()
        };
        let lumen = Project { id: "lumen".into(), title: "Studio Lumen".into(), ..Project::default() };
        let mut store = ProjectStore { root: PathBuf::from("."), notes: PathBuf::from("."), projects: vec![lumen], ties: Default::default(), people: Default::default() };
        store.ties.insert("q1@lumen.example.net".into(), "lumen".into());
        store.people = People::of(|id| if id == "q1@lumen.example.net" { vec!["jane@lumen.example.net".into(), "you@home.example".into()] } else { Vec::new() });
        let (none, senders, trusted) = (SenderList::default(), Senders::default(), vec!["mx.provider.example".to_string()]);
        let ctx = Context { projects: Some(&store), known: &none, senders: &senders, trusted_ids: &trusted, now: None, priority: Priority::Average, own_domains: &[], shielded: false, assessments: None, words: None, own_addresses: &[], spam: None };
        let stranger = triage(mail(1, "Mallory <mallory@else.example>", ""), &ctx);
        assert_eq!(stranger.lane, Lane::Screener, "{:?}", stranger.reasons);
        // Said beside its lane's reason, the lane's own still last: « cites a conversation of the project ».
        let cites = Reason::CitesProject { project_id: "lumen".into() };
        assert_eq!((stranger.reasons.get(1), stranger.reasons.last()), (Some(&cites), Some(&Reason::FirstMessage)), "{:?}", stranger.reasons);
        assert_eq!(crate::i18n::Translator::new("en").reason(&cites, Some(&store)), "cites a conversation of the project Studio Lumen");
        assert_eq!(crate::i18n::Translator::new("fr").reason(&cites, Some(&store)), "cite une conversation du projet Studio Lumen");
        let flagged = triage(mail(2, "Mallory <mallory@else.example>", "X-Spam-Flag: YES\r\n"), &ctx);
        assert_eq!(flagged.lane, Lane::SetAside, "no shelter: {:?}", flagged.reasons);
        assert!(flagged.reasons.contains(&cites), "set aside, said too: {:?}", flagged.reasons);
        let jane = triage(mail(3, "Jane <jane@lumen.example.net>", "X-Spam-Flag: YES\r\n"), &ctx);
        assert_eq!(jane.lane, Lane::Project("lumen".into()), "{:?}", jane.reasons);
        assert!(!jane.reasons.contains(&cites), "the project's own: nothing to say {:?}", jane.reasons);
        let failed = "Authentication-Results: mx.provider.example; spf=fail smtp.mailfrom=lumen.example.net; dkim=fail header.d=lumen.example.net\r\n";
        let unproven = triage(mail(4, "Jane <jane@lumen.example.net>", failed), &ctx);
        assert_ne!(unproven.lane, Lane::Project("lumen".into()), "{:?}", unproven.reasons);
        // In one making: the project's message, a stranger's flagged answer, yours, one nothing proves.
        let item = |raw: &str, lane: Lane, trust: Trust, reasons: Vec<Reason>| Triaged { card: Card::from_bytes(raw.as_bytes()).unwrap(), lane, trust, code: None, reasons, priority: Priority::Average, checks: None, assessment: None };
        let mut items = vec![
            item("From: Jane <jane@lumen.example.net>\r\nTo: You <you@home.example>\r\nMessage-ID: <q1@lumen.example.net>\r\nSubject: Quote\r\n\r\nx\r\n", Lane::Project("lumen".into()), Trust::Verified, Vec::new()),
            item("From: Mallory <mallory@else.example>\r\nMessage-ID: <m1@else.example>\r\nReferences: <q1@lumen.example.net>\r\nSubject: Re: Quote\r\n\r\nx\r\n", Lane::Review, Trust::Verified, Vec::new()),
            item("From: You <you@home.example>\r\nMessage-ID: <y1@home.example>\r\nIn-Reply-To: <q1@lumen.example.net>\r\nSubject: Re: Quote\r\n\r\nx\r\n", Lane::People, Trust::Verified, vec![Reason::CitesProject { project_id: "lumen".into() }, Reason::KnownPerson]),
            item("From: Jane <jane@lumen.example.net>\r\nMessage-ID: <j2@lumen.example.net>\r\nIn-Reply-To: <q1@lumen.example.net>\r\nSubject: Re: Quote\r\n\r\nx\r\n", Lane::Screener, Trust::Unverified, vec![Reason::NotAuthenticated]),
        ];
        follow_conversations(&mut items);
        assert_eq!(items.iter().map(|t| t.lane.clone()).collect::<Vec<_>>(), vec![Lane::Project("lumen".into()), Lane::Review, Lane::Project("lumen".into()), Lane::Screener]);
        assert!(matches!(items[2].reasons.as_slice(), [Reason::Project { .. }]), "followed into the project, it no longer only cites it: {:?}", items[2].reasons);
        // A project's message nothing proves is never where its people come from: its Cc stays out.
        let mut items = vec![
            item("From: Jane <jane@lumen.example.net>\r\nCc: Mallory <mallory@else.example>\r\nMessage-ID: <q2@lumen.example.net>\r\nSubject: Plans\r\n\r\nx\r\n", Lane::Project("lumen".into()), Trust::Unverified, vec![Reason::NotAuthenticated]),
            item("From: Mallory <mallory@else.example>\r\nMessage-ID: <m2@else.example>\r\nReferences: <q2@lumen.example.net>\r\nSubject: Re: Plans\r\n\r\nx\r\n", Lane::Screener, Trust::Verified, Vec::new()),
        ];
        follow_conversations(&mut items);
        assert_eq!(items[1].lane, Lane::Screener, "{:?}", items[1].reasons);
        // Proven, the same message's people are followed.
        items[0].trust = Trust::Verified;
        items[0].reasons.clear();
        follow_conversations(&mut items);
        assert_eq!(items[1].lane, Lane::Project("lumen".into()));
    }

    /// Sioul's own filter, with a table made by hand (the lottery's words
    /// weigh toward spam), does with each verdict what the matrix says: flag
    /// it or move it (the review queue, never notified), or nothing.
    #[test]
    fn the_matrix_decides_what_the_filter_does() {
        use crate::spam::{Action, Actions, Class, Filter, features, table, tokenize};
        let dir = std::env::temp_dir().join(format!("sioul-porch-spam-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("table.bin");
        let lottery = tokenize::tokens("You won the lottery", "Claim your lottery prize now");
        let mut made = table::Table {
            tokenizer: tokenize::TOKENIZER,
            features: features::FEATURES,
            dim: 2,
            minn: 3,
            maxn: 6,
            bucket: 16,
            words: lottery.words.iter().map(|w| (table::word_hash(w), 5.0)).collect(),
            buckets: vec![0.0; 16],
            weights: vec![0.0; features::N],
            means: vec![0.0; features::N],
            bias: -1.0,
            text_mean: 0.0,
            platt_a: -1.0,
            platt_b: 0.0,
            meta: table::Meta::default(),
        };
        made.sort();
        made.write(&path).unwrap();
        let card = |from: &str, subject: &str, body: &str| Card::from_bytes(format!("From: {from}\r\nSubject: {subject}\r\n\r\n{body}\r\n").as_bytes()).unwrap();
        let filter = |actions: Actions| Filter { actions, threshold_spam: 0.95, threshold_unsure: 0.5, table: path.clone() };
        let usual = filter(Actions::default());
        let spam = card("Prize <win@lottery.test>", "You won the lottery", "Claim your lottery prize now");
        let doubt = card("Club <club@garden.test>", "Lottery", "The garden fence, the tomatoes and the lottery prize");
        let calm = card("Club <club@garden.test>", "Meeting", "The garden fence and the tomatoes");
        assert_eq!(usual.class(crate::spam::score(&made, &spam, &[]).p), Class::Spam);
        assert_eq!(usual.class(crate::spam::score(&made, &doubt, &[]).p), Class::Unsure);
        assert_eq!(usual.class(crate::spam::score(&made, &calm, &[]).p), Class::Ham);
        let senders = Senders { safe: SenderList::parse("jane@example.org"), ..Senders::default() };
        let none = SenderList::default();
        let ctx = |filter| Context { projects: None, known: &none, senders: &senders, trusted_ids: &[], now: None, priority: Priority::Average, own_domains: &[], shielded: false, assessments: None, words: None, own_addresses: &[], spam: filter };
        // Until you choose: spam and doubts flagged, in the review queue, never notified; the rest in its lane.
        let t = triage(spam.clone(), &ctx(Some(&usual)));
        assert!(t.lane == Lane::Review && matches!(t.reasons.last(), Some(Reason::LearnedSpam { p }) if *p >= 0.95), "{:?} {:?}", t.lane, t.reasons);
        assert!(crate::mailnote::never(&t, true, crate::words::Words::builtin_ref()), "never notified");
        let t = triage(doubt.clone(), &ctx(Some(&usual)));
        assert!(t.lane == Lane::Review && matches!(t.reasons.last(), Some(Reason::Unsure { .. })), "{:?}", t.reasons);
        let t = triage(calm.clone(), &ctx(Some(&usual)));
        assert!(t.lane == Lane::Screener && t.reasons.iter().all(|r| r.learned().is_none()), "{:?}", t.reasons);
        // Each row as you choose it: spam to move (the review queue until it is moved), doubts left alone, ham flagged.
        let mine = filter(Actions { spam: Action::Move, unsure: Action::Nothing, ham: Action::Flag });
        let t = triage(spam.clone(), &ctx(Some(&mine)));
        assert_eq!((t.lane.clone(), mine.action(crate::spam::Verdict { p: 0.99 })), (Lane::Review, Action::Move));
        let t = triage(doubt.clone(), &ctx(Some(&mine)));
        assert!(t.lane == Lane::Screener && t.reasons.iter().all(|r| r.learned().is_none()) && !crate::mailnote::never(&t, true, crate::words::Words::builtin_ref()), "{:?}", t.reasons);
        let t = triage(calm.clone(), &ctx(Some(&mine)));
        assert!(t.lane == Lane::Review && matches!(t.reasons.last(), Some(Reason::LearnedHam { .. })), "{:?}", t.reasons);
        // Nothing done with any: not even judged; no table yet: as before.
        let idle = filter(Actions { spam: Action::Nothing, unsure: Action::Nothing, ham: Action::Nothing });
        assert!(idle.judge(&spam, &[]).is_none());
        assert_eq!(triage(spam.clone(), &ctx(Some(&idle))).reasons.len(), 2);
        let missing = Filter { table: dir.join("none.bin"), ..usual.clone() };
        assert_eq!(triage(spam.clone(), &ctx(Some(&missing))).lane, Lane::Screener);
        // Never on someone you know, nor on a code.
        let jane = triage(card("Jane <jane@example.org>", "You won the lottery", "Claim your lottery prize now"), &ctx(Some(&mine)));
        assert_eq!((jane.lane, jane.reasons.len()), (Lane::People, 2));
        let code = triage(card("Prize <win@lottery.test>", "Your verification code", "Your verification code: 482913. You won the lottery, claim your lottery prize now."), &ctx(Some(&mine)));
        assert_eq!(code.lane, Lane::RightNow);
        assert!(code.reasons.iter().all(|r| r.learned().is_none()), "{:?}", code.reasons);
        // The review queue is never counted; closing the Porch never closes it.
        let items = vec![triage(spam.clone(), &ctx(Some(&usual))), triage(calm.clone(), &ctx(Some(&usual)))];
        let summary = summarise(&items);
        assert_eq!((summary.total, summary.review, summary.screener), (1, 1, 1));
        let mut flagged = items[0].clone();
        flagged.card.account = Some("home".into());
        flagged.card.origin = Some(crate::card::ImapOrigin { validity: 7, uid: 99 });
        assert!(PorchState::newest_shown(&[flagged]).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Forged mail moved into its folder, by Sioul or on your word, stays in
    /// the Porch's Forged lane for two weeks, never told; older, it is left
    /// to Mail's folder (review of dde0aba0, B1).
    #[test]
    fn moved_forged_mail_stays_in_its_lane() {
        let root = std::env::temp_dir().join(format!("sioul-porch-forged-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let forged = crate::folders::with_forged(vec![crate::folders::folder("Usurpations", Some("."), None)], Some("Usurpations")).remove(0);
        let at = 1_791_360_000;
        let store = |uid: u32, id: &str, from: &str, stored: i64| {
            let folder = root.join(&forged.local).join("new");
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join(format!("{stored}.U3-{uid}.sioul")), format!("From: {from}\r\nMessage-ID: <{id}>\r\nSubject: Votre compte\r\n\r\nRenouvelez.\r\n")).unwrap();
        };
        store(1, "fake@web.example", "PayPal <service@web.example>", at - 60);
        store(2, "yours@example.org", "Jane <jane@example.org>", at - 60);
        store(3, "old@web.example", "PayPal <service@web.example>", at - 30 * 86_400);
        let src = Source { account: Some("home".into()), address: None, folder: root.clone(), trusted_ids: Vec::new(), priority: Priority::Average, shielded: false, words: crate::words::Words::builtin(), spam: None };
        let none = SenderList::default();
        let senders = Senders::default();
        let ctx = Context { projects: None, known: &none, senders: &senders, trusted_ids: &[], now: None, priority: Priority::Average, own_domains: &[], shielded: false, assessments: None, words: None, own_addresses: &[], spam: None };
        let mut found = forged_folder_items(&src, &ctx, std::slice::from_ref(&forged), at);
        found.sort_by_key(|t| t.card.message_id.clone());
        assert_eq!(found.iter().map(|t| t.card.message_id.clone().unwrap_or_default()).collect::<Vec<_>>(), ["fake@web.example", "yours@example.org"]);
        assert!(found.iter().all(|t| t.lane == Lane::Forged && crate::mailnote::never(t, true, crate::words::Words::builtin_ref())), "in its lane, never told");
        assert!(found[0].reasons.iter().any(|r| matches!(r, Reason::Impersonation { .. })), "its reason kept");
        assert_eq!(summarise(&found).total, 0, "never counted");
        assert!(forged_folder_items(&src, &ctx, &[crate::folders::folder("Club", Some("."), None)], at).is_empty(), "no folder for forged mail, nothing");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A message you said genuine on one device, moved into the folder for
    /// forged mail by another before your word reached it, leaves the Forged
    /// lane once your word comes: in its own lane, where its reader brings
    /// it back; "It is forged" said later puts it back in the Forged lane
    /// (review of the second build, SF3).
    #[test]
    fn your_word_come_later_takes_it_out_of_the_forged_lane() {
        use crate::spam::labels::{Entry, Source as Said};
        let root = std::env::temp_dir().join(format!("sioul-porch-forged-word-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let forged = crate::folders::with_forged(vec![crate::folders::folder("Usurpations", Some("."), None)], Some("Usurpations")).remove(0);
        let at = 1_791_360_000;
        let folder = root.join(&forged.local).join("new");
        std::fs::create_dir_all(&folder).unwrap();
        for (uid, id) in [(1, "said-genuine@web.example"), (2, "said-twice@web.example"), (3, "said-nothing@web.example")] {
            std::fs::write(folder.join(format!("{}.U3-{uid}.sioul", at - 60)), format!("From: PayPal <service@web.example>\r\nMessage-ID: <{id}>\r\nSubject: Votre compte\r\n\r\nRenouvelez.\r\n")).unwrap();
        }
        // Your words, written on another device and brought by the exchange.
        let log = crate::spam::labels::own_log(&crate::spam::labels::state(), "porch-forged-word");
        let said = |at: i64, uid: u32, id: &str, source: Said| Entry { at, account: "home-forged-word".into(), folder: "INBOX".into(), uidvalidity: 1, uid, message_id: Some(id.into()), label: source.label(), source };
        for entry in [said(at - 120, 1, "said-genuine@web.example", Said::Genuine), said(at - 120, 2, "said-twice@web.example", Said::Genuine), said(at - 30, 2, "said-twice@web.example", Said::Forged)] {
            crate::spam::labels::append_to(&log, &entry).unwrap();
        }
        crate::spam::labels::look_again();
        let src = Source { account: Some("home-forged-word".into()), address: None, folder: root.clone(), trusted_ids: Vec::new(), priority: Priority::Average, shielded: false, words: crate::words::Words::builtin(), spam: None };
        let none = SenderList::default();
        let senders = Senders::default();
        let ctx = Context { projects: None, known: &none, senders: &senders, trusted_ids: &[], now: None, priority: Priority::Average, own_domains: &[], shielded: false, assessments: None, words: None, own_addresses: &[], spam: None };
        let found = forged_folder_items(&src, &ctx, std::slice::from_ref(&forged), at);
        let _ = std::fs::remove_file(&log);
        crate::spam::labels::look_again();
        let lane_of = |id: &str| found.iter().find(|t| t.card.message_id.as_deref() == Some(id)).map(|t| t.lane.clone());
        assert!(lane_of("said-genuine@web.example").is_some_and(|lane| lane != Lane::Forged), "your word came: out of the Forged lane");
        assert_eq!(lane_of("said-twice@web.example"), Some(Lane::Forged), "then forged: back in it");
        assert_eq!(lane_of("said-nothing@web.example"), Some(Lane::Forged));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// What your filter moved into a Junk folder, on any device, waits in the
    /// review queue there until you say; then, or once marked in another mail
    /// client, it leaves it.
    #[test]
    fn what_was_moved_waits_in_junk_for_your_word() {
        use crate::spam::labels::{Entry, Label, Moved, Source as Said};
        let root = std::env::temp_dir().join(format!("sioul-porch-moved-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let junk = crate::folders::folder("Junk", Some("."), Some(crate::folders::Role::Junk));
        let store = |uid: u32, id: &str, stored: i64, flags: &str| {
            let folder = root.join(&junk.local).join(if flags.is_empty() { "new" } else { "cur" });
            std::fs::create_dir_all(&folder).unwrap();
            let name = if flags.is_empty() { format!("{stored}.U3-{uid}.sioul") } else { format!("{stored}.U3-{uid}.sioul{}2,{flags}", maildir::INFO) };
            std::fs::write(folder.join(name), format!("From: Prize <win@lottery.test>\r\nMessage-ID: <{id}>\r\nSubject: You won\r\n\r\nClaim it.\r\n")).unwrap();
        };
        let at = 1_791_360_000;
        store(1, "moved@lottery.test", at + 60, "");
        store(2, "theirs@lottery.test", at + 60, "");
        store(3, "marked@lottery.test", at + 60, &maildir::NOT_JUNK.to_string());
        store(4, "old@lottery.test", at - 10 * 86_400, "");
        let moved = |id: &str| Moved { at, account: "home".into(), folder: "INBOX".into(), uidvalidity: 1, uid: 9, message_id: Some(id.into()), class: crate::spam::Class::Spam };
        let log = vec![moved("moved@lottery.test"), moved("marked@lottery.test"), moved("old@lottery.test")];
        let src = Source { account: Some("home".into()), address: None, folder: root.clone(), trusted_ids: Vec::new(), priority: Priority::Average, shielded: false, words: crate::words::Words::builtin(), spam: None };
        let none = SenderList::default();
        let senders = Senders::default();
        let ctx = Context { projects: None, known: &none, senders: &senders, trusted_ids: &[], now: None, priority: Priority::Average, own_domains: &[], shielded: false, assessments: None, words: None, own_addresses: &[], spam: None };
        let found = moved_items(&src, &ctx, std::slice::from_ref(&junk), &log, &[]);
        // Only the one moved and still unmarked; not another's junk, not one stored before the move.
        assert_eq!(found.iter().map(|t| t.card.message_id.clone().unwrap_or_default()).collect::<Vec<_>>(), ["moved@lottery.test"]);
        assert_eq!((found[0].lane.clone(), found[0].reasons.last()), (Lane::Review, Some(&Reason::MovedToJunk)));
        assert!(found[0].reasons.contains(&Reason::LearnedSpam { p: 1.0 }) && crate::mailnote::never(&found[0], true, crate::words::Words::builtin_ref()));
        // Said, on any device, after the move: no longer waiting.
        let said = vec![Entry { at: at + 100, account: "home".into(), folder: "Junk".into(), uidvalidity: 3, uid: 1, message_id: Some("moved@lottery.test".into()), label: Label::Spam, source: Said::Junk }];
        assert!(moved_items(&src, &ctx, &[junk], &log, &said).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The address books are sealed by what they hold (review of 1a2c6a2,
    /// C2): the same cards give the same seal wherever the book sits in
    /// memory; a card added, or an address changed, another.
    #[test]
    fn a_book_is_sealed_by_what_it_holds() {
        let card = |uid: &str, email: &str| crate::contacts::Contact { uid: uid.into(), key: format!("/books/{uid}.vcf"), name: uid.into(), emails: vec![crate::contacts::Labeled { label: String::new(), value: email.into() }], ..Default::default() };
        let noa = || card("Noa", "noa@example.org");
        let first = Book::of(&[noa()], None);
        let again = std::sync::Arc::new(Book::of(&[noa()], None));
        assert_eq!(first.seal(), again.seal(), "the same cards");
        assert_ne!(first.seal(), Book::of(&[noa(), card("Jane", "jane@example.org")], None).seal(), "a card added");
        assert_ne!(first.seal(), Book::of(&[card("Noa", "noa@other.example.org")], None).seal(), "an address changed");
    }

    /// The Porch made again triages only what changed (`TRIAGED`): a message
    /// as it was gives its kept triage, the same as a new one; one whose file
    /// changed (its flags, its text rewritten in place) is triaged again, and
    /// so is one whose own inputs changed (its sender let in, a tie, your
    /// word on it, an AI's reading), and only that one (review of 1a2c6a2,
    /// C3); one with a code still valid always is, its lane moving with the
    /// clock.
    #[test]
    fn a_message_is_triaged_again_only_once_it_or_what_decides_it_changed() {
        crate::config::stand_ins_only();
        let _turn = GATHERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let root = std::env::temp_dir().join(format!("sioul-porch-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for sub in ["new", "cur", "tmp"] {
            std::fs::create_dir_all(root.join(sub)).unwrap();
        }
        let now = jiff::Timestamp::now().as_second();
        let date = jiff::Timestamp::from_second(now - 60).unwrap().strftime("%a, %d %b %Y %H:%M:%S +0000").to_string();
        let put = |uid: u32, from: &str, subject: &str, body: &str| {
            let name = format!("{}.U1-{uid}.sioul{}2,", now - 60, maildir::INFO);
            let domain = from.rsplit('@').next().unwrap().trim_end_matches('>');
            let auth = format!("Authentication-Results: mx.kept.example.org; spf=pass smtp.mailfrom={domain}; dkim=pass header.d={domain}; dmarc=pass header.from={domain}\r\n");
            std::fs::write(root.join("cur").join(name), format!("{auth}From: {from}\r\nMessage-ID: <m{uid}@kept.example.org>\r\nDate: {date}\r\nSubject: {subject}\r\n\r\n{body}\r\n")).unwrap();
        };
        put(1, "Jane <jane@kept.example.org>", "Lunch", "Lunch on Friday?");
        put(2, "News <news@letters.example.org>", "This week", "Our news of the week.");
        put(3, "Bank <no-reply@bank.example.org>", "Your code", "Your code is 482913. It is valid for 10 minutes.");
        // A shielded address, so that an AI's reading counts.
        let src = Source { account: Some("home".into()), address: Some("you@home.example.org".into()), folder: root.clone(), trusted_ids: vec!["mx.kept.example.org".into()], priority: Priority::Average, shielded: true, words: crate::words::Words::builtin(), spam: None };
        let senders = Senders::default();
        let state = PorchState::default();
        let garden = crate::projects::Project { id: "garden".into(), title: "Garden".into(), ..Default::default() };
        let mut store = ProjectStore { root: PathBuf::from("."), notes: PathBuf::from("."), projects: vec![garden], ties: Default::default(), people: Default::default() };
        let made = |known: &SenderList, store: &ProjectStore| {
            TRIAGES.with(|n| n.set(0));
            let mut items: Vec<(String, Lane, Vec<Reason>)> = gather(std::slice::from_ref(&src), Some(store), known, &senders, &state, now).into_iter().map(|t| (t.card.subject.clone(), t.lane, t.reasons)).collect();
            items.sort_by(|a, b| a.0.cmp(&b.0));
            (items, TRIAGES.with(std::cell::Cell::get))
        };
        let lane = |items: &Vec<(String, Lane, Vec<Reason>)>, subject: &str| items.iter().find(|t| t.0 == subject).map(|t| t.1.clone());
        let none = SenderList::default();
        let (first, triaged) = made(&none, &store);
        assert_eq!(triaged, 3);
        assert_eq!(lane(&first, "Your code"), Some(Lane::RightNow), "{first:?}");
        let (again, triaged) = made(&none, &store);
        assert_eq!(again, first, "kept: the same triages");
        assert_eq!(triaged, 1, "only the code, still valid");
        // Its flags changed elsewhere: renamed, triaged again.
        let read = |uid: u32| root.join("cur").join(format!("{}.U1-{uid}.sioul{}2,", now - 60, maildir::INFO));
        let news = root.join("cur").join(format!("{}.U1-2.sioul{}2,S", now - 60, maildir::INFO));
        std::fs::rename(read(2), &news).unwrap();
        assert_eq!(made(&none, &store).1, 2);
        // Its old name kept a few makings more, then no longer: only the two met, the code never (review of 1a2c6a2, C5).
        assert_eq!(TRIAGED.lock().unwrap().as_ref().map(|(_, all)| all.len()), Some(3));
        for _ in 0..CARDS_MAKINGS {
            made(&none, &store);
        }
        assert_eq!(TRIAGED.lock().unwrap().as_ref().map(|(_, all)| all.len()), Some(2));
        // Rewritten in place, its name, size and time kept (`sioul verify
        // --again`): another file, triaged again (review of 1a2c6a2, C6).
        let lunch = read(1);
        let before = std::fs::metadata(&lunch).unwrap();
        let aside = root.join("tmp").join("lunch");
        std::fs::write(&aside, std::fs::read_to_string(&lunch).unwrap().replace("Friday", "Monday")).unwrap();
        std::fs::File::options().write(true).open(&aside).unwrap().set_modified(before.modified().unwrap()).unwrap();
        std::fs::rename(&aside, &lunch).unwrap();
        let after = std::fs::metadata(&lunch).unwrap();
        assert_eq!((after.len(), after.modified().unwrap()), (before.len(), before.modified().unwrap()));
        assert_eq!(made(&none, &store).1, 2, "the message rewritten, and the code");
        // Jane let in through the screener: her message triaged again, where it now belongs; the others kept.
        let jane = SenderList::parse("jane@kept.example.org");
        let (after, triaged) = made(&jane, &store);
        assert_eq!(triaged, 2, "hers, and the code");
        assert_ne!(lane(&after, "Lunch"), lane(&first, "Lunch"), "{after:?}");
        // The news tied to a project: that message alone triaged again, into it.
        store.ties.insert("m2@kept.example.org".into(), "garden".into());
        let (tied, triaged) = made(&jane, &store);
        assert_eq!(triaged, 2, "the news, and the code");
        assert_eq!(lane(&tied, "This week"), Some(Lane::Project("garden".into())), "{tied:?}");
        // Your word on Jane's message, from another device: hers alone.
        let log = crate::spam::labels::own_log(&crate::spam::labels::state(), "porch-kept");
        let said = crate::spam::labels::Entry { at: now, account: "home".into(), folder: "INBOX".into(), uidvalidity: 1, uid: 1, message_id: Some("m1@kept.example.org".into()), label: crate::spam::labels::Label::Ham, source: crate::spam::labels::Source::NotSpam };
        crate::spam::labels::append_to(&log, &said).unwrap();
        // The logs' folder is looked at again after two seconds at most (`spam::labels::kept`).
        std::thread::sleep(std::time::Duration::from_millis(2100));
        assert_eq!(made(&jane, &store).1, 2, "Jane's, and the code");
        // An AI's reading of the news, hostile: that message alone, set aside.
        let card = Card { account: Some("home".into()), ..maildir::read_one(&news).unwrap() };
        let hostile = crate::shield::Assessment { tone: crate::shield::Tone::Hostile, by_ai: true, ..Default::default() };
        let readings = crate::shield::AiCache { messages: [(crate::shield::ai_key(&card).unwrap(), hostile)].into_iter().collect(), ..Default::default() };
        readings.save("porch-kept").unwrap();
        let (read_by_ai, triaged) = made(&jane, &store);
        assert_eq!(triaged, 2, "the news, and the code");
        assert_eq!(lane(&read_by_ai, "This week"), Some(Lane::Hostile), "{read_by_ai:?}");
        let _ = std::fs::remove_file(crate::shield::AiCache::path("porch-kept"));
        let _ = std::fs::remove_file(&log);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The tests that make the Porch and count what it read or triaged take
    /// turns: the triages and the cards kept are the process's (`TRIAGED`, `CARDS`).
    static GATHERS: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// A message's file read and parsed once while it stays (`CARDS`): the
    /// Porch made again with nothing changed parses none and is the same,
    /// card for card; a message whose flags changed (renamed), or rewritten
    /// in its place at the same size and time, is read again; one written a
    /// moment ago is read again at each making until it has settled; a card
    /// is kept while one of the last makings read its file.
    #[test]
    fn the_porch_parses_an_unchanged_message_once() {
        crate::config::stand_ins_only();
        let _turn = GATHERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let root = std::env::temp_dir().join(format!("sioul-porch-cards-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for sub in ["new", "cur", "tmp"] {
            std::fs::create_dir_all(root.join(sub)).unwrap();
        }
        let now = jiff::Timestamp::now().as_second();
        let date = jiff::Timestamp::from_second(now - 60).unwrap().strftime("%a, %d %b %Y %H:%M:%S +0000").to_string();
        let name = |uid: u32, flags: &str| format!("{}.U1-{uid}.sioul{}2,{flags}", now - 60, maildir::INFO);
        let text = |uid: u32, from: &str, subject: &str, body: &str| format!("From: {from}\r\nMessage-ID: <c{uid}@cards.example.org>\r\nDate: {date}\r\nSubject: {subject}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n{body}\r\n");
        std::fs::write(root.join("cur").join(name(1, "")), text(1, "Jane <jane@cards.example.org>", "Lunch", "Lunch on Friday? =C3=80 bient=C3=B4t")).unwrap();
        std::fs::write(root.join("cur").join(name(2, "")), text(2, "News <news@letters.example.org>", "This week", "Our news of the week.")).unwrap();
        std::fs::write(root.join("cur").join(name(3, "")), text(3, "Bank <no-reply@bank.example.org>", "Your code", "Your code is 482913. It is valid for 10 minutes.")).unwrap();
        let src = Source { account: Some("home".into()), address: Some("you@home.example.org".into()), folder: root.clone(), trusted_ids: Vec::new(), priority: Priority::Average, shielded: false, words: crate::words::Words::builtin(), spam: None };
        let (senders, state, known) = (Senders::default(), PorchState::default(), SenderList::default());
        let made = || {
            maildir::parses_reset();
            let mut shown: Vec<String> = gather(std::slice::from_ref(&src), None, &known, &senders, &state, now).iter().map(|t| format!("{t:?}")).collect();
            shown.sort();
            (shown, maildir::parses())
        };
        let (first, parsed) = made();
        assert_eq!((first.len(), parsed), (3, 3));
        assert!(first.iter().any(|t| t.contains("bientôt")), "{first:?}");
        assert_eq!(made().1, 3, "written a moment ago: read again");
        std::thread::sleep(CARD_SETTLES + std::time::Duration::from_millis(100));
        let (settled, parsed) = made();
        assert_eq!((parsed, &settled), (3, &first), "settled: read once more, then kept");
        let (again, parsed) = made();
        assert_eq!(parsed, 0, "nothing changed: none parsed");
        assert_eq!(again, first, "the same Porch, card for card");
        // The news read elsewhere: its file renamed, read again; the others kept.
        std::fs::rename(root.join("cur").join(name(2, "")), root.join("cur").join(name(2, "S"))).unwrap();
        assert_eq!(made().1, 1);
        // Jane's rewritten in its place, its name, size and time kept: read again.
        let lunch = root.join("cur").join(name(1, ""));
        let before = std::fs::metadata(&lunch).unwrap();
        let aside = root.join("tmp").join("lunch");
        std::fs::write(&aside, std::fs::read_to_string(&lunch).unwrap().replace("Friday", "Monday")).unwrap();
        std::fs::File::options().write(true).open(&aside).unwrap().set_modified(before.modified().unwrap()).unwrap();
        std::fs::rename(&aside, &lunch).unwrap();
        let (changed, parsed) = made();
        assert_eq!(parsed, 2, "Jane's, and the news still a moment old");
        assert!(changed.iter().any(|t| t.contains("Monday")) && !changed.iter().any(|t| t.contains("Friday")), "{changed:?}");
        // Kept while one of the last makings read the file: the news's old name goes.
        std::thread::sleep(CARD_SETTLES + std::time::Duration::from_millis(100));
        for _ in 0..CARDS_MAKINGS {
            made();
        }
        assert_eq!(made().1, 0);
        assert_eq!(CARDS.lock().unwrap().as_ref().map(|k| k.cards.len()), Some(3), "the three files there now");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A look at the mail makes the Porch (its state: what you closed it on)
    /// then the money lines (every message kept, a state of none): the two
    /// meet different messages, those you closed the Porch on (the money lines
    /// alone) and those older than the first fortnight (the Porch alone), and
    /// neither takes the other's triages out (`TRIAGED`, kept while one of the
    /// last makings met them): a Porch making, then a money lines' making,
    /// then a Porch making triage nothing again, and the Porch is the same.
    #[test]
    fn the_porch_and_the_money_lines_keep_each_other_s_triages() {
        crate::config::stand_ins_only();
        let _turn = GATHERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let root = std::env::temp_dir().join(format!("sioul-porch-two-makings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for sub in ["new", "cur", "tmp"] {
            std::fs::create_dir_all(root.join(sub)).unwrap();
        }
        let now = jiff::Timestamp::now().as_second();
        let put = |uid: u32, days: i64, subject: &str| {
            let date = jiff::Timestamp::from_second(now - days * 86_400 - 60).unwrap().strftime("%a, %d %b %Y %H:%M:%S +0000").to_string();
            let name = format!("{}.U1-{uid}.sioul{}2,S", now - days * 86_400 - 60, maildir::INFO);
            std::fs::write(root.join("cur").join(name), format!("From: Jane <jane@two.example.org>\r\nMessage-ID: <t{uid}@two.example.org>\r\nDate: {date}\r\nSubject: {subject}\r\n\r\nAbout {subject}.\r\n")).unwrap();
        };
        // Closed on up to the second: the first two are the money lines' alone; the fourth, a month old, the Porch's alone.
        put(1, 2, "Closed on, first");
        put(2, 1, "Closed on, second");
        put(3, 0, "Waiting");
        put(4, 30, "Waiting a month");
        let src = Source { account: Some("home".into()), address: Some("you@home.example.org".into()), folder: root.clone(), trusted_ids: Vec::new(), priority: Priority::Average, shielded: false, words: crate::words::Words::builtin(), spam: None };
        let (senders, known) = (Senders::default(), SenderList::default());
        let closed = PorchState { done: [("home".to_string(), crate::card::ImapOrigin { validity: 1, uid: 2 })].into_iter().collect(), ..PorchState::default() };
        let all_kept = PorchState::default();
        let made = |state: &PorchState| {
            TRIAGES.with(|n| n.set(0));
            let mut shown: Vec<String> = gather(std::slice::from_ref(&src), None, &known, &senders, state, now).iter().map(|t| format!("{t:?}")).collect();
            shown.sort();
            (shown, TRIAGES.with(std::cell::Cell::get))
        };
        let (porch, triaged) = made(&closed);
        assert_eq!((porch.len(), triaged), (2, 2), "the Porch: the waiting one and the month-old one");
        let (lines, triaged) = made(&all_kept);
        assert_eq!((lines.len(), triaged), (3, 2), "the money lines: the two closed on triaged, the waiting one kept");
        let (again, triaged) = made(&closed);
        assert_eq!(triaged, 0, "the Porch again: nothing triaged anew");
        assert_eq!(again, porch, "the same Porch");
        let (lines_again, triaged) = made(&all_kept);
        assert_eq!((triaged, &lines_again), (0, &lines), "the money lines again: nothing anew, the same");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The cards kept nowhere read at once on the pool (`cards_read_at_once`,
    /// the perf plan's change 1): the same Porch as one after the other,
    /// card for card and in the same order, over 200 messages of varied
    /// sizes, one not settled yet and one that does not parse; the next
    /// making reads again only the one that does not parse once every file
    /// settled, as one after the other does.
    #[test]
    fn the_cards_read_at_once_make_the_same_porch_as_one_after_the_other() {
        crate::config::stand_ins_only();
        let _turn = GATHERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let root = std::env::temp_dir().join(format!("sioul-porch-at-once-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for sub in ["new", "cur", "tmp"] {
            std::fs::create_dir_all(root.join(sub)).unwrap();
        }
        let now = jiff::Timestamp::now().as_second();
        let message = |uid: usize, minutes: i64| {
            let date = jiff::Timestamp::from_second(now - minutes * 60).unwrap().strftime("%a, %d %b %Y %H:%M:%S +0000").to_string();
            let body = format!("Line {uid} of the garden's notes. ").repeat(1 + (uid * 37) % 400);
            format!("From: Sender {uid} <s{uid}@at-once.example.org>\r\nTo: you@home.example.org\r\nMessage-ID: <m{uid}@at-once.example.org>\r\nDate: {date}\r\nSubject: Note {uid}\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{body}\r\n")
        };
        for uid in 1..=198 {
            let sub = if uid % 3 == 0 { "new" } else { "cur" };
            let flags = if sub == "cur" { format!("{}2,S", maildir::INFO) } else { String::new() };
            // Some share a minute: the order among them is the listing's.
            std::fs::write(root.join(sub).join(format!("{}.U1-{uid}.sioul{flags}", now - 600)), message(uid, (uid as i64) / 4)).unwrap();
        }
        std::fs::write(root.join("cur").join(format!("{}.U1-199.sioul{}2,S", now - 600, maildir::INFO)), b"").unwrap();
        std::thread::sleep(CARD_SETTLES + std::time::Duration::from_millis(100));
        // Written just now: not settled, never kept.
        std::fs::write(root.join("new").join(format!("{now}.U1-200.sioul")), message(200, 0)).unwrap();
        let src = Source { account: Some("home".into()), address: Some("you@home.example.org".into()), folder: root.clone(), trusted_ids: Vec::new(), priority: Priority::Average, shielded: false, words: crate::words::Words::builtin(), spam: None };
        let (senders, known, state) = (Senders::default(), SenderList::default(), PorchState::default());
        let forget_cards = || {
            if let Some(k) = CARDS.lock().unwrap().as_mut() {
                k.cards.clear();
                k.bytes = 0;
            }
        };
        let made = |at_once: bool| {
            maildir::parses_reset();
            let (items, times) = gather_timed_as(std::slice::from_ref(&src), None, &known, &senders, &state, now, at_once);
            (items.iter().map(|t| format!("{t:?}")).collect::<Vec<String>>(), times, maildir::parses())
        };
        forget_cards();
        let (one_by_one, serial, parsed) = made(false);
        forget_cards();
        let (at_once, parallel, parsed_at_once) = made(true);
        assert_eq!(at_once, one_by_one, "the same Porch, card for card, in the same order");
        assert!(one_by_one.len() >= 198, "{}", one_by_one.len());
        assert_eq!((parallel.messages, parallel.cards_read), (serial.messages, serial.cards_read), "{parallel:?} {serial:?}");
        assert_eq!((parallel.messages, parallel.cards_read, parsed_at_once), (200, 200, parsed), "every card read and counted once");
        // The next making: the file not settled is read again, and the one that does not
        // parse (no card to keep, as one after the other); once the first settled, that one alone.
        let (again, times, parsed) = made(true);
        assert_eq!(again, at_once);
        assert!(times.cards_read <= 2 && parsed <= 2, "{times:?} {parsed}");
        std::thread::sleep(CARD_SETTLES + std::time::Duration::from_millis(100));
        made(true);
        let (settled, times, parsed) = made(true);
        assert_eq!(settled, at_once);
        assert_eq!((times.cards_read, parsed), (1, 1), "every card kept: only the file that does not parse is read");
        forget_cards();
        let (_, serial_kept, _) = made(false);
        made(false);
        let (_, serial_again, serial_parsed) = made(false);
        assert_eq!((serial_kept.cards_read, serial_again.cards_read, serial_parsed), (200, 1, 1), "one after the other alike");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Review 44, R44-2: on a sealed profile, the cards read at once ask the
    /// disk no more than one after the other: both read in the making's pass
    /// (`cards_read_at_once`'s `pass.read`), the folder's list and the way to
    /// it asked once, not about three `stat`s a card (two for the list, one
    /// for the way), which reads without the pass cost at a start with 491 cards.
    #[test]
    fn the_cards_read_at_once_ask_the_disk_no_more_than_one_after_the_other() {
        crate::config::stand_ins_only();
        let _turn = GATHERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let base = std::env::temp_dir().join(format!("sioul-porch-at-once-sealed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let store = std::sync::Arc::new(crate::sealed::Store::create(&crate::sealed::Folders::under(&base), &crate::sealed::RootKey::test(), crate::sealed::Options::default()).unwrap());
        let mounted = crate::sealed::files::mount(store.clone());
        let root = base.join("data").join("mail").join("home");
        for sub in ["new", "cur", "tmp"] {
            crate::files::create_dir_all(root.join(sub)).unwrap();
        }
        let now = jiff::Timestamp::now().as_second();
        let cards = 60;
        for uid in 1..=cards {
            let date = jiff::Timestamp::from_second(now - uid as i64 * 60).unwrap().strftime("%a, %d %b %Y %H:%M:%S +0000").to_string();
            let text = format!("From: Sender {uid} <s{uid}@sealed.example.org>\r\nTo: you@home.example.org\r\nMessage-ID: <m{uid}@sealed.example.org>\r\nDate: {date}\r\nSubject: Note {uid}\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nLine {uid}.\r\n");
            crate::files::write(root.join("cur").join(format!("{}.U1-{uid}.sioul{}2,S", now - 600, maildir::INFO)), text).unwrap();
        }
        let src = Source { account: Some("home".into()), address: Some("you@home.example.org".into()), folder: root.clone(), trusted_ids: Vec::new(), priority: Priority::Average, shielded: false, words: crate::words::Words::builtin(), spam: None };
        let (senders, known, state) = (Senders::default(), SenderList::default(), PorchState::default());
        let asked = |at_once: bool| {
            if let Some(k) = CARDS.lock().unwrap().as_mut() {
                k.cards.clear();
                k.bytes = 0;
            }
            let _ = store.asks_counted();
            let (items, times) = gather_timed_as(std::slice::from_ref(&src), None, &known, &senders, &state, now, at_once);
            (items.iter().map(|t| format!("{t:?}")).collect::<Vec<String>>(), times.cards_read, store.asks_counted())
        };
        let (one_by_one, read, serial) = asked(false);
        let (at_once, read_at_once, parallel) = asked(true);
        assert_eq!(at_once, one_by_one, "the same Porch");
        assert_eq!((read, read_at_once), (cards, cards), "every card read in both makings");
        // The pool's threads may each find the list not yet looked at in the pass: a look or two each, never one a card.
        // Relative to the serial making alone (review 46, R46-8: an absolute « fewer than the cards »
        // could fail in a close race on a machine of thirty cores or more). Without the pass, about
        // three stats a card: past this bound on any machine of fewer than sixty cores.
        let racing = 3 * crate::pool::bound() as u64;
        assert!(parallel.0 <= serial.0 + racing, "at once: {parallel:?} stats; one after the other: {serial:?}");
        drop(mounted);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Review 44, R44-7: a message file gone between the folder's listing and
    /// its reading at once is no card and no parse (`maildir::parses`, which
    /// the tests of every crate count), as one after the other; one that was
    /// read and does not parse still counts, as before.
    #[test]
    fn a_card_gone_between_the_listing_and_the_reading_is_no_parse() {
        crate::config::stand_ins_only();
        let _turn = GATHERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let root = std::env::temp_dir().join(format!("sioul-porch-gone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let now = jiff::Timestamp::now().as_second();
        for uid in 1..=8 {
            let date = jiff::Timestamp::from_second(now - uid * 60).unwrap().strftime("%a, %d %b %Y %H:%M:%S +0000").to_string();
            let text = format!("From: Sender {uid} <s{uid}@gone.example.org>\r\nTo: you@home.example.org\r\nMessage-ID: <g{uid}@gone.example.org>\r\nDate: {date}\r\nSubject: Note {uid}\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nLine {uid}.\r\n");
            std::fs::write(root.join(format!("{}.U1-{uid}.sioul{}2,S", now - 600, maildir::INFO)), text).unwrap();
        }
        let empty = root.join(format!("{}.U1-9.sioul{}2,S", now - 600, maildir::INFO));
        std::fs::write(&empty, b"").unwrap();
        let pass = crate::files::Pass::new();
        let mut listed: Vec<(PathBuf, crate::files::Metadata, FileKey)> = pass
            .read_dir(&root)
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| {
                let path = entry.path();
                let meta = entry.metadata().unwrap();
                let key = file_key(&path, &meta);
                (path, meta, key)
            })
            .collect();
        listed.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(listed.len(), 9);
        // Gone after the listing: the third one.
        let gone = listed.iter().position(|(path, _, _)| path.to_string_lossy().contains(".U1-3.")).unwrap();
        std::fs::remove_file(&listed[gone].0).unwrap();
        maildir::parses_reset();
        let found = cards_read_at_once(&listed, &None, cards_making(), &pass);
        assert_eq!(found.len(), 9, "every file listed has its place");
        assert!(found.get(&gone).is_some_and(Option::is_none), "the file gone: no card");
        let not_parsed = listed.iter().position(|(path, _, _)| *path == empty).unwrap();
        assert!(found.get(&not_parsed).is_some_and(Option::is_none), "the empty file: no card");
        assert_eq!(found.values().filter(|card| card.is_some()).count(), 7);
        assert_eq!(maildir::parses(), 8, "seven cards and the empty file parsed; the file gone not counted");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The cards kept weigh at most their limit (`cards_bytes`): past it,
    /// those no later making read go first, then all of them; the Porch is
    /// the same, card for card, whatever was dropped and read again.
    #[test]
    fn the_cards_kept_stay_within_their_weight() {
        crate::config::stand_ins_only();
        let _turn = GATHERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let root = std::env::temp_dir().join(format!("sioul-porch-cards-weight-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for sub in ["new", "cur", "tmp"] {
            std::fs::create_dir_all(root.join(sub)).unwrap();
        }
        let now = jiff::Timestamp::now().as_second();
        let date = jiff::Timestamp::from_second(now - 60).unwrap().strftime("%a, %d %b %Y %H:%M:%S +0000").to_string();
        for uid in 1..=6 {
            let name = format!("{}.U1-{uid}.sioul{}2,S", now - 60, maildir::INFO);
            let body = format!("Notes from the garden, part {uid}. ").repeat(100);
            std::fs::write(root.join("cur").join(name), format!("From: Jane <jane@weight.example.org>\r\nMessage-ID: <w{uid}@weight.example.org>\r\nDate: {date}\r\nSubject: Garden {uid}\r\n\r\n{body}\r\n")).unwrap();
        }
        let src = Source { account: Some("home".into()), address: Some("you@home.example.org".into()), folder: root.clone(), trusted_ids: Vec::new(), priority: Priority::Average, shielded: false, words: crate::words::Words::builtin(), spam: None };
        let (senders, known, state) = (Senders::default(), SenderList::default(), PorchState::default());
        let made = || {
            maildir::parses_reset();
            let mut shown: Vec<String> = gather(std::slice::from_ref(&src), None, &known, &senders, &state, now).iter().map(|t| format!("{t:?}")).collect();
            shown.sort();
            (shown, maildir::parses())
        };
        let weight = || CARDS.lock().unwrap().as_ref().map_or(0, |k| k.bytes);
        let kept = || CARDS.lock().unwrap().as_ref().map_or(0, |k| k.cards.len());
        std::thread::sleep(CARD_SETTLES + std::time::Duration::from_millis(100));
        if let Some(k) = CARDS.lock().unwrap().as_mut() {
            k.cards.clear();
            k.bytes = 0;
        }
        let (whole, parsed) = made();
        assert_eq!((whole.len(), parsed, kept()), (6, 6, 6), "every card kept under the usual weight");
        let one = weight() / 6;
        assert!(one > 3_000, "a card weighs its text: {one}");
        // The memory line's count (`kept_weight`) says the same cards, and the triages made with them.
        let counted = kept_weight();
        assert_eq!((counted.cards, counted.card_bytes), (6, weight()), "{counted:?}");
        assert!(counted.triages >= 6 && counted.triage_bytes >= counted.triages * std::mem::size_of::<(FileKey, Verdict)>(), "{counted:?}");
        assert_eq!(made().1, 0, "kept");
        // Room for four and a half cards: past the fourth, this making's own are over the limit, all go.
        let limit = one * 9 / 2;
        CARDS_BYTES_HERE.with(|n| n.set(limit));
        if let Some(k) = CARDS.lock().unwrap().as_mut() {
            k.cards.clear();
            k.bytes = 0;
        }
        for _ in 0..3 {
            let (shown, parsed) = made();
            assert_eq!(shown, whole, "the same Porch, card for card");
            assert!(parsed > 0, "some cards read again");
            assert!(weight() <= limit, "within the weight: {} of {limit}", weight());
        }
        CARDS_BYTES_HERE.with(|n| n.set(0));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Over its weight, the cards kept lose first those no later making read,
    /// then, still over, all of them.
    #[test]
    fn over_their_weight_the_cards_no_later_making_read_go_first() {
        let card = Card::from_bytes(b"From: a@example.org\r\nSubject: A card\r\n\r\nIts text.\r\n").unwrap();
        let key = |n: u64| (PathBuf::from(format!("cur/{n}")), n, 0u128, n, 0i128);
        let mut kept = CardsKept::new(None, 2);
        for (n, read) in [(1, 1), (2, 1), (3, 2), (4, 2)] {
            kept.cards.insert(key(n), (card.clone(), read, 10));
        }
        kept.bytes = 40;
        kept.fit(2, 40);
        assert_eq!(kept.cards.len(), 4, "within the weight: all kept");
        kept.fit(2, 25);
        assert_eq!((kept.cards.len(), kept.bytes), (2, 20), "those of the earlier making went");
        assert!(kept.cards.values().all(|(_, read, _)| *read == 2));
        kept.fit(2, 15);
        assert_eq!((kept.cards.len(), kept.bytes), (0, 0), "still over: all went");
        assert!(card_weight(&card) > 256);
    }

    /// What the Porch's triage costs on a large mailbox, made anew then kept
    /// (`TRIAGED`), then with what decides one message or one sender
    /// changing: each Maildir under `SIOUL_PORCH_BENCH` (a demo profile's
    /// mail made with `make-demo.py --bulk 20000`, its inboxes, shielded so
    /// that an AI's reading counts) gathered, the CPU time of each making
    /// (Linux's `schedstat`). Ignored: run it with stand-in folders and
    /// `SIOUL_PORCH_BENCH=<profile>/data/sioul/mail cargo test --release -p sioul-core porch_triage_bench -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn porch_triage_bench() {
        let Some(base) = std::env::var_os("SIOUL_PORCH_BENCH").map(PathBuf::from) else { return };
        crate::config::stand_ins_only();
        let _turn = GATHERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let cpu_ns = || std::fs::read_to_string("/proc/thread-self/schedstat").ok().and_then(|t| t.split_whitespace().next().and_then(|n| n.parse::<u64>().ok())).unwrap_or(0);
        let sources: Vec<Source> = std::fs::read_dir(&base)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.path().join("cur").is_dir())
            .map(|e| Source { account: Some(e.file_name().to_string_lossy().into()), address: None, folder: e.path(), trusted_ids: Vec::new(), priority: Priority::Average, shielded: true, words: crate::words::Words::builtin(), spam: None })
            .collect();
        let state = PorchState::default();
        let now = jiff::Timestamp::now().as_second();
        let bench = crate::projects::Project { id: "bench".into(), title: "Bench".into(), ..Default::default() };
        let mut store = ProjectStore { root: PathBuf::from("."), notes: PathBuf::from("."), projects: vec![bench], ties: Default::default(), people: Default::default() };
        let (mut known, mut senders) = (SenderList::default(), Senders::default());
        let run = |what: &str, store: &ProjectStore, known: &SenderList, senders: &Senders| {
            let (cpu, wall) = (cpu_ns(), std::time::Instant::now());
            TRIAGES.with(|n| n.set(0));
            let items = gather(&sources, Some(store), known, senders, &state, now);
            println!("porch: {what}: {} messages, {} triaged, {:.0} ms of CPU, {:.0} ms", items.len(), TRIAGES.with(std::cell::Cell::get), (cpu_ns() - cpu) as f64 / 1e6, wall.elapsed().as_secs_f64() * 1e3);
            items
        };
        // The cards read one after the other, then at once (the perf plan's change 1): the same,
        // and at once in less time where the pool has more than one thread (a bench: a bound of time).
        let forget_cards = || {
            if let Some(k) = CARDS.lock().unwrap().as_mut() {
                k.cards.clear();
                k.bytes = 0;
            }
        };
        let cards_in = |at_once: bool| {
            forget_cards();
            let (items, times) = gather_timed_as(&sources, Some(&store), &known, &senders, &state, now, at_once);
            println!("porch: {} cards read {} in {} ms", times.cards_read, if at_once { "at once" } else { "one after the other" }, times.read.as_millis());
            (items.len(), times.read)
        };
        let (serial, at_once) = (cards_in(false), cards_in(true));
        assert_eq!(serial.0, at_once.0);
        if crate::pool::bound() > 2 && serial.1 > std::time::Duration::from_millis(50) {
            assert!(at_once.1 < serial.1, "at once {:?}, one after the other {:?}", at_once.1, serial.1);
        }
        // Made anew below: nothing kept from the two makings above.
        forget_cards();
        *TRIAGED.lock().unwrap() = None;
        let items = run("made anew", &store, &known, &senders);
        run("kept", &store, &known, &senders);
        run("kept again", &store, &known, &senders);
        // What the cards kept hold (`CARDS`), counted from their strings (about: allocations rounded).
        if let Some(kept) = CARDS.lock().unwrap().as_ref() {
            println!("porch: {} cards kept, about {:.1} MB (`card_weight`)", kept.cards.len(), kept.bytes as f64 / 1e6);
        }
        let flagged = items.iter().filter(|t| trust::read_spam_verdict(&t.card.headers).is_some_and(|s| s.flagged)).count();
        println!("porch: {flagged} messages your provider calls spam");
        let Some(one) = items.iter().find(|t| t.card.message_id.is_some() && t.card.from_address.is_some() && t.code.is_none()) else { return };
        let (id, from) = (crate::threads::ids_of(&one.card)[0].clone(), one.card.from_address.clone().unwrap_or_default());
        store.ties.insert(id.clone(), "bench".into());
        run("one message tied", &store, &known, &senders);
        let log = crate::spam::labels::own_log(&crate::spam::labels::state(), "porch-bench");
        let said = crate::spam::labels::Entry { at: now, account: one.card.account.clone().unwrap_or_default(), folder: "INBOX".into(), uidvalidity: 1, uid: 1, message_id: Some(id), label: crate::spam::labels::Label::Ham, source: crate::spam::labels::Source::NotSpam };
        crate::spam::labels::append_to(&log, &said).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(2100));
        run("a label line on one message", &store, &known, &senders);
        let reading = crate::shield::Assessment { tone: crate::shield::Tone::Rude, by_ai: true, ..Default::default() };
        crate::shield::AiCache { messages: [(crate::shield::ai_key(&one.card).unwrap(), reading)].into_iter().collect(), ..Default::default() }.save("porch-bench").unwrap();
        run("an AI reading of one message", &store, &known, &senders);
        known = SenderList::parse(&from);
        run("one sender let in", &store, &known, &senders);
        let contact = crate::contacts::Contact { uid: "bench-1".into(), name: "Bench".into(), emails: vec![crate::contacts::Labeled { label: String::new(), value: from.clone() }], ..Default::default() };
        senders = Senders { contacts: std::sync::Arc::new(Book::of(&[contact], None)), ..Senders::default() };
        run("one sender added to the address books", &store, &known, &senders);
        crate::spam::vouched::forget();
        run("the dealings gathered again", &store, &known, &senders);
        let _ = std::fs::remove_file(crate::shield::AiCache::path("porch-bench"));
        let _ = std::fs::remove_file(&log);
    }

    /// Mail failing SPF and DKIM is not authenticated: its sender counts as
    /// nobody you know, whoever the address it shows.
    /// One source of your own domains for every caller (review of 01ca9df, 2):
    /// the configuration's (`Config::own_domains`, for Mail and the mailbox)
    /// are the Porch's own, every account but a portal, less the providers
    /// millions share.
    #[test]
    fn your_own_domains_are_the_porch_s_everywhere() {
        let config: crate::config::Config = toml::from_str("[[account]]\nid = \"work\"\nkind = \"imap\"\naddress = \"noa@studio.example\"\nhost = \"imap.example.org\"\n\n[[account]]\nid = \"home\"\nkind = \"imap\"\naddress = \"you@gmail.com\"\nhost = \"imap.gmail.com\"\n").unwrap();
        assert_eq!(config.own_domains(), own_domains(&config.mail_sources()));
        assert_eq!(config.own_domains(), ["studio.example"], "a provider millions share is nobody's own");
    }

    #[test]
    fn unauthenticated_mail_is_a_strangers() {
        use crate::projects::{Project, ProjectStore, Route};
        let senders = Senders { safe: SenderList::parse("jane@example.org"), blocked: SenderList::parse("pest@example.org"), ..Senders::default() };
        let none = SenderList::default();
        let ids = ["mx.provider.example".to_string()];
        let by_sender = Project { id: "jane".into(), title: "With Jane".into(), routes: vec![Route { from_addresses: vec!["jane@example.org".into()], ..Route::default() }], ..Project::default() };
        let by_subject = Project { id: "trip".into(), title: "The trip".into(), routes: vec![Route { subject_contains: vec!["the trip".into()], ..Route::default() }], ..Project::default() };
        let store = ProjectStore { root: PathBuf::from("."), notes: PathBuf::from("."), projects: vec![by_sender, by_subject], ties: Default::default(), people: Default::default() };
        let ctx = Context { projects: None, known: &none, senders: &senders, trusted_ids: &ids, now: None, priority: Priority::Average, own_domains: &[], shielded: false, assessments: None, words: None, own_addresses: &[], spam: None };
        let mail = |from: &str, results: &str, above: &str, subject: &str| {
            let raw = format!("{above}Authentication-Results: mx.provider.example; {results}\r\nFrom: {from}\r\nSubject: {subject}\r\n\r\n{subject}?\r\n");
            Card::from_bytes(raw.as_bytes()).unwrap()
        };
        let failed = "spf=fail smtp.mailfrom=example.org; dkim=fail header.d=example.org";
        // A safe contact's address, SPF and DKIM failing: the screener, with why; nothing to let in.
        let t = triage(mail("Jane <jane@example.org>", failed, "", "Lunch"), &ctx);
        assert_eq!(t.lane, Lane::Screener);
        assert!(t.reasons.contains(&Reason::NotAuthenticated) && !t.reasons.contains(&Reason::FirstMessage), "{:?}", t.reasons);
        // Spam's to judge: your provider's flag sets it aside.
        let flagged = "X-Spam-Flag: YES\r\nReceived: from mail.sender.example (mail.sender.example [203.0.112.9]) by mx.provider.example with ESMTPS\r\n";
        assert_eq!(triage(mail("Jane <jane@example.org>", failed, flagged, "Lunch"), &ctx).lane, Lane::SetAside);
        assert_eq!(triage(mail("Jane <jane@example.org>", "spf=pass smtp.mailfrom=example.org; dkim=fail header.d=example.org", flagged, "Lunch"), &ctx).lane, Lane::People, "known, so protected");
        // ARC passing on a chain your provider sealed before it received the message (forwarded
        // inside it): authenticated, known; its arrival seal alone, or anyone else's seal under it:
        // not (review of 01ca9df, 1: Gmail and Microsoft seal every message as it arrives).
        let arc = |below: &str| format!("ARC-Seal: i=2; a=rsa-sha256; cv=pass; d=provider.example; s=arc; b=AbC=\r\nARC-Seal: i=1; a=rsa-sha256; cv=none; d={below}; s=arc; b=AbC=\r\n");
        let arrival = "ARC-Seal: i=1; a=rsa-sha256; cv=none; d=provider.example; s=arc; b=AbC=\r\n";
        let arc_pass = format!("{failed}; arc=pass");
        assert_eq!(triage(mail("Jane <jane@example.org>", &arc_pass, &arc("provider.example"), "Lunch"), &ctx).lane, Lane::People);
        assert_eq!(triage(mail("Jane <jane@example.org>", &arc_pass, &arc("relay.example"), "Lunch"), &ctx).lane, Lane::Screener);
        assert_eq!(triage(mail("Jane <jane@example.org>", &arc_pass, arrival, "Lunch"), &ctx).lane, Lane::Screener, "the arrival seal alone vouches for nothing");
        // DKIM passing alone, nothing published ("none"), a softfail: known, as before.
        assert_eq!(triage(mail("Jane <jane@example.org>", "spf=fail smtp.mailfrom=example.org; dkim=pass header.d=example.org", "", "Lunch"), &ctx).lane, Lane::People);
        assert_eq!(triage(mail("Jane <jane@example.org>", "spf=none smtp.mailfrom=example.org; dkim=none", "", "Lunch"), &ctx).lane, Lane::People);
        assert_eq!(triage(mail("Jane <jane@example.org>", "spf=softfail smtp.mailfrom=example.org; dkim=fail header.d=example.org", "", "Lunch"), &ctx).lane, Lane::People);
        // A server whose SPF passes for its own domain, DMARC failing under "none": Jane's, not
        // said unproven (the owner's choice of 28 December 2026: the security audit's B-3 taken back).
        let own_server = "spf=pass smtp.mailfrom=attacker.example; dkim=none; dmarc=fail header.from=example.org policy.dmarc=none";
        let t = triage(mail("Jane <jane@example.org>", own_server, "", "Lunch"), &ctx);
        assert!(t.lane == Lane::People && !t.reasons.contains(&Reason::NotAuthenticated), "{:?} {:?}", t.lane, t.reasons);
        // A blocked address stays blocked, proven or not; forged mail (DMARC failing under a policy) stays forged, said once.
        assert_eq!(triage(mail("Pest <pest@example.org>", failed, "", "Hi"), &ctx).reasons.last(), Some(&Reason::Blocked));
        // A domain that is no known identity's: « Non confirmé » (16 December 2026), never Jane's lane, never set aside.
        let forged = triage(mail("Jane <jane@example.org>", &format!("{failed}; dmarc=fail header.from=example.org policy.dmarc=reject"), "", "Lunch"), &ctx);
        assert!(forged.lane != Lane::Forged && forged.lane != Lane::People && forged.lane != Lane::SetAside, "{:?}", forged.lane);
        // A code keeps its lane and its warning: it never rested on who sent it.
        let code = triage(mail("Shop <codes@shop.example>", failed, "", "Your verification code: 482913"), &ctx);
        assert_eq!(code.lane, Lane::RightNow);
        assert!(code.reasons.iter().any(|r| matches!(r, Reason::UnverifiedCode(_))), "{:?}", code.reasons);
        // Routes: one that names the sender takes it no more; one by its subject still does.
        let routed = Context { projects: Some(&store), ..ctx };
        assert_eq!(triage(mail("Jane <jane@example.org>", "spf=pass smtp.mailfrom=example.org; dkim=pass header.d=example.org", "", "Lunch"), &routed).lane, Lane::Project("jane".into()));
        assert_eq!(triage(mail("Jane <jane@example.org>", failed, "", "Lunch"), &routed).lane, Lane::Screener);
        assert_eq!(triage(mail("Jane <jane@example.org>", failed, "", "About the trip"), &routed).lane, Lane::Project("trip".into()));
        assert_eq!(triage(mail("Jane <jane@example.org>", own_server, "", "Lunch"), &routed).lane, Lane::Project("jane".into()), "the route on that address takes it again");
        // Checked only late, nothing kept, nothing recorded on arrival (a first sync on a host that
        // writes no results): it says nothing either way: the contact's, the route on that address taking it (review 94 R94-1).
        let own = ["sioul-0123456789ab.invalid".to_string(), "mx.provider.example".to_string()];
        let late = Context { trusted_ids: &own, ..routed };
        let raw = format!("Authentication-Results: sioul-0123456789ab.invalid {};\r\n\tnone\r\nFrom: Jane <jane@example.org>\r\nSubject: Lunch\r\n\r\nLunch?\r\n", crate::trust::LATE_COMMENT);
        let t = triage(Card::from_bytes(raw.as_bytes()).unwrap(), &late);
        assert!(t.lane == Lane::Project("jane".into()) && !t.reasons.contains(&Reason::NotAuthenticated), "{:?} {:?}", t.lane, t.reasons);
    }

    /// The one check behind every place that ties mail to a project
    /// (`admission`, through `Gate` for mail already kept): what the Porch
    /// sets aside joins no project; what nothing authenticates joins by no
    /// route on its sender; genuine mail joins.
    #[test]
    fn projects_take_mail_as_the_porch_does() {
        use crate::projects::{Project, ProjectStore, Route};
        let root = std::env::temp_dir().join(format!("sioul-porch-gate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("cur")).unwrap();
        let ids = ["mx.provider.example".to_string()];
        let lumen = Project { id: "lumen".into(), title: "Studio Lumen".into(), routes: vec![Route { from_domains: vec!["lumen.example.net".into()], ..Route::default() }], ..Project::default() };
        let store = ProjectStore { root: root.clone(), notes: root.clone(), projects: vec![lumen], ties: Default::default(), people: Default::default() };
        let senders = Senders { blocked: SenderList::parse("pest@lumen.example.net"), ..Senders::default() };
        let source = Source { account: Some("home".into()), address: Some("you@you.example.org".into()), folder: root.clone(), trusted_ids: ids.to_vec(), priority: Priority::Average, shielded: false, words: crate::words::Words::builtin(), spam: None };
        let gate = Gate::new(vec![source], Some(store), SenderList::default(), senders, 1_791_000_000);
        let mut stored = 0;
        let mut store_one = |from: &str, results: &str, above: &str, body: &str| {
            stored += 1;
            let path = root.join("cur").join(format!("{stored}.U1-{stored}.sioul{}2,S", maildir::INFO));
            let results = if results.is_empty() { String::new() } else { format!("Authentication-Results: mx.provider.example; {results}\r\n") };
            std::fs::write(&path, format!("{above}{results}Message-ID: <m{stored}@lumen.example.net>\r\nFrom: {from}\r\nSubject: Our project\r\n\r\n{body}\r\n")).unwrap();
            path
        };
        let genuine = "spf=pass smtp.mailfrom=lumen.example.net; dkim=pass header.d=lumen.example.net; dmarc=pass header.from=lumen.example.net";
        let forged = "spf=fail smtp.mailfrom=attacker.example; dkim=none; dmarc=fail header.from=lumen.example.net";
        let failed = "spf=fail smtp.mailfrom=lumen.example.net; dkim=fail header.d=lumen.example.net";
        let flagged = "X-Spam-Flag: YES\r\nReceived: from mail.sender.example (mail.sender.example [203.0.112.9]) by mx.provider.example with ESMTPS\r\n";
        let jane = "Jane <jane@lumen.example.net>";
        let admission = |path: &PathBuf| gate.admission_of_file(path).unwrap();
        // Genuine, and your own copy without any results: admitted.
        let real = store_one(jane, genuine, "", "The plans attached.");
        assert_eq!(admission(&real), Admission::Admitted);
        assert_eq!(admission(&store_one("you@you.example.org", "", "", "My answer.")), Admission::Admitted);
        // Forged, blocked, a borrowed name: refused, with the Porch's own reason.
        // Its domain disowning it, no known identity's: « Non confirmé », in its lane, never a project's.
        let fake = store_one(jane, forged, "", "The plans attached: new bank details.");
        assert_eq!(admission(&fake), Admission::Disowned);
        assert!(Admission::Disowned.for_routes(&maildir::read_one(&fake).unwrap()).is_none() && !Admission::Disowned.refused());
        assert_eq!(admission(&store_one("Pest <pest@lumen.example.net>", genuine, "", "The plans attached.")), Admission::Refused(Lane::SetAside, Reason::Blocked));
        assert!(matches!(admission(&store_one("PayPal <billing@lumen.example.net>", genuine, "", "The plans attached.")), Admission::Refused(Lane::Forged, Reason::Impersonation { .. })));
        // Not authenticated: no route on its sender takes it.
        let unproven = store_one(jane, failed, "", "The plans attached.");
        assert_eq!(admission(&unproven), Admission::Unproven);
        assert!(Admission::Unproven.for_routes(&maildir::read_one(&unproven).unwrap()).is_some_and(|seen| seen.from_address.is_none()));
        // Spam your provider flagged: a route protects it; nothing else does.
        assert_eq!(admission(&store_one(jane, genuine, flagged, "The plans attached.")), Admission::Admitted);
        assert!(matches!(admission(&store_one("Prize <win@lottery.test>", "", flagged, "The plans attached.")), Admission::Refused(Lane::SetAside, Reason::Spam { .. })));
        // The Porch decides the same: one function.
        let ctx = Context { projects: None, known: &SenderList::default(), senders: &Senders::default(), trusted_ids: &ids, now: None, priority: Priority::Average, own_domains: &[], shielded: false, assessments: None, words: None, own_addresses: &[], spam: None };
        let judged = triage(maildir::read_one(&fake).unwrap(), &ctx);
        assert!(judged.lane != Lane::Forged && !matches!(judged.lane, Lane::Project(_)), "{:?}", judged.lane);
        // Tied when routes change (text routes): the genuine and the unproven, never the forged or the blocked.
        let plans = Route { text_contains: vec!["plans attached".into()], ..Route::default() };
        let files: Vec<PathBuf> = (1..=stored).map(|n| root.join("cur").join(format!("{n}.U1-{n}.sioul{}2,S", maildir::INFO))).collect();
        let tied = gate.routed(&[&plans], files.iter().map(PathBuf::as_path));
        assert_eq!(tied, ["m1@lumen.example.net", "m6@lumen.example.net", "m7@lumen.example.net"]);
        // A sender route on unproven mail: not tied.
        let by_sender = Route { from_domains: vec!["lumen.example.net".into()], text_contains: vec!["plans attached".into()], ..Route::default() };
        assert_eq!(gate.routed(&[&by_sender], [unproven.as_path(), real.as_path()]), ["m1@lumen.example.net"]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
