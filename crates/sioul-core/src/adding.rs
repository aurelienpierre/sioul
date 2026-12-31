// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Add…: something new, tied to the thing it is made from (AddMenu.qml, on
//! every card). One table says, for each pair of kinds (the thing open, the
//! thing to make), what the new thing is made from: a message's sender as a
//! contact, its attachment as a paper, an event's day as the day a task is
//! due before. A pair the table does not name takes its kind's default: the
//! title of the thing open and a tie to it, nothing invented. A kind added
//! later needs one row here (and its form in the window), nothing else.
//!
//! The table is data, read by the window (`offers`) and written out in
//! docs/tasks.md, "What Add… makes from what".

use crate::links::Kind;
use serde::{Deserialize, Serialize};

/// What Add… can make, in the menu's order: every kind of thing Sioul ties
/// that a person makes (`links::object_kinds`, without drafts, calls and
/// texts, docs/tasks.md says why), and time spent. Never a rule:
/// a rule makes nothing from the thing open and is tied to nothing; it acts
/// on what comes later, so a message's menu (⋮) offers it, "For future mail
/// like this one…", beside what else acts on mail (docs/client.md, "A
/// message's menus").
pub const TARGETS: [&str; 18] = ["task", "event", "mail", "letter", "note", "contact", "person", "client", "project", "paper", "contract", "movement", "budget", "invoice", "supply", "bookmark", "site", "time"];

/// The kinds Sioul ties that Add… never makes, and why (docs/tasks.md).
pub const NEVER: [(Kind, &str); 3] = [
    // "A message" makes it: a draft is a message not sent yet.
    (Kind::Draft, "a message makes it"),
    // Calls and texts come from a phone's history, never from a form.
    (Kind::Call, "comes from a phone"),
    (Kind::Text, "comes from a phone"),
];

/// What a new thing is made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Uses {
    /// The default of a kind with a title: the title of the thing open, and the tie.
    Title,
    /// The default of a kind named after someone or something (a contact, a
    /// person, a site): nothing but the tie, the name left to type.
    Tie,
    /// A message's sender: their name and address.
    Sender,
    /// A message's first attachment, as the new thing's file (checked by the antivirus first).
    Attachment,
    /// What the message says, read by that kind's own reader: a task's
    /// subject, sender and project; a note's quote; a payment's payee,
    /// amount and day; a contract's subject and party.
    Message,
    /// A contact: writing to them, billing them, their name, them as the party.
    Contact,
    /// A client: billing them.
    Client,
    /// An event: a task to do before it, tied to it (« À faire avant »); a note or a message about it, its guests.
    Event,
    /// A task: a task to do before it (it waits for the new one); an event
    /// of its title as long as its estimate; time spent on it, in its
    /// project; a message about it.
    Task,
    /// A project: a task in it; time spent on it.
    Project,
    /// A note: a message that carries it.
    Note,
    /// What a text says, its words copied only now that you ask (docs/texts.md,
    /// "A text is an object"): a task's or an event's title its first line,
    /// whom it is with as a task's contact; a note's quote; a payment's
    /// amount and day, read from its words.
    Text,
    /// A text's other person: their number, in a new card.
    Number,
}

/// When a row holds: what the thing open must have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    Always,
    /// A message with a sender's address.
    Sender,
    /// A message whose sender is in none of your contacts.
    SenderUnknown,
    /// A message with an attachment.
    Attachment,
    /// A contact with a mail address.
    Address,
    /// A text from (or to) one whole number nobody in your contacts has.
    NumberUnknown,
}

/// One row of the table: from the kind `from` (None: any, the kind's
/// default), `to` is made from `uses` (None: never), when `when` holds, the
/// menu's words `words`.
#[derive(Debug, Clone, Copy)]
pub struct Row {
    pub from: Option<Kind>,
    pub to: &'static str,
    pub uses: Option<Uses>,
    pub when: When,
    pub words: &'static str,
}

const fn row(from: Kind, to: &'static str, uses: Uses, when: When, words: &'static str) -> Row {
    Row { from: Some(from), to, uses: Some(uses), when, words }
}

const fn never(from: Kind, to: &'static str) -> Row {
    Row { from: Some(from), to, uses: None, when: When::Always, words: "" }
}

