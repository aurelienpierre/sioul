// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The tie index: every tie Sioul knows, read from both ends, in memory
//! (docs/research/link-graph.md, §1).
//!
//! Each tie stays written where it is (`links`: "each link lives in the thing
//! that makes it"): in a task, an event, a note, a draft, a budget line, the
//! local `links.toml`, the money store, the persons, papers, letters and
//! contracts, a project's routes and files, a message's headers. The index
//! gathers them in one pass, the reverse entry made with the forward one, so
//! that a thing's ties are read from either end without going over
//! everything again. Nothing is copied into a store of its own and nothing
//! migrates.
//!
//! **It is never written anywhere**: not to a file, a cache, the sharing or a
//! log line. It holds the ties of sealed stores (persons, papers, health)
//! beside the plain ones, and written out it would undo their sealing.
//!
//! Addresses are kept once, in one table; a tie is two small numbers into it,
//! its kind (`How`), and what the Porch must say of a message at its ends for
//! the tie to be followed (`Need`). A tie Sioul computed from a message's
//! headers (a reply, a conversation, its sender, a project's routes, the ties
//! Sioul makes to a project as mail arrives) passes only through mail the
//! Porch admits, as a project's page and the agents' consent take it
//! (`projectview::mail_of`, `mailindex::Threads::through`): a forged message
//! citing two conversations never joins them. A tie made by hand is followed
//! as written.
//!
//! A movement is derived (`movements`), not stored: the index takes the
//! movements the budgets page derives, gives each its one address
//! (`Movement::address`), and maps every other key a movement is named by (its
//! line's, its occurrence's, its bank line's, `sioul:movement/<any of them>`)
//! to it.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::agenda::EventRef;
use crate::config::Config;
use crate::consent::Consent;
use crate::contracts::Contract;
use crate::invoice::Invoice;
use crate::letters::Letters;
use crate::links::{self, Kind, Loaded, Related, World};
use crate::money::Money;
use crate::movements::Movement;
use crate::papers::Paper;
use crate::persons::Persons;
use crate::porch::{Admission, Gate};
use crate::timelog::Session;
use serde::Serialize;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

/// How two things are tied: what the tie says, in words from each end, and
/// how strongly it ties them (`chain::Weights::strength`). Declared from the
/// closest to the loosest: when two things are tied twice, the first says how.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum How {
    /// A task and the appointment it prepares (`pairs`).
    Appointment,
    /// A task that waits for another.
    Waits,
    /// A step and its bigger task.
    Step,
    /// Made from: a task from a message, a letter or a paper's renewal; a budget line from what tells of it.
    Source,
    /// A reply and the message it answers; a draft and the message it answers.
    Answers,
    /// A thing and the note that describes it.
    Note,
    /// A movement and what tells of it for sure: its line, a message, a letter, an invoice.
    Told,
    /// Tied by hand, or by a link that says nothing more.
    Link,
    /// A movement and what probably tells of it ("probably the same as …").
    ToldProbably,
    /// A movement and the contract it pays.
    Contract,
    /// A contract and the paper it is held in.
    ContractPaper,
    /// A paper or a letter and the person it is for.
    For,
    /// A stand-in event in your agenda and the child's event it stands for (`holders`).
    StandIn,
    /// A child's event and who takes it (`holders`).
    TakenBy,
    /// Movements together: instalments, an order charged in parts.
    Together,
    /// A person and their contact card.
    Card,
    /// A thing and its project: REFID, a tie, a note in its files, a letter's or an invoice's.
    Project,
    /// A task's contact, an event's guest.
    Contact,
    /// A message and its sender's card.
    Sender,
    /// A note and what it mentions.
    Mention,
    /// A movement and the budget it counts in.
    Budget,
    /// A project and the budget its invoices go to.
    ProjectBudget,
    /// A site and the person it is opened for.
    SiteFor,
    /// An event and the person whose agenda holds it.
    Agenda,
    /// A child's other parent and the child.
    Parent,
    /// Two messages of one conversation, the one citing the other without answering it.
    Conversation,
    /// A message and a project, by the project's routes alone.
    Routes,
    /// A project or an invoice and its client's card, by name.
    Client,
    /// A contract and the card of whom it is with, by name.
    Party,
}

impl How {
    /// Its words seen from its first end (`how-<id>` in the Fluent files): "source", Made from.
    pub fn forward(self) -> &'static str {
        match self {
            How::Appointment => "appointment",
            How::Waits => "waits-for",
            How::Step => "part-of",
            How::Source => "source",
            How::Answers => "answers",
            How::Note => "note",
            How::Told => "told-by",
            How::Link => "link",
            How::ToldProbably => "probably-told-by",
            How::Contract => "contract",
            How::ContractPaper => "paper",
            How::For => "for",
            How::StandIn => "stands-for",
            How::TakenBy => "taken-by",
            How::Together => "together",
            How::Card => "card",
            How::Project | How::Routes => "project",
            How::Contact => "contact",
            How::Sender => "from",
            How::Mention => "mentions",
            How::Budget | How::ProjectBudget => "budget",
            How::SiteFor => "opened-for",
            How::Agenda => "agenda-of",
            How::Parent => "parent-of",
            How::Conversation => "conversation",
            How::Client => "client",
            How::Party => "party",
        }
    }

    /// Its words seen from its second end: "made", Made into.
    pub fn back(self) -> &'static str {
        match self {
            How::Appointment => "prepared-by",
            How::Waits => "unblocks",
            How::Step => "step",
            How::Source => "made",
            How::Answers => "answered-by",
            How::Note => "notes-of",
            How::Told => "payment",
            How::Link => "link",
            How::ToldProbably => "probable-payment",
            How::Contract | How::Budget => "payments",
            How::ContractPaper | How::Party => "contract",
            How::For => "theirs",
            How::StandIn => "stand-in",
            How::TakenBy => "takes",
            How::Together => "together",
            How::Card => "person",
            How::Project | How::Routes => "in-project",
            How::Contact => "involves",
            How::Sender => "sent",
            How::Mention => "mentioned-by",
            How::ProjectBudget => "project",
            How::SiteFor => "site",
            How::Agenda => "agenda",
            How::Parent => "other-parent",
            How::Conversation => "conversation",
            How::Client => "client-of",
        }
    }

    /// Every kind, for the words' check.
    pub const ALL: [How; 29] = [
        How::Appointment,
        How::Waits,
        How::Step,
        How::Source,
        How::Answers,
        How::Note,
        How::Told,
        How::Link,
        How::ToldProbably,
        How::Contract,
        How::ContractPaper,
        How::For,
        How::StandIn,
        How::TakenBy,
        How::Together,
        How::Card,
        How::Project,
        How::Contact,
        How::Sender,
        How::Mention,
        How::Budget,
        How::ProjectBudget,
        How::SiteFor,
        How::Agenda,
        How::Parent,
        How::Conversation,
        How::Routes,
        How::Client,
        How::Party,
    ];
}

/// What the Porch must say of a message at a tie's end for the tie to be
/// followed (`porch::Admission`), as `projectview::mail_of` asks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Need {
    /// Written by hand or by a thing of yours: followed as written.
    Nothing,
    /// Computed from what the message says (a conversation, a route on its
    /// subject, a tie Sioul made as it arrived): never through mail the Porch set aside.
    NotSetAside,
    /// Computed from its sender's address (its card, a route on its sender):
    /// only when something proves it comes from that address.
    Proven,
}

/// What the window, or an agent, may follow (decision 20 of the design;
/// docs/research/link-graph.md, §7).
pub trait Rule {
    /// The Porch's word on a message stored at `path` (`porch::Gate`): none when it cannot tell.
    fn admission(&self, uri: &str, path: &Path) -> Option<Admission>;
    /// An event of an agenda shared for its availability alone: shown "Busy", never walked through.
    fn busy(&self, _uri: &str) -> bool {
        false
    }
    /// Health (`consent::Consent::keep_errands`): shown in the window, which then keeps itself from the overview of apps.
    fn health(&self, _uri: &str) -> bool {
        false
    }
    /// Whether a thing may be shown and walked through at all: always in the
    /// window; for an agent, as its consent says.
    fn shows(&self, _uri: &str) -> bool {
        true
    }
    /// Whether ties of this kind may be followed: all in the window; an agent
    /// never learns which cards are a person, nor a child's other parent
    /// (docs/persons.md, "What agents see").
    fn follows_how(&self, _how: How) -> bool {
        true
    }
}

