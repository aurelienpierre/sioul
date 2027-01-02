// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! One list over the three stores of invoices (docs/projects.md, "One
//! list"): Sioul's own (`record`, `lives`), a service's (`external`) and
//! those filed from a file (`filed`). Each keeps its record as it is; a line
//! (`Any`) is made from them each time it is asked for, and written nowhere.
//!
//! - **Cheap**: no original is opened nor hashed (`filed::list`).
//! - **Unknown stays unknown**: an amount nobody said is none, never 0.
//! - **What does not read is said** (`Every::unread`), never an empty list.
//! - **One invoice that came by several ways is one line**, its records the
//!   line's `carriers`. Certain joins by itself: the same file, or the same
//!   seller, number and year. Probable is asked (`Any::maybe`). The person's
//!   word goes over both (`say`), kept in the life files and read by every
//!   device; « not the same » wins over « the same ».
//! - **Never one**, whatever else agrees: a credit note and an invoice, two
//!   records of Sioul's own, two of one service, two sellers known to differ.

use super::external::{self, Record, ties::words};
use super::filed::{self, Filed, identities, identity};
use super::lives::{self, Lives, NotThis, Settled};
use super::record::{Invoice, Kind, Status};
use crate::config::InvoiceSettings;
use jiff::civil::Date;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The store a record is in, in the order that says which one leads a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    /// Made by Sioul, drafts among them.
    Own,
    /// Issued at a service an extension reads.
    External,
    /// Filed from a file.
    Filed,
}

impl Origin {
    pub fn id(self) -> &'static str {
        match self {
            Origin::Own => "own",
            Origin::External => "external",
            Origin::Filed => "filed",
        }
    }
}

/// Which way an invoice goes, seen by the person's business.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Direction {
    Issued,
    Received,
    #[default]
    Unsaid,
}

impl Direction {
    pub fn id(self) -> &'static str {
        match self {
            Direction::Issued => "issued",
            Direction::Received => "received",
            Direction::Unsaid => "unsaid",
        }
    }
}

/// Where an invoice stands, in the person's words (`invoice-standing-<id>`).
/// Apart from `record::Status`, whose ids agents and options know.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Standing {
    /// Nobody said: one issued elsewhere with nothing noted, or a service's word Sioul does not know.
    #[default]
    Unknown,
    Draft,
    NotSent,
    /// Sent, payment pending.
    Sent,
    PartlyPaid,
    Paid,
    /// Cancelled by a credit note.
    Credited,
    /// Cancelled at the service, which names no credit note.
    Cancelled,
    /// A credit note, with nothing to pay back.
    CreditNote,
    ToPayBack,
    /// Received: to pay.
    ToPay,
    Disputed,
}

impl Standing {
    const ALL: [Standing; 12] = [
        Standing::Unknown,
        Standing::Draft,
        Standing::NotSent,
        Standing::Sent,
        Standing::PartlyPaid,
        Standing::Paid,
        Standing::Credited,
        Standing::Cancelled,
        Standing::CreditNote,
        Standing::ToPayBack,
        Standing::ToPay,
        Standing::Disputed,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Standing::Unknown => "unknown",
            Standing::Draft => "draft",
            Standing::NotSent => "not-sent",
            Standing::Sent => "sent",
            Standing::PartlyPaid => "partly-paid",
            Standing::Paid => "paid",
            Standing::Credited => "credited",
            Standing::Cancelled => "cancelled",
            Standing::CreditNote => "credit-note",
            Standing::ToPayBack => "to-pay-back",
            Standing::ToPay => "to-pay",
            Standing::Disputed => "disputed",
        }
    }

    /// By its id; `issued` too, the id `record::Status` gives to one not sent.
    pub fn named(name: &str) -> Option<Standing> {
        let name = if name == "issued" { "not-sent" } else { name };
        Standing::ALL.into_iter().find(|s| s.id() == name)
    }

    /// An own invoice's status, in these words.
    pub fn of(status: Status) -> Standing {
        match status {
            Status::Draft => Standing::Draft,
            Status::Issued => Standing::NotSent,
            Status::Sent => Standing::Sent,
            Status::PartlyPaid => Standing::PartlyPaid,
            Status::Paid => Standing::Paid,
            Status::Credited => Standing::Credited,
            Status::CreditNote => Standing::CreditNote,
            Status::ToPayBack => Standing::ToPayBack,
        }
    }

    /// How much it says, when two records of one invoice not made here say
    /// different things: what is over wins over what waits.
    fn weight(self) -> u8 {
        match self {
            Standing::Unknown => 0,
            Standing::ToPay | Standing::NotSent => 1,
            Standing::Sent => 2,
            Standing::PartlyPaid => 3,
            Standing::Disputed => 4,
            Standing::Paid => 5,
            Standing::Draft | Standing::Credited | Standing::Cancelled | Standing::CreditNote | Standing::ToPayBack => 6,
        }
    }
}