const fn default(to: &'static str, uses: Option<Uses>) -> Row {
    Row { from: None, to, uses, when: When::Always, words: "" }
}

/// The table: the pairs that make something of their own first, then each
/// kind's default. The first row that matches the pair and holds decides.
pub const TABLE: &[Row] = &[
    // From a message.
    row(Kind::Mail, "task", Uses::Message, When::Always, "add-task"),
    never(Kind::Mail, "mail"),
    row(Kind::Mail, "letter", Uses::Sender, When::Sender, "add-letter-sender"),
    row(Kind::Mail, "note", Uses::Message, When::Always, "add-note"),
    row(Kind::Mail, "contact", Uses::Sender, When::SenderUnknown, "add-contact-sender"),
    row(Kind::Mail, "client", Uses::Sender, When::Sender, "add-client-sender"),
    row(Kind::Mail, "paper", Uses::Attachment, When::Attachment, "add-paper-attachment"),
    row(Kind::Mail, "contract", Uses::Message, When::Always, "add-contract"),
    row(Kind::Mail, "movement", Uses::Message, When::Always, "add-movement-message"),
    row(Kind::Mail, "invoice", Uses::Sender, When::Sender, "add-invoice-sender"),
    // From a text of one of your phones, or its conversation (its newest
    // text): never a message, a client or an invoice, which need a mail
    // address a text does not give.
    row(Kind::Text, "task", Uses::Text, When::Always, "add-task"),
    row(Kind::Text, "event", Uses::Text, When::Always, "add-event"),
    never(Kind::Text, "mail"),
    row(Kind::Text, "note", Uses::Text, When::Always, "add-note"),
    row(Kind::Text, "contact", Uses::Number, When::NumberUnknown, "add-contact-number"),
    row(Kind::Text, "movement", Uses::Text, When::Always, "add-movement-text"),
    // From a contact.
    row(Kind::Contact, "task", Uses::Contact, When::Always, "add-task"),
    row(Kind::Contact, "mail", Uses::Contact, When::Address, "add-mail-contact"),
    row(Kind::Contact, "event", Uses::Tie, When::Always, "add-event"),
    row(Kind::Contact, "person", Uses::Contact, When::Always, "add-person-contact"),
    row(Kind::Contact, "client", Uses::Contact, When::Always, "add-client-contact"),
    row(Kind::Contact, "contract", Uses::Contact, When::Always, "add-contract"),
    row(Kind::Contact, "invoice", Uses::Contact, When::Always, "add-invoice-contact"),
    // From a client.
    row(Kind::Client, "invoice", Uses::Client, When::Always, "add-invoice-client"),
    // From an event.
    // A task to do before it, tied as « À faire avant » (creation design §4).
    row(Kind::Event, "task", Uses::Event, When::Always, "add-task-before"),
    row(Kind::Event, "note", Uses::Event, When::Always, "add-note"),
    row(Kind::Event, "mail", Uses::Event, When::Always, "add-mail"),
    // From a task.
    // A task to do before it: under « Libère » of this one (creation design §3).
    row(Kind::Task, "task", Uses::Task, When::Always, "add-task-before"),
    row(Kind::Task, "event", Uses::Task, When::Always, "add-event"),
    row(Kind::Task, "mail", Uses::Task, When::Always, "add-mail"),
    row(Kind::Task, "time", Uses::Task, When::Always, "add-time-task"),
    // From a note.
    never(Kind::Note, "note"),
    row(Kind::Note, "mail", Uses::Note, When::Always, "add-mail"),
    // From a project.
    row(Kind::Project, "task", Uses::Project, When::Always, "add-task"),
    row(Kind::Project, "time", Uses::Project, When::Always, "add-time-project"),
    // Each kind's default.
    default("task", Some(Uses::Title)),
    default("event", Some(Uses::Title)),
    default("mail", Some(Uses::Title)),
    // A letter to write is addressed to someone: made from a message's
    // sender. One received has its address once its scan is read, at a
    // coming minute: "Link to…" ties it then.
    default("letter", None),
    default("note", Some(Uses::Title)),
    default("contact", Some(Uses::Tie)),
    default("person", Some(Uses::Tie)),
    // A client is a billing profile until the clients' store adopts it: it has
    // no address to tie to, and is found again by its mail address, so it is
    // made only from someone to bill (a message's sender, a contact).
    default("client", None),
    default("project", Some(Uses::Title)),
    default("paper", Some(Uses::Title)),
    default("contract", Some(Uses::Title)),
    default("movement", Some(Uses::Title)),
    default("budget", Some(Uses::Title)),
    // An invoice draft has no address before it is issued: it is tied by
    // its client alone, so it is made only from a client to bill.
    default("invoice", None),
    default("supply", Some(Uses::Title)),
    default("bookmark", Some(Uses::Title)),
    default("site", Some(Uses::Tie)),
    // Time spent has no address of its own: it is tied by its task or its project alone.
    default("time", None),
];

