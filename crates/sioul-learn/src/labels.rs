// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Spam or ham for each message of the corpus, from what is already there
//! (docs/spam-filter.md, "The labels"): what you said, your mail apps'
//! keywords, the Junk folders, your own filter's flags, the other folders.
//!
//! - **Spam**: in a Junk-role folder, whoever put it there (your provider,
//!   your own filter's "Move to spam", a mail filter's "spam", you, another
//!   mail app); carrying `$Junk` (or Thunderbird's older `Junk`); flagged by
//!   your own filter as probably spam (every device's log of what it
//!   flagged), wherever it is now.
//! - **Ham**: in any other folder kept (the corpus leaves out Trash, Drafts
//!   and Sent; of Gmail's All Mail it keeps what no other folder has, your own
//!   messages aside), or carrying `$NotJunk` (or `NonJunk`, `NotJunk`,
//!   `$NonJunk`, other mail apps' words for it).
//! - **Left out**: flagged by your own filter as maybe spam, until you say:
//!   a doubt is no label. Proven mail from someone you deal with in a Junk
//!   folder, without a keyword (`sioul_core::spam::vouched`, part 2 of 4
//!   November 2026): your provider's word alone is no label for it, until you
//!   say Spam (your Not spam, a ham, as always).
//! - **Your actions** (every device's label log: junk, not junk, "Spam",
//!   "Not spam", block) beat everything, the newest one winning: a message
//!   you said is not spam is never learned as spam, whatever its folder,
//!   its keywords or your filter say of it.
//! - **Forged mail, left out**: a message with a copy in an account's folder
//!   of forged mail (`Role::Forged`, docs/porch.md, "Forged mail"), whatever
//!   its other copies, keywords, flags or your words say: a fake copies the
//!   words of the genuine mail it imitates, and teaches them as spam or as
//!   ham alike. Its folder's role alone says it; nothing else is read. A
//!   message whose newest word of yours is "It is forged" is left out too,
//!   wherever it lies: that word says nothing of spam.
//! - **One message, one label**: copies (the same Message-ID in several
//!   folders or accounts) become one; when they disagree, the log beats the
//!   keywords, which beat the Junk folder, which beats your filter's flag,
//!   which beats the other folders. Copies that disagree at the same level
//!   are left out.
//!
//! Your filter's verdicts count as they are until you correct them: you are
//! never asked to confirm one, only to say "Not spam" of one that is wrong.
//! Trained again and again, the growing mail and your corrections outweigh
//! its mistakes.

use crate::corpus::{Place, Record};
use serde::{Deserialize, Serialize};
use sioul_core::folders::Role;
/// The label logs are phase 0's (`sioul_core::spam::labels`): one reader for their lines.
pub use sioul_core::spam::labels::{Entry, Flagged, Label, Moved};
use sioul_core::spam::Class;
use std::collections::{BTreeMap, HashMap, HashSet};

/// The rules the labels are decided by, numbered: 2 since proven mail from
/// someone you deal with in a Junk folder is left out (part 2 of 4 November
/// 2026); 3 since a message with a copy in the folder of forged mail is left
/// out (`Role::Forged`, 12 December 2026), and one whose newest word is
/// "It is forged" (`Source::Forged`). A training made under older ones
/// is followed by one at the next good moment, the week not waited for
/// (`auto::decide`).
pub const RULES: u32 = 3;

/// What decided a label, weakest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Evidence {
    /// A folder of yours other than Junk.
    Folder,
    /// Your own filter's flag: probably spam, which you did not correct.
    Filter,
    /// The Junk folder, whoever put the message there: mostly your
    /// provider's filing; your own filter's move; a mail filter's; yours.
    JunkFolder,
    /// A junk or not-junk keyword, set by you, your other mail apps or a mail filter.
    Keyword,
    /// The label log: what you did in Sioul.
    Log,
}

/// What training needs of one record to decide its label (read in a first
/// pass, so the corpus is never held in memory whole).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copy {
    pub place: Place,
    pub role: Role,
    pub date: i64,
    /// The bare Message-ID, else `header:<FNV-1a of the header block>`.
    pub key: String,
    pub junk: bool,
    pub not_junk: bool,
    /// In a Junk folder without a keyword, proven mail from someone you deal
    /// with (`Copy::judged`): no say, until you say.
    pub vouched: bool,
}

/// The keywords that say junk: `$Junk` (RFC 5788's registry), and `Junk`,
/// Thunderbird's older word, which other apps read too.
pub const JUNK: &[&str] = &["$Junk", "Junk"];
/// The keywords that say not junk: `$NotJunk`, Thunderbird's older
/// `NonJunk`, and `NotJunk` and `$NonJunk`, which other apps write.
pub const NOT_JUNK: &[&str] = &["$NotJunk", "NonJunk", "NotJunk", "$NonJunk"];