/// What is said beside where it stands (`invoice-remark-<id>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remark {
    /// Paid, in whole or in part, and no sending noted.
    NeverSent,
    /// The service was told it is paid; no payment went through it.
    MarkedPaid,
    /// The service no longer expects its payment.
    GivenUp,
    /// No longer at the service.
    Gone,
}

impl Remark {
    pub fn id(self) -> &'static str {
        match self {
            Remark::NeverSent => "never-sent",
            Remark::MarkedPaid => "marked-paid",
            Remark::GivenUp => "given-up",
            Remark::Gone => "gone",
        }
    }
}

/// One record of an invoice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carrier {
    pub address: String,
    pub origin: Origin,
    /// The service's name, or where its file came from; "" for Sioul's own, or unsaid.
    pub source: String,
    pub standing: Standing,
    pub total: Option<i64>,
    /// "" unsaid.
    pub currency: String,
    /// Whether it names a file, and whether that file is an electronic invoice's.
    pub file: bool,
    pub data: bool,
    /// Where a filed one's original is, its bytes not checked; none for the others.
    pub state: Option<filed::State>,
}

/// A record whose total is not the line's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Differs {
    pub address: String,
    pub source: String,
    pub total: i64,
    pub currency: String,
}

/// One invoice, whatever store it is in. What its first record does not say
/// is taken from the next ones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Any {
    /// Its first record's address, which names the line.
    pub address: String,
    pub origin: Origin,
    pub direction: Direction,
    /// `invoice`, `credit-note`, `deposit`, `corrected`; "" unsaid.
    pub kind: String,
    /// "" for a draft, or unsaid.
    pub number: String,
    /// Who it is with: the client, or the seller of one received; the seller while the direction is not said.
    pub who: String,
    /// Every name it can be looked for by, each party's whole.
    pub names: Vec<String>,
    /// The client's address (`sioul:client/<id>`) it bills or is tied to, never one offered; "" none.
    pub client: String,
    pub day: Option<Date>,
    pub due: Option<Date>,
    /// "" unsaid.
    pub currency: String,
    /// In cents; none when nobody said it, or it does not read. A draft asks
    /// nothing yet: neither paid nor left. On a credit note, paid back and to pay back.
    pub total: Option<i64>,
    pub paid: Option<i64>,
    pub left: Option<i64>,
    pub standing: Standing,
    pub remarks: Vec<Remark>,
    /// The service's own word for where it stands; "" none.
    pub state: String,
    /// The number of the invoice a credit note credits; "" unsaid.
    pub credits: String,
    /// The draft this one is a sync's copy of; "" none.
    pub copy_of: String,
    /// A filed one's file name; "" none.
    pub file_name: String,
    /// What one that was filed still lacks (`filed::Filed::missing`).
    pub missing: Vec<&'static str>,
    /// Its records, the first one leading.
    pub carriers: Vec<Carrier>,
    /// The address of the record whose file is its original; "" when none names a file.
    pub original: String,
    pub differs: Vec<Differs>,
    /// The lines that are probably this one: to ask.
    pub maybe: Vec<String>,
    /// The lines that would be joined or asked about, but for the person's « not the same ».
    pub parted: Vec<String>,
}

impl Any {
    /// Its records but the first: « also from … ».
    pub fn also(&self) -> &[Carrier] {
        self.carriers.get(1..).unwrap_or(&[])
    }

    /// Every address it has.
    pub fn addresses(&self) -> Vec<String> {
        self.carriers.iter().map(|c| c.address.clone()).collect()
    }

    fn filed(&self) -> impl Iterator<Item = &str> {
        self.carriers.iter().filter(|c| c.origin == Origin::Filed).map(|c| c.address.as_str())
    }
}

/// What does not read here, so that the list may lack invoices or what is known of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    /// `own`, `external`, `filed`, or `lives`: what was said of them, payments among it.
    pub store: &'static str,
    /// An own record's number, a file in the invoices' folder, or why.
    pub what: String,
}

/// Every invoice, and what does not read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Every {
    /// Drafts first, then those without a day, then the newest first.
    pub lines: Vec<Any>,
    pub unread: Vec<Unread>,
}

/// The three stores as read, and what joins them.
#[derive(Debug, Clone, Default)]
pub struct Sources {
    /// Issued records with their life, and drafts.
    pub own: Vec<Invoice>,
    pub external: Vec<Record>,
    pub filed: Vec<Filed>,
    pub lives: Lives,
    /// The life files cannot be opened now: what was paid or sent is not known.
    pub blind: bool,
    /// The client each external or filed one is tied to, by its address: a client's address.
    pub clients: BTreeMap<String, String>,
    /// The identifiers of the person's business.
    pub mine: BTreeSet<(String, String)>,
    pub unread: Vec<Unread>,
}

