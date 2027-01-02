// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Several agendas (docs/client.md, "Several agendas"): what each one is,
//! which of them reach you now, and which of them warn when their events
//! overlap.
//!
//! An agenda is a calendar or a task list (a `vdir` collection of
//! calendars), named by its place, "account/id". Each says whose it is, its
//! owner alone (yours, a person's, or made by a program: `Owner`; a child's
//! ways come from that person's relation), what it is for (the areas' three switches: work alone follows the
//! work hours), when a personal one reaches you (all day, or outside work
//! hours), and what you may do with it (read and write, read only, or its
//! availability only: busy times without a title, a place or notes).
//!
//! What you said is kept in the configuration, `[agenda.calendars."<place>"]`,
//! one field each, and travels with the settings (docs/database.md); every
//! field you did not say comes from what Sioul can see (`Agenda::of`). An
//! agenda that is not yours is shown, never holds your time
//! (`agenda::Occurrence::holds_time`), and warns of overlaps only as the
//! matrix says (`Matrix`). One agenda for availability only is read only
//! for every writer (`vdir::calendar_read_only`, `agenda::guard`), and its
//! events carry no details from the moment they are read
//! (`agenda::file_occurrences_as`).
//!
//! The filter (`Override`, `shown`) decides which agendas the views draw:
//! what the hours admit (a work agenda only in work hours), unless you
//! turned some on or off, which holds until work's hours change.

use crate::areas::{Area, Time};
use crate::config::Config;
use crate::vdir::{self, Collection, Kind};
use jiff::Zoned;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Whose an agenda is, as its readers ask it: yours, a person's (by their
/// relation), or made by a program (`Shared`, the word the settings keep for it).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Whose {
    #[default]
    Yours,
    /// A child's: one agenda per child, often shared with another parent.
    Child,
    /// Another parent's, shared for what that parent is busy with.
    Parent,
    /// A partner's.
    Partner,
    /// Someone else's own: a co-worker's, a friend's (24 November 2026): one
    /// of your people, a name typed, or nobody named.
    Someone,
    /// Nobody's time: a program makes it (the cards' birthdays, a calendar
    /// of holidays, one read by its address, Sioul's own copies).
    Shared,
}

/// Whose an agenda is, as the person chooses it (28 December 2026): the
/// owner alone. Whether it is a child's, a partner's or another parent's
/// comes from that person's own page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owner {
    Me,
    /// One of your people, by id (docs/persons.md).
    Person(String),
    /// A contact who is none of your people, by their card's name.
    Contact(String),
    /// Made by a program: nobody's time.
    Program,
    /// Nothing said: as its server says, else yours (`Agenda::of`).
    Unsaid,
}

impl Owner {
    /// The words the settings keep for it (`whose`, `role`, `person`,
    /// `name`; none: taken out), each one a Sioul 0.6 reads with the same
    /// behaviour. None for a person who is not here.
    pub fn words(&self, persons: &crate::persons::Persons) -> Option<[(&'static str, Option<String>); 4]> {
        let words = |whose: Option<Whose>, someone: bool, person: Option<String>, name: Option<String>| {
            Some([("whose", whose.map(|w| w.id().to_string())), ("role", someone.then(|| Whose::Someone.id().to_string())), ("person", person), ("name", name)])
        };
        match self {
            Owner::Me => words(Some(Whose::Yours), false, None, None),
            Owner::Program => words(Some(Whose::Shared), false, None, None),
            Owner::Unsaid => words(None, false, None, None),
            Owner::Contact(name) => words(Some(Whose::Shared), true, None, Some(name.trim().to_string()).filter(|n| !n.is_empty())),
            Owner::Person(id) if id == crate::persons::ME => words(Some(Whose::Yours), false, None, None),
            Owner::Person(id) => {
                let person = persons.get(id)?;
                let whose = Whose::of_relation(person.relation()).unwrap_or(Whose::Someone);
                let someone = whose == Whose::Someone;
                words(Some(if someone { Whose::Shared } else { whose }), someone, Some(person.id.clone()), Some(person.name.clone()))
            }
        }
    }
}

/// Where an agenda's owner comes from (`Agenda::owner_from`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum OwnerFrom {
    /// Your word, in the settings.
    Said,
    /// Its server: someone else's, or made by a program there.
    Server,
    /// Nothing says otherwise.
    #[default]
    Default,
}

impl Whose {
    /// In the order the filter's groups come.
    pub const ALL: [Whose; 6] = [Whose::Yours, Whose::Child, Whose::Parent, Whose::Partner, Whose::Someone, Whose::Shared];

    pub fn id(self) -> &'static str {
        match self {
            Whose::Yours => "yours",
            Whose::Child => "child",
            Whose::Parent => "parent",
            Whose::Partner => "partner",
            Whose::Someone => "someone",
            Whose::Shared => "shared",
        }
    }

    pub fn parse(text: &str) -> Option<Whose> {
        Whose::ALL.into_iter().find(|w| w.id() == text.trim().to_ascii_lowercase())
    }

    /// Another person's own agenda: a partner's, another parent's, someone
    /// else's (a co-worker's, a friend's). Its events
    /// are theirs: they tell you nothing (`reminders`, but an invitation in it
    /// you accepted) and are never your present moment nor your day (`now`,
    /// the Porch, the home card); the Agenda and that person's page show them.
    /// Never one a program makes (the cards' birthdays), whose alarms still
    /// come; nor a child's, whose holder is told (`holders`).
    pub fn another_person(self) -> bool {
        matches!(self, Whose::Partner | Whose::Parent | Whose::Someone)
    }

    /// A person's agenda: a child's, a partner's, another parent's, someone else's.
    pub fn a_person(self) -> bool {
        self == Whose::Child || self.another_person()
    }

    /// Whose an agenda is by its person's relation (docs/persons.md); none
    /// while their page says no relation.
    pub fn of_relation(relation: crate::persons::Relation) -> Option<Whose> {
        use crate::persons::Relation;
        match relation {
            Relation::Unsaid => None,
            Relation::Me => Some(Whose::Yours),
            Relation::Child => Some(Whose::Child),
            Relation::Partner => Some(Whose::Partner),
            Relation::OtherParent => Some(Whose::Parent),
            Relation::Parent | Relation::Kin | Relation::Helped => Some(Whose::Someone),
        }
    }
}

/// What you may do with an agenda.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    /// Read and write: what its server allows unless you say less.
    #[default]
    Write,
    /// Read only: its server's rights, or your choice (which an extension's
    /// door alone writes past, into a calendar chosen for it:
    /// `agenda::as_extension_door`).
    Read,
    /// Its busy times only, never a title, a place or notes, whatever its
    /// server sends; nothing on it is written but by an extension's door,
    /// into a calendar chosen for it (`agenda::as_extension_door`).
    Availability,
}

impl Access {
    pub fn id(self) -> &'static str {
        match self {
            Access::Write => "write",
            Access::Read => "read",
            Access::Availability => "availability",
        }
    }

    pub fn parse(text: &str) -> Option<Access> {
        [Access::Write, Access::Read, Access::Availability].into_iter().find(|a| a.id() == text.trim().to_ascii_lowercase())
    }
}

/// When a personal agenda reaches you.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reaches {
    #[default]
    AllDay,
    /// Only outside work hours.
    OutsideWork,
}

impl Reaches {
    pub fn id(self) -> &'static str {
        match self {
            Reaches::AllDay => "all-day",
            Reaches::OutsideWork => "outside-work",
        }
    }

    pub fn parse(text: &str) -> Option<Reaches> {
        [Reaches::AllDay, Reaches::OutsideWork].into_iter().find(|r| r.id() == text.trim().to_ascii_lowercase())
    }
}

/// When an agenda reaches you, by the hours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reach {
    Always,
    /// A work agenda: in work hours alone; its events' reminders wait while work rests.
    WorkHours,
    /// A personal agenda you keep out of your work hours.
    OutsideWork,
}

/// What you said of one agenda, each field unsaid until you say it
/// (`[agenda.calendars."<place>"]`). Words, read leniently: a word this
/// Sioul does not know is unsaid, never an error that would stop the
/// configuration from reading.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    /// "yours", "child", "parent", "partner", "shared"; someone else's is
    /// written "shared" here with `role` beside it (`Said::whose_word`). An
    /// older Sioul reads a word it does not know as unsaid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whose: Option<String>,
    /// The role a newer Sioul reads where `whose` keeps the word an older
    /// one knows (24 November 2026): `role = "someone"` beside `whose =
    /// "shared"` is someone else's agenda (a co-worker's, a friend's). A Sioul
    /// 0.1.0 skips it and reads "shared": theirs, never its busy time nor its
    /// plan (its reminders still come there), the nearest it knows; with
    /// "someone" in `whose` it would have read unsaid, so yours. Read only
    /// while `whose` says "shared": an older Sioul that changes `whose` leaves
    /// it behind, unread while `whose` says another word, and read again if
    /// `whose` is set back to "shared" there (second review: rare, said).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Whose name: a child's above all ("Léa").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What it is for: "work", "admin", "household", "leisure", joined by "+".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    /// "all-day" or "outside-work", for a personal agenda.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reaches: Option<String>,
    /// "write", "read", "availability".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<String>,
    /// A child's agenda: the other parent who may take its events, by name
    /// and address (part 3, `holders`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_address: Option<String>,
    /// How that parent answers: "sioul", their Sioul reads this agenda and
    /// answers in it; "mail", by an invitation (unsaid: by mail).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_answers: Option<String>,
    /// Who usually takes each kind of its events ("dentist" = "other"):
    /// `[agenda.calendars."<place>".holders]`, proposed for each new one.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub holders: BTreeMap<String, String>,
    /// An agenda for availability: "shown" shows what its events say (their
    /// titles), still read only; unsaid, plain busy bands (part 4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub titles: Option<String>,
    /// A list of tasks kept out of your plan (`"no"`; decision 25 of 26
    /// November 2026, review R7): its tasks stay on the Tasks page, and take
    /// no time in the plan, Now, the Day nor the Week; unsaid, in the plan.
    /// Your word, whatever your hours. A Sioul before it passes over the
    /// field and plans them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    /// Whose it is, as a person of `persons` (docs/persons.md), by id: `name`
    /// beside it keeps their name for older versions. Unsaid, `name` is
    /// matched to a person of its relation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
    /// A child's agenda: the other parent as a person, by id; `parent` keeps
    /// their name, `parent_address` where invitations go.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_person: Option<String>,
    /// "Counts as busy time", your word (26 November 2026): "yes" or "no"
    /// (`busy_time`). Where its server keeps the mark (`schedule-calendar-transp`:
    /// Nextcloud, Murena) and the agenda is yours, the word waits here only
    /// until its server has it, then the server keeps it alone, so that its own
    /// setting and this switch are one. A Sioul 0.1.0 skips it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub busy_time: Option<String>,
    /// Left out of What comes and of the phone's home card (`"no"`), unless
    /// you tick it in the filter: events that a task already stands for (the
    /// bins' collections). The Day, the Week and the Month show it. Unsaid,
    /// in it. A Sioul before it passes over the field and shows them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub what_comes: Option<String>,
    /// « It names the people I care for » (`"yes"`; 31 December 2026, a care
    /// practice's appointments): outside Sioul's window its events say no
    /// title nor place (`Care`), and neither AI agents nor rules read it.
    /// Unsaid, as any other. A Sioul before it passes over the field and
    /// says the titles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub care: Option<String>,
}

impl Said {
    /// The fields an agenda's settings may write.
    pub const FIELDS: [&'static str; 15] = ["whose", "name", "area", "reaches", "access", "parent", "parent_address", "parent_answers", "titles", "person", "parent_person", "role", "busy_time", "what_comes", "care"];

    /// "Counts as busy time" as you said it (`busy_time`); None unsaid, or a word this Sioul does not know.
    pub fn busy_word(&self) -> Option<bool> {
        match self.busy_time.as_deref().map(|w| w.trim().to_ascii_lowercase()) {
            Some(w) if w == "yes" => Some(true),
            Some(w) if w == "no" => Some(false),
            _ => None,
        }
    }

    /// Whose it is, as said: `whose`, or `role` where `whose` says "shared"
    /// (someone else's: `Said::role`); None when unsaid or a word this Sioul
    /// does not know.
    pub fn whose_word(&self) -> Option<Whose> {
        let whose = self.whose.as_deref().and_then(Whose::parse)?;
        match self.role.as_deref().and_then(Whose::parse) {
            Some(Whose::Someone) if whose == Whose::Shared => Some(Whose::Someone),
            _ => Some(whose),
        }
    }

    /// Whose it is as said, its person's relation deciding over the role
    /// word beside it (their page says it once), with that person; the word
    /// alone when nobody here is named. None when unsaid.
    pub fn whose_with<'a>(&self, persons: &'a crate::persons::Persons) -> Option<(Whose, Option<&'a crate::persons::Person>)> {
        use crate::persons::Relation;
        let word = self.whose_word()?;
        let person = match word {
            Whose::Yours | Whose::Shared => return Some((word, None)),
            Whose::Child => persons.of_agenda(self, Relation::Child),
            Whose::Partner => persons.of_agenda(self, Relation::Partner),
            Whose::Parent => persons.of_agenda(self, Relation::OtherParent),
            // By key alone: a name typed is matched to nobody.
            Whose::Someone => self.person.as_deref().map(str::trim).filter(|id| !id.is_empty()).and_then(|id| persons.get(id)),
        };
        let whose = person.and_then(|p| Whose::of_relation(p.relation())).filter(|w| w.a_person()).unwrap_or(word);
        Some((whose, person))
    }
}

/// How the other parent of a child's agenda answers (`Said::parent_answers`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Answers {
    /// By an invitation Sioul drafts, which leaves when you send it.
    #[default]
    Mail,
    /// In their own Sioul, which reads this agenda: no mail.
    Sioul,
}

impl Answers {
    pub fn id(self) -> &'static str {
        match self {
            Answers::Mail => "mail",
            Answers::Sioul => "sioul",
        }
    }

    pub fn parse(text: &str) -> Option<Answers> {
        [Answers::Mail, Answers::Sioul].into_iter().find(|a| a.id() == text.trim().to_ascii_lowercase())
    }
}

/// One agenda as it is now: what you said of it, the rest by default.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Agenda {
    /// Its place, "account/id".
    pub id: String,
    pub account: String,
    pub name: String,
    /// "#4c6b5c", its server's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
    /// It takes events; tasks.
    pub events: bool,
    pub tasks: bool,
    pub whose: Whose,
    /// Where that comes from: your word, its server, or neither.
    pub owner_from: OwnerFrom,
    /// Whose name, when said ("Léa"); "" for yours. Their person's name when
    /// one is theirs (`with_persons`).
    pub person: String,
    /// Whose it is as a person, by id (`persons`); "" when none is.
    pub person_id: String,
    pub area: Area,
    pub reaches: Reaches,
    pub access: Access,
    /// Its server lets you read it only: read and write is not offered.
    pub server_read_only: bool,
    /// A child's agenda: the other parent, by name and address ("" unsaid),
    /// and how they answer (`holders`).
    pub parent: String,
    pub parent_address: String,
    pub parent_answers: Answers,
    /// The other parent as a person, by id; "" when none is.
    pub parent_person: String,
    /// Who usually takes each kind of a child's events.
    pub standing: BTreeMap<crate::holders::Kind, crate::holders::Who>,
    /// For availability: its events' titles shown, by your word (`Said::titles`); off, plain bands.
    pub titles: bool,
    /// Its tasks in your plan (`Said::plan`): unsaid, yes.
    pub in_plan: bool,
    /// Its events in What comes (`Said::what_comes`): unsaid, yes.
    pub in_what_comes: bool,
    /// It names the people you care for (`Said::care`): unsaid, no.
    pub care: bool,
    /// What you said of it, field by field.
    pub said: Said,
    /// A calendar of busy blocks Sioul keeps for one of your availabilities
    /// (`availability::Availability::mirrors`): derived from your own events,
    /// no agenda of yours to compare, filter, plan around or pick from.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub mirror: bool,
    /// Whether it counts as your busy time, and why (`busy_time`): the one
    /// value its events are read with for your busy time, your plan, your
    /// availability and do-not-disturb's "While busy".
    pub busy_time: BusyTime,
}

impl Agenda {
    /// One collection as an agenda: `said` over the defaults. An agenda in an
    /// account for work alone is for work (its own area, or that of the mail
    /// account of the same address, when either says so); one its server says
    /// is someone else's is that person's, named as their server names them;
    /// one a program makes (`made_by_a_program`) or that its server keeps
    /// read only without saying whose is nobody's; one read only is for its
    /// availability only when its server gives its busy times alone
    /// (`Collection::busy_only`), or its events carry no details
    /// (`carries_details`); everything else is yours, personal, all day,
    /// read and write. Read and
    /// write is never more than the server allows.
    pub fn of(collection: &Collection, said: &Said, config: &Config, server_read_only: bool, details: &dyn Fn() -> bool) -> Agenda {
        // A calendar subscribed by its address (`subscribed`): made by a program unless said, read only, never written.
        let subscribed = collection.account == vdir::SUBSCRIBED;
        let mirror = is_mirror(config, &collection.account, &collection.id);
        // Someone else's, shared with you (its server's owner, else Nextcloud's name: `Collection::shared_by`),
        // is that person's unless you said whose it is (28 December 2026).
        let shared_by = if subscribed { None } else { collection.shared_by() };
        let (whose, owner_from) = match said.whose_word() {
            Some(word) => (word, OwnerFrom::Said),
            None if subscribed || mirror => (Whose::Shared, OwnerFrom::Default),
            None if made_by_a_program(&collection.id) => (Whose::Shared, OwnerFrom::Server),
            None if shared_by.is_some() => (Whose::Someone, OwnerFrom::Server),
            None if server_read_only => (Whose::Shared, OwnerFrom::Server),
            None => (Whose::Yours, OwnerFrom::Default),
        };
        let area = said.area.as_deref().and_then(Area::parse).unwrap_or_else(|| if work_account(config, &collection.account) { Area::WORK } else { Area::PERSONAL });
        let reaches = said.reaches.as_deref().and_then(Reaches::parse).unwrap_or_default();
        let access = match said.access.as_deref().and_then(Access::parse) {
            Some(Access::Availability) if subscribed => Access::Availability,
            _ if subscribed => Access::Read,
            // Its server gives its busy times alone: nothing more, whatever you said.
            _ if server_read_only && collection.busy_only() => Access::Availability,
            Some(Access::Write) | None if server_read_only => {
                if said.access.is_none() && !details() {
                    Access::Availability
                } else {
                    Access::Read
                }
            }
            Some(chosen) => chosen,
            None => Access::Write,
        };
        // Whose name: what you said, else its owner as its server names them.
        let person = if whose == Whose::Yours {
            String::new()
        } else {
            said.name.as_deref().map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).or_else(|| shared_by.filter(|_| owner_from == OwnerFrom::Server && whose == Whose::Someone)).unwrap_or_default()
        };
        let mut agenda = Agenda {
            id: place(collection),
            account: collection.account.clone(),
            name: collection.name.clone(),
            colour: collection.color.clone(),
            events: collection.holds("VEVENT"),
            tasks: collection.holds("VTODO"),
            whose,
            owner_from,
            person,
            person_id: String::new(),
            area,
            reaches,
            access,
            server_read_only,
            parent: String::new(),
            parent_address: String::new(),
            parent_answers: said.parent_answers.as_deref().and_then(Answers::parse).unwrap_or_default(),
            parent_person: String::new(),
            standing: BTreeMap::new(),
            titles: said.titles.as_deref().is_some_and(|t| t.trim().eq_ignore_ascii_case("shown")),
            in_plan: !said.keeps_out_of_plan(),
            in_what_comes: !said.keeps_out_of_what_comes(),
            care: config.unread || said.names_people_cared_for(),
            said: said.clone(),
            mirror,
            busy_time: BusyTime::default(),
        };
        agenda.read_child_fields();
        agenda.busy_time = busy_time(&agenda, config, vdir::calendar_server(&collection.account, &collection.id));
        agenda
    }

    /// What a child's agenda alone says (the other parent, who usually takes
    /// each kind of its events), read from your words; nothing for any other.
    fn read_child_fields(&mut self) {
        let child = self.whose == Whose::Child;
        let word = |field: &Option<String>| if child { field.as_deref().map(str::trim).unwrap_or_default().to_string() } else { String::new() };
        self.parent = word(&self.said.parent);
        self.parent_address = word(&self.said.parent_address);
        self.parent_person = String::new();
        self.standing = if child { self.said.holders.iter().filter_map(|(k, w)| Some((crate::holders::Kind::parse(k)?, crate::holders::Who::parse(w)?))).collect() } else { BTreeMap::new() };
    }

    /// Not yours: shown, warned of as the matrix says, never holding your time.
    pub fn theirs(&self) -> bool {
        self.whose != Whose::Yours
    }

    /// Whose it is, in words, where its events show as someone's (24
    /// November 2026: an event's card, the Agenda's rows, the agents'
    /// `agenda`): "Sam's agenda" for a child's, a partner's, another parent's
    /// or someone else's that names a person, "A partner's agenda" for one
    /// that names none; "" for yours and for one a program makes.
    pub fn whose_words(&self, tr: &crate::i18n::Translator) -> String {
        let mut args = crate::i18n::args();
        match self.whose {
            Whose::Yours | Whose::Shared => String::new(),
            _ if !self.person.trim().is_empty() => {
                args.set("person", self.person.trim().to_string());
                tr.text("agenda-of-person", Some(&args))
            }
            whose => {
                args.set("whose", whose.id().to_string());
                tr.text("agenda-of-role", Some(&args))
            }
        }
    }

    /// Its busy times only.
    pub fn busy(&self) -> bool {
        self.access == Access::Availability
    }

    /// Nothing on it is written.
    pub fn read_only(&self) -> bool {
        self.access != Access::Write
    }

    /// For work alone: it follows the work hours.
    pub fn for_work(&self) -> bool {
        self.area.work && !self.area.admin && !self.area.leisure && !self.area.household
    }

    /// When it reaches you: a work agenda in work hours; a personal one all
    /// day, or outside work hours when you said so; one for work and for
    /// you, all day.
    pub fn reach(&self) -> Reach {
        if self.for_work() {
            Reach::WorkHours
        } else if !self.area.work && self.reaches == Reaches::OutsideWork {
            Reach::OutsideWork
        } else {
            Reach::Always
        }
    }

    /// The filter's group: whose, and whose person ("child", their id), else
    /// whose name, case and accents aside ("child", "lea"): two agendas of one
    /// child are one group whatever their names' spelling.
    pub fn group(&self) -> (Whose, String) {
        (self.whose, if self.person_id.is_empty() { crate::persons::key(&self.person) } else { self.person_id.clone() })
    }

    /// Its persons (docs/persons.md): whose it is (`Said::whose_with`: its
    /// key, else its name matched to a person of its relation), that
    /// person's relation giving a child's ways, and, a child's, the other
    /// parent (`Said::parent_person`; with no key, `parent` matched to a
    /// child's other parent), each shown by their person's name now. A key
    /// that names nobody here gives nobody (`Persons::of_agenda`). Nothing is
    /// written.
    pub fn with_persons(mut self, persons: &crate::persons::Persons) -> Agenda {
        let Some((whose, person)) = self.said.whose_with(persons) else { return self };
        if whose != self.whose {
            self.whose = whose;
            self.read_child_fields();
        }
        if let Some(person) = person {
            self.person_id = person.id.clone();
            self.person = person.name.clone();
        }
        if self.whose == Whose::Child
            && let Some(parent) = persons.parent_of_agenda(&self.said)
        {
            self.parent_person = parent.id.clone();
            self.parent = parent.name.clone();
        }
        self
    }
}