/// Every message as it stands, nothing busy, nothing health: a test's rule,
/// or a reading with no Porch to ask (as `projectview::mail_of` without a gate).
pub struct Open;

impl Rule for Open {
    fn admission(&self, _uri: &str, _path: &Path) -> Option<Admission> {
        Some(Admission::Admitted)
    }
}

/// The window's rule: the Porch's checks for mail, the agendas shared for
/// their availability alone, and health, as agents' consent computes it.
pub struct Gates {
    /// The Porch's checks; none, every message as it stands. Shared, so that
    /// the kept index (`kept`) keeps it across readings while the Porch's
    /// own inputs stay.
    pub gate: Option<Arc<Gate>>,
    /// The events of agendas shared for their availability alone, by address.
    pub busy: BTreeSet<String>,
    /// Health (`Consent::keep_errands`, `Consent::keep_agendas`): its `is_health`.
    pub health: Consent,
    /// The Porch's word on each message asked, once per reading: a message
    /// is asked at each of its ties.
    pub said: std::sync::Mutex<HashMap<String, Option<Admission>>>,
}

impl Rule for Gates {
    fn admission(&self, uri: &str, path: &Path) -> Option<Admission> {
        let Some(gate) = &self.gate else { return Some(Admission::Admitted) };
        if let Some(said) = self.said.lock().ok().and_then(|said| said.get(uri).cloned()) {
            return said;
        }
        let said = gate.admission_of_file(path);
        if let Ok(mut kept) = self.said.lock() {
            kept.insert(uri.to_string(), said.clone());
        }
        said
    }

    fn busy(&self, uri: &str) -> bool {
        self.busy.contains(uri)
    }

    fn health(&self, uri: &str) -> bool {
        self.health.is_health(uri)
    }
}

impl Gates {
    /// As the configuration says: its Porch (`porch::Gate::load`), its
    /// agendas shared for availability alone, its errands and children's
    /// health events (as `sioul mcp` keeps them from agents).
    pub fn read(config: &Config, loaded: &Loaded, sources: &Sources) -> Gates {
        Gates::with_gate(config, loaded, sources, Arc::new(Gate::load(config, crate::zone::now().timestamp().as_second())))
    }

    /// `read`, with the Porch's checks given (`kept` keeps them while the Porch's inputs stay).
    pub fn with_gate(config: &Config, loaded: &Loaded, sources: &Sources, gate: Arc<Gate>) -> Gates {
        let collections = crate::vdir::collections(crate::vdir::Kind::Calendars);
        let busy_dirs: BTreeSet<std::path::PathBuf> = crate::agendas::all(config).iter().filter(|a| a.busy()).filter_map(|a| collections.iter().find(|c| crate::agendas::place(c) == a.id).map(|c| c.dir.clone())).collect();
        let busy = loaded.events.iter().filter(|e| Path::new(&e.key).parent().is_some_and(|d| busy_dirs.contains(d))).map(|e| links::event_uri(&e.uid)).collect();
        let mut health = Consent::new(&[], true);
        let recorded = crate::health::HealthState::errand_uids(&crate::health::HealthState::default_path());
        health.keep_errands(loaded, recorded.as_ref());
        health.keep_agendas(loaded, &BTreeSet::new(), &sources.children);
        Gates { gate: Some(gate), busy, health, said: Default::default() }
    }
}

/// The index of one reading (`Loaded`) with the window's rule: the window
/// keeps it beside that reading until a change asks for another.
pub struct Built {
    pub index: TieIndex,
    pub gates: Gates,
    /// How long its stores took to read (`Sources::read`, `Gates::read`), for the `sioul-perf` line.
    pub read_in: std::time::Duration,
}

impl Built {
    /// Read as `config` says, beside `loaded`.
    pub fn of(config: &Config, loaded: &Loaded) -> Built {
        Built::of_with(config, loaded, Vec::new())
    }

    /// `of`, with the phones' texts of the last days the window read (`Sources::texts`).
    pub fn of_with(config: &Config, loaded: &Loaded, texts: Vec<TextSource>) -> Built {
        let began = std::time::Instant::now();
        let mut sources = Sources::read(config, loaded);
        sources.texts = texts;
        let gates = Gates::read(config, loaded, &sources);
        let read_in = began.elapsed();
        Built { index: TieIndex::build(&loaded.world(), &sources), gates, read_in }
    }

    /// `loaded`'s world, reading this index by this rule.
    pub fn world<'a>(&'a self, loaded: &'a Loaded) -> World<'a> {
        loaded.world_with(&self.index, &self.gates)
    }
}

/// The index and the rule it is read by, as a `World` carries them (`Loaded::world_with`).
#[derive(Clone, Copy)]
pub struct Ties<'a> {
    pub index: &'a TieIndex,
    pub rule: &'a dyn Rule,
}

/// What the index read in stores of their own names a thing by: who a
/// movement is with, its amount and its day; a paper's, a contract's, an
/// invoice's, a person's or a budget's title.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Named {
    pub title: String,
    /// Names only, no sentence: a paper's holder, a contract's party, an invoice's number.
    pub detail: String,
    /// Its date, Unix seconds: a movement's day, a letter's arrival, an invoice's date.
    pub when: Option<i64>,
    /// A movement's amount, signed (+ in, − out).
    pub amount: Option<Money>,
}

/// Everything the index reads beyond `Loaded`: the stores with ties of their own.
#[derive(Debug, Clone, Default)]
pub struct Sources {
    /// The movements the budgets page derives (`movements::books`).
    pub movements: Vec<Movement>,
    /// Each budget's id and title.
    pub budgets: Vec<(String, String)>,
    pub persons: Persons,
    pub papers: Vec<Paper>,
    pub letters: Option<Letters>,
    pub contracts: Vec<Contract>,
    pub invoices: Vec<Invoice>,
    /// The time noted (`timelog`): folded into each task as a count, never a thing of its own.
    pub sessions: Vec<Session>,
    /// The events of a person's agenda (a child's, a partner's, another parent's): (event UID, person id).
    pub agendas: Vec<(String, String)>,
    /// Who takes a child's event (`holders`): (event UID, their address).
    pub taken: Vec<(String, String)>,
    /// The children's agendas, by place (`agendas::place`).
    pub children: BTreeSet<String>,
    /// The phones' calls of the month (`calls::Object`), each named and tied to its card.
    pub calls: Vec<CallSource>,
    /// The tasks the call-back rules made (`callback`), each tied to its calls.
    pub call_tasks: Vec<CallTask>,
    /// Clients (`clients`): each one's address, name, cards and what is tied to it.
    pub clients: Vec<crate::clients::ties::ClientTies>,
    /// Bookmarks (`bookmarks`), as the sealed store gives them: none while it cannot be opened.
    pub bookmarks: Vec<crate::bookmarks::Bookmark>,
    /// Supplies (`supplies`), those archived too.
    pub supplies: Vec<crate::supplies::Supply>,
    /// The phones' texts of the last days, each named (`TextSource`): the window gives them
    /// (`Built::of_with`), since their store opens with the sharing's key, which it holds.
    pub texts: Vec<TextSource>,
}

/// A text of a phone as the index names it: never tied, found by "Link to…".
#[derive(Debug, Clone, Default)]
pub struct TextSource {
    /// `sioul:text/…` (`links::text_uri`): no number in it.
    pub address: String,
    /// Whom it is with: their card's name, else their number as your region writes it.
    pub title: String,
    /// Its first words, on one line.
    pub detail: String,
    /// When it was sent or arrived, Unix seconds.
    pub when: i64,
}

/// A call of a phone as the index names and ties it.
#[derive(Debug, Clone, Default)]
pub struct CallSource {
    /// `sioul:call/…` (`calls::address`).
    pub address: String,
    /// "Missed call from Noa Linden" (`calls::object_title`).
    pub title: String,
    /// The number, as your region writes it; "" hidden.
    pub detail: String,
    /// When it began, Unix seconds.
    pub when: i64,
    /// When it began (ms) and its way, as a task's calls line names it (`callback::Mark`).
    pub mark: crate::callback::Mark,
    /// The cards of whom it was with: every card your address books have
    /// the number on (a household's landline is on several), first the one
    /// that names it.
    pub cards: Vec<String>,
}