impl Sources {
    /// The stores of `dir` as they are here. The clients they are tied to
    /// are read when `loaded` is given; an own invoice's is in its record.
    pub fn read(dir: &Path, settings: &InvoiceSettings, loaded: Option<&crate::links::Loaded>) -> Sources {
        let mut unread = Vec::new();
        let (lives, blind) = match Lives::load_whole(dir) {
            Ok(lives) => (lives, false),
            Err(why) => {
                unread.push(Unread { store: "lives", what: why });
                (Lives::default(), true)
            }
        };
        unread.extend(lives.unread.iter().map(|p| Unread { store: "lives", what: p.strip_prefix(dir).unwrap_or(p).display().to_string() }));
        let mut own = super::records_in(dir);
        lives.apply(&mut own);
        own.extend(super::drafts_in(dir));
        unread.extend(super::unread_in(dir).into_iter().map(|what| Unread { store: "own", what }));
        let external = external::all_in(dir);
        unread.extend(external::unread_in(dir).into_iter().map(|what| Unread { store: "external", what }));
        // Without the life files, a filed one removed would come back, and none says anything.
        let filed = if blind { Err(filed::FOLDER.to_string()) } else { filed::list(dir, &lives) };
        let filed = filed.unwrap_or_else(|why| {
            unread.push(Unread { store: "filed", what: why });
            Vec::new()
        });
        let mut clients = BTreeMap::new();
        if let Some(loaded) = loaded {
            if !external.is_empty() {
                let world = external::ties::world(loaded, dir, &external, None);
                clients.extend(external.iter().filter_map(|r| Some((r.address(), external::ties::client_address(external::ties::ties(r, &world, &[], None).client.one()?)))));
            }
            let world = filed::ties::world(loaded, &filed);
            clients.extend(filed.iter().filter_map(|f| Some((f.address(), external::ties::client_address(filed::ties::ties(f, &world).client.one()?)))));
        }
        let mine = settings.ids.iter().map(|i| (&i.kind, &i.value)).chain(own.iter().flat_map(|i| &i.issuer.ids).map(|i| (&i.kind, &i.value))).filter_map(|(kind, value)| identity(kind, value)).collect();
        Sources { own, external, filed, lives, blind, clients, mine, unread }
    }
}

/// Every invoice of `dir`, one line each: `Sources::read`, then `lines`.
pub fn every(dir: &Path, settings: &InvoiceSettings, loaded: Option<&crate::links::Loaded>) -> Every {
    let mut sources = Sources::read(dir, settings, loaded);
    let unread = std::mem::take(&mut sources.unread);
    Every { lines: lines(&sources), unread }
}

// One record as a line of its own, and what tells whether two are one.

struct Item {
    any: Any,
    /// Every amount its total may be written as elsewhere: with what deposits paid, and without.
    totals: Vec<i64>,
    /// A credit note or not; none when nobody said what it is.
    credit: Option<bool>,
    /// The person's business is its seller.
    me: bool,
    seller: BTreeSet<(String, String)>,
    /// The seller's name, as words.
    name: Vec<String>,
    /// Its number, without spaces nor case.
    number: String,
    /// The first 32 digits of its file's SHA-256.
    file: String,
    /// The service, of an external one.
    service: String,
    /// The day a filed one was filed.
    filed_on: Option<Date>,
}

fn file_key(sha: &str) -> String {
    sha.trim().to_lowercase().get(..32).unwrap_or("").to_string()
}

fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or("").trim().to_string()
}

fn day_of(text: &str) -> Option<Date> {
    text.trim().get(..10)?.parse().ok()
}