/// A collection's place, "account/id", as everything names it.
pub fn place(collection: &Collection) -> String {
    format!("{}/{}", collection.account, collection.id)
}

/// Each agenda's address, by place (shared availability, design §3.2): a
/// calendar on a server, its collection's address as sync knows it
/// (`vdir::State::url`); a calendar read by its address, that address. What
/// a card's `FBURL` or `CALURI` line is compared with (`together::owners`).
/// Reads each calendar's sync state: off the window's thread.
pub fn addresses(collections: &[Collection], config: &Config) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = collections
        .iter()
        .filter(|c| c.kind == Kind::Calendars && c.account != vdir::SUBSCRIBED)
        .filter_map(|c| Some((place(c), Some(vdir::State::load(&c.state_path()).url).filter(|u| !u.trim().is_empty())?)))
        .collect();
    out.extend(config.agenda.subscriptions.iter().filter(|(_, s)| !s.url.trim().is_empty()).map(|(id, s)| (crate::subscribed::place(id), s.url.clone())));
    out
}

/// When each agenda was last read whole, by place, Unix seconds; none if
/// never: a calendar on a server as sync knows it (`vdir::State::pulled`), a
/// calendar read by its address as its last read says (`subscribed::Fetched::as_of`).
/// What `together::theirs` says an answer rests on. Reads each one's state:
/// off the window's thread.
pub fn last_read(collections: &[Collection], config: &Config) -> BTreeMap<String, Option<i64>> {
    let mut out: BTreeMap<String, Option<i64>> = collections.iter().filter(|c| c.kind == Kind::Calendars && c.account != vdir::SUBSCRIBED).map(|c| (place(c), vdir::State::load(&c.state_path()).pulled)).collect();
    out.extend(config.agenda.subscriptions.keys().map(|id| (crate::subscribed::place(id), crate::subscribed::Fetched::load(id).as_of())));
    out
}

/// `addresses` and `last_read` at once, each calendar's sync state read once
/// (review 29 R29-19: the planner's every reload read them twice).
pub fn addresses_and_read(collections: &[Collection], config: &Config) -> (BTreeMap<String, String>, BTreeMap<String, Option<i64>>) {
    let mut addresses = BTreeMap::new();
    let mut read = BTreeMap::new();
    for c in collections.iter().filter(|c| c.kind == Kind::Calendars && c.account != vdir::SUBSCRIBED) {
        let state = vdir::State::load(&c.state_path());
        if !state.url.trim().is_empty() {
            addresses.insert(place(c), state.url.clone());
        }
        read.insert(place(c), state.pulled);
    }
    for (id, s) in &config.agenda.subscriptions {
        if !s.url.trim().is_empty() {
            addresses.insert(crate::subscribed::place(id), s.url.clone());
        }
        read.insert(crate::subscribed::place(id), crate::subscribed::Fetched::load(id).as_of());
    }
    (addresses, read)
}

/// Whether an account is for work alone: its own area says so, or the mail
/// account of the same address says so (a mail address left unsaid counts
/// for nothing here: an agenda left unsaid stays yours, all day).
fn work_account(config: &Config, account: &str) -> bool {
    let only_work = |area: Option<&str>| area.and_then(Area::parse).is_some_and(|a| a.work && !a.admin && !a.leisure && !a.household);
    let Some(own) = config.every_account().find(|a| a.id == account) else { return false };
    if only_work(own.area.as_deref()) {
        return true;
    }
    let Some(address) = own.address.as_deref().map(str::trim).filter(|a| !a.is_empty()) else { return false };
    config.every_account().filter(|a| a.id != account && a.address.as_deref().is_some_and(|other| other.trim().eq_ignore_ascii_case(address))).any(|a| only_work(a.area.as_deref()))
}

/// Whether an agenda is offered in a filter of agendas (the Agenda's and the
/// Tasks page's): never a calendar of busy blocks Sioul keeps for an
/// availability (`Agenda::mirror`, known by the availability's own setting,
/// never by its name), whose events are your own events again and are never
/// drawn (`availability::mirror_places`); the person's word of 15 December
/// 2026: « Heures prises » offered in the filter. Agenda ⚙ ▸ Your agendas
/// still lists it.
pub fn in_filter(agenda: &Agenda) -> bool {
    !agenda.mirror
}

/// Whether a calendar is one of busy blocks Sioul keeps for an availability
/// (its mirrors, and the calendar of the single share of before).
pub fn is_mirror(config: &Config, account: &str, id: &str) -> bool {
    config.agenda.availabilities.iter().flat_map(|a| a.mirrors.iter()).any(|m| m.account == account && m.calendar == id)
        || config.agenda.availability.as_ref().is_some_and(|single| single.account == account && !single.calendar.is_empty() && single.calendar == id)
}

/// Every agenda here, by account then name: the calendars and the task lists.
pub fn all(config: &Config) -> Vec<Agenda> {
    vdir::collections(Kind::Calendars).iter().map(|c| agenda_of(c, config)).collect()
}

/// The agendas as the configuration says now (`read_config`).
pub fn current() -> Vec<Agenda> {
    all(&read_config())
}

/// One collection as an agenda, with the configuration given.
pub fn agenda_of(collection: &Collection, config: &Config) -> Agenda {
    let id = place(collection);
    let said = config.agenda.calendars.get(&id).cloned().unwrap_or_default();
    let server = vdir::server_read_only(&collection.account, &collection.id);
    let mut agenda = Agenda::of(collection, &said, config, server, &|| carries_details(&collection.dir)).with_persons(&crate::persons::Persons::cached());
    // Its person's relation may have said more than the word: its busy time follows the owner.
    agenda.busy_time = busy_time(&agenda, config, vdir::calendar_server(&collection.account, &collection.id));
    agenda
}

/// What the readers of a calendar's events need of its agenda, the
/// configuration read as it is now (`read_config`): its place, whether it is
/// someone else's, for its availability only, for work alone.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Marks {
    pub id: String,
    pub name: String,
    pub theirs: bool,
    pub busy: bool,
    pub work: bool,
    /// It takes none of your time as a whole: an agenda of yours that does
    /// not count as your busy time (`busy_time`, its one switch); one not
    /// yours, as before the switch, when its server says so
    /// (`vdir::calendar_transparent`) or it is a calendar subscribed by its
    /// address you did not say holds your own engagements
    /// (`subscribed::takes_no_time`), so that a child's events still meet
    /// yours in the matrix of conflicts.
    pub transparent: bool,
    /// Not yours, and you said it counts as your busy time (`Occurrence::counted`).
    pub counted: bool,
    /// A personal agenda you keep out of your work hours (`Reach::OutsideWork`).
    pub outside_work: bool,
    /// A child's agenda.
    pub child: bool,
    /// Another person's own agenda: a partner's, another parent's (`Whose::another_person`).
    pub other_person: bool,
    /// For availability, its events' titles shown by your word (`Agenda::titles`).
    pub titles: bool,
    /// It names the people you care for (`Said::care`).
    pub care: bool,
    /// Yours by ownership, for Sioul's usual reminder (review R1 of 28
    /// November 2026): an agenda of yours whose server does not say someone
    /// else owns it (`vdir::State::owned`), or that you said is yours. Write
    /// access is no ownership: a calendar someone else shares with you to
    /// write is not one.
    pub authored: bool,
    /// The addresses its account is known by (`agenda::account_addresses`):
    /// a meeting one of your other addresses organizes is a guest's copy
    /// here (`agenda::guest_copy`). Empty when unknown.
    pub addresses: Vec<String>,
}

impl Said {
    /// Its tasks kept out of your plan (`plan = "no"`).
    pub fn keeps_out_of_plan(&self) -> bool {
        self.plan.as_deref().is_some_and(|p| p.trim().eq_ignore_ascii_case("no"))
    }

    /// It names the people you care for (`care = "yes"`).
    pub fn names_people_cared_for(&self) -> bool {
        self.care.as_deref().is_some_and(|c| c.trim().eq_ignore_ascii_case("yes"))
    }

    /// Left out of What comes unless you tick it there (`what_comes = "no"`).
    pub fn keeps_out_of_what_comes(&self) -> bool {
        self.what_comes.as_deref().is_some_and(|w| w.trim().eq_ignore_ascii_case("no"))
    }
}

/// The agendas and lists that name the people you care for (`Said::care`),
/// by the folder their files are in: what says nothing of them outside
/// Sioul's window, whatever it holds of them, asks here.
#[derive(Debug, Clone, Default)]
pub struct Care {
    folders: BTreeSet<std::path::PathBuf>,
}

impl Care {
    pub fn of(config: &Config) -> Care {
        // Settings there and never read (`unread_config`): any of them may be one.
        if config.unread {
            return Care { folders: vdir::collections(Kind::Calendars).into_iter().map(|c| c.dir).collect() };
        }
        // None said, as nearly always: no folder is asked of the disk.
        if !config.agenda.calendars.values().any(Said::names_people_cared_for) {
            return Care::default();
        }
        Care { folders: vdir::collections(Kind::Calendars).into_iter().filter(|c| config.agenda.calendars.get(&place(c)).is_some_and(Said::names_people_cared_for)).map(|c| c.dir).collect() }
    }

    /// Whether the event or the task kept in the file `key` is in one of them.
    pub fn holds(&self, key: &str) -> bool {
        !self.folders.is_empty() && Path::new(key).parent().is_some_and(|folder| self.folders.contains(folder))
    }

    pub fn is_empty(&self) -> bool {
        self.folders.is_empty()
    }

    /// The time blocks of the tasks of these lists say no more than those tasks, whatever calendar
    /// they are in (`Occurrence::care`).
    pub(crate) fn mark_blocks(&self, events: &mut [crate::agenda::Occurrence], pass: &crate::files::Pass) {
        if self.folders.is_empty() || events.iter().all(|e| e.task.is_empty()) {
            return;
        }
        let theirs: BTreeSet<String> = vdir::collections_in(Kind::Calendars, pass).into_iter().filter(|c| self.folders.contains(&c.dir) && c.holds("VTODO")).flat_map(|c| c.items_with_metadata_in(pass)).filter_map(|(path, meta)| uid_kept(&path, (meta.len(), meta.modified().ok()), || pass.read_to_string(&path).ok())).collect();
        for event in events.iter_mut().filter(|e| theirs.contains(&e.task)) {
            event.care = true;
        }
    }
}

/// The UID a task's file holds, kept by the file's length and time: the agenda asks it of every task of
/// these lists at each of its readings, and opens those changed alone. One that does not read is asked again.
fn uid_kept(path: &Path, stamp: (u64, Option<std::time::SystemTime>), read: impl FnOnce() -> Option<String>) -> Option<String> {
    type Kept = BTreeMap<std::path::PathBuf, ((u64, Option<std::time::SystemTime>), Option<String>)>;
    static KEPT: Mutex<Kept> = Mutex::new(BTreeMap::new());
    if let Some((_, uid)) = KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(path).filter(|(s, _)| *s == stamp && stamp.1.is_some()) {
        return uid.clone();
    }
    let uid = crate::lines::unfold(&read()?).iter().find_map(|l| l.strip_prefix("UID:").map(|uid| uid.trim().to_string()));
    KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(path.to_path_buf(), (stamp, uid.clone()));
    uid
}

/// The places of the agendas left out of What comes by default
/// (`Said::what_comes`): the phone's home card leaves them out too.
pub fn out_of_what_comes(config: &Config) -> BTreeSet<String> {
    config.agenda.calendars.iter().filter(|(_, said)| said.keeps_out_of_what_comes()).map(|(place, _)| place.clone()).collect()
}

/// The places of the lists whose tasks you keep out of your plan
/// (`Said::plan`, review R7): the plan lays none of their tasks
/// (`plan::Settings::out_of_plan`), the Tasks page lists them all the same.
pub fn out_of_plan(config: &Config) -> BTreeSet<String> {
    config.agenda.calendars.iter().filter(|(_, said)| said.keeps_out_of_plan()).map(|(place, _)| place.clone()).collect()
}

/// The marks of a collection's agenda (`Marks`).
pub fn marks_of(collection: &Collection) -> Marks {
    marks_of_in(collection, &read_config(), &crate::files::Pass::new())
}

/// `marks_of`, the configuration read once for every calendar, in a pass
/// (`files::Pass`): each calendar's state and its account's addresses asked
/// of the disk once for the whole look (perf, 16 December 2026: the
/// reminders' minute read the configuration and every account's addresses
/// again for each calendar).
pub fn marks_of_in(collection: &Collection, config: &Config, pass: &crate::files::Pass) -> Marks {
    let agenda = agenda_of(collection, config);
    let counts = agenda.busy_time.counts;
    let transparent = if !agenda.theirs() {
        !counts
    } else {
        // A calendar subscribed by its address takes none of your time unless you said it is yours (F41);
        // nor does one someone else shares with you, write access or not (`Collection::shared_by`: since
        // 15 December 2026 it is theirs by its owner, and its events, never yours, never remind you as yours).
        let shared_with_you = collection.account != vdir::SUBSCRIBED && collection.shared_by().is_some();
        !counts && (vdir::calendar_transparent_in(&collection.account, &collection.id, pass) || shared_with_you || (collection.account == vdir::SUBSCRIBED && crate::subscribed::takes_no_time(config, &collection.id)))
    };
    // Yours by ownership (review R1): by your word, else unless its server says someone else owns it.
    let authored = agenda.whose == Whose::Yours && (agenda.said.whose_word() == Some(Whose::Yours) || vdir::calendar_server_in(&collection.account, &collection.id, pass).owned != Some(false));
    Marks { id: agenda.id.clone(), name: agenda.name.clone(), theirs: agenda.theirs(), busy: agenda.busy(), work: agenda.for_work(), transparent, counted: agenda.theirs() && counts, outside_work: agenda.reach() == Reach::OutsideWork, child: agenda.whose == Whose::Child, other_person: agenda.whose.another_person(), titles: agenda.titles, care: agenda.care, authored, addresses: crate::agenda::account_addresses_in(config, &collection.account, pass) }
}

// ---------------------------------------------------------------- counts as busy time

/// What a calendar's server says of it as a whole (`vdir::calendar_server`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Server {
    /// Its mark (`schedule-calendar-transp`, RFC 6638 §9.1): transparent
    /// (true) or opaque, where its server keeps one (Nextcloud, Murena).
    pub mark: Option<bool>,
    /// Whether it is yours, where its server says (`vdir::State::owned`).
    pub owned: Option<bool>,
}

/// Where an agenda's "Counts as busy time" comes from (`BusyTime::from`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BusySource {
    /// Nothing said: an agenda of yours counts, one you did not author does not.
    #[default]
    Default,
    /// Sioul's own copy of your busy times (`Agenda::mirror`): it would count
    /// them twice, not to be changed.
    Copy,
    /// A calendar of holidays: it acts through your days off alone.
    Holidays,
    /// Your word, kept in Sioul's settings: `Said::busy_time`, a subscribed
    /// calendar's `engagements`, the choices of the extensions writing into it.
    Word,
    /// Its server's mark, read at its last sync.
    Server,
}

/// Whether an agenda counts as your busy time: one value per agenda, its
/// one switch in Agenda ⚙ ▸ Your agendas, read by everything that counts
/// your busy time (`agenda::read_occurrences`: the plan, your availability
/// and its calendars of busy times, do-not-disturb's "While busy").
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct BusyTime {
    pub counts: bool,
    pub from: BusySource,
    /// Its server keeps the mark: the switch writes it there too, so that
    /// its server's free/busy (who invites you on a Nextcloud) says the same.
    pub server_keeps: bool,
    /// Your word differs from its server's mark: written there at the next sync.
    pub pending: bool,
    /// Nothing said, and its server keeps a mark that says otherwise (a
    /// child's or a shared agenda on your own Nextcloud, opaque by its
    /// default): its server's free/busy counts it when others invite you,
    /// Sioul does not; said on its row, never written there unasked.
    pub differs: bool,
}

impl BusyTime {
    /// Whether the switch may change it: never for Sioul's own copy nor a calendar of holidays.
    pub fn changeable(&self) -> bool {
        !matches!(self.from, BusySource::Copy | BusySource::Holidays)
    }
}

/// Whether `agenda` counts as your busy time (26 November 2026; the rule of
/// 22 November: another person's time is never yours by default; since 28
/// December your word turns it on for theirs too: their events then hold
/// your time, and still remind you of nothing):
/// 1. Sioul's own copy of your busy times never;
/// 2. a calendar subscribed by its address by your word (`engagements`), off
///    unless said; a calendar of holidays never (its days off act);
/// 3. your word (`Said::busy_time`), turned on its row; an extension's choices
///    (`[extensions.busy]`) decide its own events' marks alone, never the
///    calendar's value (review of edef0091, F7);
/// 4. an agenda of yours: its server's mark where its server keeps one
///    (Nextcloud's own "transparent" and this switch are one setting), else it
///    counts, unless its server says it is someone else's;
/// 5. a person's agenda, or one a program makes: not unless you said so.
pub fn busy_time(agenda: &Agenda, config: &Config, server: Server) -> BusyTime {
    let server_keeps = server.mark.is_some();
    let make = |counts: bool, from: BusySource| BusyTime { counts, from, server_keeps, pending: false, differs: false };
    if agenda.mirror {
        return make(false, BusySource::Copy);
    }
    if agenda.account == vdir::SUBSCRIBED {
        let id = agenda.id.strip_prefix(&format!("{}/", vdir::SUBSCRIBED)).unwrap_or(&agenda.id);
        return match config.agenda.subscriptions.get(id) {
            Some(feed) if feed.holidays().is_some() => make(false, BusySource::Holidays),
            Some(feed) if feed.engagements.is_some() => make(feed.engagements(), BusySource::Word),
            _ => make(false, BusySource::Default),
        };
    }
    if let Some(word) = agenda.said.busy_word() {
        // Its server's mark the other way: your word goes there at the next sync.
        return BusyTime { pending: server.mark == Some(word), ..make(word, BusySource::Word) };
    }
    match (agenda.whose, server.mark) {
        // A calendar a program makes (Nextcloud's birthdays from the cards): none of its events is
        // your time, and its server's opaque default counts nothing either: nothing to say of it.
        (Whose::Shared, _) => make(false, BusySource::Default),
        (Whose::Yours, Some(transparent)) => make(!transparent, BusySource::Server),
        (Whose::Yours, None) => make(server.owned != Some(false), BusySource::Default),
        // A person's its server counts (opaque) while nothing was said: said on its row.
        (_, Some(transparent)) => BusyTime { differs: !transparent, ..make(false, BusySource::Default) },
        (_, None) => make(false, BusySource::Default),
    }
}

