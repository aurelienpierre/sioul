// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Each data type's fields, and how agents reach each one (the standing rule
//! of 12 December 2026: every field of every data type the person opened to
//! agents is read and written through MCP; docs/mcp.md, "Every field").
//!
//! A type's table starts from the struct the window's form writes
//! (`tasks::TaskEdit`, `agenda::EventEdit`, `contacts::ContactEdit`, and a
//! person's `persons::Person`, which the household's store writes whole),
//! read when Sioul is built with
//! each field's documentation (`build.rs`, `record-fields.json`): a field
//! added to the form is in the table at once, read and written, and the
//! guard test of `sioul mcp` fails until its tools read and write it. Beside
//! the form's fields come the facts of the record the form does not hold
//! (its UID, its list, when it was made): every field of the struct Sioul
//! reads from the item's file (`tasks::Task`, `agenda::EventRef`) has its
//! place in the table, under its own name or the record's (`read_as`).
//!
//! Each field is one of three: read and written; read only, with the reason
//! (computed, stamped by Sioul, or written by a tool of its own); internal,
//! with the reason (Sioul's own working value, never the person's data).
//! Where a field read and written is not written by the form's own path, the
//! table says where it is (`Field::written`): a task's time as its time
//! block, a wait's gap in the task waited for, a meeting's own time in the
//! person's own file.
//!
//! The person's switches for agents (`SWITCHES`: whether a person, their
//! health, the person's own health reach agents) are read only in every
//! table that has them: agents never change their own access.
//!
//! The types without a table yet are listed in `KNOWN_GAPS`, each with the
//! step of the plan that brings it (`mcp/field-audit/plan.md`): the guard
//! test lets them pass, and fails once one has a table and is still listed.

use serde::Serialize;
use serde_json::Value;

/// How agents reach a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Access {
    /// Read and written through MCP.
    ReadWrite,
    /// Read through MCP, never written through a type's fields: computed,
    /// stamped by Sioul at each change, or written by a tool of its own.
    ReadOnly,
    /// Sioul's own working value, never given to agents.
    Internal,
}

/// One field of a data type, as agents reach it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Field {
    /// Its name in the record agents read and write (the form's, as serde writes it).
    pub name: String,
    pub access: Access,
    /// Why it is read only or internal; "" for a field read and written.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub reason: String,
    /// Where it is written when the form's own path does not write it ("" when it does).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub written: String,
    /// What it holds: its documentation in the form's struct, or the table's words for a fact beside it.
    pub about: String,
    /// Its Rust type, as written (`String`, `Vec<Link>`, `Option<bool>`).
    pub shape: String,
    /// One of the form's fields (true), or a fact of the record beside them.
    pub in_form: bool,
}

/// Every data type Sioul keeps, by the name its table has or will have.
pub const TYPES: &[&str] = &[
    "task", "event", "routine", "reminder", "project", "time", "timer", "background", "background-stretch", "link", "calendar", "contact", "person", "message", "draft", "text", "call", "phone-message", "note", "bookmark", "capture", "paper", "letter", "contract", "supply", "health", "device", "site", "money-account", "budget",
    "movement", "invoice", "external-invoice", "client", "rule", "setting",
];

/// The types without a table yet, each with the step of the plan that brings
/// it (`mcp/field-audit/plan.md`, 12 December 2026): the guard test lets
/// them pass until then. Each step takes its types out of this list.
pub const KNOWN_GAPS: &[(&str, &str)] = &[
    ("money-account", "step 6: money and settings"),
    ("budget", "step 6: money and settings"),
    ("movement", "step 6: money and settings"),
    ("invoice", "step 6: money and settings"),
    ("client", "step 6: money and settings"),
    ("setting", "step 6: money and settings"),
    ("rule", "step 6: money and settings"),
    ("text", "step 8: texts, calls, notes, bookmarks, sites, devices"),
    ("call", "step 8: texts, calls, notes, bookmarks, sites, devices"),
    ("phone-message", "step 8: texts, calls, notes, bookmarks, sites, devices"),
    ("note", "step 8: texts, calls, notes, bookmarks, sites, devices"),
    ("bookmark", "step 8: texts, calls, notes, bookmarks, sites, devices"),
    ("capture", "step 8: texts, calls, notes, bookmarks, sites, devices"),
    ("site", "step 8: texts, calls, notes, bookmarks, sites, devices"),
    ("device", "step 8: texts, calls, notes, bookmarks, sites, devices"),
    ("health", "step 9: the Agents page and its switches (the person's own health)"),
];

/// The records' catalogue, made when Sioul is built (`build.rs`).
const CATALOGUE: &str = include_str!(concat!(env!("OUT_DIR"), "/record-fields.json"));

use Access::{Internal, ReadOnly, ReadWrite};