/// A task the call-back rules made, as its own lines say it (`callback::Kept`).
#[derive(Debug, Clone, Default)]
pub struct CallTask {
    pub uid: String,
    /// Whom it is for: their card's address.
    pub person: String,
    /// The calls it was made from.
    pub calls: Vec<crate::callback::Mark>,
    /// The call that closed it, once one did.
    pub called: Option<crate::callback::Mark>,
}

/// The phones' calls of the month and the tasks the call-back rules made,
/// as the index reads them: each call named in your language, with the card
/// its number has in your address books.
fn call_sources(config: &Config, loaded: &Loaded) -> (Vec<CallSource>, Vec<CallTask>) {
    let root = crate::calls::folder();
    if !root.join(crate::calls::LOG).present_dir() {
        return (Vec::new(), Vec::new());
    }
    let region = crate::reach::region(config);
    let now_ms = crate::zone::now().timestamp().as_millisecond();
    let threshold = crate::calls::threshold(config);
    let tr = crate::agenda::translator();
    // Every card a number is on, each once: a call is tied to all of them, so that a call is kept
    // from agents with any of its cards that is (as their calls tool keeps it).
    let mut by_number: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for contact in loaded.contacts.iter().filter(|c| !c.uid.trim().is_empty()) {
        for phone in &contact.phones {
            let key = crate::phones::key(&phone.value, region);
            let cards = by_number.entry(key.clone()).or_default();
            let uri = links::contact_uri(contact.uid.trim());
            if !key.is_empty() && !cards.iter().any(|(u, _)| *u == uri) {
                cards.push((uri, contact.name.clone()));
            }
        }
    }
    let calls = crate::calls::objects(&root, &|_| false, now_ms)
        .into_iter()
        .map(|o| {
            let cards: &[(String, String)] = if o.hidden { &[] } else { by_number.get(&o.key).map_or(&[][..], Vec::as_slice) };
            CallSource {
                title: crate::calls::object_title(&tr, &o, cards.first().map(|(_, name)| name.as_str()), region, threshold),
                detail: if o.hidden { String::new() } else { crate::calls::shown_number(&o.key, region) },
                when: o.at.div_euclid(1000),
                mark: crate::callback::Mark { at: o.at, out: o.out },
                cards: cards.iter().map(|(uri, _)| uri.clone()).collect(),
                address: o.address,
            }
        })
        .collect();
    let zone = crate::zone::current();
    let tasks = loaded
        .tasks
        .iter()
        .filter(|t| t.uid.starts_with(crate::callback::UID_PREFIX))
        .filter_map(|t| {
            let text = crate::files::read_to_string(&t.key).ok()?;
            let kept = crate::callback::Kept::read(Path::new(&t.key), &text, &zone)?;
            Some(CallTask { uid: kept.uid, person: kept.person, calls: kept.calls, called: kept.closed_by })
        })
        .collect();
    (calls, tasks)
}

/// A part of what the index reads beyond `Loaded` (`Sources`), read alone
/// by the kept index (`kept`) when its files changed. Declared in the order
/// they are read: a part reads only parts before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SourcePart {
    /// The movements and the budgets (`movements::books`).
    Money,
    Papers,
    /// The persons, as the papers and the agendas say them (`Persons::as_read`).
    Persons,
    /// Whose agenda each event is in, who takes a child's event, the children's agendas.
    Agendas,
    /// The phones' calls of the month and the call-back tasks.
    Calls,
    Invoices,
    /// The clients and what their files tie them to (after the invoices).
    Clients,
    Bookmarks,
    Supplies,
    Letters,
    Contracts,
    /// The time noted (`timelog`).
    Sessions,
}

impl SourcePart {
    pub const ALL: [SourcePart; 12] = [
        SourcePart::Money,
        SourcePart::Papers,
        SourcePart::Persons,
        SourcePart::Agendas,
        SourcePart::Calls,
        SourcePart::Invoices,
        SourcePart::Clients,
        SourcePart::Bookmarks,
        SourcePart::Supplies,
        SourcePart::Letters,
        SourcePart::Contracts,
        SourcePart::Sessions,
    ];
}

impl Sources {
    /// Read as the configuration says: the notes folder's budget file, bank,
    /// contracts, letters, papers and money store; the persons; this device's
    /// invoices and time; the agendas and whose they are. Each part as
    /// `read_part` reads it, in `SourcePart::ALL`'s order.
    pub fn read(config: &Config, loaded: &Loaded) -> Sources {
        let mut sources = Sources::default();
        for part in SourcePart::ALL {
            sources.read_part(part, config, loaded);
        }
        sources
    }

    /// One part read again, the others as they are (those before it are read already).
    pub fn read_part(&mut self, part: SourcePart, config: &Config, loaded: &Loaded) {
        let root = config.places().map(|p| p.records);
        match part {
            SourcePart::Money => {
                let words = crate::words::Words::of(config);
                let today = crate::zone::now().date();
                // A budget file that does not read counts as none, as `Loaded::read` takes it.
                let books = root.as_deref().filter(|r| crate::budget::Ledger::load(r).is_ok()).map(|r| crate::movements::books(r, &words, today));
                self.movements = books.as_ref().map(|b| b.movements.clone()).unwrap_or_default();
                self.budgets = books.as_ref().map(|b| b.ledger.budgets.iter().map(|budget| (budget.id.clone(), budget.title.clone())).collect()).unwrap_or_default();
            }
            SourcePart::Papers => self.papers = root.as_deref().and_then(|r| crate::papers::Wallet::load(r).ok()).map(|w| w.papers).unwrap_or_default(),
            SourcePart::Persons => {
                let own = crate::persons::own_names(config, &Persons::load(&Persons::default_path()));
                self.persons = Persons::as_read(&Persons::default_path(), &config.agenda.calendars, &self.papers, &own);
            }
            SourcePart::Agendas => (self.agendas, self.taken, self.children) = agenda_ties(config, &loaded.events, &self.persons),
            SourcePart::Calls => (self.calls, self.call_tasks) = call_sources(config, loaded),
            SourcePart::Invoices => self.invoices = crate::invoice::all_in(&crate::invoice::folder()),
            SourcePart::Clients => self.clients = crate::clients::ties::for_tie_index(loaded, &self.invoices),
            // Bookmarks live in the sealed store: none while it is not open, or on a profile without one.
            SourcePart::Bookmarks => self.bookmarks = crate::bookmarks::opened().ok().and_then(|door| crate::bookmarks::list(door.as_ref()).ok()).map(|listed| listed.bookmarks).unwrap_or_default(),
            SourcePart::Supplies => self.supplies = config.records_root().and_then(|r| crate::supplies::List::load(&r).ok()).map(|list| list.supplies).unwrap_or_default(),
            SourcePart::Letters => self.letters = config.places().as_ref().and_then(|p| Letters::load_at(p).ok()),
            SourcePart::Contracts => self.contracts = root.as_deref().and_then(|r| crate::contracts::Contracts::load(r).ok()).map(|c| c.list).unwrap_or_default(),
            SourcePart::Sessions => self.sessions = crate::timelog::sessions(),
        }
    }
}

/// The events of each person's agenda, who takes each child's event, and
/// the children's agendas by place.
fn agenda_ties(config: &Config, events: &[EventRef], persons: &Persons) -> (Vec<(String, String)>, Vec<(String, String)>, BTreeSet<String>) {
    use crate::agendas::Whose;
    let collections = crate::vdir::collections(crate::vdir::Kind::Calendars);
    let zone = crate::zone::current();
    let (mut held, mut taken, mut children) = (Vec::new(), Vec::new(), BTreeSet::new());
    for agenda in crate::agendas::all(config).into_iter().map(|a| a.with_persons(persons)) {
        if !matches!(agenda.whose, Whose::Child | Whose::Partner | Whose::Parent | Whose::Someone) {
            continue;
        }
        if agenda.whose == Whose::Child {
            children.insert(agenda.id.clone());
        }
        let Some(dir) = collections.iter().find(|c| crate::agendas::place(c) == agenda.id).map(|c| c.dir.clone()) else { continue };
        for event in events.iter().filter(|e| Path::new(&e.key).parent() == Some(dir.as_path())) {
            if !agenda.person_id.is_empty() {
                held.push((event.uid.clone(), agenda.person_id.clone()));
            }
            // Who takes a child's event: its own lines, read for a child's events alone.
            if agenda.whose == Whose::Child
                && let Ok(text) = crate::files::read_to_string(&event.key)
            {
                let said = crate::holders::taken(&text, (event.start > 0).then_some(event.start), &zone);
                for holder in said.to.iter().chain(said.back.iter()) {
                    taken.push((event.uid.clone(), holder.address.clone()));
                }
            }
        }
    }
    (held, taken, children)
}