impl Copy {
    pub fn of(record: &Record) -> Copy {
        let header = record.header_bytes();
        let key = message_id(&header).unwrap_or_else(|| format!("header:{:016x}", fnv64(&header)));
        let junk = JUNK.iter().any(|k| record.has_flag(k));
        let not_junk = NOT_JUNK.iter().any(|k| record.has_flag(k));
        Copy { place: record.place(), role: record.role, date: record.date, key, junk, not_junk, vouched: false }
    }

    /// `of`, and whether a Junk folder's copy without a keyword is proven
    /// mail from someone you deal with (`dealings`): its sender judged as the
    /// Porch judges it, Sioul's own checks first (`corpus::Checked::reading`),
    /// else the stamps of the ids trusted for its account (`trusted`).
    pub fn judged(record: &Record, trusted: &BTreeMap<String, Vec<String>>, dealings: &sioul_core::spam::vouched::Dealings) -> Copy {
        let mut copy = Copy::of(record);
        copy.vouched = copy.role == Role::Junk && !copy.junk && !copy.not_junk && !dealings.is_empty() && vouched(record, trusted.get(&record.account).map_or(&[][..], Vec::as_slice), dealings);
        copy
    }

    /// What this copy says by itself: a not-junk keyword (your correction)
    /// before a junk one, then the folder.
    fn says(&self) -> (Label, Evidence) {
        if self.not_junk {
            (Label::Ham, Evidence::Keyword)
        } else if self.junk {
            (Label::Spam, Evidence::Keyword)
        } else if self.role == Role::Junk {
            (Label::Spam, Evidence::JunkFolder)
        } else {
            (Label::Ham, Evidence::Folder)
        }
    }
}

/// Whether the message of `record` is proven mail from someone you deal with (`Copy::judged`).
fn vouched(record: &Record, trusted: &[String], dealings: &sioul_core::spam::vouched::Dealings) -> bool {
    use sioul_core::trust;
    let Some(card) = crate::spamcore::card_of(record) else { return false };
    let own = record.checked.as_ref().and_then(|c| c.reading(record.date, sioul_core::spam::features::signed(&card.headers)));
    let results = own.or_else(|| trust::read_auth_results(&card.headers, trusted));
    let excused = card.is_list.then(|| trust::list_excused(results.as_ref(), &card.headers, &trust::sealers(trusted, &[]))).flatten();
    let (judged, _) = trust::judge_sender(results.as_ref(), excused.as_ref(), card.sender_domain());
    sioul_core::spam::vouched::vouched(&card, judged, dealings)
}

/// A header block's Message-ID, bare, read as the label log reads it
/// (`spam::labels`), so that your actions find their message.
pub(crate) fn message_id(header: &[u8]) -> Option<String> {
    let headers = mail_parser::MessageParser::default().parse_headers(header)?;
    let id = sioul_core::mailindex::bare_id(headers.message_id()?);
    (!id.trim().is_empty()).then_some(id)
}

/// A header block's From address, lowercase.
pub(crate) fn from_address(header: &[u8]) -> Option<String> {
    let headers = mail_parser::MessageParser::default().parse_headers(header)?;
    let address = headers.from()?.first()?.address()?.trim().to_lowercase();
    (!address.is_empty()).then_some(address)
}

/// Your actions, as every device's label log keeps them (`$XDG_STATE_HOME/sioul/spam/labels/`), oldest first.
pub fn read_log(dirs: &crate::Dirs) -> Vec<Entry> {
    sioul_core::spam::labels::read_all_in(&dirs.state)
}

/// What your own filter moved, every device's log, oldest first.
pub fn read_moved(dirs: &crate::Dirs) -> Vec<Moved> {
    sioul_core::spam::labels::read_moved_in(&dirs.state)
}

/// What your own filter flagged where it is, every device's log, oldest first.
pub fn read_flagged(dirs: &crate::Dirs) -> Vec<Flagged> {
    sioul_core::spam::labels::read_flagged_in(&dirs.state)
}

/// One message to learn from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Labeled {
    pub key: String,
    /// The copy whose words and headers are learned from.
    pub place: Place,
    pub label: Label,
    pub evidence: Evidence,
    /// When it first arrived: the earliest INTERNALDATE of its copies.
    pub date: i64,
    /// The role of the folder the copy learned from is in (an inbox, a Junk folder…).
    pub role: Role,
}