/// What the thing open has, as far as the table asks (`When`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Facts {
    /// A message with a sender's address.
    pub sender: bool,
    /// That sender is one of your contacts.
    pub sender_known: bool,
    /// A message with an attachment.
    pub attachment: bool,
    /// A contact with a mail address.
    pub address: bool,
    /// A text from (or to) one whole number.
    pub number: bool,
    /// That number is on one of your contacts' cards.
    pub number_known: bool,
}

impl When {
    fn holds(self, facts: &Facts) -> bool {
        match self {
            When::Always => true,
            When::Sender => facts.sender,
            When::SenderUnknown => facts.sender && !facts.sender_known,
            When::Attachment => facts.attachment,
            When::Address => facts.address,
            When::NumberUnknown => facts.number && !facts.number_known,
        }
    }
}

/// One entry of the menu: the kind to make, what it is made from, its words' id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Offer {
    pub kind: &'static str,
    pub uses: Uses,
    pub words: String,
}

/// What `to` is made from, from a thing of kind `from` with these facts;
/// None when it is not made from it.
pub fn recipe(from: Kind, to: &str, facts: &Facts) -> Option<Offer> {
    let row = TABLE.iter().find(|r| r.to == to && r.from.is_none_or(|k| k == from) && r.when.holds(facts))?;
    let uses = row.uses?;
    let words = if row.words.is_empty() { format!("add-{to}") } else { row.words.to_string() };
    Some(Offer { kind: TARGETS.iter().copied().find(|t| *t == to)?, uses, words })
}