/// One tie, as two places in the table of addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Tie {
    from: u32,
    to: u32,
    how: How,
    need: Need,
}

/// One tie seen from one of its ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seen {
    /// The thing at the other end.
    pub other: u32,
    pub how: How,
    /// Seen from the tie's first end ("made from"), not its second ("made into").
    pub forward: bool,
    pub need: Need,
}

impl Seen {
    /// Its words' id, from the end it is seen from (`how-<id>`).
    pub fn words(&self) -> &'static str {
        if self.forward { self.how.forward() } else { self.how.back() }
    }
}

/// Every tie Sioul knows, from both ends.
#[derive(Debug, Default)]
pub struct TieIndex {
    /// Each thing's address, once.
    names: Vec<Arc<str>>,
    ids: HashMap<Arc<str>, u32>,
    ties: Vec<Tie>,
    /// The ties of thing `n` are `at[start[n]..start[n + 1]]`.
    start: Vec<u32>,
    at: Vec<u32>,
    /// Every other address a movement goes by, to its place.
    movements: HashMap<String, u32>,
    named: HashMap<u32, Named>,
    /// The time sessions noted on each task.
    sessions: HashMap<u32, u32>,
    /// How long the build took, for the `sioul-perf` line.
    pub built_in: std::time::Duration,
}

/// The index as it is filled.
#[derive(Default)]
struct Builder {
    index: TieIndex,
    seen: HashSet<(u32, u32, How)>,
}

impl Builder {
    fn node(&mut self, address: &str) -> u32 {
        if let Some(&id) = self.index.movements.get(address) {
            return id;
        }
        if let Some(&id) = self.index.ids.get(address) {
            return id;
        }
        let id = self.index.names.len() as u32;
        let name: Arc<str> = Arc::from(address);
        self.index.names.push(name.clone());
        self.index.ids.insert(name, id);
        id
    }

    fn tie(&mut self, from: &str, to: &str, how: How, need: Need) {
        if from.is_empty() || to.is_empty() {
            return;
        }
        let (from, to) = (self.node(from), self.node(to));
        if from != to && self.seen.insert((from, to, how)) {
            self.index.ties.push(Tie { from, to, how, need });
        }
    }

    fn name(&mut self, address: &str, named: Named) {
        let id = self.node(address);
        self.index.named.insert(id, named);
    }

    fn finish(mut self) -> TieIndex {
        let n = self.index.names.len();
        let mut count = vec![0u32; n + 1];
        for tie in &self.index.ties {
            count[tie.from as usize + 1] += 1;
            count[tie.to as usize + 1] += 1;
        }
        for i in 0..n {
            count[i + 1] += count[i];
        }
        let mut fill = count.clone();
        let mut at = vec![0u32; self.index.ties.len() * 2];
        for (i, tie) in self.index.ties.iter().enumerate() {
            for end in [tie.from, tie.to] {
                at[fill[end as usize] as usize] = i as u32;
                fill[end as usize] += 1;
            }
        }
        self.index.start = count;
        self.index.at = at;
        self.index.ids.shrink_to_fit();
        self.index.ties.shrink_to_fit();
        self.index
    }
}

/// A day as Unix seconds, at its start where you are.
fn day_seconds(day: jiff::civil::Date, zone: &jiff::tz::TimeZone) -> Option<i64> {
    day.to_zoned(zone.clone()).ok().map(|z| z.timestamp().as_second())
}

/// A name as compared: case and accents aside, spaces made one (`persons::key`).
fn name_key(name: &str) -> String {
    crate::persons::key(name)
}

/// One call of the build on the index, kept so that a part of the build is
/// played again without being made again (`Parts`). Played in their order,
/// the parts make the index `TieIndex::build` makes, by construction: the
/// build itself is the parts made, then played.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// A movement: its address made a thing, then every other address it
    /// goes by named it, unless a movement before it took that address.
    Movement { me: String, keys: Vec<String> },
    Tie { from: String, to: String, how: How, need: Need },
    Name { address: String, named: Named },
    /// A time session noted on a task.
    Session { task: String },
}

/// The calls of one part of the build, in order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ops(Vec<Op>);

impl Ops {
    fn tie(&mut self, from: &str, to: &str, how: How, need: Need) {
        if !from.is_empty() && !to.is_empty() {
            self.0.push(Op::Tie { from: from.to_string(), to: to.to_string(), how, need });
        }
    }

    fn name(&mut self, address: &str, named: Named) {
        self.0.push(Op::Name { address: address.to_string(), named });
    }

    /// How many calls.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Builder {
    /// The calls of a part made on the index, in order.
    fn play(&mut self, ops: &Ops) {
        for op in &ops.0 {
            match op {
                Op::Movement { me, keys } => {
                    let id = self.node(me);
                    for key in keys {
                        self.index.movements.entry(key.clone()).or_insert(id);
                    }
                }
                Op::Tie { from, to, how, need } => self.tie(from, to, *how, *need),
                Op::Name { address, named } => self.name(address, named.clone()),
                Op::Session { task } => {
                    let task = self.node(task);
                    *self.index.sessions.entry(task).or_default() += 1;
                }
            }
        }
    }
}

/// What the parts read across things, made once per build: the cards by
/// address and by name (a message's sender, a project's client), and the
/// events that stand for a child's (`holders`).
struct Lookups {
    by_address: HashMap<String, String>,
    by_name: HashMap<String, Vec<String>>,
    stand_ins: HashSet<(String, String)>,
}

impl Lookups {
    fn of(world: &World) -> Lookups {
        let mut by_address: HashMap<String, String> = HashMap::new();
        let mut by_name: HashMap<String, Vec<String>> = HashMap::new();
        for contact in world.contacts {
            for email in &contact.emails {
                by_address.entry(email.value.trim().to_ascii_lowercase()).or_insert_with(|| contact.uid.clone());
            }
            for name in [&contact.name, &contact.org].into_iter().filter(|n| !n.trim().is_empty()) {
                let cards = by_name.entry(name_key(name)).or_default();
                if !cards.contains(&contact.uid) {
                    cards.push(contact.uid.clone());
                }
            }
        }
        let stand_ins = stand_ins(world).into_iter().collect();
        Lookups { by_address, by_name, stand_ins }
    }

    /// The one card a name gives, when it gives one.
    fn one_named(&self, name: &str) -> Option<String> {
        self.by_name.get(&name_key(name)).filter(|cards| cards.len() == 1).map(|cards| links::contact_uri(&cards[0]))
    }
}

/// Each event that stands for a child's, and the child's event (`holders`):
/// its RELATED-TO PARENT, as `canonical` reads it.
fn stand_ins(world: &World) -> BTreeSet<(String, String)> {
    world.events.iter().flat_map(|e| e.related.iter().filter(|r| r.kind.eq_ignore_ascii_case("PARENT")).map(move |r| (links::event_uri(&e.uid), world.canonical(&format!("uid:{}", r.uid))))).collect()
}

/// What an item's ties read beyond the item itself and the cards: which
/// UID is a task's or an event's (`World::kind_of_uid`, how `uid:` reads),
/// the events standing for a child's, and whether each event's line naming
/// the task that prepares it ties them (`World::preparation_ties`, which
/// reads the task). While it stays, an item that did not change keeps its
/// part (`Parts::update`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Context {
    uids: Vec<(String, Kind)>,
    stand_ins: BTreeSet<(String, String)>,
    pairs: Vec<bool>,
}

impl Context {
    pub fn of(world: &World) -> Context {
        let mut kinds: HashMap<&str, Kind> = HashMap::with_capacity(world.tasks.len() + world.events.len());
        for event in world.events {
            kinds.insert(&event.uid, Kind::Event);
        }
        for task in world.tasks {
            kinds.insert(&task.uid, Kind::Task);
        }
        let mut uids: Vec<(String, Kind)> = kinds.into_iter().map(|(uid, kind)| (uid.to_string(), kind)).collect();
        uids.sort();
        let pairs = world.events.iter().flat_map(|e| e.links.iter().filter(|l| l.rel == crate::pairs::PREPARATION).map(move |l| world.preparation_ties(e, &l.uri))).collect();
        Context { uids, stand_ins: stand_ins(world), pairs }
    }
}

