// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A message as a rule's conditions read it (docs/rules.md, "A message's
//! fields"): the union of the four ways Sioul said "which mail" (a
//! project's route, a budget's mail rule, a mail filter, the senders'
//! lists), each field read as the place it comes from reads it:
//!
//! - the sender's address and domain (a route's: the domain covers its
//!   subdomains), its card, its circle, From and Reply-To: only for a
//!   sender something proves (`rules::facts_of`, the Porch's `Unproven`):
//!   one nothing proves is nobody, a stranger;
//! - whole words of the subject and the text (a route's: case and accents
//!   aside), or a part of them (a filter's "contains"), To, Cc, the
//!   account, attachments and their kinds, list headers, size, day and
//!   time: as mail filters read them (`rules::Condition`);
//! - its topic, its projects (routes, ties, its conversation), and what
//!   Sioul recognises in it (`kinds_of`: a code, a sign-in link, an
//!   invitation, a newsletter, a payment, an order…), and whether you
//!   deal with its sender (`dealt_with`).

use crate::card::Card;
use crate::porch::{Lane, Senders, Triaged};
use crate::projects::ProjectStore;
use crate::rules::{self as filters, Facts, Message};
use crate::text::contains_word;
use crate::wiring::store::{Condition, Join, When};
use crate::words::Words;

/// A message as conditions read it, judged once.
pub struct Seen<'a> {
    pub judged: &'a Triaged,
    /// Who its sender is to you, whether anything proves it, its size, when it came.
    pub facts: Facts,
    /// Its projects, its home first: as the Porch's lane, its routes, its ties
    /// and its conversation say (a route on its sender only when proven).
    pub projects: Vec<String>,
    /// Its topic's id, sure; none for none.
    pub topic: Option<String>,
    /// What Sioul recognises in it (`kinds_of`).
    pub kinds: Vec<&'static str>,
    /// Its sender's contact cards, by UID, when something proves the sender.
    pub cards: Vec<String>,
    /// The tasks it was written for, by address (a message you sent from a
    /// task's draft: `engine::SENT_FOR`), as the engine reads its ties.
    pub tasks: Vec<String>,
    /// The letters it carried when it left (`handed::carried`), by address, as Send tied them to it.
    pub letters: Vec<String>,
    /// The amount it states, "12.34", when Sioul reads it as about money
    /// (`payments::detect`): what a planned movement takes.
    pub amount: Option<String>,
    /// What now is for when it is read (`fetch::moments_now`): "days-off",
    /// "work"…; filled by whoever reads a rule that asks (`moment`).
    pub moments: Vec<&'static str>,
    /// Its sender is one you deal with (`dealt_with`); filled by whoever
    /// reads a rule that asks (`dealt-with`), false until then.
    pub dealt: bool,
    /// The open tasks a rule made for a payment its sender had refused, by
    /// UID (`engine::Engine::sender_tasks`); filled by whoever reads a rule
    /// that asks (`refused-payment`), empty until then.
    pub refused: Vec<String>,
}

impl Seen<'_> {
    pub fn card(&self) -> &Card {
        &self.judged.card
    }

    /// Something proves who sent it.
    pub fn proven(&self) -> bool {
        !self.facts.unproven
    }

    /// Its sender's address, lower case, when something proves it.
    pub fn sender(&self) -> Option<String> {
        self.proven().then(|| self.card().from_address.as_deref().map(|a| a.trim().to_lowercase())).flatten().filter(|a| !a.is_empty())
    }
}

