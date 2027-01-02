// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The declarations (docs/rules.md, "The declarations"): each type of object
//! says what can happen to it (`EventDecl`), what can be read on it for a
//! condition (`FieldDecl`, each with its tests and the kind of value they
//! take) and what can be done to it (`ActionDecl`, each with its parameters,
//! what it writes, whether it can be undone, and how it is made once). Data
//! in code: the editor reads them through `catalogue`, the store checks a
//! rule against them (`known`), the engine runs only what they say is
//! available in this Sioul's phase (`PHASE`).
//!
//! What a later phase brings is declared already, `phase` above `PHASE`:
//! the editor shows it as coming, never offers it, and the engine never
//! runs it. A rule that names something not declared at all (a newer Sioul
//! wrote it) is kept and not run (`store`).

use crate::i18n::Translator;
use serde::Serialize;

/// The phase of the wiring this Sioul runs: what is declared with a phase
/// above it is shown as coming. Phase 9 (11 December 2026): a rule that only
/// tells may have no condition on a letter, a text or a site (`tells_alone`),
/// which a Sioul of phase 8 keeps and never runs. Phase 10 (11 December
/// 2026): a budget's mail rule is a rule of the list that proposes its line
/// (`PROPOSES`), which a Sioul of phase 9 keeps and never runs, and the
/// budgets' mail rules are folded into the list once every device runs it
/// (`migrate::fold_mail_rules`). Phase 11 (14 December 2026): a letter is
/// dealt with once the task made for it is done (a task's field `letter`,
/// the action `letter/mark-done`, preset G.4 `letter-task-done`), which a
/// Sioul of phase 10 does not know and never runs. Phase 12 (`FOLLOWING`, 15 December 2026): what
/// followed a task or an appointment by itself in the window's re-plan moves
/// into the engine as presets (`SINCE_PHASE_FOLLOWING`): a bigger task closes
/// with its last step (`ITSELF`), each module leaving to the engine what it
/// claims (`engine::Claims`) and doing nothing while its preset is off.
/// Phase 13 (`TURNS`, 15 December 2026): a turn of a task that comes back
/// skipped is an event (`turn-skipped`), and two presets follow it: what
/// waited for that turn skips its own (`skip-waiting-turns`), what it waited
/// for is free that day (`free-waited-turn`); a Sioul of phase 12 keeps them
/// and never runs them. Phase 14 (`EXTERNAL_INVOICES`, 15 December 2026): an
/// invoice issued at another service that an extension brought is a type of
/// its own (`external-invoice`: its event `is-updated`, its three ties,
/// presets F.9), which a Sioul of phase 13 keeps and never runs. Phase 15
/// (15 December 2026, `BACKGROUND`): a task in the background, its three
/// events and the preset that tells you when it asks for you. Phase 16
/// (15 December 2026, `PUBLIC_HOURS`): public services' hours looked up by
/// themselves (the field `office` of a task, an appointment and a card, their
/// event `names-office`, a card's `hours-due`, the actions
/// `contact/look-up-hours` and `contact/office-card`, presets H.1 to H.4),
/// which an older Sioul keeps and never runs. Phase 17 (`EACH_TIME`, 16
/// December 2026): a time of an appointment comes (`event/time-comes`, a week
/// ahead), and a rule calls a template for it, « Avant chaque fois »
/// (`task/call-template`), one turn per time or per day; a Sioul of phase 16
/// keeps such a rule and never runs it. Phase 18 (`PLACES`): places' presets;
/// phase 19 (`JOURNEYS`): journeys in the rules; phase 20 (`ROUTINES`): what
/// waits of a routine; phase 21 (`SUPPLIES`): what a thing needs and what
/// people have change, and the list to bring follows them; phase 22
/// (`TOGETHER`): « Proposer des moments » on an appointment; phase 23
/// (`NEEDS`): a moment ends (`clock/moment-ends`), and the day's meals and
/// naps follow what was said, two actions kept on every device
/// (`none/follow`, `none/keep-spacing`) and their three presets. Phase 24
/// (`TIMER`, 27 December 2026): a task's timer starts (`task/timer-starts`),
/// and a task's status is set (`task/set-status`): Start on a timer puts a
/// task to do among those started by a preset (B.16), no longer in code.
/// Phase 25 (`COOKING`, 28 December 2026): a task tied to a meal has its
/// meal begin (`task/meal-starts`), and « Je mange » ends a cooking under way
/// by a preset (B.17), never one not started. Phase 27 (`MEASURED_NIGHT`): the
/// night a watch measured starts the day, and a short one is said. Phase 26 (`READINGS`, the
/// owner's decision of 28 December 2026): the morning's reading of a watch
/// lowers the day (`none/lighten-day`, preset J.4), kept on every device by
/// `readings::weigh`. Phase 28 (`CANCELLED`): what prepares an appointment is
/// cancelled and comes back with it. Phase 29 (`PREPARED`): what prepares an
/// appointment is marked not negotiable when it is tied, and no longer when
/// it is untied. Phase 30 (`JOURNEY_TIMES`): the length of a journey planned is
/// kept for the two places it joins. Phase 31 (`HANDOVERS`): a turn that
/// passes from one holder to another calls its bag (`task/hand-over`). Phase
/// 32 (`SHORT_WAITS`): a short wait between two steps goes in the background.
/// Phase 33 (`TO_PAY`): a rule reads what there is to pay for a task or an event.
/// Phase 34 (`PAY_FOLLOWED`): a line of a budget follows it. Phase 35
/// (`CONFIRMED`): a call done makes a task to confirm it in writing.
/// Phase 36 (`HANDED_OVER`): a letter that left by mail is marked sent, and a
/// project whose page left waits for its answer. Phase 37 (`PAID_AFTER`): a
/// payment refused is one task, closed by the payment that goes through.
/// Phase 38 (`WHERE`): one of your places (`place`: you arrive there, you
/// leave it), and where a task can be done (`done-at`), for conditions.
/// Phase 39 (`SESSIONS`): an appointment of a client is over and its session
/// isn't written (`event/session-unwritten`).
pub const PHASE: u8 = SESSIONS;

/// The phase of the invoices issued at another service (Pennylane's branch):
/// the type `external-invoice`, its event, fields, actions and presets F.9
/// and F.10. Taken after `TURNS` (13), so that this one number is the
/// only line to change if the branches land in another order.
pub const EXTERNAL_INVOICES: u8 = 14;

/// The phase of the tasks in the background (TODO 15p): a task goes in the
/// background, asks for you (its return time came, or an agent or a program
/// said so), comes back in hand; the field "in the background"; the preset
/// `background-asks-told`. A Sioul of an earlier phase keeps such a rule and
/// never runs it. Phase 12 is `FOLLOWING`, 13 `TURNS` and 14
/// `EXTERNAL_INVOICES`; taken after them, so that this one number is the only
/// line to change if the order differs.
pub const BACKGROUND: u8 = 15;

/// The phase of public services' hours looked up by themselves (docs/rules.md,
/// "Phase 16"). Phase 12 is `FOLLOWING`, 13 `TURNS`, 14 `EXTERNAL_INVOICES`
/// and 15 `BACKGROUND`: if they land in another order, only this constant and
/// `PHASE` change.
pub const PUBLIC_HOURS: u8 = 16;

/// The mark of what is not planned at all: what the audit of 10 December
/// 2026 left to the modules. It was 9 until
/// phase 9 came; any number above every phase says the same.
pub const NOT_PLANNED: u8 = 99;

/// The longest chain of rules: a rule acting on what another rule made, at
/// most this many steps from the first object (design, decision 5).
pub const CHAIN: u8 = 3;

/// What a value is: what the editor asks, and how the store reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Value {
    /// Free text, compared case and accents aside.
    Text,
    /// Whole words or phrases, several (any of them).
    Words,
    /// Addresses, several.
    Addresses,
    /// Domains, several: each covers its subdomains.
    Domains,
    /// One of a list (`FieldDecl::choices`).
    Choice,
    /// Days of the week (`rules::DAYS`).
    Days,
    /// A time of day, "18:00".
    Time,
    /// A day, "2026-10-01".
    Date,
    /// A size, "5 MB".
    Size,
    /// A topic, by its id.
    Topic,
    /// A project, by its id.
    Project,
    /// A contact card, by its UID.
    Contact,
    /// One of your mail accounts, by its id.
    Account,
    /// A task list or a calendar, "account/id".
    List,
    /// A model of task (`store::Model`), by its id; a project's, `"<project>/<model>"`.
    Model,
    /// A whole number.
    Number,
    /// How a notice reaches you (`LEVELS`).
    Level,
    /// Which attachments: "any", or a kind of attachment (`FILE_TYPES`).
    FileType,
    /// A paper's kind (`papers::Kind`), by its id.
    PaperKind,
    /// A person your admin is done for (`persons`), by id; "me" for you.
    Person,
    /// One of the person's own places (`whereabouts::Book`), by its id (`me/<id>`), `away` for none
    /// of them, or `computer` for where a task can be done; a label written by hand reads too.
    Place,
    /// Words with inserts from the object: {sender}, {month}, {year}, {subject}, {file}.
    Pattern,
    /// A text of several lines with inserts (`REPLY_INSERTS`): an automatic reply's.
    Paragraph,
    /// Yes or no, a switch: unset is no.
    Flag,
    /// None: "has an attachment".
    None,
}

/// The inserts a pattern takes (`Value::Pattern`), in the order the editor offers them.
pub const INSERTS: &[&str] = &["sender", "month", "year", "subject", "file"];

/// The inserts an automatic reply's text takes (`Value::Paragraph`): your
/// name, the day you are back, the last day off, the sender's name, the subject.
pub const REPLY_INSERTS: &[&str] = &["name", "back", "until", "sender", "subject"];

/// Which attachments `keep-attachments` keeps: any, or one kind (`rules::KINDS`), PDF first.
pub const FILE_TYPES: &[&str] = &["pdf", "any", "image", "document", "archive", "calendar", "audio", "video", "text"];

/// What an action writes: the engine's guard reads it (`forbidden`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Writes {
    /// A tie between two things (`links.toml`).
    Tie,
    /// A task, through the vdir's one door.
    Task,
    /// A word on a message's topic (`topics::labels`).
    Topic,
    /// A notice of Sioul's own.
    Notice,
    /// A mark on a message on its server: read, flagged, a keyword.
    MailMark,
    /// A message moved on its server: a folder, the archive, the spam folder.
    MailFolder,
    /// A message into its account's Trash on its server, kept there as the
    /// server keeps it (the word of 9 December 2026: mail's rules may delete).
    Trash,
    /// An automatic reply to a message that arrived (RFC 3834), sent from the
    /// address it came to (the word of 9 December 2026): the one message a
    /// rule may send, and only so.
    Reply,
    /// An event, through the vdir's one door and `agenda::guard`.
    Event,
    /// A money movement planned: a record of yours, never a payment.
    Movement,
    /// A paper kept from a message or a file.
    Paper,
    /// What a project says of itself: what it waits for, when to look again.
    Project,
    /// A supply's movement (used, received).
    Supply,
    /// A call let ring or declined (the phone's screening).
    Call,
    /// A paper letter read (its text, its kind).
    Letter,
    /// A state of the device: do-not-disturb, a pause.
    Mode,
    /// A note's front matter (a tag, a tie): never its text.
    Note,
    /// A card of your address books (a group, its hours): never merged, renamed
    /// nor removed; made only as a public service's card (`contact/office-card`).
    Card,
    /// A contract you noted: made from a recurring payment, never ended nor its notice sent.
    Contract,
    /// A client's billing details, only where empty and never filled before:
    /// never over what you set, never what you cleared.
    Client,
    /// A bookmark of your store: a category, a folder; never removed, never captured.
    Bookmark,
    /// A message sent, but an automatic reply (`Reply`): no rule may.
    Send,
    /// Money paid or moved: no rule may.
    Pay,
    /// A setting or a rule: no rule may.
    Setting,
    /// Health's records: no rule may.
    Health,
    /// A mark Sioul keeps on a message's row (what it asks of you,
    /// `wiring::asks`): in the record of acts, never on its server.
    Mark,
}

/// Why the engine never does what an action writes, whatever a rule says
/// (design, part 5): a message id; none for what a rule may write.
pub fn forbidden(writes: Writes) -> Option<&'static str> {
    match writes {
        Writes::Send => Some("rules-refused-sends"),
        Writes::Pay => Some("rules-refused-pays"),
        Writes::Setting => Some("rules-refused-setting"),
        Writes::Health => Some("rules-refused-health"),
        Writes::Tie | Writes::Task | Writes::Topic | Writes::Notice | Writes::MailMark | Writes::MailFolder | Writes::Trash | Writes::Reply | Writes::Event | Writes::Movement | Writes::Paper | Writes::Project | Writes::Supply | Writes::Call | Writes::Letter | Writes::Mode | Writes::Note | Writes::Card | Writes::Contract | Writes::Client | Writes::Bookmark | Writes::Mark => None,
    }
}

/// One choice of a field's value: what Sioul recognises in a message, a circle…
#[derive(Debug, Clone, Copy)]
pub struct Choice {
    pub id: &'static str,
    pub phase: u8,
}

/// A test a field takes, and the value it then asks.
#[derive(Debug, Clone, Copy)]
pub struct Test {
    pub id: &'static str,
    pub value: Value,
}

/// What can be read on an object, for a condition.
#[derive(Debug, Clone, Copy)]
pub struct FieldDecl {
    pub id: &'static str,
    /// Its tests, the usual one first.
    pub tests: &'static [Test],
    /// The values a `Value::Choice` takes.
    pub choices: &'static [Choice],
    /// The choices grow as Sioul learns to recognise more.
    pub open: bool,
    /// It holds only for a sender something proves (the Porch's `Unproven`
    /// reads as nobody, a stranger to your circles).
    pub proof: bool,
    pub phase: u8,
}

/// Something that can happen to an object.
#[derive(Debug, Clone, Copy)]
pub struct EventDecl {
    pub id: &'static str,
    pub phase: u8,
}

/// A parameter of an action.
#[derive(Debug, Clone, Copy)]
pub struct ParamDecl {
    pub id: &'static str,
    pub value: Value,
    pub required: bool,
    /// Its value may be typed or chosen.
    pub fixed: bool,
    /// The fields of the triggering object it may be taken from ("its subject").
    pub from: &'static [&'static str],
}

/// What an action does when the rules manager calls it (`dispatch::Call`):
/// what it wrote, or why it did not.
pub type Run = fn(&super::engine::Engine<'_>, &mut super::dispatch::Call<'_, '_>) -> Result<Vec<super::dispatch::Doing>, &'static str>;

/// How one act an action recorded is put back while it is as the rule left
/// it (`dispatch::Undoing`): whether it was put back, or was gone already.
pub type Back = fn(&super::acts::Act, &super::dispatch::Undoing<'_>) -> Result<bool, String>;

/// Every object of a type this device has, as rules read them (`objects::Item`).
pub type Reader = fn() -> Vec<super::objects::Item>;

/// What happened to one object now, from its state and what this device saw
/// of it before (`objects::Mark`).
pub type Happened = fn(&super::objects::Item, Option<&super::objects::Mark>, &super::objects::Moment) -> Vec<super::objects::Happening>;

/// Something that can be done to an object.
#[derive(Debug, Clone, Copy)]
pub struct ActionDecl {
    pub id: &'static str,
    /// Where the editor's "What should Sioul do?" lists it (`ACTION_GROUPS`):
    /// to the object itself ("self"), make something from it ("make"), tie it ("tie"), tell ("tell").
    pub group: &'static str,
    pub params: &'static [ParamDecl],
    pub writes: Writes,
    /// It can be undone (Undo in the status line, and later from the rule's history).
    pub undo: bool,
    /// How it is made once on every device, a message id.
    pub once: &'static str,
    /// What it refuses, message ids.
    pub refuses: &'static [&'static str],
    pub phase: u8,
    /// Its callback, which the rules manager calls (`dispatch`); none for
    /// what a later phase brings, or what is done in its own place.
    pub run: Option<Run>,
    /// Its Undo (`dispatch::put_back`).
    pub back: Option<Back>,
    /// The names its acts are recorded under (`acts::Act::act`): how an
    /// act finds the Undo of the action that did it.
    pub records: &'static [&'static str],
}

/// A type of object.
#[derive(Debug, Clone, Copy)]
pub struct TypeDecl {
    pub id: &'static str,
    /// The optional feature it belongs to, by its id (`features::LIST`,
    /// whose entry names the same type among its `types`); None for the
    /// backbone's and the frame's. A rule about a type whose feature is off
    /// does nothing, and its section says so (docs/features.md).
    pub feature: Option<&'static str>,
    /// The group the rules' editor lists it under when asking what happens
    /// (`GROUPS`: what others send you, what you keep, money, the moments);
    /// "" for Sioul itself, which has no event.
    pub group: &'static str,
    pub events: &'static [EventDecl],
    pub fields: &'static [FieldDecl],
    pub actions: &'static [ActionDecl],
    pub phase: u8,
    /// Its reader: every object of the type on this device (`objects`);
    /// none for a type whose events another part raises (mail at its fetch,
    /// calls from the phone's history).
    pub read: Option<Reader>,
    /// What happened to one of its objects (`objects`).
    pub happened: Option<Happened>,
    /// What you keep yourself (a task, a paper, a contract you noted): a rule
    /// about it may hook on its event alone, with no condition
    /// (`needs_condition`). What others send you (mail, calls, letters, a
    /// site's news) always needs one.
    pub yours: bool,
}

impl TypeDecl {
    pub fn event(&self, id: &str) -> Option<&'static EventDecl> {
        let events: &'static [EventDecl] = self.events;
        events.iter().find(|e| e.id == id)
    }

    pub fn field(&self, id: &str) -> Option<&'static FieldDecl> {
        let fields: &'static [FieldDecl] = self.fields;
        fields.iter().find(|f| f.id == id)
    }

    pub fn action(&self, id: &str) -> Option<&'static ActionDecl> {
        let actions: &'static [ActionDecl] = self.actions;
        actions.iter().find(|a| a.id == id)
    }
}

impl FieldDecl {
    pub fn test(&self, id: &str) -> Option<Test> {
        self.tests.iter().copied().find(|t| t.id == id)
    }

    pub fn choice(&self, id: &str) -> Option<Choice> {
        self.choices.iter().copied().find(|c| c.id == id)
    }
}

impl ActionDecl {
    pub fn param(&self, id: &str) -> Option<&'static ParamDecl> {
        let params: &'static [ParamDecl] = self.params;
        params.iter().find(|p| p.id == id)
    }
}

// ---------------------------------------------------------------- tests and values

const fn test(id: &'static str, value: Value) -> Test {
    Test { id, value }
}

const TEXT_TESTS: &[Test] = &[test("contains", Value::Text), test("not-contains", Value::Text), test("is", Value::Text), test("is-not", Value::Text)];
const CHOICE_TESTS: &[Test] = &[test("is", Value::Choice), test("is-not", Value::Choice)];
const BODY_TESTS: &[Test] = &[test("has-words", Value::Words), test("has-words-first", Value::Words), test("contains", Value::Text), test("not-contains", Value::Text)];
const SUBJECT_TESTS: &[Test] = &[test("has-words", Value::Words), test("contains", Value::Text), test("not-contains", Value::Text), test("is", Value::Text), test("is-not", Value::Text)];
const PRESENCE_TESTS: &[Test] = &[test("exists", Value::None), test("missing", Value::None), test("contains", Value::Text), test("not-contains", Value::Text)];

/// The circles a sender may be in for you (`rules::WHO`).
pub const CIRCLES: &[Choice] = &[Choice { id: "known", phase: 1 }, Choice { id: "safe", phase: 1 }, Choice { id: "neutral", phase: 1 }, Choice { id: "restricted", phase: 1 }, Choice { id: "stranger", phase: 1 }];

/// The kinds of attachment (`rules::KINDS`).
pub const ATTACHMENT_KINDS: &[Choice] = &[
    Choice { id: "pdf", phase: 1 },
    Choice { id: "image", phase: 1 },
    Choice { id: "document", phase: 1 },
    Choice { id: "archive", phase: 1 },
    Choice { id: "calendar", phase: 1 },
    Choice { id: "audio", phase: 1 },
    Choice { id: "video", phase: 1 },
    Choice { id: "text", phase: 1 },
];

/// What Sioul recognises in a message (`message::kinds_of`): an open list,
/// fed by the recognisers that exist; those of phase 2 come as words in
/// Settings ▸ Words.
pub const KINDS: &[Choice] = &[
    Choice { id: "code", phase: 1 },
    Choice { id: "password", phase: 1 },
    Choice { id: "password-reset", phase: 1 },
    Choice { id: "sign-in-link", phase: 1 },
    Choice { id: "confirmation", phase: 1 },
    Choice { id: "invitation", phase: 1 },
    Choice { id: "newsletter", phase: 1 },
    Choice { id: "payment-received", phase: 1 },
    Choice { id: "payment-made", phase: 1 },
    Choice { id: "order", phase: 1 },
    Choice { id: "bill", phase: 1 },
    Choice { id: "refund", phase: 1 },
    Choice { id: "payment-refused", phase: 2 },
    Choice { id: "sign-in-notice", phase: 2 },
    Choice { id: "site-waits", phase: 2 },
    Choice { id: "parcel", phase: 2 },
    Choice { id: "bounce", phase: 2 },
    Choice { id: "renewal", phase: 2 },
    // A reply to something you sent: no reader gives it yet (it waits for the sent mail read
    // against what arrives): shown « later », never offered, a rule on it kept and never run.
    Choice { id: "reply", phase: NOT_READ_YET },
];

/// The phase of a choice no reader gives yet, above every phase: the editor
/// shows it greyed, « later », and a rule that asks it is kept and never
/// run, since it could never match (`store::Rule::needed`).
pub const NOT_READ_YET: u8 = u8::MAX;

/// How a rule's notice reaches you: now (a notice to know, as the moment
/// allows: never in a pause or a do-not-disturb, waiting while nobody is
/// at the device), or quietly (said in the status line and kept in the
/// rule's history, no notification).
pub const LEVELS: &[Choice] = &[Choice { id: "now", phase: 1 }, Choice { id: "quiet", phase: 1 }];

const fn field(id: &'static str, tests: &'static [Test], proof: bool) -> FieldDecl {
    FieldDecl { id, tests, choices: &[], open: false, proof, phase: 1 }
}

const fn later(id: &'static str, tests: &'static [Test], phase: u8) -> FieldDecl {
    FieldDecl { id, tests, choices: &[], open: false, proof: false, phase }
}

const fn param(id: &'static str, value: Value, required: bool) -> ParamDecl {
    ParamDecl { id, value, required, fixed: true, from: &[] }
}

const fn event(id: &'static str, phase: u8) -> EventDecl {
    EventDecl { id, phase }
}

// ---------------------------------------------------------------- the types

/// An action declared for a later phase: no callback yet, nothing to put back.
/// `NOT_PLANNED` is "not planned": what the audit of 10 December 2026 left to
/// the modules needs none of these.
const LATER: ActionDecl = ActionDecl { id: "", group: "self", params: &[], writes: Writes::Notice, undo: true, once: "rules-once-record", refuses: &[], phase: NOT_PLANNED, run: None, back: None, records: &[] };

/// How an act "on every device at once" is made (phase 8, the word of 9
/// December 2026: "an action on every device at once"): a state that every
/// device keeps alike from shared files, do-not-disturb or a series' pauses.
/// The rules manager names it, its preset carries its switch; each device's
/// own module keeps it (`by_engine` is false), so nothing is recorded per act
/// and the history offers no Undo. The latest act wins: a press made after
/// the state began stands, the state comes back only at its next trigger.
pub const EVERYWHERE: &str = "rules-once-everywhere";

/// Whether `action` of `kind` is a state kept on every device at once (`EVERYWHERE`).
pub fn everywhere(kind: &str, action: &str) -> bool {
    of(kind).and_then(|t| t.action(action)).is_some_and(|a| a.once == EVERYWHERE)
}

/// "And the rules after it that act on the server are not asked": a mail
/// filter's `stop`, kept by its rules (`fetch::plan`).
const STOP: ParamDecl = ParamDecl { id: "stop", value: Value::Flag, required: false, fixed: true, from: &[] };

/// An action on a message on its server, at each fetch (phase 7): sioul-sync
/// does it, never the engine's arrival pass (`at_fetch`); a message moved or
/// marked is not taken back by Undo (as a filter's never was), but the trash.
const AT_FETCH: ActionDecl = ActionDecl { id: "", group: "self", params: &[STOP], writes: Writes::MailFolder, undo: false, once: "rules-once-server", refuses: &[], phase: 7, run: None, back: None, records: &[] };

/// The actions done on a message's server at each fetch (sioul-sync's
/// `filters`, `fetch::plans`), never by the engine's arrival pass.
pub const AT_FETCH_ACTIONS: &[&str] = &["move-to-folder", "archive", "junk", "mark-read", "flag", "keyword", "trash", "auto-reply"];