/// The ties of a list of edges (`World::edges`' words made `How` and `Need`).
fn edge_ops(edges: &[links::Edge], stand_ins: &HashSet<(String, String)>) -> Ops {
    let mut ops = Ops::default();
    for edge in edges {
        let mail_end = links::kind_of(&edge.from) == Kind::Mail || links::kind_of(&edge.to) == Kind::Mail;
        let (how, need) = match edge.how.as_str() {
            "note" => (How::Note, Need::Nothing),
            // What a budget line's links name (all "source" in `edges`): a project it is in, a card it
            // involves, else what tells of it.
            "source" => match links::kind_of(&edge.to) {
                Kind::Project => (How::Project, Need::Nothing),
                Kind::Contact => (How::Contact, Need::Nothing),
                _ => (How::Source, Need::Nothing),
            },
            // A task a project's route made of a message (`routetasks::MADE`): made from it, the
            // message weighed as the route's tie of it is.
            crate::routetasks::MADE => (How::Source, if mail_end { Need::NotSetAside } else { Need::Nothing }),
            "waits" => (How::Waits, Need::Nothing),
            "step" => (How::Step, Need::Nothing),
            "contact" => (How::Contact, Need::Nothing),
            // Sioul's own ties of a message to a project, made as it arrives, are weighed as its routes are.
            "project" | "case" => (How::Project, if mail_end { Need::NotSetAside } else { Need::Nothing }),
            "mention" => (How::Mention, Need::Nothing),
            "answers" => (How::Answers, Need::Nothing),
            "appointment" => (How::Appointment, Need::Nothing),
            crate::persons::HOLDER | crate::persons::ADDRESSED => (How::For, Need::Nothing),
            crate::persons::FOR => (How::SiteFor, Need::Nothing),
            _ if stand_ins.contains(&(edge.from.clone(), edge.to.clone())) => (How::StandIn, Need::Nothing),
            _ => (How::Link, Need::Nothing),
        };
        ops.tie(&edge.from, &edge.to, how, need);
    }
    ops
}

/// One item's ties as a part: the edges `edges` gives, made ties.
fn item_ops(edges: impl FnOnce(&mut Vec<links::Edge>), look: &Lookups) -> Ops {
    let mut out = Vec::new();
    edges(&mut out);
    edge_ops(&out, &look.stand_ins)
}

/// The movements: first every key each goes by (so that every key names
/// them from here on), then their names and ties; then the budgets' names.
fn movement_ops(world: &World, sources: &Sources, zone: &jiff::tz::TimeZone) -> Ops {
    let mut ops = Ops::default();
    for m in &sources.movements {
        let mut keys = Vec::new();
        for key in std::iter::once(&m.id).chain(m.sources.iter().filter(|s| s.kind != crate::movements::Kind::Contract).map(|s| &s.key)) {
            keys.push(links::movement_uri(key));
            // A key that is no address of its own (a line's, an occurrence's, a bank line's): the movement's.
            if !matches!(crate::movements::Kind::of_key(key), Some(crate::movements::Kind::Mail | crate::movements::Kind::Letter | crate::movements::Kind::Invoice | crate::movements::Kind::Contract)) {
                keys.push(key.clone());
            }
        }
        ops.0.push(Op::Movement { me: m.address(), keys });
    }
    for m in &sources.movements {
        let me = m.address();
        ops.name(&me, Named { title: m.label.clone(), detail: String::new(), when: day_seconds(m.day, zone), amount: Some(m.sum.amount()) });
        for source in &m.sources {
            use crate::movements::Kind as Source;
            let told = if source.probable { How::ToldProbably } else { How::Told };
            match source.kind {
                Source::Line if !source.address.is_empty() => ops.tie(&me, &source.address, told, Need::Nothing),
                // A message told of it: never through one the Porch set aside.
                Source::Mail => ops.tie(&me, &world.canonical(&source.key), told, Need::NotSetAside),
                Source::Letter | Source::Invoice => ops.tie(&me, &world.canonical(&source.key), told, Need::Nothing),
                Source::Contract => ops.tie(&me, &source.key, How::Contract, Need::Nothing),
                _ => {}
            }
        }
        for link in &m.links {
            let other = world.canonical(link);
            let how = match links::kind_of(&other) {
                Kind::Project => How::Project,
                Kind::Contact => How::Contact,
                Kind::Movement => How::Together,
                _ => How::Link,
            };
            ops.tie(&me, &other, how, Need::Nothing);
        }
        for other in &m.together {
            let other = if other.starts_with("sioul:movement/") { other.clone() } else { links::movement_uri(other) };
            ops.tie(&me, &other, How::Together, Need::Nothing);
        }
        for budget in m.place.budgets() {
            ops.tie(&me, &links::budget_whole_uri(budget), How::Budget, Need::Nothing);
        }
    }
    for (id, title) in &sources.budgets {
        ops.name(&links::budget_whole_uri(id), Named { title: title.clone(), ..Named::default() });
    }
    ops
}

/// Mail: its sender's card, the message it answers, the others of its
/// conversation, the projects whose routes take it.
fn mail_ops(world: &World, look: &Lookups) -> Ops {
    let mut ops = Ops::default();
    let messages = world.mail.iter().map(|(id, mail)| (links::mail_uri(id), mail)).chain(world.mail.without_id());
    for (me, mail) in messages {
        if let Some(card) = look.by_address.get(&mail.address.trim().to_ascii_lowercase()) {
            ops.tie(&me, &links::contact_uri(card), How::Sender, Need::Proven);
        }
        // In-Reply-To first (`MailRef::refs`): the message it answers, here or not; then
        // the others it cites, when they are here.
        for (i, cited) in mail.refs.iter().enumerate() {
            if i == 0 {
                ops.tie(&me, &links::mail_uri(cited), How::Answers, Need::NotSetAside);
            } else if world.mail.get(cited).is_some() {
                ops.tie(&me, &links::mail_uri(cited), How::Conversation, Need::NotSetAside);
            }
        }
        // A project's routes on the sender and the subject (`Route::takes_header`): on the
        // subject alone, any message the Porch does not set aside; on its sender, a proven one.
        for project in world.projects.iter().filter(|p| !p.routes.is_empty()) {
            let by_subject = project.routes.iter().any(|r| r.takes_header("", &mail.subject));
            let by_sender = by_subject || project.routes.iter().any(|r| r.takes_header(&mail.address, &mail.subject));
            if by_sender {
                ops.tie(&me, &links::project_uri(&project.id), How::Routes, if by_subject { Need::NotSetAside } else { Need::Proven });
            }
        }
    }
    ops
}