/// A message the Porch judged, read for conditions: `topic` its topic, as
/// the caller reads it (`topics::rules::Lookup`), when a rule asks it.
pub fn seen<'a>(judged: &'a Triaged, senders: &Senders, store: Option<&ProjectStore>, words: &Words, topic: Option<String>) -> Seen<'a> {
    let facts = filters::facts_of(judged, senders);
    let projects = projects_of(judged, facts.unproven, store);
    let kinds = kinds_of(judged, words);
    let cards = if facts.unproven {
        Vec::new()
    } else {
        let address = judged.card.from_address.as_deref().map(|a| a.trim().to_lowercase()).unwrap_or_default();
        senders.contacts.cards_of_address(&address).iter().filter_map(|&i| senders.contacts.card(i)).map(|c| c.uid.clone()).collect()
    };
    let money = kinds.iter().any(|k| matches!(*k, "payment-received" | "payment-made" | "order" | "bill" | "refund"));
    let amount = money.then(|| crate::payments::detect(words, &judged.card)).flatten().and_then(|p| p.amount).map(|a| format!("{:.2}", a.money.cents() as f64 / 100.0));
    Seen { judged, facts, projects, topic, kinds, cards, tasks: Vec::new(), letters: Vec::new(), amount, moments: Vec::new(), dealt: false, refused: Vec::new() }
}

/// Whether the sender of a message the Porch judged is one you deal with
/// (the field `dealt-with`): verified for its From (`Trust::Verified`), and
/// its domain one you dealt with (`spam::vouched::Dealings`: you wrote
/// there, a card of yours, one of your sites, a contract, mail of theirs you
/// said Not spam to; at a domain millions share, the address itself), or its
/// address one you let in through the screener (`Senders::known`). Mail of
/// theirs merely read or kept (`Dealing::Kept`) does not count. Nothing its
/// sender writes makes it one: neither a list's headers nor an automatic
/// sender's address nor a kind's words.
pub fn dealt_with(judged: &Triaged, senders: &Senders, dealings: &crate::spam::vouched::Dealings) -> bool {
    let dealt = judged.card.from_address.as_deref().and_then(|from| dealings.of(from)).is_some_and(|how| how != crate::spam::vouched::Dealing::Kept);
    judged.trust == crate::trust::Trust::Verified && (dealt || senders.known.knows(&judged.card))
}

/// Its projects, its home first: the Porch's lane, then every project a
/// route takes it into (from nobody when nothing proves its sender), or its
/// ties and conversation.
pub fn projects_of(judged: &Triaged, unproven: bool, store: Option<&ProjectStore>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Lane::Project(id) = &judged.lane {
        out.push(id.clone());
    }
    if let Some(store) = store {
        let card = if unproven { Card { from_address: None, ..judged.card.clone() } } else { judged.card.clone() };
        for routing in store.route(&card) {
            if !out.contains(&routing.project.id) {
                out.push(routing.project.id.clone());
            }
        }
    }
    out
}

/// What Sioul recognises in a message, by the recognisers that exist: a
/// code, a temporary password, a reset, a sign-in link, an address to
/// confirm (`codes`); an invitation (a calendar attached); a newsletter or
/// a list; a payment refused, a sign-in notice, something waiting on a site,
/// a parcel, a delivery report, a renewal (`words::KindWords`, the words of
/// Settings ▸ Words); money received, paid, an order, a bill, a refund (`payments`).
pub fn kinds_of(judged: &Triaged, words: &Words) -> Vec<&'static str> {
    let unproven = judged.trust == crate::trust::Trust::Forged || judged.reasons.contains(&crate::porch::Reason::NotAuthenticated);
    kinds_in(&judged.card, judged.code.clone(), unproven, words)
}