/// Everything Add… offers from a thing of kind `from`, in the menu's order.
pub fn offers(from: Kind, facts: &Facts) -> Vec<Offer> {
    TARGETS.iter().filter_map(|to| recipe(from, to, facts)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Translator;

    fn ids(offers: &[Offer]) -> Vec<&'static str> {
        offers.iter().map(|o| o.kind).collect()
    }

    /// Every kind Sioul ties is either made by Add… or named in `NEVER` with
    /// why: a kind added to `links::Kind` later fails here until it has its row.
    #[test]
    fn every_kind_is_made_or_said_never() {
        for kind in crate::links::object_kinds() {
            let id = crate::chain::kind_id(kind);
            assert!(TARGETS.contains(&id) || NEVER.iter().any(|(k, _)| *k == kind), "{id} has no row in Add…'s table and no reason in NEVER");
            assert!(!(TARGETS.contains(&id) && NEVER.iter().any(|(k, _)| *k == kind)), "{id} is both made and never made");
        }
        // Each target has its default: a pair the table does not name still has an answer.
        for to in TARGETS {
            assert!(TABLE.iter().any(|r| r.from.is_none() && r.to == to), "{to} has no default");
        }
    }

    /// From a message: every kind but a message (Reply makes that), its
    /// sender as a contact only when unknown, its attachment as a paper when it has one.
    #[test]
    fn a_message_offers_every_kind_but_a_reply() {
        let facts = Facts { sender: true, sender_known: false, attachment: true, ..Facts::default() };
        let offered = offers(Kind::Mail, &facts);
        assert_eq!(ids(&offered), vec!["task", "event", "letter", "note", "contact", "person", "client", "project", "paper", "contract", "movement", "budget", "invoice", "supply", "bookmark", "site"]);
        let of = |kind: &str| offered.iter().find(|o| o.kind == kind).cloned().unwrap();
        assert_eq!((of("contact").uses, of("contact").words.as_str()), (Uses::Sender, "add-contact-sender"));
        assert_eq!((of("paper").uses, of("paper").words.as_str()), (Uses::Attachment, "add-paper-attachment"));
        assert_eq!(of("event").uses, Uses::Title);
        assert_eq!(of("person").uses, Uses::Tie);
        // A known sender: a contact is still offered, blank and tied; no attachment, the paper its subject.
        let plain = offers(Kind::Mail, &Facts { sender: true, sender_known: true, ..Facts::default() });
        let of = |kind: &str| plain.iter().find(|o| o.kind == kind).cloned().unwrap();
        assert_eq!((of("contact").uses, of("contact").words.as_str()), (Uses::Tie, "add-contact"));
        assert_eq!((of("paper").uses, of("paper").words.as_str()), (Uses::Title, "add-paper"));
        // No sender: nobody to bill, nor to write a letter to.
        assert!(!ids(&offers(Kind::Mail, &Facts::default())).iter().any(|k| ["invoice", "letter"].contains(k)));
    }

    /// A pair the table does not name takes its kind's default: the title
    /// and the tie, or the tie alone for a kind named after someone.
    #[test]
    fn a_pair_not_named_takes_the_default() {
        let offered = offers(Kind::Supply, &Facts::default());
        assert_eq!(ids(&offered), vec!["task", "event", "mail", "note", "contact", "person", "project", "paper", "contract", "movement", "budget", "supply", "bookmark", "site"]);
        assert!(offered.iter().all(|o| o.words == format!("add-{}", o.kind)));
        assert_eq!(recipe(Kind::Supply, "task", &Facts::default()).unwrap().uses, Uses::Title);
        assert_eq!(recipe(Kind::Supply, "person", &Facts::default()).unwrap().uses, Uses::Tie);
        assert!(recipe(Kind::Supply, "client", &Facts::default()).is_none());
        // Time spent from a task or a project only; a note never from a note.
        assert_eq!(recipe(Kind::Task, "time", &Facts::default()).unwrap().uses, Uses::Task);
        assert_eq!(recipe(Kind::Project, "time", &Facts::default()).unwrap().uses, Uses::Project);
        // A task to do before, from a task and from an event, one wording (creation design §3, §4).
        for from in [Kind::Task, Kind::Event] {
            let before = recipe(from, "task", &Facts::default()).unwrap();
            assert_eq!(before.words, "add-task-before", "{from:?}");
        }
        assert_eq!(offers(Kind::Task, &Facts::default())[0].kind, "task", "the first line on a task");
        assert!(recipe(Kind::Note, "note", &Facts::default()).is_none());
        assert!(recipe(Kind::Client, "invoice", &Facts::default()).is_some());
        assert!(recipe(Kind::Contact, "invoice", &Facts::default()).is_some());
        // A message to a contact with no mail address: about them, its recipients left to type.
        assert_eq!(recipe(Kind::Contact, "mail", &Facts { address: true, ..Facts::default() }).unwrap().uses, Uses::Contact);
        assert_eq!(recipe(Kind::Contact, "mail", &Facts::default()).unwrap().uses, Uses::Title);
    }

    /// Each kind Add… makes with an address of its own is tied as "Link to…"
    /// ties it (`work::tie_made` calls the same `link`): into a task, which
    /// syncs it to your other devices; from a message, never changed, into
    /// Sioul's own file, read from both ends.
    #[test]
    fn what_add_makes_is_tied_where_link_to_ties() {
        use crate::links::{Loaded, LocalLinks};
        let dir = std::env::temp_dir().join(format!("sioul-adding-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let task_file = dir.join("t.ics");
        std::fs::write(&task_file, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:t\r\nSUMMARY:Renew the lease\r\nEND:VTODO\r\nEND:VCALENDAR\r\n").unwrap();
        let task = crate::tasks::task_of_text(&std::fs::read_to_string(&task_file).unwrap(), &jiff::tz::TimeZone::UTC).map(|mut t| {
            t.key = task_file.display().to_string();
            t
        });
        let made = [
            ("contact", crate::links::contact_uri("newcard")),
            ("person", crate::links::person_uri("p-1")),
            ("project", crate::links::project_uri("garden")),
            ("paper", crate::links::paper_uri("p-2")),
            ("contract", crate::links::contract_uri("c-1")),
            ("movement", crate::links::movement_uri("m-1")),
            ("budget", crate::links::budget_whole_uri("home")),
            ("supply", crate::links::supply_uri("s-1")),
            ("bookmark", crate::bookmarks::uri("abcdefgh23456789")),
            ("site", crate::links::site_uri("bank")),
        ];
        let now = jiff::Zoned::now();
        let message = "mid:lease@example.org";
        for (kind, uri) in &made {
            assert!(TARGETS.contains(kind), "{kind}");
            let loaded = Loaded { tasks: task.clone().into_iter().collect(), ..Loaded::default() };
            let written = loaded.tie("sioul:task/t", uri, &now).unwrap_or_else(|| panic!("{kind}: into the task"));
            assert_eq!(written.kind, Kind::Task, "{kind}");
            assert!(written.text.contains(&crate::links::id_of(uri)), "{kind}: {}", written.text);
            assert_eq!(loaded.tie(message, uri, &now), None, "{kind}: a message holds no tie");
            let mut local = LocalLinks::default();
            local.add(message, uri, "link");
            let tied = Loaded { local, ..Loaded::default() };
            let world = tied.world();
            assert!(world.related(message).iter().any(|r| r.uri == world.canonical(uri)), "{kind}: seen from the message");
            assert!(world.related(uri).iter().any(|r| r.uri == message), "{kind}: seen from what was made");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// From a text (14 December 2026: "so we can turn an SMS into a
    /// task (or anything else) like we do for emails"): what it says for a
    /// task, an event, a note and a payment; its number to your contacts while
    /// no card has it; never a message, a client or an invoice, which need a
    /// mail address; never another text, which comes from a phone.
    #[test]
    fn a_text_makes_what_a_message_makes_but_mail() {
        let unknown = Facts { number: true, ..Facts::default() };
        let offered = offers(Kind::Text, &unknown);
        assert_eq!(ids(&offered), vec!["task", "event", "note", "contact", "person", "project", "paper", "contract", "movement", "budget", "supply", "bookmark", "site"]);
        let of = |offered: &[Offer], kind: &str| offered.iter().find(|o| o.kind == kind).cloned().unwrap();
        for kind in ["task", "event", "note", "movement"] {
            assert_eq!(of(&offered, kind).uses, Uses::Text, "{kind}");
        }
        assert_eq!((of(&offered, "contact").uses, of(&offered, "contact").words.as_str()), (Uses::Number, "add-contact-number"));
        assert_eq!(of(&offered, "movement").words, "add-movement-text");
        assert_eq!(of(&offered, "paper").uses, Uses::Title);
        // A number on a card already, or no whole number (a short one, a name): a blank card, tied.
        for facts in [Facts { number: true, number_known: true, ..Facts::default() }, Facts::default()] {
            assert_eq!((of(&offers(Kind::Text, &facts), "contact").uses, of(&offers(Kind::Text, &facts), "contact").words.as_str()), (Uses::Tie, "add-contact"));
        }
        for never in ["mail", "client", "invoice", "time", "text"] {
            assert!(recipe(Kind::Text, never, &unknown).is_none(), "{never}");
        }
    }

    /// Add… never makes a rule, from anything (13 December 2026): a message's
    /// ⋮ offered "Make a rule from this…" while Add… offered "A rule for mail
    /// like this one", the same editor twice in one card. A rule acts on mail
    /// to come, so it lives in ⋮ alone ("For future mail like this one…").
    #[test]
    fn add_never_makes_a_rule() {
        assert!(!TARGETS.contains(&"rule"));
        assert!(TABLE.iter().all(|r| r.to != "rule"));
        let all = Facts { sender: true, sender_known: false, attachment: true, address: true, number: true, number_known: false };
        for from in crate::links::object_kinds() {
            assert!(recipe(from, "rule", &all).is_none(), "{from:?}");
        }
    }

    /// Every entry's words are in every language Sioul speaks.
    #[test]
    fn every_entry_has_its_words() {
        let all = Facts { sender: true, sender_known: false, attachment: true, address: true, number: true, number_known: false };
        for (language, _) in crate::i18n::LANGUAGES {
            let say = Translator::new(language);
            for from in crate::links::object_kinds() {
                for facts in [all.clone(), Facts::default()] {
                    for offer in offers(from, &facts) {
                        assert!(say.own(&offer.words).is_some(), "{language} lacks {}", offer.words);
                    }
                }
            }
        }
    }
}