/// Whether an act of the record is one a rule did on a message's server
/// (`fetch::acts_of`: `"mail-<action>"`, `"reply"`): none has an Undo in the
/// rule's history (a sent reply cannot be taken back; mail a rule put in the
/// trash comes back from the status line of the device that acted).
pub fn at_fetch_act(act: &str) -> bool {
    act == "reply" || act.strip_prefix("mail-").is_some_and(|a| AT_FETCH_ACTIONS.contains(&a))
}

/// The acts recorded with no Undo of their own, in the rule's history nor in
/// the status line: a call's time added to its person's task (the task is
/// yours to edit); what followed an appointment that moved (moving it back
/// brings what follows it back with it, and a follower's date put back by
/// itself would no longer follow its appointment: review of bindings-1, M5);
/// what came back with its appointment (cancelling it cancels them again);
/// a mark gone with its tie (tying it again sets it again).
pub const NO_UNDO: &[&str] = &["joined", "task-joined", "followed", "prepared-again", "unfirm"];

/// The acts a device on an older phase does again by itself after their
/// Undo, its module reading the state they changed (a time block of a task
/// done ended again): their Undo is offered once every device runs the
/// phase that moved them into the engine (`FOLLOWING`, `engine::every_device_runs_here`).
pub const OLDER_REDOES: &[&str] = &["ended", "unblocked"];

/// Whether an act of the record can be put back by Undo: one some action
/// records, with an Undo (`NO_UNDO`), never one done on a message's server.
pub fn undoable_act(act: &str) -> bool {
    !act.is_empty() && !NO_UNDO.contains(&act) && !at_fetch_act(act) && recording(act).is_some()
}

/// Whether `action` of `kind` is done at each fetch, on the message's server.
pub fn at_fetch(kind: &str, action: &str) -> bool {
    kind == "message" && AT_FETCH_ACTIONS.contains(&action)
}

/// A message (mail).
const MESSAGE: TypeDecl = TypeDecl {
    id: "message",
    feature: None,
    group: "sent",
    phase: 1,
    read: None,
    happened: None,
    yours: false,
    events: &[event("arrives", 1), event("is-sent", 2), event("is-said-spam", NOT_PLANNED)],
    fields: &[
        field("sender", &[test("is", Value::Addresses)], true),
        field("sender-domain", &[test("is", Value::Domains)], true),
        field("from", TEXT_TESTS, true),
        field("reply-to", TEXT_TESTS, true),
        FieldDecl { id: "circle", tests: CHOICE_TESTS, choices: CIRCLES, open: false, proof: true, phase: 1 },
        field("card", &[test("is", Value::Contact), test("exists", Value::None), test("missing", Value::None)], true),
        // A sender you deal with, verified (`message::dealt_with`): what a preset that makes something
        // of yours from a message asks (29 December 2026).
        field("dealt-with", &[test("exists", Value::None), test("missing", Value::None)], true),
        field("to", TEXT_TESTS, false),
        field("cc", TEXT_TESTS, false),
        field("account", &[test("is", Value::Account), test("is-not", Value::Account)], false),
        field("subject", SUBJECT_TESTS, false),
        field("text", BODY_TESTS, false),
        field("anywhere", &[test("contains", Value::Text), test("not-contains", Value::Text)], false),
        field("attachment", PRESENCE_TESTS, false),
        FieldDecl { id: "attachment-type", tests: CHOICE_TESTS, choices: ATTACHMENT_KINDS, open: false, proof: false, phase: 1 },
        field("list", PRESENCE_TESTS, false),
        field("size", &[test("above", Value::Size), test("below", Value::Size)], false),
        field("date", &[test("after", Value::Date), test("before", Value::Date), test("between", Value::Date)], false),
        field("weekday", &[test("is", Value::Days), test("is-not", Value::Days)], false),
        field("hour", &[test("after", Value::Time), test("before", Value::Time), test("between", Value::Time)], false),
        field("topic", &[test("is", Value::Topic), test("is-not", Value::Topic)], false),
        field("project", &[test("is", Value::Project), test("is-not", Value::Project)], false),
        FieldDecl { id: "kind", tests: CHOICE_TESTS, choices: KINDS, open: true, proof: false, phase: 1 },
        // Written from a task (its draft was the task's): what "Send marks the task done" reads.
        later("for-task", &[test("exists", Value::None), test("missing", Value::None)], 2),
        // It carried a letter you wrote (Send tied it): what "A letter that left by mail is marked sent" reads (phase 36).
        later("for-letter", &[test("exists", Value::None), test("missing", Value::None)], HANDED_OVER),
        // A rule made a task for a payment its sender refused, still open (`engine::Engine::sender_tasks`, phase 37).
        later("refused-payment", &[test("exists", Value::None), test("missing", Value::None)], PAID_AFTER),
        // The amount a message about money states (`payments::detect`): what a planned movement takes (money, batch 3).
        later("amount", &[test("above", Value::Number), test("below", Value::Number)], 5),
        // Your spam filter's verdict, which the Porch reads (with the mail filters' fold: the filter itself stays a learner, never a rule).
        // Not planned (`NOT_PLANNED`, audit of 10 December 2026): a rule never sees what the spam filter sets aside.
        FieldDecl { id: "spam", tests: CHOICE_TESTS, choices: &[Choice { id: "spam", phase: NOT_PLANNED }, Choice { id: "doubt", phase: NOT_PLANNED }], open: false, proof: false, phase: NOT_PLANNED },
        // The folder it arrived in: the inbox, or your provider's spam folder. Not planned (`NOT_PLANNED`):
        // rules act on the inbox's arrivals, as the filters did.
        later("folder", &[test("is", Value::Text)], NOT_PLANNED),
        // What now is for when it is read (`fetch`: at its fetch), as the clock says it: your days off
        // under way, work, admin, leisure… (the word of 9 December 2026: the agenda knows the holidays).
        FieldDecl { id: "moment", tests: CHOICE_TESTS, choices: MESSAGE_MOMENTS, open: false, proof: false, phase: 7 },
    ],
    actions: &[
        ActionDecl {
            id: "tie-to-project",
            group: "tie",
            params: &[ParamDecl { id: "project", value: Value::Project, required: true, fixed: true, from: &["project"] }],
            writes: Writes::Tie,
            undo: true,
            once: "rules-once-tie",
            refuses: &["rules-refused-no-project", "rules-refused-project-closed"],
            phase: 1,
            run: Some(super::dispatch::run_tie_to_project),
            back: Some(super::dispatch::back_project_tie),
            records: &["tie"],
        },
        ActionDecl {
            id: "give-topic",
            group: "self",
            params: &[param("topic", Value::Topic, true)],
            writes: Writes::Topic,
            undo: true,
            once: "rules-once-topic",
            refuses: &["rules-refused-no-topic", "rules-refused-your-word", "rules-refused-no-id"],
            phase: 1,
            run: Some(super::dispatch::run_give_topic),
            back: Some(super::dispatch::back_topic),
            records: &["topic"],
        },
        ActionDecl {
            id: "keep-attachments",
            group: "make",
            params: &[
                ParamDecl { id: "type", value: Value::FileType, required: false, fixed: true, from: &[] },
                param("name", Value::Text, false),
                param("kind", Value::PaperKind, false),
                param("title", Value::Pattern, false),
                param("for", Value::Person, false),
            ],
            writes: Writes::Paper,
            undo: true,
            once: "rules-once-paper",
            refuses: &["rules-refused-infected", "rules-refused-too-large", "rules-refused-write", "rules-refused-no-papers"],
            phase: 1,
            run: Some(super::dispatch::run_keep_attachments),
            back: Some(super::dispatch::back_paper),
            records: &["paper"],
        },
        // At each fetch, on its server (`fetch`, sioul-sync's `filters`): what mail's filters did, folded
        // into the rules (phase 7, the word of 9 December 2026). Each may end the later ones (`stop`).
        ActionDecl { id: "move-to-folder", params: &[param("folder", Value::Text, true), STOP], ..AT_FETCH },
        ActionDecl { id: "archive", ..AT_FETCH },
        ActionDecl { id: "junk", ..AT_FETCH },
        ActionDecl { id: "mark-read", writes: Writes::MailMark, ..AT_FETCH },
        ActionDecl { id: "flag", writes: Writes::MailMark, ..AT_FETCH },
        ActionDecl { id: "keyword", params: &[param("name", Value::Text, true), STOP], writes: Writes::MailMark, refuses: &["rules-refused-server-keywords"], ..AT_FETCH },
        // Into the account's Trash on its server, kept there as the server keeps it: never a message the
        // Porch holds (`engine::held`); undone from the status line while it is still in the Trash.
        ActionDecl { id: "trash", writes: Writes::Trash, undo: true, refuses: &["rules-refused-held"], ..AT_FETCH },
        // An automatic reply (RFC 3834), from the address it came to: never to a list, a robot, yourself,
        // spam or a newsletter, once per sender per period (`fetch::reply_refused`); it cannot be taken back.
        ActionDecl {
            id: "auto-reply",
            group: "make",
            params: &[param("text", Value::Paragraph, false), param("period", Value::Number, false), STOP],
            writes: Writes::Reply,
            undo: false,
            once: "rules-once-reply",
            refuses: &["rules-refused-held", "rules-refused-automatic", "rules-refused-replied", "rules-refused-no-keywords"],
            phase: 7,
            run: None,
            back: None,
            // Written by the fetch itself (`fetch::acts_of`), not by the engine's callbacks.
            records: &[],
        },
        ActionDecl { id: "never-topic", params: &[param("topic", Value::Topic, true)], writes: Writes::Topic, once: "rules-once-topic", ..LATER },
        // A GitHub notice tied to its issue's task: its preset runs as today; "Tie it to…" ties any object.
        ActionDecl { id: "tie-to-task", group: "tie", writes: Writes::Tie, once: "rules-once-tie", ..LATER },
        // Its site's notice folded into one row on the Porch: tied to the site whose mail it is (`announced_by`).
        ActionDecl {
            id: "tie-to-site",
            group: "tie",
            params: &[],
            writes: Writes::Tie,
            undo: true,
            once: "rules-once-tie",
            refuses: &["rules-refused-no-site"],
            phase: 2,
            run: Some(super::dispatch::run_tie_to_site),
            back: Some(super::dispatch::back_message_tie),
            records: &["site"],
        },
        // A sign-in notice filed with the code its sender sent just before (within `engine::CODE_BEFORE`).
        ActionDecl {
            id: "join-code",
            group: "tie",
            params: &[],
            writes: Writes::Tie,
            undo: true,
            once: "rules-once-tie",
            refuses: &["rules-refused-no-code"],
            phase: 2,
            run: Some(super::dispatch::run_join_code),
            back: Some(super::dispatch::back_message_tie),
            records: &["code"],
        },
        // A delivery report said on the message you sent that it reports (its Message-ID in the report).
        ActionDecl {
            id: "tie-to-sent",
            group: "tie",
            params: &[],
            writes: Writes::Tie,
            undo: true,
            once: "rules-once-tie",
            refuses: &["rules-refused-no-sent"],
            phase: 2,
            run: Some(super::dispatch::run_tie_to_sent),
            back: Some(super::dispatch::back_message_tie),
            records: &["sent"],
        },
        // What it asks of you, one mark on its row before its hour (`wiring::asks`): an invitation an
        // answer, a bill or a refused payment a check, a code its use, by what Sioul recognises in it.
        ActionDecl {
            id: "mark-asks",
            group: "self",
            params: &[],
            writes: Writes::Mark,
            undo: true,
            once: "rules-once-mark",
            refuses: &[],
            phase: 2,
            run: Some(super::dispatch::run_mark_asks),
            back: Some(super::dispatch::back_mark),
            records: &[super::asks::ACT],
        },
        // Leaving a list sends a request or a message: never a rule's (a press of yours, as today).
        ActionDecl { id: "leave-list", writes: Writes::Send, once: "rules-once-server", refuses: &["rules-refused-sends"], ..LATER },
    ],
};

/// The areas a task is for (`tasks::Task::area`).
/// « Ménage » (`household`, journeys-chores M1) from phase 20: a rule naming it waits on a Sioul of before.
pub const AREAS: &[Choice] = &[Choice { id: "work", phase: 3 }, Choice { id: "admin", phase: 3 }, Choice { id: "leisure", phase: 3 }, Choice { id: "personal", phase: 3 }, Choice { id: "household", phase: 20 }];

/// A task's types (`tasks::KINDS`).
pub const TASK_TYPES: &[Choice] = &[
    Choice { id: "call", phase: 3 },
    Choice { id: "write", phase: 3 },
    Choice { id: "online", phase: 3 },
    Choice { id: "out", phase: 3 },
    Choice { id: "read", phase: 3 },
    Choice { id: "think", phase: 3 },
    Choice { id: "make", phase: 3 },
];

/// A task's priority, as `objects::priority_word` reads it.
pub const PRIORITIES: &[Choice] = &[Choice { id: "high", phase: 3 }, Choice { id: "medium", phase: 3 }, Choice { id: "low", phase: 3 }];

/// What a task takes (`tasks::Task::energy`).
pub const ENERGIES: &[Choice] = &[Choice { id: "light", phase: 3 }, Choice { id: "heavy", phase: 3 }, Choice { id: "rest", phase: 3 }];

const PRESENT: &[Test] = &[test("exists", Value::None), test("missing", Value::None)];
const NUMBER_TESTS: &[Test] = &[test("above", Value::Number), test("below", Value::Number)];
/// A task's estimate: a number, or none at all (phase 12: a bigger task without
/// an estimate of its own closes with its last step, `bigger-task-closes`).
const ESTIMATE_TESTS: &[Test] = &[test("above", Value::Number), test("below", Value::Number), test("exists", Value::None), test("missing", Value::None)];
/// Whom a task or an event involves: a card, or anyone at all (phase 35).
const CONTACT_TESTS: &[Test] = &[test("is", Value::Contact), test("exists", Value::None), test("missing", Value::None)];
const CONTAINS: &[Test] = &[test("contains", Value::Text), test("not-contains", Value::Text)];
const WORDS: &[Test] = &[test("has-words", Value::Words)];
const PLACE_TESTS: &[Test] = &[test("is", Value::Place), test("is-not", Value::Place), test("exists", Value::None), test("missing", Value::None)];
const SAME_PLACE: &[Test] = &[test("is", Value::Place), test("is-not", Value::Place)];
const SAME_TEXT: &[Test] = &[test("is", Value::Text), test("is-not", Value::Text)];

const fn choice(id: &'static str, choices: &'static [Choice]) -> FieldDecl {
    FieldDecl { id, tests: CHOICE_TESTS, choices, open: false, proof: false, phase: 3 }
}

/// A task.
const TASK: TypeDecl = TypeDecl {
    id: "task",
    feature: None,
    group: "kept",
    phase: 2,
    read: Some(super::objects::tasks_here),
    happened: Some(super::objects::task_happened),
    yours: true,
    events: &[
        event("is-made", 2),
        event("is-done", 2),
        event("comes-due", 2),
        event("is-put-off", 3),
        event("changes", 3),
        event("is-set-aside", 3),
        event("last-step-done", 3),
        event("is-deleted", 3),
        // In the background (TODO 15p): put there, asking for you, back in hand.
        event("goes-in-background", BACKGROUND),
        event("asks-for-you", BACKGROUND),
        event("back-in-hand", BACKGROUND),
        // A turn of a task that comes back skipped (« Pas aujourd'hui » on a turn, TODO 15m): once per turn,
        // named by the moment its trace says (`objects::task_happened`).
        event("turn-skipped", TURNS),
        // A public service named by its title or its place, first or anew (`objects::names_office`).
        event("names-office", PUBLIC_HOURS),
        // It follows a card with hours, first or anew: its place's, or its office's for a call or an outing (`objects::follows_hours`).
        event("follows-hours", PLACES),
        // Its dry slot to come appeared or went with a new forecast (conditions §4; `objects::DRY_SOON`).
        event("sky-changes", PLACES),
        // What it needs changed (`objects::needs_change`), and what people said they have in it (`objects::held_changes`).
        event("needs-change", SUPPLIES),
        event("held-changes", SUPPLIES),
        // Its timer starts, by Start anywhere (the window, the phone, an agent): once per start, named by
        // that start, read from the running timer and the stretches the timer measured (`objects::TIMER`).
        event("timer-starts", TIMER),
        // Its meal begins (`mealtie`, a cooking tied « Avant » a meal): « Je mange » for that meal on its
        // day, by the window, an agent or the phone, read from the days' file (`objects::MEAL`), once per meal.
        event("meal-starts", COOKING),
        // Tied « Avant » an appointment, or one time of it, and no longer tied (`objects::PREPARES`).
        event("is-tied", PREPARED),
        event("is-untied", PREPARED),
        // What there is to pay for it, or its day, changed (phase 34).
        event("pay-changes", PAY_FOLLOWED),
    ],
    fields: &[
        later("title", WORDS, 2),
        later("list", &[test("is", Value::List)], 2),
        later("project", &[test("is", Value::Project), test("is-not", Value::Project)], 2),
        later("tag", &[test("is", Value::Text)], 2),
        later("contact", CONTACT_TESTS, 2),
        later("draft", PRESENT, 2),
        choice("area", AREAS),
        choice("type", TASK_TYPES),
        choice("priority", PRIORITIES),
        later("estimate", ESTIMATE_TESTS, 3),
        choice("energy", ENERGIES),
        later("date", PRESENT, 3),
        later("repeats", PRESENT, 3),
        later("place", CONTAINS, 3),
        later("billable", PRESENT, 3),
        later("notes", WORDS, 3),
        later("supplies", PRESENT, 3),
        // Made for a letter: a letter names it as its task (`letters::Letter::made_for`, `objects::tasks_here`).
        later("letter", PRESENT, 11),
        // In the background now (`objects::in_background`).
        later("in-background", PRESENT, BACKGROUND),
        // The public service it names, by the directory's type: a call, an outing, or no kind with a place (`publicservices`).
        later("office", PRESENT, PUBLIC_HOURS),
        // « Par temps sec »: the forecast's hours hold a dry slot for it (`objects::DRY_SOON`).
        later("dry-soon", PRESENT, PLACES),
        // What waits of a routine that adds up, in minutes (`objects::WAITING`, chores-routines R3).
        later("waiting", NUMBER_TESTS, ROUTINES),
        // Under way: started, by its timer or by hand (`objects::STARTED`).
        later("started", PRESENT, COOKING),
        // What there is to pay for it, in euros, and whether some of it is in cash (`objects::pay_fields`).
        later("amount", NUMBER_TESTS, TO_PAY),
        later("cash", PRESENT, TO_PAY),
        // The places of yours it can be done at, and « computer » (`objects::DONE_AT`).
        later(super::objects::DONE_AT, PLACE_TESTS, WHERE),
    ],
    actions: &[
        ActionDecl {
            id: "make",
            group: "make",
            params: &[
                param("model", Value::Model, true),
                ParamDecl { id: "project", value: Value::Project, required: false, fixed: true, from: &["project"] },
                ParamDecl { id: "title", value: Value::Text, required: false, fixed: true, from: &["subject", "title", "name"] },
                param("days", Value::Number, false),
                // The task list it goes to, when not its model's (a preset's model is Sioul's own).
                ParamDecl { id: "list", value: Value::List, required: false, fixed: true, from: &[] },
                // From a message whose sender has a task of this rule still open: tied to that one (phase 37).
                param("one-per-sender", Value::Flag, false),
            ],
            writes: Writes::Task,
            undo: true,
            once: "rules-once-made",
            refuses: &["rules-refused-no-model", "rules-refused-no-list", "rules-refused-read-only", "rules-refused-no-project", "rules-refused-project-closed"],
            phase: 1,
            run: Some(super::dispatch::run_make_task),
            back: Some(super::dispatch::back_made_task),
            records: &["task", "task-joined"],
        },
        // Its target found from what triggered the rule: after a call, the task to call back whom it
        // was with (`call-back`'s); after a message sent, the task whose draft it was; after a task's
        // last step done, that task itself (`ITSELF`); after anything else, the tasks tied to it.
        ActionDecl {
            id: "mark-done",
            group: "self",
            params: &[
                // The task a rule made for a payment this message's sender had refused (phase 37, preset F.14).
                param("refused-payment", Value::Flag, false),
            ],
            writes: Writes::Task,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-read-only", "rules-refused-no-task", "rules-refused-open-steps", "rules-refused-timed"],
            phase: 1,
            run: Some(super::dispatch::run_mark_done),
            back: Some(super::dispatch::back_closed),
            records: &["closed", "done", "whole-done", "cooked", "paid-closed"],
        },
        // A missed call's task (`callback`): one open task per person, the call's time added to it (`wiring::call`).
        ActionDecl {
            id: "call-back",
            group: "make",
            params: &[],
            writes: Writes::Task,
            undo: true,
            once: "rules-once-call",
            refuses: &["rules-refused-no-card", "rules-refused-read-only"],
            phase: 1,
            run: None,
            back: Some(super::dispatch::back_joined),
            records: &["joined"],
        },
        // Its date asked: so many working days after the moment; or, after an appointment moved, its day
        // (`day`, from its start: phase 12, preset D.2), the tasks paired with it and its journeys following
        // it by the pairing's own rules (`moves::upkeep_where`).
        ActionDecl {
            id: "set-date",
            group: "self",
            params: &[param("days", Value::Number, false), ParamDecl { id: "day", value: Value::Date, required: false, fixed: false, from: &["start"] }],
            writes: Writes::Task,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-read-only", "rules-refused-no-task"],
            phase: 3,
            run: Some(super::kept::run_set_date),
            back: Some(super::kept::back_task_edit),
            records: &["dated", "followed"],
        },
        ActionDecl {
            id: "tag",
            group: "self",
            params: &[param("tag", Value::Text, true)],
            writes: Writes::Task,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-read-only", "rules-refused-no-task"],
            phase: 3,
            run: Some(super::kept::run_tag_task),
            back: Some(super::kept::back_task_edit),
            records: &["tagged"],
        },
        ActionDecl {
            id: "move-to-list",
            group: "self",
            params: &[param("list", Value::List, true)],
            writes: Writes::Task,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-read-only", "rules-refused-no-task", "rules-refused-no-list"],
            phase: 3,
            run: Some(super::kept::run_move_to_list),
            back: Some(super::kept::back_task_moved),
            records: &["listed"],
        },
        ActionDecl {
            id: "add-step",
            group: "make",
            params: &[param("title", Value::Text, true)],
            writes: Writes::Task,
            undo: true,
            once: "rules-once-made",
            refuses: &["rules-refused-read-only", "rules-refused-no-task"],
            phase: 3,
            run: Some(super::kept::run_add_step),
            back: Some(super::dispatch::back_made_task),
            records: &["step"],
        },
        ActionDecl {
            id: "set-aside",
            group: "self",
            params: &[],
            writes: Writes::Task,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-read-only", "rules-refused-no-task", "rules-refused-open-steps"],
            phase: 3,
            run: Some(super::kept::run_set_aside),
            back: Some(super::kept::back_task_edit),
            records: &["aside"],
        },
        // What prepared an appointment over (preset D.1, phase 12): its open steps that came before it set
        // aside (marked with its end, brought back from its card), its task closed once none is left; the
        // pairing's own rules (`pairs::closing_where`), stamped with the appointment's end, so that every
        // device and an older Sioul's module write the same bytes.
        ActionDecl {
            id: "set-aside-preparation",
            group: "self",
            params: &[],
            writes: Writes::Task,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-read-only", "rules-refused-not-yet"],
            phase: FOLLOWING,
            run: Some(super::kept::run_set_aside_preparation),
            back: Some(super::kept::back_prepared),
            records: &["prepared"],
        },
        // What prepares an appointment cancelled (preset D.8, phase 28), and the same once it stands again (D.9).
        ActionDecl {
            id: "cancel-preparation",
            group: "self",
            params: &[],
            writes: Writes::Task,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-read-only", "rules-refused-not-yet"],
            phase: CANCELLED,
            run: Some(super::kept::run_cancel_preparation),
            back: Some(super::kept::back_prepared),
            records: &["unprepared"],
        },
        ActionDecl {
            id: "restore-preparation",
            group: "self",
            params: &[],
            writes: Writes::Task,
            undo: false,
            once: "rules-once-record",
            refuses: &["rules-refused-read-only"],
            phase: CANCELLED,
            run: Some(super::kept::run_restore_preparation),
            back: None,
            records: &["prepared-again"],
        },
        // What is tied « Avant » an appointment cannot wait (preset D.10, phase 29), and the mark the rule set
        // taken off with the tie (D.11): `pairs::made_firm`, `pairs::firm_given_up`.
        ActionDecl {
            id: "mark-firm",
            group: "self",
            params: &[],
            writes: Writes::Task,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-read-only", "rules-refused-no-task"],
            phase: PREPARED,
            run: Some(super::kept::run_mark_firm),
            back: Some(super::kept::back_task_edit),
            records: &["firm"],
        },
        ActionDecl {
            id: "unmark-firm",
            group: "self",
            params: &[],
            writes: Writes::Task,
            undo: false,
            once: "rules-once-record",
            refuses: &["rules-refused-read-only", "rules-refused-no-task"],
            phase: PREPARED,
            run: Some(super::kept::run_unmark_firm),
            back: None,
            records: &["unfirm"],
        },
        // After a turn skipped (phase 13, TODO 15m): what waited for that turn skips its own, link by link
        // (`turns::skipped_from`), its steps open again and its turn kept in the record; never a task you
        // may only read, nor a health errand.
        ActionDecl {
            id: "skip-waiting-turns",
            group: "self",
            params: &[],
            writes: Writes::Task,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-read-only", "rules-refused-no-task"],
            phase: TURNS,
            run: Some(super::kept::run_skip_waiting_turns),
            back: Some(super::kept::back_turn),
            records: &["skipped"],
        },
        // After a turn skipped (phase 13): what that turn waited for, when nothing else waits for it and it
        // is not negotiable, is free that day: offered, never laid (`turns::freed_by`, `X-SIOUL-OPTIONAL-ON`).
        ActionDecl {
            id: "free-waited-turn",
            group: "self",
            params: &[],
            writes: Writes::Task,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-read-only", "rules-refused-no-task"],
            phase: TURNS,
            run: Some(super::kept::run_free_waited_turn),
            back: Some(super::kept::back_turn),
            records: &["freed"],
        },
        // The next step in the background while a wait under three hours runs (phase 32): the time
        // record's own state, no task's file written.
        ActionDecl {
            id: "wait-in-background",
            group: "self",
            params: &[],
            writes: Writes::Mode,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-no-task"],
            phase: SHORT_WAITS,
            run: Some(super::kept::run_wait_in_background),
            back: Some(super::kept::back_wait_in_background),
            records: &["waiting"],
        },
        // « Avant chaque fois » (phase 17): a time of an appointment comes, a template is called for it as a
        // task of its own, tied to that time with its window (`eachtime`), several the same day included;
        // with `by-day`, its appointment's name a box of its task.
        ActionDecl {
            id: "call-template",
            group: "make",
            params: &[
                param("template", Value::Text, true),
                param("after", Value::Flag, false),
                param("by-day", Value::Flag, false),
                param("from-days", Value::Number, false),
                param("from-time", Value::Time, false),
                param("by-days", Value::Number, false),
                param("by-time", Value::Time, false),
                // The turn waits for another template's turn of the same time or day (« Rentrer »
                // after that day's « Sortir », trash days §1.2): that template, by UID or title.
                param("waits-for", Value::Text, false),
            ],
            writes: Writes::Task,
            undo: true,
            once: "rules-once-made",
            refuses: &["rules-refused-read-only", "rules-refused-no-task"],
            phase: EACH_TIME,
            run: Some(super::eachtime::run_call_template),
            back: Some(super::eachtime::back_called),
            records: &["called", "boxed"],
        },
        // The things to take at a handover: the bag called for a turn another holder's turn comes before
        // (the custody design's §5; the form « Roulement » makes the rule).
        ActionDecl {
            id: "hand-over",
            group: "make",
            params: &[param("template", Value::Text, true), param("rotation", Value::Text, true)],
            writes: Writes::Task,
            undo: true,
            once: "rules-once-made",
            refuses: &["rules-refused-read-only", "rules-refused-no-task", "rules-refused-no-rotation"],
            phase: HANDOVERS,
            run: Some(super::eachtime::run_hand_over),
            back: Some(super::eachtime::back_called),
            records: &["handed"],
        },
        // « Seulement quand c'est ouvert » ticked, the task now following a card with hours (preset H.5, places §7).
        ActionDecl {
            id: "follow-hours",
            group: "self",
            params: &[],
            writes: Writes::Task,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-read-only", "rules-refused-no-task"],
            phase: PLACES,
            run: Some(super::kept::run_follow_hours),
            back: Some(super::kept::back_task_edit),
            records: &["hours-followed"],
        },
        // Its place's words renewed from the card it points to, whose name or address changed (preset H.6, places §7).
        ActionDecl {
            id: "renew-place-text",
            group: "self",
            params: &[],
            writes: Writes::Task,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-card-gone", "rules-refused-nothing-points"],
            phase: PLACES,
            run: Some(super::offices::run_renew_place_text),
            back: Some(super::offices::back_place_text),
            records: &["place-renewed"],
        },
        // The list to bring follows (shared supplies B5, preset `bring-list-follows`): on « the tasks before
        // this » (`brings::before_this`: the lists to bring before the event, or before what the task is
        // before), their checklist's groups written from what the things need and what people have: added
        // and updated, never a line ticked, never one taken out (`supplyneeds::followed`).
        ActionDecl {
            id: "write-bring-list",
            group: "self",
            params: &[],
            writes: Writes::Task,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-read-only"],
            phase: SUPPLIES,
            run: Some(super::brings::run_write_bring_list),
            back: Some(super::kept::back_task_edit),
            records: &["bring-listed"],
        },
        // Its status set, between « To do » and « Started » (`TASK_STATUSES`), on a task still open: never a
        // task done or set aside, which have their own acts (preset B.16: its timer started, phase 24).
        ActionDecl {
            id: "set-status",
            group: "self",
            params: &[ParamDecl { id: "status", value: Value::Choice, required: true, fixed: true, from: &[] }],
            writes: Writes::Task,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-read-only", "rules-refused-no-task"],
            phase: TIMER,
            run: Some(super::kept::run_set_status),
            back: Some(super::kept::back_task_edit),
            records: &["status-set"],
        },
        // A task's first estimate (preset B.7): its own module, as today.
        ActionDecl { id: "estimate", group: "self", writes: Writes::Task, ..LATER },
    ],
};