/// What Sioul recognises in a message, as `kinds_of`, for a card read
/// without the Porch's verdict (the mailbox's rows, `mailbox::waits`):
/// `code` the code the Porch found, if it looked; `unproven` when nothing
/// proves its sender (a forgery, or no check that holds). A list's mail
/// from a sender something proves, not an answer, is read for a refused
/// payment, a sign-in notice, something waiting on a site and, by its kind
/// alone, a payment (`payments::kind_of_list`): billers and banks send
/// these through mailing platforms, and they must never be taken for a
/// newsletter (the owner's rule of 16 December 2026).
pub fn kinds_in(card: &Card, code: Option<crate::codes::OneTimeCode>, unproven: bool, words: &Words) -> Vec<&'static str> {
    use crate::codes::CodeKind;
    use crate::payments::PaymentKind;
    let mut out = Vec::new();
    if let Some(code) = code.or_else(|| crate::codes::detect_message(&words.codes, card)) {
        out.push(match code.kind {
            CodeKind::Code => "code",
            CodeKind::Password => "password",
            CodeKind::PasswordReset => "password-reset",
            CodeKind::SignInLink => "sign-in-link",
            CodeKind::Confirmation => "confirmation",
        });
    }
    if card.shape.parts.iter().any(|(name, mime)| filters::attachment_kind(name, mime) == "calendar") {
        out.push("invitation");
    }
    if card.is_list {
        out.push("newsletter");
    }
    // The kinds of phase 2, by their words (Settings ▸ Words ▸ What a message is), each phrase's words
    // in any order, a few words apart, accents and endings aside (`phrase_in`).
    let head: String = card.excerpt.chars().take(KIND_HEAD).collect();
    let (subject_words, head_words) = (stems(&card.subject), stems(&head));
    let kinds = &words.kinds;
    // A phrase whose words are not all there is passed over at once.
    let held: std::collections::HashSet<&str> = subject_words.iter().chain(&head_words).map(String::as_str).collect();
    let stemmed = kinds.stems_of();
    let near = |list: &[String]| -> bool {
        list.iter().any(|phrase| {
            let made;
            let wanted = match stemmed.get(phrase) {
                Some(wanted) => wanted,
                None => {
                    made = stems(phrase);
                    &made
                }
            };
            wanted.iter().all(|w| held.contains(w.as_str())) && (stems_in(&subject_words, wanted) || stems_in(&head_words, wanted))
        })
    };
    // A refused payment: billers send it through mailing platforms, so a list's mail too, but only from a
    // sender something proves, and never an answer in a conversation (a person writing about it).
    let reply = card.headers.has("In-Reply-To") || words.replies.reply.iter().any(|p| card.subject.trim_start().to_lowercase().starts_with(&p.to_lowercase()));
    if !unproven && !reply && near(&kinds.payment_refused) {
        out.push("payment-refused");
    }
    // A list's mail counts as a proven sender's own, never an answer (as a refused payment).
    let plain = !card.is_list || (!unproven && !reply);
    if plain && out.iter().all(|k| !matches!(*k, "code" | "password" | "password-reset" | "sign-in-link")) && near(&kinds.sign_in_notice) {
        out.push("sign-in-notice");
    }
    if plain && near(&kinds.site_waits) {
        out.push("site-waits");
    }
    if near(&kinds.parcel) {
        out.push("parcel");
    }
    // A delivery report (RFC 3464) says itself whether delivery failed: "failed" only, never
    // "delayed" (it may still arrive) nor "delivered", whatever its subject. A report without
    // that part (a server's own wording): a daemon's subject, in any language of the words.
    let status = card.shape.parts.iter().any(|(_, mime)| mime.eq_ignore_ascii_case("message/delivery-status"));
    let daemon = from_daemon(card);
    let failed = if status { failed_report(card) } else { daemon && kinds.bounce.iter().any(|w| contains_word(&card.subject, w)) };
    if failed {
        out.push("bounce");
    }
    if near(&kinds.renewal) {
        out.push("renewal");
    }
    let payment = crate::payments::detect(words, card).map(|p| p.kind).or_else(|| (card.is_list && !unproven && !reply).then(|| crate::payments::kind_of_list(words, card)).flatten());
    if let Some(kind) = payment {
        out.push(match kind {
            PaymentKind::Received => "payment-received",
            PaymentKind::Paid => "payment-made",
            PaymentKind::Order => "order",
            PaymentKind::Bill => "bill",
            PaymentKind::Refund => "refund",
        });
    }
    out
}

/// Whether the message shows the conditions: all of them, or one. None never holds.
pub fn holds(when: &When, seen: &Seen) -> bool {
    let message = Message::new(seen.card(), seen.facts.clone());
    let each = |c: &Condition| holds_one(c, seen, &message);
    match when.join {
        Join::All => !when.conditions.is_empty() && when.conditions.iter().all(each),
        Join::Any => when.conditions.iter().any(each),
    }
}