/// An issued invoice, or a draft; `all`, the issued ones.
fn of_own(i: &Invoice, all: &[Invoice], sources: &Sources) -> Item {
    let status = i.status(all);
    let draft = i.is_draft();
    let known = !draft && !sources.blind;
    let standing = if known || matches!(status, Status::Draft | Status::Credited | Status::CreditNote) { Standing::of(status) } else { Standing::Unknown };
    let credit = i.kind == Kind::CreditNote;
    let address = if draft { crate::links::draft_uri(&i.draft) } else { crate::links::invoice_uri(&i.number) };
    // Before format 2, no sending was ever noted.
    let never_sent = matches!(status, Status::Paid | Status::PartlyPaid) && i.sent.is_empty() && i.older.is_none();
    let seller: BTreeSet<_> = i.issuer.ids.iter().filter_map(|x| identity(&x.kind, &x.value)).collect();
    let carrier = Carrier { address: address.clone(), origin: Origin::Own, source: String::new(), standing, total: Some(i.totals.due), currency: i.currency.clone(), file: !i.file.is_empty(), data: !i.file.is_empty(), state: None };
    Item {
        any: Any {
            address,
            origin: Origin::Own,
            direction: Direction::Issued,
            kind: i.kind.id().to_string(),
            number: i.number.clone(),
            who: first_line(&i.who()),
            names: vec![i.client.name.clone()],
            client: if i.client_ref.starts_with(crate::clients::for_invoices::PREFIX) { i.client_ref.clone() } else { String::new() },
            day: day_of(&i.date),
            due: i.due_day(),
            currency: i.currency.clone(),
            total: Some(i.totals.due),
            paid: known.then(|| i.paid()),
            left: known.then(|| i.left(all)),
            standing,
            remarks: if never_sent { vec![Remark::NeverSent] } else { Vec::new() },
            state: String::new(),
            credits: i.corrects.as_ref().map(|c| c.number.clone()).unwrap_or_default(),
            copy_of: i.copy_of.clone(),
            file_name: String::new(),
            missing: Vec::new(),
            carriers: vec![carrier],
            original: String::new(),
            differs: Vec::new(),
            maybe: Vec::new(),
            parted: Vec::new(),
        },
        totals: vec![i.totals.due, i.totals.with_tax],
        credit: Some(credit),
        me: true,
        seller: if seller.is_empty() { sources.mine.clone() } else { seller },
        name: Vec::new(),
        number: compact(&i.number),
        file: file_key(&i.file_sha256),
        service: String::new(),
        filed_on: None,
    }
}

/// A service's word for where an invoice stands, in the person's, and what
/// is said beside. Services write their words in either case.
fn service_standing(r: &Record) -> (Standing, Option<Remark>) {
    if r.draft {
        return (Standing::Draft, None);
    }
    if r.credit_note() {
        return (Standing::CreditNote, None);
    }
    match r.state.trim().to_lowercase().as_str() {
        "paid" => (Standing::Paid, None),
        "marked_as_paid" => (Standing::Paid, Some(Remark::MarkedPaid)),
        "partially_paid" | "partly_paid" | "partly-paid" => (Standing::PartlyPaid, None),
        "cancelled" | "canceled" | "void" | "voided" => (Standing::Cancelled, None),
        _ if r.paid => (Standing::Paid, None),
        "uncollectible" => (Standing::Sent, Some(Remark::GivenUp)),
        "" | "upcoming" | "late" | "unpaid" | "open" | "sent" => (Standing::Sent, None),
        _ => (Standing::Unknown, None),
    }
}

fn of_external(r: &Record, sources: &Sources) -> Item {
    let (standing, remark) = service_standing(r);
    let (address, total) = (r.address(), r.total_cents());
    let said = external::cents(&r.left);
    let left = match standing {
        Standing::Paid | Standing::Cancelled => Some(0),
        Standing::Draft | Standing::CreditNote => None,
        _ => said,
    };
    let paid = match standing {
        Standing::Paid => total,
        Standing::Sent | Standing::PartlyPaid | Standing::Unknown => total.zip(said).map(|(total, left)| total - left),
        _ => None,
    };
    let source = crate::extensions::category(&r.extension);
    let file = !r.file_sha256.is_empty();
    let credits = if r.credits.is_empty() { String::new() } else { sources.external.iter().find(|o| o.extension == r.extension && o.key == r.credits).map(|o| o.number.clone()).unwrap_or_default() };
    Item {
        any: Any {
            address: address.clone(),
            origin: Origin::External,
            direction: Direction::Issued,
            kind: r.kind.clone(),
            number: r.number.clone(),
            who: first_line(&r.customer_name),
            names: vec![r.customer_name.clone()],
            client: sources.clients.get(&address).cloned().unwrap_or_default(),
            day: r.day(),
            due: day_of(&r.due),
            currency: r.currency.trim().to_uppercase(),
            total,
            paid,
            left,
            standing,
            remarks: remark.into_iter().chain(r.gone.then_some(Remark::Gone)).collect(),
            state: r.state.clone(),
            credits,
            copy_of: String::new(),
            file_name: String::new(),
            missing: Vec::new(),
            carriers: vec![Carrier { address, origin: Origin::External, source, standing, total, currency: r.currency.trim().to_uppercase(), file, data: file && r.factur_x, state: None }],
            original: String::new(),
            differs: Vec::new(),
            maybe: Vec::new(),
            parted: Vec::new(),
        },
        totals: total.into_iter().collect(),
        credit: Some(r.credit_note()),
        me: true,
        seller: sources.mine.clone(),
        name: Vec::new(),
        number: compact(&r.number),
        file: file_key(&r.file_sha256),
        service: r.extension.clone(),
        filed_on: None,
    }
}