/// An event (an appointment).
const EVENT: TypeDecl = TypeDecl {
    id: "event",
    feature: None,
    group: "kept",
    phase: 2,
    read: Some(super::objects::events_here),
    happened: Some(super::objects::event_happened),
    yours: true,
    // `time-comes`: each time of it, a repeating one's too, a week ahead (`objects::times_coming`).
    events: &[event("is-made", 2), event("moves", 2), event("is-over", 2), event("starts-soon", 3), event("is-cancelled", 3), event("is-restored", CANCELLED), event("changes", 3), event("is-deleted", 3), event("names-office", PUBLIC_HOURS), event("time-comes", EACH_TIME), event("needs-change", SUPPLIES), event("journey-planned", JOURNEY_TIMES), event("pay-changes", PAY_FOLLOWED), event(super::objects::SESSION, SESSIONS)],
    fields: &[
        later("title", WORDS, 2),
        later("calendar", &[test("is", Value::List)], 2),
        later("project", &[test("is", Value::Project), test("is-not", Value::Project)], 2),
        later("guests", PRESENT, 2),
        later("place", CONTAINS, 3),
        later("category", SAME_TEXT, 3),
        later("all-day", PRESENT, 3),
        later("tentative", PRESENT, 3),
        later("contact", CONTACT_TESTS, 3),
        // The public service its place or its title names (`publicservices`).
        later("office", PRESENT, PUBLIC_HOURS),
        // A journey (journeys J6): the appointment it serves, and its way (walk, bike, car, bus, train, other).
        later("serves", PRESENT, JOURNEYS),
        later("journey-way", SAME_TEXT, JOURNEYS),
        // What there is to pay for it, in euros, and whether some of it is in cash (`objects::pay_fields`).
        later("amount", NUMBER_TESTS, TO_PAY),
        later("cash", PRESENT, TO_PAY),
    ],
    actions: &[
        ActionDecl {
            id: "make",
            group: "make",
            params: &[
                param("calendar", Value::List, true),
                ParamDecl { id: "title", value: Value::Text, required: false, fixed: true, from: &["subject", "title", "name"] },
                param("days", Value::Number, false),
                param("time", Value::Time, false),
                param("minutes", Value::Number, false),
            ],
            writes: Writes::Event,
            undo: true,
            once: "rules-once-made",
            refuses: &["rules-refused-read-only", "rules-refused-no-list"],
            phase: 3,
            run: Some(super::kept::run_make_event),
            back: Some(super::kept::back_made_event),
            records: &["event"],
        },
        ActionDecl {
            id: "move",
            group: "self",
            params: &[param("minutes", Value::Number, true)],
            writes: Writes::Event,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-meeting", "rules-refused-read-only", "rules-refused-no-event", "rules-refused-all-day"],
            phase: 3,
            run: Some(super::kept::run_move_event),
            back: Some(super::kept::back_event_edit),
            records: &["shifted"],
        },
        ActionDecl {
            id: "give-category",
            group: "self",
            params: &[param("category", Value::Text, true)],
            writes: Writes::Event,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-meeting", "rules-refused-read-only", "rules-refused-no-event"],
            phase: 3,
            run: Some(super::kept::run_event_category),
            back: Some(super::kept::back_event_edit),
            records: &["categorised"],
        },
        // « Proposer des moments » (shared availability, design §8): times free for you and its people,
        // told once about the event; it writes nothing, so its Undo has nothing to take back.
        ActionDecl {
            id: "propose-times",
            group: "tell",
            params: &[ParamDecl { id: "level", value: Value::Level, required: false, fixed: true, from: &[] }, param("words", Value::Text, false)],
            writes: Writes::Notice,
            undo: false,
            once: "rules-once-tell",
            refuses: &["rules-refused-no-event", "rules-refused-nobody-else"],
            phase: TOGETHER,
            run: Some(super::dispatch::run_propose_times),
            back: None,
            records: &[],
        },
        // The time blocks kept for a task that is done or set aside (phase 12, presets B.6): those to come
        // taken out, one under way ended at that moment, as the window's Done always did (`blocks::closing`);
        // never a meeting with others, one that comes back, nor a calendar you may only read.
        ActionDecl {
            id: "end",
            group: "self",
            params: &[],
            writes: Writes::Event,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-meeting", "rules-refused-read-only"],
            phase: FOLLOWING,
            run: Some(super::kept::run_end_blocks),
            back: Some(super::kept::back_ended),
            records: &["ended", "unblocked"],
        },
        // A journey of the appointment (journeys J6, « un rendez-vous à ce cabinet prend vingt minutes
        // de vélo »): made once, before or after it, its way said; the appointment itself never written.
        ActionDecl {
            id: "add-journey",
            group: "make",
            params: &[param("side", Value::Text, false), param("way", Value::Text, false), param("minutes", Value::Number, false)],
            writes: Writes::Event,
            undo: true,
            once: "rules-once-made",
            refuses: &["rules-refused-no-event", "rules-refused-has-journey", "rules-refused-journey-of-journey", "rules-refused-no-list"],
            phase: JOURNEYS,
            run: Some(super::kept::run_add_journey),
            back: Some(super::kept::back_made_event),
            records: &["journey"],
        },
        // The minutes of a journey planned, kept for its two places (preset D.12, phase 30); no file of
        // the agenda is written.
        ActionDecl {
            id: "keep-journey-time",
            group: "self",
            params: &[],
            writes: Writes::Mode,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-no-event"],
            phase: JOURNEY_TIMES,
            run: Some(super::kept::run_keep_journey_time),
            back: Some(super::kept::back_journey_time),
            records: &["way-kept"],
        },
        // A series paused on the days it pauses for (preset D.6, the clock's): kept on every device
        // by `series::keep` from the series' own lines; a time you put back stays put back.
        ActionDecl { id: "pause", writes: Writes::Event, undo: false, once: EVERYWHERE, refuses: &["rules-refused-meeting"], phase: 8, ..LATER },
        // A reply a guest sent applied to your meeting (preset D.5): never an invitation answered, which
        // would go to its organizer by mail. Its preset's own module, as today.
        ActionDecl { id: "apply-reply", writes: Writes::Event, refuses: &["rules-refused-meeting"], phase: 3, ..LATER },
    ],
};

/// A note of the notes' folder.
const NOTE: TypeDecl = TypeDecl {
    id: "note",
    feature: None,
    group: "kept",
    phase: 3,
    read: Some(super::objects::notes_here),
    happened: Some(super::objects::note_happened),
    yours: true,
    events: &[event("is-made", 3), event("changes", 3), event("box-ticked", 3), event("is-deleted", 3)],
    fields: &[later("title", WORDS, 3), later("folder", &[test("is", Value::Text), test("contains", Value::Text)], 3), later("tag", SAME_TEXT, 3), later("tied", PRESENT, 3)],
    actions: &[ActionDecl {
        id: "tag",
        group: "self",
        params: &[param("tag", Value::Text, true)],
        writes: Writes::Note,
        undo: true,
        once: "rules-once-record",
        refuses: &["rules-refused-no-note"],
        phase: 3,
        run: Some(super::kept::run_tag_note),
        back: Some(super::kept::back_note),
        records: &["note-tag"],
    }],
};

/// A card of your address books.
const CONTACT: TypeDecl = TypeDecl {
    id: "contact",
    feature: None,
    group: "kept",
    phase: 3,
    read: Some(super::objects::contacts_here),
    happened: Some(super::objects::contact_happened),
    yours: true,
    events: &[
        event("is-made", 3),
        event("changes", 3),
        event("birthday-nears", 3),
        event("is-deleted", 3),
        // An organisation's card naming a public service, first or anew (`objects::names_office`).
        event("names-office", PUBLIC_HOURS),
        // Its hours from the State's directory, while something tied to it is planned within a week: once a day.
        event("hours-due", PUBLIC_HOURS),
        // Its name or an address changed: what points to it as a place may follow (`objects::PLACE_WORDS`).
        event("address-changes", PLACES),
    ],
    fields: &[
        later("name", WORDS, 3),
        later("organisation", CONTAINS, 3),
        later("group", SAME_TEXT, 3),
        later("book", &[test("is", Value::Text)], 3),
        later("email", PRESENT, 3),
        later("phone", PRESENT, 3),
        later("place", CONTAINS, 3),
        // The public service an organisation's card names (`publicservices`).
        later("office", PRESENT, PUBLIC_HOURS),
    ],
    actions: &[
        ActionDecl {
            id: "add-to-group",
            group: "self",
            params: &[param("group", Value::Text, true)],
            writes: Writes::Card,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-read-only", "rules-refused-card-gone"],
            phase: 3,
            run: Some(super::kept::run_add_to_group),
            back: Some(super::kept::back_card),
            records: &["grouped"],
        },
        // Its hours asked of the State's directory by type and commune's code alone, a single match
        // written with its source, its day there, Sioul's check day and its reference (presets H.1, H.4).
        ActionDecl {
            id: "look-up-hours",
            group: "self",
            params: &[],
            writes: Writes::Card,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-read-only", "rules-refused-card-gone", "rules-refused-hours-asking", "rules-refused-hours-none", "rules-refused-hours-several", "rules-refused-no-commune"],
            phase: PUBLIC_HOURS,
            run: Some(super::offices::run_look_up),
            back: Some(super::offices::back_hours),
            records: &["hours-found"],
        },
        // After a task or an appointment naming a public service with no card: its office's card made in
        // your usual address book, with its hours, and tied to it (presets H.2, H.3).
        ActionDecl {
            id: "office-card",
            group: "make",
            params: &[],
            writes: Writes::Card,
            undo: true,
            once: "rules-once-made",
            refuses: &["rules-refused-has-card", "rules-refused-no-book", "rules-refused-hours-asking", "rules-refused-hours-none", "rules-refused-hours-several", "rules-refused-no-commune", "rules-refused-read-only"],
            phase: PUBLIC_HOURS,
            run: Some(super::offices::run_office_card),
            back: Some(super::offices::back_office_card),
            records: &["office-card", "office-tied", "office-placed"],
        },
    ],
};

/// Which way money goes (`movements::Way`).
pub const DIRECTIONS: &[Choice] = &[Choice { id: "in", phase: 5 }, Choice { id: "out", phase: 5 }, Choice { id: "between", phase: 5 }];

/// The way a planned movement goes, as the budgets' mail rules say it
/// (`budget::MailRule::direction`): money out, money in.
pub const PLAN_DIRECTIONS: &[Choice] = &[Choice { id: "debit", phase: 5 }, Choice { id: "credit", phase: 5 }];

/// The statuses a rule sets on a task still open (`task/set-status`, phase
/// 24): « To do », « Started »; done and set aside have their own acts.
pub const TASK_STATUSES: &[Choice] = &[Choice { id: "needs-action", phase: TIMER }, Choice { id: "in-process", phase: TIMER }];

/// The values a choice parameter takes, named: none for a parameter whose
/// values are your own things (the editor's lists).
fn param_choices(tr: &Translator, id: &str) -> Option<Vec<ChoiceOut>> {
    match id {
        "direction" => Some(PLAN_DIRECTIONS.iter().map(|c| ChoiceOut { id: c.id, name: tr.text(&format!("bank-rule-direction-{}", c.id), None), available: available(c.phase), phase: c.phase }).collect()),
        "status" => Some(TASK_STATUSES.iter().map(|c| ChoiceOut { id: c.id, name: choice_name(tr, "status", c.id), available: available(c.phase), phase: c.phase }).collect()),
        _ => None,
    }
}

/// Where a movement stands (`movements::State`).
pub const MOVEMENT_STATES: &[Choice] = &[Choice { id: "planned", phase: 5 }, Choice { id: "announced", phase: 5 }, Choice { id: "not-final", phase: 5 }, Choice { id: "done", phase: 5 }, Choice { id: "not-seen", phase: 5 }];

/// A money movement (`movements::Movement`, `wiring::money`): a record of
/// yours, never a payment. It appears (the bank's line taken in), it is
/// done, it did not leave on its day, its day comes; a rule plans one, says
/// it is the same as one planned, places it in a budget, each through the
/// money's own doors and Undo (`movements::acts`).
const MOVEMENT: TypeDecl = TypeDecl {
    id: "movement",
    feature: Some("budgets"),
    group: "money",
    phase: 5,
    read: Some(super::money::movements_here),
    happened: Some(super::money::movement_happened),
    yours: true,
    events: &[event("appears", 5), event("is-done", 5), event("did-not-leave", 5), event("day-comes", 5)],
    fields: &[
        FieldDecl { id: "direction", tests: CHOICE_TESTS, choices: DIRECTIONS, open: false, proof: false, phase: 5 },
        later("sum", NUMBER_TESTS, 5),
        later("label", CONTAINS, 5),
        later("payee", TEXT_TESTS, 5),
        later("budget", SAME_TEXT, 5),
        later("account", SAME_TEXT, 5),
        FieldDecl { id: "state", tests: CHOICE_TESTS, choices: MOVEMENT_STATES, open: false, proof: false, phase: 5 },
        FieldDecl { id: "area", tests: CHOICE_TESTS, choices: AREAS, open: false, proof: false, phase: 5 },
    ],
    actions: &[
        // Mail about a payment joins it at each view (`movements::acts::join_mails`): a derivation, never an act (preset F.2, F.3).
        ActionDecl { id: "join", writes: Writes::Movement, ..LATER },
        // A processor's proven message counts by itself as its account's line at each view (`movements::acts::count_processor_mails`, preset F.11).
        ActionDecl { id: "count", writes: Writes::Movement, ..LATER },
        ActionDecl {
            id: "plan",
            params: &[
                param("budget", Value::Text, true),
                ParamDecl { id: "direction", value: Value::Choice, required: true, fixed: true, from: &[] },
                ParamDecl { id: "amount", value: Value::Text, required: true, fixed: true, from: &["amount", "sum", "total"] },
                ParamDecl { id: "label", value: Value::Text, required: false, fixed: true, from: &["subject", "title", "label", "name"] },
                // The budget's preset such a message stands for (the phone's bill for the phone), as a budget's mail rule says it.
                param("preset", Value::Text, false),
                // Proposed among the budgets' money mail rather than written (`proposes`, phase 10).
                param("propose", Value::Flag, false),
            ],
            group: "make",
            writes: Writes::Movement,
            undo: true,
            once: "rules-once-made",
            refuses: &["rules-refused-no-budget", "rules-refused-no-amount", "rules-refused-write"],
            phase: 5,
            run: Some(super::money::run_plan),
            back: Some(super::money::back_plan),
            records: &["planned"],
        },
        ActionDecl {
            id: "same",
            group: "self",
            params: &[param("budget", Value::Text, true)],
            writes: Writes::Movement,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-no-budget", "rules-refused-movement-gone", "rules-refused-write"],
            phase: 5,
            run: Some(super::money::run_same),
            back: Some(super::money::back_same),
            records: &["same"],
        },
        // The line planned for what a task or an event asks to pay, kept as it is now (phase 34).
        ActionDecl {
            id: "follow-pay",
            group: "self",
            params: &[param("budget", Value::Text, false)],
            writes: Writes::Movement,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-no-budget", "rules-refused-write"],
            phase: PAY_FOLLOWED,
            run: Some(super::money::run_follow_pay),
            back: Some(super::money::back_follow_pay),
            records: &["pay-planned", "pay-followed", "pay-unplanned", "pay-left"],
        },
        ActionDecl {
            id: "place",
            group: "self",
            params: &[param("budget", Value::Text, true)],
            writes: Writes::Movement,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-no-budget", "rules-refused-movement-gone", "rules-refused-write"],
            phase: 5,
            run: Some(super::money::run_place),
            back: Some(super::money::back_place),
            records: &["placed"],
        },
    ],
};

/// A supply (`supplies::Supply`, `sioul:supply/<id>`, `wiring::money`): it
/// runs low, it comes in. A rule takes out what a finished task used, says
/// what a task to resupply brought, makes the task to resupply, with the
/// supplies' module's own ids (presets B.1, B.2). Its count is yours: never a rule's.
const SUPPLY: TypeDecl = TypeDecl {
    id: "supply",
    feature: Some("supplies"),
    group: "money",
    phase: 5,
    read: Some(super::money::supplies_here),
    happened: Some(super::money::supply_happened),
    yours: true,
    events: &[event("runs-low", 5), event("comes-in", 5)],
    fields: &[later("name", TEXT_TESTS, 5), later("category", SAME_TEXT, 5), FieldDecl { id: "area", tests: CHOICE_TESTS, choices: AREAS, open: false, proof: false, phase: 5 }, later("project", &[test("is", Value::Project), test("is-not", Value::Project)], 5)],
    actions: &[
        ActionDecl {
            id: "take-out",
            group: "make",
            params: &[],
            writes: Writes::Supply,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-no-supplies", "rules-refused-no-task", "rules-refused-write"],
            phase: 5,
            run: Some(super::money::run_take_out),
            back: Some(super::money::back_supply_lines),
            records: &["taken-out"],
        },
        ActionDecl {
            id: "came-in",
            group: "make",
            params: &[param("quantity", Value::Number, false)],
            writes: Writes::Supply,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-no-supplies", "rules-refused-no-task", "rules-refused-no-amount", "rules-refused-write"],
            phase: 5,
            run: Some(super::money::run_came_in),
            back: Some(super::money::back_supply_lines),
            records: &["came-in"],
        },
        ActionDecl {
            id: "resupply",
            group: "make",
            params: &[ParamDecl { id: "list", value: Value::List, required: false, fixed: true, from: &[] }],
            writes: Writes::Task,
            undo: true,
            once: "rules-once-made",
            refuses: &["rules-refused-no-supplies", "rules-refused-no-list", "rules-refused-read-only", "rules-refused-write"],
            phase: 5,
            run: Some(super::money::run_resupply),
            back: Some(super::dispatch::back_made_task),
            records: &["resupplied"],
        },
    ],
};

/// Where an invoice stands (`invoice::Status`), a draft aside: drafts are no rule's.
pub const INVOICE_STATES: &[Choice] = &[
    Choice { id: "issued", phase: 5 },
    Choice { id: "sent", phase: 5 },
    Choice { id: "partly-paid", phase: 5 },
    Choice { id: "paid", phase: 5 },
    Choice { id: "credited", phase: 5 },
    Choice { id: "credit-note", phase: 5 },
    Choice { id: "to-pay-back", phase: 5 },
];

/// An invoice or a credit note.
pub const DOCUMENTS: &[Choice] = &[Choice { id: "invoice", phase: 5 }, Choice { id: "credit-note", phase: 5 }];

/// An invoice you issued (`invoice::Invoice`, `wiring::money`): issued, paid
/// in part, paid, comes due. Triggers only: issuing, numbering, sending and
/// saying it paid stay yours. A health-marked one's client and total are
/// never read (`money::of_invoice`), its notice names its number alone.
const INVOICE: TypeDecl = TypeDecl {
    id: "invoice",
    feature: Some("invoices"),
    group: "money",
    phase: 5,
    read: Some(super::money::invoices_here),
    happened: Some(super::money::invoice_happened),
    yours: true,
    events: &[event("is-issued", 5), event("is-partly-paid", 5), event("is-paid", 5), event("is-due", 5)],
    fields: &[
        FieldDecl { id: "status", tests: CHOICE_TESTS, choices: INVOICE_STATES, open: false, proof: false, phase: 5 },
        later("client", CONTAINS, 5),
        later("project", &[test("is", Value::Project), test("is-not", Value::Project), test("exists", Value::None), test("missing", Value::None)], 5),
        later("total", NUMBER_TESTS, 5),
        later("series", SAME_TEXT, 5),
        FieldDecl { id: "document", tests: CHOICE_TESTS, choices: DOCUMENTS, open: false, proof: false, phase: 5 },
    ],
    actions: &[],
};