/// Everything else, small and read whole at each update: projects, persons,
/// clients, whose agenda, papers, letters, contracts, invoices, calls,
/// bookmarks, supplies, texts, and the time noted.
fn rest_ops(world: &World, sources: &Sources, look: &Lookups, zone: &jiff::tz::TimeZone) -> Ops {
    let mut b = Ops::default();
    // Projects: the notes their files name, their client, their budget.
    for project in world.projects {
        let me = links::project_uri(&project.id);
        let files: Vec<&str> = project.files.iter().map(|f| f.trim().trim_start_matches("./").trim_matches('/')).filter(|f| !f.is_empty()).collect();
        if !files.is_empty()
            && let Some(vault) = world.vault
        {
            for note in &vault.notes {
                let path = note.path.trim_start_matches('/');
                if files.iter().any(|f| path == *f || path.strip_prefix(f).is_some_and(|rest| rest.starts_with('/'))) {
                    b.tie(&note.uri(), &me, How::Project, Need::Nothing);
                }
            }
        }
        if let Some(client) = project.client.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
            let card = world.canonical(client);
            if links::kind_of(&card) == Kind::Contact {
                b.tie(&me, &card, How::Contact, Need::Nothing);
            } else {
                // By its name or organisation, every card so named (as agents' consent reads it).
                for uid in look.by_name.get(&name_key(client)).into_iter().flatten() {
                    b.tie(&me, &links::contact_uri(uid), How::Client, Need::Nothing);
                }
            }
        }
        if let Some(budget) = project.budget.as_deref().map(str::trim).filter(|b| !b.is_empty()) {
            b.tie(&me, &links::budget_whole_uri(budget), How::ProjectBudget, Need::Nothing);
        }
    }

    // Persons: their cards, a child's other parent.
    for person in &sources.persons.persons {
        let me = links::person_uri(&person.id);
        b.name(&me, Named { title: person.name.clone(), detail: person.relation.clone(), ..Named::default() });
        for card in &person.cards {
            b.tie(&me, &links::contact_uri(card), How::Card, Need::Nothing);
        }
        for child in &person.of {
            b.tie(&me, &links::person_uri(child), How::Parent, Need::Nothing);
        }
    }
    // Clients: named by their name alone, tied to their cards and to what their files tie them to.
    for client in &sources.clients {
        b.name(&client.uri, Named { title: client.name.clone(), ..Named::default() });
        for card in &client.cards {
            b.tie(&links::contact_uri(card), &client.uri, How::Client, Need::Nothing);
        }
        for other in &client.ties {
            b.tie(other, &client.uri, How::Client, Need::Nothing);
        }
    }
    // Who takes a child's event: a person by one of their cards' addresses, else a card.
    let person_by_address: HashMap<String, String> = sources
        .persons
        .persons
        .iter()
        .flat_map(|p| p.cards.iter().filter_map(|uid| world.contacts.iter().find(|c| c.uid == *uid)).flat_map(|c| c.emails.iter().map(|e| e.value.trim().to_ascii_lowercase())).map(move |a| (a, p.id.clone())))
        .collect();
    for (uid, address) in &sources.taken {
        let address = address.trim().to_ascii_lowercase();
        let who = person_by_address.get(&address).map(|id| links::person_uri(id)).or_else(|| look.by_address.get(&address).map(|uid| links::contact_uri(uid)));
        if let Some(who) = who {
            b.tie(&links::event_uri(uid), &who, How::TakenBy, Need::Nothing);
        }
    }
    for (uid, person) in &sources.agendas {
        b.tie(&links::event_uri(uid), &links::person_uri(person), How::Agenda, Need::Nothing);
    }

    // Papers: the task made to renew each.
    for paper in &sources.papers {
        let me = links::paper_uri(&paper.id);
        let when = paper.until.or(paper.issued).and_then(|d| day_seconds(d, zone));
        b.name(&me, Named { title: if paper.title.trim().is_empty() { paper.id.clone() } else { paper.title.clone() }, detail: paper.holder.clone(), when, amount: None });
        if !paper.renewal.trim().is_empty() {
            b.tie(&world.canonical(&format!("uid:{}", paper.renewal.trim())), &me, How::Source, Need::Nothing);
        }
    }

    // Letters: their project, the task made for their date, an event standing for one by its scan.
    if let Some(letters) = &sources.letters {
        for letter in &letters.list {
            let me = links::letter_uri(&letter.id);
            let sender = letter.reading.sender.trim();
            b.name(&me, Named { title: if sender.is_empty() { letter.id.clone() } else { sender.to_string() }, detail: String::new(), when: letter.received.and_then(|d| day_seconds(d, zone)), amount: None });
            if !letter.project.trim().is_empty() {
                b.tie(&me, &links::project_uri(letter.project.trim()), How::Project, Need::Nothing);
            }
            if !letter.task.trim().is_empty() {
                b.tie(&world.canonical(&format!("uid:{}", letter.task.trim())), &me, How::Source, Need::Nothing);
            }
            if !letter.file.is_empty() {
                for event in world.events {
                    if event.links.iter().any(|l| crate::dated::links_scan(l.uri.trim(), &letter.file, &letters.docs.base)) {
                        b.tie(&links::event_uri(&event.uid), &me, How::Link, Need::Nothing);
                    }
                }
            }
        }
    }

    // Contracts: the paper each is held in, whom it is with.
    for contract in &sources.contracts {
        let me = links::contract_uri(&contract.id);
        let title = if contract.title.trim().is_empty() { contract.party.clone() } else { contract.title.clone() };
        b.name(&me, Named { title, detail: contract.party.clone(), when: contract.started.and_then(|d| day_seconds(d, zone)), amount: None });
        if !contract.paper.trim().is_empty() {
            b.tie(&me, &links::paper_uri(contract.paper.trim()), How::ContractPaper, Need::Nothing);
        }
        if let Some(card) = look.one_named(&contract.party) {
            b.tie(&me, &card, How::Party, Need::Nothing);
        }
    }

    // Invoices: their project, their client.
    for invoice in sources.invoices.iter().filter(|i| !i.number.is_empty()) {
        let me = links::invoice_uri(&invoice.number);
        let when = invoice.date.trim().parse::<jiff::civil::Date>().ok().and_then(|d| day_seconds(d, zone));
        b.name(&me, Named { title: invoice.who(), detail: invoice.number.clone(), when, amount: Some(invoice.total()) });
        if !invoice.project.trim().is_empty() {
            b.tie(&me, &links::project_uri(invoice.project.trim()), How::Project, Need::Nothing);
        }
        // Its client's card by address, in either form (`contacts::card_address`), else by the name it bills.
        if let Some(card) = crate::contacts::card_address(world.contacts, &invoice.client_ref).or_else(|| look.one_named(&invoice.client.name)) {
            b.tie(&me, &card, How::Client, Need::Nothing);
        }
    }

    // Calls: whom each was with; the task the call-back rules made of it, and the call that closed it.
    for call in &sources.calls {
        b.name(&call.address, Named { title: call.title.clone(), detail: call.detail.clone(), when: Some(call.when), amount: None });
        for card in &call.cards {
            b.tie(&call.address, card, How::Contact, Need::Nothing);
        }
    }
    for task in &sources.call_tasks {
        let me = links::task_uri(&task.uid);
        // Whom it is for, read in either form (`contacts::same_card`): Sioul's own address, or a card's `urn:uuid:`.
        let theirs = |c: &CallSource| c.cards.iter().any(|card| *card == task.person || crate::contacts::same_card(card, &task.person));
        let of = |mark: &crate::callback::Mark| -> Vec<String> { sources.calls.iter().filter(|c| c.mark == *mark && theirs(c)).map(|c| c.address.clone()).collect() };
        for call in task.calls.iter().flat_map(of) {
            b.tie(&me, &call, How::Source, Need::Nothing);
        }
        for call in task.called.iter().flat_map(of) {
            b.tie(&me, &call, How::Link, Need::Nothing);
        }
    }

    // Bookmarks: named by their title, their host or file's name beside; tied to what their own
    // links name (a project, a card, a note), as "Link to…" on a bookmark's card wrote them.
    for mark in &sources.bookmarks {
        let me = mark.uri();
        b.name(&me, Named { title: mark.title.clone(), detail: mark.place(), ..Named::default() });
        for link in mark.links.iter().map(|l| l.trim()).filter(|l| !l.is_empty()) {
            let other = world.canonical(link);
            let how = match links::kind_of(&other) {
                Kind::Project => How::Project,
                Kind::Contact => How::Contact,
                _ => How::Link,
            };
            b.tie(&me, &other, how, Need::Nothing);
        }
    }
    // Supplies: named by their name, their category beside.
    for supply in &sources.supplies {
        b.name(&links::supply_uri(&supply.id), Named { title: supply.name_shown().to_string(), detail: supply.category.trim().to_string(), ..Named::default() });
    }
    // Texts of the phones: named by whom each is with, their first words beside; never tied here.
    for text in sources.texts.iter().filter(|t| !t.address.is_empty()) {
        b.name(&text.address, Named { title: text.title.clone(), detail: text.detail.clone(), when: Some(text.when), amount: None });
    }

    // Time noted: a count on its task, never a thing of its own.
    for session in sources.sessions.iter().filter(|s| !s.task.trim().is_empty()) {
        b.0.push(Op::Session { task: links::task_uri(session.task.trim()) });
    }
    b
}

/// What changed in a reading since the parts were made (`Parts::update`):
/// the items by their key (a task's or an event's file, a note's path, a
/// draft's id) whose value differs, came or went; and whether the cards,
/// the mail, the projects or the money changed. Whatever else the index
/// reads (the budget's lines, `links.toml`, the stores of `Sources`) is
/// made again at each update.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changed {
    pub tasks: BTreeSet<String>,
    pub events: BTreeSet<String>,
    pub notes: BTreeSet<String>,
    pub drafts: BTreeSet<String>,
    pub contacts: bool,
    pub mail: bool,
    pub projects: bool,
    /// The movements or the budgets (`SourcePart::Money`), or the day or the time zone they are dated in.
    pub money: bool,
}