/// The folder of Nextcloud's calendar of the cards' birthdays, which its server makes from them.
const BIRTHDAYS_FOLDER: &str = "contact_birthdays";
/// The start of the folders Nextcloud's apps make for themselves.
const APP_FOLDER_START: &str = "app-generated--";

/// Whether a program of its server, not a person, makes this calendar's
/// events, by its folder (`Collection::id`, its signs as `vdir::folder_id` writes them): Nextcloud's birthdays (made from
/// the cards) and its apps' own calendars; Google's holidays and birthdays,
/// and those added there by their address. Nobody's time unless you say whose
/// it is (`Agenda::of`).
pub fn made_by_a_program(folder: &str) -> bool {
    folder == BIRTHDAYS_FOLDER || folder.starts_with(APP_FOLDER_START) || GOOGLE_PROGRAMS.iter().any(|end| folder.ends_with(end))
}

/// The end of the folders of the calendars Google makes (`…@group.v.calendar.google.com`), or reads
/// at an address (`…@import.calendar.google.com`).
const GOOGLE_PROGRAMS: [&str; 2] = ["group_v_calendar_google_com", "import_calendar_google_com"];

/// The extensions' agendas written into the calendar at `place`
/// (`[extensions.calendars]`), as `"<extension>/<agenda>"`.
pub fn extension_agendas(config: &Config, place: &str) -> Vec<String> {
    config.extensions.calendars.iter().filter(|(_, p)| p.as_str() == place).map(|(key, _)| key.clone()).collect()
}

/// Whether you chose to keep an agenda from every writer: read only, or its
/// availability only (`[agenda.calendars."<place>"] access`). What its server
/// says is the sync state's (`vdir::server_read_only`).
pub fn chosen_read_only(account: &str, id: &str) -> bool {
    chosen_read_only_in(&read_config(), account, id)
}

/// `chosen_read_only`, the configuration read already (one read for every collection).
pub fn chosen_read_only_in(config: &Config, account: &str, id: &str) -> bool {
    config.unread || config.agenda.calendars.get(&format!("{account}/{id}")).and_then(|s| s.access.as_deref()).and_then(Access::parse).is_some_and(|a| a != Access::Write)
}

/// Whether a calendar's events say more than that their time is taken: any
/// place, notes or guest, or two different titles. A calendar shared for
/// its availability alone sends one word ("Busy", « Occupé ») or nothing.
/// None yet: it may say more later, so it counts as saying it. Read again
/// only when its folder changed (its time and count).
pub fn carries_details(dir: &Path) -> bool {
    type Seen = BTreeMap<PathBuf, (Option<std::time::SystemTime>, usize, bool)>;
    static SEEN: Mutex<Seen> = Mutex::new(BTreeMap::new());
    let items: Vec<PathBuf> = crate::files::read_dir(dir).into_iter().flatten().filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "ics")).collect();
    let time = crate::files::metadata(dir).and_then(|m| m.modified()).ok();
    if let Some((t, n, said)) = SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(dir)
        && *t == time
        && *n == items.len()
    {
        return *said;
    }
    let said = items_say_details(items.iter().filter_map(|p| crate::files::read_to_string(p).ok()));
    SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(dir.to_path_buf(), (time, items.len(), said));
    said
}

/// Whether these files' events say more than their times (`carries_details`).
fn items_say_details(texts: impl Iterator<Item = String>) -> bool {
    let mut titles = BTreeSet::new();
    let mut events = 0;
    for text in texts {
        let mut inside = false;
        for line in crate::lines::unfold(&text) {
            let upper = line.to_ascii_uppercase();
            if upper.starts_with("BEGIN:VEVENT") {
                inside = true;
                events += 1;
                continue;
            }
            if upper.starts_with("END:VEVENT") {
                inside = false;
                continue;
            }
            if !inside {
                continue;
            }
            let Some((head, value)) = line.split_once(':') else { continue };
            let name = head.split(';').next().unwrap_or_default().to_ascii_uppercase();
            let value = value.trim();
            match name.as_str() {
                "LOCATION" | "DESCRIPTION" | "ATTENDEE" | "URL" if !value.is_empty() => return true,
                "SUMMARY" => {
                    titles.insert(crate::lines::unescape(value).trim().to_lowercase());
                }
                _ => {}
            }
        }
    }
    events == 0 || titles.len() > 1
}

// ---------------------------------------------------------------- the configuration, as it is now

/// What stands for settings that are there and have never been read: nothing known of what you said,
/// so that every agenda is read as one that names the people you care for (`Care`), and none is
/// written (`chosen_read_only`), until they read.
fn unread_config() -> Arc<Config> {
    Arc::new(Config { unread: true, ..Config::default() })
}

/// The configuration as it is now, parsed again only when the file changed:
/// read at each calendar file, at each write (`chosen_read_only`). A file
/// younger than two seconds is compared byte for byte, as two writings of
/// one size within a tick of the clock look alike by their stamps. A file there
/// that does not read, and never did in this process: `unread_config`.
pub fn read_config() -> Arc<Config> {
    type Kept = Option<(PathBuf, u64, Option<std::time::SystemTime>, Vec<u8>, Arc<Config>)>;
    static KEPT: Mutex<Kept> = Mutex::new(None);
    // The settings as their file said when it last read (as the window's `config_parsed`).
    static LAST: Mutex<Option<(PathBuf, Arc<Config>)>> = Mutex::new(None);
    let last = |path: &Path| LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().filter(|(p, _)| p == path).map_or_else(unread_config, |(_, config)| Arc::clone(config));
    let path = crate::config::default_path();
    let meta = crate::files::metadata(&path).ok();
    let (size, time) = (meta.as_ref().map_or(0, crate::files::Metadata::len), meta.as_ref().and_then(|m| m.modified().ok()));
    let settled = time.is_some_and(|t| t.elapsed().is_ok_and(|age| age > std::time::Duration::from_secs(2)));
    // Looked up and compared under the lock, read and parsed outside it (I/O audit #12): this
    // runs at each calendar file and each write, on every thread that reads the calendars.
    if let Some((p, s, t, _, config)) = KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref()
        && *p == path
        && *s == size
        && *t == time
        && settled
    {
        return Arc::clone(config);
    }
    // A file there that did not read this time (held by an antivirus, a lock refused) is no profile
    // without settings: what it last said holds, and it is read again at the next ask.
    let bytes = match crate::files::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if meta.is_some() || e.kind() != std::io::ErrorKind::NotFound => return last(&path),
        Err(_) => Vec::new(),
    };
    {
        let mut kept = KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((p, _, _, b, config)) = kept.as_ref()
            && *p == path
            && *b == bytes
        {
            let config = Arc::clone(config);
            *kept = Some((path, size, time, bytes, Arc::clone(&config)));
            return config;
        }
    }
    let read = std::str::from_utf8(&bytes).ok().and_then(|text| toml::from_str::<Config>(text).ok()).map(|mut config| {
        // As `Config::load` makes it: sites apart, accounts switched off apart.
        config.settle();
        Arc::new(config)
    });
    // A text that does not parse (a mistake in a hand edit) forgets nothing either.
    let config = match read {
        Some(config) => {
            *LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((path.clone(), Arc::clone(&config)));
            config
        }
        None => last(&path),
    };
    *KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((path, size, time, bytes, Arc::clone(&config)));
    config
}

// ---------------------------------------------------------------- writing what you said

/// One field of an agenda's settings written into the configuration, its
/// comments kept; "" takes it out (back to the default). `field` is one of
/// `Said::FIELDS`; a word that does not read is refused.
pub fn set_field(path: &Path, id: &str, field: &str, value: &str) -> Result<(), String> {
    let value = value.trim();
    // Someone else's: "shared" in `whose`, which a Sioul 0.1.0 reads as theirs, and the role
    // beside it (`Said::role`); any other word takes the role out.
    if field == "whose" {
        let whose = if value.is_empty() { None } else { Some(Whose::parse(value).ok_or_else(|| format!("{value}: yours, child, parent, partner, someone or shared"))?) };
        let someone = whose == Some(Whose::Someone);
        let word = if someone { Some(Whose::Shared) } else { whose };
        return write_fields(path, id, &[("whose", word.map(|w| w.id().to_string())), ("role", someone.then(|| Whose::Someone.id().to_string()))]);
    }
    write_fields(path, id, &[(field, field_word(field, value)?)])
}

/// Whose an agenda is, chosen (`Owner`): its four words in one write of the
/// configuration, so that no reader finds half a choice.
pub fn set_owner(path: &Path, id: &str, owner: &Owner, persons: &crate::persons::Persons) -> Result<(), String> {
    let words = owner.words(persons).ok_or_else(|| format!("{owner:?}: nobody here"))?;
    write_fields(path, id, &words)
}

/// `set_owner`'s Undo: the four words as `was` said them, every other field
/// of the agenda left as it is now.
pub fn restore_owner(path: &Path, id: &str, was: &Said) -> Result<(), String> {
    write_fields(path, id, &[("whose", was.whose.clone()), ("role", was.role.clone()), ("person", was.person.clone()), ("name", was.name.clone())])
}

/// What turning an agenda's "Counts as busy time" wrote (`set_busy_time`),
/// for what follows it where it was turned.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BusyWritten {
    /// A calendar subscribed by its address: its own setting, `engagements`.
    pub subscribed: bool,
    /// The extensions writing into it, as (extension, its agenda), given the
    /// same choice (`[extensions.busy]`): their events are written again with
    /// it by the device that runs the extension, at once by the window that
    /// turned it, else at its next refresh (`extensions::door::plan`).
    pub extensions: Vec<(String, String)>,
    /// Its server keeps the mark (`schedule-calendar-transp`): the word goes
    /// there at once from the window that turned it when the network allows,
    /// else after the account's next sync (the window's `busytime::keep_account`).
    pub server_keeps: bool,
}

/// An agenda's "Counts as busy time" turned to `counts`, written where it is
/// kept, as its switch in Agenda ⚙ ▸ Your agendas writes it (the window's
/// `busytime::set`; an AI agent's `agenda_settings` goes through this one
/// door too): a calendar subscribed by its address, its `engagements`; any
/// other, your word (`busy_time`) and the same choice for the extensions
/// writing into it. None, nothing written, for an agenda not here or one the
/// switch does not change (Sioul's own copy, a calendar of holidays:
/// `BusyTime::changeable`).
pub fn set_busy_time(path: &Path, config: &Config, at: &str, counts: bool, tr: &crate::i18n::Translator) -> Result<Option<BusyWritten>, String> {
    let Some(collection) = vdir::collections(Kind::Calendars).into_iter().find(|c| place(c) == at) else { return Ok(None) };
    let agenda = agenda_of(&collection, config);
    if !agenda.busy_time.changeable() {
        return Ok(None);
    }
    if collection.account == vdir::SUBSCRIBED {
        crate::subscribed::set(path, &collection.id, "engagements", if counts { "true" } else { "false" }, tr)?;
        return Ok(Some(BusyWritten { subscribed: true, ..BusyWritten::default() }));
    }
    set_field(path, at, "busy_time", if counts { "yes" } else { "no" })?;
    // The extensions writing into it: the same choice, where a Sioul 0.1.0 reads it, on every device.
    let mut extensions = Vec::new();
    for key in extension_agendas(config, at) {
        if let Some((extension, its)) = key.split_once('/') {
            crate::config::set_extension_busy(path, extension, its, counts)?;
            extensions.push((extension.to_string(), its.to_string()));
        }
    }
    Ok(Some(BusyWritten { subscribed: false, extensions, server_keeps: agenda.busy_time.server_keeps }))
}

/// One field's word as it is written; none to take it out. Refused when it does not read.
fn field_word(field: &str, value: &str) -> Result<Option<String>, String> {
    Ok(match field {
        _ if value.is_empty() => None,
        "whose" => Some(Whose::parse(value).ok_or_else(|| format!("{value}: yours, child, parent, partner, someone or shared"))?.id().to_string()),
        "role" if value == Whose::Someone.id() => Some(value.to_string()),
        "role" => return Err(format!("{value}: someone, or nothing")),
        "name" => Some(value.to_string()),
        "area" => Some(Area::parse(value).ok_or_else(|| format!("{value}: work, admin, household, leisure, joined by +"))?.id()),
        "reaches" => Some(Reaches::parse(value).ok_or_else(|| format!("{value}: all-day or outside-work"))?.id().to_string()),
        "access" => Some(Access::parse(value).ok_or_else(|| format!("{value}: write, read or availability"))?.id().to_string()),
        "parent" => Some(value.to_string()),
        "parent_address" => Some(crate::compose::address_of(value).ok_or_else(|| format!("{value}: not an address"))?),
        "parent_answers" => Some(Answers::parse(value).ok_or_else(|| format!("{value}: mail or sioul"))?.id().to_string()),
        // A person of `persons`, by id (docs/persons.md).
        "person" | "parent_person" => Some(value.to_string()),
        "titles" if value.eq_ignore_ascii_case("shown") => Some("shown".to_string()),
        "titles" => return Err(format!("{value}: shown, or nothing")),
        "busy_time" if value.eq_ignore_ascii_case("yes") || value.eq_ignore_ascii_case("no") => Some(value.to_ascii_lowercase()),
        "busy_time" => return Err(format!("{value}: yes, no, or nothing")),
        // Its tasks kept out of your plan (review R7): "no", or nothing for in it.
        "plan" if value.eq_ignore_ascii_case("no") => Some("no".to_string()),
        "plan" => return Err(format!("{value}: no, or nothing")),
        // Its events left out of What comes: "no", or nothing for in it.
        "what_comes" if value.eq_ignore_ascii_case("no") => Some("no".to_string()),
        "what_comes" => return Err(format!("{value}: no, or nothing")),
        // It names the people you care for: "yes", or nothing.
        "care" if value.eq_ignore_ascii_case("yes") => Some("yes".to_string()),
        "care" => return Err(format!("{value}: yes, or nothing")),
        _ => return Err(format!("{field}: not a field of an agenda")),
    })
}

/// Fields of an agenda's settings, each written or (none) taken out, in one write of the file.
fn write_fields(path: &Path, id: &str, fields: &[(&str, Option<String>)]) -> Result<(), String> {
    edit_agenda_table(path, "calendars", |calendars| {
        for (field, written) in fields {
            let Some(text) = written else {
                if let Some(table) = calendars.get_mut(id).and_then(toml_edit::Item::as_table_like_mut) {
                    table.remove(field);
                }
                continue;
            };
            if !calendars.contains_key(id) {
                let mut table = toml_edit::Table::new();
                table.set_implicit(false);
                calendars.insert(id, toml_edit::Item::Table(table));
            }
            let table = calendars.get_mut(id).and_then(toml_edit::Item::as_table_like_mut).ok_or_else(|| format!("{id}: not a table"))?;
            table.insert(field, toml_edit::value(text.as_str()));
        }
        if calendars.get(id).and_then(toml_edit::Item::as_table_like).is_some_and(|table| table.is_empty()) {
            calendars.remove(id);
        }
        Ok(())
    })
}

/// Who usually takes a kind of a child agenda's events (`Said::holders`):
/// "me", "other"; none takes your word out (each one asked then).
pub fn set_standing(path: &Path, id: &str, kind: crate::holders::Kind, who: Option<crate::holders::Who>) -> Result<(), String> {
    edit_agenda_table(path, "calendars", |calendars| {
        if who.is_some() && !calendars.contains_key(id) {
            let mut table = toml_edit::Table::new();
            table.set_implicit(false);
            calendars.insert(id, toml_edit::Item::Table(table));
        }
        let Some(table) = calendars.get_mut(id).and_then(toml_edit::Item::as_table_like_mut) else { return Ok(()) };
        match who {
            Some(who) => {
                if !table.contains_key("holders") {
                    let mut holders = toml_edit::Table::new();
                    holders.set_implicit(false);
                    table.insert("holders", toml_edit::Item::Table(holders));
                }
                let holders = table.get_mut("holders").and_then(toml_edit::Item::as_table_like_mut).ok_or_else(|| format!("{id}: holders is not a table"))?;
                holders.insert(kind.id(), toml_edit::value(who.id()));
            }
            None => {
                if let Some(holders) = table.get_mut("holders").and_then(toml_edit::Item::as_table_like_mut) {
                    holders.remove(kind.id());
                    if holders.is_empty() {
                        table.remove("holders");
                    }
                }
            }
        }
        if table.is_empty() {
            calendars.remove(id);
        }
        Ok(())
    })
}

/// Where your stand-ins of a kind go (`[agenda.stand_ins]`, an agenda's
/// place); none: your personal agenda (`holders::stand_in_agenda`).
pub fn set_stand_in_agenda(path: &Path, kind: crate::holders::Kind, place: Option<&str>) -> Result<(), String> {
    edit_agenda_table(path, "stand_ins", |table| {
        match place.map(str::trim).filter(|p| !p.is_empty()) {
            Some(place) => {
                table.insert(kind.id(), toml_edit::value(place));
            }
            None => {
                table.remove(kind.id());
            }
        }
        Ok(())
    })
}

/// How many months after a held event of a kind its follow-up comes
/// (`[agenda.rhythms]`); none: the kind's own (`holders::Kind::rhythm`), 0 none at all.
pub fn set_rhythm(path: &Path, kind: crate::holders::Kind, months: Option<u32>) -> Result<(), String> {
    edit_agenda_table(path, "rhythms", |table| {
        match months {
            Some(months) => {
                table.insert(kind.id(), toml_edit::value(i64::from(months.min(60))));
            }
            None => {
                table.remove(kind.id());
            }
        }
        Ok(())
    })
}

/// A named set of agendas for the filter (research/agendas.md §6,
/// recommendation 17, after Fantastical's sets and TimeTree's filters,
/// §3): `[agenda.sets."Tom and Léa"]`, its agendas by place, and Sioul's own
/// times that bring it by themselves (`SET_TIMES`); never a
/// place, which would need tracking. It travels with the settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Set {
    #[serde(default)]
    pub agendas: Vec<String>,
    /// In these times it is what the filter shows unless you say; none: chosen by hand alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub times: Vec<String>,
}

/// The times a set may come with: Sioul's own, never a place.
pub const SET_TIMES: [&str; 4] = ["work", "admin", "household", "leisure"];

/// The set the time brings now, the first by name: one tied to `time`
/// (the hours' word: "work", "admin", "household", "leisure", "work+admin" for both).
pub fn set_of_time<'a>(sets: &'a BTreeMap<String, Set>, time: &str) -> Option<(&'a String, &'a Set)> {
    sets.iter().find(|(_, set)| set.times.iter().any(|t| time.split('+').any(|now| now == t)))
}

/// A set written by its name, or taken out (none); the times kept to Sioul's own.
pub fn set_set(path: &Path, name: &str, set: Option<&Set>) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("a set needs a name".into());
    }
    edit_agenda_table(path, "sets", |sets| {
        match set {
            Some(set) => {
                let mut table = toml_edit::Table::new();
                table.set_implicit(false);
                table.insert("agendas", toml_edit::value(set.agendas.iter().map(String::as_str).collect::<toml_edit::Array>()));
                let times: toml_edit::Array = set.times.iter().filter(|t| SET_TIMES.contains(&t.as_str())).map(String::as_str).collect();
                if !times.is_empty() {
                    table.insert("times", toml_edit::value(times));
                }
                sets.insert(name, toml_edit::Item::Table(table));
            }
            None => {
                sets.remove(name);
            }
        }
        Ok(())
    })
}

/// Your availability's one share of before written (`[agenda.availability]`),
/// or taken out (none): the window's way until it moves to the list
/// (`put_availability`); read once and moved by `config::migrate_availability`.
pub fn set_availability(path: &Path, availability: Option<&crate::availability::Single>) -> Result<(), String> {
    crate::filelock::with_lock(path, || {
        let mut doc = crate::config::read_document(path)?;
        if !doc.contains_key("agenda") {
            if availability.is_none() {
                return Ok(());
            }
            doc["agenda"] = toml_edit::table();
        }
        let agenda = doc["agenda"].as_table_mut().ok_or_else(|| format!("{}: agenda is not a table", path.display()))?;
        match availability {
            Some(availability) => {
                let text = toml::to_string(availability).map_err(|e| e.to_string())?;
                let table: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| e.to_string())?;
                let mut table = table.as_table().clone();
                table.set_implicit(false);
                agenda.insert("availability", toml_edit::Item::Table(table));
            }
            None => {
                agenda.remove("availability");
            }
        }
        if agenda.is_empty() {
            doc.remove("agenda");
        }
        // `[agenda]` changed: said to every view of the agendas by the writer (`changes::config_kinds`).
        crate::config::write_document(path, &doc)?;
        Ok(())
    })
}