/// An invoice issued at a service an extension brought (`invoice::external`,
/// `wiring::external`): it arrives or changes at its service. Its three
/// actions tie it, by proof alone, to its client, its client's one open
/// project and its client's appointment on the days it bills, each a tie in
/// Sioul's links (`how = "found"`), with Undo: the presets that carry every
/// automatic tie of an external invoice (the standing rule of 14 December
/// 2026). What the service says of it is the service's: no rule changes it.
const EXTERNAL_INVOICE: TypeDecl = TypeDecl {
    id: "external-invoice",
    feature: Some("budgets"),
    group: "money",
    phase: EXTERNAL_INVOICES,
    read: Some(super::external::externals_here),
    happened: Some(super::external::external_happened),
    yours: true,
    events: &[event("is-updated", EXTERNAL_INVOICES)],
    fields: &[later("source", SAME_TEXT, EXTERNAL_INVOICES), FieldDecl { id: "document", tests: CHOICE_TESTS, choices: DOCUMENTS, open: false, proof: false, phase: EXTERNAL_INVOICES }],
    actions: &[
        ActionDecl {
            id: "tie-to-client",
            group: "tie",
            params: &[],
            writes: Writes::Tie,
            undo: true,
            once: "rules-once-tie",
            refuses: &["rules-refused-external-gone"],
            phase: EXTERNAL_INVOICES,
            run: Some(super::external::run_tie_client),
            back: Some(super::external::back_tie),
            records: &["external-client"],
        },
        ActionDecl {
            id: "tie-to-project",
            group: "tie",
            params: &[],
            writes: Writes::Tie,
            undo: true,
            once: "rules-once-tie",
            refuses: &["rules-refused-external-gone"],
            phase: EXTERNAL_INVOICES,
            run: Some(super::external::run_tie_project),
            back: Some(super::external::back_tie),
            records: &["external-project"],
        },
        ActionDecl {
            id: "tie-to-event",
            group: "tie",
            params: &[],
            writes: Writes::Tie,
            undo: true,
            once: "rules-once-tie",
            refuses: &["rules-refused-external-gone"],
            phase: EXTERNAL_INVOICES,
            run: Some(super::external::run_tie_event),
            back: Some(super::external::back_tie),
            records: &["external-event"],
        },
        // Its client's billing details filled from what the service says of its customer,
        // where empty and never filled before (`clients::extension::fill_from_service`).
        ActionDecl {
            id: "fill-client-billing",
            group: "make",
            params: &[],
            writes: Writes::Client,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-external-gone", "rules-refused-no-clients", "rules-refused-write"],
            phase: EXTERNAL_INVOICES,
            run: Some(super::external::run_fill_billing),
            back: Some(super::external::back_billing),
            records: &["billing-filled"],
        },
    ],
};

/// The families of papers (`papers::Kind::family`).
pub const PAPER_FAMILIES: &[Choice] = &[
    Choice { id: "identity", phase: 4 },
    Choice { id: "health", phase: 4 },
    Choice { id: "home", phase: 4 },
    Choice { id: "money", phase: 4 },
    Choice { id: "legal", phase: 4 },
    Choice { id: "warranty", phase: 4 },
    Choice { id: "other", phase: 4 },
];

/// A paper of your wallet (`papers::Paper`): kept by you, by "Keep in
/// papers", or by a rule; its renewal and its end are its own moments.
const PAPER: TypeDecl = TypeDecl {
    id: "paper",
    feature: Some("papers"),
    group: "kept",
    phase: 4,
    read: Some(super::filed::papers_here),
    happened: Some(super::filed::paper_happened),
    yours: true,
    events: &[event("is-made", 4), event("renewal-nears", 4), event("ends", 4), event("changes", 4), event("is-deleted", 4)],
    fields: &[
        later("type", &[test("is", Value::PaperKind), test("is-not", Value::PaperKind)], 4),
        FieldDecl { id: "family", tests: CHOICE_TESTS, choices: PAPER_FAMILIES, open: false, proof: false, phase: 4 },
        later("for", &[test("is", Value::Person), test("is-not", Value::Person)], 4),
        later("title", WORDS, 4),
        later("file", PRESENT, 4),
        // It holds until a day (an identity card, an insurance): what "its renewal nears" and "it ends" read.
        later("date", PRESENT, 4),
    ],
    actions: &[
        // A letter's scan or a site's file kept as a paper, after the antivirus, as `keep-attachments` keeps a message's.
        ActionDecl {
            id: "keep",
            group: "make",
            params: &[param("kind", Value::PaperKind, false), param("title", Value::Text, false), param("for", Value::Person, false)],
            writes: Writes::Paper,
            undo: true,
            once: "rules-once-paper-kept",
            refuses: &["rules-refused-infected-file", "rules-refused-too-large", "rules-refused-write", "rules-refused-no-papers", "rules-refused-no-file"],
            phase: 4,
            run: Some(super::filed::run_keep),
            back: Some(super::dispatch::back_paper),
            records: &["paper-kept"],
        },
        // Whom it is for, when it says nobody yet: never over a holder you wrote.
        ActionDecl {
            id: "set-for",
            group: "self",
            params: &[param("for", Value::Person, true)],
            writes: Writes::Paper,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-no-papers", "rules-refused-paper-gone"],
            phase: 4,
            run: Some(super::filed::run_set_for),
            back: Some(super::filed::back_set_for),
            records: &["paper-for"],
        },
    ],
};

/// What a paper letter is (`letters::Kind`).
pub const LETTER_TYPES: &[Choice] = &[
    Choice { id: "formal-notice", phase: 4 },
    Choice { id: "decision", phase: 4 },
    Choice { id: "tax-notice", phase: 4 },
    Choice { id: "reminder", phase: 4 },
    Choice { id: "bill", phase: 4 },
    Choice { id: "appointment", phase: 4 },
    Choice { id: "acknowledgment", phase: 4 },
    Choice { id: "attestation", phase: 4 },
    Choice { id: "contract", phase: 4 },
    Choice { id: "other", phase: 4 },
];

/// A paper letter (`letters::Letter`): its scan arrives, it is read (the
/// OCR, preset G.1's own module), its date asked nears.
const LETTER: TypeDecl = TypeDecl {
    id: "letter",
    feature: Some("letters"),
    group: "sent",
    phase: 4,
    read: Some(super::filed::letters_here),
    happened: Some(super::filed::letter_happened),
    yours: false,
    events: &[event("scan-arrives", 4), event("is-read", 4), event("date-nears", 4), event("changes", 4), event("is-deleted", 4), event("is-sent", HANDED_OVER)],
    fields: &[
        later("sender", CONTAINS, 4),
        FieldDecl { id: "type", tests: CHOICE_TESTS, choices: LETTER_TYPES, open: false, proof: false, phase: 4 },
        later("amount", NUMBER_TESTS, 4),
        // It asks something by a date (`letters::Reading::deadline`).
        later("date", PRESENT, 4),
        later("registered", PRESENT, 4),
        later("reference", &[test("exists", Value::None), test("missing", Value::None), test("is", Value::Text)], 4),
        later("for", &[test("is", Value::Person), test("is-not", Value::Person)], 4),
        later("project", &[test("is", Value::Project), test("is-not", Value::Project), test("exists", Value::None), test("missing", Value::None)], 4),
        // The page of a project handed over (`dossier`, phase 36).
        later("handed-over", PRESENT, HANDED_OVER),
    ],
    actions: &[
        // Read by the OCR (preset G.1): its own module, as today.
        ActionDecl { id: "read", writes: Writes::Letter, phase: 4, ..LATER },
        ActionDecl {
            id: "tie-to-project",
            group: "tie",
            params: &[ParamDecl { id: "project", value: Value::Project, required: true, fixed: true, from: &[] }],
            writes: Writes::Letter,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-no-project", "rules-refused-letter-gone"],
            phase: 4,
            run: Some(super::filed::run_letter_project),
            back: Some(super::filed::back_letter_project),
            records: &["letter-project"],
        },
        // Dealt with (preset G.4): after a task done, the letters it was made for or is tied to,
        // their status done as "Done, filed" writes it, their scans where they are.
        ActionDecl {
            id: "mark-done",
            group: "self",
            params: &[],
            writes: Writes::Letter,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-no-letter", "rules-refused-no-papers", "rules-refused-write"],
            phase: 11,
            run: Some(super::filed::run_letter_done),
            back: Some(super::filed::back_letter_done),
            records: &["letter-done"],
        },
        // Left with a message of yours (preset G.5): marked sent, by mail, on its day (phase 36).
        ActionDecl {
            id: "mark-sent",
            group: "self",
            params: &[],
            writes: Writes::Letter,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-letter-gone", "rules-refused-no-papers", "rules-refused-write"],
            phase: HANDED_OVER,
            run: Some(super::handed::run_letter_sent),
            back: Some(super::handed::back_letter_sent),
            records: &["letter-sent"],
        },
    ],
};

/// A contract you noted (`contracts::Contract`): its notice day nears
/// (preset F.6), it renews, it ended; a rule makes one from a recurring
/// payment (`wiring::money`).
const CONTRACT: TypeDecl = TypeDecl {
    id: "contract",
    feature: Some("budgets"),
    group: "money",
    phase: 4,
    read: Some(super::filed::contracts_here),
    happened: Some(super::filed::contract_happened),
    yours: true,
    events: &[event("notice-nears", 4), event("renews", 5), event("ended", 5)],
    fields: &[later("title", WORDS, 4), later("party", CONTAINS, 4)],
    actions: &[
        // After a movement that is a recurring payment's occurrence: a contract named as the payment.
        ActionDecl {
            id: "make-from-payment",
            group: "make",
            params: &[],
            writes: Writes::Contract,
            undo: true,
            once: "rules-once-made",
            refuses: &["rules-refused-no-preset", "rules-refused-no-budget", "rules-refused-write"],
            phase: 5,
            run: Some(super::money::run_contract_from_payment),
            back: Some(super::money::back_contract),
            records: &["contract-made"],
        },
    ],
};

/// What a site is (`sites::TYPES`).
pub const SITE_TYPES: &[Choice] = &[
    Choice { id: "mailbox", phase: 4 },
    Choice { id: "chat", phase: 4 },
    Choice { id: "video", phase: 4 },
    Choice { id: "social", phase: 4 },
    Choice { id: "dating", phase: 4 },
    Choice { id: "other", phase: 4 },
];

/// A site kept open in Sioul (`sites::Site`): it notifies (its news kept
/// for the Porch, `sites::Notices`), it offers a file (a download on the
/// Sites page, raised by the window: `filed::Engine::on_site_file`).
const SITE: TypeDecl = TypeDecl {
    id: "site",
    feature: None,
    group: "moments",
    phase: 4,
    read: Some(super::filed::site_notices_here),
    happened: Some(super::filed::site_happened),
    yours: false,
    events: &[event("notifies", 4), event("offers-file", 4)],
    fields: &[
        // The site, by its name or its id in Sioul.
        later("site", SAME_TEXT, 4),
        FieldDecl { id: "type", tests: CHOICE_TESTS, choices: SITE_TYPES, open: false, proof: false, phase: 4 },
        choice("area", AREAS),
        // Its news: the notification's title and words.
        later("title", WORDS, 4),
        later("text", WORDS, 4),
        // The file it offers: its name, its type.
        later("file", CONTAINS, 4),
        FieldDecl { id: "file-type", tests: CHOICE_TESTS, choices: ATTACHMENT_KINDS, open: false, proof: false, phase: 4 },
    ],
    actions: &[],
};

/// The moments of a day (`moments::moments_of`): work, admin, leisure, a meal, the night, a pause.
pub const MOMENTS: &[Choice] = &[
    Choice { id: "work", phase: 6 },
    Choice { id: "admin", phase: 6 },
    Choice { id: "leisure", phase: 6 },
    Choice { id: "meals", phase: 6 },
    Choice { id: "sleep", phase: 6 },
    Choice { id: "pause", phase: 6 },
    // A busy stretch (`busy`: an event marked busy, a busy task's timer): what do-not-disturb's
    // preset reads (`dnd-busy`); not raised as a moment of the clock (`NOT_PLANNED`).
    Choice { id: "busy", phase: NOT_PLANNED },
];

/// What now is for, as a message's condition reads it (phase 7): the
/// clock's moments, and a stretch of your days off under way
/// (`vacations::DaysOff`: what you typed, the holidays that count). Days off
/// never "begin" as a moment of the clock, which does not offer them.
pub const MESSAGE_MOMENTS: &[Choice] = &[
    Choice { id: "work", phase: 6 },
    Choice { id: "admin", phase: 6 },
    Choice { id: "leisure", phase: 6 },
    Choice { id: "meals", phase: 6 },
    Choice { id: "sleep", phase: 6 },
    Choice { id: "pause", phase: 6 },
    Choice { id: "days-off", phase: 7 },
];

const DAY_TESTS: &[Test] = &[test("is", Value::Days), test("is-not", Value::Days)];
const HOUR_TESTS: &[Test] = &[test("after", Value::Time), test("before", Value::Time), test("between", Value::Time)];
const DATE_TESTS: &[Test] = &[test("after", Value::Date), test("before", Value::Date), test("between", Value::Date)];

/// The clock (`wiring::moments`): a moment of your day begins, a day comes.
/// What now is for is `reach::Clock`'s, the one place that says it. A rule
/// on the clock tells; it never makes a task (repeating tasks do), and
/// do-not-disturb stays the matter of every device at once (preset C.7).
const CLOCK: TypeDecl = TypeDecl {
    id: "clock",
    feature: None,
    group: "moments",
    phase: 6,
    read: Some(super::moments::clock_here),
    happened: Some(super::moments::clock_happened),
    yours: true,
    events: &[event("moment-begins", 6), event("day-comes", 6), event("moment-ends", NEEDS)],
    fields: &[
        FieldDecl { id: "moment", tests: CHOICE_TESTS, choices: MOMENTS, open: false, proof: false, phase: 6 },
        later("weekday", DAY_TESTS, 6),
        later("hour", HOUR_TESTS, 6),
    ],
    actions: &[],
};

/// One of your places, or elsewhere (`whereabouts`, `wiring::moments`): you
/// arrive there, you leave it, as your devices see it or as you say it. A
/// rule on it tells; it makes no task and is nothing to tie, as the clock.
const PLACE: TypeDecl = TypeDecl {
    id: "place",
    feature: None,
    group: "moments",
    phase: WHERE,
    read: Some(super::moments::places_here),
    happened: Some(super::moments::place_happened),
    yours: true,
    events: &[event("you-arrive", WHERE), event("you-leave", WHERE)],
    fields: &[later("place", SAME_PLACE, WHERE)],
    actions: &[],
};

/// A text of one of your phones (`texts::Text`, `wiring::moments`): it
/// arrives, it is sent. Who it is with reads as a call's, from a whole
/// number only: a name or a short code reads as nobody. No action of its
/// own: sending is the phone's and yours.
const TEXT: TypeDecl = TypeDecl {
    id: "text",
    feature: None,
    group: "sent",
    phase: 6,
    read: Some(super::moments::texts_here),
    happened: Some(super::moments::text_happened),
    yours: false,
    events: &[event("arrives", 6), event("is-sent", 6)],
    fields: &[
        later("card", &[test("exists", Value::None), test("missing", Value::None), test("is", Value::Contact)], 6),
        later("number", SAME_TEXT, 6),
        FieldDecl { id: "circle", tests: CHOICE_TESTS, choices: CIRCLES, open: false, proof: false, phase: 6 },
        later("words", BODY_TESTS, 6),
        later("picture", PRESENT, 6),
        // The SIM it came by or left from, by its number on the phone.
        later("sim", SAME_TEXT, 6),
        later("phone", SAME_TEXT, 6),
        later("date", DATE_TESTS, 6),
        later("weekday", DAY_TESTS, 6),
        later("hour", HOUR_TESTS, 6),
    ],
    actions: &[],
};

/// Which a bookmark is: a page of the web, a file kept.
pub const BOOKMARK_KINDS: &[Choice] = &[Choice { id: "page", phase: 6 }, Choice { id: "file", phase: 6 }];

/// A bookmark of your store (`bookmarks::Bookmark`, `wiring::moments`):
/// added, changed, removed. A rule gives it a category, files it in one of
/// your folders while it is in none, ties it; never removes nor captures it.
const BOOKMARK: TypeDecl = TypeDecl {
    id: "bookmark",
    feature: None,
    group: "kept",
    phase: 6,
    read: Some(super::moments::bookmarks_here),
    happened: Some(super::moments::bookmark_happened),
    yours: true,
    events: &[event("is-made", 6), event("changes", 6), event("is-deleted", 6)],
    fields: &[
        later("title", WORDS, 6),
        later("folder", SAME_TEXT, 6),
        later("category", SAME_TEXT, 6),
        // The domain of its address, or its file's name.
        later("domain", CONTAINS, 6),
        FieldDecl { id: "kind", tests: CHOICE_TESTS, choices: BOOKMARK_KINDS, open: false, proof: false, phase: 6 },
        later("project", &[test("is", Value::Project), test("is-not", Value::Project), test("exists", Value::None), test("missing", Value::None)], 6),
    ],
    actions: &[
        ActionDecl {
            id: "give-category",
            group: "self",
            params: &[param("category", Value::Text, true)],
            writes: Writes::Bookmark,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-no-bookmarks", "rules-refused-bookmark-gone", "rules-refused-write"],
            phase: 6,
            run: Some(super::moments::run_category),
            back: Some(super::moments::back_category),
            records: &["bookmark-category"],
        },
        ActionDecl {
            id: "file-in-folder",
            group: "self",
            params: &[param("folder", Value::Text, true)],
            writes: Writes::Bookmark,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-no-bookmarks", "rules-refused-bookmark-gone", "rules-refused-no-folder", "rules-refused-write"],
            phase: 6,
            run: Some(super::moments::run_folder),
            back: Some(super::moments::back_folder),
            records: &["bookmark-folder"],
        },
    ],
};

/// What a project is: work for a client, or a matter of your own.
pub const PROJECT_TYPES: &[Choice] = &[Choice { id: "for-a-client", phase: 6 }, Choice { id: "your-own", phase: 6 }];

/// Where a project stands (`projects::Project::status`).
pub const PROJECT_STATES: &[Choice] = &[Choice { id: "open", phase: 6 }, Choice { id: "waiting", phase: 6 }, Choice { id: "closed", phase: 6 }];

/// A project (`projects::Project`, `wiring::moments`): made, its state
/// changes. "Tie it to…" ties anything to one; a rule never removes a
/// project, nor changes its routes, its models or what agents may read.
const PROJECT: TypeDecl = TypeDecl {
    id: "project",
    feature: None,
    group: "kept",
    phase: 6,
    read: Some(super::moments::projects_here),
    happened: Some(super::moments::project_happened),
    yours: true,
    events: &[event("is-made", 6), event("state-changes", 6)],
    fields: &[
        FieldDecl { id: "type", tests: CHOICE_TESTS, choices: PROJECT_TYPES, open: false, proof: false, phase: 6 },
        later("client", CONTAINS, 6),
        FieldDecl { id: "area", tests: CHOICE_TESTS, choices: AREAS, open: false, proof: false, phase: 6 },
        FieldDecl { id: "state", tests: CHOICE_TESTS, choices: PROJECT_STATES, open: false, proof: false, phase: 6 },
    ],
    actions: &[
        // The page made for whoever helps left (preset G.6): it waits for the answer (phase 36).
        ActionDecl {
            id: "set-waiting",
            group: "self",
            params: &[],
            writes: Writes::Project,
            undo: true,
            once: "rules-once-record",
            refuses: &["rules-refused-no-project", "rules-refused-project-closed", "rules-refused-write"],
            phase: HANDED_OVER,
            run: Some(super::handed::run_project_waits),
            back: Some(super::handed::back_project_waits),
            records: &["project-waits"],
        },
    ],
};

/// Which way a call went: theirs ("in"), yours ("out").
pub const WAYS: &[Choice] = &[Choice { id: "in", phase: 1 }, Choice { id: "out", phase: 1 }];

/// Whether a call was answered.
pub const ANSWERED: &[Choice] = &[Choice { id: "yes", phase: 1 }, Choice { id: "no", phase: 1 }];

/// A call of one of your phones (`calls::Object`, `wiring::call`): read
/// from the phone's history once the call ended, except `rings`, the moment
/// the phone's screening decides (Java's, within milliseconds: `decline` is
/// that screening's, never the engine's). Its rules run on the phone that
/// had the call (`wiring::call`), which raises its events from the phone's history.
const CALL: TypeDecl = TypeDecl {
    id: "call",
    feature: None,
    group: "sent",
    phase: 1,
    read: None,
    happened: None,
    yours: false,
    // `rings` is the screening's moment alone (`offered`); `comes-in`: any call of theirs, once
    // it ended; `voicemail`: a voicemail left, as the phone's history says it. `ends` comes later.
    events: &[event("rings", 1), event("comes-in", 2), event("is-missed", 1), event("is-answered", 1), event("voicemail", 2), event("ends", 6)],
    fields: &[
        // Their card, when your address books have the number: "someone you know".
        field("card", &[test("exists", Value::None), test("missing", Value::None), test("is", Value::Contact)], false),
        field("number", &[test("is", Value::Text), test("is-not", Value::Text)], false),
        FieldDecl { id: "circle", tests: CHOICE_TESTS, choices: CIRCLES, open: false, proof: false, phase: 1 },
        FieldDecl { id: "way", tests: CHOICE_TESTS, choices: WAYS, open: false, proof: false, phase: 1 },
        FieldDecl { id: "answered", tests: CHOICE_TESTS, choices: ANSWERED, open: false, proof: false, phase: 1 },
        // How long it lasted once answered, in seconds.
        field("length", &[test("above", Value::Number), test("below", Value::Number)], false),
        field("date", &[test("after", Value::Date), test("before", Value::Date), test("between", Value::Date)], false),
        field("weekday", &[test("is", Value::Days), test("is-not", Value::Days)], false),
        field("hour", &[test("after", Value::Time), test("before", Value::Time), test("between", Value::Time)], false),
        // The phone, by the name you gave it or its system's.
        field("phone", &[test("is", Value::Text), test("is-not", Value::Text)], false),
    ],
    actions: &[ActionDecl { id: "decline", group: "self", params: &[], writes: Writes::Call, undo: false, once: "rules-once-screening", refuses: &[], phase: 1, run: None, back: None, records: &[] }],
};

/// What an action can follow: the "when"s whose object it acts on, each
/// `"<type>"` or `"<type>/<event>"`; anything offered as a "when", when none
/// is said. A message's actions follow a message; the task to call them back
/// follows a missed call (its line says "Missed call at …"), marking a task
/// done anything but a missed call, a ringing or a call nobody answered; an
/// action on a note or a card, that note or card; declining a call, the
/// moment it rings; a paper kept, a letter (its scan) or a file a site
/// offers; whom a paper is for, that paper; a letter's project, that letter.
/// A notice follows anything; a task from a model, "Tie it to…" and the
/// actions on a task or an appointment (the object itself, or the ones tied
/// to it) anything but the clock (`NOT_THE_CLOCK`): a rule on the clock
/// tells, it never makes a task (repeating tasks do), and the clock is
/// nothing to tie.
pub fn after(then_kind: &str, action: &str) -> &'static [&'static str] {
    match (then_kind, action) {
        ("task", "call-back") => &["call/is-missed", "call/voicemail"],
        ("task", "mark-done") => &["call/is-answered", "message", "task", "event", "note", "contact"],
        ("call", "decline") => &["call/rings"],
        // States kept on every device (`EVERYWHERE`): a series' pauses each day, do-not-disturb while a moment lasts.
        ("event", "pause") => &["clock/day-comes"],
        ("none", "do-not-disturb") => &["clock/moment-begins"],
        ("none", "follow") => &["clock/moment-ends"],
        ("none", "keep-spacing") => &["clock/moment-begins"],
        ("none", "lighten-day" | "start-day" | "say-short-night") => &["clock/moment-ends"],
        ("message", "keep-attachments" | "tie-to-site" | "join-code" | "tie-to-sent" | "mark-asks") => &["message/arrives"],
        // What is done on the server at each fetch: to what arrives in an inbox.
        ("message", action) if AT_FETCH_ACTIONS.contains(&action) => &["message/arrives"],
        ("message", _) => &["message"],
        ("note", _) => &["note"],
        // A public service's card, after the task or the appointment that names it (presets H.2, H.3).
        ("contact", "office-card") => &["task/names-office", "event/names-office"],
        ("contact", _) => &["contact"],
        // A letter's scan or a site's file kept as a paper; whom a paper is for, after the paper.
        ("paper", "keep") => &["letter", "site/offers-file"],
        ("paper", _) => &["paper"],
        // A letter dealt with, after the task made for it is done (preset G.4).
        ("letter", "mark-done") => &["task/is-done"],
        // A letter you wrote, after the message that carried it (preset G.5); its project, after it (preset G.6).
        ("letter", "mark-sent") => &["message/is-sent"],
        ("project", "set-waiting") => &["letter/is-sent"],
        ("letter", _) => &["letter"],
        // A movement said the same as one planned, placed in a budget; a contract from a recurring payment.
        ("movement", "same" | "place") | ("contract", "make-from-payment") => &["movement"],
        // What a finished task used, what a task to resupply brought; the task to resupply.
        ("supply", "take-out" | "came-in") => &["task/is-done"],
        ("supply", "resupply") => &["supply/runs-low"],
        // What prepared an appointment, set aside once it is over (phase 12).
        ("task", "set-aside-preparation") => &["event/is-over"],
        // What prepares it, cancelled and back with it (phase 28).
        ("task", "cancel-preparation") => &["event/is-cancelled"],
        ("task", "restore-preparation") => &["event/is-restored"],
        // What prepares an appointment cannot wait, while it is tied to it (phase 29).
        ("task", "mark-firm") => &["task/is-tied"],
        ("task", "unmark-firm") => &["task/is-untied"],
        // The step that follows a step done, while its short wait runs (phase 32).
        ("task", "wait-in-background") => &["task/is-done"],
        // The minutes of a journey, kept for its two places (phase 30).
        ("event", "keep-journey-time") => &["event/journey-planned"],
        // A task that now follows a card with hours, ticked to follow them (preset H.5).
        ("task", "follow-hours") => &["task/follows-hours"],
        // The list to bring follows what the things need and what people have (phase 21).
        ("task", "write-bring-list") => &["event/needs-change", "task/needs-change", "task/held-changes"],
        // The words of the places pointing to a card, after its address changed (preset H.6).
        ("task", "renew-place-text") => &["contact/address-changes"],
        // A task's time blocks ended once it is done or set aside (phase 12).
        ("event", "end") => &["task/is-done", "task/is-set-aside"],
        // Times proposed for an appointment, after what happens to it (shared availability §8).
        ("event", "propose-times") => &["event"],
        // What waited for a turn skipped, and what it waited for (phase 13).
        ("task", "skip-waiting-turns" | "free-waited-turn") => &["task/turn-skipped"],
        // A bookmark's category and folder, after the bookmark.
        ("bookmark", _) => &["bookmark"],
        // An external invoice tied by proof, after it arrives or changes at its service.
        ("external-invoice", _) => &["external-invoice"],
        ("task" | "event", _) | ("none", "tie") => NOT_THE_CLOCK,
        // What there is to pay for a task or an event, planned and followed (phase 34).
        ("movement", "follow-pay") => &["task/pay-changes", "event/pay-changes"],
        // A planned movement: never each working day, nor labelled with a text's sender (review of rules-3-4, B5).
        ("movement", "plan") => &["message", "task", "event", "note", "contact", "movement", "supply", "call", "paper", "letter", "contract", "invoice", "bookmark", "project", "site"],
        _ => &[],
    }
}