/// What deciding the labels found, in numbers only.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    /// Records read, copies included.
    pub records: u64,
    pub ham: u64,
    pub spam: u64,
    /// Messages whose copies disagreed at the same level: left out.
    pub ambiguous: u64,
    /// Messages your own filter flagged as maybe spam, about which you said
    /// nothing: left out until you say (a doubt is no label).
    #[serde(default)]
    pub unsure: u64,
    /// Spam in a Junk folder because your own filter moved it there, about
    /// which you said nothing: learned as all Junk mail is (among `by_junk_folder`).
    #[serde(default)]
    pub filter_moved: u64,
    /// Proven mail from someone you deal with in a Junk folder, about which
    /// you said nothing: left out (your provider's word alone is no label for it).
    #[serde(default)]
    pub vouched: u64,
    /// Messages with a copy in the folder of forged mail: left out.
    #[serde(default)]
    pub forged: u64,
    /// Labels decided by each kind of evidence.
    pub by_log: u64,
    pub by_keyword: u64,
    pub by_junk_folder: u64,
    /// By your own filter's flag: probably spam, uncorrected.
    #[serde(default)]
    pub by_filter: u64,
    pub by_folder: u64,
    /// Ham and spam per account (the copy learned from).
    pub accounts: BTreeMap<String, (u64, u64)>,
    /// The rules they were decided by (`RULES`); 0 before they were numbered.
    #[serde(default)]
    pub rules: u32,
}

/// One label per message, from every copy read and the logs (see the
/// module): `log`, what you said; `moved` and `flagged`, what your own
/// filter moved into a Junk folder and what it flagged where it is.
pub fn decide(copies: Vec<Copy>, log: &[Entry], moved: &[Moved], flagged: &[Flagged]) -> (Vec<Labeled>, Summary) {
    let mut summary = Summary { records: copies.len() as u64, rules: RULES, ..Summary::default() };
    // What your filter moved, by account and Message-ID: learned as all Junk mail is, counted apart.
    let moved: HashSet<(&str, &str)> = moved.iter().filter_map(|m| Some((m.account.as_str(), m.message_id.as_deref()?))).collect();
    // What your filter flagged, the newest flag of each message: by account
    // and Message-ID, wherever its copies are now; else by its very place.
    let mut flags_by_id: HashMap<(&str, &str), Class> = HashMap::new();
    let mut flags_by_place: HashMap<(&str, &str, u32, u32), Class> = HashMap::new();
    for flag in flagged {
        match flag.message_id.as_deref().filter(|id| !id.is_empty()) {
            Some(id) => flags_by_id.insert((&flag.account, id), flag.class),
            None => flags_by_place.insert((&flag.account, &flag.folder, flag.uidvalidity, flag.uid), flag.class),
        };
    }
    let flag_of = |c: &Copy| -> Option<Class> {
        let account = c.place.account.as_str();
        flags_by_id.get(&(account, c.key.as_str())).or_else(|| flags_by_place.get(&(account, c.place.folder.as_str(), c.place.uidvalidity, c.place.uid))).copied()
    };
    // What a copy says, your filter's flag included: flagged as probably
    // spam, a message in a folder of yours is spam (a keyword or a Junk
    // folder speaks louder).
    let word = |c: &Copy| -> (Label, Evidence) {
        match (c.says(), flag_of(c)) {
            ((_, Evidence::Folder), Some(Class::Spam)) => (Label::Spam, Evidence::Filter),
            (own, _) => own,
        }
    };
    // Flagged as maybe spam, in a folder of yours: no say, until you say.
    let doubted = |c: &Copy| c.says().1 == Evidence::Folder && flag_of(c) == Some(Class::Unsure);
    // The newest action for each Message-ID and each place.
    let mut by_id: HashMap<&str, &Entry> = HashMap::new();
    let mut by_place: HashMap<(&str, &str, u32, u32), &Entry> = HashMap::new();
    for action in log {
        if let Some(id) = action.message_id.as_deref().filter(|id| !id.is_empty()) {
            let newest = by_id.entry(id).or_insert(action);
            if action.at >= newest.at {
                *newest = action;
            }
        }
        let newest = by_place.entry((&action.account, &action.folder, action.uidvalidity, action.uid)).or_insert(action);
        if action.at >= newest.at {
            *newest = action;
        }
    }
    let mut groups: BTreeMap<String, Vec<Copy>> = BTreeMap::new();
    for copy in copies {
        groups.entry(copy.key.clone()).or_default().push(copy);
    }
    let mut labeled = Vec::with_capacity(groups.len());
    for (key, mut copies) in groups {
        // In the folder of forged mail: left out, by that folder's role alone.
        if copies.iter().any(|c| c.role == Role::Forged) {
            summary.forged += 1;
            continue;
        }
        let date = copies.iter().map(|c| c.date).filter(|d| *d > 0).min().unwrap_or(0);
        let action = std::iter::once(by_id.get(key.as_str()).copied())
            .chain(copies.iter().map(|c| by_place.get(&(c.place.account.as_str(), c.place.folder.as_str(), c.place.uidvalidity, c.place.uid)).copied()))
            .flatten()
            .max_by_key(|a| a.at);
        // Your newest word is "It is forged": a word about a forged message, never about spam, left out as the folder's mail is (review of the second build, SF2).
        if action.is_some_and(|a| !a.source.of_spam()) {
            summary.forged += 1;
            continue;
        }
        // Your filter's doubt, about which you said nothing: that copy has no say.
        if action.is_none() && copies.iter().any(|c| doubted(c)) {
            copies.retain(|c| !doubted(c));
            if copies.is_empty() {
                summary.unsure += 1;
                continue;
            }
        }
        // Proven mail you deal with, in a Junk folder by your provider's word alone: no say either.
        if action.is_none() && copies.iter().any(|c| c.vouched) {
            copies.retain(|c| !c.vouched);
            if copies.is_empty() {
                summary.vouched += 1;
                continue;
            }
        }
        let decided = match action {
            Some(action) => {
                // The copy where you acted, else the one whose own word agrees, else the first.
                let at = copies.iter().find(|c| c.place.account == action.account && c.place.folder == action.folder && c.place.uidvalidity == action.uidvalidity && c.place.uid == action.uid);
                let agreeing = copies.iter().filter(|c| word(c).0 == action.label).max_by_key(|c| (word(c).1, std::cmp::Reverse((c.date, c.place.clone()))));
                let copy = at.or(agreeing).unwrap_or(&copies[0]);
                Some((copy, action.label, Evidence::Log))
            }
            None => {
                let strongest = copies.iter().map(|c| word(c).1).max().expect("a group has copies");
                let top: Vec<&Copy> = copies.iter().filter(|c| word(c).1 == strongest).collect();
                if top.iter().any(|c| word(c).0 != word(top[0]).0) {
                    summary.ambiguous += 1;
                    None
                } else {
                    let copy = top.iter().min_by_key(|c| (c.date, c.place.clone())).expect("not empty");
                    Some((*copy, word(copy).0, strongest))
                }
            }
        };
        let Some((copy, label, evidence)) = decided else { continue };
        match label {
            Label::Ham => summary.ham += 1,
            Label::Spam => summary.spam += 1,
        }
        match evidence {
            Evidence::Log => summary.by_log += 1,
            Evidence::Keyword => summary.by_keyword += 1,
            Evidence::JunkFolder => summary.by_junk_folder += 1,
            Evidence::Filter => summary.by_filter += 1,
            Evidence::Folder => summary.by_folder += 1,
        }
        // In a Junk folder because your own filter moved it there.
        if evidence == Evidence::JunkFolder && copies.iter().any(|c| c.says().1 == Evidence::JunkFolder && moved.contains(&(c.place.account.as_str(), key.as_str()))) {
            summary.filter_moved += 1;
        }
        let counts = summary.accounts.entry(copy.place.account.clone()).or_default();
        match label {
            Label::Ham => counts.0 += 1,
            Label::Spam => counts.1 += 1,
        }
        labeled.push(Labeled { key, place: copy.place.clone(), label, evidence, date, role: copy.role });
    }
    (labeled, summary)
}