/// "dgfip.finances.example" is "finances.example"'s; "notfinances.example" is not.
pub fn domain_matches(domain: &str, pattern: &str) -> bool {
    let (domain, pattern) = (domain.trim().to_ascii_lowercase(), pattern.trim().trim_start_matches('@').to_ascii_lowercase());
    !pattern.is_empty() && (domain == pattern || domain.ends_with(&format!(".{pattern}")))
}

/// The filter's field a condition of the same meaning reads.
fn filter_field(id: &str) -> Option<filters::Field> {
    use filters::Field;
    Some(match id {
        "from" => Field::From,
        "reply-to" => Field::ReplyTo,
        "to" => Field::To,
        "cc" => Field::Cc,
        "subject" => Field::Subject,
        "text" => Field::Body,
        "anywhere" => Field::Anywhere,
        "attachment" => Field::Attachment,
        "attachment-type" => Field::AttachmentType,
        "circle" => Field::Sender,
        "list" => Field::List,
        "size" => Field::Size,
        "date" => Field::Date,
        "weekday" => Field::Weekday,
        "hour" => Field::Hour,
        _ => return None,
    })
}

/// Whether a test turns its condition around ("does not contain"): then it
/// holds when none of its values does.
fn turned(test: &str) -> bool {
    matches!(test, "not-contains" | "is-not" | "missing")
}

fn holds_one(c: &Condition, seen: &Seen, message: &Message) -> bool {
    let values: Vec<&str> = c.value.iter().map(|v| v.trim()).filter(|v| !v.is_empty()).collect();
    let card = seen.card();
    // Any of the values (none for a test turned around), by `one`.
    let among = |one: &dyn Fn(&str) -> bool| if turned(&c.test) { !values.iter().any(|v| one(v)) } else { values.iter().any(|v| one(v)) };
    match (c.field.as_str(), c.test.as_str()) {
        ("sender", _) => seen.sender().is_some_and(|from| values.iter().any(|v| from.eq_ignore_ascii_case(v))),
        ("sender-domain", _) => seen.proven() && card.sender_domain().is_some_and(|domain| values.iter().any(|v| domain_matches(domain, v))),
        ("card", "exists") => !seen.cards.is_empty(),
        ("card", "missing") => seen.cards.is_empty(),
        ("card", _) => values.iter().any(|v| seen.cards.iter().any(|uid| uid == v)),
        ("account", _) => among(&|v| card.account.as_deref().is_some_and(|a| a == v)),
        ("subject", "has-words") => values.iter().any(|w| contains_word(&card.subject, w)),
        // Its first lines alone, as a project's route reads them (a route converted into a rule).
        ("text", "has-words-first") => values.iter().any(|w| contains_word(&card.excerpt, w)),
        ("text", "has-words") => values.iter().any(|w| contains_word(&card.excerpt, w) || (card.excerpt.chars().count() >= LONG && card.full_text().is_some_and(|t| contains_word(&t, w)))),
        ("topic", _) => among(&|v| seen.topic.as_deref() == Some(v)),
        ("project", _) => among(&|v| seen.projects.iter().any(|p| p == v)),
        ("kind", _) => among(&|v| seen.kinds.contains(&v)),
        ("moment", _) => among(&|v| seen.moments.contains(&v)),
        ("for-task", "exists") => !seen.tasks.is_empty(),
        ("for-task", "missing") => seen.tasks.is_empty(),
        ("for-letter", "exists") => !seen.letters.is_empty(),
        ("for-letter", "missing") => seen.letters.is_empty(),
        ("dealt-with", "exists") => seen.dealt,
        ("dealt-with", "missing") => !seen.dealt,
        ("refused-payment", "exists") => !seen.refused.is_empty(),
        ("refused-payment", "missing") => seen.refused.is_empty(),
        ("amount", test) => {
            let (Some(amount), Some(limit)) = (seen.amount.as_deref().and_then(|a| a.parse::<f64>().ok()), values.first().and_then(|v| v.replace(',', ".").parse::<f64>().ok())) else { return false };
            if test == "above" { amount > limit } else { amount < limit }
        }
        (field, test) => {
            let (Some(field), Some(test)) = (filter_field(field), filters::Test::parse(test)) else { return false };
            let condition = |value: &str| filters::Condition { field, test, value: value.to_string(), until: c.until.trim().to_string() };
            match field.value(test) {
                filters::Value::Nothing => condition("").matches(message),
                // Several days in one condition, as a filter says them ("sat,sun").
                filters::Value::Days => condition(&values.join(",")).matches(message),
                // A range: its first value and `until`.
                filters::Value::Dates | filters::Value::Times => values.first().is_some_and(|v| condition(v).matches(message)),
                _ if turned(c.test.as_str()) => !values.is_empty() && values.iter().all(|v| condition(v).matches(message)),
                _ => values.iter().any(|v| condition(v).matches(message)),
            }
        }
    }
}