/// Whether the editor offers `event` of `kind` as a rule's "when": a call's
/// ring is the phone's screening's moment, decided before it rings, never a
/// rule's (`by_engine`).
pub fn offered(kind: &str, event: &str) -> bool {
    !(kind == "call" && event == "rings")
}

/// Whether a Sioul of phase 1 (from 25 November 2026) ran this pair: a
/// message's arrival with a message's action, a task from a model or a
/// notice; the call-back task after a missed call, its closing after a call
/// in which you spoke. A rule of any other pair needs phase 2 at least
/// (`store::Rule::needed`), even when its parts were declared in phase 1.
pub fn phase_one(when_kind: &str, event: &str, then_kind: &str, action: &str) -> bool {
    matches!(
        (when_kind, event, then_kind, action),
        ("message", "arrives", "message", _) | ("message", "arrives", "task", "make") | ("message", "arrives", "none", "tell")
            | ("call", "is-missed", "task", "call-back") | ("call", "is-answered", "task", "mark-done") | ("call", "rings", "call", "decline")
    )
}

/// Whether a Sioul of phase 2 ran this pair: phase 1's; a notice or a task
/// from a model after a message, a call, a task or an appointment; the task a
/// sent message was for, done; the message actions of phase 2. A pair named
/// first in phase 3 (a task marked done after a message that arrived, an
/// action after a note) needs phase 3 (`store::Rule::needed`).
pub fn phase_two(when_kind: &str, event: &str, then_kind: &str, action: &str) -> bool {
    let things = matches!(when_kind, "message" | "task" | "event") || (when_kind == "call" && event != "rings");
    phase_one(when_kind, event, then_kind, action)
        || (things && matches!((then_kind, action), ("task", "make") | ("none", "tell")))
        || (when_kind == "message" && then_kind == "message")
        || matches!((when_kind, event, then_kind, action), ("message", "is-sent", "task", "mark-done") | ("call", "voicemail", "task", "call-back"))
}

/// Every type something happens to but the clock (`after`).
pub const NOT_THE_CLOCK: &[&str] = &["message", "task", "event", "note", "contact", "movement", "supply", "call", "text", "paper", "letter", "contract", "invoice", "bookmark", "project", "site"];

/// Whether the action `then_kind`/`action` can follow `when_kind`/`event`
/// (`after`): a type named alone, at any of its events offered as a "when".
pub fn follows(when_kind: &str, event: &str, then_kind: &str, action: &str) -> bool {
    let list = after(then_kind, action);
    if list.is_empty() {
        return offered(when_kind, event) && of(when_kind).is_some_and(|t| !t.events.is_empty());
    }
    list.iter().any(|a| (*a == when_kind && offered(when_kind, event)) || a.split_once('/').is_some_and(|(k, e)| k == when_kind && e == event))
}

/// Whether the engine does the action for a rule: declining a call is the
/// phone's screening's alone, which decides before the phone rings, from
/// what each phone's calls say (Settings ▸ Devices ▸ the phone's card ▸
/// Calls); applying a guest's reply, and reading a letter (the OCR), are
/// their presets' own modules': declared, read in the presets, never one of
/// your rules'. Nor a state kept on every device at once (`everywhere`):
/// do-not-disturb and a series' pauses are their modules' to keep.
pub fn by_engine(then_kind: &str, action: &str) -> bool {
    !matches!((then_kind, action), ("call", "decline") | ("event", "apply-reply") | ("letter", "read") | ("movement", "join")) && !everywhere(then_kind, action)
}

/// Whether a rule about `kind` needs a condition: for what others send you
/// (mail, calls), always, since "any message" would touch hundreds; for
/// what you keep yourself, its event is enough to hook on (the word of 4
/// December 2026, B68: every object declares its events "so rules always
/// have a condition to hook on").
pub fn needs_condition(kind: &str) -> bool {
    of(kind).is_none_or(|t| !t.yours)
}

/// Whether a rule about `kind` that does `then_kind`/`action` may have no
/// condition all the same (decision 6 of 11 December 2026): one that only
/// tells, about a letter, a text or a site ("tell me of every new letter").
/// A notice writes nothing, so the condition protected nothing there; mail
/// and calls keep needing one (new mail has its own notice, a call's is the
/// phone's). Such a rule needs `TELLS_ALONE`, so that an older Sioul keeps it
/// as written and never runs it.
pub fn tells_alone(kind: &str, then_kind: &str, action: &str) -> bool {
    matches!(kind, "letter" | "text" | "site") && (then_kind, action) == ("none", "tell")
}

/// The phase a rule that tells without a condition needs (`tells_alone`).
pub const TELLS_ALONE: u8 = 9;

/// The phase a rule that closes the task its event names needs (`on_itself`):
/// an older Sioul would close the tasks tied to it instead.
pub const ITSELF: u8 = FOLLOWING;

/// Whether a rule's action is done to the very task its event names (phase
/// 11): a task's last step done, that task marked done (`engine::mark_done`).
pub fn on_itself(when_kind: &str, event: &str, then_kind: &str, action: &str) -> bool {
    matches!((when_kind, event, then_kind, action), ("task", "last-step-done" | "meal-starts", "task", "mark-done"))
}

/// Whether a rule acts again each time its event happens again to the same
/// object, rather than once per object (`dispatch::once_object`): what keeps
/// a state in step with another, where a second real change must be followed
/// too (review of bindings-1, H2). A task's time blocks freed each time it is
/// done or set aside (`event/end`); a bigger task closed each time its last
/// step is done (`on_itself`); what follows an appointment each time it moves
/// (`task/set-date` with its `day`); what prepares an appointment cancelled,
/// and back, each time it is. Each such act is named by the moment of
/// the change, the same on every device: a completion, a file's own stamp.
pub fn each_time(when_kind: &str, event: &str, then_kind: &str, action: &str, with_day: bool) -> bool {
    matches!((then_kind, action), ("event", "end") | ("task", "cancel-preparation" | "restore-preparation")) || on_itself(when_kind, event, then_kind, action) || (then_kind == "task" && action == "set-date" && with_day)
}

/// The phase of the acts that follow a task or an appointment, which moved
/// into the engine from the window's re-plan (`SINCE_PHASE_FOLLOWING`): the
/// one number to change if the branches land in another order (13 is
/// the turns' (`TURNS`), 11 the letter's preset). `ITSELF`, `MOVED_PHASES`
/// and `moved_in` follow it; the state file is `rules/presets-since-<it>`.
pub const FOLLOWING: u8 = 12;

/// The phase of a turn skipped and its two presets (TODO 15m): the event
/// `task/turn-skipped`, the actions `skip-waiting-turns` and
/// `free-waited-turn`, the presets `turn-skipped-skips-waiters` and
/// `turn-skipped-frees-first`. The one number to change if the branches land
/// in another order (13 was Pennylane's, which had not landed when this one
/// was made: whichever lands second takes the next).
pub const TURNS: u8 = 13;

/// The phase of « Avant chaque fois » (TODO 15at.6, the bins' design): the
/// event `event/time-comes` and the action `task/call-template`. The one
/// number to change if the branches land in another order (whichever lands
/// second takes the next).
pub const EACH_TIME: u8 = 17;

/// Phase 18 (23 December 2026, places §7): a task that follows a card with
/// hours ticked « Seulement quand c'est ouvert » by a preset, no longer in
/// code (the event `task/follows-hours`, the action `task/follow-hours`,
/// preset H.5 `place-hours-followed`).
pub const PLACES: u8 = 18;

/// Phase 19 (23 December 2026, journeys J6): what a rule reads of a journey
/// (an event's fields `serves` and `journey-way`) and the action
/// `event/add-journey`; a Sioul of phase 18 keeps such a rule and never runs it.
pub const JOURNEYS: u8 = 19;

/// Phase 20 (23 December 2026, chores-routines R3): what waits of a routine
/// that adds up, a task's field `waiting` (minutes); a Sioul of phase 19
/// keeps such a rule and never runs it.
pub const ROUTINES: u8 = 20;

/// Phase 21 (23 December 2026, shared supplies B5): what an event or a task
/// needs changes (`needs-change`), what people said they have in a task
/// changes (`task/held-changes`), and the action `task/write-bring-list` on
/// « the tasks before this », with presets B.13 to B.15
/// (`bring-list-follows*`); a Sioul of phase 20 keeps such a rule and never runs it.
pub const SUPPLIES: u8 = 21;

/// Phase 22 (23 December 2026, shared availability §8): the action
/// `event/propose-times`, « Proposer des moments »; a Sioul of phase 21 keeps
/// such a rule and never runs it. No preset ships with it.
pub const TOGETHER: u8 = 22;

/// Phase 23 (23 December 2026, health in the plan): a moment of the day
/// ends (`clock/moment-ends`), and where the day's meals and naps fall
/// follows what was said: the first meal after waking, a nap after the meal
/// before it, meals keeping their spacing (presets J.1 to J.3, `needs::chain_on`).
/// Worked out on every device alike, never written; a Sioul of phase 22 keeps
/// these rules and never runs them.
pub const NEEDS: u8 = 23;

/// Phase 24 (27 December 2026, TODO 15w): a task's timer starts
/// (`task/timer-starts`) and a task's status is set (`task/set-status`);
/// Start no longer moves a task to do among those started in code, a preset
/// does (B.16 `timer-marks-started`, on until you turn it off), from the
/// moment this device first ran phase 24 (`SINCE_PHASE_TIMER`). A Sioul of
/// phase 23 keeps such a rule and never runs it, and still moves the task
/// at its own Start, with the same status written.
pub const TIMER: u8 = 24;

/// Phase 25 (28 December 2026, R9, TODO 15at.11): a task tied « Avant » a
/// meal has that meal begin (`task/meal-starts`: « Je mange », said in the
/// window, by an agent or on the phone, read from the days' file at the next
/// pass), and the field « it is under way » (`started`); the preset B.17
/// `cooking-done-when-meal-starts` ends a cooking under way when its meal
/// begins. A meal is a thing rules read, never one they write: no type of
/// the catalogue is a meal. A Sioul of phase 24 keeps such a rule and never
/// runs it.
pub const COOKING: u8 = 25;

/// Phase 26 (28 December 2026, the watch and the day): when the night ends,
/// the morning's reading of a watch (`readings`, brought by an extension)
/// lowers the day by the watch maker's zones, haze or fog, once a morning,
/// never after the person's own choice (`none/lighten-day`, preset J.4
/// `reading-lightens-day`, `readings::weigh`). A Sioul of phase 25 keeps
/// such a rule and never runs it.
pub const READINGS: u8 = 26;

/// Phase 27 (30 December 2026, the measured night): when the night ends and
/// the person said nothing of it, the day starts at the waking a watch
/// measured (`none/start-day`, preset J.5 `reading-starts-day`,
/// `readings::start_day`), and a short night is said on the Tasks page with
/// an offer to keep less for the day (`none/say-short-night`, preset J.6
/// `short-night-said`, `readings::short_night`). A Sioul of phase 26 keeps
/// such rules and never runs them.
pub const MEASURED_NIGHT: u8 = 27;

/// Phase 28 (30 December 2026, TODO 15aw): what prepares an appointment is
/// cancelled with it (`event/is-cancelled` → `task/cancel-preparation`, preset
/// D.8 `preparation-cancelled`, `pairs::cancelling`), and open again once it
/// stands again (`event/is-restored` → `task/restore-preparation`, preset D.9
/// `preparation-back`, `pairs::given_back_where`). A Sioul of phase 27 keeps
/// such rules and never runs them.
pub const CANCELLED: u8 = 28;

/// Phase 29 (30 December 2026, the tasks' model §5.4): a task tied « Avant »
/// an appointment (`task/is-tied`) is marked « Non négociable »
/// (`task/mark-firm`, preset D.10 `preparation-firm`, `pairs::made_firm`), and
/// the mark the rule set goes with the tie (`task/is-untied` →
/// `task/unmark-firm`, preset D.11 `preparation-unfirm`,
/// `pairs::firm_given_up`). A Sioul of phase 28 keeps such rules and never
/// runs them; it reads the mark as its own. The one number to change if the
/// branches land in another order.
pub const PREPARED: u8 = 29;

/// Phase 30 (30 December 2026, the itinerary's phase 3): a journey planned, or
/// planned for another time or another way (`event/journey-planned`, by its
/// memo `objects::PLANNED`), gives its minutes to the two places it joins
/// (`event/keep-journey-time`, preset D.12 `journey-times-kept`,
/// `ways::Ways::learn`): the plan then reads them in place of its rough time.
/// A Sioul of phase 29 keeps such a rule and never runs it. The one number to
/// change if the branches land in another order.
pub const JOURNEY_TIMES: u8 = 30;

/// Phase 31 (30 December 2026, the custody planner's phase 3): when a turn of
/// a rotation comes, a week ahead (`event/time-comes`), and the turn before it
/// is another holder's, its bag is called as a task tied to it
/// (`task/hand-over`): marked as something someone depends on, given to the
/// holder who releases, between their turn's end and the next one's start. A
/// Sioul of phase 30 keeps such a rule and never runs it.
pub const HANDOVERS: u8 = 31;

/// Phase 32 (30 December 2026, the tasks' model §4.3): a step done, the next
/// one waits in the background when its wait is under three hours
/// (`task/wait-in-background`, preset C.15 `short-wait-in-background`,
/// `background::wait_in`). A Sioul of phase 31 keeps such a rule and never
/// runs it; it reads the task in the background as one put there by hand.
pub const SHORT_WAITS: u8 = 32;

/// Phase 33 (30 December 2026, « À payer », `pay`): a task and an event give
/// a rule what there is to pay for them (`amount`, `cash`), so that it plans
/// it in a budget on their own day (`movement/plan`). A Sioul of phase 32
/// keeps such a rule and never runs it.
pub const TO_PAY: u8 = 33;

/// Phase 34 (30 December 2026, « À payer » in the budgets): what there is to
/// pay for a task or an event, or its day, changes (`pay-changes`, by their
/// memo `objects::PAY`), and the line planned for it in its project's budget
/// follows (`movement/follow-pay`, presets F.12 `pay-planned` and F.13
/// `pay-planned-event`, `money::run_follow_pay`). A Sioul of phase 33 keeps
/// such rules and never runs them.
pub const PAY_FOLLOWED: u8 = 34;

/// The presets of phase 34: what a task, and what an event, asks to pay
/// planned in its project's budget.
pub const PAY_PLANNED: &str = "pay-planned";
pub const PAY_PLANNED_EVENT: &str = "pay-planned-event";

/// Phase 35 (30 December 2026, the written kit): a rule asks whether a task
/// or an event involves someone (`contact` « exists »), and Sioul's own model
/// `CONFIRM_MODEL` makes a task to write to them (preset B.18
/// `CALL_CONFIRMED`, off until said); a rule calls Sioul's own template
/// `WRITE_BEFORE` too (D.13 `WRITTEN_BEFORE`, off until said). A Sioul of phase 34 keeps such rules and
/// never runs them.
pub const CONFIRMED: u8 = 35;

/// Phase 36 (30 December 2026, a project handed over): a message carried a
/// letter you wrote (`for-letter`), which is marked sent (`letter/mark-sent`,
/// preset G.5 `LETTER_LEFT`); a letter you wrote is sent (`letter/is-sent`),
/// it is a page handed over (`handed-over`), its project waits for the answer
/// (`project/set-waiting`, preset G.6 `PAGE_LEFT`). `handed`. A Sioul of
/// phase 35 keeps such rules and never runs them.
pub const HANDED_OVER: u8 = 36;

/// Phase 37 (31 December 2026, a refused payment followed): a task made from
/// a message joins the one still open for its sender (`task/make` ·
/// `one-per-sender`, on the preset F.8); a message's sender has such a task
/// for a refused payment (`refused-payment`), which the next payment that
/// goes through marks done (`task/mark-done` · `refused-payment`, preset F.14
/// `PAYMENT_THROUGH`). A Sioul of phase 36 keeps such rules and never runs them.
pub const PAID_AFTER: u8 = 37;

/// Phase 38: where the person is (`whereabouts`). A type of its own, `place`,
/// one object per place of theirs and one for elsewhere: they arrive, they
/// leave. And a task's field `done-at`: the places it can be done at. No
/// preset uses them. The window leaves both out of what it offers until a
/// place has a sign a device can recognise (`Place::has_sign`). A Sioul of
/// phase 37 keeps such rules and never runs them.
pub const WHERE: u8 = 38;

/// Phase 39: an appointment of a client is over and no record is written on
/// it (`objects::SESSION`, `clients::view::unwritten_here`), told by the
/// preset D.14 `SESSION_TO_WRITE`, on unless said: it is there only once the
/// person made a kind of record that appointments make. Once for each time of
/// a repeating one, never for what was over before this device looked for it
/// (`engine::sessions_since`). A Sioul of phase 38 keeps such rules and never runs them.
pub const SESSIONS: u8 = 39;

/// The preset of phase 39, in its own words: neither the client nor the
/// appointment's title is in its notice (`engine::tell`).
pub const SESSION_TO_WRITE: &str = "session-to-write";

/// The preset that makes a task from a refused payment, and the one of phase 37 that closes it.
pub const PAYMENT_REFUSED: &str = "payment-refused-task";
pub const PAYMENT_THROUGH: &str = "payment-through-closes-task";

/// The presets of phase 36.
pub const LETTER_LEFT: &str = "mailed-letter-sent";
pub const PAGE_LEFT: &str = "page-sent-project-waits";

/// The preset of phase 35: a call done makes a task to confirm it in writing.
pub const CALL_CONFIRMED: &str = "call-done-confirm-task";

/// The other one: an appointment with a public service makes, a week ahead, a
/// task to write to it first (preset D.13, off until said).
pub const WRITTEN_BEFORE: &str = "write-before-appointment";

/// The template that preset names: Sioul's own, a task to write to whom the
/// appointment is with (`eachtime::own_template`), in nobody's list of tasks.
pub const WRITE_BEFORE: &str = "sioul:write-before-appointment";

/// The phase a rule that plans a movement by proposing it needs (`proposes`):
/// a Sioul of phase 9 would plan its line without asking.
pub const PROPOSES: u8 = 10;

/// A rule that plans a movement only as a proposal, as a budget's mail rule
/// always did: the line waits among the budgets' money mail for you to add
/// it, with its budget, its way, its amount, its label and its preset; the
/// engine writes nothing (`money::run_plan`).
pub fn proposes(then_kind: &str, action: &str, with: &std::collections::BTreeMap<String, crate::wiring::store::Param>) -> bool {
    (then_kind, action) == ("movement", "plan") && matches!(with.get("propose"), Some(crate::wiring::store::Param::Flag(true)))
}

/// Sioul itself: the actions that belong to no object.
const SIOUL: TypeDecl = TypeDecl {
    id: "none",
    feature: None,
    group: "",
    phase: 1,
    read: None,
    happened: None,
    yours: false,
    events: &[],
    fields: &[],
    actions: &[
        ActionDecl {
            id: "tell",
            group: "tell",
            params: &[ParamDecl { id: "level", value: Value::Level, required: false, fixed: true, from: &[] }, param("words", Value::Text, false)],
            writes: Writes::Notice,
            undo: false,
            once: "rules-once-tell",
            refuses: &[],
            phase: 1,
            run: Some(super::dispatch::run_tell),
            back: None,
            records: &[],
        },
        // "Tie it to…": the object that triggered the rule tied to a project or a card, named or found
        // from it (its project, its sender's card, its contact). A note's tie goes into its front matter.
        ActionDecl {
            id: "tie",
            group: "tie",
            params: &[ParamDecl { id: "project", value: Value::Project, required: false, fixed: true, from: &["project"] }, ParamDecl { id: "contact", value: Value::Contact, required: false, fixed: true, from: &["card", "contact"] }],
            writes: Writes::Tie,
            undo: true,
            once: "rules-once-tie",
            refuses: &["rules-refused-no-target", "rules-refused-no-note"],
            phase: 3,
            run: Some(super::kept::run_tie),
            back: Some(super::kept::back_tie),
            records: &["tied", "note-tie"],
        },
        // Do-not-disturb, on every device at once while its reason lasts (`crate::everywhere`): a press
        // of the switch made after the reason began stands until the reason ends (presets C.7).
        ActionDecl { id: "do-not-disturb", group: "tell", writes: Writes::Mode, undo: false, once: EVERYWHERE, phase: 8, ..LATER },
        // Where the day's meals and naps fall, worked out alike on every device (`needs::chain_on`),
        // never written: the day's file keeps only what was said (phase 23).
        ActionDecl { id: "follow", group: "self", writes: Writes::Mode, undo: false, once: EVERYWHERE, phase: NEEDS, ..LATER },
        ActionDecl { id: "keep-spacing", group: "self", writes: Writes::Mode, undo: false, once: EVERYWHERE, phase: NEEDS, ..LATER },
        // The day's weather lowered by the morning's reading of a watch, once, on every device alike
        // (`readings::weigh`, the day's file `today.toml`); undone by the person's tap on the weather.
        ActionDecl { id: "lighten-day", group: "self", writes: Writes::Mode, undo: false, once: EVERYWHERE, phase: READINGS, ..LATER },
        // The night a watch measured, for a night nobody said (`readings::start_day`, `readings::short_night`).
        ActionDecl { id: "start-day", group: "self", writes: Writes::Mode, undo: false, once: EVERYWHERE, phase: MEASURED_NIGHT, ..LATER },
        ActionDecl { id: "say-short-night", group: "self", writes: Writes::Mode, undo: false, once: EVERYWHERE, phase: MEASURED_NIGHT, ..LATER },
    ],
};

/// The groups the editor lists the types under, in its order: what others
/// send you, what you keep, money, the moments. A type names its own
/// (`TypeDecl::group`): a new type appears under its group by declaring itself.
pub const GROUPS: &[&str] = &["sent", "kept", "money", "moments"];

/// The groups of "What should Sioul do?", in the editor's order: to this
/// object itself, make something from it, tie it to something, tell you.
pub const ACTION_GROUPS: &[&str] = &["self", "make", "tie", "tell"];

/// The declaration of the action whose acts are recorded under `act`
/// (`ActionDecl::records`).
pub fn recording(act: &str) -> Option<&'static ActionDecl> {
    TYPES.iter().flat_map(|t| t.actions.iter()).find(|a| a.records.contains(&act))
}

/// Every type, in the order the editor offers them.
pub const TYPES: &[TypeDecl] = &[MESSAGE, TASK, EVENT, NOTE, CONTACT, MOVEMENT, SUPPLY, CALL, TEXT, PAPER, LETTER, CONTRACT, INVOICE, EXTERNAL_INVOICE, BOOKMARK, PROJECT, SITE, CLOCK, PLACE, SIOUL];