fn of_filed(f: &Filed, sources: &Sources) -> Item {
    let (address, total) = (f.address(), f.total_cents());
    let seller = identities(f.get("seller_ids"));
    let direction = match f.get("direction") {
        "issued" => Direction::Issued,
        "received" => Direction::Received,
        _ => Direction::Unsaid,
    };
    let me = direction == Direction::Issued || (direction == Direction::Unsaid && !seller.is_disjoint(&sources.mine));
    // An amount below zero with no kind said is a credit note's.
    let credit = match f.get("kind") {
        "" => total.filter(|t| *t < 0).map(|_| true),
        kind => Some(kind == "credit-note"),
    };
    // What was noted of it here, read as an own invoice's life is.
    let mut life = [Invoice { number: address.clone(), ..Invoice::default() }];
    life[0].totals.due = total.unwrap_or(0);
    sources.lives.apply(&mut life);
    let (noted, settled) = (life[0].paid(), sources.lives.settled.contains_key(&address));
    let waits = match (direction, life[0].sent.is_empty()) {
        (Direction::Received, _) => Standing::ToPay,
        (Direction::Issued, false) => Standing::Sent,
        _ => Standing::Unknown,
    };
    let standing = if credit == Some(true) {
        Standing::CreditNote
    } else if settled || total.is_some_and(|t| noted >= t && (noted > 0 || direction == Direction::Received)) {
        Standing::Paid
    } else if f.disputed() {
        Standing::Disputed
    } else if noted > 0 {
        Standing::PartlyPaid
    } else {
        waits
    };
    let (paid, left) = match standing {
        Standing::CreditNote | Standing::Unknown => (None, None),
        Standing::Paid => (total, Some(0)),
        _ => (Some(noted), total.map(|t| t - noted)),
    };
    let party = [f.other_party(), f.get("seller")].into_iter().map(first_line).find(|w| !w.is_empty()).unwrap_or_default();
    let names = match direction {
        Direction::Issued => vec![f.get("buyer")],
        Direction::Received => vec![f.get("seller")],
        Direction::Unsaid => vec![f.get("seller"), f.get("buyer")],
    };
    let currency = f.get("currency").to_string();
    Item {
        any: Any {
            address: address.clone(),
            origin: Origin::Filed,
            direction,
            kind: f.get("kind").to_string(),
            number: f.get("number").to_string(),
            who: party,
            names: names.into_iter().filter(|n| !n.is_empty()).map(str::to_string).collect(),
            client: sources.clients.get(&address).cloned().unwrap_or_default(),
            day: f.day(),
            due: day_of(f.get("due")),
            currency: currency.clone(),
            total,
            paid,
            left,
            standing,
            remarks: Vec::new(),
            state: String::new(),
            credits: String::new(),
            copy_of: String::new(),
            file_name: f.file_name().to_string(),
            missing: f.missing(),
            carriers: vec![Carrier { address, origin: Origin::Filed, source: f.source().to_string(), standing, total, currency, file: true, data: f.carries_data(), state: Some(f.state) }],
            original: String::new(),
            differs: Vec::new(),
            maybe: Vec::new(),
            parted: Vec::new(),
        },
        totals: total.into_iter().collect(),
        credit,
        me,
        seller: if seller.is_empty() && me { sources.mine.clone() } else { seller },
        name: words(f.get("seller").lines().next().unwrap_or("")),
        number: compact(f.get("number")),
        file: f.key.clone(),
        service: String::new(),
        filed_on: f.filed_on(),
    }
}

/// A number as two records compare it: no space, no case.
fn compact(number: &str) -> String {
    number.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_uppercase).collect()
}

/// Whether a number holds its year: four digits that begin a run of them
/// (`F-2026-042`, `20261228-1`). A counter that happens to hold them does not.
fn holds_year(number: &str, day: Date) -> bool {
    let year = format!("{:04}", day.year());
    number.match_indices(&year).any(|(at, _)| !number[..at].ends_with(|c: char| c.is_ascii_digit()))
}

/// Whether two sellers are one; none when nothing tells.
fn same_seller(a: &Item, b: &Item) -> Option<bool> {
    if !a.seller.is_disjoint(&b.seller) {
        return Some(true);
    }
    // VAT numbers of two countries may be one seller's.
    let clash = |x: &(String, String), y: &(String, String)| x.0 == y.0 && (x.0 != "vat" || x.1.get(..2) == y.1.get(..2));
    if a.seller.iter().any(|x| b.seller.iter().any(|y| clash(x, y))) {
        return Some(false);
    }
    let received = |i: &Item| i.any.direction == Direction::Received;
    match (a.me, b.me) {
        (true, true) => Some(true),
        (true, false) if received(b) => Some(false),
        (false, true) if received(a) => Some(false),
        _ => None,
    }
}

/// What two records are to each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Link {
    /// One invoice: the same file, the person's word, or the same seller, number and year.
    File,
    Said,
    Key,
    /// Probably one: asked.
    Maybe,
    None,
    /// Never one, nor through a third.
    Apart,
}