/// 64-bit FNV-1a.
pub(crate) fn fnv64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copy(account: &str, folder: &str, role: Role, uid: u32, key: &str) -> Copy {
        Copy { place: Place { account: account.into(), folder: folder.into(), uidvalidity: 1, uid }, role, date: i64::from(uid), key: key.into(), junk: false, not_junk: false, vouched: false }
    }

    /// Proven mail from someone you deal with, in a Junk folder by your
    /// provider's word alone, is left out; your Spam makes it spam, your Not
    /// spam ham; a copy elsewhere still speaks for it; an unproven one in the
    /// Junk folder stays spam.
    #[test]
    fn vouched_mail_in_junk_is_left_out_until_you_say() {
        let vouched = |uid: u32, key: &str| Copy { vouched: true, ..copy("home", "Junk", Role::Junk, uid, key) };
        let copies = vec![
            vouched(1, "notice@notif.post.example"),
            vouched(2, "said-spam@notif.post.example"),
            vouched(3, "said-ham@notif.post.example"),
            vouched(4, "kept@notif.post.example"),
            copy("work", "INBOX", Role::Inbox, 5, "kept@notif.post.example"),
            copy("home", "Junk", Role::Junk, 6, "ads@lottery.example"),
        ];
        let log = [action(10, "Junk", 2, Some("said-spam@notif.post.example"), Label::Spam), action(11, "Junk", 3, Some("said-ham@notif.post.example"), Label::Ham)];
        let (labeled, summary) = decide(copies, &log, &[], &[]);
        let says = |key| label_of(&labeled, key).map(|l| (l.label, l.evidence));
        assert_eq!(says("notice@notif.post.example"), None, "your provider's word alone: no label");
        assert_eq!(says("said-spam@notif.post.example"), Some((Label::Spam, Evidence::Log)));
        assert_eq!(says("said-ham@notif.post.example"), Some((Label::Ham, Evidence::Log)));
        assert_eq!(says("kept@notif.post.example"), Some((Label::Ham, Evidence::Folder)), "its inbox copy speaks");
        assert_eq!(says("ads@lottery.example"), Some((Label::Spam, Evidence::JunkFolder)));
        assert_eq!(summary.vouched, 1);
    }

    /// A message with a copy in the folder of forged mail is left out,
    /// whatever its inbox's or Junk's copy, its keyword or your word says;
    /// the others are labelled as before.
    #[test]
    fn forged_mail_is_left_out_by_its_folder() {
        let copies = vec![
            copy("home", "INBOX", Role::Inbox, 1, "fake@web.example"),
            copy("home", "Usurpations", Role::Forged, 2, "fake@web.example"),
            Copy { junk: true, ..copy("home", "Junk", Role::Junk, 3, "fake-junk@web.example") },
            copy("home", "Usurpations", Role::Forged, 4, "fake-junk@web.example"),
            copy("home", "Usurpations", Role::Forged, 5, "only-there@web.example"),
            copy("home", "INBOX", Role::Inbox, 6, "genuine@example.org"),
            copy("home", "Junk", Role::Junk, 7, "ads@lottery.example"),
        ];
        let log = [action(10, "INBOX", 1, Some("fake@web.example"), Label::Ham)];
        let (labeled, summary) = decide(copies, &log, &[], &[]);
        for key in ["fake@web.example", "fake-junk@web.example", "only-there@web.example"] {
            assert!(label_of(&labeled, key).is_none(), "{key}: left out");
        }
        assert_eq!(label_of(&labeled, "genuine@example.org").map(|l| l.label), Some(Label::Ham));
        assert_eq!(label_of(&labeled, "ads@lottery.example").map(|l| l.label), Some(Label::Spam));
        assert_eq!((summary.forged, summary.ham, summary.spam), (3, 1, 1));
        assert_eq!(summary.rules, 3);
    }

    /// "It is forged", your newest word on a message wherever it lies (not
    /// moved yet, or moved back since): left out, never learned as spam;
    /// an earlier word of it, followed by another, is no longer the word
    /// (review of the second build, SF2).
    #[test]
    fn it_is_forged_is_no_word_about_spam() {
        use sioul_core::spam::labels::Source;
        let copies = vec![copy("home", "INBOX", Role::Inbox, 1, "fake@web.example"), copy("home", "INBOX", Role::Inbox, 2, "taken-back@web.example")];
        let forged = |at: i64, uid: u32, id: &str| Entry { source: Source::Forged, ..action(at, "INBOX", uid, Some(id), Label::Spam) };
        let genuine = |at: i64, uid: u32, id: &str| Entry { source: Source::Genuine, ..action(at, "INBOX", uid, Some(id), Label::Ham) };
        let log = [genuine(10, 1, "fake@web.example"), forged(20, 1, "fake@web.example"), forged(10, 2, "taken-back@web.example"), genuine(20, 2, "taken-back@web.example")];
        let (labeled, summary) = decide(copies, &log, &[], &[]);
        assert!(label_of(&labeled, "fake@web.example").is_none(), "left out");
        assert_eq!(label_of(&labeled, "taken-back@web.example").map(|l| l.label), Some(Label::Ham));
        assert_eq!((summary.forged, summary.ham, summary.spam), (1, 1, 0));
    }

    fn action(at: i64, folder: &str, uid: u32, id: Option<&str>, label: Label) -> Entry {
        use sioul_core::spam::labels::Source;
        let source = if label == Label::Spam { Source::Junk } else { Source::NotSpam };
        Entry { at, account: "home".into(), folder: folder.into(), uidvalidity: 1, uid, message_id: id.map(str::to_string), label, source }
    }

    fn label_of<'a>(labeled: &'a [Labeled], key: &str) -> Option<&'a Labeled> {
        labeled.iter().find(|l| l.key == key)
    }

    #[test]
    fn folders_and_keywords() {
        let copies = vec![
            copy("home", "INBOX", Role::Inbox, 1, "a@example.org"),
            copy("home", "Junk", Role::Junk, 2, "b@example.org"),
            Copy { junk: true, ..copy("home", "INBOX", Role::Inbox, 3, "c@example.org") },
            Copy { not_junk: true, ..copy("home", "Junk", Role::Junk, 4, "d@example.org") },
            Copy { junk: true, not_junk: true, ..copy("home", "INBOX", Role::Inbox, 5, "e@example.org") },
        ];
        let (labeled, summary) = decide(copies, &[], &[], &[]);
        let says = |key| label_of(&labeled, key).map(|l| (l.label, l.evidence));
        assert_eq!(says("a@example.org"), Some((Label::Ham, Evidence::Folder)));
        assert_eq!(says("b@example.org"), Some((Label::Spam, Evidence::JunkFolder)));
        assert_eq!(says("c@example.org"), Some((Label::Spam, Evidence::Keyword)));
        assert_eq!(says("d@example.org"), Some((Label::Ham, Evidence::Keyword)), "$NotJunk beats the Junk folder");
        assert_eq!(says("e@example.org"), Some((Label::Ham, Evidence::Keyword)), "your correction beats $Junk");
        assert_eq!((summary.ham, summary.spam, summary.records), (3, 2, 5));
        assert_eq!(summary.accounts["home"], (3, 2));
    }

    /// Thunderbird's older keywords, and other apps' words, count as `$Junk` and `$NotJunk` do.
    #[test]
    fn older_keywords_are_labels_too() {
        let record = |uid: u32, folder: &str, role: Role, flags: &[&str]| Record {
            account: "home".into(),
            folder: folder.into(),
            role,
            uidvalidity: 1,
            uid,
            date: i64::from(uid),
            flags: flags.iter().map(|f| f.to_string()).collect(),
            size: 0,
            header: format!("Message-ID: <{uid}@example.org>\r\n"),
            header_latin1: false,
            structure: None,
            plain: None,
            html: None,
            checked: None,
            fetched: 0,
            fields: None,
        };
        let copies = vec![
            Copy::of(&record(1, "INBOX", Role::Inbox, &["Junk"])),
            Copy::of(&record(2, "Junk", Role::Junk, &["NonJunk"])),
            Copy::of(&record(3, "Junk", Role::Junk, &["notjunk"])),
            Copy::of(&record(4, "Junk", Role::Junk, &["$NonJunk", "\\Seen"])),
            Copy::of(&record(5, "INBOX", Role::Inbox, &["Junk", "NonJunk"])),
            Copy::of(&record(6, "INBOX", Role::Inbox, &["JunkMail"])),
        ];
        assert_eq!(copies[0].key, "1@example.org");
        let (labeled, summary) = decide(copies, &[], &[], &[]);
        let says = |n: u32| labeled.iter().find(|l| l.key == format!("{n}@example.org")).map(|l| (l.label, l.evidence));
        assert_eq!(says(1), Some((Label::Spam, Evidence::Keyword)));
        assert_eq!(says(2), Some((Label::Ham, Evidence::Keyword)), "NonJunk beats the Junk folder");
        assert_eq!(says(3), Some((Label::Ham, Evidence::Keyword)), "keywords' case aside");
        assert_eq!(says(4), Some((Label::Ham, Evidence::Keyword)));
        assert_eq!(says(5), Some((Label::Ham, Evidence::Keyword)), "Thunderbird left both: the correction wins");
        assert_eq!(says(6), Some((Label::Ham, Evidence::Folder)), "another keyword is no label");
        assert_eq!(summary.by_keyword, 5);
    }

    #[test]
    fn headers_read_as_the_porch_reads_them() {
        let header = b"From: =?utf-8?Q?Aur=C3=A9lien?= <Owner@Example.ORG>\r\nMessage-ID: <abc@example.org>\r\n";
        assert_eq!(from_address(header).as_deref(), Some("owner@example.org"));
        assert_eq!(message_id(header).as_deref(), Some("abc@example.org"));
        assert_eq!(message_id(b"Subject: none\r\n"), None);
    }

    /// Copies become one message; the stronger evidence wins, the same level disagreeing leaves it out.
    #[test]
    fn copies_and_their_disagreements() {
        let copies = vec![
            // In the inbox of one account, in Junk of another: Junk wins.
            copy("home", "INBOX", Role::Inbox, 10, "x@example.org"),
            copy("work", "Junk", Role::Junk, 11, "x@example.org"),
            // $Junk on one copy, $NotJunk on another: no way to tell.
            Copy { junk: true, ..copy("home", "INBOX", Role::Inbox, 12, "y@example.org") },
            Copy { not_junk: true, ..copy("work", "INBOX", Role::Inbox, 13, "y@example.org") },
            // The same message twice in ham folders: one message, its first arrival.
            copy("home", "Archive", Role::Archive, 21, "z@example.org"),
            copy("home", "INBOX", Role::Inbox, 20, "z@example.org"),
        ];
        let (labeled, summary) = decide(copies, &[], &[], &[]);
        let x = label_of(&labeled, "x@example.org").unwrap();
        assert_eq!((x.label, x.evidence, x.place.account.as_str(), x.date), (Label::Spam, Evidence::JunkFolder, "work", 10));
        assert!(label_of(&labeled, "y@example.org").is_none());
        assert_eq!(summary.ambiguous, 1);
        let z = label_of(&labeled, "z@example.org").unwrap();
        assert_eq!((z.place.uid, z.date), (20, 20));
        assert_eq!(labeled.len(), 2);
    }

    /// Your actions beat everything, the newest first; by Message-ID, or by
    /// place for a message that has none.
    #[test]
    fn the_log_beats_folders_and_keywords() {
        let copies = vec![
            Copy { not_junk: true, ..copy("home", "Junk", Role::Junk, 1, "p@example.org") },
            copy("home", "INBOX", Role::Inbox, 2, "header:0000000000000001"),
            copy("home", "Junk", Role::Junk, 3, "q@example.org"),
        ];
        let log = vec![
            action(100, "INBOX", 9, Some("p@example.org"), Label::Ham),
            action(200, "INBOX", 9, Some("p@example.org"), Label::Spam),
            action(150, "INBOX", 2, None, Label::Spam),
            action(300, "Junk", 3, Some("q@example.org"), Label::Ham),
        ];
        let (labeled, summary) = decide(copies, &log, &[], &[]);
        let says = |key| label_of(&labeled, key).map(|l| (l.label, l.evidence));
        assert_eq!(says("p@example.org"), Some((Label::Spam, Evidence::Log)), "the newest action");
        assert_eq!(says("header:0000000000000001"), Some((Label::Spam, Evidence::Log)), "by place");
        assert_eq!(says("q@example.org"), Some((Label::Ham, Evidence::Log)), "Not spam on a junk message");
        assert_eq!(summary.by_log, 3);
    }

    #[test]
    fn the_log_reads_phase_zeros_lines() {
        let dir = std::env::temp_dir().join(format!("sioul-learn-labels-{}", std::process::id()));
        let dirs = crate::Dirs::under(&dir);
        std::fs::create_dir_all(&dirs.state).unwrap();
        // The older single log, before the logs were shared; then another device's own.
        std::fs::write(
            dirs.state.join(sioul_core::spam::labels::FILE),
            "{\"at\":1791360000,\"account\":\"home\",\"folder\":\"INBOX\",\"uidvalidity\":1700000000,\"uid\":4521,\"message_id\":\"abc@example.org\",\"label\":\"ham\",\"source\":\"not-spam\"}\nnot json\n{\"at\":1,\"account\":\"home\",\"folder\":\"INBOX\",\"uidvalidity\":1,\"uid\":2,\"message_id\":null,\"label\":\"spam\",\"source\":\"block\"}\n",
        )
        .unwrap();
        std::fs::create_dir_all(dirs.labels()).unwrap();
        std::fs::write(dirs.labels().join("phone.jsonl"), "{\"at\":1791360500,\"account\":\"home\",\"folder\":\"Junk\",\"uidvalidity\":3,\"uid\":7,\"message_id\":\"def@example.org\",\"label\":\"spam\",\"source\":\"junk\"}\n").unwrap();
        let log = read_log(&dirs);
        assert_eq!(log.len(), 3, "every device's, oldest first");
        assert_eq!((log[0].label, log[0].message_id.as_deref()), (Label::Spam, None));
        assert_eq!((log[1].label, log[1].message_id.as_deref(), log[1].source), (Label::Ham, Some("abc@example.org"), sioul_core::spam::labels::Source::NotSpam));
        assert_eq!(log[2].message_id.as_deref(), Some("def@example.org"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Your own filter's word counts until you say otherwise: what it moved
    /// into a Junk folder is spam at once, as all Junk mail is; what it
    /// flagged as probably spam is spam at once, wherever the message is now;
    /// what it flagged as maybe spam is left out, unless another copy is in
    /// a Junk folder. What you said wins over all of it, "Not spam" above
    /// all; another mail app's `$NotJunk` speaks louder than a flag; a mail
    /// filter's "spam" (`$Junk`, in the Junk folder) is spam.
    #[test]
    fn the_filters_word_counts_until_you_say() {
        let judged = |folder: &str, uid: u32, id: &str, class: Class| Moved { at: 50, account: "home".into(), folder: folder.into(), uidvalidity: 1, uid, message_id: Some(id.into()), class };
        let copies = vec![
            copy("home", "Junk", Role::Junk, 1, "moved@example.org"),
            copy("home", "INBOX", Role::Inbox, 2, "flagged@example.org"),
            copy("home", "INBOX", Role::Inbox, 3, "doubt@example.org"),
            copy("home", "INBOX", Role::Inbox, 4, "doubt-elsewhere@example.org"),
            copy("home", "Junk", Role::Junk, 5, "doubt-elsewhere@example.org"),
            copy("home", "Junk", Role::Junk, 6, "not-spam@example.org"),
            copy("home", "INBOX", Role::Inbox, 7, "said-after-flag@example.org"),
            Copy { not_junk: true, ..copy("home", "INBOX", Role::Inbox, 8, "kept@example.org") },
            Copy { junk: true, ..copy("home", "Junk", Role::Junk, 9, "rule@example.org") },
            copy("home", "Archive", Role::Archive, 10, "archived@example.org"),
            copy("home", "INBOX", Role::Inbox, 11, "unjudged@example.org"),
            copy("work", "INBOX", Role::Inbox, 12, "other-account@example.org"),
        ];
        let moved = [judged("INBOX", 91, "moved@example.org", Class::Spam), judged("INBOX", 96, "not-spam@example.org", Class::Unsure)];
        let flagged = [
            judged("INBOX", 2, "flagged@example.org", Class::Spam),
            judged("INBOX", 3, "doubt@example.org", Class::Unsure),
            judged("INBOX", 4, "doubt-elsewhere@example.org", Class::Unsure),
            judged("INBOX", 7, "said-after-flag@example.org", Class::Spam),
            judged("INBOX", 8, "kept@example.org", Class::Spam),
            // Flagged in the inbox, then moved into the archive: still the filter's word, until you say.
            judged("INBOX", 99, "archived@example.org", Class::Spam),
            // Flagged in another account than the one holding the copy.
            judged("INBOX", 12, "other-account@example.org", Class::Spam),
        ];
        let log = vec![action(100, "Junk", 6, Some("not-spam@example.org"), Label::Ham), action(100, "INBOX", 7, Some("said-after-flag@example.org"), Label::Ham)];
        let (labeled, summary) = decide(copies, &log, &moved, &flagged);
        let says = |key| label_of(&labeled, key).map(|l| (l.label, l.evidence));
        assert_eq!(says("moved@example.org"), Some((Label::Spam, Evidence::JunkFolder)), "moved: spam at once, as all Junk mail");
        assert_eq!(says("flagged@example.org"), Some((Label::Spam, Evidence::Filter)), "flagged as probably spam: spam at once");
        assert_eq!(says("doubt@example.org"), None, "maybe spam: left out until you say");
        assert_eq!(says("doubt-elsewhere@example.org"), Some((Label::Spam, Evidence::JunkFolder)), "its copy in a Junk folder speaks");
        assert_eq!(says("not-spam@example.org"), Some((Label::Ham, Evidence::Log)), "Not spam wins over the filter's move");
        assert_eq!(says("said-after-flag@example.org"), Some((Label::Ham, Evidence::Log)), "and over its flag");
        assert_eq!(says("kept@example.org"), Some((Label::Ham, Evidence::Keyword)), "$NotJunk from another mail app speaks louder than a flag");
        assert_eq!(says("rule@example.org"), Some((Label::Spam, Evidence::Keyword)), "a mail filter's spam: $Junk, in Junk");
        assert_eq!(says("archived@example.org"), Some((Label::Spam, Evidence::Filter)), "moving it is no correction: only Spam or Not spam are");
        assert_eq!(says("unjudged@example.org"), Some((Label::Ham, Evidence::Folder)));
        assert_eq!(says("other-account@example.org"), Some((Label::Ham, Evidence::Folder)), "a flag is its account's");
        assert_eq!((summary.spam, summary.ham, summary.unsure, summary.filter_moved), (5, 5, 1, 1));
        assert_eq!((summary.by_log, summary.by_keyword, summary.by_junk_folder, summary.by_filter, summary.by_folder), (2, 2, 2, 2, 2));
        // The newest flag wins: flagged maybe, then judged again probably spam.
        let again = [judged("INBOX", 3, "doubt@example.org", Class::Unsure), Moved { at: 60, ..judged("INBOX", 3, "doubt@example.org", Class::Spam) }];
        let (labeled, _) = decide(vec![copy("home", "INBOX", Role::Inbox, 3, "doubt@example.org")], &[], &[], &again);
        assert_eq!(labeled.first().map(|l| (l.label, l.evidence)), Some((Label::Spam, Evidence::Filter)));
        // A message without a Message-ID: by its very place.
        let nameless = Moved { message_id: None, ..judged("INBOX", 2, "", Class::Unsure) };
        let (labeled, summary) = decide(vec![copy("home", "INBOX", Role::Inbox, 2, "header:0000000000000002")], &[], &[], &[nameless]);
        assert!(labeled.is_empty() && summary.unsure == 1);
    }
}