/// The type a parameter taken from the trigger names when it is no field
/// of a condition: an appointment's day (`start`, phase 12), else a message's.
fn from_of(from: &str) -> &'static str {
    match from {
        "start" => "event",
        _ => "message",
    }
}

/// A type by its id.
pub fn of(id: &str) -> Option<&'static TypeDecl> {
    TYPES.iter().find(|t| t.id == id)
}

/// Whether this Sioul runs what is declared with `phase`.
pub fn available(phase: u8) -> bool {
    phase <= PHASE
}

// ---------------------------------------------------------------- the catalogue

/// The declarations as the window reads them, in the person's words.
#[derive(Debug, Clone, Serialize)]
pub struct Catalogue {
    /// The store's format this Sioul writes (`store::FORMAT`).
    pub format: u32,
    /// The phase it runs.
    pub phase: u8,
    pub types: Vec<TypeOut>,
    /// The groups the types are listed under when asking what happens (`GROUPS`), named.
    pub groups: Vec<GroupOut>,
    /// The groups of "What should Sioul do?" (`ACTION_GROUPS`), named.
    pub action_groups: Vec<GroupOut>,
    /// The levels of `tell`.
    pub levels: Vec<ChoiceOut>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GroupOut {
    pub id: &'static str,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TypeOut {
    pub id: &'static str,
    /// The optional feature it belongs to (`TypeDecl::feature`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feature: Option<&'static str>,
    /// Its group (`TypeDecl::group`).
    pub group: &'static str,
    pub name: String,
    pub available: bool,
    pub phase: u8,
    pub events: Vec<Named>,
    pub fields: Vec<FieldOut>,
    pub actions: Vec<ActionOut>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Named {
    pub id: &'static str,
    pub name: String,
    pub available: bool,
    pub phase: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChoiceOut {
    pub id: &'static str,
    pub name: String,
    pub available: bool,
    pub phase: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct TestOut {
    pub id: &'static str,
    pub name: String,
    pub value: Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct FieldOut {
    pub id: &'static str,
    pub name: String,
    pub tests: Vec<TestOut>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<ChoiceOut>,
    pub open: bool,
    pub proof: bool,
    pub available: bool,
    pub phase: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct ParamOut {
    pub id: &'static str,
    pub name: String,
    pub value: Value,
    pub required: bool,
    pub fixed: bool,
    /// The fields of the triggering object it may be taken from, with their names.
    pub from: Vec<Named>,
    /// The values a choice takes, when it is one of its own (a planned movement's way).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choices: Option<Vec<ChoiceOut>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ActionOut {
    pub id: &'static str,
    /// Its group (`ActionDecl::group`).
    pub group: &'static str,
    pub name: String,
    pub params: Vec<ParamOut>,
    pub writes: Writes,
    pub undo: bool,
    pub once: String,
    pub refuses: Vec<String>,
    pub available: bool,
    pub phase: u8,
    /// The "when"s it can follow (`after`): `"<type>"` or `"<type>/<event>"`; any when empty.
    pub after: Vec<&'static str>,
    /// Done in its own place, never by a rule of yours (`by_engine`): the editor never offers it.
    pub elsewhere: bool,
}

/// The name of a field of a type, in words ("its sender's domain").
pub fn field_name(tr: &Translator, kind: &str, field: &str) -> String {
    tr.text(&format!("rules-field-{kind}-{field}"), None)
}

/// The name of a test ("is", "has the words").
pub fn test_name(tr: &Translator, test: &str) -> String {
    tr.text(&format!("rules-test-{test}"), None)
}

/// The name of one of a field's choices ("a code", "safe").
pub fn choice_name(tr: &Translator, field: &str, choice: &str) -> String {
    tr.text(&format!("rules-choice-{field}-{choice}"), None)
}

/// The declarations, each named in the person's language.
pub fn catalogue(tr: &Translator) -> Catalogue {
    let types = TYPES
        .iter()
        .map(|t| TypeOut {
            id: t.id,
            feature: t.feature,
            group: t.group,
            name: tr.text(&format!("rules-type-{}", t.id), None),
            available: available(t.phase) || t.actions.iter().any(|a| available(a.phase)),
            phase: t.phase,
            events: t.events.iter().filter(|e| offered(t.id, e.id)).map(|e| Named { id: e.id, name: tr.text(&format!("rules-event-{}-{}", t.id, e.id), None), available: available(e.phase), phase: e.phase }).collect(),
            fields: t
                .fields
                .iter()
                .map(|f| FieldOut {
                    id: f.id,
                    name: field_name(tr, t.id, f.id),
                    tests: f.tests.iter().map(|x| TestOut { id: x.id, name: test_name(tr, x.id), value: x.value }).collect(),
                    choices: f.choices.iter().map(|c| ChoiceOut { id: c.id, name: choice_name(tr, f.id, c.id), available: available(c.phase), phase: c.phase }).collect(),
                    open: f.open,
                    proof: f.proof,
                    available: available(f.phase),
                    phase: f.phase,
                })
                .collect(),
            actions: t
                .actions
                .iter()
                .map(|a| ActionOut {
                    id: a.id,
                    group: a.group,
                    name: tr.text(&format!("rules-action-{}-{}", t.id, a.id), None),
                    params: a
                        .params
                        .iter()
                        .map(|p| ParamOut {
                            id: p.id,
                            name: tr.text(&format!("rules-param-{}", p.id), None),
                            value: p.value,
                            required: p.required,
                            fixed: p.fixed,
                            from: p.from.iter().map(|f| Named { id: f, name: field_name(tr, TYPES.iter().find(|t| t.field(f).is_some()).map_or_else(|| from_of(f), |t| t.id), f), available: true, phase: 1 }).collect(),
                            choices: param_choices(tr, p.id),
                        })
                        .collect(),
                    writes: a.writes,
                    undo: a.undo,
                    once: tr.text(a.once, None),
                    refuses: a.refuses.iter().map(|r| tr.text(r, None)).collect(),
                    available: available(a.phase) && forbidden(a.writes).is_none() && by_engine(t.id, a.id),
                    phase: a.phase,
                    after: after(t.id, a.id).to_vec(),
                    elsewhere: !by_engine(t.id, a.id),
                })
                .collect(),
        })
        .collect();
    let groups = GROUPS.iter().map(|g| GroupOut { id: g, name: tr.text(&format!("rules-group-{g}"), None) }).collect();
    let action_groups = ACTION_GROUPS.iter().map(|g| GroupOut { id: g, name: tr.text(&format!("rules-do-group-{g}"), None) }).collect();
    Catalogue { format: super::store::FORMAT, phase: PHASE, types, groups, action_groups, levels: LEVELS.iter().map(|c| ChoiceOut { id: c.id, name: tr.text(&format!("rules-level-{}", c.id), None), available: true, phase: c.phase }).collect() }
}

// ---------------------------------------------------------------- presets

/// A parameter of a preset that is a setting today, by its key in the configuration.
#[derive(Debug, Clone, Serialize)]
pub struct PresetParam {
    pub param: &'static str,
    pub key: &'static str,
}

/// What Sioul does by itself today, said as a rule (design, part 6, the
/// owner's word of 24 November: the existing behaviours are presets of the
/// wiring). Its rule has the shape of a stored one, as far as the
/// declarations can say it, so that the one sentence function says it; it
/// keeps running where and how it runs today (`runs`), and moves into the
/// engine in its `phase`. In phase 1 a change to a preset writes the setting
/// it has today (`setting`, `params`): one truth, nothing new.
#[derive(Debug, Clone, Serialize)]
pub struct Preset {
    /// Stable: a rule made from it remembers it (`store::Rule::preset`).
    pub id: &'static str,
    /// Which of Sioul's automatic acts it is, by a short reference ("A.12": mail, B tasks, C the clock, D events, E calls, F money, G papers and letters, H public services, I sites, J the day's meals and rest).
    pub entry: &'static str,
    /// Its rule, id `"preset:<id>"`, on as Sioul ships it.
    pub rule: super::store::Rule,
    /// The setting that turns it on or off today, by its key; none when nothing does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub setting: Option<&'static str>,
    /// Its parameters that are settings today.
    pub params: Vec<PresetParam>,
    /// "engine": the rules' engine runs it, its switch and its choices in
    /// on the Rules page (`[presets.<id>]`); "as-today": its own module runs
    /// it, the engine never does (among them `EVERYWHERE_PRESETS`, a state
    /// every device keeps alike, its module keeping it as the preset's switch
    /// says).
    pub runs: &'static str,
    /// The phase in which it moves into the engine; `NOT_PLANNED` for those that stay
    /// their module's (`RUN_ELSEWHERE`, the audit of 10 December 2026).
    pub phase: u8,
    /// A rule can start from it now ("Add a rule… ▸ start from a preset"):
    /// the engine runs what it says.
    pub offered: bool,
}

/// A preset as data: its rule's parts, by ids.
struct PresetDecl {
    id: &'static str,
    entry: &'static str,
    when: (&'static str, &'static str),
    conditions: &'static [(&'static str, &'static str, &'static [&'static str])],
    then: (&'static str, &'static str),
    /// Each parameter: a fixed value, or `"from:<field>"`.
    with: &'static [(&'static str, &'static str)],
    setting: Option<&'static str>,
    params: &'static [(&'static str, &'static str)],
    phase: u8,
}

const CODES: &[&str] = &["code", "password", "password-reset", "sign-in-link", "confirmation"];
const MONEY: &[&str] = &["payment-received", "payment-made", "order", "bill", "refund"];

/// Money received through a processor, told by its own proven message,
/// counts by itself as a line of the processor's account
/// (`movements::acts::count_processor_mails`; docs/accounting.md, "A
/// processor's message counts by itself"): on until you turn it off.
pub const PROCESSOR_MAIL_COUNTED: &str = "processor-mail-counted";

const fn preset(id: &'static str, entry: &'static str, when: (&'static str, &'static str), then: (&'static str, &'static str), phase: u8) -> PresetDecl {
    PresetDecl { id, entry, when, conditions: &[], then, with: &[], setting: None, params: &[], phase }
}

/// What Sioul does by itself, each automatic act of its modules: those a
/// message, a task or an event triggers first, then the others.
/// Left out, being no "when this happens, do that": the Porch's lanes and
/// circles (readings), the notices' model and the matrix (what reaches you
/// keeps its own place), the plan's reading of hours, health's records (a
/// medicine, a dose: health is never a rule's; the day's meals and naps
/// following what was said are three rows, J.1 to J.3), the sharing and the devices' dispatch, the
/// trainings, files handed by other applications, the extensions' refresh.
const PRESETS: &[PresetDecl] = &[
    PresetDecl { with: &[("project", "from:project")], ..preset("conversation-follows-project", "A.2", ("message", "arrives"), ("message", "tie-to-project"), NOT_PLANNED) },
    PresetDecl { conditions: &[("sender-domain", "is", &["github.com"])], ..preset("github-mail", "A.4", ("message", "arrives"), ("message", "tie-to-task"), NOT_PLANNED) },
    PresetDecl { conditions: &[("spam", "is", &["spam"])], setting: Some("spam.actions"), ..preset("spam-filter-moves", "A.8", ("message", "arrives"), ("message", "junk"), NOT_PLANNED) },
    PresetDecl { conditions: &[("folder", "is", &["junk"]), ("circle", "is", &["known"])], with: &[("folder", "inbox")], setting: Some("spam.proven"), ..preset("proven-mail-brought-back", "A.9", ("message", "arrives"), ("message", "move-to-folder"), NOT_PLANNED) },
    PresetDecl { with: &[("topic", "from:topic")], ..preset("topics-given", "A.11", ("message", "arrives"), ("message", "give-topic"), NOT_PLANNED) },
    PresetDecl { conditions: &[("kind", "is", CODES)], with: &[("level", "now")], ..preset("codes-told", "A.12", ("message", "arrives"), ("none", "tell"), 1) },
    PresetDecl { with: &[("level", "now")], setting: Some("reminders.mail"), params: &[("newsletters", "reminders.mail_newsletters")], ..preset("new-mail-told", "A.14", ("message", "arrives"), ("none", "tell"), NOT_PLANNED) },
    PresetDecl { setting: Some("mail.leave_on_spam"), ..preset("spam-leaves-list", "A.6", ("message", "is-said-spam"), ("message", "leave-list"), NOT_PLANNED) },
    PresetDecl { conditions: &[("kind", "is", &["invitation"])], ..preset("invitation-replies-read", "D.5", ("message", "arrives"), ("event", "apply-reply"), 3) },
    PresetDecl { conditions: &[("kind", "is", MONEY)], with: &[("amount", "from:amount")], ..preset("money-mail-planned", "F.1", ("message", "arrives"), ("movement", "plan"), 5) },
    PresetDecl { conditions: &[("kind", "is", MONEY)], ..preset("money-mail-joined", "F.2", ("message", "arrives"), ("movement", "join"), 5) },
    PresetDecl { conditions: &[("kind", "is", MONEY)], ..preset(PROCESSOR_MAIL_COUNTED, "F.11", ("message", "arrives"), ("movement", "count"), 5) },
    // Away: an automatic reply to what is not a newsletter while your days off are under way. Off until you turn it on.
    PresetDecl { conditions: &[("moment", "is", &["days-off"]), ("kind", "is-not", &["newsletter"])], ..preset("away-reply", "A.20", ("message", "arrives"), ("message", "auto-reply"), 7) },
    // What there is to pay for a task or an event is planned in its project's budget, and follows it (phase 34).
    preset(PAY_PLANNED, "F.12", ("task", "pay-changes"), ("movement", "follow-pay"), PAY_FOLLOWED),
    preset(PAY_PLANNED_EVENT, "F.13", ("event", "pay-changes"), ("movement", "follow-pay"), PAY_FOLLOWED),
    // A call done makes a task to confirm it in writing (phase 35). Off until you turn it on.
    PresetDecl { conditions: &[("type", "is", &["call"]), ("contact", "exists", &[])], with: &[("model", CONFIRM_MODEL)], ..preset(CALL_CONFIRMED, "B.18", ("task", "is-done"), ("task", "make"), CONFIRMED) },
    PresetDecl { conditions: &[("supplies", "exists", &[])], ..preset("supplies-used", "B.1", ("task", "is-done"), ("supply", "take-out"), 5) },
    // The task made for a letter done: the letter dealt with, off the Porch (14 December 2026). On until you turn it off.
    PresetDecl { conditions: &[("letter", "exists", &[])], ..preset("letter-task-done", "G.4", ("task", "is-done"), ("letter", "mark-done"), 11) },
    // A letter you wrote that left by mail is marked sent; the project of a page handed over waits for its answer (phase 36). On until you turn them off.
    PresetDecl { conditions: &[("for-letter", "exists", &[])], ..preset(LETTER_LEFT, "G.5", ("message", "is-sent"), ("letter", "mark-sent"), HANDED_OVER) },
    PresetDecl { conditions: &[("handed-over", "exists", &[])], ..preset(PAGE_LEFT, "G.6", ("letter", "is-sent"), ("project", "set-waiting"), HANDED_OVER) },
    // Public services' hours looked up by themselves (15 December 2026): on until you turn them off, the four
    // with one switch, Contacts ⚙ (`[contacts] public_hours`, `old_switch`).
    PresetDecl { conditions: &[("office", "exists", &[])], setting: Some(PUBLIC_HOURS_SWITCH), ..preset("office-card-for-task", "H.1", ("task", "names-office"), ("contact", "office-card"), PUBLIC_HOURS) },
    PresetDecl { conditions: &[("office", "exists", &[])], setting: Some(PUBLIC_HOURS_SWITCH), ..preset("office-card-for-event", "H.2", ("event", "names-office"), ("contact", "office-card"), PUBLIC_HOURS) },
    PresetDecl { conditions: &[("office", "exists", &[])], setting: Some(PUBLIC_HOURS_SWITCH), ..preset("office-hours-on-card", "H.3", ("contact", "names-office"), ("contact", "look-up-hours"), PUBLIC_HOURS) },
    PresetDecl { setting: Some(PUBLIC_HOURS_SWITCH), ..preset("office-hours-refreshed", "H.4", ("contact", "hours-due"), ("contact", "look-up-hours"), PUBLIC_HOURS) },
    // A task whose place or office is a card with hours follows them (places §7): on until you turn it off; an untick holds.
    preset("place-hours-followed", "H.5", ("task", "follows-hours"), ("task", "follow-hours"), PLACES),
    // A card's address changed: the words of the open tasks and coming appointments pointing to it follow (places §7; never a meeting with others).
    preset("place-text-follows-card", "H.6", ("contact", "address-changes"), ("task", "renew-place-text"), PLACES),
    // The list to bring follows what its things need and what people said they have (shared supplies §4.6): on
    // until you turn them off; a line ticked is never touched, none is taken out.
    preset("bring-list-follows", "B.13", ("event", "needs-change"), ("task", "write-bring-list"), SUPPLIES),
    preset("bring-list-follows-task", "B.14", ("task", "needs-change"), ("task", "write-bring-list"), SUPPLIES),
    preset("bring-list-follows-held", "B.15", ("task", "held-changes"), ("task", "write-bring-list"), SUPPLIES),
    // Start on a task's timer, anywhere: a task to do goes among those started (phase 24, TODO 15w). On until
    // you turn it off; a task set back to « To do » while its timer runs stays so until its next start.
    PresetDecl { with: &[("status", "in-process")], ..preset(TIMER_MARKS_STARTED, "B.16", ("task", "timer-starts"), ("task", "set-status"), TIMER) },
    // « Quand le repas commence, sa cuisine est faite » (R9): « Je mange » ends a cooking tied to that meal
    // when it is under way; one never started goes with its meal, nothing counted (chores-routines §4.10).
    PresetDecl { conditions: &[("started", "exists", &[])], ..preset(COOKING_DONE, "B.17", ("task", "meal-starts"), ("task", "mark-done"), COOKING) },
    // « Me dire quand le temps sec prévu pour une tâche disparaît » (conditions §4): off until you turn it on, once a day.
    PresetDecl { conditions: &[("dry-soon", "missing", &[])], with: &[("level", "now")], ..preset("dry-gone-told", "C.14", ("task", "sky-changes"), ("none", "tell"), PLACES) },
    PresetDecl { params: &[("list", "supplies.list")], ..preset("resupply-task", "B.2", ("supply", "runs-low"), ("supply", "resupply"), 5) },
    preset("repeating-task-next-turn", "B.3", ("task", "is-done"), ("task", "set-date"), NOT_PLANNED),
    // A bigger task without an estimate of its own, which does not come back, done with its last step (phase 12).
    PresetDecl { conditions: &[("estimate", "missing", &[]), ("repeats", "missing", &[])], ..preset("bigger-task-closes", "B.4", ("task", "last-step-done"), ("task", "mark-done"), ITSELF) },
    PresetDecl { with: &[("level", "now")], setting: Some("reminders.waits"), ..preset("wait-over-told", "B.5", ("task", "is-done"), ("none", "tell"), 2) },
    // A task in the background asks for you: its return time came, or an agent or a program said
    // so (TODO 15p). Said once, when the moment allows it (do-not-disturb, a pause), with Go back
    // to it, and Ten more minutes for a return time. Only while it is still in the background.
    PresetDecl { conditions: &[("in-background", "exists", &[])], with: &[("level", "now")], ..preset("background-asks-told", "C.13", ("task", "asks-for-you"), ("none", "tell"), BACKGROUND) },
    // A step done and the next one waits under three hours: it waits in the background (phase 32).
    preset(crate::background::SHORT_WAIT, "C.15", ("task", "is-done"), ("task", "wait-in-background"), SHORT_WAITS),
    preset("time-blocks-follow", "B.6", ("task", "is-put-off"), ("event", "move"), NOT_PLANNED),
    // A task done or set aside: its time blocks to come go, one under way ends then (phase 12).
    preset("time-blocks-end-done", "B.6", ("task", "is-done"), ("event", "end"), FOLLOWING),
    preset("time-blocks-end-aside", "B.6", ("task", "is-set-aside"), ("event", "end"), FOLLOWING),
    preset("first-estimate", "B.7", ("task", "is-made"), ("task", "estimate"), NOT_PLANNED),
    // A turn skipped (phase 13, TODO 15m): what waited for it skips its turn too; what it waited for is free that day.
    preset("turn-skipped-skips-waiters", "B.11", ("task", "turn-skipped"), ("task", "skip-waiting-turns"), TURNS),
    preset("turn-skipped-frees-first", "B.12", ("task", "turn-skipped"), ("task", "free-waited-turn"), TURNS),
    PresetDecl { with: &[("level", "now")], params: &[("days", "reminders.asked_days")], ..preset("date-asked-reminded", "C.3", ("task", "comes-due"), ("none", "tell"), 2) },
    PresetDecl { with: &[("level", "now")], params: &[("minutes", "reminders.before_event")], ..preset("event-reminded", "C.3", ("event", "starts-soon"), ("none", "tell"), 2) },
    // What prepared an appointment over set aside, its task closed (phase 12); never a meeting with others nor a whole day.
    PresetDecl { conditions: &[("guests", "missing", &[]), ("all-day", "missing", &[])], ..preset("preparation-set-aside", "D.1", ("event", "is-over"), ("task", "set-aside-preparation"), FOLLOWING) },
    // The tasks paired with an appointment moved, and its journeys, follow its day (phase 12).
    PresetDecl { with: &[("day", "from:start")], ..preset("paired-task-follows", "D.2", ("event", "moves"), ("task", "set-date"), FOLLOWING) },
    // The tasks that prepare an appointment cancelled with it, and open again with it (phase 28, TODO 15aw).
    preset(crate::pairs::PREPARATION_CANCELLED, "D.8", ("event", "is-cancelled"), ("task", "cancel-preparation"), CANCELLED),
    preset(crate::pairs::PREPARATION_BACK, "D.9", ("event", "is-restored"), ("task", "restore-preparation"), CANCELLED),
    // What prepares an appointment is not negotiable while it is tied to it (phase 29); a mark taken off stays off.
    preset(crate::pairs::PREPARATION_FIRM, "D.10", ("task", "is-tied"), ("task", "mark-firm"), PREPARED),
    preset(crate::pairs::PREPARATION_UNFIRM, "D.11", ("task", "is-untied"), ("task", "unmark-firm"), PREPARED),
    // The minutes of a journey planned, kept for its two places (phase 30).
    preset(crate::ways::LEARNS, "D.12", ("event", "journey-planned"), ("event", "keep-journey-time"), JOURNEY_TIMES),
    // An appointment with a public service, a week ahead: a task to write to it first (phase 35). Off until you turn it on.
    PresetDecl { conditions: &[("office", "exists", &[]), ("guests", "missing", &[])], with: &[("template", WRITE_BEFORE)], ..preset(WRITTEN_BEFORE, "D.13", ("event", "time-comes"), ("task", "call-template"), CONFIRMED) },
    // An appointment of a client is over, its session isn't written (phase 39): on, for whoever made a kind of record that appointments make.
    PresetDecl { with: &[("level", "now")], ..preset(SESSION_TO_WRITE, "D.14", ("event", super::objects::SESSION), ("none", "tell"), SESSIONS) },
    PresetDecl { with: &[("level", "now")], ..preset("child-event-asked", "D.3", ("event", "is-made"), ("none", "tell"), NOT_PLANNED) },
    preset("child-event-follow-up", "D.3", ("event", "is-over"), ("task", "make"), NOT_PLANNED),
    PresetDecl { with: &[("level", "now")], ..preset("conflict-said", "D.4", ("event", "moves"), ("none", "tell"), NOT_PLANNED) },
    // Kept on every device (`EVERYWHERE`) by `series::keep`: each series that says what it pauses
    // for; its switch is its own (`[presets.series-paused] on`), on unless said.
    preset("series-paused", "D.6", ("clock", "day-comes"), ("event", "pause"), 8),
    preset("availability-mirrored", "D.7", ("event", "is-made"), ("event", "make"), NOT_PLANNED),
    preset("plan-fills-days", "C.1", ("clock", "day-comes"), ("task", "set-date"), NOT_PLANNED),
    // Do-not-disturb by its reasons, kept on every device (`crate::everywhere`), each reason its own
    // preset; their switches are the ones they always had (`[dnd] pauses`, `sleep`, `focus`, in What
    // reaches you), which every device and an older Sioul read.
    PresetDecl { conditions: &[("moment", "is", &["pause"])], setting: Some("dnd.pauses"), ..preset("dnd-pauses", "C.7", ("clock", "moment-begins"), ("none", "do-not-disturb"), 8) },
    PresetDecl { conditions: &[("moment", "is", &["sleep"])], setting: Some("dnd.sleep"), ..preset("dnd-sleep", "C.7", ("clock", "moment-begins"), ("none", "do-not-disturb"), 8) },
    PresetDecl { conditions: &[("moment", "is", &["busy"])], setting: Some("dnd.focus"), ..preset("dnd-busy", "C.7", ("clock", "moment-begins"), ("none", "do-not-disturb"), 8) },
    // The day that follows what was said (phase 23, `needs::chain_on`), kept alike on every device:
    // their switches are their own (`[presets.<id>] on`), their minutes `[presets.<id>.params]`.
    PresetDecl { conditions: &[("moment", "is", &["sleep"])], ..preset(crate::needs::FIRST_MEAL_FOLLOWS_WAKING, "J.1", ("clock", "moment-ends"), ("none", "follow"), NEEDS) },
    PresetDecl { conditions: &[("moment", "is", &["meals"])], ..preset(crate::needs::NAP_FOLLOWS_MEAL, "J.2", ("clock", "moment-ends"), ("none", "follow"), NEEDS) },
    PresetDecl { conditions: &[("moment", "is", &["meals"])], ..preset(crate::needs::MEALS_KEEP_SPACING, "J.3", ("clock", "moment-begins"), ("none", "keep-spacing"), NEEDS) },
    // The morning's reading of a watch lowers the day by the watch maker's zones (the owner's decision of
    // 28 December 2026): on until you turn it off, its switch its own; « Le dire seulement » its one choice.
    PresetDecl { conditions: &[("moment", "is", &["sleep"])], ..preset(crate::readings::LIGHTENS_DAY, "J.4", ("clock", "moment-ends"), ("none", "lighten-day"), READINGS) },
    // The night a watch measured, only for a night nobody said (the owner's decision of 29 December 2026).
    PresetDecl { conditions: &[("moment", "is", &["sleep"])], ..preset(crate::readings::STARTS_DAY, "J.5", ("clock", "moment-ends"), ("none", "start-day"), MEASURED_NIGHT) },
    PresetDecl { conditions: &[("moment", "is", &["sleep"])], ..preset(crate::readings::SHORT_NIGHT, "J.6", ("clock", "moment-ends"), ("none", "say-short-night"), MEASURED_NIGHT) },
    // Health's errands and a medicine's stock (the medicines' redesign of 30 December 2026): kept by the health
    // module (`healthsupplies::errands`, `settle`), each with its own switch and its days (`[presets.<id>]`, `days`;
    // K.7's `counts`). Their keys are the ones the engine will claim when health becomes a type of the rules.
    preset(crate::healthsupplies::RENEWAL, "K.1", ("clock", "day-comes"), ("task", "make"), NOT_PLANNED),
    preset(crate::healthsupplies::REFILL_BY_RHYTHM, "K.2", ("clock", "day-comes"), ("task", "make"), NOT_PLANNED),
    preset(crate::healthsupplies::REFILL_BY_STOCK, "K.3", ("clock", "day-comes"), ("task", "make"), NOT_PLANNED),
    preset(crate::healthsupplies::RENEWAL_BY_STOCK, "K.4", ("clock", "day-comes"), ("task", "make"), NOT_PLANNED),
    preset(crate::healthsupplies::EXPIRED_RETURNED, "K.5", ("clock", "day-comes"), ("task", "make"), NOT_PLANNED),
    preset(crate::healthsupplies::RETURNED_COUNTED, "K.6", ("task", "is-done"), ("supply", "take-out"), NOT_PLANNED),
    preset(crate::healthsupplies::STOCK_FOLLOWS_DOSES, "K.7", ("clock", "moment-begins"), ("supply", "take-out"), NOT_PLANNED),
    preset(crate::healthsupplies::REFILL_FREE, "K.8", ("clock", "day-comes"), ("task", "make"), NOT_PLANNED),
    // "Work hours are over" keeps its own notice (Close the work day, within ten minutes, none in a meeting).
    PresetDecl { conditions: &[("moment", "is", &["leisure"])], with: &[("level", "now")], ..preset("work-hours-over", "C.11", ("clock", "moment-begins"), ("none", "tell"), 6) },
    PresetDecl { with: &[("level", "now")], ..preset("books-thresholds", "C.12", ("invoice", "is-issued"), ("none", "tell"), 5) },
    // Each phone's screening, in Java, before the phone rings: as today.
    preset("calls-screened", "E.1", ("call", "rings"), ("call", "decline"), 1),
    // Run by the engine (`wiring::call`): their switches and choices in the Presets tab.
    PresetDecl { conditions: &[("card", "exists", &[]), ("way", "is", &["in", "out"])], ..preset("missed-call-task", "E.2", ("call", "is-missed"), ("task", "call-back"), 1) },
    PresetDecl { conditions: &[("card", "exists", &[])], ..preset("call-closes-task", "E.2", ("call", "is-answered"), ("task", "mark-done"), 1) },
    // Phase 2, run by the engine and on unless you turn them off (design, decision 7, and what it gives).
    PresetDecl { conditions: &[("kind", "is", &["payment-refused"]), ("dealt-with", "exists", &[])], with: &[("model", PAYMENT_REFUSED_MODEL), ("title", "from:subject"), ("one-per-sender", "flag:yes")], ..preset(PAYMENT_REFUSED, "F.8", ("message", "arrives"), ("task", "make"), 2) },
    PresetDecl { conditions: &[("kind", "is", &["payment-made"]), ("refused-payment", "exists", &[])], with: &[("refused-payment", "flag:yes")], ..preset(PAYMENT_THROUGH, "F.14", ("message", "arrives"), ("task", "mark-done"), PAID_AFTER) },
    PresetDecl { conditions: &[("for-task", "exists", &[])], ..preset("send-closes-task", "B.10", ("message", "is-sent"), ("task", "mark-done"), 2) },
    PresetDecl { conditions: &[("kind", "is", &["sign-in-notice"])], ..preset("sign-in-joins-code", "A.18", ("message", "arrives"), ("message", "join-code"), 2) },
    PresetDecl { conditions: &[("kind", "is", &["site-waits"])], ..preset("site-notice-folds", "I.6", ("message", "arrives"), ("message", "tie-to-site"), 2) },
    PresetDecl { conditions: &[("kind", "is", &["bounce"])], ..preset("bounce-said", "A.19", ("message", "arrives"), ("message", "tie-to-sent"), 2) },
    // What a message asks of you, one mark on its row (the mail rows' design, 16 December 2026, question 8).
    PresetDecl { conditions: &[("kind", "is", &["invitation"])], ..preset("invitation-asks", "A.21", ("message", "arrives"), ("message", "mark-asks"), 2) },
    PresetDecl { conditions: &[("kind", "is", &["bill"])], ..preset("bill-asks", "A.21", ("message", "arrives"), ("message", "mark-asks"), 2) },
    PresetDecl { conditions: &[("kind", "is", &["payment-refused"]), ("dealt-with", "exists", &[])], ..preset("payment-refused-asks", "A.21", ("message", "arrives"), ("message", "mark-asks"), 2) },
    PresetDecl { conditions: &[("kind", "is", CODES)], ..preset("code-asks", "A.21", ("message", "arrives"), ("message", "mark-asks"), 2) },
    preset("bank-line-joined", "F.3", ("movement", "appears"), ("movement", "join"), 5),
    preset("budget-presets-counted", "F.4", ("movement", "day-comes"), ("movement", "plan"), 5),
    PresetDecl { with: &[("level", "now")], ..preset("contract-notice-told", "F.6", ("contract", "notice-nears"), ("none", "tell"), 4) },
    // Told on its due day, while unpaid: the reminders' days before (`reminders.payment_days`) are for payments you make.
    PresetDecl { with: &[("level", "now")], ..preset("invoice-due-told", "F.7", ("invoice", "is-due"), ("none", "tell"), 5) },
    preset("letter-read", "G.1", ("letter", "scan-arrives"), ("letter", "read"), 4),
    PresetDecl { with: &[("level", "now")], ..preset("paper-renewal-told", "G.2", ("paper", "renewal-nears"), ("none", "tell"), 4) },
    // A file a secure mailbox offers (a bank's statement, the tax office's notice) kept as a paper, without its card: off until you turn it on.
    PresetDecl { conditions: &[("type", "is", &["mailbox"])], ..preset("site-file-kept", "G.3", ("site", "offers-file"), ("paper", "keep"), 4) },
    // An invoice issued at a service, tied by proof alone (the standing rule of 14 December 2026: every automatic tie a rule).
    preset("external-invoice-client", "F.9", ("external-invoice", "is-updated"), ("external-invoice", "tie-to-client"), EXTERNAL_INVOICES),
    preset("external-invoice-project", "F.9", ("external-invoice", "is-updated"), ("external-invoice", "tie-to-project"), EXTERNAL_INVOICES),
    preset("external-invoice-event", "F.9", ("external-invoice", "is-updated"), ("external-invoice", "tie-to-event"), EXTERNAL_INVOICES),
    preset("external-invoice-billing", "F.10", ("external-invoice", "is-updated"), ("external-invoice", "fill-client-billing"), EXTERNAL_INVOICES),
];

/// Presets the engine could run but whose own module runs them already:
/// a rule made from one would tell twice.
pub const BESIDE_ITS_OWN: &[&str] = &["codes-told"];

/// Presets whose own module runs them, which a rule of yours would now do a
/// second time (what you keep needs no condition since phase 3): never
/// offered beside their module. Each stays there for the reason the audit
/// of 10 December 2026 gives: a derivation
/// (a reading, a join, a view, a structure kept consistent), what reaches
/// you (design §7), the spam filter (design §7), a notice the engine's tell
/// cannot carry, or a redesign under way (a child's events).
pub const RUN_ELSEWHERE: &[&str] = &[
    "conversation-follows-project",
    "github-mail",
    "spam-filter-moves",
    "proven-mail-brought-back",
    "topics-given",
    "new-mail-told",
    "spam-leaves-list",
    "invitation-replies-read",
    "money-mail-planned",
    "money-mail-joined",
    PROCESSOR_MAIL_COUNTED,
    "repeating-task-next-turn",
    "wait-over-told",
    "time-blocks-follow",
    "first-estimate",
    "date-asked-reminded",
    "event-reminded",
    "child-event-asked",
    "child-event-follow-up",
    "conflict-said",
    "availability-mirrored",
    "plan-fills-days",
    "work-hours-over",
    "books-thresholds",
    "bank-line-joined",
    "budget-presets-counted",
    "letter-read",
    crate::healthsupplies::RENEWAL,
    crate::healthsupplies::REFILL_BY_RHYTHM,
    crate::healthsupplies::REFILL_BY_STOCK,
    crate::healthsupplies::RENEWAL_BY_STOCK,
    crate::healthsupplies::EXPIRED_RETURNED,
    crate::healthsupplies::RETURNED_COUNTED,
    crate::healthsupplies::STOCK_FOLLOWS_DOSES,
    crate::healthsupplies::REFILL_FREE,
];

/// Presets kept on every device at once (phase 8, `EVERYWHERE`): the rules
/// manager names them, each device's module keeps their state (`runs`:
/// "as-today"), the latest act wins. Their switch is the one they always
/// had where there was one (`setting`, `old_switch`), else their own
/// (`[presets.<id>] on`, on unless said).
pub const EVERYWHERE_PRESETS: &[&str] = &["dnd-pauses", "dnd-sleep", "dnd-busy", "series-paused", crate::needs::FIRST_MEAL_FOLLOWS_WAKING, crate::needs::NAP_FOLLOWS_MEAL, crate::needs::MEALS_KEEP_SPACING, crate::readings::LIGHTENS_DAY, crate::readings::STARTS_DAY, crate::readings::SHORT_NIGHT];

/// The switch a preset of `EVERYWHERE_PRESETS` keeps from before it was one,
/// by the preset's id: the setting's key, which stays its one truth (every
/// device and an older Sioul read it; an upgrade keeps what you had).
pub fn old_switch(preset: &str) -> Option<&'static str> {
    match preset {
        // Public services' hours (phase 16): the four presets, one switch in Contacts ⚙.
        id if PUBLIC_HOURS_PRESETS.contains(&id) => Some(PUBLIC_HOURS_SWITCH),
        "dnd-pauses" => Some("dnd.pauses"),
        "dnd-sleep" => Some("dnd.sleep"),
        "dnd-busy" => Some("dnd.focus"),
        _ => None,
    }
}

/// The presets of public services' hours (phase 16), turned on and off together.
pub const PUBLIC_HOURS_PRESETS: &[&str] = &["office-card-for-task", "office-card-for-event", "office-hours-on-card", "office-hours-refreshed"];

/// Their one switch, in Contacts ⚙: on unless said (`config::ContactSettings::public_hours`).
pub const PUBLIC_HOURS_SWITCH: &str = "contacts.public_hours";

/// Presets the rules' engine runs (`wiring::call` for calls, `engine` for
/// the others): no module of their own; their switch and choices are theirs
/// (`[presets.<id>]`), each on until you turn it off.
pub const BY_ENGINE: &[&str] = &[
    "missed-call-task",
    "call-closes-task",
    PAYMENT_REFUSED,
    PAYMENT_THROUGH,
    "send-closes-task",
    "sign-in-joins-code",
    "site-notice-folds",
    "bounce-said",
    "invitation-asks",
    "bill-asks",
    "payment-refused-asks",
    "code-asks",
    "paper-renewal-told",
    "contract-notice-told",
    "site-file-kept",
    "invoice-due-told",
    "supplies-used",
    "resupply-task",
    "away-reply",
    "letter-task-done",
    LETTER_LEFT,
    PAGE_LEFT,
    "bigger-task-closes",
    "preparation-set-aside",
    "paired-task-follows",
    crate::pairs::PREPARATION_CANCELLED,
    crate::pairs::PREPARATION_BACK,
    crate::pairs::PREPARATION_FIRM,
    crate::pairs::PREPARATION_UNFIRM,
    crate::ways::LEARNS,
    PAY_PLANNED,
    PAY_PLANNED_EVENT,
    CALL_CONFIRMED,
    WRITTEN_BEFORE,
    "time-blocks-end-done",
    "time-blocks-end-aside",
    "turn-skipped-skips-waiters",
    "turn-skipped-frees-first",
    "external-invoice-client",
    "external-invoice-project",
    "external-invoice-event",
    "external-invoice-billing",
    "background-asks-told",
    crate::background::SHORT_WAIT,
    "office-card-for-task",
    "office-card-for-event",
    "office-hours-on-card",
    "office-hours-refreshed",
    "place-hours-followed",
    "place-text-follows-card",
    "timer-marks-started",
    "cooking-done-when-meal-starts",
    "bring-list-follows",
    "bring-list-follows-task",
    "bring-list-follows-held",
    "dry-gone-told",
    SESSION_TO_WRITE,
];

/// Presets that stay off until you turn them on (phase 4): a site's file kept
/// as a paper skips the card that asks where it goes. A payment service's
/// proven message counted as its account's line (F.11, its module's switch)
/// ships off too (28 December 2026): while nothing pairs the service's payout
/// to the bank with the lines its messages made, the bank's credit counts as
/// income beside them, the same money twice.
pub const OFF_UNTIL_SAID: &[&str] = &["site-file-kept", "away-reply", "dry-gone-told", PROCESSOR_MAIL_COUNTED, CALL_CONFIRMED, WRITTEN_BEFORE];

/// Presets that moved into the engine in phase 4, acting from the moment
/// this device first ran phase 4 (`engine::presets_from`): what their old
/// module told before is never told a second time.
pub const SINCE_PHASE_FOUR: &[&str] = &["paper-renewal-told", "contract-notice-told", "site-file-kept"];

/// Presets that moved into the engine in phase 5, acting from the moment
/// this device first ran phase 5: an invoice's due day told (F.7), what a
/// finished task used taken out (B.1), the task to resupply made (B.2). The
/// supplies' module leaves to the engine what it takes from then
/// (`supplies::settle`, `supplies::make_resupplies`), with the same ids.
pub const SINCE_PHASE_FIVE: &[&str] = &["invoice-due-told", "supplies-used", "resupply-task"];

/// Presets that moved into the engine in phase `FOLLOWING`, acting from the
/// moment this device first ran it: a bigger task closed with its last step
/// (B.4, `composed::module_closes` leaving it to the engine from then); what
/// prepared an appointment over set aside (D.1, `pairs::closing_where`); the
/// tasks paired with an appointment moved and its journeys following it (D.2,
/// `moves::upkeep_where`); the time blocks of a task done or set aside ended
/// (B.6, `blocks::closing`).
pub const SINCE_PHASE_FOLLOWING: &[&str] = &["bigger-task-closes", "preparation-set-aside", "paired-task-follows", "time-blocks-end-done", "time-blocks-end-aside"];

/// The preset that puts a task to do among those started when its timer
/// starts (B.16, phase 24): the window's Start and the agents' `timer` did it
/// in code before (TODO 15w).
pub const TIMER_MARKS_STARTED: &str = "timer-marks-started";

/// The preset that ends a cooking under way when its meal begins (B.17,
/// phase 25, R9): « Quand le repas commence, sa cuisine est faite ».
pub const COOKING_DONE: &str = "cooking-done-when-meal-starts";

/// The presets whose acts put no sentence in the status line: each is kept
/// in the rule's history with its Undo, as every act (R91-2, decided
/// 27 December 2026): a Start moving its task among those started (B.16)
/// said nothing before phase 24, and an Undo beside it would read as undoing
/// the Start while the timer runs on. A cooking ended as its meal begins
/// (B.17, decided 28 December 2026 as B.16 was, the no-overhead rule) is
/// quiet too: « Je mange » is the act, the cooking's end follows it. So are
/// D.10 and D.11: the tie is the act, and the card shows the mark; and D.12:
/// saving the journey is the act; and C.15: the step's tick is the act, and
/// the timer shows what waits; and F.12 and F.13: the sum said is the act,
/// the budget shows its line.
pub const QUIET_PRESETS: &[&str] = &[TIMER_MARKS_STARTED, COOKING_DONE, crate::pairs::PREPARATION_FIRM, crate::pairs::PREPARATION_UNFIRM, crate::ways::LEARNS, crate::background::SHORT_WAIT, PAY_PLANNED, PAY_PLANNED_EVENT];

/// Whether the act of the rule `rule` (its id, `preset:<id>` for a preset)
/// is said in the rule's history alone (`QUIET_PRESETS`).
pub fn said_quietly(rule: &str) -> bool {
    rule.strip_prefix("preset:").is_some_and(|id| QUIET_PRESETS.contains(&id))
}

/// Presets that moved into the engine in phase `TIMER`, acting from the
/// moment this device first ran it: a task to do started with its timer
/// (B.16), so that the timers of the week before are never followed again.
pub const SINCE_PHASE_TIMER: &[&str] = &[TIMER_MARKS_STARTED];

/// The presets the engine tells no more once the reminders took them back
/// (design §14, step 5; the owner's answer 6A of 16 December 2026): a paper's
/// renewal, a contract's notice, an invoice due are automatic reminders
/// again (`remindpresets`), their switch still `[presets.<id>] on`, which an
/// older device reads. On a device from the moment it first told them so
/// (`engine::dates_back_since`): what the engine told before is read as told.
pub const MOVED_BACK: &[&str] = &["paper-renewal-told", "contract-notice-told", "invoice-due-told"];

/// The phases in which presets moved into the engine from a module of their own (`moved_in`).
pub const MOVED_PHASES: &[u8] = &[4, 5, FOLLOWING, TIMER];

/// The phase in which a preset moved into the engine from a module of its
/// own, which keeps what began before (`engine::Moved`); none for the others.
pub fn moved_in(preset: &str) -> Option<u8> {
    if SINCE_PHASE_FOUR.contains(&preset) {
        Some(4)
    } else if SINCE_PHASE_FIVE.contains(&preset) {
        Some(5)
    } else if SINCE_PHASE_FOLLOWING.contains(&preset) {
        Some(FOLLOWING)
    } else if SINCE_PHASE_TIMER.contains(&preset) {
        Some(TIMER)
    } else {
        None
    }
}

/// Moments that last: raised only while their window is open (`filed`:
/// a paper's renewal until it ends, a contract's notice until its last
/// day), so acted on whenever a pass meets them open after the rule's
/// `since`, not only within the week (`engine::NEWEST`). A paper's end
/// typed in late, a contract noted with its window already open, a device
/// off for weeks: each is told once, while there is still time. The
/// reminders leave these to the engine from the same moment (`reminders`,
/// `by_rules`), so that every one is told exactly once. Phase 5 adds an
/// invoice due and not paid, a supply that stays low, a movement planned
/// whose day came and that is not done yet: each while it lasts.
pub const LASTING: &[(&str, &str)] = &[("paper", "renewal-nears"), ("contract", "notice-nears"), ("invoice", "is-due"), ("supply", "runs-low"), ("movement", "day-comes"), ("contact", "hours-due")];

/// Whether `event` of `kind` is a moment that lasts (`LASTING`).
pub fn lasting(kind: &str, event: &str) -> bool {
    LASTING.iter().any(|(k, e)| *k == kind && *e == event)
}

/// The model of task "payment-refused-task" names: Sioul's own, never in
/// your list of models (`engine::builtin_model`), named in your language.
pub const PAYMENT_REFUSED_MODEL: &str = "sioul:payment-refused";

/// The model of task "call-done-confirm-task" names, Sioul's own too: a task
/// to write, to whom the task it comes from involves (`engine::builtin_model`).
pub const CONFIRM_MODEL: &str = "sioul:confirm-in-writing";

/// The rule a preset says.
fn preset_rule(p: &PresetDecl) -> super::store::Rule {
    use super::store::{Condition, Param, Rule, Then, When};
    let conditions = p.conditions.iter().map(|(field, test, values)| Condition { field: (*field).into(), test: (*test).into(), value: values.iter().map(|v| (*v).to_string()).collect(), until: String::new() }).collect();
    let with = p.with.iter().map(|(key, value)| ((*key).to_string(), if *value == "flag:yes" { Param::Flag(true) } else { value.strip_prefix("from:").map_or_else(|| Param::Text((*value).to_string()), |field| Param::From { from: field.to_string() }) })).collect();
    Rule {
        id: format!("preset:{}", p.id),
        on: true,
        when: When { kind: p.when.0.into(), event: p.when.1.into(), conditions, ..When::default() },
        then: Then { kind: p.then.0.into(), action: p.then.1.into(), with },
        preset: p.id.to_string(),
        ..Rule::default()
    }
}

/// Every preset, those a message, a task or an event triggers first.
pub fn presets() -> Vec<Preset> {
    PRESETS
        .iter()
        .map(|p| {
            let rule = preset_rule(p);
            // A preset whose own module still tells what it says (the codes' notice) is never offered beside it.
            let offered = available(p.phase) && rule.problem().is_none() && !BESIDE_ITS_OWN.contains(&p.id) && (BY_ENGINE.contains(&p.id) || !RUN_ELSEWHERE.contains(&p.id));
            let runs = if BY_ENGINE.contains(&p.id) { "engine" } else { "as-today" };
            Preset { id: p.id, entry: p.entry, rule, setting: p.setting, params: p.params.iter().map(|&(param, key)| PresetParam { param, key }).collect(), runs, phase: p.phase, offered }
        })
        .collect()
}

/// A draft rule from a preset, off, not stored, remembering where it came
/// from: only for a preset the engine runs now (`Preset::offered`).
pub fn from_preset(id: &str) -> Option<super::store::Rule> {
    let preset = presets().into_iter().find(|p| p.id == id && p.offered)?;
    Some(super::store::Rule { id: String::new(), on: false, since: 0, ..preset.rule })
}

// ---------------------------------------------------------------- from an example

/// A draft rule from one message ("Make a rule from this…"): off, not
/// stored; when a message arrives from the same domain (only when something
/// proves its sender), of the kind Sioul recognises in it, in its project
/// when it has one. Its "then" is left to the person. None when the message
/// cannot be read or the Porch sets it aside.
pub fn example(file: &std::path::Path, config: &crate::config::Config) -> Option<super::store::Rule> {
    use super::store::{Condition, Rule, Then, When};
    let now = crate::zone::now().timestamp().as_second();
    let ties = crate::links::LocalLinks::load(&crate::links::LocalLinks::default_path());
    let store = config.places().and_then(|places| crate::projects::ProjectStore::open(&places).ok()).map(|s| s.with_ties(&ties).with_people(config));
    let senders = crate::porch::Senders::load(config);
    let judged = crate::porch::judge(&[file.to_path_buf()], &config.mail_sources(), store.as_ref(), &crate::porch::SenderList::default(), &senders, now).into_iter().next()?;
    if super::engine::held(&judged) {
        return None;
    }
    let words = crate::words::Words::of(config);
    let seen = super::message::seen(&judged, &senders, store.as_ref(), &words, None);
    let mut conditions = Vec::new();
    // Its sender's domain, or its address when the domain is a provider millions
    // share (a friend at a webmail) or the sender is someone you have a card for:
    // the rule then reads "from this person", never "from everyone there".
    if seen.proven()
        && let Some(domain) = seen.card().sender_domain()
    {
        conditions.push(sender_condition(domain, seen.sender(), &words.brands.shared, !seen.cards.is_empty()));
    }
    // What it is rather than how it is sent: a bill, a payment, an order before "a newsletter".
    if let Some(kind) = seen.kinds.iter().find(|k| **k != "newsletter").or(seen.kinds.first()) {
        conditions.push(Condition { field: "kind".into(), test: "is".into(), value: vec![(*kind).to_string()], until: String::new() });
    }
    if let Some(project) = seen.projects.first() {
        conditions.push(Condition { field: "project".into(), test: "is".into(), value: vec![project.clone()], until: String::new() });
    }
    Some(Rule { on: false, when: When { kind: "message".into(), event: "arrives".into(), conditions, ..When::default() }, then: Then::default(), ..Rule::default() })
}

/// Who a rule made from an example is about: the sender's domain, or its
/// address when the domain is a provider millions share (a friend at a
/// webmail) or the sender is someone you keep a card for, so that the rule
/// reads "from this person", never "from everyone there".
fn sender_condition(domain: &str, address: Option<String>, shared: &[String], has_card: bool) -> super::store::Condition {
    let domain = domain.to_ascii_lowercase();
    let common = shared.iter().any(|p| super::message::domain_matches(&domain, p));
    match address.filter(|_| common || has_card) {
        Some(address) => super::store::Condition { field: "sender".into(), test: "is".into(), value: vec![address], until: String::new() },
        None => super::store::Condition { field: "sender-domain".into(), test: "is".into(), value: vec![domain], until: String::new() },
    }
}

// ---------------------------------------------------------------- the editor's choices

/// One thing to choose, by its id and its name.
#[derive(Debug, Clone, Serialize)]
pub struct Pick {
    pub id: String,
    pub name: String,
}

/// A task list or a calendar to choose.
#[derive(Debug, Clone, Serialize)]
pub struct ListChoice {
    /// "account/id".
    pub id: String,
    pub name: String,
    pub read_only: bool,
}

/// What the editor's values are chosen among, on this device.
#[derive(Debug, Clone, Serialize)]
pub struct Choices {
    pub projects: Vec<Pick>,
    pub topics: Vec<Pick>,
    pub accounts: Vec<Pick>,
    /// Task lists, those that can be written first.
    pub lists: Vec<ListChoice>,
    /// The general models, then each project's (`"<project>/<model>"`).
    pub models: Vec<super::store::ModelRef>,
    pub levels: Vec<ChoiceOut>,
    pub circles: Vec<ChoiceOut>,
    pub kinds: Vec<ChoiceOut>,
    pub attachment_types: Vec<ChoiceOut>,
    /// Which attachments `keep-attachments` keeps: "pdf" first, "any", the kinds.
    pub file_types: Vec<Pick>,
    /// The papers' kinds (`papers::Kind`), named as the Papers page names them.
    pub paper_kinds: Vec<Pick>,
    /// Whom a paper is for: you first ("me"), then the persons your admin is done for.
    pub persons: Vec<Pick>,
    /// The person's own places, then none of them, then with a computer.
    pub places: Vec<PlacePick>,
}

/// One place a rule may name (`Value::Place`).
#[derive(Debug, Clone, Serialize)]
pub struct PlacePick {
    /// `me/<id>`, `away` or `computer`.
    pub id: String,
    pub name: String,
    /// What a rule written by hand may name it by (`Book::names`): the picker shows it chosen.
    pub also: Vec<String>,
    /// The one field that takes it; "" for both.
    pub only: &'static str,
}

/// The places a rule may name, from `book`.
pub fn place_picks(book: &crate::whereabouts::Book, tr: &Translator) -> Vec<PlacePick> {
    let pick = |id: &str, only: &'static str| PlacePick { id: id.to_string(), name: book.said(id, tr), also: book.names(id), only };
    book.places().iter().map(|p| pick(&p.id, "")).chain([pick(crate::whereabouts::AWAY, "place"), pick(crate::location::COMPUTER, super::objects::DONE_AT)]).collect()
}

/// The choices of the editor's values, as this device has them.
pub fn choices(config: &crate::config::Config, store: Option<&crate::projects::ProjectStore>, rules: &super::store::Rules, tr: &Translator) -> Choices {
    let persons = crate::persons::Persons::load(&crate::persons::Persons::default_path());
    let named = |field: &str, list: &[Choice]| -> Vec<ChoiceOut> { list.iter().map(|c| ChoiceOut { id: c.id, name: choice_name(tr, field, c.id), available: available(c.phase), phase: c.phase }).collect() };
    let mut lists: Vec<ListChoice> = crate::tasks::lists().into_iter().map(|c| ListChoice { id: format!("{}/{}", c.account, c.id), name: c.name, read_only: c.read_only }).collect();
    lists.sort_by_key(|l| l.read_only);
    Choices {
        // The current projects alone: a closed or archived one takes nothing new (`Project::is_current`).
        projects: store.map(|s| s.projects.iter().filter(|p| p.is_current()).map(|p| Pick { id: p.id.clone(), name: p.title.clone() }).collect()).unwrap_or_default(),
        topics: config.topics.iter().map(|t| Pick { id: t.id.clone(), name: t.name.clone() }).collect(),
        accounts: config.accounts.iter().map(|a| Pick { id: a.id.clone(), name: a.address.clone().unwrap_or_else(|| a.id.clone()) }).collect(),
        lists,
        models: super::store::models(rules, store),
        levels: LEVELS.iter().map(|c| ChoiceOut { id: c.id, name: tr.text(&format!("rules-level-{}", c.id), None), available: true, phase: c.phase }).collect(),
        circles: named("circle", CIRCLES),
        kinds: named("kind", KINDS),
        attachment_types: named("attachment-type", ATTACHMENT_KINDS),
        file_types: FILE_TYPES.iter().map(|t| Pick { id: (*t).to_string(), name: if *t == "any" { tr.text("rules-file-type-any", None) } else { choice_name(tr, "attachment-type", t) } }).collect(),
        paper_kinds: crate::papers::Kind::ALL.iter().map(|k| Pick { id: k.id().to_string(), name: tr.text(&format!("paper-kind-{}", k.id()), None) }).collect(),
        places: place_picks(&crate::whereabouts::Book::of(&persons.me), tr),
        persons: std::iter::once(Pick { id: crate::persons::ME.to_string(), name: tr.text("rules-for-me", None) })
            .chain(persons.persons.into_iter().map(|p| Pick { id: p.id, name: p.name }))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every kind of message the rules' editor offers is one a message is read
    /// as (`message::kinds_in` gives it); a kind no reader gives yet (a reply
    /// to something you sent) is shown « later », never offered, since a rule
    /// on it would never match.
    #[test]
    fn every_kind_offered_is_one_a_message_is_read_as() {
        let source = include_str!("message.rs");
        let body = source.split("pub fn kinds_in(").nth(1).unwrap().split("\n}\n").next().unwrap();
        for kind in KINDS {
            let read = body.contains(&format!("\"{}\"", kind.id));
            assert_eq!(available(kind.phase), read, "{}: offered {}, read {read}", kind.id, available(kind.phase));
        }
        let reply = KINDS.iter().find(|k| k.id == "reply").expect("declared");
        assert!(!available(reply.phase), "shown « later »");
    }

    /// Journeys-chores M1: « Ménage » is a domain a rule may name, from phase 20 (a Sioul of before
    /// keeps such a rule and never runs it), with its words in both languages.
    #[test]
    fn household_is_a_domain_rules_name_from_phase_20() {
        let household = AREAS.iter().find(|c| c.id == "household").expect("offered");
        assert_eq!(household.phase, ROUTINES);
        for language in ["en", "fr"] {
            let tr = crate::i18n::Translator::new(language);
            assert_ne!(tr.text("rules-choice-area-household", None), "rules-choice-area-household");
        }
    }

    /// Phase 2 offers what the design says (its phase 1 then its phase 2):
    /// a message arrives; tie it to a
    /// project, give it a topic, keep its attachments in Papers, make a task
    /// from a model, tell; and, since calls are objects of their own (26
    /// November 2026), three of a call's events with the call-back task and its
    /// closing, declining declared as the screening's own. Each action
    /// follows only what it can act on. The rest is declared as coming;
    /// nothing that sends, deletes, pays, or changes a setting or health is
    /// ever offered.
    /// The editor asks what happens by groups the types name themselves:
    /// every type something can happen to is in one of the groups, in their
    /// order, each group named; Sioul itself, with no event, in none.
    #[test]
    fn every_type_that_can_happen_names_its_group() {
        for t in TYPES {
            if t.events.is_empty() {
                assert_eq!(t.group, "", "{}", t.id);
            } else {
                assert!(GROUPS.contains(&t.group), "{} names no group of the editor", t.id);
            }
        }
        let by: Vec<(&str, Vec<&str>)> = GROUPS.iter().map(|g| (*g, TYPES.iter().filter(|t| t.group == *g).map(|t| t.id).collect())).collect();
        assert_eq!(
            by,
            [("sent", vec!["message", "call", "text", "letter"]), ("kept", vec!["task", "event", "note", "contact", "paper", "bookmark", "project"]), ("money", vec!["movement", "supply", "contract", "invoice", "external-invoice"]), ("moments", vec!["site", "clock", "place"])]
        );
        let tr = crate::i18n::Translator::new("en");
        let catalogue = catalogue(&tr);
        assert!(catalogue.groups.iter().all(|g| !g.name.is_empty() && !g.name.starts_with("rules-group-")), "{:?}", catalogue.groups);
        assert!(catalogue.types.iter().all(|t| t.group == of(t.id).unwrap().group));
    }

    #[test]
    fn phase_one_offers_what_the_engine_runs() {
        let events: Vec<(&str, &str)> = TYPES.iter().flat_map(|t| t.events.iter().filter(|e| available(e.phase)).map(move |e| (t.id, e.id))).collect();
        assert_eq!(
            events,
            [
                ("message", "arrives"),
                ("message", "is-sent"),
                ("task", "is-made"),
                ("task", "is-done"),
                ("task", "comes-due"),
                ("task", "is-put-off"),
                ("task", "changes"),
                ("task", "is-set-aside"),
                ("task", "last-step-done"),
                ("task", "is-deleted"),
                ("task", "goes-in-background"),
                ("task", "asks-for-you"),
                ("task", "back-in-hand"),
                ("task", "turn-skipped"),
                ("task", "names-office"),
                ("task", "follows-hours"),
                ("task", "sky-changes"),
                ("task", "needs-change"),
                ("task", "held-changes"),
                ("task", "timer-starts"),
                ("task", "meal-starts"),
                ("task", "is-tied"),
                ("task", "is-untied"),
                ("task", "pay-changes"),
                ("event", "is-made"),
                ("event", "moves"),
                ("event", "is-over"),
                ("event", "starts-soon"),
                ("event", "is-cancelled"),
                ("event", "is-restored"),
                ("event", "changes"),
                ("event", "is-deleted"),
                ("event", "names-office"),
                ("event", "time-comes"),
                ("event", "needs-change"),
                ("event", "journey-planned"),
                ("event", "pay-changes"),
                ("event", "session-unwritten"),
                ("note", "is-made"),
                ("note", "changes"),
                ("note", "box-ticked"),
                ("note", "is-deleted"),
                ("contact", "is-made"),
                ("contact", "changes"),
                ("contact", "birthday-nears"),
                ("contact", "is-deleted"),
                ("contact", "names-office"),
                ("contact", "hours-due"),
                ("contact", "address-changes"),
                ("movement", "appears"),
                ("movement", "is-done"),
                ("movement", "did-not-leave"),
                ("movement", "day-comes"),
                ("supply", "runs-low"),
                ("supply", "comes-in"),
                ("call", "rings"),
                ("call", "comes-in"),
                ("call", "is-missed"),
                ("call", "is-answered"),
                ("call", "voicemail"),
                ("call", "ends"),
                ("text", "arrives"),
                ("text", "is-sent"),
                ("paper", "is-made"),
                ("paper", "renewal-nears"),
                ("paper", "ends"),
                ("paper", "changes"),
                ("paper", "is-deleted"),
                ("letter", "scan-arrives"),
                ("letter", "is-read"),
                ("letter", "date-nears"),
                ("letter", "changes"),
                ("letter", "is-deleted"),
                ("letter", "is-sent"),
                ("contract", "notice-nears"),
                ("contract", "renews"),
                ("contract", "ended"),
                ("invoice", "is-issued"),
                ("invoice", "is-partly-paid"),
                ("invoice", "is-paid"),
                ("invoice", "is-due"),
                ("external-invoice", "is-updated"),
                ("bookmark", "is-made"),
                ("bookmark", "changes"),
                ("bookmark", "is-deleted"),
                ("project", "is-made"),
                ("project", "state-changes"),
                ("site", "notifies"),
                ("site", "offers-file"),
                ("clock", "moment-begins"),
                ("clock", "day-comes"),
                // A moment's end (J.1, J.2: the first meal follows waking, a nap the meal).
                ("clock", "moment-ends"),
                ("place", "you-arrive"),
                ("place", "you-leave")
            ]
        );
        assert!(!offered("call", "rings") && offered("call", "is-missed"), "a call's ring is the screening's alone");
        let actions: Vec<(&str, &str)> = TYPES.iter().flat_map(|t| t.actions.iter().filter(|a| available(a.phase) && forbidden(a.writes).is_none() && by_engine(t.id, a.id)).map(move |a| (t.id, a.id))).collect();
        assert_eq!(
            actions,
            [
                ("message", "tie-to-project"),
                ("message", "give-topic"),
                ("message", "keep-attachments"),
                ("message", "move-to-folder"),
                ("message", "archive"),
                ("message", "junk"),
                ("message", "mark-read"),
                ("message", "flag"),
                ("message", "keyword"),
                ("message", "trash"),
                ("message", "auto-reply"),
                ("message", "tie-to-site"),
                ("message", "join-code"),
                ("message", "tie-to-sent"),
                ("message", "mark-asks"),
                ("task", "make"),
                ("task", "mark-done"),
                ("task", "call-back"),
                ("task", "set-date"),
                ("task", "tag"),
                ("task", "move-to-list"),
                ("task", "add-step"),
                ("task", "set-aside"),
                ("task", "set-aside-preparation"),
                ("task", "cancel-preparation"),
                ("task", "restore-preparation"),
                ("task", "mark-firm"),
                ("task", "unmark-firm"),
                ("task", "skip-waiting-turns"),
                ("task", "free-waited-turn"),
                ("task", "wait-in-background"),
                ("task", "call-template"),
                ("task", "hand-over"),
                ("task", "follow-hours"),
                ("task", "renew-place-text"),
                ("task", "write-bring-list"),
                ("task", "set-status"),
                ("event", "make"),
                ("event", "move"),
                ("event", "give-category"),
                // « Trouver un moment » for a rule, and a journey added to an appointment (the batch's own).
                ("event", "propose-times"),
                ("event", "end"),
                ("event", "add-journey"),
                ("event", "keep-journey-time"),
                ("note", "tag"),
                ("contact", "add-to-group"),
                ("contact", "look-up-hours"),
                ("contact", "office-card"),
                ("movement", "plan"),
                ("movement", "same"),
                ("movement", "follow-pay"),
                ("movement", "place"),
                ("supply", "take-out"),
                ("supply", "came-in"),
                ("supply", "resupply"),
                ("paper", "keep"),
                ("paper", "set-for"),
                ("letter", "tie-to-project"),
                ("letter", "mark-done"),
                ("letter", "mark-sent"),
                ("contract", "make-from-payment"),
                ("external-invoice", "tie-to-client"),
                ("external-invoice", "tie-to-project"),
                ("external-invoice", "tie-to-event"),
                ("external-invoice", "fill-client-billing"),
                ("bookmark", "give-category"),
                ("bookmark", "file-in-folder"),
                ("project", "set-waiting"),
                ("none", "tell"),
                ("none", "tie")
            ]
        );
        // Phase 3: every action the engine runs has its callback, and every one that can be undone its Undo.
        for t in TYPES {
            for a in t.actions.iter().filter(|a| available(a.phase) && forbidden(a.writes).is_none() && by_engine(t.id, a.id)) {
                // A message's actions on its server run at the fetch (`wiring::fetch`), not by a callback.
                assert!(a.run.is_some() || (t.id, a.id) == ("task", "call-back") || at_fetch(t.id, a.id), "{}/{}: no callback", t.id, a.id);
                assert!(!a.undo || a.back.is_some() || a.records.is_empty(), "{}/{}: no Undo", t.id, a.id);
                assert!(a.records.iter().all(|r| recording(r).is_some_and(|d| d.id == a.id || d.records.contains(r))), "{}/{}", t.id, a.id);
                assert!(ACTION_GROUPS.contains(&a.group), "{}/{}: group {}", t.id, a.id, a.group);
            }
        }
        // A note's and a card's own actions follow them alone; Tie it to…, a notice, a task from a model, anything.
        assert!(follows("note", "box-ticked", "note", "tag") && !follows("message", "arrives", "note", "tag") && !follows("task", "is-done", "contact", "add-to-group"));
        assert!(follows("contact", "birthday-nears", "none", "tell") && follows("note", "changes", "none", "tie") && follows("contact", "is-made", "task", "make"));
        assert!(follows("message", "arrives", "task", "mark-done") && !phase_two("message", "arrives", "task", "mark-done"), "new in phase 3");
        assert!(!needs_condition("task") && !needs_condition("note") && needs_condition("message") && needs_condition("call"));
        // Phase 4: papers and contracts are yours, letters and sites come from others; a paper is kept after a letter
        // or a site's file alone, and preset G.1 (the OCR) stays in its own module.
        assert!(!needs_condition("paper") && !needs_condition("contract") && needs_condition("letter") && needs_condition("site"));
        assert!(follows("letter", "is-read", "paper", "keep") && follows("site", "offers-file", "paper", "keep") && !follows("site", "notifies", "paper", "keep") && !follows("message", "arrives", "paper", "set-for"));
        assert!(follows("letter", "is-read", "task", "make") && follows("paper", "renewal-nears", "none", "tell") && !by_engine("letter", "read"));
        // Phase 2: a notice and a task from a model after calls, tasks and events; the task a sent message was for, done.
        assert!(follows("message", "arrives", "task", "make") && follows("call", "is-missed", "task", "make") && follows("task", "is-done", "none", "tell") && follows("event", "moves", "task", "make"));
        assert!(follows("message", "is-sent", "task", "mark-done") && !follows("message", "is-sent", "message", "keep-attachments") && !follows("call", "rings", "none", "tell"));
        assert!(follows("call", "voicemail", "task", "call-back") && !phase_one("call", "voicemail", "task", "call-back"));
        assert!(follows("call", "is-missed", "task", "call-back") && follows("call", "is-answered", "task", "mark-done") && !follows("call", "rings", "task", "call-back"));
        assert!(!follows("call", "is-answered", "task", "call-back") && !follows("call", "is-missed", "task", "mark-done") && !follows("call", "ends", "task", "call-back"), "an answered call never makes a \"Missed call\" task");
        assert!(follows("invoice", "is-partly-paid", "movement", "plan") && !follows("clock", "moment-begins", "movement", "plan") && !follows("text", "arrives", "movement", "plan"), "a planned movement never from the clock nor a text (B5)");
        assert!(!follows("message", "arrives", "task", "call-back"));
        assert!(follows("call", "rings", "call", "decline") && !by_engine("call", "decline"));
        for writes in [Writes::Send, Writes::Pay, Writes::Setting, Writes::Health] {
            assert!(forbidden(writes).is_some(), "{writes:?}");
        }
        // Phase 7: a message into its trash and an automatic reply, on the server at each fetch (the word of 9 December 2026).
        assert_eq!(of("message").and_then(|m| m.action("trash")).map(|a| forbidden(a.writes)), Some(None));
        assert_eq!(of("message").and_then(|m| m.action("auto-reply")).map(|a| (forbidden(a.writes), a.undo)), Some((None, false)), "a sent reply cannot be taken back");
        assert_eq!(after("message", "auto-reply"), ["message/arrives"]);
        // Each field's tests are ones a condition can read, its choices unique.
        for t in TYPES {
            for f in t.fields {
                assert!(!f.tests.is_empty(), "{}.{}", t.id, f.id);
                let mut ids: Vec<&str> = f.choices.iter().map(|c| c.id).collect();
                ids.dedup();
                assert_eq!(ids.len(), f.choices.len());
            }
        }
        assert_eq!(of("task").and_then(|t| t.action("make")).and_then(|a| a.param("title")).map(|p| p.from), Some(&["subject", "title", "name"][..]), "a message's subject, a task's, an event's or a note's title, a card's name");
        // The call presets: two run by the engine, offered to copy; the screening's never.
        let presets = presets();
        let of_id = |id: &str| presets.iter().find(|p| p.id == id).unwrap();
        for id in ["missed-call-task", "call-closes-task"] {
            assert!(of_id(id).offered && of_id(id).runs == "engine" && of_id(id).rule.problem().is_none(), "{id}");
        }
        assert!(!of_id("calls-screened").offered && of_id("calls-screened").runs == "as-today");
    }

    /// From an example, a friend at a webmail, or someone with a card, is
    /// named by their address; an office by its domain.
    #[test]
    fn an_example_names_a_person_by_address_and_an_office_by_domain() {
        let shared = vec!["gmail.com".to_string()];
        let friend = sender_condition("gmail.com", Some("ann@gmail.com".into()), &shared, false);
        assert_eq!((friend.field.as_str(), friend.value.join(",")), ("sender", "ann@gmail.com".to_string()));
        let known = sender_condition("smallshop.example", Some("bob@smallshop.example".into()), &shared, true);
        assert_eq!(known.field, "sender");
        let office = sender_condition("Impots.Example", Some("no-reply@impots.example".into()), &shared, false);
        assert_eq!((office.field.as_str(), office.value.join(",")), ("sender-domain", "impots.example".to_string()));
        // A provider only the brand data's list names (MISP's, merged into `brands.shared`, 15 December 2026):
        // a friend there is named by address too, never "everyone at freenet.de".
        let words = crate::words::Words::builtin();
        let friend = sender_condition("freenet.de", Some("ami@freenet.de".into()), &words.brands.shared, false);
        assert_eq!((friend.field.as_str(), friend.value.join(",")), ("sender", "ami@freenet.de".to_string()));
    }

    /// Every setting a preset names, its own switch or a parameter's, is one
    /// Sioul declares on some page (`settings::for_view`): a preset's link to
    /// where it is set never points at nothing (the view's review, must-fix 8).
    #[test]
    fn every_preset_s_setting_is_declared() {
        let config: crate::config::Config = toml::from_str("case_store = \"~/Notes\"\n[[account]]\nid = \"a\"\nkind = \"imap\"\naddress = \"jane@example.org\"\n").unwrap();
        let tr = crate::i18n::Translator::new("en");
        let pages = ["accounts", "agenda", "bitwarden", "contacts", "general", "letters", "mail", "money", "notes", "papers", "parameters", "porch", "reading", "senders", "sites", "supplies", "tasks", "texts"];
        let declared: std::collections::BTreeSet<String> = pages.iter().flat_map(|page| crate::settings::for_view(page, &config, &tr, &[("acct/plan".into(), "Plan".into())], None)).map(|s| s.key).collect();
        let named: Vec<(&str, &str)> = presets().iter().flat_map(|p| p.setting.iter().copied().chain(p.params.iter().map(|q| q.key)).map(move |key| (p.id, key)).collect::<Vec<_>>()).collect();
        assert!(!named.is_empty());
        for (preset, key) in named {
            assert!(declared.contains(key), "{preset}: {key} is declared on no page");
        }
    }

    /// Health's errands and a medicine's stock (K.1 to K.8) are
    /// presets their own module runs: declared, kept beside the engine, never
    /// offered as a rule, each with a switch of its own that is on until
    /// turned off on the Rules page, and off means off.
    #[test]
    fn the_health_presets_are_run_by_their_module() {
        use crate::wiring::call;
        let presets = presets();
        let fresh = crate::config::Config::default();
        for id in crate::healthsupplies::PRESETS {
            let preset = presets.iter().find(|p| p.id == id).unwrap_or_else(|| panic!("{id} is declared"));
            assert!(preset.entry.starts_with("K."), "{id}: {}", preset.entry);
            assert!(RUN_ELSEWHERE.contains(&id) && preset.runs == "as-today" && !preset.offered && !BY_ENGINE.contains(&id), "{id}");
            assert_eq!(call::kept_by_module(&fresh, preset), Some(call::KeptByModule { on: true, switch: None, open: None }), "{id}: on as shipped, its switch its own");
            let off: crate::config::Config = toml::from_str(&format!("[presets.{id}]\non = false\n")).unwrap();
            assert_eq!(call::kept_by_module(&off, preset).map(|kept| kept.on), Some(false), "{id}: off means off");
            assert!(!call::preset_on(&off, id) && call::preset_on(&fresh, id), "{id}");
        }
        let all_off: String = crate::healthsupplies::PRESETS.iter().map(|id| format!("[presets.{id}]\non = false\n")).collect();
        let none = crate::healthsupplies::Presets::of(&toml::from_str(&all_off).unwrap());
        assert_eq!(none, crate::healthsupplies::Presets { renewal: None, refill_by_rhythm: None, refill_by_stock: None, renewal_by_stock: None, refill_free: None, counts: None, expired_returned: false, returned_counted: false });
    }

    /// Every name the catalogue gives exists in English and French.
    #[test]
    fn every_declaration_is_named_in_both_languages() {
        for language in ["en", "fr"] {
            let tr = Translator::new(language);
            let catalogue = serde_json::to_string(&catalogue(&tr)).unwrap();
            assert!(!catalogue.contains("rules-"), "{language}: a name missing in {catalogue}");
        }
    }
}