fn link(a: &Item, b: &Item, said: bool) -> Link {
    let one_store = a.any.origin == b.any.origin && a.any.origin != Origin::Filed && a.service == b.service;
    if one_store || a.credit.zip(b.credit).is_some_and(|(a, b)| a != b) {
        return Link::Apart;
    }
    if !a.file.is_empty() && a.file == b.file {
        return Link::File;
    }
    let seller = same_seller(a, b);
    if seller == Some(false) {
        return Link::Apart;
    }
    if said {
        return Link::Said;
    }
    if a.number.is_empty() || a.number != b.number {
        return Link::None;
    }
    let days = a.any.day.zip(b.any.day);
    let one_day = days.map(|(a, b)| a == b);
    let one_total = same_total(a, b);
    // The year tells two invoices apart only when the number does not hold it.
    let year = match (a.any.day, b.any.day) {
        (Some(day), other) | (other, Some(day)) if holds_year(&a.number, day) || other.is_some_and(|d| holds_year(&a.number, d)) => Some(true),
        _ => days.map(|(a, b)| a.year() == b.year()),
    };
    match (seller, year) {
        (Some(true), Some(false)) => Link::Apart,
        // A credit note may hold the number of an invoice of another series: one whose kind is not said is asked about.
        (Some(true), Some(true)) if a.credit != b.credit && (a.credit == Some(true) || b.credit == Some(true)) => Link::Maybe,
        // Another day and another amount: two invoices given one number, as likely as one.
        (Some(true), Some(true)) if one_day == Some(false) && one_total == Some(false) => Link::Maybe,
        (Some(true), Some(true)) => Link::Key,
        (Some(true), None) => Link::Maybe,
        _ if one_total == Some(true) && (one_day == Some(true) || (!a.name.is_empty() && a.name == b.name)) => Link::Maybe,
        _ => Link::None,
    }
}

/// Whether two totals agree, a credit note's whatever its sign; none when one is not known.
fn same_total(a: &Item, b: &Item) -> Option<bool> {
    if a.totals.is_empty() || b.totals.is_empty() {
        return None;
    }
    let money = a.any.currency.is_empty() || b.any.currency.is_empty() || a.any.currency.eq_ignore_ascii_case(&b.any.currency);
    let credit = a.credit == Some(true) || b.credit == Some(true);
    Some(money && a.totals.iter().any(|x| b.totals.iter().any(|y| x == y || (credit && x.abs() == y.abs()))))
}