impl Changed {
    /// What differs between two readings, item by item (`Loaded` before and after).
    pub fn between(before: &Loaded, after: &Loaded) -> Changed {
        fn keyed<'a, T: PartialEq>(before: impl Iterator<Item = (String, &'a T)>, after: impl Iterator<Item = (String, &'a T)>) -> BTreeSet<String>
        where
            T: 'a,
        {
            let before: HashMap<String, &T> = before.collect();
            let after: HashMap<String, &T> = after.collect();
            before.iter().filter(|(key, value)| after.get(*key) != Some(*value)).map(|(key, _)| key.clone()).chain(after.keys().filter(|key| !before.contains_key(*key)).cloned()).collect()
        }
        let notes = |l: &Loaded| l.vault.as_deref().map(|v| v.notes.clone()).unwrap_or_default();
        // The same notes shared by both readings (`kept`): none changed, none compared.
        let shared = matches!((&before.vault, &after.vault), (Some(a), Some(b)) if Arc::ptr_eq(a, b));
        let (notes_before, notes_after) = if shared { (Vec::new(), Vec::new()) } else { (notes(before), notes(after)) };
        Changed {
            tasks: keyed(before.tasks.iter().map(|t| (t.key.clone(), t)), after.tasks.iter().map(|t| (t.key.clone(), t))),
            events: keyed(before.events.iter().map(|e| (e.key.clone(), e)), after.events.iter().map(|e| (e.key.clone(), e))),
            notes: keyed(notes_before.iter().map(|n| (n.path.clone(), n)), notes_after.iter().map(|n| (n.path.clone(), n))),
            drafts: keyed(before.drafts.iter().map(|d| (d.id.clone(), d)), after.drafts.iter().map(|d| (d.id.clone(), d))),
            contacts: before.contacts != after.contacts,
            mail: false,
            projects: before.projects != after.projects,
            money: false,
        }
    }
}

/// The index's build in parts, each kept until what it reads changes: the
/// movements; each task's, event's, note's and draft's own ties, by its key;
/// the budget's lines and `links.toml`; the mail; the rest. Played in this
/// order they make the index (`assemble`), the same as `TieIndex::build`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Parts {
    context: Context,
    movements: Ops,
    tasks: Vec<(String, Ops)>,
    events: Vec<(String, Ops)>,
    notes: Vec<(String, Ops)>,
    drafts: Vec<(String, Ops)>,
    lines: Ops,
    mail: Ops,
    rest: Ops,
}

/// How much an update made again (`Parts::update`), for the `sioul-perf` line.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Remade {
    /// Items whose part was made again, of all.
    pub items: usize,
    pub of: usize,
    /// Every item made again: what they read across things changed (`Context`, the cards).
    pub all_items: bool,
    pub movements: bool,
    pub mail: bool,
}

/// An item's key, to find its part again: its file, its path, its id.
fn keys_unique<'a>(keys: impl Iterator<Item = &'a str>) -> bool {
    let mut seen = HashSet::new();
    keys.into_iter().all(|key| seen.insert(key))
}

impl Parts {
    /// Every part made from `world` and `sources`.
    pub fn of(world: &World, sources: &Sources) -> Parts {
        let zone = crate::zone::current();
        let look = Lookups::of(world);
        let cards = crate::contacts::ByUid::of(world.contacts);
        let no_notes: &[crate::notes::Note] = &[];
        let notes = world.vault.map_or(no_notes, |v| v.notes.as_slice());
        Parts {
            context: Context::of(world),
            movements: movement_ops(world, sources, &zone),
            tasks: world.tasks.iter().map(|t| (t.key.clone(), item_ops(|out| world.task_edges(t, &cards, out), &look))).collect(),
            events: world.events.iter().map(|e| (e.key.clone(), item_ops(|out| world.event_edges(e, &cards, out), &look))).collect(),
            notes: notes.iter().map(|n| (n.path.clone(), item_ops(|out| world.note_edges(n, out), &look))).collect(),
            drafts: world.drafts.iter().map(|d| (d.id.clone(), item_ops(|out| world.draft_edges(d, out), &look))).collect(),
            lines: item_ops(|out| world.line_edges(out), &look),
            mail: mail_ops(world, &look),
            rest: rest_ops(world, sources, &look, &zone),
        }
    }

    /// The parts made again from `world` and `sources` where `changed` says
    /// they may differ, the others kept: an item's part when the item
    /// changed, every item's when what they read across things did
    /// (`Context`, the cards) or two items share a key; the movements when
    /// the money did or `uid:` reads otherwise; the mail when the mail, the
    /// cards or the projects did; the budget's lines, `links.toml` and the
    /// rest always. Equal to `Parts::of` on the same world and sources: the
    /// rule the kept index is tested by (`kept::tests`).
    pub fn update(&mut self, world: &World, sources: &Sources, changed: &Changed) -> Remade {
        let zone = crate::zone::current();
        let look = Lookups::of(world);
        let cards = crate::contacts::ByUid::of(world.contacts);
        let context = Context::of(world);
        let no_notes: &[crate::notes::Note] = &[];
        let notes = world.vault.map_or(no_notes, |v| v.notes.as_slice());
        let unique = keys_unique(world.tasks.iter().map(|t| t.key.as_str()))
            && keys_unique(world.events.iter().map(|e| e.key.as_str()))
            && keys_unique(notes.iter().map(|n| n.path.as_str()))
            && keys_unique(world.drafts.iter().map(|d| d.id.as_str()))
            && keys_unique(self.tasks.iter().map(|(k, _)| k.as_str()))
            && keys_unique(self.events.iter().map(|(k, _)| k.as_str()))
            && keys_unique(self.notes.iter().map(|(k, _)| k.as_str()))
            && keys_unique(self.drafts.iter().map(|(k, _)| k.as_str()));
        let all_items = !unique || changed.contacts || context != self.context;
        let mut remade = Remade { all_items, of: world.tasks.len() + world.events.len() + notes.len() + world.drafts.len(), ..Remade::default() };
        // Each kind's parts in the world's order: kept by key unless changed, made otherwise.
        fn kept_or_made<T>(old: &mut Vec<(String, Ops)>, items: &[T], key: impl Fn(&T) -> &str, changed: &BTreeSet<String>, all: bool, made: &mut usize, make: impl Fn(&T) -> Ops) -> Vec<(String, Ops)> {
            let mut by_key: HashMap<String, Ops> = std::mem::take(old).into_iter().collect();
            items
                .iter()
                .map(|item| {
                    let k = key(item);
                    let ops = match by_key.remove(k) {
                        Some(ops) if !all && !changed.contains(k) => ops,
                        _ => {
                            *made += 1;
                            make(item)
                        }
                    };
                    (k.to_string(), ops)
                })
                .collect()
        }
        let mut made = 0;
        self.tasks = kept_or_made(&mut self.tasks, world.tasks, |t| t.key.as_str(), &changed.tasks, all_items, &mut made, |t| item_ops(|out| world.task_edges(t, &cards, out), &look));
        self.events = kept_or_made(&mut self.events, world.events, |e| e.key.as_str(), &changed.events, all_items, &mut made, |e| item_ops(|out| world.event_edges(e, &cards, out), &look));
        self.notes = kept_or_made(&mut self.notes, notes, |n| n.path.as_str(), &changed.notes, all_items, &mut made, |n| item_ops(|out| world.note_edges(n, out), &look));
        self.drafts = kept_or_made(&mut self.drafts, world.drafts, |d| d.id.as_str(), &changed.drafts, all_items, &mut made, |d| item_ops(|out| world.draft_edges(d, out), &look));
        remade.items = made;
        if changed.money || context.uids != self.context.uids {
            self.movements = movement_ops(world, sources, &zone);
            remade.movements = true;
        }
        if changed.mail || changed.contacts || changed.projects {
            self.mail = mail_ops(world, &look);
            remade.mail = true;
        }
        self.lines = item_ops(|out| world.line_edges(out), &look);
        self.rest = rest_ops(world, sources, &look, &zone);
        self.context = context;
        remade
    }