// ---------------------------------------------------------------- your availabilities

/// The list `[[agenda.availabilities]]` of a document, made when `make` (else
/// none when it is not there). A list written inline (by hand) becomes a
/// list of tables, its elements as they were.
pub(crate) fn availabilities_in(doc: &mut toml_edit::DocumentMut, make: bool) -> Result<Option<&mut toml_edit::ArrayOfTables>, String> {
    if !doc.contains_key("agenda") {
        if !make {
            return Ok(None);
        }
        doc["agenda"] = toml_edit::table();
    }
    let agenda = doc["agenda"].as_table_mut().ok_or("agenda is not a table")?;
    match agenda.get("availabilities") {
        None if !make => return Ok(None),
        None => {
            agenda.insert("availabilities", toml_edit::Item::ArrayOfTables(toml_edit::ArrayOfTables::new()));
        }
        Some(toml_edit::Item::Value(toml_edit::Value::Array(elements))) => {
            let mut tables = toml_edit::ArrayOfTables::new();
            for element in elements.iter() {
                let inline = element.as_inline_table().ok_or("agenda.availabilities: not a list of tables")?;
                tables.push(inline.clone().into_table());
            }
            agenda.insert("availabilities", toml_edit::Item::ArrayOfTables(tables));
        }
        Some(toml_edit::Item::ArrayOfTables(_)) => {}
        Some(_) => return Err("agenda.availabilities: not a list of tables".into()),
    }
    Ok(agenda.get_mut("availabilities").and_then(toml_edit::Item::as_array_of_tables_mut))
}

/// A list of words as TOML.
fn words_array(words: &[String]) -> toml_edit::Array {
    words.iter().map(String::as_str).collect()
}

/// An availability's own fields written into its table; what this Sioul
/// does not know of it (a newer one's fields) kept as it was.
fn set_availability_fields(table: &mut toml_edit::Table, availability: &crate::availability::Availability) {
    table.insert("id", toml_edit::value(availability.id.as_str()));
    table.insert("name", toml_edit::value(availability.name.as_str()));
    table.insert("agendas", toml_edit::value(words_array(&availability.agendas)));
    let words: Vec<(&String, &String)> = availability.words.iter().filter(|(_, w)| !w.trim().is_empty()).collect();
    if words.is_empty() {
        table.remove("words");
    } else {
        let mut inline = toml_edit::InlineTable::new();
        for (place, word) in words {
            inline.insert(place.as_str(), word.trim().into());
        }
        table.insert("words", toml_edit::value(inline));
    }
    // The placeholders' words, by agenda (`Availability::not_busy`): none, the field taken out.
    let not_busy: Vec<(&String, Vec<String>)> = availability.not_busy.iter().map(|(place, words)| (place, words.iter().map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).collect::<Vec<_>>())).filter(|(_, words)| !words.is_empty()).collect();
    if not_busy.is_empty() {
        table.remove("not_busy");
    } else {
        let mut inline = toml_edit::InlineTable::new();
        for (place, words) in not_busy {
            inline.insert(place.as_str(), toml_edit::Value::Array(words_array(&words)));
        }
        table.insert("not_busy", toml_edit::value(inline));
    }
    table.insert("rounding", toml_edit::value(i64::from(availability.rounding)));
    table.insert("horizon", toml_edit::value(i64::from(availability.days_ahead())));
    table.insert("closing", toml_edit::value(availability.closing));
    // Times for you count as busy unless switched off: only `false` is written.
    if availability.counts_for_you() {
        table.remove("for_you");
    } else {
        table.insert("for_you", toml_edit::value(false));
    }
}

fn set_mirror_fields(table: &mut toml_edit::Table, mirror: &crate::availability::Mirror) {
    table.insert("account", toml_edit::value(mirror.account.as_str()));
    table.insert("calendar", toml_edit::value(mirror.calendar.as_str()));
    table.insert("transparent", toml_edit::value(mirror.transparent));
}

fn set_share_fields(table: &mut toml_edit::Table, share: &crate::availability::Share) {
    for (field, text) in [("audience", &share.audience), ("who", &share.who), ("way", &share.way), ("account", &share.account), ("link", &share.link), ("made", &share.made)] {
        table.insert(field, toml_edit::value(text.trim()));
    }
}

/// What a table holds at a field, as text.
fn text_at<'t>(table: &'t toml_edit::Table, field: &str) -> &'t str {
    table.get(field).and_then(toml_edit::Item::as_str).unwrap_or_default()
}

fn mirror_of(table: &toml_edit::Table) -> crate::availability::Mirror {
    crate::availability::Mirror { account: text_at(table, "account").into(), calendar: text_at(table, "calendar").into(), transparent: table.get("transparent").and_then(toml_edit::Item::as_bool).unwrap_or(false) }
}

fn share_of(table: &toml_edit::Table) -> crate::availability::Share {
    let text = |field: &str| text_at(table, field).to_string();
    crate::availability::Share { audience: text("audience"), who: text("who"), way: text("way"), account: text("account"), link: text("link"), made: text("made") }
}

/// The list of tables at `name` in `table`, made when not there (an inline one becoming tables).
fn tables_at<'t>(table: &'t mut toml_edit::Table, name: &str) -> Result<&'t mut toml_edit::ArrayOfTables, String> {
    if let Some(toml_edit::Item::Value(toml_edit::Value::Array(elements))) = table.get(name) {
        let mut tables = toml_edit::ArrayOfTables::new();
        for element in elements.iter() {
            tables.push(element.as_inline_table().ok_or_else(|| format!("{name}: not a list of tables"))?.clone().into_table());
        }
        table.insert(name, toml_edit::Item::ArrayOfTables(tables));
    }
    if !table.contains_key(name) {
        table.insert(name, toml_edit::Item::ArrayOfTables(toml_edit::ArrayOfTables::new()));
    }
    table.get_mut(name).and_then(toml_edit::Item::as_array_of_tables_mut).ok_or_else(|| format!("{name}: not a list of tables"))
}

/// The element of `list` that `matches`, its fields set by `set`; added when none does.
fn put_element(list: &mut toml_edit::ArrayOfTables, matches: impl Fn(&toml_edit::Table) -> bool, set: impl Fn(&mut toml_edit::Table)) {
    let found = list.iter().position(|t| matches(t));
    match found {
        Some(at) => {
            if let Some(table) = list.get_mut(at) {
                set(table);
            }
        }
        None => {
            let mut table = toml_edit::Table::new();
            set(&mut table);
            list.push(table);
        }
    }
}

/// An availability as a table of its own, its mirrors and shares within.
pub(crate) fn availability_table(availability: &crate::availability::Availability) -> toml_edit::Table {
    let mut table = toml_edit::Table::new();
    set_availability_fields(&mut table, availability);
    let mut mirrors = toml_edit::ArrayOfTables::new();
    for mirror in &availability.mirrors {
        let mut one = toml_edit::Table::new();
        set_mirror_fields(&mut one, mirror);
        mirrors.push(one);
    }
    if !mirrors.is_empty() {
        table.insert("mirrors", toml_edit::Item::ArrayOfTables(mirrors));
    }
    let mut shares = toml_edit::ArrayOfTables::new();
    for share in &availability.shares {
        let mut one = toml_edit::Table::new();
        set_share_fields(&mut one, share);
        shares.push(one);
    }
    if !shares.is_empty() {
        table.insert("shares", toml_edit::Item::ArrayOfTables(shares));
    }
    table
}

/// One availability of the list changed by `change` (by its id), under the
/// file's lock; the list made when `make`, taken out once empty, and the
/// settings' format marked (`config::FORMAT`). An unknown id is said.
fn edit_availability(path: &Path, id: &str, make: bool, change: impl FnOnce(&mut toml_edit::ArrayOfTables) -> Result<(), String>) -> Result<(), String> {
    if id.trim().is_empty() {
        return Err("an availability needs its id".into());
    }
    crate::filelock::with_lock(path, || {
        let mut doc = crate::config::read_document(path)?;
        let Some(list) = availabilities_in(&mut doc, make).map_err(|e| format!("{}: {e}", path.display()))? else { return Err(format!("{id}: no such availability")) };
        change(list)?;
        let empty = list.is_empty();
        if empty && let Some(agenda) = doc.get_mut("agenda").and_then(toml_edit::Item::as_table_mut) {
            agenda.remove("availabilities");
            if agenda.is_empty() {
                doc.remove("agenda");
            }
        }
        crate::config::mark_format(&mut doc);
        // Your availabilities, said to every view of them by the writer (Agenda ⚙, the agenda's mirrors left out).
        crate::config::write_document(path, &doc)?;
        Ok(())
    })
}

/// The table of availability `id` in a list, or what to say.
fn availability_at<'l>(list: &'l mut toml_edit::ArrayOfTables, id: &str) -> Result<&'l mut toml_edit::Table, String> {
    list.iter_mut().find(|t| text_at(t, "id") == id).ok_or_else(|| format!("{id}: no such availability"))
}

/// An availability written (`[[agenda.availabilities]]`), by its id: added,
/// or its fields, mirrors (by account) and shares (by way, whom and
/// account) made what it says, each element's other fields kept; those it
/// no longer holds taken out.
pub fn put_availability(path: &Path, availability: &crate::availability::Availability) -> Result<(), String> {
    edit_availability(path, &availability.id, true, |list| {
        if !list.iter().any(|t| text_at(t, "id") == availability.id) {
            list.push(availability_table(availability));
            return Ok(());
        }
        let table = availability_at(list, &availability.id)?;
        set_availability_fields(table, availability);
        let mirrors = tables_at(table, "mirrors")?;
        let wanted: Vec<&str> = availability.mirrors.iter().map(|m| m.account.as_str()).collect();
        mirrors.retain(|t| wanted.contains(&text_at(t, "account")));
        for mirror in &availability.mirrors {
            put_element(mirrors, |t| text_at(t, "account") == mirror.account, |t| set_mirror_fields(t, mirror));
        }
        let none = mirrors.is_empty();
        if none {
            table.remove("mirrors");
        }
        let shares = tables_at(table, "shares")?;
        shares.retain(|t| availability.shares.iter().any(|s| s.same(&share_of(t))));
        for share in &availability.shares {
            put_element(shares, |t| share.same(&share_of(t)), |t| set_share_fields(t, share));
        }
        if shares.is_empty() {
            table.remove("shares");
        }
        Ok(())
    })
}

/// Your working hours told to an account's server, or no longer
/// (`[agenda] send_hours`, by account id).
pub fn set_send_hours(path: &Path, account: &str, on: bool) -> Result<(), String> {
    crate::filelock::with_lock(path, || {
        let mut doc = crate::config::read_document(path)?;
        if !doc.contains_key("agenda") {
            if !on {
                return Ok(());
            }
            doc["agenda"] = toml_edit::table();
        }
        let agenda = doc["agenda"].as_table_mut().ok_or_else(|| format!("{}: agenda is not a table", path.display()))?;
        let mut accounts: Vec<String> = agenda.get("send_hours").and_then(toml_edit::Item::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
        accounts.retain(|a| a != account);
        if on {
            accounts.push(account.to_string());
        }
        if accounts.is_empty() {
            agenda.remove("send_hours");
        } else {
            agenda.insert("send_hours", toml_edit::value(words_array(&accounts)));
        }
        if agenda.is_empty() {
            doc.remove("agenda");
        }
        // `[agenda]` changed: said to every view of the agendas by the writer (`changes::config_kinds`).
        crate::config::write_document(path, &doc)?;
        Ok(())
    })
}

/// An availability as its table says it; none when it does not read.
fn availability_of(table: &toml_edit::Table) -> Option<crate::availability::Availability> {
    toml::from_str(&toml_edit::DocumentMut::from(table.clone()).to_string()).ok()
}

/// An availability taken out, by its id: what it was, for Undo; none when it was not there.
pub fn remove_availability(path: &Path, id: &str) -> Result<Option<crate::availability::Availability>, String> {
    let mut found = None;
    let result = edit_availability(path, id, false, |list| {
        found = list.iter().find(|t| text_at(t, "id") == id).and_then(availability_of);
        if !list.iter().any(|t| text_at(t, "id") == id) {
            return Err(String::new());
        }
        list.retain(|t| text_at(t, "id") != id);
        Ok(())
    });
    match result {
        // Not there: nothing to take out, nothing written.
        Err(e) if e.is_empty() || e.ends_with("no such availability") => Ok(None),
        Err(e) => Err(e),
        Ok(()) => Ok(found),
    }
}

/// An availability's mirror in an account written (made, or marked transparent).
pub fn put_mirror(path: &Path, id: &str, mirror: &crate::availability::Mirror) -> Result<(), String> {
    edit_availability(path, id, false, |list| {
        let table = availability_at(list, id)?;
        put_element(tables_at(table, "mirrors")?, |t| text_at(t, "account") == mirror.account, |t| set_mirror_fields(t, mirror));
        Ok(())
    })
}

/// An availability's mirror in an account taken out: what it was, if it was there.
pub fn remove_mirror(path: &Path, id: &str, account: &str) -> Result<Option<crate::availability::Mirror>, String> {
    let mut found = None;
    edit_availability(path, id, false, |list| {
        let table = availability_at(list, id)?;
        let mirrors = tables_at(table, "mirrors")?;
        found = mirrors.iter().find(|t| text_at(t, "account") == account).map(mirror_of);
        mirrors.retain(|t| text_at(t, "account") != account);
        if mirrors.is_empty() {
            table.remove("mirrors");
        }
        Ok(())
    })?;
    Ok(found)
}

/// A share of an availability written: added, or the same share (`Share::same`)
/// changed, as when its server said yes (`made`) or gave its link.
pub fn put_share(path: &Path, id: &str, share: &crate::availability::Share) -> Result<(), String> {
    edit_availability(path, id, false, |list| {
        let table = availability_at(list, id)?;
        put_element(tables_at(table, "shares")?, |t| share.same(&share_of(t)), |t| set_share_fields(t, share));
        Ok(())
    })
}

/// A share of an availability taken out (`Share::same`): what it was, for Undo, if it was there.
pub fn remove_share(path: &Path, id: &str, share: &crate::availability::Share) -> Result<Option<crate::availability::Share>, String> {
    let mut found = None;
    edit_availability(path, id, false, |list| {
        let table = availability_at(list, id)?;
        let shares = tables_at(table, "shares")?;
        found = shares.iter().map(share_of).find(|s| s.same(share));
        shares.retain(|t| !share.same(&share_of(t)));
        if shares.is_empty() {
            table.remove("shares");
        }
        Ok(())
    })?;
    Ok(found)
}

/// Follow-up tasks on or off (`[agenda] follow_ups`): on, the default, takes your word out.
pub fn set_follow_ups(path: &Path, on: bool) -> Result<(), String> {
    crate::filelock::with_lock(path, || {
        let mut doc = crate::config::read_document(path)?;
        if !doc.contains_key("agenda") {
            if on {
                return Ok(());
            }
            doc["agenda"] = toml_edit::table();
        }
        let agenda = doc["agenda"].as_table_mut().ok_or_else(|| format!("{}: agenda is not a table", path.display()))?;
        if on {
            agenda.remove("follow_ups");
        } else {
            agenda.insert("follow_ups", toml_edit::value(false));
        }
        if agenda.is_empty() {
            doc.remove("agenda");
        }
        crate::config::write_document(path, &doc)
    })
}

/// A pair of the matrix ticked or not, as you said it (`Matrix::key`); none
/// takes your word out, back to the default.
pub fn set_warns(path: &Path, a: &str, b: &str, warns: Option<bool>) -> Result<(), String> {
    let key = Matrix::key(a, b);
    edit_agenda_table(path, "overlaps", |pairs| {
        match warns {
            Some(on) => {
                pairs.insert(&key, toml_edit::value(on));
            }
            None => {
                pairs.remove(&key);
            }
        }
        Ok(())
    })
}

/// `[agenda.<name>]` changed by `change`, under the file's lock, which the
/// sharing takes too; an empty table taken out.
pub(crate) fn edit_agenda_table(path: &Path, name: &str, change: impl FnOnce(&mut toml_edit::Table) -> Result<(), String>) -> Result<(), String> {
    crate::filelock::with_lock(path, || {
        let mut doc = crate::config::read_document(path)?;
        if !doc.contains_key("agenda") {
            doc["agenda"] = toml_edit::table();
        }
        let agenda = doc["agenda"].as_table_mut().ok_or_else(|| format!("{}: agenda is not a table", path.display()))?;
        if !agenda.contains_key(name) {
            let mut table = toml_edit::Table::new();
            table.set_implicit(true);
            agenda.insert(name, toml_edit::Item::Table(table));
        }
        let table = agenda.get_mut(name).and_then(toml_edit::Item::as_table_mut).ok_or_else(|| format!("{}: agenda.{name} is not a table", path.display()))?;
        change(table)?;
        if table.is_empty() {
            agenda.remove(name);
        }
        // What an agenda is, said to every view of it by the writer (Agenda ⚙, a person's page, the agenda).
        crate::config::write_document(path, &doc)?;
        Ok(())
    })
}

// ---------------------------------------------------------------- the hours, and the filter

/// Work's hours now, as the agendas follow them: the hours you set, their
/// overrides ("Work until tonight", "Done for today"), time off, Free time
/// and the pause; a meal or the night inside work hours is still work's
/// day, so a work agenda stays while you eat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hours {
    /// Some hours are set: without any, every agenda reaches you.
    pub set: bool,
    /// Work's hours are on now.
    pub work: bool,
    /// When that next changes (Unix seconds), within a fortnight.
    pub until: Option<i64>,
}

impl Hours {
    /// No hours: everything reaches you.
    pub const NONE: Hours = Hours { set: false, work: false, until: None };

    /// At `now`, by the week's hours and time off of `config` and `overrides`.
    pub fn at(config: &Config, overrides: &crate::quiet::Overrides, now: &Zoned) -> Hours {
        let windows = config.week_hours();
        let blank = crate::quiet::Blocks::default();
        let days_off = crate::vacations::DaysOff::of(config);
        let at = |when: &Zoned| crate::quiet::mode(&windows, &days_off, overrides, &blank, when);
        let state = |mode: &crate::quiet::Mode| (mode.time != Time::Any, mode.time.works());
        let first = at(now);
        let (set, work) = state(&first);
        // The next change of what work's hours say, a frame at a time (admin's hours open and close between).
        let mut until = None;
        let mut next = first.until.clone();
        let horizon = now.timestamp().as_second() + 14 * 86_400;
        for _ in 0..32 {
            let Some(when) = next.take().filter(|w| w.timestamp().as_second() <= horizon) else { break };
            let mode = at(&when);
            if state(&mode) != (set, work) {
                until = Some(when.timestamp().as_second());
                break;
            }
            next = mode.until.filter(|n| n.timestamp() > when.timestamp());
        }
        Hours { set, work, until }
    }

    /// As the files say now: the configuration, the hours' overrides.
    pub fn now(config: &Config, now: &Zoned) -> Hours {
        Hours::at(config, &crate::quiet::Overrides::load(&crate::quiet::Overrides::default_path()), now)
    }
}

/// Whether the hours admit an agenda now: a work agenda in work hours, a
/// personal one kept outside them outside them; no hours set, everything.
pub fn usual(agenda: &Agenda, hours: Hours) -> bool {
    admits(agenda.reach(), hours)
}

/// Whether the hours admit an agenda of this reach (`usual`): what the home
/// card asks of each event's (`agenda::Occurrence::reach`), its frames' hours apart.
pub fn admits(reach: Reach, hours: Hours) -> bool {
    match reach {
        Reach::Always => true,
        Reach::WorkHours => !hours.set || hours.work,
        Reach::OutsideWork => !hours.set || !hours.work,
    }
}

/// Agendas turned on or off against the hours, on this device
/// (`agenda-view.toml`'s `[filter]`, the window's): it holds until work's
/// hours change, then the hours decide again; "As the hours say" ends it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Override {
    /// Whether work's hours were on when it was made.
    #[serde(default)]
    pub work: bool,
    /// When they were to change then (Unix seconds); none: until you say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
    /// Shown though the hours would leave them out, by place.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub on: BTreeSet<String>,
    /// Left out though the hours would show them.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub off: BTreeSet<String>,
    /// The agendas of a named set chosen by its button, by place: the
    /// Agenda's full views, which the hours never shape, show it alone
    /// (`hidden_by_hand_with_set`); `on` and `off` say, as always, only what
    /// differs from the hours at the press. An older Sioul leaves it unread.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub set: BTreeSet<String>,
}