/// A rule for one of the form's fields whose reach is not plain: (name, access, reason, where it is written).
type FormRule = (&'static str, Access, &'static str, &'static str);

/// A fact of the record beside the form: (name, access, shape, what it holds, reason, where it is written).
type Fact = (&'static str, Access, &'static str, &'static str, &'static str, &'static str);

const PAIRING: &str = "Written by the pairing of a task and its appointment (attach_to_event, detach_from_event, task_to_event, and Sioul when the appointment is over).";

const TASK_FORM: &[FormRule] = &[
    ("at", ReadWrite, "", "As its time block, as the window's “Do at…” makes it: the time it is planned at, \"\" to leave it to the plan."),
    ("status", ReadWrite, "", "As the window ticks it: a repeating task done moves to its next turn; done, what it planned to use is noted."),
    ("parent", ReadWrite, "", "As the window makes a step: moved into the bigger task's list with its own steps, after its other steps; \"\" a task of its own again."),
    ("felt", ReadWrite, "", "As today's rating, as the window's “How was it?”: each day's kept, the newest last (felt_days)."),
    ("wait_gaps", ReadWrite, "", "In the task waited for, as the window writes a wait with a gap (RELATED-TO;RELTYPE=FINISHTOSTART;GAP=…): minutes by the UID waited for."),
    ("wait_months", ReadWrite, "", "In the task waited for, as wait_gaps, for a wait in calendar months."),
    ("wait_at_most", ReadWrite, "", "In the task waited for, beside its gap (X-SIOUL-GAP-MAX): the wait's longest time, minutes by the UID waited for; only longer than its least counts."),
    ("wait_at_end", ReadWrite, "", "In the task waited for, beside its gap (X-SIOUL-GAP-END): what happens when the wait ends, \"tell\" (unsaid), \"ring\" or \"quiet\", by the UID waited for."),
    ("sort_order", ReadOnly, "A step's place among its bigger task's steps: move_step changes it, after or before another step.", ""),
];

const TASK_FACTS: &[Fact] = &[
    ("uid", ReadOnly, "String", "Its UID; its address is sioul:task/<uid>.", "Sioul makes it with the task, once.", ""),
    ("file", Internal, "String", "Its file on this computer.", "Sioul's own handle on the task: its address names it.", ""),
    ("list", ReadWrite, "String", "Its task list, as account/id.", "", "Moved there with its steps through Sioul's move journal, as update_task's list."),
    ("list_name", ReadOnly, "String", "Its list's name.", "The list's own name: agenda_settings gives the lists.", ""),
    ("list_color", ReadOnly, "Option<String>", "Its list's colour.", "The list's own colour.", ""),
    ("read_only", ReadOnly, "bool", "Its list can only be read.", "Its server's: a list that can only be read is never written.", ""),
    ("done_on", ReadWrite, "String", "When it was done (COMPLETED), in the person's time zone; \"\" while it is not done.", "", "Its COMPLETED time, for a task done, as complete_task's done_on: never later than now."),
    ("block_minutes", ReadWrite, "u32", "How long its time block lasts, in minutes; 0 without a time.", "", "Its time block's length, as update_task's block_minutes."),
    ("estimate_first", ReadOnly, "Option<u32>", "The first estimate it was given (X-SIOUL-ESTIMATE-FIRST).", "Written once, with its first estimate: what the time spent is compared with.", ""),
    ("felt_days", ReadOnly, "Vec<Felt>", "How it went, one rating per day, the newest last, five at most.", "felt writes today's rating.", ""),
    ("relations", ReadOnly, "Vec<Relation>", "Its RELATED-TO lines as read: its bigger task, its waits and what other programs wrote.", "parent and waits_for write its bigger task and its waits; other kinds are other programs'.", ""),
    ("created", ReadOnly, "i64", "When it was made (CREATED), Unix seconds.", "Stamped by Sioul when the task is made.", ""),
    ("modified", ReadOnly, "i64", "When it was last changed (LAST-MODIFIED), Unix seconds.", "Stamped by Sioul at each change.", ""),
    ("appointment", ReadOnly, "Option<String>", "The appointment it prepares, sioul:event/<uid>.", PAIRING, ""),
    ("occurrence", ReadOnly, "String", "The time of a repeating appointment it is tied to.", PAIRING, ""),
    ("due_written", ReadOnly, "String", "The date asked the pairing wrote.", PAIRING, ""),
    ("after_appointment", ReadOnly, "bool", "A step that comes after its appointment (X-SIOUL-ANCHOR:AFTER).", PAIRING, ""),
    ("appointment_from", ReadWrite, "String", "From when it can be done, relative to its appointment (X-SIOUL-ANCHOR;FROM=…): START, END, or a day from the appointment's and an hour, as -P1D@1900 (the day before at 19:00); \"\" unsaid (free now before it, from its end after it).", "", "On its anchor line, for a task tied to an appointment: its start (DTSTART) written from it, followed when that time moves (pairs::set_window)."),
    ("appointment_by", ReadWrite, "String", "By when it is done, relative to its appointment (X-SIOUL-ANCHOR;BY=…): START, END, or a day and an hour, as P0D@1000 (the same day at 10:00); \"\" unsaid (by the appointment's start before it).", "", "On its anchor line, for a task tied to an appointment: its date asked (DUE) written from it, followed when that time moves (pairs::set_window)."),
    ("template", ReadOnly, "String", "The template it is a turn of, made for one time or one day of an appointment (X-SIOUL-TEMPLATE): the template's UID; \"\" for any other task.", "Written once by the rule « Avant chaque fois » that made it (task/call-template).", ""),
    ("set_aside", ReadOnly, "String", "Set aside by itself once its appointment was over: that appointment's UID.", PAIRING, ""),
    ("brought_back", ReadOnly, "bool", "Brought back since it was set aside.", PAIRING, ""),
    ("set_aside_end", ReadOnly, "i64", "The appointment's end when it set the task aside, Unix seconds.", PAIRING, ""),
    ("untied", ReadOnly, "Vec<String>", "The appointments it was untied from whose event could not be written.", PAIRING, ""),
    ("holder", ReadWrite, "Option<Holder>", "Who takes a child's task: name, address, answer (needs-action, accepted, declined), since, back.", "", "As the child's page answers who takes it: its holder line (X-SIOUL-TAKEN-BY), in a child's list only, for the person or the child's other parent, stamped now; null takes it off. The other parent is never asked by mail from here."),
    ("elsewhere", ReadOnly, "bool", "Someone else takes it, or nobody yet, in a child's list.", "Computed from the child's holders.", ""),
    ("for_others", ReadOnly, "bool", "Assigned to others alone: it names people and none is the person, or it is a step naming nobody of such a task; never in the plan.", "Computed from assigned_to and the person's own cards and addresses; change assigned_to to change it.", ""),
    ("not_yours", ReadOnly, "bool", "Not the person's: assigned to others alone, or to nobody in a list someone else shares with the person; never in the plan, shown when list_tasks asks for anyone.", "Computed from assigned_to, the person's own cards and addresses, and whose the list is; change assigned_to to change it.", ""),
    ("supplies_used", ReadWrite, "Vec<Use>", "What it used, once done.", "", "As the window's “What it used” puts it right, for a task done: its lines of what it used written anew (a supply it planned and not given, at 0), the stock following (supplies::with_used, settle)."),
    ("used_said", ReadOnly, "bool", "It says what it used.", "Noted with supplies_used.", ""),
    ("resupply", ReadOnly, "String", "The supply a resupply task refills.", "Written by Sioul when it makes the resupply task.", ""),
    ("origin", ReadOnly, "String", "The message a project's route made it from (mid:…).", "Written once by the route that made it.", ""),
    ("brought", ReadOnly, "Option<About>", "What an extension brought it from: the service's state, labels, people assigned.", "The service's own: changed there.", ""),
    ("series_day", ReadOnly, "Option<Date>", "The day a series on fixed dates was made for (X-SIOUL-SERIES-DAY): each turn is counted from it, clamped to the month.", "Written when a turn ends; editing the dates or the repeat starts a new series.", ""),
    ("turn", ReadOnly, "Option<Turn>", "Its last turn: how it ended (done, skipped), the day it was for, when (X-SIOUL-TURN-ENDED).", "Written when a turn ends: complete_task, or put_off until tomorrow on a turn that skips.", ""),
    ("meaning_on", ReadWrite, "Option<(Date, Meaning)>", "Self-care or chore said for one turn (X-SIOUL-MEANING dated).", "", "As the card's pill says it for a turn: [day, \"care\" or \"chore\"], the line of any other day dropped (one turn is open at a time); null, or [day, \"\"], takes it off (tasks::set_meaning_on)."),
    ("long_on", ReadWrite, "Option<(Date, bool)>", "The version chosen for one turn, true for the long one (X-SIOUL-LENGTH dated).", "", "As the card's length pill chooses it for a turn: [day, true] for the long version, [day, false] for the short one; null takes the choice off (tasks::set_long_on)."),
    ("optional_on", ReadWrite, "Option<Date>", "The day it is free for: offered, never laid (X-SIOUL-OPTIONAL-ON).", "", "Written by the rules when the turn of what waited for it is skipped (turn-skipped-frees-first); written here as a day, YYYY-MM-DD, null taking it off (tasks::set_optional_on)."),
];

/// The task's read fields (`tasks::Task`) under another name in the record.
const TASK_READ_AS: &[(&str, &str)] = &[("key", "file"), ("completed", "done_on"), ("felt", "felt_days"), ("after", "after_appointment"), ("tie_from", "appointment_from"), ("tie_by", "appointment_by"), ("template_of", "template"), ("list", "list_name"), ("list_id", "list"), ("color", "list_color")];

const EVENT_FORM: &[FormRule] = &[
    ("start", ReadWrite, "", "In the person's time zone; its own clock is `clock`."),
    ("end", ReadWrite, "", "In the person's time zone; its own clock is `clock`."),
    ("margins", ReadWrite, "", "For a meeting with others, in the person's own file (own_time), never in the meeting."),
    ("demands", ReadWrite, "", "For a meeting with others, in the person's own file (own_time), never in the meeting."),
    ("remind", ReadWrite, "", "For a meeting with others, in the person's own file (own_time), never in the meeting."),
    ("for_you", ReadWrite, "", "Its own line (X-SIOUL-FOR-YOU); for a meeting with others, in the person's own file (own_time), never in the meeting."),
];

const MEETING: &str = "A meeting with others is never written here: its server would tell every guest.";

const EVENT_FACTS: &[Fact] = &[
    ("uid", ReadOnly, "String", "Its UID; its address is sioul:event/<uid>.", "Sioul makes it with the event, once.", ""),
    ("file", Internal, "String", "Its file on this computer.", "Sioul's own handle on the event: its address names it.", ""),
    ("calendar", ReadWrite, "String", "Its calendar, as account/id.", "", "Moved there through Sioul's move journal, as update_event's calendar."),
    ("calendar_name", ReadOnly, "String", "Its calendar's name.", "The calendar's own name: agenda_settings gives the calendars.", ""),
    ("read_only", ReadOnly, "bool", "Its calendar can only be read.", "Its server's: a calendar that can only be read is never written.", ""),
    ("status", ReadWrite, "String", "\"confirmed\", \"tentative\", \"cancelled\", or \"\" when it says none (STATUS).", "", "Its main event's STATUS line, as the event card's chooser writes it."),
    ("categories", ReadWrite, "Vec<String>", "Its categories (CATEGORIES).", "", "Its main event's CATEGORIES line."),
    ("projects", ReadWrite, "Vec<String>", "Its projects, by id (REFID).", "", "Its main event's REFID lines; each project open to agents."),
    ("links", ReadOnly, "Vec<Link>", "What it points at (LINK): notes, messages, tasks, web pages.", "link and unlink make and undo ties, wherever they are written.", ""),
    ("relations", ReadOnly, "Vec<Relation>", "Its RELATED-TO lines.", "Written by the pairing and by other programs.", ""),
    ("contacts", ReadOnly, "Vec<String>", "The cards it is with (CONTACT), by address.", "link and unlink tie and untie a contact.", ""),
    ("participants", ReadOnly, "Vec<Participant>", "Its organizer and guests, with each guest's answer.", MEETING, ""),
    ("with_others", ReadOnly, "bool", "A meeting with others: a guest who is not the person, or an organizer who is not the person beside a guest.", "Computed from its guests and organizer.", ""),
    ("task_block", ReadOnly, "bool", "The time block of a task (X-SIOUL-TASK).", "Written with its task: update_task's at and block_minutes move it.", ""),
    ("leg_of", ReadOnly, "Option<Anchor>", "For a leg (a ride or a walk), the appointment it is before or after.", "Made by add_event with anchor; it moves with its appointment.", ""),
    ("recurring", ReadOnly, "bool", "It comes back (RRULE, RDATE).", "Computed from repeat and the dates another program added.", ""),
    ("created", ReadOnly, "i64", "When it was made (CREATED), Unix seconds; 0 when unsaid.", "Stamped by Sioul when the event is made.", ""),
    ("modified", ReadOnly, "i64", "When it was last changed (LAST-MODIFIED, else DTSTAMP), Unix seconds; 0 when unsaid: what the rules name a move by.", "Stamped by Sioul, and by most programs, at each change.", ""),
];

/// The event's read fields (`agenda::EventRef`) under another name in the record.
const EVENT_READ_AS: &[(&str, &str)] = &[
    ("key", "file"),
    ("summary", "title"),
    ("related", "relations"),
    ("people", "participants"),
    ("guests", "participants"),
    ("cancelled", "status"),
    ("tentative", "status"),
    ("task", "task_block"),
    ("anchor", "leg_of"),
];

/// The service keeps it: changed at the service, never here (phase 1 of the external invoices).
const SERVICE: &str = "The service's own (its extension brings it): change it at the service; update_external_invoice says so.";

/// An external invoice (`invoice::external::Record`, an extension's, issued
/// at a service): every field of its record, the service's alone, read
/// only; the person's own beside them (its client, project and appointment,
/// "not this one", a note), read and written by update_external_invoice,
/// never in the record.
const EXTERNAL_FACTS: &[Fact] = &[
    ("address", ReadOnly, "String", "Its address, sioul:external-invoice/<extension>/<key>.", "Made from the extension and the service's id, the same on every device.", ""),
    ("source", ReadOnly, "String", "Where it comes from, as Sioul names the extension (\"Pennylane\").", "The extension's id, capitalised.", ""),
    ("format", Internal, "u32", "Its record's format.", "Sioul's own: which Sioul wrote the record.", ""),
    ("extension", ReadOnly, "String", "The extension that brought it.", SERVICE, ""),
    ("id", ReadOnly, "String", "The service's own id of it.", SERVICE, ""),
    ("number", ReadOnly, "String", "Its number at the service; \"\" for a draft.", SERVICE, ""),
    ("kind", ReadOnly, "String", "invoice or credit-note.", SERVICE, ""),
    ("draft", ReadOnly, "bool", "A draft at the service, not numbered yet.", SERVICE, ""),
    ("state", ReadOnly, "String", "The service's own word for where it stands (paid, late, upcoming…).", SERVICE, ""),
    ("status", ReadOnly, "String", "Where it stands in Sioul's words: draft, unpaid (not paid yet, never late), partly-paid, paid, cancelled, credit-note, other (a state of the service's that says neither paid nor waiting for payment).", "Computed from the service's state.", ""),
    ("date", ReadOnly, "String", "Its day, 2026-11-20.", SERVICE, ""),
    ("due", ReadOnly, "String", "When payment is due.", SERVICE, ""),
    ("service_from", ReadOnly, "String", "The first day of the service it bills.", SERVICE, ""),
    ("service_to", ReadOnly, "String", "The last day of the service it bills.", SERVICE, ""),
    ("currency", ReadOnly, "String", "Its currency, three letters.", SERVICE, ""),
    ("total", ReadOnly, "String", "Its total with tax, a decimal string as the service wrote it.", SERVICE, ""),
    ("before_tax", ReadOnly, "String", "Its total before tax.", SERVICE, ""),
    ("tax", ReadOnly, "String", "Its tax.", SERVICE, ""),
    ("left", ReadOnly, "String", "What is left to pay.", SERVICE, ""),
    ("paid", ReadOnly, "bool", "Paid, as the service says.", SERVICE, ""),
    ("paid_on", ReadOnly, "Vec<String>", "The days of the payments the service matched.", SERVICE, ""),
    ("label", ReadOnly, "String", "Its label at the service.", SERVICE, ""),
    ("customer", ReadOnly, "String", "The mark of the customer's card (the extension's person), never the service's id.", "Made by Sioul from the service's customer.", ""),
    ("customer_name", ReadOnly, "String", "The customer's name as the service writes it.", SERVICE, ""),
    ("credits", ReadOnly, "String", "The invoice a credit note answers, by its key.", SERVICE, ""),
    ("external_reference", ReadOnly, "String", "Its external reference at the service.", SERVICE, ""),
    ("purchase_order", ReadOnly, "String", "The purchase order it answers.", SERVICE, ""),
    ("e_invoicing", ReadOnly, "String", "The service's word for its electronic sending.", SERVICE, ""),
    ("factur_x", ReadOnly, "bool", "The service says its PDF carries Factur-X.", SERVICE, ""),
    ("updated", ReadOnly, "String", "Its last change at the service.", SERVICE, ""),
    ("file_name", ReadOnly, "String", "Its PDF's name as the service gave it.", SERVICE, ""),
    ("file_sha256", ReadOnly, "String", "The SHA-256 of the PDF kept beside it; \"\" while none is kept.", "Sioul's own hash of the file it fetched.", ""),
    ("has_file", ReadOnly, "bool", "Its PDF is kept on this device.", "Computed from the file kept.", ""),
    ("gone", ReadOnly, "bool", "No longer at the service: a numbered invoice stays, marked so.", "Written by Sioul when a whole read no longer finds it.", ""),
    ("lines", ReadOnly, "Vec<Line>", "Its lines: label, description, quantity, unit, unit price, the service's VAT code, amount, discount.", SERVICE, ""),
    ("client", ReadWrite, "Tie", "Its client: tied by the person (hand), found by the customer's card (found), offered by a name (offered), or none.", "", "In the client's tie files, as the window's This one writes it; never in the record."),
    ("contact", ReadOnly, "String", "The card it bills, by its UID: the customer's card, else its client's first.", "Computed from its client and the customer's card.", ""),
    ("project", ReadWrite, "Tie", "Its project: tied by the person, found (the one open project of its client), or offered (several).", "", "As a tie in Sioul's links (link), as the window's This one writes it."),
    ("event", ReadWrite, "Tie", "Its appointment: tied by the person, found (its client's one appointment on its days), or offered.", "", "As a tie in Sioul's links (link), as the window's This one writes it."),
    ("not_this", ReadWrite, "Vec<String>", "What the person said it is not tied to (\"not this one\"): clients', projects', appointments' addresses.", "", "In the invoices' life files ([[refused]]), the latest said winning on every device."),
    ("others", ReadOnly, "Vec<String>", "Tasks and other things tied to it by hand, by their addresses.", "link and unlink make and undo ties.", ""),
    ("conflicts", ReadOnly, "Vec<String>", "What is at odds, in words (another client, a number of the person's own, no PDF yet…).", "Computed each time it is read.", ""),
    ("note", ReadWrite, "String", "The person's note on it; \"\" none.", "", "In the invoices' life files ([[note]]), the latest said winning on every device."),
];

/// The person's switches for agents, wherever a table has them: read, never
/// written by an agent (agents never change their own access; set on the
/// person's page). Not checked for staleness: a table holds those it has.
pub const SWITCHES: &[&str] = &["agents", "agents_health", "health_to_agents"];

const SWITCH: &str = "The person's own switch for agents, set on the person's page: agents never change their own access.";

const CONTACT_FORM: &[FormRule] = &[
    ("parts", ReadWrite, "", "N's parts (prefix, given, additional, family, suffix), as the card's form writes them; additional left out keeps the card's."),
    ("categories", ReadWrite, "", "Its CATEGORIES, what address books show as groups: all of them, each once; [] takes them off."),
    ("book", ReadWrite, "", "A new card goes into that book; a card moves there through Sioul's move journal, as the card's chooser moves it."),
];

const CONTACT_FACTS: &[Fact] = &[
    ("uid", ReadOnly, "String", "Its UID; its address is sioul:contact/<uid>.", "The card's own, made once with it.", ""),
    ("file", Internal, "String", "Its file on this computer.", "Sioul's own handle on the card: its address names it.", ""),
    ("book_name", ReadOnly, "String", "Its address book's name.", "The book's own name.", ""),
    ("read_only", ReadOnly, "bool", "Its address book can only be read.", "Its server's: a card in a book that can only be read is never written.", ""),
    ("photo", ReadOnly, "String", "Its picture, a file in Sioul's cache (file://…); \"\" without one.", "The window never writes a card's picture: other programs set it, Sioul shows it.", ""),
    ("photo_web", ReadOnly, "String", "The web address of a picture the card names, while no copy of it is kept.", "The window loads it only when the person asks, and writes no picture.", ""),
    ("hours", ReadWrite, "CardHours", "Its opening hours, when it is an office's: open and phone (each value, source, checked, holidays_open, updated: the source's own day, reference: the source's id of its record, page: its page there), other (another source's hours shown beside those followed, never counted), the free line (note), a second line's text (extra).", "", "Through the card's writer for hours (contacts::with_hours), as its hours form saves them: a second line's text joins the free line; its open calls and outings are ticked “Needs an open office” when it gets hours for the first time."),
    ("kind", ReadWrite, "String", "What the card says it is: \"org\" for an organisation's, \"person\" for a person's, \"\" when it says neither.", "", "\"org\" only, as the window's “This is an office, a shop or a practice” marks it (contacts::as_office), in its version's own way; a mark is taken back with Undo."),
    ("persons", ReadOnly, "Vec<String>", "The persons of the household this card is, by address (sioul:person/<id>): those open to agents.", "Written on the person's side: the person's cards (update_profile).", ""),
    ("other_lines", ReadOnly, "Vec<String>", "The card's other lines as written (GENDER, NICKNAME, IMPP, RELATED, another program's lines…), its picture's left out.", "Kept byte for byte by every write: the window shows and edits none of them.", ""),
];

/// The contact's read fields (`contacts::Contact`) under another name in the record.
const CONTACT_READ_AS: &[(&str, &str)] = &[("key", "file"), ("book", "book_name"), ("place", "book"), ("prefix", "parts"), ("given", "parts"), ("additional", "parts"), ("family", "parts"), ("suffix", "parts"), ("card", "kind")];

const PERSON_FORM: &[FormRule] = &[
    ("name", ReadWrite, "", "A person of the household keeps one, never two persons of the same side by one name; yours may be empty."),
    ("relation", ReadWrite, "", "child, parent, partner, kin, helped, other-parent, or \"\" (in the household, nothing more said); the person's own is never changed."),
    ("cards", ReadWrite, "", "Each a card's UID, open to agents; a card is one person's at a time: given here, it leaves whoever had it, as the person's page links a card."),
    ("of", ReadWrite, "", "For a child's other parent alone: their children, by id."),
    ("phones", ReadWrite, "", "Each entry under its id: {label, value, order}; a key that is no id gets one of its own; null takes an entry out."),
    ("emails", ReadWrite, "", "As phones."),
    ("places", ReadWrite, "", "As phones: {label, name, lines, postcode, city, state, country, order}, the country an ISO 3166-1 code."),
    ("signature", ReadWrite, "", "A PNG in base64 (or a data URL), made transparent and cropped as the window makes it, as update_profile's own `signature`; \"\" or null takes it out; what is no picture is refused."),
    ("handed", ReadOnly, "Sioul's mark of the hand-over notice said on a child's page (16, then 18): set once the window has said it.", ""),
    ("other", ReadOnly, "What a later version of Sioul writes in the person's table: kept as it is, written by that version.", ""),
];

const PERSON_FACTS: &[Fact] = &[("id", ReadOnly, "String", "Its id; its address is sioul:person/<id>, sioul:person/me for the person.", "Made once with the person.", "")];

const TIME_FORM: &[FormRule] = &[
    ("id", ReadOnly, "Given once when the time is noted: every device knows the stretch by it.", ""),
    ("invoice", ReadOnly, "Written when an invoice bills it (draft_invoice, the window's invoices): billed time stays as billed.", ""),
    ("kind", ReadOnly, "How its minutes were known: measured by the timer, typed by hand (add_time), corrected once its minutes change by hand (update_time).", ""),
    ("start", ReadWrite, "", "Unix seconds; `when` says it in the person's time zone. Moved to another month, it is written there first, then taken out of its old month."),
    ("minutes", ReadWrite, "", "Whole minutes, one at least: a stretch the timer measured becomes corrected (docs/capacity.md)."),
];

const TIME_FACTS: &[Fact] = &[
    ("key", ReadOnly, "String", "What update_time and delete_time name it by: its id, or for time an older Sioul noted without one, when it began, for what and how long.", "Its id, or worked out from what it holds.", ""),
    ("when", ReadOnly, "String", "When it began, in the person's time zone (2026-10-05T09:00).", "start said as a day and a time: start writes it.", ""),
    ("title", ReadOnly, "String", "What it was given to: its task's title, else its project's.", "Its task's or its project's own title.", ""),
];

const TIMER: &str = "Set by the timer tool as the window's buttons set it: start (its task, the minutes chosen, busy as its task says), pause and resume, extend (more minutes), stop (the stretch then noted, read through time).";

const TIMER_FORM: &[FormRule] = &[
    ("task", ReadOnly, TIMER, ""),
    ("start", ReadOnly, TIMER, ""),
    ("planned", ReadOnly, TIMER, ""),
    ("paused_at", ReadOnly, TIMER, ""),
    ("paused", ReadOnly, TIMER, ""),
    ("busy", ReadOnly, TIMER, ""),
];

const TIMER_FACTS: &[Fact] = &[
    ("elapsed", ReadOnly, "u32", "Whole minutes of focus so far, the pauses left out.", "Computed from start and the pauses.", ""),
    ("title", ReadOnly, "String", "Its task's title.", "Its task's own title.", ""),
];

/// A task in the background (`background::Held`, TODO 15p): every field
/// read and written (the timer tool's `background` action merges `fields`
/// over it, as the window's menu sets them).
const BACKGROUND_FORM: &[FormRule] = &[
    ("since", ReadWrite, "", "Set when it goes in the background (timer, action background); a stretch counts from it."),
    ("back_at", ReadWrite, "", "Set by timer's background (minutes or at) and more: the person is called back then, once, by the preset background-asks-told."),
    ("asks", ReadWrite, "", "Set by timer's ask: someone else's words, plain text, cut to one line."),
];

const BACKGROUND_FACTS: &[Fact] = &[
    ("task", ReadOnly, "String", "The task in the background, its UID.", "What names the entry: timer's background puts a task there, back and leave take it out.", ""),
    ("title", ReadOnly, "String", "Its task's title.", "Its task's own title.", ""),
    ("when", ReadOnly, "String", "When it went in the background, in the person's time zone.", "since said as a day and a time: since writes it.", ""),
];

/// A stretch a task spent in the background (`background::Stretch`): every
/// field read and written (the timer tool's `stretch` action), its id read only.
const BACKGROUND_STRETCH_FORM: &[FormRule] = &[("minutes", ReadWrite, "", "Whole minutes; never a session's, so never billed nor counted in the task's own minutes.")];

const BACKGROUND_STRETCH_FACTS: &[Fact] = &[
    ("id", ReadOnly, "String", "Its id, given once when it is kept: what timer's stretch action names it by.", "Given once when it is kept.", ""),
    ("title", ReadOnly, "String", "Its task's title.", "Its task's own title.", ""),
    ("when", ReadOnly, "String", "When it began, in the person's time zone.", "start said as a day and a time: start writes it.", ""),
];

const ROUTINE_FORM: &[FormRule] = &[
    ("id", ReadOnly, "Made once from its title when it is added (add_routine), as the window makes it: what its runs name it by.", ""),
    ("step", ReadWrite, "", "Its steps in order, each {title, minutes, open}: open is \"\", \"porch\" or a task's address (sioul:task/<uid>); one step at least."),
];

const COMPUTED: &str = "Computed from what it is about (a task's date asked, an event and its reminder, a wait, a payment, a paper, a contract) and the reminders' settings: change that thing, and the reminder follows.";

const REMINDER_FORM: &[FormRule] = &[
    ("key", ReadOnly, "Worked out from what it is about and its date: update_reminder names it by it.", ""),
    ("kind", ReadOnly, COMPUTED, ""),
    ("at", ReadOnly, COMPUTED, ""),
    ("until", ReadOnly, COMPUTED, ""),
    ("title", ReadOnly, COMPUTED, ""),
    ("body", ReadOnly, COMPUTED, ""),
    ("target", Internal, "Sioul's own handle on what it is about (an event's file): `about` names it by its address.", ""),
    ("work", ReadOnly, COMPUTED, ""),
    ("starts", ReadOnly, COMPUTED, ""),
    ("names", ReadOnly, COMPUTED, ""),
    ("event", ReadOnly, COMPUTED, ""),
    ("source", ReadOnly, "Who asked for it: own (the person, on its thing: an event's own lead), preset (one of Sioul's automatic reminders), rule, program (another program's alarm). Change it on its thing, or in the reminders' settings.", ""),
    ("how", ReadOnly, "How it comes: show (lines only), tell (a notification to know), stay (a notification to do, until settled), ring. Set by its thing or its automatic reminder.", ""),
];

const REMINDER_FACTS: &[Fact] = &[
    ("about", ReadOnly, "String", "What it is about, by its address (sioul:task/…, sioul:event/…, sioul:paper/…).", "Its thing's own address.", ""),
    ("told", ReadWrite, "bool", "Told already: it does not come again.", "", "Said for every device (the reminders' log): true, told, it does not come; false, the words said of it taken back, it comes when its time is there."),
    ("state", ReadWrite, "String", "Where it stands: waiting, due, told, later (until later_until), done, over.", "", "Said for every device (the reminders' log): told, done (it needs no more attention), later (with later_until), again (the words taken back). over comes from its thing alone."),
    ("later_until", ReadWrite, "String", "When a reminder put off comes again, local (2026-10-05T09:00); \"\" when it is not put off.", "", "Puts it off until then, for every device."),
    ("held_in", ReadOnly, "String", "Where its definition is written: object (its thing's own lines), store, preset (the reminders' settings), program (another program's alarm).", "Follows from who asked for it.", ""),
    ("preset", ReadOnly, "String", "The automatic reminder it is an instance of (time-to-leave, date-asked, wait-over, payment, paper-renewal, contract-notice, money-watch); \"\" for another program's alarm.", "Follows from what it is about.", ""),
];

const PROJECT_FORM: &[FormRule] = &[
    ("status", ReadWrite, "", "As set_project_state and the project's page write it: open (\"\"), waiting, closed, archived (closed beside archived = true)."),
    ("area", ReadWrite, "", "Its kinds as the project's form ticks them (work, admin, personal, joined by +); written only when they differ from what its record says."),
    ("ai", ReadOnly, "The person's own switch for agents, set on the project's page: agents never change their own access.", ""),
];

const PROJECT_FACTS: &[Fact] = &[
    ("id", ReadOnly, "String", "Its id; its address is sioul:project/<id>.", "Made once from its title when it is added: its tasks, events and notes name it by it.", ""),
    ("files", ReadWrite, "Vec<String>", "The files of its record, relative to the notes folder's root.", "", "Its `files`, each relative to the notes folder, its other keys and the file's comments kept."),
    ("routes", ReadWrite, "Vec<RouteValue>", "Which mail belongs to it: each route {id, from_domains, from_addresses, subject_contains, text_contains, attachment_contains, makes}; retired when a rule does its work.", "", "As the project's page writes its routes (projects::set_routes): each keeps its id, a new one takes one, one left empty goes."),
    ("models", ReadWrite, "Vec<ModelValue>", "Its models of task, each {id, name, list, prefix, business_days, estimate, supplies}: what a task a route makes of a message is.", "", "Each model by its id (a new one, its id made from its name), as the route's form writes one; a model left out is taken out."),
];

/// The project's read fields (`projects::Project`) under another name in the record.
const PROJECT_READ_AS: &[(&str, &str)] = &[("archived", "status"), ("route", "routes"), ("model", "models")];

const CALENDAR_FORM: &[FormRule] = &[
    ("role", ReadOnly, "Written with whose: someone else's agenda says whose = shared beside role = someone, which an older Sioul reads.", ""),
    ("name", ReadOnly, "Written with person: their name kept beside their id for older versions.", ""),
];

const CALENDAR_FACTS: &[Fact] = &[
    ("place", ReadOnly, "String", "Its place, account/id: the tools name it by it (local/… kept here only).", "Made once with it.", ""),
    ("file", Internal, "String", "Its folder on this computer.", "Sioul's own handle on it: its place names it.", ""),
    ("display_name", ReadWrite, "String", "Its name.", "", "As Agenda ⚙'s card renames it (vdir::rename_collection): the next sync tells its server."),
    ("colour", ReadWrite, "Option<String>", "Its colour, #rrggbb; null without one.", "", "As Agenda ⚙'s card recolours it (vdir::recolour_collection): the next sync tells its server."),
    ("read_only", ReadOnly, "bool", "Its server lets it be read only.", "Its server's: a calendar that can only be read is never written.", ""),
    ("components", ReadOnly, "Vec<String>", "What it takes: VEVENT (events), VTODO (tasks); [] when its server does not say.", "Said when it is made (add_calendar's events and tasks), then its server's.", ""),
    ("kept", ReadOnly, "String", "Where it is kept: \"\" kept here only, else its server's domain (example.org).", "Its account's: chosen when it is made (add_calendar's account).", ""),
];

/// The calendar's read fields (`vdir::Collection`) under another name in the record.
const CALENDAR_READ_AS: &[(&str, &str)] = &[("kind", "components"), ("account", "place"), ("id", "place"), ("dir", "file"), ("name", "display_name"), ("color", "colour")];

const LINK_FORM: &[FormRule] = &[
    ("uri", ReadOnly, "The address as its line writes it: link and unlink make and undo the tie itself.", ""),
    ("label", ReadWrite, "", "In the LINK line that holds the tie, in a task or an event an agent may change; a tie kept elsewhere (Sioul's own file, a note's front matter, a contact's or a project's line) holds no label."),
    ("rel", ReadWrite, "", "In the LINK line that holds the tie, as label: describedby, related, via… (RFC 8288); never the pairing's own relation, which attach_to_event writes."),
];

const TIED: &str = "link and unlink make and undo the tie itself, wherever it is written.";

const LINK_FACTS: &[Fact] = &[
    ("from", ReadOnly, "String", "The end asked about, by its address (links' uri).", TIED, ""),
    ("to", ReadOnly, "String", "The other end, by its address.", TIED, ""),
    ("how", ReadOnly, "String", "How it is tied, seen from `from`: note, source, made, waits-for, step, contact, project, mentions, link…", "Said by where and how the tie is written.", ""),
    ("held_in", ReadOnly, "String", "Where the tie is written: task, event (its LINK line), note, sioul (Sioul's own file), or \"\" when another line holds it (a contact, a project, a step, a wait).", "Where link wrote it, by what each end can hold.", ""),
];

/// The tie's read fields (`links::Edge`): the same names in the record.
const LINK_READ_AS: &[(&str, &str)] = &[];

const PAPER_FORM: &[FormRule] = &[
    ("id", ReadOnly, "Made once from its title when it enters the wallet: its tasks, ties and reminders name it by it.", ""),
    ("file", ReadWrite, "", "A whole path on this computer, checked as add_paper checks it (Downloads, the Desktop, Documents, the notes folder, the letters' inbox): copied into the papers' folder under a free name, as the window keeps a file chosen; the file it had stays where it is."),
    ("until", ReadWrite, "", "A new end clears its renewal, as the window does: a new renewal to plan."),
    ("holder", ReadWrite, "", "Names, as the window writes them; a holder naming someone the person keeps from agents is refused."),
    ("renewal", ReadWrite, "", "The task planned to renew it, by its address (sioul:task/<uid>), a task the agent may see; \"\" for none."),
    ("added", ReadOnly, "Stamped when it entered the wallet: one added after its renewal began is not reminded.", ""),
    ("measure", Internal, "The wallet's mark of a kind an older Sioul does not know, beside kind = other: read back into kind.", ""),
    ("unchecked", ReadOnly, "The antivirus's mark: taken off once an antivirus reads its file, or with a new file.", ""),
];

const TIES: &str = "link and unlink tie and untie it.";

const PAPER_FACTS: &[Fact] = &[
    ("standing", ReadOnly, "String", "Where it stands today: valid, renew (renewing starts now), ended, fresh (recent enough to send), old, undated.", "Computed from its dates and its kind.", ""),
    ("renew_from", ReadOnly, "String", "The day renewing it starts; \"\" without an end, or for a kind that is not renewed.", "Computed from until and its kind.", ""),
    ("for", ReadOnly, "Vec<String>", "Whom it is for, by address: sioul:person/me, sioul:person/<id>.", "Worked out from holder and its ties to persons: holder and link write them.", ""),
    ("projects", ReadOnly, "Vec<String>", "The projects it is tied to, by id.", TIES, ""),
];

const LETTER_FORM: &[FormRule] = &[
    ("amount", ReadWrite, "", "A number, in the books' currency (12.5); null for none."),
    ("appointment", ReadWrite, "", "A day, or a day and a time (2026-10-05T09:30); null for none."),
    ("addressee", ReadWrite, "", "As its address block names them; a letter addressed to someone the person keeps from agents is refused."),
];

const LETTER_FACTS: &[Fact] = &[
    ("id", ReadOnly, "String", "Its id; its address is sioul:letter/<id>.", "Made once from its scan when it is filed.", ""),
    ("file", ReadOnly, "String", "Its scan or PDF, named from the letters' folder.", "Filed by Sioul under its state, folder and year: state and folder move it.", ""),
    ("source", Internal, "String", "Its scan as it was when read: its name, size and time.", "Sioul's own mark, so that a scan is read once.", ""),
    ("received", ReadWrite, "Option<Date>", "The day it came.", "", ""),
    ("reading", Internal, "Reading", "What it says, as a whole.", "Each of its parts is a field of the record: sender, kind, amount, dated, deadline, why, appointment, registered, reference, addressee.", ""),
    ("project", ReadWrite, "String", "Its project, by id; \"\" for none.", "", "A project open to agents, written as `case`, the key every Sioul reads."),
    ("status", ReadWrite, "String", "new until the person is done with it, done then.", "", ""),
    ("task", ReadWrite, "String", "The task made for its date, by its address (sioul:task/<uid>); \"\" for none.", "", "A task the agent may see, tied to the letter as link ties it."),
    ("task_elsewhere", Internal, "String", "The id a list that keeps no UID gave its task.", "Noted by Sioul at its sync, so that the task is found everywhere by it.", ""),
    ("problem", ReadOnly, "String", "Why its scan could not be read, if it could not.", "Sioul's reading of its scan: cleared once a sender is given.", ""),
    ("linked", ReadOnly, "bool", "A scan linked where it is, elsewhere on this computer: never moved.", "Set when the person links scans on the Letters page.", ""),
    ("tags", ReadWrite, "Vec<String>", "Its tags, the person's own words, each once.", "", ""),
    ("state", ReadWrite, "String", "received, sent or draft.", "", "Its scan moved under the state's folder. A written draft made sent is frozen as the window's Mark as sent… freezes it, with sent_on, sent_how and tracking; a written letter sent made a draft again goes back as the window's Back to draft."),
    ("extra", ReadOnly, "Vec<(String, String)>", "The keys of its entry a newer Sioul wrote, each with its value as written.", "Kept as they are, for that newer Sioul.", ""),
    ("markdown", ReadOnly, "String", "The editable source of a letter written in Sioul, named from the letters' folder; \"\" for a scan.", "update_letter_draft changes a draft's source; it moves with the letter.", ""),
    ("folder", ReadWrite, "String", "The person's own folder its scan is in, as a/b; \"\" for none.", "", "Its scan moved there, never copied; a scan linked from elsewhere stays where it is."),
    ("sent_on", ReadWrite, "String", "The day a written letter went, as its header says; \"\" until then.", "", "With state sent, for a written draft, as the window's Mark as sent…: today when unsaid. A sent letter stays as it left."),
    ("sent_how", ReadWrite, "String", "How a written letter went: post, registered, hand, email or online.", "", "With state sent, for a written draft, as sent_on."),
    ("tracking", ReadWrite, "String", "Its tracking number, as Mark as sent… notes it.", "", "With state sent, for a written draft, as sent_on."),
    ("text", ReadOnly, "String", "Its text as Sioul read it (a scan's text layer, else OCR; a written letter's words), masked as any text.", "Read by Sioul when the letter was filed or written.", ""),
];

const CONTRACT_FORM: &[FormRule] = &[
    ("id", ReadOnly, "Made once from its title when it is added: its address is sioul:contract/<id>.", ""),
    ("preset", ReadWrite, "", "A recurring payment of the budgets, by its id (budgets gives them); \"\" for none."),
    ("every", ReadWrite, "", "year, month, or \"\" when it does not renew on a date."),
    ("notice_days", ReadWrite, "", "0 to 365 days, as the form takes them."),
    ("paper", ReadWrite, "", "A paper of the wallet the agent may see, by its id or address; \"\" for none."),
];

const CONTRACT_FACTS: &[Fact] = &[
    ("next_renewal", ReadOnly, "String", "Its next renewal on or after today; \"\" when none comes.", "Computed from renews and every.", ""),
    ("cancel_by", ReadOnly, "String", "The last day a notice can leave to stop its next renewal.", "Computed from its next renewal and notice_days.", ""),
    ("open", ReadOnly, "bool", "It has not ended.", "Computed from ended.", ""),
    ("projects", ReadOnly, "Vec<String>", "The projects it is tied to, by id.", TIES, ""),
];

const SUPPLY_FORM: &[FormRule] = &[
    ("id", ReadOnly, "Made once from its name when it is added: tasks and movements name it by it.", ""),
    ("area", ReadWrite, "", "work, admin, leisure or personal, joined by + (admin+leisure); \"\" for every time."),
    ("low_at", ReadWrite, "", "A number, of what is free; null: never low."),
    ("bought_by", ReadWrite, "", "A number above 0; null: unsaid."),
    ("project", ReadWrite, "", "A project open to agents, by id; \"\" for none."),
    ("ean", ReadWrite, "", "Checked as its card checks it (8, 12, 13 or 14 digits, its check digit right); \"\" for none."),
    ("picture", ReadWrite, "", "A data: address of an image (data:image/…); \"\" for none."),
    ("fields", ReadWrite, "", "By field id, as the supplies' own fields define them: a text, a number, true or false; \"\" takes a value out."),
    ("items", ReadWrite, "", "What is known of each lot, by its id (lots gives them): in, expiry, batch, order, order_mail, each as its card writes it (supplies::change_item); a new lot comes in through supply_stock."),
    ("opening", Internal, "When the list moved to its second format with this supply in it: Sioul's own mark for its first lot.", ""),
];

const STOCK: &str = "Worked out from its movements: supply_stock says a count or what came in; a task done says what it used.";

const SUPPLY_FACTS: &[Fact] = &[
    ("stock", ReadOnly, "Qty", "How many there are now.", STOCK, ""),
    ("planned", ReadOnly, "Qty", "What open tasks plan to use of it.", "Computed from the open tasks' supplies.", ""),
    ("free", ReadOnly, "Qty", "The stock less what open tasks plan.", "Computed from stock and planned.", ""),
    ("low", ReadOnly, "bool", "What is free is at or under low_at.", "Computed from free and low_at.", ""),
    ("none_left", ReadOnly, "bool", "Nothing is free.", "Computed from free.", ""),
    ("lots", ReadOnly, "Vec<Lot>", "Each lot as it stands, the first taken first: {id, quantity, in, expiry, batch, order, order_mail}.", STOCK, ""),
    ("moves", ReadOnly, "Vec<Move>", "Its movements, as said: {id, at, on, kind (count, received, used), quantity, task, for, item}.", STOCK, ""),
];

const MESSAGE_FORM: &[FormRule] = &[
    ("read", ReadWrite, "", "Asked of Sioul's window (update_message), which marks it read or unread as the menu's Mark read does, said with Undo for ten seconds first, then on its server."),
    ("flagged", ReadWrite, "", "Asked of Sioul's window (update_message), which flags it or takes its flag off as the menu's Flag does, with Undo first, then on its server."),
    ("folder", ReadWrite, "", "Asked of Sioul's window (update_message), which moves it as its Move, Archive and Delete do, with Undo first: a folder of its address by its server's name, or inbox, archive, trash, junk. In the trash already, it would go for good: delete_message, closed to agents."),
    ("junk", ReadWrite, "", "Asked of Sioul's window (update_message), as its Spam and Not spam: true, into the junk folder, marked $Junk; false, back to the inbox from the junk, else marked $NotJunk where it lies. Never leaves a list: unsubscribing is sending."),
    ("standing", ReadWrite, "", "Asked of Sioul's window (update_message), as the card's one control of legitimate, usurped or spam does it, with Undo first: spam is Spam; usurped is \"It is forged\", into the address's folder for usurped mail (refused while none is chosen); legitimate is \"It is genuine\" on usurped mail, Not spam otherwise. Read as the card reads it: the person's newest word, else the folder it lies in, else the Porch's verdict."),
    ("topic_id", ReadWrite, "", "Asked of Sioul's window (update_message), which writes the person's word on it as its Topic… does, with Undo: a topic's id among the person's, \"\" for none."),
];

const ITS_SENDER: &str = "Its sender's words, as the message carries them.";
const COMPUTED_ROW: &str = "Computed by the mailbox from its copies, its folders and what was said of it: the writable fields change it.";

const MESSAGE_FACTS: &[Fact] = &[
    ("key", ReadOnly, "String", "Its file on this computer, the copy that opens: search_mail and the Porch name it by it too; its address is better.", "Where its copy lies: it changes as Sioul and its server move it.", ""),
    ("keys", ReadOnly, "Vec<String>", "Each address's copy the window's acts act on, the copy that opens first.", "Where its copies lie.", ""),
    ("uri", ReadOnly, "String", "Its address: mid:<Message-ID>, else sioul:mail/<account>/<digest>.", "Its Message-ID, given by its sender, or its digest.", ""),
    ("account", ReadOnly, "String", "The address that holds the copy that opens, by its account's id.", "Where it came: folder moves it within its address.", ""),
    ("role", ReadOnly, "Role", "What its folder is for: inbox, sent, drafts, junk, trash, archive, all, other.", "Its folder's: folder moves it.", ""),
    ("who", ReadOnly, "String", "Who wrote it, or to whom it went, as the mailbox says it (\"You, to Jane\"; \"someone at example.org\" for hostile mail to a shielded address).", ITS_SENDER, ""),
    ("address", ReadOnly, "String", "Its sender's address; \"\" for hostile mail to a shielded address.", ITS_SENDER, ""),
    ("subject", ReadOnly, "String", "Its subject as the window shows it, masked.", ITS_SENDER, ""),
    ("day", ReadOnly, "String", "The day's header the mailbox puts it under.", "Said from when it was sent.", ""),
    ("time", ReadOnly, "String", "When it was sent, as the mailbox says it (\"09:41\").", "Said from when it was sent.", ""),
    ("unread", ReadOnly, "bool", "The mailbox's dot: received, not read, and the person's hours let it reach them now.", "Computed from read, its kind and the person's hours: read writes it.", ""),
    ("answered", ReadOnly, "bool", "Answered (\\Answered).", "Set when the person's answer is sent.", ""),
    ("attachments", ReadOnly, "Vec<Attachment>", "Its attachments, each {index, name, mime, size}: read_message's `attachment` gives one's content.", ITS_SENDER, ""),
    ("trust_level", ReadOnly, "String", "\"verified\", \"unverified\", \"forged\"; \"own\" for what the person sent.", "Computed from its signatures (Authentication-Results).", ""),
    ("trust", ReadOnly, "String", "Its trust in words (\"Signed by example.org\"; why it is forged).", "Computed from its signatures.", ""),
    ("checks", ReadOnly, "String", "What each of its checks said, one per line.", "Computed from its signatures.", ""),
    ("spam", ReadOnly, "String", "Its quiet word when it is spam (\"probably spam\"), else \"\".", "The spam filter's or the provider's word: junk writes the person's.", ""),
    ("flag", ReadOnly, "String", "The provider's word on proven mail, or the filter's \"probably not spam\" where it lies, else \"\".", "The provider's or the spam filter's word: junk writes the person's.", ""),
    ("hostile", ReadOnly, "bool", "Hostile mail to a shielded address: its words are kept from agents.", "The Porch's shield reads it.", ""),
    ("marks", ReadOnly, "Vec<Mark>", "Its addresses' marks, ranked; none with a single address.", COMPUTED_ROW, ""),
    ("kinds", ReadOnly, "Vec<String>", "What it is: received, sent, spam (by its folder when the mailbox does not list it: draft, trash).", COMPUTED_ROW, ""),
    ("server", ReadOnly, "bool", "Seen on its server only (a search's): never for a message kept here.", "Where it is kept.", ""),
    ("topic", ReadOnly, "String", "Its topic's name.", "topic_id names it.", ""),
    ("topic_why", ReadOnly, "String", "Why it has its topic: yours, sender, conversation, folder, category, preset, site, list, model, maybe.", "Sioul's reading: topic_id writes the person's word.", ""),
    ("topic_from", ReadOnly, "String", "For a topic by its folder or its category, that name.", "Sioul's reading.", ""),
    ("thread", ReadOnly, "String", "Its conversation, when the mailbox groups them; \"\" otherwise.", COMPUTED_ROW, ""),
    ("size", ReadOnly, "usize", "On a conversation's head, how many messages it holds; 1 alone.", COMPUTED_ROW, ""),
    ("member", ReadOnly, "bool", "A message inside a conversation, under its head.", COMPUTED_ROW, ""),
    ("face", Internal, "String", "The picture beside it in the window.", "The window's own picture of its sender, filled as the list shows.", ""),
    ("undelivered", ReadOnly, "String", "Sent and not delivered: the delivery report's address; \"\" for most.", "Read from the delivery report tied to it.", ""),
    ("listed", ReadOnly, "bool", "The mailbox lists it: what only the mailbox computes (who, day, time, unread, trust_level, checks, spam, flag, marks, topic…) is null when it does not (in the trash, a draft, older mail still being read).", COMPUTED_ROW, ""),
    ("from", ReadOnly, "Person", "Its sender, {name, address}; \"someone at\" its domain for hostile mail to a shielded address.", ITS_SENDER, ""),
    ("to", ReadOnly, "Vec<String>", "To whom it went, as its header names them.", ITS_SENDER, ""),
    ("cc", ReadOnly, "Vec<String>", "Its copies, as its header names them.", ITS_SENDER, ""),
    ("bcc", ReadOnly, "Vec<String>", "Its hidden copies, as a message the person sent keeps them.", ITS_SENDER, ""),
    ("reply_to", ReadOnly, "Vec<String>", "Where an answer goes, when its sender said (Reply-To).", ITS_SENDER, ""),
    ("date", ReadOnly, "Option<String>", "When it was written (its Date header), in the person's time zone.", ITS_SENDER, ""),
    ("message_id", ReadOnly, "Option<String>", "Its Message-ID, bare.", ITS_SENDER, ""),
    ("in_reply_to", ReadOnly, "String", "The message it answers, by its Message-ID (In-Reply-To).", ITS_SENDER, ""),
    ("references", ReadOnly, "Vec<String>", "The messages of its conversation before it (References).", ITS_SENDER, ""),
    ("headers", ReadOnly, "Vec<Header>", "Every header, top to bottom, each [name, value], unfolded, encoded words read, masked as its text; none for hostile mail to a shielded address.", ITS_SENDER, ""),
    ("text", ReadOnly, "Option<String>", "Its text, masked, cut past 60,000 characters; null for hostile mail to a shielded address and encrypted mail.", ITS_SENDER, ""),
    ("html", ReadOnly, "Option<String>", "Its HTML version made safe (nothing of the network loads, no script), masked: given when read_message is asked `html`, else null.", ITS_SENDER, ""),
    ("encrypted", ReadOnly, "bool", "Encrypted with OpenPGP: Sioul's window opens it; its text is not given.", ITS_SENDER, ""),
    ("lane", ReadOnly, "String", "Its Porch lane.", "The Porch's reading of it.", ""),
    ("reasons", ReadOnly, "Vec<String>", "Why it is in that lane, in words.", "The Porch's reading of it.", ""),
];

const DRAFT_FORM: &[FormRule] = &[
    ("id", ReadOnly, "Its name, made once with it: its address is sioul:draft/<id>.", ""),
    ("account", ReadWrite, "", "An address Sioul sends from, by its account's id."),
    ("to", ReadWrite, "", "Each one address, \"jane@example.org\" or \"Jane <jane@example.org>\", checked as draft_message checks it."),
    ("cc", ReadWrite, "", "Each one address, checked as to."),
    ("bcc", ReadWrite, "", "Each one address, checked as to."),
    ("subject", ReadWrite, "", "One line."),
    ("body", ReadWrite, "", "Markdown; masked as any text when read, so a text holding a mask's mark is refused."),
    ("attachments", ReadWrite, "", "Each a file of the notes folder or of Sioul's own folder, there now."),
    ("kind", ReadOnly, "Made with it: a new message, a reply, a reply to all, a forward.", ""),
    ("original", Internal, "Sioul's copy of the message it answers or forwards: in_reply_to names that message.", ""),
    ("in_reply_to", ReadOnly, "Made with it by draft_reply: the message it answers.", ""),
    ("references", ReadOnly, "Made with it by draft_reply: the conversation it answers.", ""),
    ("dropped", ReadWrite, "", "For a forward: the original's attachments left out, by their index."),
    ("sign", ReadWrite, "", "Signed with the person's OpenPGP key when they send it."),
    ("encrypt", ReadWrite, "", "Encrypted to every recipient's key when sent; an answer to encrypted mail stays encrypted."),
    ("links", ReadWrite, "", "Addresses of what it belongs with, each open to agents, as draft_message takes them."),
    ("for_task", ReadOnly, "Set by a task's own Write…: sending it marks that task done.", ""),
    ("invoice", ReadOnly, "Set by an invoice's Write the mail: sending it marks that invoice sent.", ""),
    ("copy_as_received", Internal, "Sioul's own mark on its copy of the original.", ""),
    ("calendar", ReadOnly, "An invitation Sioul itself carries (an event's guests): written with the event.", ""),
    ("outbox", ReadOnly, "In this device's outbox: Sioul sends it itself (an invitation, its update or its cancellation); agents never change it.", ""),
    ("queued", ReadOnly, "When it was put in this device's outbox: Sioul's own.", ""),
    ("waiting", ReadOnly, "Why the outbox waits to send it: Sioul's own.", ""),
    ("after_sync", Internal, "Sioul's own: the calendar file its server must agree on first.", ""),
    ("taken_from", Internal, "Sioul's own: the write a take-over started from.", ""),
];

fn catalogue() -> Value {
    serde_json::from_str(CATALOGUE).unwrap_or(Value::Null)
}

/// The fields of one struct of the catalogue ("form" or "read"): (name, type, documentation).
fn struct_fields(kind: &str, part: &str) -> Vec<(String, String, String)> {
    let word = |field: &Value, key: &str| field[key].as_str().unwrap_or_default().to_string();
    catalogue()["types"][kind][part]["fields"].as_array().map(|fields| fields.iter().map(|f| (word(f, "name"), word(f, "type"), word(f, "description"))).collect()).unwrap_or_default()
}

fn rules_of(kind: &str) -> Option<(&'static [FormRule], &'static [Fact], &'static [(&'static str, &'static str)])> {
    match kind {
        "time" => Some((TIME_FORM, TIME_FACTS, &[])),
        "timer" => Some((TIMER_FORM, TIMER_FACTS, &[])),
        "background" => Some((BACKGROUND_FORM, BACKGROUND_FACTS, &[])),
        "background-stretch" => Some((BACKGROUND_STRETCH_FORM, BACKGROUND_STRETCH_FACTS, &[])),
        "routine" => Some((ROUTINE_FORM, &[], &[])),
        "reminder" => Some((REMINDER_FORM, REMINDER_FACTS, &[])),
        "project" => Some((PROJECT_FORM, PROJECT_FACTS, PROJECT_READ_AS)),
        "calendar" => Some((CALENDAR_FORM, CALENDAR_FACTS, CALENDAR_READ_AS)),
        "link" => Some((LINK_FORM, LINK_FACTS, LINK_READ_AS)),
        "paper" => Some((PAPER_FORM, PAPER_FACTS, &[])),
        "letter" => Some((LETTER_FORM, LETTER_FACTS, &[])),
        "contract" => Some((CONTRACT_FORM, CONTRACT_FACTS, &[])),
        "supply" => Some((SUPPLY_FORM, SUPPLY_FACTS, &[])),
        "task" => Some((TASK_FORM, TASK_FACTS, TASK_READ_AS)),
        "event" => Some((EVENT_FORM, EVENT_FACTS, EVENT_READ_AS)),
        // No form: an external invoice's record is the service's, its fields all facts.
        "external-invoice" => Some((&[], EXTERNAL_FACTS, &[])),
        "contact" => Some((CONTACT_FORM, CONTACT_FACTS, CONTACT_READ_AS)),
        "person" => Some((PERSON_FORM, PERSON_FACTS, &[])),
        "message" => Some((MESSAGE_FORM, MESSAGE_FACTS, &[])),
        "draft" => Some((DRAFT_FORM, &[], &[])),
        _ => None,
    }
}

/// A data type's table: the form's fields in their order, then the facts
/// beside them; None for a type without one yet (`KNOWN_GAPS`).
pub fn table(kind: &str) -> Option<Vec<Field>> {
    let (form, facts, _) = rules_of(kind)?;
    let mut out: Vec<Field> = struct_fields(kind, "form")
        .into_iter()
        .map(|(name, shape, about)| {
            // The person's switches for agents: read only wherever they are.
            if SWITCHES.contains(&name.as_str()) {
                return Field { access: ReadOnly, reason: SWITCH.to_string(), written: String::new(), name, about, shape, in_form: true };
            }
            let rule = form.iter().find(|(n, ..)| *n == name);
            Field { access: rule.map_or(ReadWrite, |r| r.1), reason: rule.map(|r| r.2.to_string()).unwrap_or_default(), written: rule.map(|r| r.3.to_string()).unwrap_or_default(), name, about, shape, in_form: true }
        })
        .collect();
    for (name, access, shape, about, reason, written) in facts {
        if !out.iter().any(|f| f.name == *name) {
            out.push(Field { name: name.to_string(), access: *access, reason: reason.to_string(), written: written.to_string(), about: about.to_string(), shape: shape.to_string(), in_form: false });
        }
    }
    Some(out)
}

/// The fields agents read (read and written, and read only), by name.
pub fn readable(kind: &str) -> Vec<String> {
    table(kind).unwrap_or_default().into_iter().filter(|f| f.access != Internal).map(|f| f.name).collect()
}

/// The fields agents write, by name.
pub fn writable(kind: &str) -> Vec<String> {
    table(kind).unwrap_or_default().into_iter().filter(|f| f.access == ReadWrite).map(|f| f.name).collect()
}

/// The form's own fields, by name, as serde writes them.
pub fn form_fields(kind: &str) -> Vec<String> {
    struct_fields(kind, "form").into_iter().map(|(name, ..)| name).collect()
}

/// Each field Sioul reads from an item's file (`tasks::Task`,
/// `agenda::EventRef`), with the record's field that holds it.
pub fn read_fields(kind: &str) -> Vec<(String, String)> {
    let Some((_, _, read_as)) = rules_of(kind) else { return Vec::new() };
    struct_fields(kind, "read").into_iter().map(|(name, ..)| (name.clone(), read_as.iter().find(|(from, _)| *from == name).map_or(name, |(_, to)| to.to_string()))).collect()
}

/// The table's own rules, by name, that name no field (the form's rules
/// for a field it no longer has): stale, the guard test says them.
pub fn stale_rules(kind: &str) -> Vec<String> {
    let Some((form, _, read_as)) = rules_of(kind) else { return Vec::new() };
    let names = form_fields(kind);
    let read: Vec<String> = struct_fields(kind, "read").into_iter().map(|(name, ..)| name).collect();
    form.iter().filter(|(n, ..)| !names.iter().any(|f| f == n)).map(|(n, ..)| n.to_string()).chain(read_as.iter().filter(|(from, _)| !read.iter().any(|r| r == from)).map(|(from, _)| from.to_string())).collect()
}

/// A short description of a field for a tool's schema: its first sentence,
/// and its reach when it is not plain (read only, written elsewhere).
pub fn described(field: &Field) -> String {
    let first = field.about.split_inclusive(". ").next().unwrap_or(&field.about).trim();
    let first: String = first.chars().take(220).collect();
    match field.access {
        ReadOnly => format!("{first} Read only: {}", field.reason),
        Internal => format!("{first} Internal: {}", field.reason),
        ReadWrite if !field.written.is_empty() => format!("{first} Written: {}", field.written),
        ReadWrite => first,
    }
}

/// `patch` merged over `base`, as JSON Merge Patch does it (RFC 7396): an
/// object's keys merged one by one, any other value given in place of the
/// one there; null takes a key out, its struct's default then holding.
pub fn merged(base: &Value, patch: &Value) -> Value {
    match (base, patch) {
        (Value::Object(base), Value::Object(patch)) => {
            let mut out = base.clone();
            for (key, value) in patch {
                if value.is_null() {
                    out.remove(key);
                } else {
                    let next = merged(out.get(key).unwrap_or(&Value::Null), value);
                    out.insert(key.clone(), next);
                }
            }
            Value::Object(out)
        }
        (_, patch) => patch.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The types with a table, as this step of the plan leaves them.
    const TABLED: [&str; 4] = ["task", "event", "contact", "person"];

    /// Each type's table holds every field of the form's struct and of the
    /// struct read from its file, once; no rule of the table names a field
    /// gone; every type is either tabled or a known gap, never both.
    #[test]
    fn every_field_has_its_place() {
        for kind in TABLED {
            let table = table(kind).expect("a table");
            let names: Vec<&str> = table.iter().map(|f| f.name.as_str()).collect();
            let mut unique = names.clone();
            unique.sort_unstable();
            unique.dedup();
            assert_eq!(unique.len(), names.len(), "{kind}: a field twice: {names:?}");
            assert!(!form_fields(kind).is_empty() && !read_fields(kind).is_empty(), "{kind}: the build's catalogue has its structs");
            for form in form_fields(kind) {
                assert!(names.contains(&form.as_str()), "{kind}: the form's {form} has no place");
            }
            for (read, record) in read_fields(kind) {
                assert!(names.contains(&record.as_str()), "{kind}: the file's {read} has no place in the record (as {record}): add it to the table's facts, or to its read_as");
            }
            assert!(stale_rules(kind).is_empty(), "{kind}: rules for fields gone: {:?}", stale_rules(kind));
            for field in &table {
                assert!(field.access == ReadWrite || !field.reason.is_empty(), "{kind}: {} is {:?} with no reason", field.name, field.access);
                assert!(!field.about.is_empty(), "{kind}: {} says nothing of what it holds", field.name);
            }
        }
        for kind in TYPES {
            let gap = KNOWN_GAPS.iter().any(|(k, _)| k == kind);
            assert!(gap != table(kind).is_some(), "{kind}: a table, or a known gap, never both nor neither");
        }
        for (kind, _) in KNOWN_GAPS {
            assert!(TYPES.contains(kind), "{kind} is no type");
        }
    }

    /// The task form's fields as serde writes them are the table's: a field
    /// the form writes that the catalogue would miss (a skipped one) is said.
    #[test]
    fn the_task_form_as_written_is_in_the_table() {
        let edit = crate::tasks::TaskEdit {
            wait_gaps: [("a".to_string(), 60)].into(),
            wait_months: [("b".to_string(), 2)].into(),
            wait_at_most: [("a".to_string(), 120)].into(),
            wait_at_end: [("a".to_string(), crate::tasks::GapEnd::Ring)].into(),
            errand: Some("refill".into()),
            ..Default::default()
        };
        let names = readable("task");
        for key in serde_json::to_value(&edit).unwrap().as_object().unwrap().keys() {
            assert!(names.contains(key), "{key}");
        }
        let event = crate::agenda::EventEdit { busy: Some(true), ..Default::default() };
        let names = readable("event");
        for key in serde_json::to_value(&event).unwrap().as_object().unwrap().keys() {
            assert!(names.contains(key), "{key}");
        }
        let card = crate::contacts::ContactEdit { categories: Some(vec!["Friends".into()]), parts: Some(crate::contacts::NameParts { additional: Some("Marie".into()), ..Default::default() }), book: Some("local/contacts".into()), ..Default::default() };
        let names = readable("contact");
        for key in serde_json::to_value(&card).unwrap().as_object().unwrap().keys() {
            assert!(names.contains(key), "{key}");
        }
        let person = crate::persons::Person { full_name: "Alex Example".into(), born: "2014-05-12".parse().ok(), lives_with: Some(true), cards: vec!["c-1".into()], handed: 16, agents: true, agents_health: true, ..Default::default() };
        let names = readable("person");
        for key in serde_json::to_value(&person).unwrap().as_object().unwrap().keys() {
            assert!(names.contains(key), "{key}");
        }
    }

    /// The person's switches for agents are read only, with the one reason,
    /// in every table that has them; a person's other fields are written.
    #[test]
    fn agents_never_write_their_own_access() {
        let table = table("person").unwrap();
        for switch in ["agents", "agents_health"] {
            let field = table.iter().find(|f| f.name == switch).unwrap_or_else(|| panic!("{switch} is in the person's table"));
            assert_eq!((field.access, field.reason.as_str()), (ReadOnly, SWITCH), "{switch}");
        }
        for kind in TABLED {
            for field in super::table(kind).unwrap().into_iter().filter(|f| SWITCHES.contains(&f.name.as_str())) {
                assert_eq!(field.access, ReadOnly, "{kind}: {}", field.name);
            }
        }
        for written in ["name", "full_name", "usual_name", "relation", "born", "lives_with", "cards", "of", "since", "until", "phones", "emails", "places", "signature"] {
            assert!(writable("person").iter().any(|w| w == written), "{written}");
        }
        assert!(writable("contact").iter().any(|w| w == "hours") && !writable("contact").iter().any(|w| w == "photo"), "{:?}", writable("contact"));
        assert!(writable("task").iter().any(|w| w == "holder"), "a child's task's holder is written");
    }

    /// An event's categories and projects set alone (`agenda::with_lists`):
    /// read back as set, the rest of the event as it was, nothing written
    /// when they say so already, a list emptied taken out.
    #[test]
    fn an_event_s_categories_and_projects_are_set_alone() {
        use crate::agenda::{self, EventEdit};
        let zone = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
        let edit = EventEdit { title: "Choir".into(), start: "2030-10-02T20:00".into(), end: "2030-10-02T22:00".into(), ..EventEdit::default() };
        let text = agenda::new_event(&edit, &zone).unwrap();
        assert!(agenda::categories_in(&text).is_empty() && agenda::projects_in(&text).is_empty());
        let (tags, projects) = (vec!["Music".to_string(), "music".to_string(), " Evenings ".to_string()], vec!["choir".to_string(), "town".to_string()]);
        let set = agenda::with_lists(&text, Some(tags.as_slice()), Some(projects.as_slice())).unwrap();
        assert_eq!(agenda::categories_in(&set), ["Music", "Evenings"]);
        assert_eq!(agenda::projects_in(&set), ["choir", "town"]);
        assert_eq!(agenda::edit_of_text(&set, &zone).unwrap().title, "Choir", "the rest as it was");
        assert_eq!(agenda::with_lists(&set, Some(&["Music".to_string(), "Evenings".to_string()][..]), None).unwrap(), set, "said already: nothing written");
        assert_eq!(agenda::with_lists(&set, None, None).unwrap(), set);
        let less = agenda::with_lists(&set, Some(&[][..]), Some(&["town".to_string()][..])).unwrap();
        assert!(agenda::categories_in(&less).is_empty(), "{less}");
        assert_eq!(agenda::projects_in(&less), ["town"]);
        assert!(!crate::lines::unfold(&less).iter().any(|l| crate::lines::name(l) == "CATEGORIES"), "{less}");
    }

    /// A task's waits read from both sides (`tasks::waits_of`): its own
    /// DEPENDS-ON, and the tasks that say they come first, with their gap
    /// in minutes or in months; a gap taken away in the task that came first.
    #[test]
    fn a_task_s_waits_are_read_from_both_sides() {
        use crate::tasks::{self, Gap, TaskEdit};
        let zone = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
        let now = jiff::Zoned::now();
        let made = |uid: &str, edit: TaskEdit| tasks::new_task(&TaskEdit { title: uid.into(), ..edit }, uid, &zone, &now).unwrap();
        let waiting = made("waiting", TaskEdit { waits_for: vec!["form".into()], ..TaskEdit::default() });
        let answer = tasks::set_gap(&made("letter", TaskEdit::default()), "waiting", Gap::minutes(14 * 1440), &now).unwrap();
        let silence = tasks::set_gap(&made("claim", TaskEdit::default()), "waiting", Gap::months(2), &now).unwrap();
        let all: Vec<tasks::Task> = [made("form", TaskEdit::default()), waiting, answer.clone(), silence].iter().map(|t| tasks::task_of_text(t, &zone).unwrap()).collect();
        let (waits, gaps, months) = tasks::waits_of(&all, "waiting");
        assert_eq!(waits, ["form", "letter", "claim"]);
        assert_eq!(gaps.into_iter().collect::<Vec<_>>(), [("letter".to_string(), 14 * 1440)]);
        assert_eq!(months.into_iter().collect::<Vec<_>>(), [("claim".to_string(), 2)]);
        // Neither a longest time nor an end said: none read (TODO 15at.1).
        let (most, ends) = tasks::wait_bounds_of(&all, "waiting");
        assert!(most.is_empty() && ends.is_empty());
        let without = tasks::without_gap(&answer, "waiting", &now).unwrap();
        assert!(tasks::task_of_text(&without, &zone).unwrap().relations.is_empty(), "{without}");
        assert_eq!(tasks::without_gap(&without, "waiting", &now).unwrap(), without, "none: as it was");
    }

    /// The developers' note (docs/mcp.md, "Every field") lists each field
    /// of each table with its access, in a table of its type's: the note in
    /// step with the code.
    #[test]
    fn the_developers_note_lists_every_field() {
        let note = crate::files::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/mcp.md")).expect("docs/mcp.md");
        for (kind, heading) in [("task", "#### A task's fields"), ("event", "#### An event's fields"), ("contact", "#### A contact's fields"), ("person", "#### A person's fields"), ("external-invoice", "#### An external invoice's fields")] {
            let section = note.split(heading).nth(1).unwrap_or_else(|| panic!("docs/mcp.md has no “{heading}”")).split("\n#").next().unwrap_or_default();
            for field in table(kind).unwrap() {
                let access = match field.access {
                    ReadWrite => "read and written",
                    ReadOnly => "read only",
                    Internal => "internal",
                };
                let row = format!("| `{}` | {access} |", field.name);
                assert!(section.contains(&row), "docs/mcp.md, “{heading}”: no row “{row}”");
            }
        }
    }

    /// The records Sioul keeps in its own files and folders (step 4 of the plan of 12 December 2026).
    const KEPT: [&str; 9] = ["time", "timer", "background", "background-stretch", "routine", "reminder", "project", "calendar", "link"];

    /// Each kept record's table holds every field of its structs once, as a
    /// task's and an event's do; no rule names a field gone; each field
    /// read only or internal says why.
    #[test]
    fn every_field_of_the_kept_records_has_its_place() {
        for kind in KEPT {
            let table = table(kind).unwrap_or_else(|| panic!("{kind}: a table"));
            let names: Vec<&str> = table.iter().map(|f| f.name.as_str()).collect();
            let mut unique = names.clone();
            unique.sort_unstable();
            unique.dedup();
            assert_eq!(unique.len(), names.len(), "{kind}: a field twice: {names:?}");
            assert!(!form_fields(kind).is_empty() && !read_fields(kind).is_empty(), "{kind}: the build's catalogue has its structs");
            for (read, record) in read_fields(kind) {
                assert!(names.contains(&record.as_str()), "{kind}: the file's {read} has no place in the record (as {record})");
            }
            assert!(stale_rules(kind).is_empty(), "{kind}: rules for fields gone: {:?}", stale_rules(kind));
            for field in &table {
                assert!(field.access == ReadWrite || !field.reason.is_empty(), "{kind}: {} is {:?} with no reason", field.name, field.access);
                assert!(!field.about.is_empty(), "{kind}: {} says nothing of what it holds", field.name);
            }
            assert!(!KNOWN_GAPS.iter().any(|(gap, _)| *gap == kind), "{kind}: tabled, no longer a known gap");
        }
    }

    /// The kept records as serde writes them are in their tables; what
    /// agents write of each, and what they never write (the person's switch
    /// for a project, what a reminder is computed from, the timer's state).
    #[test]
    fn the_kept_records_as_written_are_in_their_tables() {
        let check = |kind: &str, value: serde_json::Value| {
            let names: Vec<String> = table(kind).unwrap_or_default().into_iter().map(|f| f.name).collect();
            for key in value.as_object().expect("an object").keys() {
                assert!(names.contains(key), "{kind}: {key}");
            }
        };
        check("time", serde_json::to_value(crate::timelog::Session { id: "s-1".into(), task: "t-1".into(), project: "p".into(), unbilled: true, invoice: "2030-001".into(), start: 1, minutes: 25, done: true, note: "a word".into(), kind: Some(crate::timelog::Kind::Typed) }).unwrap());
        check("timer", serde_json::to_value(crate::timelog::Running { task: "t-1".into(), start: 1, planned: 25, paused_at: Some(2), paused: 3, busy: true }).unwrap());
        check("background", serde_json::to_value(crate::background::Held { since: 1, back_at: Some(2), line: "the build runs".into(), planned: 10, asks: "2 decisions".into(), asked_by: "agent".into(), asked_at: Some(3) }).unwrap());
        check("background-stretch", serde_json::to_value(crate::background::Stretch { task: "t-1".into(), start: 1, minutes: 15, ended: "hand".into(), corrected: true }).unwrap());
        check("routine", serde_json::to_value(crate::routines::Routine { id: "morning".into(), title: "Morning".into(), auto: true, steps: vec![crate::routines::Step { title: "Water".into(), minutes: 5, open: "porch".into() }] }).unwrap());
        check("project", serde_json::to_value(crate::projects::ProjectEdit { title: "Garden".into(), kind: "project".into(), status: "waiting".into(), client: "Someone".into(), rate: 40.0, budget: "home".into(), area: "admin".into(), ai: Some(true), outcome: Some("Planted".into()), waiting_for: Some("The council".into()), look_again: Some("2030-01-15".into()), record: Some("Garden/plan.md".into()) }).unwrap());
        let said = Some("x".to_string());
        let calendar = crate::agendas::Said {
            whose: said.clone(),
            role: said.clone(),
            name: said.clone(),
            area: said.clone(),
            reaches: said.clone(),
            access: said.clone(),
            parent: said.clone(),
            parent_address: said.clone(),
            parent_answers: said.clone(),
            holders: [("dentist".to_string(), "other".to_string())].into(),
            titles: said.clone(),
            plan: said.clone(),
            person: said.clone(),
            parent_person: said.clone(),
            busy_time: said,
        };
        check("calendar", serde_json::to_value(calendar).unwrap());
        check("link", serde_json::to_value(crate::tasks::Link { uri: "https://example.org".into(), label: "The form".into(), rel: "related".into() }).unwrap());
        check("link", serde_json::to_value(crate::links::Edge { from: "sioul:task/a".into(), to: "sioul:task/b".into(), how: "link".into() }).unwrap());
        let reminder = crate::reminders::Reminder { key: "k".into(), kind: crate::reminders::Kind::Asked, at: 1, until: 2, title: "T".into(), body: "B".into(), target: "sioul:task/a".into(), work: true, starts: Some(3), names: Some("sioul:task/b".into()), event: Some("sioul:event/c".into()), ..Default::default() };
        check("reminder", serde_json::to_value(reminder).unwrap());
        assert_eq!(writable("reminder"), ["told", "state", "later_until"], "a reminder is computed: only what was said of it is written");
        assert!(writable("timer").is_empty(), "the timer's own tool sets it");
        assert!(!writable("project").contains(&"ai".to_string()), "agents never change their own access");
        for kind in ["project", "calendar", "time", "routine", "link"] {
            assert!(!writable(kind).is_empty(), "{kind}");
        }
        for written in ["files", "routes", "models", "title", "status"] {
            assert!(writable("project").iter().any(|w| w == written), "project: {written}");
        }
        for written in ["display_name", "colour", "whose", "busy_time", "plan"] {
            assert!(writable("calendar").iter().any(|w| w == written), "calendar: {written}");
        }
        assert_eq!(writable("link"), ["label", "rel"]);
        assert!(!readable("calendar").contains(&"file".to_string()) && !readable("reminder").contains(&"target".to_string()), "internal");
    }

    /// The developers' note lists each field of each kept record with its access.
    #[test]
    fn the_developers_note_lists_every_kept_field() {
        let note = crate::files::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/mcp.md")).expect("docs/mcp.md");
        let headings = [
            ("time", "#### Time noted: a stretch's fields"),
            ("timer", "#### The timer's fields"),
            ("routine", "#### A routine's fields"),
            ("reminder", "#### A reminder's fields"),
            ("project", "#### A project's fields"),
            ("calendar", "#### A calendar's or a task list's fields"),
            ("link", "#### A tie's fields"),
        ];
        for (kind, heading) in headings {
            let section = note.split(heading).nth(1).unwrap_or_else(|| panic!("docs/mcp.md has no “{heading}”")).split("\n#").next().unwrap_or_default();
            for field in table(kind).unwrap() {
                let access = match field.access {
                    ReadWrite => "read and written",
                    ReadOnly => "read only",
                    Internal => "internal",
                };
                let row = format!("| `{}` | {access} |", field.name);
                assert!(section.contains(&row), "docs/mcp.md, “{heading}”: no row “{row}”");
            }
        }
    }

    /// Mail's tables (step 7 of the plan of 12 December 2026): a message's
    /// (the window's acts as its form, the mailbox's row as what is read)
    /// and a draft's, every field of their structs in its place once, no
    /// rule naming a field gone, each field read only or internal saying why.
    #[test]
    fn every_field_of_mail_has_its_place() {
        for kind in ["message", "draft"] {
            let table = table(kind).unwrap_or_else(|| panic!("{kind}: a table"));
            let names: Vec<&str> = table.iter().map(|f| f.name.as_str()).collect();
            let mut unique = names.clone();
            unique.sort_unstable();
            unique.dedup();
            assert_eq!(unique.len(), names.len(), "{kind}: a field twice: {names:?}");
            assert!(!form_fields(kind).is_empty() && !read_fields(kind).is_empty(), "{kind}: the build's catalogue has its structs");
            for (read, record) in read_fields(kind) {
                assert!(names.contains(&record.as_str()), "{kind}: the file's {read} has no place in the record (as {record})");
            }
            assert!(stale_rules(kind).is_empty(), "{kind}: rules for fields gone: {:?}", stale_rules(kind));
            for field in &table {
                assert!(field.access == ReadWrite || !field.reason.is_empty(), "{kind}: {} is {:?} with no reason", field.name, field.access);
                assert!(!field.about.is_empty(), "{kind}: {} says nothing of what it holds", field.name);
            }
            assert!(!KNOWN_GAPS.iter().any(|(gap, _)| *gap == kind), "{kind}: tabled, no longer a known gap");
        }
    }

    /// A message's acts and a draft as serde writes them are in their
    /// tables; what agents write of each, and what they never write (Sioul's
    /// own marks on a draft, its outbox, what the mailbox computes).
    #[test]
    fn mail_as_written_is_in_its_tables() {
        let check = |kind: &str, value: serde_json::Value| {
            let names: Vec<String> = table(kind).unwrap_or_default().into_iter().map(|f| f.name).collect();
            for key in value.as_object().expect("an object").keys() {
                assert!(names.contains(key), "{kind}: {key}");
            }
        };
        check("message", serde_json::to_value(crate::agentmail::MessageEdit { read: true, flagged: true, folder: "Archive".into(), junk: true, standing: "spam".into(), topic_id: "choir".into() }).unwrap());
        let draft = crate::compose::Draft {
            id: "d1".into(),
            account: "home".into(),
            to: vec!["Ana <ana@example.org>".into()],
            cc: vec!["bo@example.org".into()],
            bcc: vec!["me@example.org".into()],
            subject: "Lunch".into(),
            body: "See you.".into(),
            attachments: vec![std::path::PathBuf::from("/notes/menu.pdf")],
            kind: crate::compose::DraftKind::Forward,
            original: Some(std::path::PathBuf::from("/drafts/d1.eml")),
            in_reply_to: Some("a1@example.org".into()),
            references: vec!["a1@example.org".into()],
            dropped: vec![1],
            sign: true,
            encrypt: true,
            links: vec!["sioul:task/t1".into()],
            for_task: "t1".into(),
            invoice: "2026-001".into(),
            copy_as_received: true,
            calendar: Some("BEGIN:VCALENDAR".into()),
            outbox: true,
            queued: 1,
            waiting: "Its address cannot send yet.".into(),
            after_sync: Some(std::path::PathBuf::from("/calendars/e.ics")),
            taken_from: "w1".into(),
        };
        check("draft", serde_json::to_value(draft).unwrap());
        assert_eq!(writable("message"), ["read", "flagged", "folder", "junk", "standing", "topic_id"]);
        for written in ["account", "to", "cc", "bcc", "subject", "body", "attachments", "dropped", "sign", "encrypt", "links"] {
            assert!(writable("draft").iter().any(|w| w == written), "draft: {written}");
        }
        for never in ["id", "kind", "in_reply_to", "references", "for_task", "invoice", "calendar", "outbox", "queued", "waiting"] {
            assert!(readable("draft").iter().any(|r| r == never) && !writable("draft").iter().any(|w| w == never), "draft: {never} read, never written");
        }
        for internal in ["original", "copy_as_received", "after_sync", "taken_from"] {
            assert!(!readable("draft").iter().any(|r| r == internal), "draft: {internal}");
        }
        assert!(!readable("message").contains(&"face".to_string()), "the window's own picture");
        for read in ["headers", "html", "text", "attachments", "flagged", "listed", "uri"] {
            assert!(readable("message").iter().any(|r| r == read), "message: {read}");
        }
    }

    /// The developers' note lists each field of a message and of a draft with its access.
    #[test]
    fn the_developers_note_lists_every_mail_field() {
        let note = crate::files::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/mcp.md")).expect("docs/mcp.md");
        for (kind, heading) in [("message", "#### A message's fields"), ("draft", "#### A draft's fields")] {
            let section = note.split(heading).nth(1).unwrap_or_else(|| panic!("docs/mcp.md has no “{heading}”")).split("\n#").next().unwrap_or_default();
            for field in table(kind).unwrap() {
                let access = match field.access {
                    ReadWrite => "read and written",
                    ReadOnly => "read only",
                    Internal => "internal",
                };
                let row = format!("| `{}` | {access} |", field.name);
                assert!(section.contains(&row), "docs/mcp.md, “{heading}”: no row “{row}”");
            }
        }
    }

    #[test]
    fn a_patch_merges_as_json_merge_patch() {
        let base = serde_json::json!({ "title": "A", "margins": { "before": 5, "after": 10 }, "billable": true, "tags": ["x"] });
        let patch = serde_json::json!({ "margins": { "after": 0 }, "billable": null, "tags": ["y", "z"] });
        assert_eq!(merged(&base, &patch), serde_json::json!({ "title": "A", "margins": { "before": 5, "after": 0 }, "tags": ["y", "z"] }));
    }

    #[test]
    fn a_field_s_words_for_a_schema() {
        let table = table("task").unwrap();
        let uid = table.iter().find(|f| f.name == "uid").unwrap();
        assert!(described(uid).contains("Read only: Sioul makes it"), "{}", described(uid));
        let at = table.iter().find(|f| f.name == "at").unwrap();
        assert!(described(at).contains("Written: As its time block"), "{}", described(at));
        assert_eq!(writable("task").iter().filter(|n| *n == "title").count(), 1);
        assert!(!readable("task").contains(&"file".to_string()), "internal");
    }

    /// An external invoice's table holds every field its record writes, once
    /// each; the service's are read only, the person's read and written.
    #[test]
    fn an_external_invoice_s_table_holds_every_field_of_its_record() {
        let table = table("external-invoice").expect("a table");
        let names: Vec<&str> = table.iter().map(|f| f.name.as_str()).collect();
        let mut unique = names.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), names.len(), "a field twice: {names:?}");
        let x = || "x".to_string();
        let full = crate::invoice::external::Record {
            format: 1,
            extension: x(),
            id: x(),
            number: x(),
            kind: x(),
            draft: true,
            state: x(),
            date: x(),
            due: x(),
            service_from: x(),
            service_to: x(),
            currency: x(),
            total: x(),
            before_tax: x(),
            tax: x(),
            left: x(),
            paid: true,
            paid_on: vec![x()],
            label: x(),
            customer: x(),
            customer_name: x(),
            credits: x(),
            external_reference: x(),
            purchase_order: x(),
            e_invoicing: x(),
            factur_x: true,
            updated: x(),
            file_name: x(),
            file_sha256: x(),
            gone: true,
            lines: vec![crate::invoice::external::Line::default()],
            key: x(),
        };
        let written = serde_json::to_value(&full).unwrap();
        for key in written.as_object().unwrap().keys() {
            assert!(names.contains(&key.as_str()), "the record's {key} has no place in the table");
        }
        assert_eq!(writable("external-invoice"), ["client", "project", "event", "not_this", "note"]);
        assert!(!readable("external-invoice").contains(&"format".to_string()), "internal");
    }

    /// The records Sioul files in its own lists (step 5 of the plan of 12 December 2026).
    const FILED: [&str; 4] = ["paper", "letter", "contract", "supply"];

    /// Each filed record's table holds every field of its structs once, the
    /// form's and the file's; no rule names a field gone; each field read
    /// only or internal says why.
    #[test]
    fn every_field_of_the_filed_records_has_its_place() {
        for kind in FILED {
            let table = table(kind).unwrap_or_else(|| panic!("{kind}: a table"));
            let names: Vec<&str> = table.iter().map(|f| f.name.as_str()).collect();
            let mut unique = names.clone();
            unique.sort_unstable();
            unique.dedup();
            assert_eq!(unique.len(), names.len(), "{kind}: a field twice: {names:?}");
            assert!(!form_fields(kind).is_empty() && !read_fields(kind).is_empty(), "{kind}: the build's catalogue has its structs");
            for form in form_fields(kind) {
                assert!(names.contains(&form.as_str()), "{kind}: the form's {form} has no place");
            }
            for (read, record) in read_fields(kind) {
                assert!(names.contains(&record.as_str()), "{kind}: the file's {read} has no place in the record (as {record})");
            }
            assert!(stale_rules(kind).is_empty(), "{kind}: rules for fields gone: {:?}", stale_rules(kind));
            for field in &table {
                assert!(field.access == ReadWrite || !field.reason.is_empty(), "{kind}: {} is {:?} with no reason", field.name, field.access);
                assert!(!field.about.is_empty(), "{kind}: {} says nothing of what it holds", field.name);
            }
            assert!(!KNOWN_GAPS.iter().any(|(gap, _)| *gap == kind), "{kind}: tabled, no longer a known gap");
        }
    }

    /// The filed records as serde writes them are in their tables; what
    /// agents write of each, and what stays Sioul's (a paper's id, when it
    /// was added, its antivirus mark; a letter's scan, moved by its state and
    /// folder; a supply's stock, worked out from its movements).
    #[test]
    fn the_filed_records_as_written_are_in_their_tables() {
        let check = |kind: &str, value: serde_json::Value| {
            let names: Vec<String> = table(kind).unwrap_or_default().into_iter().map(|f| f.name).collect();
            for key in value.as_object().expect("an object").keys() {
                assert!(names.contains(key), "{kind}: {key}");
            }
        };
        let day = jiff::civil::date(2030, 1, 2);
        let paper = crate::papers::Paper {
            id: "p".into(),
            kind: crate::papers::Kind::Protection,
            title: "T".into(),
            file: "papers/p.pdf".into(),
            issued: Some(day),
            until: Some(day),
            holder: "Sam".into(),
            notes: "n".into(),
            renewal: "r".into(),
            added: Some(day),
            measure: "protection".into(),
            unchecked: true,
            tags: vec!["home".into()],
        };
        check("paper", serde_json::to_value(paper).unwrap());
        let contract = crate::contracts::Contract {
            id: "c".into(),
            kind: crate::contracts::Kind::Energy,
            title: "T".into(),
            party: "P".into(),
            reference: "R".into(),
            preset: "p".into(),
            started: Some(day),
            renews: Some(day),
            every: "year".into(),
            notice_days: 30,
            cancel: "https://example.org/stop".into(),
            covers: "c".into(),
            notes: "n".into(),
            paper: "p".into(),
            ended: Some(day),
        };
        check("contract", serde_json::to_value(contract).unwrap());
        let item = crate::supplies::Item { id: "i".into(), came_in: "2030-01-02".into(), expiry: "2031-01-02".into(), batch: "b".into(), order: "o".into(), order_mail: "mid:o@example.org".into() };
        let supply = crate::supplies::Supply {
            id: "s".into(),
            name: "Stamps".into(),
            low_at: Some(crate::supplies::Qty::whole(2)),
            bought_by: Some(crate::supplies::Qty::whole(10)),
            fields: [("colour".to_string(), toml::Value::String("red".into()))].into(),
            items: vec![item],
            opening: Some(1),
            ..Default::default()
        };
        check("supply", serde_json::to_value(supply).unwrap());
        let never: [(&str, &[&str]); 4] = [
            ("paper", &["id", "added", "unchecked", "measure", "standing", "for"]),
            ("letter", &["id", "file", "source", "reading", "task_elsewhere", "problem", "linked", "extra", "markdown", "text"]),
            ("contract", &["id", "next_renewal", "cancel_by", "open"]),
            ("supply", &["id", "opening", "stock", "lots", "moves"]),
        ];
        for (kind, names) in never {
            for name in names {
                assert!(!writable(kind).iter().any(|w| w == name), "{kind}: {name} is not written by agents");
            }
        }
        let written: [(&str, &[&str]); 4] = [
            ("paper", &["kind", "title", "file", "until", "holder", "notes", "renewal", "tags"]),
            ("letter", &["sender", "amount", "appointment", "registered", "addressee", "reference", "received", "tags", "state", "folder", "sent_on", "sent_how", "tracking", "project", "task", "status"]),
            ("contract", &["kind", "reference", "preset", "renews", "every", "notice_days", "cancel", "paper", "ended"]),
            ("supply", &["name", "unit", "low_at", "bought_by", "project", "archived", "ean", "items", "fields", "picture"]),
        ];
        for (kind, names) in written {
            for name in names {
                assert!(writable(kind).iter().any(|w| w == name), "{kind}: {name} is written by agents");
            }
        }
        assert!(writable("task").contains(&"supplies_used".to_string()) && !writable("task").contains(&"used_said".to_string()), "what a task used is put right; that it says so follows");
        assert!(!readable("letter").iter().any(|n| n == "source" || n == "reading" || n == "task_elsewhere"), "internal");
    }

    /// The developers' note lists each field of each filed record with its access.
    #[test]
    fn the_developers_note_lists_every_filed_field() {
        let note = crate::files::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/mcp.md")).expect("docs/mcp.md");
        for (kind, heading) in [("paper", "#### A paper's fields"), ("letter", "#### A letter's fields"), ("contract", "#### A contract's fields"), ("supply", "#### A supply's fields")] {
            let section = note.split(heading).nth(1).unwrap_or_else(|| panic!("docs/mcp.md has no “{heading}”")).split("\n#").next().unwrap_or_default();
            for field in table(kind).unwrap() {
                let access = match field.access {
                    ReadWrite => "read and written",
                    ReadOnly => "read only",
                    Internal => "internal",
                };
                let row = format!("| `{}` | {access} |", field.name);
                assert!(section.contains(&row), "docs/mcp.md, “{heading}”: no row “{row}”");
            }
        }
    }
}