    /// The index the parts make, played in their order.
    pub fn assemble(&self) -> TieIndex {
        let mut b = Builder::default();
        b.play(&self.movements);
        for (_, ops) in self.tasks.iter().chain(&self.events).chain(&self.notes).chain(&self.drafts) {
            b.play(ops);
        }
        b.play(&self.lines);
        b.play(&self.mail);
        b.play(&self.rest);
        b.finish()
    }
}

impl TieIndex {
    /// The index of everything `world` and `sources` hold, built in one pass
    /// (linear in the number of ties, plus a project's routes for each
    /// message): its parts made (`Parts::of`), then played.
    pub fn build(world: &World, sources: &Sources) -> TieIndex {
        let began = std::time::Instant::now();
        let mut index = Parts::of(world, sources).assemble();
        index.built_in = began.elapsed();
        index
    }

    /// Where this index and `other` differ, as their addresses say it (none
    /// when they hold the same things, ties, names, movements' keys and
    /// sessions, in the same order): the kept index's rule (`kept`).
    pub fn differs(&self, other: &TieIndex) -> Option<String> {
        if self.names != other.names {
            let first = self.names.iter().zip(&other.names).position(|(a, b)| a != b).unwrap_or(self.names.len().min(other.names.len()));
            return Some(format!("things: {} against {}, first apart at {first}: {:?} against {:?}", self.names.len(), other.names.len(), self.names.get(first), other.names.get(first)));
        }
        if self.ties != other.ties {
            let first = self.ties.iter().zip(&other.ties).position(|(a, b)| a != b).unwrap_or(self.ties.len().min(other.ties.len()));
            let said = |index: &TieIndex, at: usize| index.ties.get(at).map(|t| format!("{} -> {} {:?} {:?}", index.address(t.from), index.address(t.to), t.how, t.need));
            return Some(format!("ties: {} against {}, first apart at {first}: {:?} against {:?}", self.ties.len(), other.ties.len(), said(self, first), said(other, first)));
        }
        if self.start != other.start || self.at != other.at {
            return Some("the ties' places by thing".into());
        }
        if self.movements != other.movements {
            return Some(format!("movements' keys: {} against {}", self.movements.len(), other.movements.len()));
        }
        if self.named != other.named {
            return Some(format!("names: {} against {}", self.named.len(), other.named.len()));
        }
        if self.sessions != other.sessions {
            return Some("sessions".into());
        }
        (self.ids != other.ids).then(|| "the addresses' table".into())
    }

    /// How many ties.
    pub fn len(&self) -> usize {
        self.ties.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ties.is_empty()
    }

    /// How many things it names.
    pub fn things(&self) -> usize {
        self.names.len()
    }

    /// What it holds in memory, about, in bytes: the `sioul-perf` line's measure.
    pub fn bytes(&self) -> usize {
        let names: usize = self.names.iter().map(|n| n.len() + 16 + 8).sum();
        let ids = self.ids.capacity() * (16 + 4 + 8);
        let named: usize = self.named.values().map(|n| n.title.len() + n.detail.len() + 96).sum();
        names + ids + self.ties.capacity() * std::mem::size_of::<Tie>() + (self.start.len() + self.at.len()) * 4 + self.movements.iter().map(|(k, _)| k.len() + 40).sum::<usize>() + named + self.sessions.len() * 16
    }

    /// The place of a thing, by its address as `World::canonical` writes it,
    /// or by any key a movement goes by.
    pub fn node(&self, address: &str) -> Option<u32> {
        self.movements.get(address).or_else(|| self.ids.get(address)).copied()
    }

    /// A thing's address.
    pub fn address(&self, node: u32) -> &str {
        &self.names[node as usize]
    }

    /// The one address of a movement named by any of its keys
    /// (`sioul:movement/<key>`, or the key itself); none for anything else.
    pub fn movement_address(&self, key: &str) -> Option<&str> {
        let key = key.trim();
        if !key.starts_with("sioul:movement/") && !matches!(crate::movements::Kind::of_key(key), Some(crate::movements::Kind::Line | crate::movements::Kind::Preset | crate::movements::Kind::Bank | crate::movements::Kind::Hold | crate::movements::Kind::SetAside)) {
            return None;
        }
        // Written another way than the index wrote it ("%2F" for "/", or not): the same key.
        let found = self.movements.get(key).or_else(|| key.strip_prefix("sioul:movement/").and_then(|rest| self.movements.get(&links::movement_uri(&crate::notes::decode(rest)))));
        found.map(|&n| self.address(n))
    }

    /// Every thing its stores name (`Named`), with its address.
    pub fn all_named(&self) -> impl Iterator<Item = (&str, &Named)> + '_ {
        self.named.iter().map(|(&node, named)| (self.address(node), named))
    }

    /// What its stores name a thing by (`Named`), by its address.
    pub fn named(&self, address: &str) -> Option<&Named> {
        self.node(address).and_then(|n| self.named.get(&n))
    }

    /// The time sessions noted on a task.
    pub fn sessions(&self, node: u32) -> u32 {
        self.sessions.get(&node).copied().unwrap_or(0)
    }

    /// Every tie of a thing, seen from it, in the order they were read.
    pub fn ties_of(&self, node: u32) -> impl Iterator<Item = Seen> + '_ {
        let n = node as usize;
        let range = self.start.get(n).zip(self.start.get(n + 1)).map_or(0..0, |(a, b)| *a as usize..*b as usize);
        self.at[range].iter().map(move |&i| {
            let tie = self.ties[i as usize];
            let forward = tie.from == node;
            Seen { other: if forward { tie.to } else { tie.from }, how: tie.how, forward, need: tie.need }
        })
    }

    /// Whether a tie may be followed under `rule`: what it needs of the
    /// Porch, at each end that is a message here (one not here passes, as an
    /// id cited but not kept still ties a conversation); and `rule.shows` of
    /// the thing at its other end.
    pub fn follows(&self, world: &World, rule: &dyn Rule, from: u32, seen: &Seen) -> bool {
        let other = self.address(seen.other);
        if !rule.follows_how(seen.how) || !rule.shows(other) {
            return false;
        }
        if seen.need == Need::Nothing {
            return true;
        }
        [self.address(from), other].into_iter().all(|end| admits(world, rule, end, seen.need))
    }

    /// What `World::related` gives with the index: what is tied to `uri`,
    /// both ways, each once, the closest tie saying how, as the rule lets it be followed.
    pub fn related(&self, world: &World, uri: &str, rule: &dyn Rule) -> Vec<Related> {
        let me = world.canonical(uri);
        let Some(node) = self.node(&me) else { return Vec::new() };
        let mut closest: Vec<(u32, How, &'static str)> = Vec::new();
        for seen in self.ties_of(node).filter(|s| self.follows(world, rule, node, s)) {
            match closest.iter_mut().find(|(other, ..)| *other == seen.other) {
                Some(row) if seen.how < row.1 => *row = (seen.other, seen.how, seen.words()),
                Some(_) => {}
                None => closest.push((seen.other, seen.how, seen.words())),
            }
        }
        let mut out: Vec<Related> = closest
            .into_iter()
            .map(|(other, _, words)| {
                let mut found = world.describe(self.address(other));
                found.how = words.to_string();
                found
            })
            .collect();
        out.sort_by(|a, b| (a.kind, a.when.map(|w| -w), a.title.to_lowercase()).cmp(&(b.kind, b.when.map(|w| -w), b.title.to_lowercase())));
        out
    }
}

/// Whether a message at `address` passes what a tie needs of the Porch;
/// anything not a message here passes.
pub fn admits(world: &World, rule: &dyn Rule, address: &str, need: Need) -> bool {
    if need == Need::Nothing || links::kind_of(address) != Kind::Mail {
        return true;
    }
    let Some(mail) = world.mail.get(address) else { return true };
    match rule.admission(address, &mail.path) {
        Some(Admission::Admitted) => true,
        Some(Admission::Unproven) => need == Need::NotSetAside,
        _ => false,
    }
}

/// What the Porch says of a message here: set aside (`Admission::Refused`), with its words' reason.
pub fn set_aside(world: &World, rule: &dyn Rule, address: &str) -> Option<crate::porch::Reason> {
    if links::kind_of(address) != Kind::Mail {
        return None;
    }
    let mail = world.mail.get(address)?;
    match rule.admission(address, &mail.path) {
        Some(Admission::Refused(_, reason)) => Some(reason),
        _ => None,
    }
}

#[cfg(test)]
#[path = "ties_tests.rs"]
pub(crate) mod tests;