impl Override {
    /// Whether it still holds at `now`: work's hours say what they said
    /// when it was made, and their change has not come.
    pub fn holds(&self, hours: Hours, now: i64) -> bool {
        self.work == hours.work && self.until.is_none_or(|until| now < until)
    }

    /// Nothing said at all: no agenda turned, no set chosen.
    pub fn is_empty(&self) -> bool {
        self.turns_nothing() && self.set.is_empty()
    }

    /// A set was chosen, and `id` is not one of it.
    fn outside(&self, id: &str) -> bool {
        !self.set.is_empty() && !self.set.contains(id)
    }

    /// No agenda turned on or off against the hours (a set chosen may be kept).
    pub fn turns_nothing(&self) -> bool {
        self.on.is_empty() && self.off.is_empty()
    }

    /// Your word on agendas that are no longer among `places` (every
    /// calendar kept here by its place, those of an account switched off
    /// included: a calendar removed here, on its server or on another device)
    /// taken out of what it shows: a set chosen by its button none of whose
    /// agendas is left is dropped (the full views showed that set alone, so
    /// nothing at all, while the filter's list named none of it), and an
    /// agenda turned on that is gone. What it hides stays (an agenda that
    /// comes back stays hidden as you said). Whether the set was dropped,
    /// for the page to say once. With no calendar known, nothing is dropped:
    /// an empty read says nothing about what exists.
    pub fn drop_vanished(&mut self, places: &BTreeSet<String>) -> bool {
        if places.is_empty() {
            return false;
        }
        let there = |id: &String| places.contains(id);
        self.on.retain(|id| there(id));
        let set_gone = !self.set.is_empty() && !self.set.iter().any(|id| there(id));
        if set_gone {
            self.set.clear();
        }
        set_gone
    }
}

/// What an agenda does unless your word holds: left out when you keep it
/// hidden on this device (`kept`, the places Show kept hidden for good) or
/// when it is left out of What comes (`Said::what_comes`), else as the hours
/// admit it (`usual`). The full views read `hidden_by_hand`, never this.
pub fn default_on(agenda: &Agenda, hours: Hours, kept: &BTreeSet<String>) -> bool {
    !kept.contains(&agenda.id) && agenda.in_what_comes && usual(agenda, hours)
}

/// Whether an agenda is shown now: your word while it holds; else left out
/// when kept hidden on this device; else the hours' (`default_on`). While a
/// set you chose holds, an agenda outside it stays out until you turn it on,
/// one added since the choice too, as in the full views (`hidden_by_hand_with_set`).
pub fn shown(agenda: &Agenda, hours: Hours, over: Option<&Override>, kept: &BTreeSet<String>, now: i64) -> bool {
    match over.filter(|o| o.holds(hours, now)) {
        Some(o) if o.on.contains(&agenda.id) => true,
        Some(o) if o.off.contains(&agenda.id) || o.outside(&agenda.id) => false,
        _ => default_on(agenda, hours, kept),
    }
}

/// The places of the agendas left out now.
pub fn hidden(agendas: &[Agenda], hours: Hours, over: Option<&Override>, kept: &BTreeSet<String>, now: i64) -> BTreeSet<String> {
    agendas.iter().filter(|a| !shown(a, hours, over, kept, now)).map(|a| a.id.clone()).collect()
}

/// The places of the agendas left out by your word alone, never by the
/// hours: turned off while your word holds, or kept hidden on this device
/// and not turned on. The full lists (every task, whatever the hour) leave
/// out these and nothing else.
pub fn hidden_by_hand(agendas: &[Agenda], hours: Hours, over: Option<&Override>, kept: &BTreeSet<String>, now: i64) -> BTreeSet<String> {
    let over = over.filter(|o| o.holds(hours, now));
    agendas
        .iter()
        .filter(|a| match over {
            Some(o) if o.on.contains(&a.id) => false,
            Some(o) if o.off.contains(&a.id) => true,
            _ => kept.contains(&a.id),
        })
        .map(|a| a.id.clone())
        .collect()
}

/// `ids` turned on or off: the override as it becomes, made now if none
/// holds; an agenda turned back to what it does unless you say
/// (`default_on`) leaves it; none left, none at all (back to the hours).
/// One kept hidden and turned on shows until work's hours change, as any.
pub fn turned(over: Option<&Override>, agendas: &[Agenda], ids: &[String], on: bool, hours: Hours, kept: &BTreeSet<String>, now: i64) -> Option<Override> {
    turned_against(over, agendas, ids, on, hours, now, &|agenda| default_on(agenda, hours, kept))
}

/// `ids` turned on or off from a full list, which the hours never shape
/// (`hidden_by_hand`): your word is what differs from "kept hidden on this
/// device, else shown", so that a work list unticked in the evening there
/// is left out until work's hours change, as any word of yours.
/// An agenda outside a set chosen by its button, ticked there, is said on,
/// so that the Agenda's full views show it beside the set
/// (`hidden_by_hand_with_set`).
pub fn turned_by_hand(over: Option<&Override>, agendas: &[Agenda], ids: &[String], on: bool, hours: Hours, kept: &BTreeSet<String>, now: i64) -> Option<Override> {
    let mut turned = turned_against(over, agendas, ids, on, hours, now, &|agenda| !kept.contains(&agenda.id));
    if let Some(over) = turned.as_mut().filter(|o| on && !o.set.is_empty()) {
        for id in ids.iter().filter(|id| !over.set.contains(*id) && agendas.iter().any(|a| &a.id == *id)) {
            over.on.insert(id.clone());
        }
    }
    turned
}

/// A named set chosen by its button (part 4): its agendas turned on and
/// every other off against the hours at the press, only what differs from
/// them said, as always (`turned`, against `out`: so that a time's set that
/// changes meanwhile applies in the calm views, and a task list the hours
/// hid at the press stays in the Tasks page's full views); and the set kept
/// beside, so that the Agenda's full views show it alone
/// (`hidden_by_hand_with_set`). Until work's hours change, as any word of yours.
pub fn set_chosen(over: Option<&Override>, agendas: &[Agenda], set: &[String], hours: Hours, out: &BTreeSet<String>, now: i64) -> Option<Override> {
    // The set chosen before says nothing of this one.
    let over = over.map(|o| Override { set: BTreeSet::new(), ..o.clone() });
    let over = over.as_ref();
    let (inside, outside): (Vec<String>, Vec<String>) = agendas.iter().map(|a| a.id.clone()).partition(|id| set.contains(id));
    let turned_on = turned(over, agendas, &inside, true, hours, out, now);
    let mut chosen = turned(turned_on.as_ref(), agendas, &outside, false, hours, out, now).unwrap_or(Override { work: hours.work, until: hours.until, ..Override::default() });
    chosen.set = inside.into_iter().collect();
    (!chosen.is_empty()).then_some(chosen)
}

/// What the Agenda's full views (the Day, the Week, the Month) leave out:
/// your word alone (`hidden_by_hand`), and, while a set chosen by its
/// button holds, every agenda outside it that you did not turn on since,
/// so that the set shows alone there too, as in What comes.
pub fn hidden_by_hand_with_set(agendas: &[Agenda], hours: Hours, over: Option<&Override>, kept: &BTreeSet<String>, now: i64) -> BTreeSet<String> {
    let mut hidden = hidden_by_hand(agendas, hours, over, kept, now);
    if let Some(o) = over.filter(|o| o.holds(hours, now) && !o.set.is_empty()) {
        hidden.extend(agendas.iter().filter(|a| o.outside(&a.id) && !o.on.contains(&a.id)).map(|a| a.id.clone()));
    }
    hidden
}

fn turned_against(over: Option<&Override>, agendas: &[Agenda], ids: &[String], on: bool, hours: Hours, now: i64, usual: &dyn Fn(&Agenda) -> bool) -> Option<Override> {
    let mut over = over.filter(|o| o.holds(hours, now)).cloned().unwrap_or(Override { work: hours.work, until: hours.until, ..Override::default() });
    for id in ids {
        over.on.remove(id);
        over.off.remove(id);
        let Some(agenda) = agendas.iter().find(|a| &a.id == id) else { continue };
        // Outside the set you chose, an agenda is out: turned on, it is said, whatever it does usually.
        if on != usual(agenda) || (on && over.outside(id)) {
            if on { over.on.insert(id.clone()) } else { over.off.insert(id.clone()) };
        }
    }
    (!over.is_empty()).then_some(over)
}

// ---------------------------------------------------------------- the matrix of overlaps

/// Which agendas' events are compared for conflicts (research on several
/// agendas, §5.2). A conflict is one person in two places: by the rule,
/// two events conflict when both need you (`agenda::Occurrence::needs_you`:
/// your agendas' events, the invitations you accepted, and the child events
/// you take), none of an agenda for availability only. The matrix of
/// Agenda ⚙ holds the exceptions: a pair ticked compares all its events,
/// whoever they need (two children whose events share one car); one of your
/// pairs unticked compares none. Unsaid, a box shows the rule: your agendas
/// among themselves and each with itself ticked, every other pair not.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Matrix {
    said: BTreeMap<String, bool>,
    /// Whose each agenda is and whether it is for availability only, by place.
    kinds: BTreeMap<String, (Whose, bool)>,
}

impl Matrix {
    pub fn of(config: &Config, agendas: &[Agenda]) -> Matrix {
        // A calendar of busy blocks Sioul keeps counts as availability only: never ticked by the rule.
        Matrix { said: config.agenda.overlaps.clone(), kinds: agendas.iter().map(|a| (a.id.clone(), (a.whose, a.busy() || a.mirror))).collect() }
    }

    /// As the configuration says now (`read_config`).
    pub fn current() -> Matrix {
        let config = read_config();
        Matrix::of(&config, &all(&config))
    }

    /// A pair's key: the two places sorted, "a|b"; an agenda with itself "a|a".
    pub fn key(a: &str, b: &str) -> String {
        if a <= b { format!("{a}|{b}") } else { format!("{b}|{a}") }
    }

    /// What a pair's box shows unless you said otherwise: ticked for your own
    /// agendas among themselves and each with itself (their events always
    /// need you), not for the rest (children's agendas, others', those for
    /// availability only), where the rule still compares what needs you. An
    /// agenda not known here (gone, or an event read without its calendar)
    /// counts as yours.
    pub fn usual(&self, a: &str, b: &str) -> bool {
        let kind = |id: &str| self.kinds.get(id).copied().unwrap_or((Whose::Yours, false));
        let ((whose_a, busy_a), (whose_b, busy_b)) = (kind(a), kind(b));
        whose_a == Whose::Yours && whose_b == Whose::Yours && !busy_a && !busy_b
    }

    /// Whether a pair's box is ticked: your word, else what it shows unsaid.
    pub fn ticked(&self, a: &str, b: &str) -> bool {
        self.said(a, b).unwrap_or_else(|| self.usual(a, b))
    }

    /// What you said of this pair, if anything.
    pub fn said(&self, a: &str, b: &str) -> Option<bool> {
        self.said.get(&Matrix::key(a, b)).copied()
    }

    /// The word to write when a pair's box is turned to `ticked`: none when it
    /// is what the box shows unsaid (back to the rule), else your word.
    pub fn word_for(&self, a: &str, b: &str, ticked: bool) -> Option<bool> {
        (ticked != self.usual(a, b)).then_some(ticked)
    }