/// The lines of the three stores, one invoice each, in the order of `Every::lines`.
pub fn lines(sources: &Sources) -> Vec<Any> {
    let issued: Vec<Invoice> = sources.own.iter().filter(|i| !i.is_draft()).cloned().collect();
    let mut items: Vec<Item> = sources.own.iter().filter(|i| !i.unreadable).map(|i| of_own(i, &issued, sources)).collect();
    items.extend(sources.external.iter().map(|r| of_external(r, sources)));
    items.extend(sources.filed.iter().map(|f| of_filed(f, sources)));
    // The first record of a line is the first here, on every device.
    items.sort_by(|a, b| a.any.origin.cmp(&b.any.origin).then_with(|| b.filed_on.is_some().cmp(&a.filed_on.is_some())).then_with(|| a.filed_on.cmp(&b.filed_on)).then_with(|| a.any.address.cmp(&b.any.address)));
    let at: BTreeMap<&str, usize> = items.iter().enumerate().map(|(n, i)| (i.any.address.as_str(), n)).collect();
    let pairs_of = |mark: &str| -> BTreeSet<(usize, usize)> {
        let ends = sources.lives.refused.iter().filter_map(|(one, other)| Some((*at.get(one.strip_prefix(mark)?)?, *at.get(other.as_str())?)));
        ends.map(|(a, b)| (a.min(b), a.max(b))).collect()
    };
    let (parted, same) = (pairs_of(NOT_THE_SAME), pairs_of(THE_SAME));
    // Only those that share a number or a file, or that the person named together, are compared.
    let mut alike: BTreeMap<(bool, &str), Vec<usize>> = BTreeMap::new();
    for (n, item) in items.iter().enumerate() {
        for key in [(false, item.number.as_str()), (true, item.file.as_str())].into_iter().filter(|(_, k)| !k.is_empty()) {
            alike.entry(key).or_default().push(n);
        }
    }
    let mut pairs: BTreeSet<(usize, usize)> = same.clone();
    for group in alike.values() {
        pairs.extend(group.iter().enumerate().flat_map(|(n, a)| group[n + 1..].iter().map(|b| (*a, *b))));
    }
    let linked = |a: usize, b: usize| link(&items[a], &items[b], same.contains(&(a.min(b), a.max(b))));
    let apart = |a: usize, b: usize| parted.contains(&(a.min(b), a.max(b))) || linked(a, b) == Link::Apart;
    // Sioul's own records take theirs first, then the surest ties.
    let mut sure: Vec<(bool, Link, usize, usize)> = pairs.iter().map(|(a, b)| (items[*a].any.origin != Origin::Own, linked(*a, *b), *a, *b)).filter(|(_, link, ..)| *link <= Link::Key).collect();
    sure.sort();
    let mut group_of: Vec<usize> = (0..items.len()).collect();
    let mut groups: Vec<Vec<usize>> = (0..items.len()).map(|n| vec![n]).collect();
    for (_, _, a, b) in sure {
        let (one, other) = (group_of[a].min(group_of[b]), group_of[a].max(group_of[b]));
        if one == other || groups[one].iter().any(|x| groups[other].iter().any(|y| apart(*x, *y))) {
            continue;
        }
        let moved = std::mem::take(&mut groups[other]);
        moved.iter().for_each(|n| group_of[*n] = one);
        groups[one].extend(moved);
        groups[one].sort_unstable();
    }
    let (mut maybe, mut refused) = (BTreeSet::new(), BTreeSet::new());
    for (a, b) in &pairs {
        let (one, other) = (group_of[*a], group_of[*b]);
        if one == other || linked(*a, *b) > Link::Maybe {
            continue;
        }
        if parted.contains(&(*a, *b)) {
            refused.extend([(one, other), (other, one)]);
        } else if linked(*a, *b) == Link::Maybe && !groups[one].iter().any(|x| groups[other].iter().any(|y| apart(*x, *y))) {
            maybe.extend([(one, other), (other, one)]);
        }
    }
    let named = |pairs: &BTreeSet<(usize, usize)>, group: usize| pairs.iter().filter(|(one, _)| *one == group).map(|(_, other)| items[groups[*other][0]].any.address.clone()).collect::<Vec<_>>();
    let mut out: Vec<Any> = groups.iter().enumerate().filter(|(_, group)| !group.is_empty()).map(|(n, group)| Any { maybe: named(&maybe, n), parted: named(&refused, n), ..joined(&items, group) }).collect();
    out.sort_by(|a, b| {
        let draft = |x: &Any| x.standing == Standing::Draft;
        draft(b).cmp(&draft(a)).then_with(|| a.day.is_some().cmp(&b.day.is_some())).then_with(|| b.day.cmp(&a.day)).then_with(|| super::natural(&b.number, &a.number)).then_with(|| b.address.cmp(&a.address))
    });
    out
}

/// One line of the records `group`, in their order.
fn joined(items: &[Item], group: &[usize]) -> Any {
    let of: Vec<&Item> = group.iter().map(|n| &items[*n]).collect();
    let mut line = of[0].any.clone();
    fn said<'a>(of: &[&'a Item], get: impl Fn(&'a Any) -> &'a str) -> String {
        of.iter().map(|i| get(&i.any)).find(|t| !t.trim().is_empty()).unwrap_or("").to_string()
    }
    line.kind = said(&of, |a| &a.kind);
    line.number = said(&of, |a| &a.number);
    line.who = said(&of, |a| &a.who);
    line.client = said(&of, |a| &a.client);
    line.currency = said(&of, |a| &a.currency);
    line.state = said(&of, |a| &a.state);
    line.credits = said(&of, |a| &a.credits);
    line.file_name = said(&of, |a| &a.file_name);
    line.names = of.iter().flat_map(|i| i.any.names.iter().cloned()).collect();
    line.direction = of.iter().map(|i| i.any.direction).find(|d| *d != Direction::Unsaid).unwrap_or_default();
    line.day = of.iter().find_map(|i| i.any.day);
    line.due = of.iter().find_map(|i| i.any.due);
    line.total = of.iter().find_map(|i| i.any.total);
    line.missing = filed::NEEDED.iter().copied().filter(|f| of.iter().all(|i| i.any.missing.contains(f))).collect();
    line.carriers = of.iter().flat_map(|i| i.any.carriers.iter().cloned()).collect();
    // Its own life says where an invoice of Sioul's stands; elsewhere, the record that says the most.
    if line.origin != Origin::Own {
        let most = of.iter().rev().max_by_key(|i| (i.any.standing.weight(), i.any.left.is_some())).map_or(&of[0].any, |i| &i.any);
        (line.standing, line.paid, line.left) = (most.standing, most.paid, most.left);
        line.remarks = most.remarks.clone();
        if of.iter().any(|i| i.any.remarks.contains(&Remark::Gone)) && !line.remarks.contains(&Remark::Gone) {
            line.remarks.push(Remark::Gone);
        }
    }
    // The file Sioul issued; else one that carries data, over a printed page.
    line.original = line.carriers.iter().filter(|c| c.file).min_by_key(|c| (c.origin != Origin::Own, !c.data)).map(|c| c.address.clone()).unwrap_or_default();
    if let Some(first) = of.iter().find(|i| i.any.total.is_some()) {
        line.differs = of
            .iter()
            .filter(|i| same_total(first, i) == Some(false))
            .filter_map(|i| Some(Differs { address: i.any.address.clone(), source: i.any.carriers[0].source.clone(), total: i.any.total?, currency: i.any.currency.clone() }))
            .collect();
    }
    line
}