/// The mailboxes servers send their delivery reports from: the daemon,
/// the postmaster, and Exchange's own system mailbox (the same name on
/// every Exchange server).
const DAEMONS: &[&str] = &["mailer-daemon@", "postmaster@", "microsoftexchange329e71ec88ae4615bbc36ab6ce41109e@"];

/// Whether a message comes from a server's daemon (`DAEMONS`), by its address.
pub(crate) fn from_daemon(card: &crate::card::Card) -> bool {
    card.from_address.as_deref().is_some_and(|a| DAEMONS.iter().any(|d| a.trim().to_ascii_lowercase().starts_with(d)))
}

/// Whether a delivery report says a delivery failed: its status part's
/// `Action: failed` (RFC 3464), read from the message's file.
fn failed_report(card: &crate::card::Card) -> bool {
    let Some(raw) = card.path.as_ref().and_then(|p| crate::files::read(p).ok()) else { return false };
    String::from_utf8_lossy(&raw).lines().any(|l| {
        let l = l.trim().to_ascii_lowercase();
        l.strip_prefix("action:").is_some_and(|v| v.trim() == "failed")
    })
}

/// A text's words, folded (case and accents aside), each without the
/// endings that only agree it ("rejetée", "rejetés", "declined": "rejet",
/// "declin"), for `phrase_in`.
pub fn stems(text: &str) -> Vec<String> {
    let folded: String = crate::text::fold(text).into_iter().collect();
    folded.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(stem).collect()
}

fn stem(word: &str) -> String {
    let mut out = word.to_string();
    for _ in 0..2 {
        if out.chars().count() > 4 && (out.ends_with('s') || out.ends_with('e') || out.ends_with('d')) {
            out.pop();
        }
    }
    out
}

/// How many other words may stand among a phrase's words.
const PHRASE_GAP: usize = 4;

/// Whether every word of `phrase` is among `words` (`stems`), in any order,
/// within a stretch of its own length and `PHRASE_GAP` words more: « paiement
/// rejeté » in « Votre paiement a été rejeté », « prélèvement rejeté » in
/// « tentative de prélèvement a malheureusement été rejetée ».
pub fn phrase_in(words: &[String], phrase: &str) -> bool {
    stems_in(words, &stems(phrase))
}

/// `phrase_in` with the phrase's words already made (`stems`).
pub(crate) fn stems_in(words: &[String], wanted: &[String]) -> bool {
    if wanted.is_empty() {
        return false;
    }
    let span = wanted.len() + PHRASE_GAP;
    (0..words.len()).filter(|&i| wanted.contains(&words[i])).any(|i| {
        let stretch = &words[i..words.len().min(i + span)];
        let mut left: Vec<&String> = stretch.iter().collect();
        wanted.iter().all(|w| match left.iter().position(|x| *x == w) {
            Some(at) => {
                left.remove(at);
                true
            }
            None => false,
        })
    })
}

/// How much of a message's first lines its kind's words are looked for in (characters).
const KIND_HEAD: usize = 400;

/// The characters of a card's text kept beside it: one this long may be cut
/// (`card::EXCERPT_LIMIT`), its whole text read then.
const LONG: usize = 6000;