    /// Whether two events are compared for a conflict: your word on their
    /// agendas' pair, else the rule (both need you, none for availability only).
    pub fn compares(&self, a: &crate::agenda::Occurrence, b: &crate::agenda::Occurrence) -> bool {
        match self.said(&a.agenda, &b.agenda) {
            Some(word) => word,
            None => !a.busy && !b.busy && a.needs_you() && b.needs_you(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each calendar's marks made in one pass with the configuration read
    /// once are those made one by one (perf, 16 December 2026), and a sync
    /// state written during the pass is read by it.
    #[test]
    fn marks_made_in_a_pass_are_those_made_alone() {
        crate::config::stand_ins_only();
        // Calendars of an account of this test's own, read against one
        // configuration: the tests beside it write their calendars and the
        // shared configuration meanwhile (CI, 16 December 2026: another test's
        // agenda said a parent's between two readings of the configuration).
        let account = "marks-pass";
        vdir::prepare(Kind::Calendars, account, "cal", "Cal", None).unwrap();
        vdir::prepare(Kind::Calendars, account, "other", "Other", None).unwrap();
        let config = read_config();
        let alone = |c: &Collection| marks_of_in(c, &config, &crate::files::Pass::new());
        let pass = crate::files::Pass::new();
        let every = vdir::collections_in(Kind::Calendars, &pass);
        // Every calendar's marks made in the pass first, as the reminders' minute makes them.
        for collection in &every {
            marks_of_in(collection, &config, &pass);
        }
        let ours: Vec<&Collection> = every.iter().filter(|c| c.account == account).collect();
        assert_eq!(ours.len(), 2);
        for &collection in &ours {
            assert_eq!(marks_of_in(collection, &config, &pass), alone(collection), "{}", collection.id);
        }
        // A sync state the pass found missing, then written by the same job:
        // read in that same pass (a pass never keeps "nothing there").
        let first = ours[0];
        assert!(marks_of_in(first, &config, &pass).authored, "no state: yours");
        vdir::State { owned: Some(false), ..vdir::State::default() }.save(&first.state_path()).unwrap();
        let after = marks_of_in(first, &config, &pass);
        assert!(!after.authored, "its server says another owns it, read in the same pass");
        assert_eq!(after, alone(first));
        let _ = std::fs::remove_dir_all(Kind::Calendars.root().join(account));
        let _ = std::fs::remove_dir_all(vdir::state_path(account, Kind::Calendars, "cal").parent().and_then(Path::parent).unwrap());
    }

    /// A list kept out of your plan by your word (review R7): `plan = "no"`
    /// written and read back, nothing else; any other word refused; unsaid
    /// again, in the plan.
    #[test]
    fn a_list_is_kept_out_of_the_plan_by_your_word() {
        let dir = std::env::temp_dir().join(format!("sioul-out-of-plan-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "").unwrap();
        set_field(&path, "local/github", "plan", "no").unwrap();
        let config = Config::load(&path).unwrap();
        assert_eq!(out_of_plan(&config), BTreeSet::from(["local/github".to_string()]));
        assert!(config.agenda.calendars["local/github"].keeps_out_of_plan());
        assert!(set_field(&path, "local/github", "plan", "yes").is_err());
        set_field(&path, "local/github", "plan", "").unwrap();
        assert!(out_of_plan(&Config::load(&path).unwrap()).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Settings that are there and have never been read in this process: an appointment of any agenda
    /// says nothing outside the window, and no agenda is written, until they read; no settings at all
    /// says nothing of the kind.
    #[test]
    fn settings_never_read_close_what_they_may_close() {
        crate::config::stand_ins_only();
        let calendar = vdir::create_fresh(Kind::Calendars, vdir::LOCAL, "Never read", None, &["VEVENT"]).unwrap();
        let of = |config: &Config| {
            let care = Care::of(config).holds(&calendar.dir.join("a.ics").to_string_lossy());
            (care, marks_of_in(&calendar, config, &crate::files::Pass::new()).care, chosen_read_only_in(config, &calendar.account, &calendar.id))
        };
        assert_eq!(of(&unread_config()), (true, true, true));
        assert_eq!(of(&Config::default()), (false, false, false));
        // Both ways a first reading fails end there; only a file that is not there says « no settings ».
        let source = include_str!("agendas.rs").split("pub fn read_config() -> Arc<Config>").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(source.contains("map_or_else(unread_config,") && source.contains("ErrorKind::NotFound => return last(&path)") && source.contains("None => last(&path)"));
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// The agenda reads a care list's task files once, then those that changed alone.
    #[test]
    fn a_task_s_uid_is_read_again_only_when_its_file_changed() {
        let path = Path::new("/stand-in/uid-kept/visit.ics");
        let time = Some(std::time::SystemTime::UNIX_EPOCH);
        let text = |uid: &str| Some(format!("BEGIN:VTODO\r\nUID:{uid}\r\nEND:VTODO\r\n"));
        assert_eq!(uid_kept(path, (10, time), || None), None, "not read: asked again");
        assert_eq!(uid_kept(path, (10, time), || text("one")).as_deref(), Some("one"));
        assert_eq!(uid_kept(path, (10, time), || unreachable!("kept")).as_deref(), Some("one"));
        assert_eq!(uid_kept(path, (11, time), || text("two")).as_deref(), Some("two"));
        assert_eq!(uid_kept(path, (11, None), || text("three")).as_deref(), Some("three"), "no time to tell by");
    }

    /// « It names the people I care for »: said and taken back by its field,
    /// any other word refused; its marks carry it, its folder is known by it
    /// (`Care`), and no agent reads it, though it is yours.
    #[test]
    fn an_agenda_names_the_people_cared_for_once_said() {
        crate::config::stand_ins_only();
        let practice = vdir::create_fresh(Kind::Calendars, vdir::LOCAL, "Care practice", None, &["VEVENT"]).unwrap();
        let (at, dir) = (place(&practice), std::env::temp_dir().join(format!("sioul-care-{}", std::process::id())));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "").unwrap();
        let read = || {
            let config = Config::load(&path).unwrap();
            let agenda = agenda_of(&practice, &config);
            let closed = !crate::persons::Persons::default().closed_agendas(std::slice::from_ref(&agenda)).is_empty();
            let care = Care::of(&config);
            (agenda.care, marks_of_in(&practice, &config, &crate::files::Pass::new()).care, care.holds(&practice.dir.join("a.ics").to_string_lossy()), closed)
        };
        assert_eq!(read(), (false, false, false, false));
        assert!(set_field(&path, &at, "care", "perhaps").is_err());
        set_field(&path, &at, "care", "yes").unwrap();
        assert_eq!(read(), (true, true, true, true));
        assert!(!Care::of(&Config::load(&path).unwrap()).holds("/elsewhere/a.ics"));
        set_field(&path, &at, "care", "").unwrap();
        assert_eq!(read(), (false, false, false, false));
        // A list of tasks that names them: a task's time block in another calendar says no more than the task.
        let list = vdir::create_fresh(Kind::Calendars, vdir::LOCAL, "Care tasks", None, &["VTODO"]).unwrap();
        std::fs::write(list.dir.join("visit.ics"), "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:visit-of-care\r\nSUMMARY:Visit\r\nEND:VTODO\r\nEND:VCALENDAR\r\n").unwrap();
        let blocks = || ["visit-of-care", "another-task", ""].map(|task| crate::agenda::Occurrence { task: task.into(), ..Default::default() });
        let marked = |config: &Config| {
            let mut blocks = blocks();
            Care::of(config).mark_blocks(&mut blocks, &crate::files::Pass::new());
            blocks.map(|b| b.care)
        };
        assert_eq!(marked(&Config::load(&path).unwrap()), [false, false, false]);
        set_field(&path, &place(&list), "care", "yes").unwrap();
        assert_eq!(marked(&Config::load(&path).unwrap()), [true, false, false]);
        let _ = std::fs::remove_dir_all(&list.dir);
        let _ = std::fs::remove_file(list.state_path());
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&practice.dir);
        let _ = std::fs::remove_file(practice.state_path());
    }

    /// An agenda left out of What comes (`what_comes = "no"`, the bins'
    /// collections): out of the calm views, in the full ones; ticked, it
    /// shows there; any other word refused; unsaid again, in both.
    #[test]
    fn an_agenda_is_left_out_of_what_comes_until_it_is_ticked() {
        let dir = std::env::temp_dir().join(format!("sioul-out-of-what-comes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "").unwrap();
        set_field(&path, "local/bins", "what_comes", "no").unwrap();
        assert!(set_field(&path, "local/bins", "what_comes", "yes").is_err());
        let config = Config::load(&path).unwrap();
        assert_eq!(out_of_what_comes(&config), BTreeSet::from(["local/bins".to_string()]));
        let bins = agenda_of(&collection("local", "bins", &["VEVENT"]), &config);
        let home = agenda_of(&collection("local", "home", &["VEVENT"]), &config);
        assert!(!bins.in_what_comes && home.in_what_comes);
        let (hours, kept, now) = (Hours { set: false, work: false, until: None }, BTreeSet::new(), 0);
        let agendas = [bins, home];
        assert_eq!(hidden(&agendas, hours, None, &kept, now), BTreeSet::from(["local/bins".to_string()]), "What comes");
        assert!(hidden_by_hand_with_set(&agendas, hours, None, &kept, now).is_empty(), "the Day, the Week, the Month");
        let ticked = turned(None, &agendas, &["local/bins".to_string()], true, hours, &kept, now).unwrap();
        assert!(hidden(&agendas, hours, Some(&ticked), &kept, now).is_empty(), "ticked, it shows");
        assert!(turned(Some(&ticked), &agendas, &["local/bins".to_string()], false, hours, &kept, now).is_none(), "unticked, back to its default");
        set_field(&path, "local/bins", "what_comes", "").unwrap();
        assert!(out_of_what_comes(&Config::load(&path).unwrap()).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn collection(account: &str, id: &str, components: &[&str]) -> Collection {
        Collection { kind: Kind::Calendars, account: account.into(), id: id.into(), dir: PathBuf::from(format!("/nowhere/{account}/{id}")), name: id.into(), color: None, read_only: false, components: components.iter().map(|c| c.to_string()).collect() }
    }

    fn config(text: &str) -> Config {
        toml::from_str(text).unwrap()
    }

    /// The defaults from what Sioul can see: an agenda in an account for
    /// work alone is work; one its server keeps read only is someone
    /// else's, for its availability alone when it carries no details;
    /// everything else yours, personal, all day, read and write. What you
    /// say wins, but never more writing than the server allows.
    #[test]
    fn each_agenda_says_what_it_is_by_default() {
        let config = config(
            "[[account]]\nid = \"office\"\nkind = \"dav\"\naddress = \"you@work.example\"\nhost = \"dav.work.example\"\narea = \"work\"\n\
             [[account]]\nid = \"home\"\nkind = \"dav\"\naddress = \"you@home.example\"\nhost = \"dav.home.example\"\n\
             [[account]]\nid = \"home-mail\"\nkind = \"imap\"\naddress = \"you@home.example\"\nhost = \"imap.home.example\"\n\
             [[account]]\nid = \"team\"\nkind = \"dav\"\naddress = \"you@team.example\"\nhost = \"dav.team.example\"\n\
             [[account]]\nid = \"team-mail\"\nkind = \"imap\"\naddress = \"you@team.example\"\nhost = \"imap.team.example\"\narea = \"work\"\n",
        );
        let of = |account: &str, read_only: bool, details: bool, said: &Said| Agenda::of(&collection(account, "cal", &["VEVENT"]), said, &config, read_only, &|| details);
        let work = of("office", false, true, &Said::default());
        assert_eq!((work.whose, work.area, work.access, work.reach()), (Whose::Yours, Area::WORK, Access::Write, Reach::WorkHours), "an account for work alone");
        let team = of("team", false, true, &Said::default());
        assert_eq!(team.area, Area::WORK, "the mail account of the same address says work, explicitly");
        let home = of("home", false, true, &Said::default());
        assert_eq!((home.whose, home.area, home.reaches, home.access, home.reach()), (Whose::Yours, Area::PERSONAL, Reaches::AllDay, Access::Write, Reach::Always), "a mail address left unsaid makes nothing work here");
        let shared = of("home", true, true, &Said::default());
        assert_eq!((shared.whose, shared.access, shared.theirs()), (Whose::Shared, Access::Read, true), "read only, with details");
        // Shared is nobody's own: a contacts' birthdays, a club's (their alarms still come, `reminders`).
        assert_eq!(Whose::ALL.map(Whose::another_person), [false, false, true, true, true, false], "a partner's, another parent's and someone else's alone");
        // Someone else's (a co-worker's): a name typed, or nobody; an older Sioul reads the word as unsaid.
        let colleague = of("home", false, true, &Said { whose: Some("someone".into()), name: Some("Kim".into()), ..Said::default() });
        assert_eq!((colleague.whose, colleague.person.as_str(), colleague.theirs()), (Whose::Someone, "Kim", true));
        let en = crate::i18n::Translator::new("en");
        assert_eq!((colleague.whose_words(&en), of("home", false, true, &Said { whose: Some("someone".into()), ..Said::default() }).whose_words(&en)), ("Kim's agenda".to_string(), "Someone else's agenda".to_string()));
        // A calendar read by its address takes the role too.
        let subscribed = Agenda::of(&collection(vdir::SUBSCRIBED, "club", &["VEVENT"]), &Said { whose: Some("someone".into()), ..Said::default() }, &config, true, &|| true);
        assert!(subscribed.whose.another_person() && subscribed.read_only());
        let busy = of("home", true, false, &Said::default());
        assert_eq!((busy.whose, busy.access, busy.busy()), (Whose::Shared, Access::Availability, true), "read only, no details: availability only");
        // What you say wins; read and write is never more than the server allows.
        let said = Said { whose: Some("child".into()), name: Some(" Léa ".into()), area: Some("leisure".into()), reaches: Some("outside-work".into()), access: Some("write".into()), ..Said::default() };
        let child = of("home", true, true, &said);
        assert_eq!((child.whose, child.person.as_str(), child.area, child.access, child.reach()), (Whose::Child, "Léa", Area::LEISURE, Access::Read, Reach::OutsideWork));
        // Whose, in words, where its events show (the card, the rows, the agents).
        let (en, fr) = (crate::i18n::Translator::new("en"), crate::i18n::Translator::new("fr"));
        let partner = of("home", false, true, &Said { whose: Some("partner".into()), ..Said::default() });
        assert_eq!((child.whose_words(&en), child.whose_words(&fr), partner.whose_words(&en)), ("Léa's agenda".to_string(), "Agenda de Léa".to_string(), "A partner's agenda".to_string()));
        assert_eq!((shared.whose_words(&en), home.whose_words(&en)), (String::new(), String::new()), "shared and yours: nobody named");
        let chosen = of("home", false, true, &Said { access: Some("availability".into()), ..Said::default() });
        assert!(chosen.busy() && chosen.read_only());
        // Words this Sioul does not know are unsaid.
        let odd = of("home", false, true, &Said { whose: Some("cousin".into()), access: Some("all".into()), ..Said::default() });
        assert_eq!((odd.whose, odd.access), (Whose::Yours, Access::Write));
        // For work and for you: all day, whatever it says of the hours.
        let both = of("home", false, true, &Said { area: Some("work+admin".into()), reaches: Some("outside-work".into()), ..Said::default() });
        assert_eq!(both.reach(), Reach::Always);
    }

    /// A calendar shared for its availability alone says one word, or
    /// nothing; a place, notes, a guest or two titles are details.
    #[test]
    fn what_carries_details() {
        let event = |summary: &str, more: &str| format!("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:x\r\nSUMMARY:{summary}\r\n{more}END:VEVENT\r\nEND:VCALENDAR\r\n");
        let says = |texts: &[String]| items_say_details(texts.iter().cloned());
        assert!(!says(&[event("Busy", ""), event("Busy", ""), event("busy", "")]), "one word");
        assert!(!says(&[event("", ""), event("", "")]), "nothing");
        assert!(says(&[event("Busy", ""), event("Dentist", "")]), "two titles");
        assert!(says(&[event("Busy", "LOCATION:1 rue de l'Exemple\r\n")]), "a place");
        assert!(says(&[event("Busy", "DESCRIPTION:Bring the forms\r\n")]), "notes");
        assert!(says(&[event("Busy", "ATTENDEE;CN=Sam:mailto:sam@example.org\r\n")]), "a guest");
        assert!(!says(&[event("Busy", "LOCATION:\r\n")]), "an empty place says nothing");
        assert!(says(&[]), "nothing yet: it may say more later");
    }

    /// Review 29 R29-19: one reading gives what `addresses` and `last_read` give.
    #[test]
    fn addresses_and_read_at_once_say_what_each_says() {
        crate::config::stand_ins_only();
        let config = Config::default();
        let collections = vdir::collections(Kind::Calendars);
        assert_eq!(addresses_and_read(&collections, &config), (addresses(&collections, &config), last_read(&collections, &config)));
    }

    fn agenda(id: &str, area: Area, reaches: Reaches) -> Agenda {
        let mut a = Agenda::of(&collection("a", id, &["VEVENT"]), &Said::default(), &Config::default(), false, &|| true);
        a.area = area;
        a.reaches = reaches;
        a
    }

    /// 0c (13 December 2026): your word on agendas that are gone. A set
    /// chosen by its button none of whose agendas is left is dropped (the
    /// full views showed nothing while the filter's list named none of it),
    /// and said; one with an agenda left stays; an agenda turned on that is
    /// gone goes silently; what you hid stays hidden; with no agenda known,
    /// nothing is dropped.
    #[test]
    fn a_kept_word_on_agendas_gone_drops_what_shows_nothing() {
        let (work, home) = (agenda("work", Area::WORK, Reaches::AllDay), agenda("home", Area::PERSONAL, Reaches::AllDay));
        let set = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<BTreeSet<String>>();
        let there = set(&[work.id.as_str(), home.id.as_str()]);
        let mut gone = Override { set: set(&["a/old-1", "a/old-2"]), on: set(&["a/old-1", home.id.as_str()]), off: set(&["a/old-3"]), ..Override::default() };
        assert!(!gone.clone().drop_vanished(&BTreeSet::new()), "no calendar known: nothing dropped");
        assert!(gone.drop_vanished(&there), "a set of agendas all gone: dropped, said");
        assert!(gone.set.is_empty());
        assert_eq!(gone.on, set(&[home.id.as_str()]), "an agenda turned on and gone: taken out");
        assert_eq!(gone.off, set(&["a/old-3"]), "what you hid stays hidden");
        let mut kept = Override { set: set(&["a/old-1", work.id.as_str()]), ..Override::default() };
        assert!(!kept.drop_vanished(&there), "a set with an agenda left stays");
        assert_eq!(kept.set, set(&["a/old-1", work.id.as_str()]));
    }

    /// A named set chosen by its button (the review of the branch `views`,
    /// finding 8 and its verification): What comes as on main, the press
    /// saying only what differs from the hours then, so that a time's set
    /// that changes meanwhile applies; the Tasks page's full lists as on
    /// main, a task list the hours hid at the press staying there; the
    /// Agenda's Day, Week and Month the set alone, the work agenda the hours
    /// already left out among what they leave out. Until work's hours
    /// change; then every agenda again, the work agenda in its hours.
    #[test]
    fn a_set_chosen_shows_alone_in_the_agenda_and_as_on_main_elsewhere() {
        let work = agenda("work", Area::WORK, Reaches::AllDay);
        let home = agenda("home", Area::PERSONAL, Reaches::AllDay);
        let tom = agenda("tom", Area::PERSONAL, Reaches::AllDay);
        let mut errands = Agenda::of(&collection("a", "errands", &["VTODO"]), &Said::default(), &Config::default(), false, &|| true);
        errands.area = Area::WORK;
        let all = [work, home, tom, errands];
        let none: BTreeSet<String> = BTreeSet::new();
        let ids = |set: BTreeSet<String>| set.into_iter().collect::<Vec<_>>();
        let after = Hours { set: true, work: false, until: Some(2_000) };
        let chosen = set_chosen(None, &all, &["a/tom".to_string()], after, &none, 1_500).unwrap();
        // Only what differs from the hours at the press: home off; work and the work list, hidden by the hours, unsaid.
        assert_eq!((ids(chosen.on.clone()), ids(chosen.off.clone()), ids(chosen.set.clone())), (vec![], vec!["a/home".to_string()], vec!["a/tom".to_string()]));
        assert_eq!(ids(hidden(&all, after, Some(&chosen), &none, 1_600)), ["a/errands", "a/home", "a/work"], "What comes: the set alone");
        assert_eq!(ids(hidden_by_hand(&all, after, Some(&chosen), &none, 1_600)), ["a/home"], "the Tasks page's full lists: as on main, the work list still there");
        assert_eq!(ids(hidden_by_hand_with_set(&all, after, Some(&chosen), &none, 1_600)), ["a/errands", "a/home", "a/work"], "the Day, the Week and the Month: the set alone");
        // A time's set changing meanwhile, work's hours the same, one that leaves tom out: it applies in
        // What comes to what the press did not say, as on main (tom was shown by the hours then).
        let other_set: BTreeSet<String> = ["a/tom".to_string()].into();
        assert_eq!(ids(hidden(&all, after, Some(&chosen), &other_set, 1_700)), ["a/errands", "a/home", "a/tom", "a/work"]);
        // An agenda ticked on by hand in a full view since: shown there.
        let ticked = turned_by_hand(Some(&chosen), &all, &["a/work".to_string()], true, after, &none, 1_650);
        assert_eq!(ids(hidden_by_hand_with_set(&all, after, ticked.as_ref(), &none, 1_700)), ["a/errands", "a/home"]);
        // An agenda added since the choice stays out of What comes too, until it is turned on; turned off again, nothing is left of it.
        let mut later = all.to_vec();
        later.push(agenda("later", Area::PERSONAL, Reaches::AllDay));
        assert!(hidden(&later, after, Some(&chosen), &none, 1_600).contains("a/later") && hidden_by_hand_with_set(&later, after, Some(&chosen), &none, 1_600).contains("a/later"));
        let with_it = turned(Some(&chosen), &later, &["a/later".to_string()], true, after, &none, 1_650).unwrap();
        assert!(!hidden(&later, after, Some(&with_it), &none, 1_700).contains("a/later"));
        let without = turned(Some(&with_it), &later, &["a/later".to_string()], false, after, &none, 1_750).unwrap();
        assert!(hidden(&later, after, Some(&without), &none, 1_800).contains("a/later"));
        // Another set chosen over it: that one alone.
        let other = set_chosen(Some(&chosen), &later, &["a/home".to_string()], after, &none, 1_650).unwrap();
        assert_eq!(ids(hidden(&later, after, Some(&other), &none, 1_700)), ["a/errands", "a/later", "a/tom", "a/work"]);
        // Work's hours begin: the word goes.
        let working = Hours { set: true, work: true, until: Some(9_000) };
        assert!(hidden(&all, working, Some(&chosen), &none, 2_100).is_empty() && hidden_by_hand_with_set(&all, working, Some(&chosen), &none, 2_100).is_empty());
    }

    /// By default the filter shows what the hours admit: a work agenda in
    /// work hours only, a personal one kept outside work hours outside them,
    /// everything when no hours are set. Your word holds until work's hours
    /// change, and "As the hours say" (no override) gives the hours back.
    #[test]
    fn the_filter_follows_the_hours_until_you_say_and_then_until_they_change() {
        let work = agenda("work", Area::WORK, Reaches::AllDay);
        let home = agenda("home", Area::PERSONAL, Reaches::AllDay);
        let evening = agenda("evening", Area::LEISURE, Reaches::OutsideWork);
        let all = [work.clone(), home.clone(), evening.clone()];
        let at_work = Hours { set: true, work: true, until: Some(1_000) };
        let after = Hours { set: true, work: false, until: Some(2_000) };
        let ids = |set: BTreeSet<String>| set.into_iter().collect::<Vec<_>>();
        let none = BTreeSet::new();
        assert_eq!(ids(hidden(&all, at_work, None, &none, 500)), ["a/evening"], "at work: the evening's agenda waits");
        assert_eq!(ids(hidden(&all, after, None, &none, 1_500)), ["a/work"], "after work: the work agenda waits");
        assert!(hidden(&all, Hours::NONE, None, &none, 0).is_empty(), "no hours set: everything");
        // At 18:00 the work agenda shown, by hand: it holds until work's hours change.
        let over = turned(None, &all, &["a/work".to_string()], true, after, &none, 1_500).unwrap();
        assert_eq!((over.work, over.until, ids(over.on.clone())), (false, Some(2_000), vec!["a/work".to_string()]));
        assert!(hidden(&all, after, Some(&over), &none, 1_900).is_empty(), "held");
        let next_day = Hours { set: true, work: true, until: Some(3_000) };
        assert_eq!(ids(hidden(&all, next_day, Some(&over), &none, 2_000)), ["a/evening"], "work's hours changed: the hours decide again");
        // The time it was to change came, whatever the hours say now (an hour moved meanwhile).
        assert_eq!(ids(hidden(&all, after, Some(&over), &none, 2_000)), ["a/work"], "its time came");
        // Turned back to what the hours say: nothing left of it.
        assert_eq!(turned(Some(&over), &all, &["a/work".to_string()], false, after, &none, 1_600), None);
        // A whole group off, one of them back on: only the difference is kept.
        let group = ["a/home".to_string(), "a/evening".to_string()];
        let off = turned(None, &all, &group, false, after, &none, 1_500).unwrap();
        assert_eq!(ids(off.off.clone()), ["a/evening", "a/home"]);
        let back = turned(Some(&off), &all, &["a/home".to_string()], true, after, &none, 1_500).unwrap();
        assert_eq!((ids(back.off.clone()), back.on.is_empty()), (vec!["a/evening".to_string()], true));
        // An override no longer holding is never built upon.
        let fresh = turned(Some(&off), &all, &["a/home".to_string()], false, next_day, &none, 2_100).unwrap();
        assert_eq!((fresh.work, ids(fresh.off)), (true, vec!["a/home".to_string()]));
    }

    /// An agenda kept hidden on this device (what Show hid for good) stays
    /// hidden across every change of the hours; ticked, it shows until work's
    /// hours change, as any word of yours, then it is hidden again; your word
    /// turning it back off leaves nothing of it.
    #[test]
    fn an_agenda_kept_hidden_stays_hidden_across_the_hours() {
        let home = agenda("home", Area::PERSONAL, Reaches::AllDay);
        let club = agenda("club", Area::PERSONAL, Reaches::AllDay);
        let all = [home, club];
        let kept: BTreeSet<String> = ["a/club".to_string()].into();
        let ids = |set: BTreeSet<String>| set.into_iter().collect::<Vec<_>>();
        let at_work = Hours { set: true, work: true, until: Some(1_000) };
        let after = Hours { set: true, work: false, until: Some(2_000) };
        for (hours, now) in [(at_work, 500), (after, 1_500), (Hours::NONE, 0)] {
            assert_eq!(ids(hidden(&all, hours, None, &kept, now)), ["a/club"], "hidden for good: {hours:?}");
        }
        let over = turned(None, &all, &["a/club".to_string()], true, at_work, &kept, 500).unwrap();
        assert!(over.on.contains("a/club") && hidden(&all, at_work, Some(&over), &kept, 900).is_empty(), "ticked: shown");
        assert_eq!(ids(hidden(&all, after, Some(&over), &kept, 1_500)), ["a/club"], "work's hours changed: hidden again");
        assert_eq!(turned(Some(&over), &all, &["a/club".to_string()], false, at_work, &kept, 600), None, "back to kept hidden: no word left");
    }

    /// The full lists follow your word alone, never the hours: an agenda the
    /// hours leave out shows there; one kept hidden on this device or turned
    /// off by hand stays out, until work's hours change for the latter; one
    /// unticked from a full list in the evening is your word, recorded.
    #[test]
    fn the_full_lists_leave_out_what_you_said_and_never_what_the_hours_say() {
        let work = agenda("work", Area::WORK, Reaches::AllDay);
        let home = agenda("home", Area::PERSONAL, Reaches::AllDay);
        let club = agenda("club", Area::PERSONAL, Reaches::AllDay);
        let all = [work, home, club];
        let kept: BTreeSet<String> = ["a/club".to_string()].into();
        let ids = |set: BTreeSet<String>| set.into_iter().collect::<Vec<_>>();
        let after = Hours { set: true, work: false, until: Some(2_000) };
        assert_eq!(ids(hidden(&all, after, None, &kept, 1_500)), ["a/club", "a/work"], "the calm views: the hours and your word");
        assert_eq!(ids(hidden_by_hand(&all, after, None, &kept, 1_500)), ["a/club"], "the full lists: your word alone");
        // Unticked from a full list in the evening: recorded though the hours hide it too.
        let off = turned_by_hand(None, &all, &["a/work".to_string()], false, after, &kept, 1_500).unwrap();
        assert_eq!(ids(hidden_by_hand(&all, after, Some(&off), &kept, 1_600)), ["a/club", "a/work"]);
        let next_day = Hours { set: true, work: true, until: Some(3_000) };
        assert_eq!(ids(hidden_by_hand(&all, next_day, Some(&off), &kept, 2_100)), ["a/club"], "work's hours changed: your word ends");
        // Ticked back there: nothing left of the word; the kept one ticked shows while it holds.
        assert_eq!(turned_by_hand(Some(&off), &all, &["a/work".to_string()], true, after, &kept, 1_700), None);
        let club_on = turned_by_hand(None, &all, &["a/club".to_string()], true, after, &kept, 1_500).unwrap();
        assert!(hidden_by_hand(&all, after, Some(&club_on), &kept, 1_600).is_empty());
    }

    /// Work's hours as the agendas follow them, from the week's hours: on
    /// from 9:00 to 17:00, a meal inside them still work's day, their next
    /// change found past admin's hours; time off and Free time are off.
    #[test]
    fn work_hours_and_when_they_change() {
        let zone = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
        let config = config(
            "[[window]]\nday = \"mon\"\nstart = \"09:00\"\nend = \"17:00\"\n\
             [[window]]\nday = \"mon\"\nkind = \"admin\"\nstart = \"18:00\"\nend = \"19:00\"\n\
             [[window]]\nday = \"tue\"\nstart = \"09:00\"\nend = \"17:00\"\n",
        );
        let at = |text: &str| text.parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap();
        let stamp = |text: &str| at(text).timestamp().as_second();
        let none = crate::quiet::Overrides::default();
        let monday = Hours::at(&config, &none, &at("2026-10-05T10:00"));
        assert_eq!(monday, Hours { set: true, work: true, until: Some(stamp("2026-10-05T17:00")) });
        let evening = Hours::at(&config, &none, &at("2026-10-05T17:30"));
        assert_eq!(evening, Hours { set: true, work: false, until: Some(stamp("2026-10-06T09:00")) }, "admin's hour between is no change of work's");
        assert!(!Hours::at(&Config::default(), &none, &at("2026-10-05T10:00")).set, "no hours set");
        // Free time, taken at 10:00: not work's, until it ends (here, at midnight); back from it, work's again.
        let free = crate::quiet::Overrides { free_since: Some(stamp("2026-10-05T10:00")), ..crate::quiet::Overrides::default() };
        let taken = Hours::at(&config, &free, &at("2026-10-05T11:00"));
        assert!(taken.set && !taken.work, "{taken:?}");
        let back = crate::quiet::Overrides { free_ended: Some(stamp("2026-10-05T11:30")), ..free.clone() };
        assert!(Hours::at(&config, &back, &at("2026-10-05T11:45")).work);
        // A day off: not work's.
        let mut off = config.clone();
        off.time_off = toml::from_str::<Config>("[[time_off]]\nfrom = \"2026-10-06\"\nuntil = \"2026-10-06\"\n").unwrap().time_off;
        assert!(!Hours::at(&off, &none, &at("2026-10-06T10:00")).work);
        // A meal inside work hours is still work's day: Hours reads no meals.
        assert!(Hours::at(&config, &none, &at("2026-10-05T12:30")).work);
    }

    /// The matrix's boxes as they show unsaid: your own agendas among
    /// themselves and each with itself ticked; a child's with yours, two
    /// children's, availability only (yours too) and everything else not.
    /// Your word on a pair wins, in either order, and turning a box back to
    /// what it shows unsaid takes your word out.
    #[test]
    fn the_matrix_s_boxes_and_your_word() {
        let mine = |id: &str| agenda(id, Area::PERSONAL, Reaches::AllDay);
        let with = |id: &str, whose: Whose, access: Access| Agenda { whose, access, ..mine(id) };
        let agendas = [mine("home"), mine("work"), with("lea", Whose::Child, Access::Write), with("tom", Whose::Child, Access::Write), with("sam", Whose::Parent, Access::Availability), with("alex", Whose::Partner, Access::Read), with("busy", Whose::Yours, Access::Availability)];
        let matrix = Matrix::of(&Config::default(), &agendas);
        assert!(matrix.ticked("a/home", "a/work") && matrix.ticked("a/work", "a/home") && matrix.ticked("a/home", "a/home"), "yours among themselves, and with itself");
        for (a, b) in [("a/lea", "a/home"), ("a/lea", "a/tom"), ("a/lea", "a/lea"), ("a/sam", "a/home"), ("a/sam", "a/sam"), ("a/busy", "a/home"), ("a/alex", "a/home")] {
            assert!(!matrix.ticked(a, b), "{a} with {b}");
        }
        assert!(matrix.ticked("", "a/home"), "an agenda not known here counts as yours");
        let config = config("[agenda.overlaps]\n\"a/lea|a/tom\" = true\n\"a/home|a/home\" = false\n");
        let said = Matrix::of(&config, &agendas);
        assert!(said.ticked("a/tom", "a/lea") && !said.ticked("a/home", "a/home"));
        assert_eq!((said.said("a/tom", "a/lea"), said.said("a/home", "a/work")), (Some(true), None));
        assert_eq!((said.word_for("a/lea", "a/tom", false), said.word_for("a/lea", "a/tom", true), said.word_for("a/home", "a/work", false)), (None, Some(true), Some(false)));
        assert_eq!(Matrix::key("b/x", "a/y"), "a/y|b/x");
    }

    /// An agenda for its availability only gives its busy times alone,
    /// whatever its server sent: its name for a title, no place, notes,
    /// guests or alarms, its free times left out. One you keep read only,
    /// or for its availability, is never written by any writer, its events
    /// and its tasks alike (`agenda::guard`), and every view sees it read
    /// only; your word taken back, it is written again.
    #[test]
    fn read_only_agendas_are_never_written_and_availability_says_nothing_more() {
        crate::config::stand_ins_only();
        let zone = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Sam's busy times", None, &["VEVENT"]).unwrap();
        let list = vdir::create(Kind::Calendars, vdir::LOCAL, "Read-only errands", None, &["VTODO"]).unwrap();
        let event = calendar.dir.join("dentist.ics");
        let full = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:dentist\r\nDTSTART:20991104T140000Z\r\nDTEND:20991104T150000Z\r\nSUMMARY:Dentist for Tom\r\nLOCATION:1 rue de l'Exemple\r\nDESCRIPTION:Bring the health card\r\nORGANIZER;CN=Sam:mailto:sam@example.org\r\nATTENDEE;CN=Camille:mailto:camille@example.net\r\nX-SIOUL-BEFORE:20\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT30M\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        vdir::store_item(&event, full).unwrap();
        let free = calendar.dir.join("holiday.ics");
        vdir::store_item(&free, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:holiday\r\nDTSTART:20991105T080000Z\r\nDTEND:20991105T170000Z\r\nSUMMARY:Working from home\r\nTRANSP:TRANSPARENT\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
        let task = list.dir.join("coat.ics");
        let task_text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:coat\r\nSUMMARY:Buy a winter coat\r\nSTATUS:NEEDS-ACTION\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        vdir::store_item(&task, task_text).unwrap();
        // One of no meeting with others, to write (a guest makes the dentist's one: never written).
        let plain = calendar.dir.join("swim.ics");
        let plain_text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:swim\r\nDTSTART:20991106T170000Z\r\nDTEND:20991106T180000Z\r\nSUMMARY:Swimming\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        vdir::store_item(&plain, plain_text).unwrap();
        let read = |c: &Collection| crate::agenda::file_occurrences(&event, c, 4_000_000_000, 4_200_000_000, &zone);
        let mine = read(&calendar);
        assert_eq!((mine.len(), mine[0].summary.as_str(), mine[0].busy, mine[0].agenda.clone()), (1, "Dentist for Tom", false, place(&calendar)), "yours, as it is");
        assert!(vdir::write_item(&plain, plain_text).is_ok() && vdir::write_item(&task, task_text).is_ok(), "written while yours");
        // Sam's agenda, for availability only; the list, read only.
        let config = crate::config::default_path();
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
        // Its fields are taken back one by one at its end (the file is shared with the tests beside it).
        set_field(&config, &place(&calendar), "access", "availability").unwrap();
        set_field(&config, &place(&calendar), "whose", "parent").unwrap();
        set_field(&config, &place(&list), "access", "read").unwrap();
        let shown = vdir::collections(Kind::Calendars);
        // By account and folder: other tests make calendars of their own meanwhile, some alike in name.
        let now = |c: &Collection| shown.iter().find(|s| s.account == c.account && s.id == c.id).cloned().unwrap();
        assert!(now(&calendar).read_only && now(&list).read_only, "every view sees them read only");
        let busy = read(&now(&calendar));
        assert_eq!(busy.len(), 1);
        let b = &busy[0];
        assert_eq!((b.summary.as_str(), b.location.as_str(), b.notes.as_str(), b.organizer.as_str()), ("Sam's busy times", "", "", ""), "its name, nothing more");
        assert!(b.attendees.is_empty() && b.alarms.is_empty() && b.margins == crate::demands::Margins::default() && b.busy && b.theirs && b.read_only && !b.holds_time());
        assert!(b.other_person && b.another_persons() && !b.child, "another parent's: it tells you nothing (`reminders`)");
        assert!(crate::agenda::file_occurrences(&free, &now(&calendar), 4_000_000_000, 4_200_000_000, &zone).is_empty(), "its free time left out");
        // Its switch (part 4): what its events say shown, its title alone; off again, its name.
        set_field(&config, &place(&calendar), "titles", "shown").unwrap();
        let said = read(&now(&calendar));
        assert_eq!((said[0].summary.as_str(), said[0].location.as_str(), said[0].busy), ("Dentist for Tom", "", true), "its title, nothing more");
        assert!(set_field(&config, &place(&calendar), "titles", "everything").is_err());
        set_field(&config, &place(&calendar), "titles", "").unwrap();
        assert_eq!(read(&now(&calendar))[0].summary, "Sam's busy times");
        // Never given to an agent (part 4, recommendation 14): kept from the MCP whatever its projects.
        let refs: Vec<crate::agenda::EventRef> = [(&event, full), (&plain, plain_text)].iter().filter_map(|(p, t)| crate::agenda::event_ref(t, &p.display().to_string(), &zone)).collect();
        let mut consent = crate::consent::Consent::new(&[], true);
        assert!(consent.allows(&crate::links::event_uri("dentist")));
        consent.keep_private(&refs);
        assert!(!consent.allows(&crate::links::event_uri("dentist")) && !consent.allows(&crate::links::event_uri("swim")), "its events kept from agents");
        assert!(consent.allows(&crate::links::event_uri("elsewhere")));
        for (path, text) in [(&plain, plain_text), (&task, task_text)] {
            assert!(vdir::write_item(path, text).is_err(), "{}: never written", path.display());
            assert!(vdir::remove_item(path).is_err(), "{}: never taken out", path.display());
        }
        assert!(vdir::write_item(&list.dir.join("new.ics"), task_text).is_err(), "nothing new in it either");
        assert!(vdir::write_item(&calendar.dir.join("new.ics"), plain_text).is_err());
        // Your word taken back: written again.
        set_field(&config, &place(&calendar), "access", "").unwrap();
        set_field(&config, &place(&list), "access", "").unwrap();
        assert!(vdir::write_item(&plain, plain_text).is_ok() && vdir::write_item(&task, task_text).is_ok());
        // Its own fields taken back, never the file whole: the tests beside it write theirs
        // there meanwhile (writing the file back as it was lost them, 28 November 2026).
        set_field(&config, &place(&calendar), "whose", "").unwrap();
        let _ = std::fs::remove_dir_all(&calendar.dir);
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// Named sets (part 4): the one Sioul's own time brings, the first by
    /// name, both hours at once bringing either's; one by hand alone none;
    /// written in place with the times kept to Sioul's own (never a place),
    /// its comments kept, and taken out.
    #[test]
    fn a_set_comes_by_hand_or_with_its_times() {
        let set = |agendas: &[&str], times: &[&str]| Set { agendas: agendas.iter().map(|a| a.to_string()).collect(), times: times.iter().map(|t| t.to_string()).collect() };
        let sets: BTreeMap<String, Set> = [("My week".to_string(), set(&["a/work"], &["work"])), ("Tom and Léa".to_string(), set(&["a/tom", "a/lea"], &["leisure"])), ("By hand".to_string(), set(&["a/home"], &[]))].into();
        let name = |time: &str| set_of_time(&sets, time).map(|(n, _)| n.clone());
        assert_eq!((name("leisure"), name("work+admin"), name("admin"), name("any")), (Some("Tom and Léa".into()), Some("My week".into()), None, None));
        let dir = std::env::temp_dir().join(format!("sioul-sets-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "# mine\n[agenda]\nday_start = 8\n").unwrap();
        set_set(&path, "Tom and Léa", Some(&set(&["a/tom"], &["leisure", "the beach"]))).unwrap();
        let read = || toml::from_str::<Config>(&std::fs::read_to_string(&path).unwrap()).unwrap().agenda.sets;
        assert_eq!(read().get("Tom and Léa"), Some(&set(&["a/tom"], &["leisure"])), "a place is no time of Sioul's");
        assert!(std::fs::read_to_string(&path).unwrap().contains("# mine"));
        // Every area a set may be tied to, « Ménage » as the others, whose hours bring it.
        let areas: Vec<String> = Area::ALL.each().map(Area::id).collect();
        let areas: Vec<&str> = areas.iter().map(String::as_str).collect();
        set_set(&path, "Tom and Léa", Some(&set(&["a/tom"], &areas))).unwrap();
        assert_eq!(read().get("Tom and Léa").map(|s| s.times.clone()), Some(areas.iter().map(|a| a.to_string()).collect()));
        assert_eq!(set_of_time(&read(), "household").map(|(n, _)| n.clone()), Some("Tom and Léa".into()));
        set_set(&path, "Tom and Léa", None).unwrap();
        assert!(read().is_empty());
        assert!(set_set(&path, " ", Some(&set(&[], &[]))).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Conflicts follow people (research §5.2): two of your events at once
    /// conflict, whatever their agendas; a child's event nobody takes is
    /// nobody's conflict, with yours or with another child's, until you tick
    /// that pair (one car for both); an invitation you accepted in another's
    /// agenda needs you; availability only conflicts with nothing. What
    /// counts as at the same time is the same as before.
    #[test]
    fn conflicts_follow_people_and_the_matrix_holds_the_exceptions() {
        use crate::agenda::Occurrence;
        let at = |uid: &str, agenda: &str, start: i64| Occurrence { uid: uid.into(), key: format!("{uid}.ics"), summary: uid.into(), start, end: start + 3_600, agenda: agenda.into(), ..Occurrence::default() };
        let theirs = |o: Occurrence| Occurrence { theirs: true, ..o };
        let events = [
            at("meeting", "a/work", 36_000),
            at("call", "a/home", 37_800),
            theirs(at("dentist", "a/lea", 36_000)),
            theirs(at("swim", "a/tom", 37_000)),
            Occurrence { invited: true, accepted: true, ..theirs(at("school-meeting", "a/shared", 38_000)) },
            Occurrence { invited: true, ..at("unanswered", "a/home", 38_500) },
            Occurrence { busy: true, ..theirs(at("sam-busy", "a/sam", 36_500)) },
        ];
        let mine = |id: &str| agenda(id, Area::PERSONAL, Reaches::AllDay);
        let agendas = [mine("work"), mine("home"), Agenda { whose: Whose::Child, ..mine("lea") }, Agenda { whose: Whose::Child, ..mine("tom") }, Agenda { whose: Whose::Shared, ..mine("shared") }, Agenda { whose: Whose::Parent, access: Access::Availability, ..mine("sam") }];
        let pairs = |matrix: &Matrix| crate::overlaps::conflicts(&events, 0, matrix).iter().map(|o| format!("{}+{}", o.first.uid, o.second.uid)).collect::<Vec<_>>();
        assert_eq!(pairs(&Matrix::of(&Config::default(), &agendas)), ["meeting+call", "meeting+school-meeting", "call+school-meeting"], "yours, and the invitation you accepted");
        let ticked = config("[agenda.overlaps]\n\"a/lea|a/tom\" = true\n\"a/home|a/work\" = false\n");
        assert_eq!(pairs(&Matrix::of(&ticked, &agendas)), ["dentist+swim", "meeting+school-meeting", "call+school-meeting"], "one car for both children; work and home never compared");
    }

    /// What you say is written into the configuration in place, one field
    /// at a time, its comments kept, and read back; "" takes a field out,
    /// and the last one its table; a word that does not read is refused.
    #[test]
    fn an_agenda_s_settings_are_written_in_place() {
        let dir = std::env::temp_dir().join(format!("sioul-agendas-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "# mine\n[agenda]\nbetween = 10\n").unwrap();
        set_field(&path, "murena/lea-ecole", "whose", "child").unwrap();
        set_field(&path, "murena/lea-ecole", "name", "Léa").unwrap();
        set_field(&path, "murena/lea-ecole", "access", "availability").unwrap();
        set_warns(&path, "murena/lea-ecole", "local/home", Some(true)).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# mine") && text.contains("between = 10"), "{text}");
        let read = Config::load(&path).unwrap();
        let said = &read.agenda.calendars["murena/lea-ecole"];
        assert_eq!((said.whose.as_deref(), said.name.as_deref(), said.access.as_deref()), (Some("child"), Some("Léa"), Some("availability")));
        assert_eq!(read.agenda.overlaps.get("local/home|murena/lea-ecole"), Some(&true));
        assert!(set_field(&path, "murena/lea-ecole", "whose", "cousin").is_err());
        assert!(set_field(&path, "murena/lea-ecole", "colour", "red").is_err());
        // Someone else's: "shared" written where a Sioul 0.1.0 reads it (theirs there), the role beside it.
        set_field(&path, "local/kim", "whose", "someone").unwrap();
        let kim = Config::load(&path).unwrap().agenda.calendars["local/kim"].clone();
        assert_eq!((kim.whose.as_deref(), kim.role.as_deref(), kim.whose_word()), (Some("shared"), Some("someone"), Some(Whose::Someone)));
        // An older Sioul that says "partner" leaves the role behind: unread.
        assert_eq!(Said { whose: Some("partner".into()), ..kim.clone() }.whose_word(), Some(Whose::Partner));
        // Another word takes the role out; unsaid, both go.
        set_field(&path, "local/kim", "whose", "partner").unwrap();
        let kim = Config::load(&path).unwrap().agenda.calendars["local/kim"].clone();
        assert_eq!((kim.whose.as_deref(), kim.role.as_deref()), (Some("partner"), None));
        set_field(&path, "local/kim", "whose", "").unwrap();
        for field in ["whose", "name", "access"] {
            set_field(&path, "murena/lea-ecole", field, "").unwrap();
        }
        set_warns(&path, "murena/lea-ecole", "local/home", None).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("lea-ecole") && !text.contains("overlaps"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The availabilities are written one by one, by their ids: an
    /// availability, its mirror made then marked transparent, its share said
    /// made with its day, a second one; what a newer Sioul wrote in them kept
    /// through every write; a list written inline by hand read and written
    /// as tables; each taken out, what it was given back for Undo, the list
    /// gone with the last; the settings' format marked; an unknown id said.
    #[test]
    fn availabilities_are_written_one_by_one_and_keep_what_this_sioul_does_not_know() {
        use crate::availability::{Audience, Availability, Mirror, Share};
        let dir = std::env::temp_dir().join(format!("sioul-availabilities-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "# mine\nlanguage = \"fr\"\n\n[agenda]\nbetween = 5\n").unwrap();
        let read = || Config::load(&path).unwrap();
        let share = |way: &str, who: &str| Share { audience: if who.is_empty() { "link".into() } else { "person".into() }, who: who.into(), way: way.into(), account: "cloud".into(), ..Share::default() };
        let mut sam = Availability::new("For Sam", vec!["cloud/personal".into(), "work/main".into()], Audience::Person);
        sam.words.insert("work/main".into(), "Work".into());
        sam.shares.push(share("mirror-share", "sam"));
        put_availability(&path, &sam).unwrap();
        let config = read();
        assert_eq!((config.format, config.agenda.availabilities.clone()), (Some(crate::config::FORMAT), vec![sam.clone()]));
        assert_eq!(config.agenda.between, Some(5));
        put_mirror(&path, &sam.id, &Mirror { account: "cloud".into(), calendar: "busy-7f3c".into(), transparent: false }).unwrap();
        put_mirror(&path, &sam.id, &Mirror { account: "cloud".into(), calendar: "busy-7f3c".into(), transparent: true }).unwrap();
        put_share(&path, &sam.id, &Share { made: "2026-11-05".into(), ..share("mirror-share", "Sam") }).unwrap();
        let back = read().agenda.availabilities[0].clone();
        assert_eq!(back.mirrors, [Mirror { account: "cloud".into(), calendar: "busy-7f3c".into(), transparent: true }], "one mirror per account");
        assert_eq!((back.shares.len(), back.shares[0].made.as_str()), (1, "2026-11-05"), "the same share, said made");
        let public = Availability { shares: vec![share("mirror-link", "")], ..Availability::new("Public", vec!["cloud/personal".into()], Audience::Link) };
        let ((), said) = crate::changes::heard(|| put_availability(&path, &public).unwrap());
        assert_eq!(said, [crate::changes::Kind::Agendas], "every view of them told");
        let both = read().agenda.availabilities;
        assert_eq!((both.len(), both[1].rounding, both[1].horizon), (2, 15, 365), "a link: the quarter hour, a year");
        // A newer Sioul's fields, in the availability and in its share: kept through a write.
        let mut doc = crate::config::read_document(&path).unwrap();
        let first = availabilities_in(&mut doc, false).unwrap().unwrap().get_mut(0).unwrap();
        first.insert("colour", toml_edit::value("teal"));
        first["shares"].as_array_of_tables_mut().unwrap().get_mut(0).unwrap().insert("pigeon", toml_edit::value(true));
        crate::config::write_document(&path, &doc).unwrap();
        put_availability(&path, &Availability { name: "Sam".into(), ..back.clone() }).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("colour = \"teal\"") && text.contains("pigeon = true") && text.contains("# mine"), "{text}");
        assert_eq!(read().agenda.availabilities[0].name, "Sam");
        // Taken out one by one, each given back.
        assert_eq!(remove_share(&path, &sam.id, &share("mirror-share", "sam")).unwrap().map(|s| s.made), Some("2026-11-05".to_string()));
        assert_eq!(remove_mirror(&path, &sam.id, "cloud").unwrap().map(|m| m.calendar), Some("busy-7f3c".to_string()));
        assert!(read().agenda.availabilities[0].shares.is_empty() && read().agenda.availabilities[0].mirrors.is_empty());
        assert_eq!(remove_availability(&path, &public.id).unwrap().map(|a| a.name), Some("Public".to_string()));
        assert_eq!(remove_availability(&path, &public.id).unwrap(), None, "not there: nothing");
        assert!(put_share(&path, "no-such-id", &share("mirror-link", "")).is_err());
        assert_eq!(remove_availability(&path, &sam.id).unwrap().map(|a| a.id), Some(sam.id.clone()));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("availabilities") && text.contains("between = 5") && text.contains(&format!("format = {}", crate::config::FORMAT)), "{text}");
        // Written inline, by hand: read, then written as tables.
        std::fs::write(&path, "[agenda]\navailabilities = [{ id = \"x1\", name = \"Inline\", agendas = [\"cloud/personal\"] }]\n").unwrap();
        assert_eq!(read().agenda.availabilities[0].name, "Inline");
        put_share(&path, "x1", &share("mirror-link", "")).unwrap();
        let config = read();
        assert_eq!((config.agenda.availabilities.len(), config.agenda.availabilities[0].shares.len(), config.agenda.availabilities[0].name.as_str()), (1, 1, "Inline"));
        assert!(std::fs::read_to_string(&path).unwrap().contains("[[agenda.availabilities.shares]]"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The words that leave a placeholder out of an availability's busy time
    /// (`Availability::not_busy`): written by agenda, read back as typed,
    /// blank ones dropped, the field taken out once none is left; a write
    /// that does not name them (an older Sioul's, which does not know them)
    /// keeps them as they were.
    #[test]
    fn the_placeholders_words_are_written_by_agenda_and_kept_by_an_older_write() {
        use crate::availability::{Audience, Availability};
        let dir = std::env::temp_dir().join(format!("sioul-not-busy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "[agenda]\nbetween = 5\n").unwrap();
        let read = || Config::load(&path).unwrap().agenda.availabilities;
        let mut own = Availability::new("For Sam", vec!["cloud/bookings".into(), "cloud/personal".into()], Audience::Person);
        own.not_busy.insert("cloud/bookings".into(), vec!["Indisponible".into(), "  ".into(), "Fermé".into()]);
        own.not_busy.insert("cloud/personal".into(), vec![" ".into()]);
        put_availability(&path, &own).unwrap();
        let back = read();
        assert_eq!(back[0].not_busy, [("cloud/bookings".to_string(), vec!["Indisponible".to_string(), "Fermé".to_string()])].into(), "blank words and an agenda with none left out");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("not_busy = { \"cloud/bookings\" = [\"Indisponible\", \"Fermé\"] }"), "{text}");
        // An older Sioul renames it: its `set_availability_fields` writes the fields it knows (those
        // of 0.5), each into the table, and leaves the others as they were; the words stay.
        let mut doc = crate::config::read_document(&path).unwrap();
        let table = availabilities_in(&mut doc, false).unwrap().unwrap().get_mut(0).unwrap();
        let renamed = Availability { name: "Sam".into(), ..back[0].clone() };
        table.insert("id", toml_edit::value(renamed.id.as_str()));
        table.insert("name", toml_edit::value(renamed.name.as_str()));
        table.insert("agendas", toml_edit::value(words_array(&renamed.agendas)));
        table.remove("words");
        table.insert("rounding", toml_edit::value(i64::from(renamed.rounding)));
        table.insert("horizon", toml_edit::value(i64::from(renamed.horizon)));
        table.insert("closing", toml_edit::value(renamed.closing));
        crate::config::write_document(&path, &doc).unwrap();
        assert_eq!((read()[0].name.as_str(), &read()[0].not_busy), ("Sam", &back[0].not_busy), "renamed by an older Sioul, the words kept");
        // None left: the field goes.
        put_availability(&path, &Availability { not_busy: Default::default(), ..read()[0].clone() }).unwrap();
        assert!(read()[0].not_busy.is_empty());
        assert!(!std::fs::read_to_string(&path).unwrap().contains("not_busy"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A calendar of busy blocks Sioul keeps, a mirror of the list or the
    /// calendar of the single share of before, is marked so, and the matrix
    /// never ticks it by the rule: derived from your own events, it is no
    /// agenda of yours to compare.
    #[test]
    fn a_mirror_is_marked_and_never_compared_by_the_rule() {
        let mut config = Config::default();
        config.agenda.availabilities.push(crate::availability::Availability { id: "a1".into(), mirrors: vec![crate::availability::Mirror { account: "cloud".into(), calendar: "busy-7f3c".into(), transparent: true }], ..Default::default() });
        config.agenda.availability = Some(crate::availability::Single { account: "cloud".into(), calendar: "busy-old".into(), ..Default::default() });
        let of = |id: &str| Agenda::of(&collection("cloud", id, &["VEVENT"]), &Said::default(), &config, false, &|| true);
        let (mirror, old, personal) = (of("busy-7f3c"), of("busy-old"), of("personal"));
        assert!(mirror.mirror && old.mirror && !personal.mirror);
        assert!(!in_filter(&mirror) && !in_filter(&old) && in_filter(&personal), "never offered in a filter of agendas");
        let matrix = Matrix::of(&config, &[mirror.clone(), personal.clone()]);
        assert!(matrix.usual(&personal.id, &personal.id) && !matrix.usual(&mirror.id, &mirror.id) && !matrix.usual(&mirror.id, &personal.id));
    }

    /// A calendar someone else shares with you sits apart (the person's word
    /// of 15 December 2026: a shared calendar among the person's own): by
    /// Nextcloud's name for it, it is shared with you, its owner named, unless
    /// you said whose it is; yours stays yours.
    #[test]
    fn a_calendar_shared_with_you_is_never_among_yours() {
        let config = Config::default();
        let shared = Agenda::of(&collection("cloud", "club_shared_by_sam", &["VEVENT", "VTODO"]), &Said::default(), &config, false, &|| true);
        assert_eq!((shared.whose, shared.person.as_str()), (Whose::Someone, "Sam"), "its server's owner, as its server names them");
        assert!(shared.theirs() && shared.owner_from == OwnerFrom::Server);
        let said = Said { whose: Some("partner".into()), name: Some("D.".into()), ..Said::default() };
        let named = Agenda::of(&collection("cloud", "club_shared_by_sam", &["VEVENT"]), &said, &config, false, &|| true);
        assert_eq!((named.whose, named.person.as_str()), (Whose::Partner, "D."), "your word first");
        let mine = Agenda::of(&collection("cloud", "personal", &["VEVENT"]), &Said::default(), &config, false, &|| true);
        assert_eq!((mine.whose, mine.person.as_str()), (Whose::Yours, ""));
    }

    /// "Counts as busy time" (26 November 2026), one value per agenda:
    /// another person's never, whatever is said; a subscribed calendar by its
    /// word (`engagements`), a calendar of holidays never; your word, else the
    /// extensions' choices when they agree; yours by its server's mark, else
    /// yes unless its server says it is someone else's; a child's or a shared
    /// one only by your word, never by a server's opaque default; a word its
    /// server's mark differs from waits to be written there.
    #[test]
    fn counts_as_busy_time_is_one_value_per_agenda() {
        let of_with = |config: &Config, account: &str, id: &str, said: Said, server: Server| {
            let agenda = Agenda::of(&collection(account, id, &["VEVENT"]), &said, config, false, &|| true);
            busy_time(&agenda, config, server)
        };
        let plain = Config::default();
        let of = |said: Said, server: Server| of_with(&plain, "a", "cal", said, server);
        let mark = |transparent: bool| Server { mark: Some(transparent), owned: Some(true) };
        let word = |w: &str| Said { busy_time: Some(w.into()), ..Said::default() };
        assert_eq!(of(Said::default(), Server::default()), BusyTime { counts: true, from: BusySource::Default, server_keeps: false, pending: false, differs: false }, "yours, no server mark: it counts");
        assert_eq!(of(Said::default(), mark(true)), BusyTime { counts: false, from: BusySource::Server, server_keeps: true, pending: false, differs: false }, "its server's transparent");
        assert!(of(Said::default(), mark(false)).counts, "its server's opaque");
        assert!(!of(Said::default(), Server { mark: None, owned: Some(false) }).counts, "a calendar you did not author: not by default");
        assert_eq!(of(word("no"), mark(false)), BusyTime { counts: false, from: BusySource::Word, server_keeps: true, pending: true, differs: false }, "your word, not yet on its server");
        assert!(!of(word("no"), mark(true)).pending, "your word, its server already says it");
        assert_eq!(of(word("maybe"), mark(true)).from, BusySource::Server, "a word this Sioul does not know is unsaid");
        let child = Said { whose: Some("child".into()), ..Said::default() };
        assert!(!of(child.clone(), mark(false)).counts, "a child's agenda on your server: never by its opaque default");
        assert!(of(Said { busy_time: Some("yes".into()), ..child }, mark(false)).counts, "a child's by your word");
        assert!(!of(Said { whose: Some("shared".into()), ..Said::default() }, Server::default()).counts, "a shared one: not unless said");
        let partner = Said { whose: Some("partner".into()), ..Said::default() };
        assert!(!of(partner.clone(), mark(false)).counts && of(partner.clone(), mark(false)).changeable(), "another person's: not by default");
        assert!(of(Said { busy_time: Some("yes".into()), ..partner }, mark(false)).counts, "another person's by your word");
        // Sioul's own copy of your busy times: never, whatever is said, not to be changed.
        let mut copies = Config::default();
        copies.agenda.availability = Some(crate::availability::Single { account: "a".into(), calendar: "cal".into(), ..Default::default() });
        let copy = of_with(&copies, "a", "cal", word("yes"), mark(false));
        assert!(!copy.counts && copy.from == BusySource::Copy && !copy.changeable());
        // A subscribed calendar: its word is `engagements`; holidays never.
        let feeds = config("[agenda.subscriptions.timetable]\nurl = \"https://calendar.example.org/t.ics\"\nengagements = true\n\n[agenda.subscriptions.days]\nurl = \"https://calendar.example.org/h.ics\"\nholidays = \"public\"\nengagements = true\n\n[agenda.subscriptions.club]\nurl = \"https://calendar.example.org/c.ics\"\n");
        assert_eq!(of_with(&feeds, vdir::SUBSCRIBED, "timetable", Said::default(), Server::default()).from, BusySource::Word);
        assert!(of_with(&feeds, vdir::SUBSCRIBED, "timetable", Said::default(), Server::default()).counts);
        let holidays = of_with(&feeds, vdir::SUBSCRIBED, "days", Said::default(), Server::default());
        assert!(!holidays.counts && !holidays.changeable());
        assert!(!of_with(&feeds, vdir::SUBSCRIBED, "club", Said::default(), Server::default()).counts, "unsaid: off");
        // The extensions writing into it: their choices mark their own events alone, never the
        // calendar's value (F7: a pupil's lessons never silence your own events in it, nor reach your server).
        let lessons = config("[extensions.calendars]\n\"school/p-1\" = \"a/cal\"\n\"school/p-2\" = \"a/cal\"\n\n[extensions.busy]\n\"school/p-1\" = false\n\"school/p-2\" = false\n");
        assert_eq!(extension_agendas(&lessons, "a/cal"), vec!["school/p-1".to_string(), "school/p-2".to_string()]);
        let by_extension = of_with(&lessons, "a", "cal", Said::default(), mark(false));
        assert_eq!(by_extension, BusyTime { counts: true, from: BusySource::Server, server_keeps: true, pending: false, differs: false }, "its server's mark, the lessons' choice aside");
        assert!(!of_with(&lessons, "a", "cal", word("no"), mark(false)).counts, "your word decides the calendar");
        // A child's agenda its server counts while nothing was said: said, never written.
        let opaque_child = of(Said { whose: Some("child".into()), ..Said::default() }, mark(false));
        assert!(!opaque_child.counts && opaque_child.differs && !opaque_child.pending);
        assert!(!of(Said { whose: Some("child".into()), ..Said::default() }, mark(true)).differs, "transparent there too: nothing to say");
        // An agenda of theirs you said counts holds your time, for do-not-disturb too.
        let counted = crate::agenda::Occurrence { theirs: true, counted: true, start: 0, end: 3600, ..crate::agenda::Occurrence::default() };
        assert!(counted.holds_time() && crate::busy::own_event(&counted) && crate::busy::holds_you(&counted));
        assert!(!crate::busy::holds_you(&crate::agenda::Occurrence { invited: true, ..counted.clone() }), "an invitation there, once accepted alone");
        assert!(!crate::agenda::Occurrence { counted: false, ..counted.clone() }.holds_time());
        // The word is written leniently, read back, and taken out with "".
        let dir = std::env::temp_dir().join(format!("sioul-busy-word-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "").unwrap();
        set_field(&path, "a/cal", "busy_time", "No").unwrap();
        assert!(set_field(&path, "a/cal", "busy_time", "often").is_err());
        let read: Config = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(read.agenda.calendars["a/cal"].busy_word(), Some(false));
        set_field(&path, "a/cal", "busy_time", "").unwrap();
        let read: Config = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(!read.agenda.calendars.contains_key("a/cal"), "taken out, its table with it");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The calendar Nextcloud makes of the cards' birthdays is opaque on its
    /// server and read only, so it read as a shared calendar « its server
    /// counts »: none of it is anyone's time. A calendar a program makes
    /// (that one, an app's own) neither counts nor says its server counts it;
    /// your word still decides; a child's opaque calendar still says it.
    #[test]
    fn the_birthdays_calendar_never_says_its_server_counts_it() {
        let plain = Config::default();
        let opaque = Server { mark: Some(false), owned: Some(true) };
        let of = |account: &str, id: &str, said: Said, read_only: bool| busy_time(&Agenda::of(&collection(account, id, &["VEVENT"]), &said, &plain, read_only, &|| true), &plain, opaque);
        let birthdays = of("cloud", "contact_birthdays", Said::default(), true);
        assert_eq!(birthdays, BusyTime { counts: false, from: BusySource::Default, server_keeps: true, pending: false, differs: false }, "neither counted nor said to differ");
        assert!(!of("cloud", "contact_birthdays", Said { whose: Some("shared".into()), ..Said::default() }, true).differs, "said shared: still nothing to say");
        assert!(!of("cloud", "contact_birthdays", Said::default(), false).counts, "read as yours: still not your time");
        assert!(!of("cloud", "app-generated--deck--board-2", Said::default(), false).counts, "an app's own calendar");
        assert!(of("cloud", "contact_birthdays", Said { busy_time: Some("yes".into()), ..Said::default() }, true).counts, "your word decides");
        assert!(of("cloud", "child", Said { whose: Some("child".into()), ..Said::default() }, false).differs, "a child's opaque calendar still says it");
        assert!(of("cloud", "birthdays-of-the-club", Said::default(), false).counts, "only the folder's own name, never a word inside another");
        assert!(made_by_a_program("contact_birthdays") && made_by_a_program("app-generated--x") && !made_by_a_program("personal"));
        // As sync names their folders, from their addresses.
        let google = |id: &str| made_by_a_program(&vdir::folder_id(&format!("/caldav/v2/{id}/")));
        assert!(google("en.french%23holiday%40group.v.calendar.google.com") && google("a1b2%40import.calendar.google.com") && google("a1b2@import.calendar.google.com") && !google("a1b2%40group.calendar.google.com") && !google("jane%40example.org"));
    }

    /// One owner, chosen in one place: a person's relation says whether it
    /// is a child's, a partner's or someone else's, and the words written are
    /// ones an older Sioul reads the same.
    #[test]
    fn an_agenda_s_owner_is_one_choice_and_its_person_s_relation_says_the_rest() {
        let person = |id: &str, name: &str, relation: &str| crate::persons::Person { id: id.into(), name: name.into(), relation: relation.into(), ..Default::default() };
        let mut persons = crate::persons::Persons { persons: vec![person("lea", "Léa", "child"), person("sam", "Sam", "partner"), person("kim", "Kim", "kin")], ..Default::default() };
        let dir = std::env::temp_dir().join(format!("sioul-agenda-owner-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "").unwrap();
        let read = || -> Said { toml::from_str::<Config>(&std::fs::read_to_string(&path).unwrap()).unwrap().agenda.calendars.get("a/cal").cloned().unwrap_or_default() };
        let words = |said: &Said| [&said.whose, &said.role, &said.person, &said.name].map(|w| w.clone().unwrap_or_default());
        let shown = |said: &Said, persons: &crate::persons::Persons| {
            let a = Agenda::of(&collection("a", "cal", &["VEVENT"]), said, &Config::default(), false, &|| true).with_persons(persons);
            (a.whose, a.person, a.person_id, a.owner_from)
        };
        for (owner, written, whose, name, id) in [
            (Owner::Person("lea".into()), ["child", "", "lea", "Léa"], Whose::Child, "Léa", "lea"),
            (Owner::Person("kim".into()), ["shared", "someone", "kim", "Kim"], Whose::Someone, "Kim", "kim"),
            (Owner::Contact(" Lou ".into()), ["shared", "someone", "", "Lou"], Whose::Someone, "Lou", ""),
            (Owner::Program, ["shared", "", "", ""], Whose::Shared, "", ""),
            (Owner::Person("sam".into()), ["partner", "", "sam", "Sam"], Whose::Partner, "Sam", "sam"),
            (Owner::Me, ["yours", "", "", ""], Whose::Yours, "", ""),
        ] {
            set_owner(&path, "a/cal", &owner, &persons).unwrap();
            let said = read();
            assert_eq!(words(&said), written.map(String::from), "{owner:?}");
            assert_eq!(shown(&said, &persons), (whose, name.to_string(), id.to_string(), OwnerFrom::Said), "{owner:?}");
        }
        assert!(set_owner(&path, "a/cal", &Owner::Person("nobody".into()), &persons).is_err());
        assert_eq!(words(&read())[0], "yours", "refused: nothing written");
        set_owner(&path, "a/cal", &Owner::Unsaid, &persons).unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains("a/cal"), "nothing said: no table left");
        // Their page says another relation: the agenda follows it, with a child's ways.
        set_owner(&path, "a/cal", &Owner::Person("kim".into()), &persons).unwrap();
        set_field(&path, "a/cal", "parent", "Alex").unwrap();
        let of = |persons: &crate::persons::Persons| Agenda::of(&collection("a", "cal", &["VEVENT"]), &read(), &Config::default(), false, &|| true).with_persons(persons);
        assert_eq!((of(&persons).whose, of(&persons).parent), (Whose::Someone, String::new()));
        persons.persons[2].relation = "child".into();
        assert_eq!((of(&persons).whose, of(&persons).parent.as_str()), (Whose::Child, "Alex"));
        assert_eq!(of(&persons).with_persons(&persons), of(&persons), "asked twice, the same");
        // One read by its address, or that a program of its server makes: nobody's until you say.
        for (account, id, from) in [(vdir::SUBSCRIBED, "club", OwnerFrom::Default), ("a", "contact_birthdays", OwnerFrom::Server)] {
            let a = Agenda::of(&collection(account, id, &["VEVENT"]), &Said::default(), &Config::default(), true, &|| true);
            assert_eq!((a.whose, a.owner_from), (Whose::Shared, from));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// I/O audit #12: the configuration as the calendars read it (`read_config`) is looked
    /// up and compared under the lock, read and parsed outside it.
    #[test]
    fn the_calendars_configuration_cache_holds_its_lock_for_copies_only() {
        let source = include_str!("agendas.rs");
        let body = source.split("pub fn read_config() -> Arc<Config>").nth(1).unwrap().split("\n}\n").next().unwrap();
        let held: Vec<&str> = body.match_indices("KEPT.lock()").map(|(at, _)| body[at..].split(';').next().unwrap()).collect();
        assert_eq!(held.len(), 3, "a look, a comparison, a configuration kept");
        for statement in &held {
            assert!(!statement.contains("files::read(") && !statement.contains("toml::from_str"), "{statement}");
        }
        // The comparison's guard ends before the parse.
        let (compared, parsed) = (body.find("let mut kept = KEPT.lock()").unwrap(), body.find("toml::from_str::<Config>").unwrap());
        assert!(body[compared..parsed].contains("\n    }\n"), "its block closes first");
    }
}