// The person's words.

/// Whether two records are one invoice, as the person says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    TheSame,
    NotTheSame,
    /// Neither: Sioul tells again.
    Unsaid,
}

/// The marks of these words among the refusals (`lives::Book::refused`),
/// before the first address, so that none reads as a refusal of a tie.
const NOT_THE_SAME: &str = "not-the-same:";
const THE_SAME: &str = "the-same:";

/// Says `word` of each record of `these` with each of `those`, by their
/// addresses, in this device's life file: a line's `addresses()` with
/// another's, or one record taken out of its line, with the others of it.
/// The ids of what was written, for Undo (`filed::take_back`); none when it
/// was said already. An error while the life files cannot be read now.
pub fn say(dir: &Path, device: &str, these: &[String], those: &[String], word: Word, now_ms: i64) -> Result<Vec<String>, String> {
    let refused = Lives::load_whole(dir)?.refused;
    let latest: BTreeMap<(String, String), i64> = lives::books(dir).into_iter().flat_map(|b| b.refused).fold(BTreeMap::new(), |mut at, r| {
        let kept = at.entry((r.invoice, r.other)).or_insert(0);
        *kept = r.at.max(*kept);
        at
    });
    let mut words = Vec::new();
    for (one, other) in these.iter().flat_map(|a| those.iter().map(move |b| (a.min(b), a.max(b)))).filter(|(a, b)| a != b).collect::<BTreeSet<_>>() {
        for (mark, on) in [(NOT_THE_SAME, word == Word::NotTheSame), (THE_SAME, word == Word::TheSame)] {
            let pair = (format!("{mark}{one}"), other.clone());
            if refused.contains(&pair) == on {
                continue;
            }
            // Past every word said of the two, so that a clock set ahead elsewhere does not win over this one.
            let at = now_ms.max(latest.get(&pair).copied().unwrap_or(0).saturating_add(1));
            words.push(NotThis { id: lives::word_id("same", &format!("{}|{}", pair.0, pair.1), device, at), invoice: pair.0, other: pair.1, on, at });
        }
    }
    if words.is_empty() {
        return Ok(Vec::new());
    }
    let ids = words.iter().map(|w| w.id.clone()).collect();
    lives::change_own(dir, device, |book| book.refused.extend(words))?;
    Ok(ids)
}

/// A line not made by Sioul said paid on `day` by `means` (as
/// `life::pay_rest`), or no longer paid (none): the ids of what was written
/// or taken back. Only one that was filed: a service says its own.
pub fn set_paid(dir: &Path, device: &str, line: &Any, day: Option<Date>, means: &str) -> Result<Vec<String>, String> {
    let filed: Vec<&str> = line.filed().collect();
    let first = filed.first().filter(|_| line.origin != Origin::Own).ok_or_else(|| format!("{}: no filed invoice", line.address))?;
    let lives = Lives::load_whole(dir)?;
    let Some(day) = day else {
        let ids: Vec<String> = filed.iter().flat_map(|address| lives.said_by_hand(address, false)).collect();
        super::life::take_back(dir, device, &ids)?;
        return Ok(ids);
    };
    if filed.iter().any(|address| lives.settled.contains_key(*address)) {
        return Ok(Vec::new());
    }
    let id = lives::settled_id(first, lives.next_rank(&format!("settled:{first}/")));
    lives::change_own(dir, device, |book| book.settled.push(Settled { id: id.clone(), invoice: first.to_string(), date: day.to_string(), means: means.to_string() }))?;
    Ok(vec![id])
}

/// A filed line the person disputes (`on`), or no longer: the ids of the words said.
pub fn set_disputed(dir: &Path, device: &str, line: &Any, on: bool, now_ms: i64) -> Result<Vec<String>, String> {
    let filed: Vec<&str> = line.filed().collect();
    if filed.is_empty() || line.direction != Direction::Received {
        return Err(format!("{}: only an invoice received is disputed", line.address));
    }
    let mut ids = Vec::new();
    for address in filed.into_iter().take(if on { 1 } else { usize::MAX }) {
        ids.extend(filed::set_disputed(dir, device, address, on, now_ms)?);
    }
    Ok(ids)
}

#[cfg(test)]
mod tests;
