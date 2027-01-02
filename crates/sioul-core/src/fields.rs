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

pub mod groups;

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
    "task", "event", "routine", "reminder", "project", "time", "timer", "background", "background-stretch", "link", "calendar", "contact", "person", "message", "draft", "text", "text-draft", "call", "phone-message", "note", "bookmark", "capture", "paper", "letter", "contract", "supply", "health", "device", "site", "money-account", "budget",
    "movement", "invoice", "external-invoice", "client", "rule", "setting", "recurring", "reserve", "bank-rule",
];

/// The types without a table yet, each with the step of the plan that brings
/// it (`mcp/field-audit/plan.md`, 12 December 2026): the guard test lets
/// them pass until then. Each step takes its types out of this list.
pub const KNOWN_GAPS: &[(&str, &str)] = &[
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
    ("frees", ReadWrite, "", "As the same wait said from the other end (« Libère »): DEPENDS-ON in each task it frees, or, that task's list only read, FINISHTOSTART without GAP in this one; one taken out, the wait taken out at both ends."),
    ("sort_order", ReadOnly, "A step's place among its bigger task's steps: move_step changes it, after or before another step.", ""),
    ("alarms_off", Internal, "What × takes off in the window, never read back: another program's alarm is read in alarms, and taken off by the person.", ""),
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
    ("appointment", ReadWrite, "Option<String>", "The appointment it prepares, sioul:event/<uid>.", "", "Tied as attach_to_event ties it (one time of a repeating appointment: the next), beside any other task before it; null unties it as detach_from_event."),
    ("occurrence", ReadOnly, "String", "The time of a repeating appointment it is tied to.", PAIRING, ""),
    ("due_written", ReadOnly, "String", "The date asked the pairing wrote.", PAIRING, ""),
    ("after_appointment", ReadOnly, "bool", "A step that comes after its appointment (X-SIOUL-ANCHOR:AFTER).", PAIRING, ""),
    ("appointment_from", ReadWrite, "String", "From when it can be done, relative to its appointment (X-SIOUL-ANCHOR;FROM=…): START, END, or a day from the appointment's and an hour, as -P1D@1900 (the day before at 19:00); \"\" unsaid (free now before it, from its end after it).", "", "On its anchor line, for a task tied to an appointment: its start (DTSTART) written from it, followed when that time moves (pairs::set_window)."),
    ("appointment_by", ReadWrite, "String", "By when it is done, relative to its appointment (X-SIOUL-ANCHOR;BY=…): START, END, or a day and an hour, as P0D@1000 (the same day at 10:00); \"\" unsaid (by the appointment's start before it).", "", "On its anchor line, for a task tied to an appointment: its date asked (DUE) written from it, followed when that time moves (pairs::set_window)."),
    ("meal", ReadWrite, "String", "The meal it is tied « Avant » (a cooking), by its own name: \"meal@2\" (a usual meal's id, which never changes when another meal is added or taken out) or a meal added for one day (\"added-…\"); \"meal:2\" for a tie written before meals had ids (re-keyed once); \"\" for none. Laid in that meal's getting-ready time, ending when eating starts.", "", "Its link to the meal's address (X-SIOUL-LINK…;VALUE=URI:sioul:need/<key>) and X-SIOUL-ANCHOR;BY=END:BEFORE, as « Cuisiner… » ties it (mealtie::tied); a usual meal given by its place (\"meal:2\", as health gives them) is written by its own name; \"\" unties it. Refused for a meal the settings do not hold, on a task tied to an appointment or a step its bigger task's appointment places, on a step set after its appointment or given a window (its anchor line is kept), and for each day's meal on a task that does not come back. Untied, only the meal's link and its BY=END:BEFORE line go."),
    ("meal_on", ReadWrite, "Option<Date>", "The day of that meal (X-SIOUL-ON on its link), YYYY-MM-DD; null: each day's meal, for a routine.", "", "With meal, on the same link (mealtie::tied); null for each day's meal: a routine with a rhythm, or « quand je veux » for the day it is called. A day given with no meal is refused."),
    ("template", ReadOnly, "String", "The template it is a turn of, made for one time or one day of an appointment (X-SIOUL-TEMPLATE): the template's UID; \"\" for any other task.", "Written once by the rule « Avant chaque fois » that made it (task/call-template).", ""),
    ("firm_by_tie", ReadOnly, "bool", "Its mark « not negotiable » was set by the rule of what prepares an appointment: it goes with the tie, and stays off once taken off.", PAIRING, ""),
    ("set_aside", ReadOnly, "String", "Set aside by itself once its appointment was over: that appointment's UID.", PAIRING, ""),
    ("brought_back", ReadOnly, "bool", "Brought back since it was set aside.", PAIRING, ""),
    ("set_aside_end", ReadOnly, "i64", "The appointment's end when it set the task aside, Unix seconds.", PAIRING, ""),
    ("cancelled_with", ReadOnly, "bool", "Set aside because its appointment was cancelled, not because it was over.", PAIRING, ""),
    ("untied", ReadOnly, "Vec<String>", "The appointments it was untied from whose event could not be written.", PAIRING, ""),
    ("holder", ReadWrite, "Option<Holder>", "Who takes a child's task: name, address, answer (needs-action, accepted, declined), since, back.", "", "As the child's page answers who takes it: its holder line (X-SIOUL-TAKEN-BY), in a child's list only, for the person or the child's other parent, stamped now; null takes it off. The other parent is never asked by mail from here."),
    ("elsewhere", ReadOnly, "bool", "Someone else takes it, or nobody yet, in a child's list.", "Computed from the child's holders.", ""),
    ("for_others", ReadOnly, "bool", "Assigned to others alone: it names people and none is the person, or it is a step naming nobody of such a task; never in the plan.", "Computed from assigned_to and the person's own cards and addresses; change assigned_to to change it.", ""),
    ("named_above", ReadOnly, "bool", "It names nobody, and a bigger task up its line names someone: its people are that task's (left out of assigned \"nobody\").", "Computed from its bigger tasks' assigned_to; change theirs or its own to change it.", ""),
    ("not_yours", ReadOnly, "bool", "Not the person's: assigned to others alone, or to nobody in a list someone else shares with the person; never in the plan, shown when list_tasks asks for anyone.", "Computed from assigned_to, the person's own cards and addresses, and whose the list is; change assigned_to to change it.", ""),
    ("supplies_used", ReadWrite, "Vec<Use>", "What it used, once done.", "", "As the window's “What it used” puts it right, for a task done: its lines of what it used written anew (a supply it planned and not given, at 0), the stock following (supplies::with_used, settle)."),
    ("used_said", ReadOnly, "bool", "It says what it used.", "Noted with supplies_used.", ""),
    ("supplies_held", ReadWrite, "Vec<Held>", "What each person said they have, in a task that gathers: {by (an address), who, name, quantity, unit, bought, since}, one per person and thing, the latest word of each (X-SIOUL-HAS).", "", "Each line given replaces that person's line on that thing, stamped now when it gives no since; by left out is the person; another person's line may be written, as in the window (supplyneeds::with_held). A line is never removed: quantity null says it unsaid again."),
    ("supplies_list", ReadOnly, "Vec<Line>", "In a task that gathers, the sum of what the things it comes before need, with its own needs: {name, unit, needed, held: [{by, quantity, bought, since}], missing, missing_unsaid, for: [addresses]}; the earlier first; a thing kept from agents left out, and counted.", "Computed from the needs of its events and tasks and supplies_held; never stored.", ""),
    ("turn_used", ReadOnly, "Vec<Use>", "What its last turn used, written into it when that turn ended (X-SIOUL-TURN-USED): each person's Sioul takes its own lines out of its stock for that turn.", "Written when a turn ends, from what it planned.", ""),
    ("turn_used_at", ReadOnly, "Option<i64>", "The turn those lines are for: its end, Unix seconds.", "Written with turn_used.", ""),
    ("resupply", ReadOnly, "String", "The supply a resupply task refills.", "Written by Sioul when it makes the resupply task.", ""),
    ("resupply_by", ReadOnly, "String", "Whose stock a resupply task fills: an address (X-SIOUL-BY on its line); \"\" for the owner of its list.", "Written by Sioul when it makes the resupply task, in a list someone shares with the person.", ""),
    ("origin", ReadOnly, "String", "The message a project's route made it from (mid:…).", "Written once by the route that made it.", ""),
    ("brought", ReadOnly, "Option<About>", "What an extension brought it from: the service's state, labels, people assigned.", "The service's own: changed there.", ""),
    ("series_day", ReadOnly, "Option<Date>", "The day a series on fixed dates was made for (X-SIOUL-SERIES-DAY): each turn is counted from it, clamped to the month.", "Written when a turn ends; editing the dates or the repeat starts a new series.", ""),
    ("brought_from", ReadOnly, "Option<Date>", "The day a routine's turn brought to today was for (X-SIOUL-BROUGHT): left undone, the turn goes back to that day at the day's end.", "Written when « Faire aujourd'hui » or « Refaire » brings a turn to today (the window, or call_template for a routine « quand je veux »).", ""),
    ("run", ReadOnly, "Option<Run>", "A routine's open turn as the person planned it (« Prévoir… », X-SIOUL-RUN): note (what this run is for), by (the day by whose evening its last step is done), from (the usual day it was brought from), takes (it takes the place of that day's run), at; null for any other turn.", "Written by call_template with note or done_by, and by the window's « Prévoir… »; gone with the turn, whose record keeps the note.", ""),
    ("run_note", ReadOnly, "String", "What the run it is part of is for: its own, or its routine's for a step; \"\" for none.", "Read from the routine's run at each reading, never written in a step's file.", ""),
    ("parent_area", ReadOnly, "String", "A step that says no domain of its own: its bigger task's, read in its place; \"\" for any other task.", "Read from its bigger task at each reading (review 24 R24-9), never written in its file: change the bigger task's area.", ""),
    ("preset", ReadOnly, "String", "The routine Sioul offered it was taken from, by its id (X-SIOUL-PRESET); \"\" for none.", "Written once, when the routine is taken (add_routine with preset).", ""),
    ("first_chosen", ReadOnly, "bool", "The day of an offered routine's first run was chosen by the person: « Étaler » never moves it (X-SIOUL-FIRST-CHOSEN).", "Written when the day is chosen: « Autre jour… », add_routine with first, or its start changed before it is ever done.", ""),
    ("turn", ReadOnly, "Option<Turn>", "Its last turn: how it ended (done, skipped), the day it was for, when (X-SIOUL-TURN-ENDED).", "Written when a turn ends: complete_task, or put_off until tomorrow on a turn that skips.", ""),
    ("meaning_on", ReadWrite, "Option<(Date, Meaning)>", "Self-care or chore said for one turn (X-SIOUL-MEANING dated).", "", "As the card's pill says it for a turn: [day, \"care\" or \"chore\"], the line of any other day dropped (one turn is open at a time); null, or [day, \"\"], takes it off (tasks::set_meaning_on)."),
    ("long_on", ReadWrite, "Option<(Date, bool)>", "The version chosen for one turn, true for the long one (X-SIOUL-LENGTH dated).", "", "As the card's length pill chooses it for a turn: [day, true] for the long version, [day, false] for the short one; null takes the choice off (tasks::set_long_on)."),
    ("amount_on", ReadWrite, "Option<(Date, u32)>", "What waits of a routine's open turn as the person said it, with the day it was said (X-SIOUL-AMOUNT dated, chores-routines §4.6).", "", "As « Autre durée… » on a turn that adds up: [day, minutes], the count going on from that day and that number; null takes it off (tasks::set_amount_on). Dropped when the turn ends."),
    ("amount", ReadOnly, "Option<Amount>", "What waits of a routine whose undone turns add up (tight \"adds\"): minutes, periods, ceiling, corrected (amount::of; never days).", "Computed from its rhythm, its usual length, the minutes worked on its turn (its steps' with them) and amount_on.", ""),
    ("done_today", ReadOnly, "bool", "A routine whose turn was done today, none open today: « Refaire » (call_template) opens one more turn today (chores-routines §4.4).", "Computed from its last turn (turn) and its next one.", ""),
    ("turns", ReadOnly, "Vec<Ended>", "Its turns kept in the record (turns/<year>.toml), the newest twenty, oldest first (get_task's turns_before pages back): day, how (done, skipped), at, ticked, minutes (its steps' with them), known (measured, typed, estimated), estimated (the part of minutes not timed: steps ticked without a timer, at their estimates; absent for none), estimated_steps (each of those steps, by UID, with its minutes), opened (when the turn before it ended; 0 for none; absent from an older Sioul's), periods, note (what that run was for; absent for none).", "Written by the acts that end a turn; never by an agent (review 22 R22-17).", ""),
    ("alarms", ReadOnly, "Vec<i64>", "Other programs' alarms on it (VALARM), as instants in Unix seconds: told as an event's are; one Sioul wrote for other programs (X-SIOUL-ALARM) left out.", "Another program's: kept byte for byte, changed in that program.", ""),
    ("put_back", ReadOnly, "Option<PutBack>", "Put back for later today (« Pas maintenant », today.toml): what it waits for the end of (after: an event's or a task's address, need:<key> for a meal or a nap, \"\" for none), the instant it comes back (from, Unix seconds; 0 after the day's other steps), and when it was said (put); null when not put back.", "Written by put_off (until \"later\", an hour of today, with after) and taken out by put_off until \"now\" or \"tomorrow\".", ""),
    ("stopped", ReadOnly, "String", "Where the person stopped on it (« Où j'en étais »): the note of its last stretch of time that has one; \"\" for none.", "Written with a stretch of time: the timer's stop (timer, note) or update_time's note.", ""),
    ("office_hours_from", ReadOnly, "OfficeHoursFrom", "Where the hours it follows while office_hours is set come from: {from, card, name, phone}, from \"own\" (office_times), \"card\" (a card's hours: its address and name), \"usual\" (offices' usual hours) or \"unknown\" (its place's card says none: nothing held back).", "Computed as the plan reads them (opening::hours_for): office_times first, else its place's card, else an office it involves, else the usual hours; change office_times, place or contacts, or the card's hours.", ""),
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
    ("alarms_off", Internal, "What × takes off in the window, never read back: another program's alarm is taken off by the person.", ""),
];

const MEETING: &str = "A meeting with others is never written here: its server would tell every guest.";

const EVENT_FACTS: &[Fact] = &[
    ("uid", ReadOnly, "String", "Its UID; its address is sioul:event/<uid>.", "Sioul makes it with the event, once.", ""),
    ("file", Internal, "String", "Its file on this computer.", "Sioul's own handle on the event: its address names it.", ""),
    ("own_needs", ReadOnly, "Vec<Need>", "What it needs in the person's own words for it (own-time.toml), for an event that may not be written; empty for none.", "Read with the events; written through supplies_needed, which keeps them in the person's own file for such an event.", ""),
    ("own_pays", ReadOnly, "Vec<Pay>", "What there is to pay in the person's own file (own-time.toml), for an event that may not be written; empty for none.", "Read with the events; written through to_pay, which keeps it in the person's own file for such an event.", ""),
    ("calendar", ReadWrite, "String", "Its calendar, as account/id.", "", "Moved there through Sioul's move journal, as update_event's calendar."),
    ("calendar_name", ReadOnly, "String", "Its calendar's name.", "The calendar's own name: agenda_settings gives the calendars.", ""),
    ("read_only", ReadOnly, "bool", "Its calendar can only be read.", "Its server's: a calendar that can only be read is never written.", ""),
    ("status", ReadWrite, "String", "\"confirmed\", \"tentative\", \"cancelled\", or \"\" when it says none (STATUS).", "", "Its main event's STATUS line, as the event card's chooser writes it."),
    ("categories", ReadWrite, "Vec<String>", "Its categories: the person's own when their own file has some, else its CATEGORIES line.", "", "Through one door: its main event's CATEGORIES line; the person's own file (own_time) for a meeting with others, a calendar read only or a Google calendar, never the event."),
    ("categories_from", ReadOnly, "String", "Where its categories come from: \"set\" (its CATEGORIES line), \"set:own-file\" (the person's own file), \"\" when it has none.", "Follows where categories is written.", ""),
    ("area", ReadWrite, "String", "What it is for: \"work\", \"admin\", \"leisure\" or several joined by +; the person's own word for it, else its agenda's.", "", "The person's own file (own_time), for any event, never the event's file; \"\" gives it back to its agenda's."),
    ("area_own", ReadOnly, "bool", "Its area is the person's own word, not its agenda's.", "Follows area.", ""),
    ("meaning", ReadWrite, "String", "Self-care or chore, the person's own word for it: \"care\", \"chore\", or \"\" unsaid; for an event that does not repeat, read as its card reads it (a repeating one reads \"\" and says it for each of its times: meaning_on). It binds nothing: \"care\" does not make it time for you.", "", "The person's own file (own_time), for any event, never the event's file; \"\" or null takes it away, on either kind of event; a word on a repeating event is refused."),
    ("meaning_on", ReadWrite, "MeaningOn", "A repeating event's self-care or chore for each of its times said: {\"<rid>\": \"care\" or \"chore\"}, rid as Sioul keys that time (20261110T100000Z, or 20261110 for a whole day); null for none and for an event that does not repeat. A time not said has none.", "", "The person's own file (own_time), never the event's file: each rid given set (\"\" or null takes that time's away), the other times kept; {rid, meaning} for one time; null takes every time's away. A rid of no time of the event, or a word on an event that does not repeat, is refused."),
    ("projects", ReadWrite, "Vec<String>", "Its projects, by id (REFID).", "", "Its main event's REFID lines; each project open to agents."),
    ("links", ReadOnly, "Vec<Link>", "What it points at (LINK): notes, messages, tasks, web pages.", "link and unlink make and undo ties, wherever they are written.", ""),
    ("relations", ReadOnly, "Vec<Relation>", "Its RELATED-TO lines.", "Written by the pairing and by other programs.", ""),
    ("contacts", ReadOnly, "Vec<String>", "The cards it is with (CONTACT), by address.", "link and unlink tie and untie a contact.", ""),
    ("participants", ReadOnly, "Vec<Participant>", "Its organizer and guests, with each guest's answer.", MEETING, ""),
    ("with_others", ReadOnly, "bool", "A meeting with others: a guest who is not the person, or an organizer who is not the person beside a guest.", "Computed from its guests and organizer.", ""),
    ("task_block", ReadOnly, "bool", "The time block of a task (X-SIOUL-TASK).", "Written with its task: update_task's at and block_minutes move it.", ""),
    ("supplies_needed", ReadWrite, "Vec<Need>", "What it needs (« Ce qu'il faut », RESOURCES): {name, quantity, unit} each; « 250 g Beurre doux » is {name: \"Beurre doux\", quantity: 250, unit: \"g\"}; unit mg, g, kg, ml, cl, l or \"\" (a count); quantity null for none.", "", "Its main event's RESOURCES lines, one a need; for a meeting with others, a calendar read only or a Google calendar, the person's own file (own_time), never the event. Given, the list replaces its needs; [] empties it."),
    ("to_pay", ReadWrite, "Vec<Pay>", "What there is to pay for it (« À payer », X-SIOUL-PAY): {amount, about, means, words, currency} each: amount in units above 0 (2.1), about true when it is about that much, means \"cash\", \"card\" or \"\" unsaid, a few words (« bus »), currency ISO 4217 (EUR when left out). Cash and unsaid are the money to have on them that day.", "", "Its main event's own lines, one a sum; for a meeting with others, a calendar read only or a Google calendar, the person's own file (own_time), never the event. Given, the list replaces its sums; [] empties it."),
    ("before", ReadWrite, "Vec<String>", "The tasks to do before it (« À faire avant »), sioul:task/<uid> each, the one its own line names first.", "", "Each task tied as attach_to_event ties it (its link to the event, and the event's line when it may be written: never a meeting with others); one taken out is untied as detach_from_event, never deleted."),
    ("leg_of", ReadOnly, "Option<Anchor>", "For a leg (a ride or a walk), the appointment it is before or after.", "Made by add_event with anchor; it moves with its appointment.", ""),
    ("way", ReadWrite, "String", "How a journey goes: \"walk\", \"bike\", \"car\", \"bus\", \"train\", \"other\", or \"\" unsaid (X-SIOUL-WAY).", "", "Its own line on a journey (a leg: leg_of), \"\" taking it off; refused on any other event (anchors::with_way)."),
    ("driver", ReadWrite, "Option<Holder>", "Who drives a journey (« Qui conduit »): name, address, answer (needs-action, accepted, declined), since; null when the person drives (X-SIOUL-TAKEN-BY, never a guest).", "", "A journey's holder line (anchors::with_driver): {name, address} asks them (needs-action), null takes it off; refused on any other event. Nobody is invited."),
    ("recurring", ReadOnly, "bool", "It comes back (RRULE, RDATE).", "Computed from repeat and the dates another program added.", ""),
    ("over", Internal, "i64", "When its last time is over, 0 while it goes on.", "Sioul's own, for a client's last visit: repeat says its end.", ""),
    ("repeats", ReadOnly, "bool", "It repeats as the agenda reads it: a rule or dates of its own, or one changed time of a series alone (RECURRENCE-ID, a guest's invitation to one time). meaning (its own word) applies while false, meaning_on (one word a time) while true.", "Computed from its file (agenda::repeats_in).", ""),
    ("created", ReadOnly, "i64", "When it was made (CREATED), Unix seconds; 0 when unsaid.", "Stamped by Sioul when the event is made.", ""),
    ("modified", ReadOnly, "i64", "When it was last changed (LAST-MODIFIED, else DTSTAMP), Unix seconds; 0 when unsaid: what the rules name a move by.", "Stamped by Sioul, and by most programs, at each change.", ""),
];

/// The event's read fields (`agenda::EventRef`) under another name in the record.
const EVENT_READ_AS: &[(&str, &str)] = &[
    ("place_card", "place"),
    ("key", "file"),
    ("summary", "title"),
    ("related", "relations"),
    ("people", "participants"),
    ("guests", "participants"),
    ("cancelled", "status"),
    ("tentative", "status"),
    ("task", "task_block"),
    ("anchor", "leg_of"),
    ("needs", "supplies_needed"),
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
    ("file_updated", ReadOnly, "String", "The change at the service that the PDF kept here is of, while the one of its last change did not come yet; \"\" otherwise.", "Written by Sioul with the file it fetched.", ""),
    ("has_file", ReadOnly, "bool", "Its PDF is kept on this computer.", "Computed from the file kept.", ""),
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
    ("hours", ReadWrite, "CardHours", "Its opening hours, when it is an office's: open and phone (each value, source, checked, holidays_open, updated: the source's own day, reference: the source's id of its record, page: its page there), other (another source's hours shown beside those followed, never counted), closed (the days it is closed besides, each from and to, 2026-12-24; one day needs no to), the free line (note), a second line's text (extra).", "", "Through the card's writer for hours (contacts::with_hours), as its hours form saves them: a second line's text joins the free line; its open calls and outings are ticked “Needs an open office” when it gets hours for the first time."),
    ("kind", ReadWrite, "String", "What the card says it is: \"org\" for an organisation's, \"person\" for a person's, \"\" when it says neither.", "", "\"org\", as the window's “This is an office, a shop or a practice” marks it (contacts::as_office), in its version's own way; \"\" takes the mark off, as the ✕ of its pill on the card does (contacts::not_office)."),
    ("persons", ReadOnly, "Vec<String>", "The persons of the household this card is, by address (sioul:person/<id>): those open to agents.", "Written on the person's side: the person's cards (update_profile).", ""),
    ("changed", ReadOnly, "String", "When the card was last changed, as its REV says it (20261003T120000Z); \"\" when it says none.", "Renewed by each write of Sioul's and of other programs: it follows the card's changes.", ""),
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
    ("places", ReadWrite, "", "As phones: {label, name, lines, postcode, city, state, country, order}, the country an ISO 3166-1 code; its signs, {latitude, longitude, radius, networks}, while where the person is reaches agents."),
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
    ("other", ReadOnly, "What a later version of Sioul writes in the stretch: kept as it is, written by that version.", ""),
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
    ("waits", ReadWrite, "", "Set by the preset short-wait-in-background: the UID of the step whose end started its wait; the wait's own reminder then says its end. Empty once a time is chosen."),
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
    ("converted", ReadOnly, "The routine this sequence became (chores-routines R7), by its task's UID, written once by Sioul when it converts it: the task is the routine now (get_task, update_task, update_routine with its address); \"\" while it is not converted.", ""),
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
    ("care", ReadOnly, "The person's alone to choose, in Agenda ⚙: an agenda that says yes is kept from agents, whole.", ""),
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
    ("owner", ReadWrite, "Option<String>", "Whose it is: me (its events are the person's time); a person (sioul:person/<id>) or a contact (sioul:contact/<UID>), whose events tell nothing and stay out of the day; program (made by a program, a feed, holidays: nobody's time); null while nothing says it but its server.", "", "As the menu « Whose it is » of its row: the configuration's words (agendas::set_owner) and the line in that person's card (FBURL for an agenda read for its availability, else CALURI; another card's taken out), with one Undo; null goes back to its server's word. Given without whose or person. Refused for Sioul's own copies, someone's agenda given to anyone else, and a person or a card kept from agents. The card is left, and the answer says so, without “Share your availabilities”, for one of the person's own agendas and in an address book that cannot be written."),
    ("owner_from", ReadOnly, "String", "Where owner comes from: said (the person's word), card (a contact card's line names its address), server, default.", "Read from the settings, the cards and its server.", ""),
    ("seen_by", ReadOnly, "Option<SeenBy>", "Who sees it, as its server last answered on this device: {people: [{name, contact, access (read, write)}], link (anyone with its link reads it)}; null when its server has not said.", "Sharing is the person's own act, in the window: a share tells the other person.", ""),
    ("server_access", ReadOnly, "String", "What its server allows: write, read, availability (its busy times alone); access is what the person said on top.", "Its server's.", ""),
    ("kind", ReadOnly, "String", "agenda (Agenda ⚙), or list, a list of tasks alone (Tasks ⚙ ▸ Task lists).", "What it takes says it (components).", ""),
];

/// The calendar's read fields (`vdir::Collection`) under another name in the record.
const CALENDAR_READ_AS: &[(&str, &str)] = &[("account", "place"), ("id", "place"), ("dir", "file"), ("name", "display_name"), ("color", "colour")];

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
    ("other", Internal, "Keys a newer Sioul wrote that this one does not know: kept as they are and written back, never read or changed here.", ""),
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
    ("sender_address", ReadWrite, "", "Lines separated by \\n."),
];

const LETTER_FACTS: &[Fact] = &[
    ("id", ReadOnly, "String", "Its id; its address is sioul:letter/<id>.", "Made once from its scan when it is filed.", ""),
    ("file", ReadOnly, "String", "The name of its scan or PDF, never its place.", "Filed by Sioul under its state, folder and year: state and folder move it.", ""),
    ("source", Internal, "String", "Its scan as it was when read: its name, size and time.", "Sioul's own mark, so that a scan is read once.", ""),
    ("received", ReadWrite, "Option<Date>", "The day it came.", "", ""),
    ("reading", Internal, "Reading", "What it says, as a whole.", "Each of its parts is a field of the record: sender, kind, amount, dated, deadline, why, appointment, registered, reference, addressee, subject, sender_address.", ""),
    ("said", ReadOnly, "Vec<String>", "The fields the person confirmed or corrected, emptied ones included: an agent's change of one is refused.", "The person says them in the window.", ""),
    ("by_agent", ReadOnly, "Vec<String>", "The fields an agent wrote, not confirmed by the person since.", "Noted by Sioul as an agent writes a field.", ""),
    ("project", ReadWrite, "String", "Its project, by id; \"\" for none.", "", "A project open to agents, written as `case`, the key every Sioul reads."),
    ("status", ReadWrite, "String", "new until the person is done with it, done then.", "", ""),
    ("task", ReadWrite, "String", "The task made for its date, by its address (sioul:task/<uid>); \"\" for none.", "", "A task the agent may see, tied to the letter as link ties it."),
    ("task_elsewhere", Internal, "String", "The id a list that keeps no UID gave its task.", "Noted by Sioul at its sync, so that the task is found everywhere by it.", ""),
    ("problem", ReadOnly, "String", "Why its scan could not be read, if it could not.", "Sioul's reading of its scan: cleared once a sender is given.", ""),
    ("linked", ReadOnly, "bool", "A scan linked where it is, elsewhere on this computer: never moved.", "Set when the person links scans on the Letters page.", ""),
    ("tags", ReadWrite, "Vec<String>", "Its tags, the person's own words, each once.", "", ""),
    ("state", ReadWrite, "String", "received, sent or draft.", "", "Its scan moved under the state's folder. A written draft made sent is frozen as the window's Mark as sent… freezes it, with sent_on, sent_how and tracking; a written letter sent made a draft again goes back as the window's Back to draft."),
    ("extra", ReadOnly, "Vec<(String, String)>", "The keys of its entry a newer Sioul wrote, each with its value as written.", "Kept as they are, for that newer Sioul.", ""),
    ("markdown", ReadOnly, "String", "The name of the editable source of a letter written in Sioul, never its place; \"\" for a scan.", "update_letter_draft changes a draft's source; it moves with the letter.", ""),
    ("folder", ReadWrite, "String", "The person's own folder its scan is in, as a/b; \"\" for none.", "", "Its scan moved there, never copied; a scan linked from elsewhere stays where it is."),
    ("sent_on", ReadWrite, "String", "The day a written letter went, as its header says; \"\" until then.", "", "With state sent, for a written draft, as the window's Mark as sent…: today when unsaid. A sent letter stays as it left."),
    ("sent_how", ReadWrite, "String", "How a written letter went: post, registered, hand, email or online.", "", "With state sent, for a written draft, as sent_on."),
    ("tracking", ReadWrite, "String", "Its tracking number, as Mark as sent… notes it.", "", "With state sent, for a written draft, as sent_on."),
    ("attachments", ReadOnly, "Vec<Attachment>", "A written letter's attachments, in the order they print: each its file (beside the letter, as <letter>.attached.<file>), from (where it was copied from), pages, fit, layout and turn; [] for a scan.", "Its header's list: update_letter_draft's attachments changes a draft's.", ""),
    ("text", ReadOnly, "String", "Its text as Sioul read it (a scan's text layer, else OCR; a written letter's words), masked as any text.", "Read by Sioul when the letter was filed or written.", ""),
];

const CONTRACT_FORM: &[FormRule] = &[
    ("id", ReadOnly, "Made once from its title when it is added: its address is sioul:contract/<id>.", ""),
    ("preset", ReadWrite, "", "A recurring payment of the budgets, by its id (budgets gives them); \"\" for none."),
    ("every", ReadWrite, "", "year, month, or \"\" when it does not renew on a date."),
    ("notice_days", ReadWrite, "", "0 to 365 days, as the form takes them."),
    ("paper", ReadWrite, "", "A paper of the wallet the agent may see, by its id or address; \"\" for none."),
    ("other", Internal, "Keys a newer Sioul wrote that this one does not know: kept as they are and written back, never read or changed here.", ""),
];

const CONTRACT_FACTS: &[Fact] = &[
    ("next_renewal", ReadOnly, "String", "Its next renewal on or after today; \"\" when none comes.", "Computed from renews and every.", ""),
    ("cancel_by", ReadOnly, "String", "The last day a notice can leave to stop its next renewal.", "Computed from its next renewal and notice_days.", ""),
    ("open", ReadOnly, "bool", "It has not ended.", "Computed from ended.", ""),
    ("projects", ReadOnly, "Vec<String>", "The projects it is tied to, by id.", TIES, ""),
];

const SUPPLY_FORM: &[FormRule] = &[
    ("id", ReadOnly, "Made once from its name when it is added: tasks and movements name it by it.", ""),
    ("area", ReadWrite, "", "work, admin, household, leisure or personal, joined by + (admin+leisure); \"\" for every time."),
    ("low_at", ReadWrite, "", "A number, of what is free; null: never low."),
    ("bought_by", ReadWrite, "", "A number above 0; null: unsaid."),
    ("project", ReadWrite, "", "A project open to agents, by id; \"\" for none."),
    ("ean", ReadWrite, "", "Checked as its card checks it (8, 12, 13 or 14 digits, its check digit right); \"\" for none."),
    ("picture", ReadWrite, "", "A data: address of an image (data:image/…); \"\" for none."),
    ("fields", ReadWrite, "", "By field id, as the supplies' own fields define them: a text, a number, true or false; \"\" takes a value out."),
    ("items", ReadWrite, "", "What is known of each lot, by its id (lots gives them): in, expiry, batch, order, order_mail, opened (the day) and keeps_months (when not the supply's usual); for a medicine's box, serial and full (the units it held when full), not those two; each as its card writes it; a new lot comes in through supply_stock."),
    ("opening", Internal, "When the list moved to its second format with this supply in it: Sioul's own mark for its first lot.", ""),
    ("per_pack", ReadWrite, "", "A number above 0; null: unsaid."),
    ("ean_also", ReadWrite, "", "Codes, each checked as ean is; one another supply holds is refused."),
    ("medicine", ReadWrite, "", "A medicine's id (health gives them), for a supply of the health list alone, one supply a medicine (healthsupplies::tie); \"\" unties."),
    ("medicine_since", ReadOnly, "Stamped by Sioul when the tie to its medicine is made.", ""),
    ("per_take", ReadWrite, "", "A number above 0, for a supply of the health list; null: read from the take's amount."),
    ("keeps_months", ReadWrite, "", "Months it keeps once opened, its lots' usual: 1 to 600, or null; not in the health list."),
];

const STOCK: &str = "Worked out from its movements: supply_stock says a count or what came in; a task done says what it used.";

const SUPPLY_FACTS: &[Fact] = &[
    ("stock", ReadOnly, "Qty", "How many there are now.", STOCK, ""),
    ("planned", ReadOnly, "Qty", "What open tasks plan to use of it.", "Computed from the open tasks' supplies.", ""),
    ("free", ReadOnly, "Qty", "The stock less what open tasks plan.", "Computed from stock and planned.", ""),
    ("low", ReadOnly, "bool", "What is free is at or under low_at.", "Computed from free and low_at.", ""),
    ("none_left", ReadOnly, "bool", "Nothing is free.", "Computed from free.", ""),
    ("lots", ReadOnly, "Vec<Lot>", "Each lot as it stands, the first taken first: {id, quantity, limit (the day to use it by: its printed expiry, or opened and its months, whichever comes first), in, expiry, batch, order, order_mail}, {opened, keeps_months} where said, and for a medicine's box {serial, full}.", STOCK, ""),
    ("moves", ReadOnly, "Vec<Move>", "Its movements, as said: {id, at, on, kind (count, received, used), quantity, task, for, item, holds (a count of that lot alone: how many it holds, quantity being the supply's total then)}.", STOCK, ""),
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
    ("origin", ReadOnly, "String", "How far its origin is proven: \"unknown\" (nothing could be checked), \"server\" (SPF), \"domain\" (DKIM); \"\" for the person's own mail and usurped mail. The author's step (a key kept for its sender) is said when the message is read.", "Computed from its signatures (Authentication-Results); proves who sent it, never that its words are honest.", ""),
    ("unconfirmed", ReadOnly, "String", "The domain whose check failed when it arrived (« Non confirmé »): a badly set server, a forward or a list cause it too; \"\" for most, and once the person said it is legitimate.", "Computed from its signatures: standing writes the person's word.", ""),
    ("waits", ReadOnly, "bool", "It can wait: a newsletter or a list's message in which Sioul recognises nothing else, or mail to an address ranked below the others; shown in muted ink, never with a dot.", "Computed from its headers and what Sioul recognises in it (codes, payments, invitations, sign-in notices…).", ""),
    ("asks", ReadOnly, "String", "What it asks of the person, as the rules marked it: \"answer\" (an invitation), \"check\" (a bill, a refused payment), \"use\" (a code); \"\" for none.", "Set by the rules' action mark-asks and its presets: edit_rule changes or turns them off.", ""),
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
    ("encrypted", ReadOnly, "bool", "Encrypted, or holding an encrypted block (OpenPGP, S/MIME): Sioul's window opens it; its text is not given.", ITS_SENDER, ""),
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
    ("attachments", ReadWrite, "", "Read by name alone: a name given back keeps its file, one left out goes. A file added by its whole path, in the notes folder or Sioul's own, there now."),
    ("kind", ReadOnly, "Made with it: a new message, a reply, a reply to all, a forward.", ""),
    ("original", Internal, "Sioul's copy of the message it answers or forwards: in_reply_to names that message.", ""),
    ("in_reply_to", ReadOnly, "Made with it by draft_reply: the message it answers.", ""),
    ("references", ReadOnly, "Made with it by draft_reply: the conversation it answers.", ""),
    ("dropped", ReadWrite, "", "For a forward: the original's attachments left out, by their index."),
    ("sign", ReadWrite, "", "Signed with the person's OpenPGP key when they send it."),
    ("encrypt", ReadWrite, "", "Encrypted to every recipient's key when sent; an answer to encrypted mail stays encrypted."),
    ("signature_below", ReadWrite, "", "The signature of the address it leaves from goes below the text at Send: never written in body too."),
    ("original_goes", ReadWrite, "", "Where the message answered or forwarded goes at Send: \"below\" the text, as it was; \"in-text\", its words quoted in body already, nothing added; \"attached\", for a forward, whole as one file."),
    ("quote_plain", Internal, "Sioul's own mark: the original was held for usurped or spam, so it is quoted without its look.", ""),
    ("links", ReadWrite, "", "Addresses of what it belongs with, each open to agents, as draft_message takes them."),
    ("for_task", ReadOnly, "Set by a task's own Write…: sending it marks that task done.", ""),
    ("invoice", ReadOnly, "Set by an invoice's Write the mail: sending it marks that invoice sent.", ""),
    ("copy_as_received", Internal, "Sioul's own mark on its copy of the original.", ""),
    ("calendar", ReadOnly, "An invitation Sioul itself carries (an event's guests): written with the event.", ""),
    ("outbox", ReadOnly, "In this computer's outbox: Sioul sends it itself (an invitation, its update or its cancellation); agents never change it.", ""),
    ("queued", ReadOnly, "When it was put in this computer's outbox: Sioul's own.", ""),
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
        "budget" => Some((BUDGET_FORM, BUDGET_FACTS, &[])),
        "recurring" => Some((RECURRING_FORM, RECURRING_FACTS, &[])),
        "reserve" => Some((RESERVE_FORM, RESERVE_FACTS, &[])),
        "money-account" => Some((ACCOUNT_FORM, ACCOUNT_FACTS, &[])),
        "bank-rule" => Some((BANK_RULE_FORM, BANK_RULE_FACTS, BANK_RULE_READ_AS)),
        "invoice" => Some((INVOICE_FORM, INVOICE_FACTS, &[])),
        "client" => Some((CLIENT_FORM, CLIENT_FACTS, &[])),
        "rule" => Some((RULE_FORM, RULE_FACTS, &[])),
        "movement" => Some((&[], MOVEMENT_FACTS, &[])),
        // No form: an external invoice's record is the service's, its fields all facts.
        "external-invoice" => Some((&[], EXTERNAL_FACTS, &[])),
        "contact" => Some((CONTACT_FORM, CONTACT_FACTS, CONTACT_READ_AS)),
        "person" => Some((PERSON_FORM, PERSON_FACTS, &[])),
        "message" => Some((MESSAGE_FORM, MESSAGE_FACTS, &[])),
        "draft" => Some((DRAFT_FORM, &[], &[])),
        _ => shared_rules(kind),
    }
}

/// A data type's table: the form's fields in their order, then the facts
/// beside them; None for a type without one yet (`KNOWN_GAPS`).
pub fn table(kind: &str) -> Option<Vec<Field>> {
    if kind == "setting" {
        return Some(setting_table());
    }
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

/// `described`, its words whole: what `field_groups` says of a field.
pub fn described_whole(field: &Field) -> String {
    let about = field.about.trim();
    match field.access {
        ReadOnly => format!("{about} Read only: {}", field.reason),
        Internal => format!("{about} Internal: {}", field.reason),
        ReadWrite if !field.written.is_empty() => format!("{about} Written: {}", field.written),
        ReadWrite => about.to_string(),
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

// ---------------------------------------------------------------- money, clients, rules, settings (step 6)

const BUDGET_FORM: &[FormRule] = &[
    ("personal", ReadOnly, "The older word for leisure money (an area of \"personal\"): area writes what a budget is for.", ""),
    ("area", ReadWrite, "", "As its card writes it: work, admin, household, leisure, joined by +; \"\" for your own admin."),
    ("person", ReadWrite, "", "As its `sioul:person/<id>` among its links (docs/persons.md), a person open to agents; \"\" takes it out."),
    ("since", ReadWrite, "", "A day (2026-10-01); \"\" takes it out, the budget then starting with the current period."),
    ("links", ReadWrite, "", "Its ties besides its person, whole, each by its address; its person's stays as person says."),
    ("set_aside", ReadWrite, "", "A share in percent, 0 to 100; 0 takes it out, with declare."),
];

const BUDGET_FACTS: &[Fact] = &[
    ("id", ReadOnly, "String", "Its id: its lines, its recurring payments and the rules name it by it.", "Made once from its title when it is added.", ""),
    ("status", ReadOnly, "Status", "Where it stands now, as its page says it: carried in, so far, to come, projected, set aside, the verdict.", "Computed from its lines, its recurring payments and the movements it holds.", ""),
];

const RECURRING_FORM: &[FormRule] = &[
    ("budget", ReadWrite, "", "A budget open to agents, by its id."),
    ("from", ReadWrite, "", "A day (2026-10-01); \"\" for from always."),
    ("until", ReadWrite, "", "A day; \"\" while it goes on: a day ends it, its occurrences after it gone."),
    ("low", ReadWrite, "", "In units without sign, written with its amount's sign; null takes it out."),
    ("high", ReadWrite, "", "In units without sign, written with its amount's sign; null takes it out."),
    ("by_hand", ReadWrite, "", "Not with estimate: an estimate is spent, never paid by hand."),
];

const RECURRING_FACTS: &[Fact] = &[
    ("id", ReadOnly, "Option<String>", "Its id: its lines and the rules name it by it; none for one an older Sioul wrote.", "Given once when it is made.", ""),
    ("key", ReadOnly, "String", "What update_money_record names it by: its id, else #<its place in the file> for one without.", "Its id, else its place.", ""),
];

const RESERVE_FORM: &[FormRule] = &[
    ("as_of", ReadWrite, "", "The day its balance was true (2026-10-01); \"\" today."),
    ("links", ReadWrite, "", "Its ties, whole, each by its address."),
];

const RESERVE_FACTS: &[Fact] = &[
    ("id", ReadOnly, "String", "Its id: the budgets it covers and the bank accounts it tops up name it by it.", "Made once from its title when it is added.", ""),
    ("status", ReadOnly, "ReserveStatus", "Its balance now and how long it lasts, as the budgets' page says it.", "Computed from its balance, its day and the transfers since.", ""),
    ("covers", ReadOnly, "Vec<Cover>", "The budgets whose shortfall it covers at the end of each period, each {budget, sweep}; sweep: their surplus goes back into it.", "Written in the budgets' file by hand: no card of the window writes it.", ""),
];

/// A rule for a bank account's movements (`[[split]]`), as its account's card writes one.
const BANK_RULE_FORM: &[FormRule] = &[
    ("account", ReadWrite, "", "The bank account whose movements it reads, by its id; \"\" for all."),
    ("words", ReadWrite, "", "Whole: any of them in a movement's label, case and accents aside. None: every movement of its direction."),
    ("direction", ReadWrite, "", "credit (money in), debit (money out), or \"\" either; one of the two when it has no words."),
    ("to", ReadWrite, "", "Where such a movement counts: budget:<id>, preset:<a recurring payment's id>, reserve:<id>, or transfer:<a bank account's id>, in no budget."),
];

const BANK_RULE_FACTS: &[Fact] = &[
    ("id", ReadOnly, "String", "Its id; \"\" for a rule an older Sioul made, until it is changed or shared.", "Made once when it is added.", ""),
    ("place", ReadOnly, "usize", "Its place among the rules, from 1: the first that holds decides.", "A rule made goes last.", ""),
];

const BANK_RULE_READ_AS: &[(&str, &str)] = &[("budget", "to"), ("preset", "to"), ("reserve", "to"), ("transfer", "to")];

const ACCOUNT_FORM: &[FormRule] = &[
    ("kind", ReadWrite, "", "bank, paypal, stripe, other, or a processor Sioul knows (presets/processors.json); \"\" a bank."),
    ("exports", ReadWrite, "", "The names its exports give it (an account number, an IBAN), whole; an import adds the one it reads."),
    ("links", ReadWrite, "", "Its ties, whole, each by its address."),
];

const ACCOUNT_FACTS: &[Fact] = &[
    ("id", ReadOnly, "String", "Its id: its movements, its rules and its budgets name it by it.", "Made once from its title when it is added.", ""),
    ("balance", ReadOnly, "Option<Balance>", "Its balance and its day, from its last export: {day, amount}.", "The bank's: read from its exports, never typed.", ""),
];

const ISSUED: &str = "Given when the person issues it, in the window (Issue): a number is never taken back nor given twice, so issuing stays the person's act.";

const INVOICE_FORM: &[FormRule] = &[
    ("format", ReadOnly, "Sioul's own format of the record, written with it.", ""),
    ("kind", ReadWrite, "", "On a draft: invoice or deposit, as the editor's chooser; a credit note stays one."),
    ("draft", ReadOnly, "The draft's own id, made with it and kept after issue: update_invoice names a draft by it.", ""),
    ("series", ReadOnly, ISSUED, ""),
    ("number", ReadOnly, ISSUED, ""),
    ("date", ReadOnly, ISSUED, ""),
    ("period_from", ReadWrite, "", "On a draft, as the editor's service days: both \"\" for the day of issue, said by Sioul."),
    ("period_to", ReadWrite, "", "On a draft, as period_from."),
    ("period_default", ReadOnly, "Sioul's mark that the service day is the day of issue: period_from and period_to write it.", ""),
    ("due", ReadOnly, "Computed from its date of issue and its terms: terms write it.", ""),
    ("terms", ReadWrite, "", "On a draft: {days, end_of_month}, as the editor's terms."),
    ("currency", ReadWrite, "", "On a draft: an ISO 4217 code (EUR); a credit note keeps its invoice's."),
    ("language", ReadWrite, "", "On a draft: the invoice's own language (en, fr)."),
    ("project", ReadOnly, "Chosen when the draft is made (draft_invoice's project): its time is billed from it.", ""),
    ("project_title", ReadOnly, "Its project's title, written with project.", ""),
    ("client_ref", ReadWrite, "", "On a draft: who it bills (a client's address sioul:client/<id>, a client profile's id, a contact's address, or a name as written), as the editor's chooser; its language, currency, terms and order come with it."),
    ("contact", ReadOnly, "From who it bills (client_ref): the card its client's billing identity mails.", ""),
    ("health", ReadOnly, "From who it bills: its client's file holds a health mark.", ""),
    ("client", ReadOnly, "Who it bills as printed, from client_ref and the client's own record (update_client), frozen at issue.", ""),
    ("issuer", ReadOnly, "Who issues it, from Settings ▸ Invoices (edit_config's section invoice), frozen at issue.", ""),
    ("lines", ReadWrite, "", "On a draft, each line by its id with the fields changed (description, details, quantity, unit, price, discount, nature, activity, own_tax, category, rate, exemption); a line without an id added at the end; a line left out taken out, its time set aside. A line of time keeps its minutes."),
    ("totals", ReadOnly, "Computed from its lines, as it would be issued.", ""),
    ("corrects", ReadOnly, "A credit note's invoice, chosen when the credit note is made, in the window.", ""),
    ("deposits", ReadWrite, "", "On a final invoice's draft: the deposit invoices it deducts, by number, each of the same client and currency."),
    ("set_aside", ReadOnly, "The time taken out of it with its lines: lines write it.", ""),
    ("deposit_of", ReadOnly, "A deposit invoice's draft, chosen when the deposit is made, in the window.", ""),
    ("order", ReadWrite, "", "On a draft: the client's purchase order."),
    ("notes", ReadWrite, "", "On a draft: its own notes, each {text}; the preset's legal lines (legal) stay its own."),
    ("penalty_rate", ReadOnly, "From Settings ▸ Invoices, frozen at issue; 0: none, or the rule.", ""),
    ("file", ReadOnly, ISSUED, ""),
    ("file_sha256", ReadOnly, ISSUED, ""),
    ("record_sha256", ReadOnly, ISSUED, ""),
];

const INVOICE_FACTS: &[Fact] = &[
    ("payments", ReadWrite, "Vec<Payment>", "Its payments: those said by hand and those its bank lines paid, each {id, date, amount, means, line, fee}.", "", "Through invoice_paid, as the window's “Paid…” and “Not paid”: a payment said by hand added, the rest paid, or every payment said by hand taken back; a bank line's own stays. A record: no money moves."),
    ("sent", ReadWrite, "String", "The day the mail with it left, \"\" before.", "", "Through invoice_paid's sent, as Sioul notes it when its mail leaves: a record of a mail the person sent, never a mail sent."),
    ("status", ReadOnly, "String", "Where it stands: draft, issued, sent, partly-paid, paid, credited, credit-note, to-pay-back.", "Computed from its number, its payments, its credit notes and its day sent.", ""),
    ("left", ReadOnly, "i64", "What is left to pay (on a credit note, to pay back), in cents.", "Computed from its total, its payments and its credit notes.", ""),
    ("copy_of", ReadOnly, "String", "For a draft that is a sync's conflicted copy of another: the draft it copies.", "Said by its file's name.", ""),
    ("newer", ReadOnly, "bool", "Written by a newer Sioul: read here, never changed.", "Its format's.", ""),
];

const AGENTS_OWN_ACCESS: &str = "The person's own switch for agents (on the client's page): agents never change their own access.";

const CLIENT_FORM: &[FormRule] = &[
    ("id", ReadOnly, "Made once with the client (from its first card): its address is sioul:client/<id>.", ""),
    ("cards", ReadWrite, "", "Its cards by UID, whole: each added or taken out as the client's page does, each a card open to agents; a card is one client's."),
    ("billing", ReadWrite, "", "Its billing identity, each field as the client's form writes it (kind, name, address, delivery, ids, language, currency, terms_days, end_of_month, email, order): in its profile while that profile still names it, else in its record (clients::record::change_billing)."),
    ("profile", ReadOnly, "The client profile it came from (sioul-clients.toml), kept so that an invoice naming it finds it: written by the move.", ""),
    ("from", ReadOnly, "The extension's set its people came from: written by that extension.", ""),
    ("mark", ReadOnly, "The extension's mark of this person: written by that extension.", ""),
    ("agreed", ReadWrite, "", "The day the person noted the client agreed (2026-11-24); null takes it out."),
    ("kept_from_agents", ReadOnly, AGENTS_OWN_ACCESS, ""),
    ("archived", ReadWrite, "", "The day it left the lists; null brings it back."),
    ("brought_back", ReadOnly, "The day it last came back from the archive, noted by Sioul: archiving by itself counts from there.", ""),
    ("declined", ReadWrite, "", "The day it was said to be no client, out of every list; null brings it back."),
    ("joined", ReadOnly, "Same as…, in the window, joins it into another client: the join moves its files and its ties with it.", ""),
    ("freed", ReadOnly, "Said by Sioul when it stands again after the erase of the client it was joined into: {from, missing, read}, the parts of its file not here yet; the person reads it on its page.", ""),
    ("folders_version", ReadOnly, "The folder template's version its file was made with: written when its file is made.", ""),
    ("own_folders", ReadOnly, "Folders of its file alone: made in its file's page, with the folders themselves on the disk.", ""),
    ("generation", Internal, "The store's version of the record as read: Sioul's own handle to write it safely.", ""),
];

const CLIENT_FACTS: &[Fact] = &[
    ("came", ReadOnly, "Option<Date>", "The last day they came to an appointment, from the appointments open to you that are in the calendar; null when none is.", "Worked out from the calendar.", ""),
    ("service", ReadOnly, "Option<Service>", "What the service it came from says of it: {address, ids}, each id {kind, value}; null without one.", "The service's word, written by its extension at each refresh (service.toml); the client's own billing identity is billing.", ""),
    ("service_filled", ReadOnly, "Filled", "The parts of its billing identity filled once from its service: {address, ids}, each true once filled, and never filled again.", "Written by the fill itself (service-filled.toml).", ""),
];

const RULE_BY_STEP_9: &str = "Read only to agents until the person's switch “Agents may edit your own rules” (Settings ▸ AI agents, step 9 of the plan) opens it: an agent's rule is saved off, and the person turns it on.";

const RULE_FORM: &[FormRule] = &[
    ("id", ReadOnly, "Given when the rule is made; edit_rule names the agent's own rule by it.", ""),
    ("on", ReadOnly, RULE_BY_STEP_9, ""),
    ("since", ReadOnly, "Stamped by Sioul when the rule is made or turned on: it acts on what comes from then on.", ""),
    ("when", ReadWrite, "", "Through edit_rule, for a rule an agent wrote; the person's own rules stay theirs until the switch of step 9."),
    ("then", ReadWrite, "", "Through edit_rule, as when."),
    ("preset", ReadOnly, "The preset a rule was made from, written when it is made from one.", ""),
    ("needs", ReadOnly, "Computed from what the rule uses: the phase of the wiring it needs.", ""),
    ("origin", ReadOnly, "The older setting it does the work of, written when Sioul converts that setting.", ""),
    ("by", ReadOnly, "Who wrote it last, stamped by Sioul: an agent's rule runs only within what the person opened.", ""),
];

const RULE_FACTS: &[Fact] = &[
    ("unknown", ReadOnly, "Vec<String>", "What this Sioul does not know in it: kept as written, never run.", "Said by Sioul when it reads the rule.", ""),
    ("runs", ReadOnly, "bool", "It runs now: on, known, within what the person opened.", "Computed from on, needs and its reach.", ""),
    ("not_running_because", ReadOnly, "Option<String>", "Why an agent's rule does not run, in a sentence.", "Computed from its reach.", ""),
    ("sentence", ReadOnly, "String", "The rule in a sentence, as the Rules page says it.", "Made from when and then.", ""),
];

/// A movement: one sum of money in or out, from all its sources (the
/// bank's line, a recurring payment's occurrence, a line, a mail), as the
/// money tools give it (`moneylist::data`). No struct of the window writes
/// it whole: the acts change it (`movements::acts`), so its table is facts.
const MOVEMENT_FACTS: &[Fact] = &[
    ("address", ReadOnly, "String", "Its address, sioul:movement/<key>: its first source's key.", "Its sources'.", ""),
    ("day", ReadWrite, "String", "The day it happened, else the day announced or planned.", "", "As the money page's card changes it (movements::acts::change): never the bank's line's day."),
    ("expected", ReadOnly, "Option<String>", "The day planned or announced, when the bank's came another day.", "Computed from its sources.", ""),
    ("who", ReadWrite, "String", "Who: the payee or the payer.", "", "As its card names it (acts::change's label)."),
    ("way", ReadOnly, "String", "in, out or between your accounts.", "The sign of its amount: amount writes it.", ""),
    ("amount", ReadWrite, "f64", "What moved the account, signed (in units).", "", "As its card (acts::change's net): never the bank's line's amount."),
    ("about", ReadOnly, "bool", "Its amount is about that much.", "Its recurring payment's: that record's about writes it.", ""),
    ("currency", ReadOnly, "String", "ISO 4217: the ledger's money is euros.", "The ledger's, or the bank line's own.", ""),
    ("gross", ReadWrite, "Option<f64>", "What was paid (money out) or what the payer paid (money in), signed as amount; null when unknown.", "", "As its card (acts::change's gross)."),
    ("gross_currency", ReadOnly, "Option<String>", "The currency of gross, when another.", "The processor's.", ""),
    ("fees", ReadWrite, "Vec<Fee>", "Its fees, each {kind, amount, from, about}: kind processor, commission, conversion, contributions or bank.", "", "As its card (acts::change's fees): each {kind, amount}, said by hand; from and about are Sioul's."),
    ("fees_unknown", ReadOnly, "bool", "Its fees are not known yet.", "Computed from its sources.", ""),
    ("origin", ReadOnly, "String", "Where its bank line came from: empty for an export taken in, \"mail\" for a payment service's own proven message, \"feed\" for an extension that brings money.", "Computed from its bank line; an export or a feed that gives the same line completes it.", ""),
    ("category", ReadOnly, "String", "Its bank line's merchant category code (four digits, ISO 18245), as a feed gave it; \"\" when unknown.", "Its bank line's, as the feed gave it.", ""),
    ("aliases", ReadOnly, "Vec<String>", "The other ids its bank line is known by, when two sources gave the same line.", "Computed when a second source gives the same line.", ""),
    ("paid_on", ReadWrite, "Option<String>", "The day it was paid at the processor, which a declaration counts; null: its day.", "", "As its card (acts::change's paid_on)."),
    ("budgets", ReadWrite, "Vec<Share>", "Its budgets, each {id, title, amount}: one, or its parts.", "", "One budget, as its card moves it (acts::change's budget), or its parts between budgets, as the money page's split writes them (update_movement's parts, acts::move_to). Each budget open to agents."),
    ("account", ReadWrite, "Option<String>", "The bank account, by its id.", "", "As its card (acts::change's account)."),
    ("area", ReadOnly, "String", "What it is for (docs/areas.md).", "Its budgets', else its account's: budgets writes it.", ""),
    ("state", ReadWrite, "String", "planned, announced, not-final, done…", "", "planned or not, as its card's “Planned” (acts::change's planned); the other states come from its sources."),
    ("note", ReadWrite, "String", "Your own words about it.", "", "As its card (acts::change's note)."),
    ("ties", ReadOnly, "Vec<String>", "What else it is tied to: tasks, events, projects, notes.", "link and unlink make and undo its ties.", ""),
    ("sources", ReadOnly, "Vec<Source>", "Every source, its anchor first: {kind, key, address, probable}.", "Its sources' own: the bank's export, a mail, a line, a recurring payment.", ""),
    ("made", ReadOnly, "Option<String>", "When Sioul wrote its line.", "Stamped by Sioul.", ""),
    ("changed", ReadOnly, "Option<String>", "When its line was last changed.", "Stamped by Sioul at each change.", ""),
    ("carried", ReadOnly, "Vec<Carried>", "What a payout carried: each payment it gathers.", "Computed from the processor's lines.", ""),
    ("carried_by", ReadOnly, "Option<String>", "The payout that carried it, by its address.", "Computed from the processor's lines.", ""),
];

/// The settings agents read and never write, by key or table: the person's
/// own switches for agents (`[mcp]`: things in no project, texts and calls,
/// work accounts, the spam filter's tools; the clients' files and what is
/// tied to a client; the master switch of AI agents; the person's own
/// health, whose row writes the persons' store). Agents never change their
/// own access; nor what keeps a client's file from being erased too soon
/// (the keeping time, the answer on the health profession and what has it asked).
pub const ACCESS_SWITCHES: &[&str] = &[
    "mcp",
    "clients.protect.agents_files",
    "clients.protect.keep_tied",
    "clients.protect.health_profession",
    "clients.protect.health_marked",
    "clients.protect.kept_years",
    "features.ai",
    crate::agents::OWN_HEALTH_KEY,
];

/// Where scans arrive: every PDF and picture there is read as a letter, whose
/// text agents get. Set by the person alone, in Settings (the owner's yes of
/// 31 December 2026): an agent that pointed it at the papers or the notes
/// would read there what is kept from agents.
pub const SCANS_FOLDER: &str = "letters.inbox";

/// Why an agent never sets `SCANS_FOLDER`.
pub const SCANS_FOLDER_KEPT: &str = "Where scans arrive is the person's own to choose (the Letters page's ⚙): every PDF and picture there is read as a letter, whose text agents get. Agents read it, never change it.";

/// What says which mail an account holds and whether it is a work account
/// (`config::Account::is_microsoft_work`, `maildir_path`, the `id` its folder
/// is named after): written by the account's sign-in and by the person. An agent that changed one would open
/// to itself the mail the work accounts' switch keeps.
pub const ACCOUNT_IDENTITY: [&str; 5] = ["id", "kind", "maildir", "auth", "microsoft_kind"];

/// Why an agent never sets one of `ACCOUNT_IDENTITY`.
pub const ACCOUNT_IDENTITY_KEPT: &str = "What an account is, how it signs in and where its mail lies are written by its sign-in in Settings ▸ Accounts: they say whether it is a work account, whose mail the person opens to agents or not. Agents read them, never change them.";

/// Whether a setting's key is one of `ACCOUNT_IDENTITY`, in the file
/// (`account.<id>.auth`) or in the catalogue (`account[].auth`).
pub fn is_account_identity(key: &str) -> bool {
    key.strip_prefix("account.").or_else(|| key.strip_prefix("account[].")).and_then(|rest| rest.rsplit('.').next()).is_some_and(|last| ACCOUNT_IDENTITY.contains(&last.trim().trim_matches(['"', '\''])))
}

/// Whether a setting's key is the health mark of a folder, a kind of record
/// or a field of the clients' files (`clients.folder.<id>.health`…): what it
/// marks is kept from agents with it, so that it is the person's alone.
fn is_client_health_mark(key: &str) -> bool {
    (key.starts_with("clients.folder.") || key.starts_with("clients.kind.")) && key.rsplit('.').next().is_some_and(|last| last.trim_matches(['"', '\'']) == "health")
}

/// Whether a key is a table of the clients' template that can hold such a mark.
fn holds_client_health_mark(key: &str) -> bool {
    matches!(key.split('.').collect::<Vec<_>>().as_slice(), ["clients", "folder" | "kind"] | ["clients", "folder" | "kind", _] | ["clients", "kind", _, "field"] | ["clients", "kind", _, "field", _])
}

/// Whether a setting's key is one of the person's switches for agents (`ACCESS_SWITCHES`), or below
/// one, or a health mark of the clients' files.
pub fn is_access_switch(key: &str) -> bool {
    let key = key.trim().trim_matches('.');
    is_client_health_mark(key) || ACCESS_SWITCHES.iter().any(|switch| key == *switch || key.starts_with(&format!("{switch}.")))
}

/// Whether a setting's key is a table that holds one of the person's
/// switches for agents (`clients`, `clients.protect`): written whole, it
/// would change them; each of its other keys is written alone.
pub fn holds_access_switch(key: &str) -> bool {
    let key = key.trim().trim_matches('.');
    holds_client_health_mark(key) || !key.is_empty() && ACCESS_SWITCHES.iter().any(|switch| switch.starts_with(&format!("{key}.")))
}

const ACCESS_SWITCH: &str = "The person's own switch for agents (Settings ▸ AI agents): agents never change their own access.";

/// The settings of the file that are Sioul's own working values, never the person's.
const SETTING_INTERNAL: &[(&str, &str)] = &[("format", "The file's format: Sioul's own, written by its migrations.")];

/// The settings' table: every key of config.toml as Sioul's catalogue
/// declares it (`config::KEY_CATALOG_JSON`, made when Sioul is built from
/// the configuration's structs and their documentation), each read and
/// written through `edit_config`, the person's switches for agents read
/// only (`ACCESS_SWITCHES`); a device's line through `devices`.
fn setting_table() -> Vec<Field> {
    let catalogue: Value = serde_json::from_str(crate::config::KEY_CATALOG_JSON).unwrap_or(Value::Null);
    let mut out: Vec<Field> = Vec::new();
    for field in catalogue["fields"].as_array().into_iter().flatten() {
        let word = |key: &str| field[key].as_str().unwrap_or_default().to_string();
        let name = word("path");
        if name.is_empty() || out.iter().any(|f| f.name == name) {
            continue;
        }
        let internal = SETTING_INTERNAL.iter().find(|(key, _)| *key == name);
        let (access, reason, written) = match internal {
            Some((_, why)) => (Internal, (*why).to_string(), String::new()),
            None if is_access_switch(&name) => (ReadOnly, ACCESS_SWITCH.to_string(), String::new()),
            None if name == SCANS_FOLDER => (ReadOnly, SCANS_FOLDER_KEPT.to_string(), String::new()),
            None if is_account_identity(&name) => (ReadOnly, ACCOUNT_IDENTITY_KEPT.to_string(), String::new()),
            None if name.starts_with("device.") => (ReadWrite, String::new(), "Through devices, as Settings ▸ Devices writes a device's line (device_said).".to_string()),
            None => (ReadWrite, String::new(), String::new()),
        };
        let about = match word("description") {
            about if about.is_empty() => format!("The setting {name}."),
            about => about,
        };
        out.push(Field { name, access, reason, written, about, shape: word("type"), in_form: true });
    }
    out
}

// ---------------------------------------------------------------- step 8: what the phones share, notes, bookmarks, sites, devices

/// A text's own fields: the phone's.
const PHONE_TEXT: &str = "The phone's: its provider's row as the phone shared it, never written by Sioul; nothing here sends a text.";

/// The Porch's word on a text, a call or a phone's message (`notices`).
const MARK_ABOUT: &str = "The Porch's word on it: new, dismissed, read or done.";
const MARK_WRITTEN: &str = "As the Porch's buttons say it, in this computer's log of words, which every device reads: dismissed, read (a text's conversation read up to it too; a call has no read state) or done; new is no word, and Undo in the window takes one back.";

const TEXT_FORM: &[FormRule] = &[
    ("id", ReadOnly, PHONE_TEXT, ""),
    ("at", ReadOnly, PHONE_TEXT, ""),
    ("thread", ReadOnly, PHONE_TEXT, ""),
    ("box", ReadOnly, PHONE_TEXT, ""),
    ("with", ReadOnly, PHONE_TEXT, ""),
    ("from", ReadOnly, PHONE_TEXT, ""),
    ("body", ReadOnly, PHONE_TEXT, ""),
    ("sub", ReadOnly, PHONE_TEXT, ""),
    ("picture", ReadOnly, PHONE_TEXT, ""),
    ("parts", ReadOnly, PHONE_TEXT, ""),
    ("fields", ReadOnly, PHONE_TEXT, ""),
    ("addrs", ReadOnly, PHONE_TEXT, ""),
    ("key", ReadOnly, PHONE_TEXT, ""),
    ("deleted", ReadOnly, PHONE_TEXT, ""),
    ("moved", ReadOnly, PHONE_TEXT, ""),
];

const TEXT_FACTS: &[Fact] = &[
    ("address", ReadOnly, "String", "Its address, sioul:text/<fingerprint>: links and link name it by it.", "Made from what the text is (`texts::Print`): the same on every phone.", ""),
    ("conversation", ReadOnly, "String", "Its conversation: its people's numbers as Sioul keys them, joined by commas.", "Made from its people.", ""),
    ("sent", ReadOnly, "i64", "When its sender sent it (ms), as its operator stamped it; 0 when not known.", PHONE_TEXT, ""),
    ("phone", ReadOnly, "String", "The phone whose log holds it, by its name in the sharing.", PHONE_TEXT, ""),
    ("read", ReadWrite, "bool", "Read in Sioul: its conversation is read up to it (a text out is read).", "", "As opening its conversation in the Texts page writes it: a read mark up to it, which every device reads. Only true is written: Undo in the window takes a read mark back."),
    ("archived", ReadWrite, "bool", "Its conversation is archived: out of the Texts list until a newer text comes.", "", "As the Texts page's Archive and Put back write it: a mark every device reads."),
    ("mark", ReadWrite, "String", MARK_ABOUT, "", MARK_WRITTEN),
];

const TEXT_DRAFT_FORM: &[FormRule] = &[
    ("id", ReadOnly, "Made with the draft, once: update_text_draft names it by it.", ""),
    ("to", ReadWrite, "", "One person's number, as draft_text takes it (a group or a short number refused): the draft goes into that conversation."),
    ("conversation", ReadOnly, "Made from the number it goes to: write `to`.", ""),
    ("body", ReadWrite, "", "Its words, as draft_text takes them; it stays a draft, never sent."),
    ("written", ReadOnly, "Stamped when it is written (ms).", ""),
    ("by", ReadOnly, "The agent that wrote it, as its client named itself: stamped when it is written.", ""),
];

/// A call's own fields: the phone's.
const PHONE_CALL: &str = "The phone's: what its call history or its screening noted, never written by Sioul.";
const ON_THE_PHONE: &str = "Kept on the phone that screened it: its log leaves it out, so a computer reads it empty.";

const CALL_FORM: &[FormRule] = &[
    ("at", ReadOnly, PHONE_CALL, ""),
    ("key", ReadOnly, PHONE_CALL, ""),
    ("number", ReadOnly, ON_THE_PHONE, ""),
    ("hidden", ReadOnly, PHONE_CALL, ""),
    ("presentation", ReadOnly, ON_THE_PHONE, ""),
    ("who", ReadOnly, PHONE_CALL, ""),
    ("name", ReadOnly, PHONE_CALL, ""),
    ("column", ReadOnly, PHONE_CALL, ""),
    ("why", ReadOnly, PHONE_CALL, ""),
    ("rang", ReadOnly, PHONE_CALL, ""),
    ("verified", ReadOnly, PHONE_CALL, ""),
    ("called", ReadOnly, PHONE_CALL, ""),
];

const CALL_FACTS: &[Fact] = &[
    ("address", ReadOnly, "String", "Its address, sioul:call/<phone>:<start>-<in|out>: links and link name it by it.", "Made from its phone, its start and its way.", ""),
    ("phone", ReadOnly, "String", "The phone it came to or went from, by its name in the sharing.", PHONE_CALL, ""),
    ("out", ReadOnly, "bool", "The person called; else they did.", PHONE_CALL, ""),
    ("answered", ReadOnly, "bool", "Taken: answered here or on another device of the line; a call of the person's that connected.", PHONE_CALL, ""),
    ("seconds", ReadOnly, "i64", "How long it lasted once answered, in seconds.", PHONE_CALL, ""),
    ("kind", ReadOnly, "String", "What its phone's history says it was (incoming, outgoing, missed, rejected, elsewhere), or the screening's word (declined, rang).", PHONE_CALL, ""),
    ("screened", ReadOnly, "bool", "The phone's screening noted it: who, column, why, rang, verified and called say what.", PHONE_CALL, ""),
    ("with", ReadOnly, "String", "Whom it was with, as the address books or the phone's contacts name them; \"a hidden number\".", "Read from the address books, the phone's contacts and its number.", ""),
    ("mark", ReadWrite, "String", MARK_ABOUT, "", MARK_WRITTEN),
];

/// A phone's message's own fields: the phone's.
const PHONE_MESSAGE: &str = "The phone's: what it heard of another app's notification, never written by Sioul; nothing here answers it.";

const PHONE_MESSAGE_FORM: &[FormRule] = &[
    ("at", ReadOnly, PHONE_MESSAGE, ""),
    ("id", ReadOnly, PHONE_MESSAGE, ""),
    ("app", ReadOnly, PHONE_MESSAGE, ""),
    ("label", ReadOnly, PHONE_MESSAGE, ""),
    ("kind", ReadOnly, PHONE_MESSAGE, ""),
    ("talk", ReadOnly, PHONE_MESSAGE, ""),
    ("notice", ReadOnly, PHONE_MESSAGE, ""),
    ("title", ReadOnly, PHONE_MESSAGE, ""),
    ("group", ReadOnly, PHONE_MESSAGE, ""),
    ("name", ReadOnly, PHONE_MESSAGE, ""),
    ("key", ReadOnly, PHONE_MESSAGE, ""),
    ("who", ReadOnly, PHONE_MESSAGE, ""),
    ("always", ReadOnly, PHONE_MESSAGE, ""),
    ("circle", ReadOnly, PHONE_MESSAGE, ""),
    ("text", ReadOnly, PHONE_MESSAGE, ""),
    ("picture", ReadOnly, PHONE_MESSAGE, ""),
    ("code", ReadOnly, PHONE_MESSAGE, ""),
    ("withheld", ReadOnly, PHONE_MESSAGE, ""),
    ("shows", ReadOnly, PHONE_MESSAGE, ""),
    ("pad", Internal, "Spaces that give every line one length once sealed: no data.", ""),
];

const PHONE_MESSAGE_FACTS: &[Fact] = &[
    ("phone", ReadOnly, "String", "The phone that heard it, by its name in the sharing.", PHONE_MESSAGE, ""),
    ("mark", ReadWrite, "String", MARK_ABOUT, "", MARK_WRITTEN),
];

/// What a note's text says, read from it.
const FROM_ITS_TEXT: &str = "Read from its text: write `front` or `body`.";

const NOTE_FORM: &[FormRule] = &[
    ("path", ReadWrite, "", "As the Notes page renames a note, in its folder (the Notes page moves none to another): the notes, tasks and ties that name it follow."),
    ("kind", ReadOnly, "Its file's, by the extension of its name: Markdown, a picture, a PDF, a sound.", ""),
    ("title", ReadOnly, "Read from its text: front's title, else the first heading of its body, else its file's name; write `front` or `body`.", ""),
    ("tags", ReadOnly, "Read from its text: front's tags and the #tags of its body; write `front` or `body`.", ""),
    ("aliases", ReadOnly, FROM_ITS_TEXT, ""),
    ("links", ReadOnly, "Read from its text; link and unlink make and undo ties.", ""),
    ("checkboxes", ReadOnly, "Read from its body; check_item ticks one.", ""),
    ("front", ReadWrite, "", "Key by key, each a list of texts, as the note's front matter writes it: a key given is written as a list, null or [] takes it out; the other keys, their comments and the body stay as written."),
    ("modified", ReadOnly, "Stamped by its file at each change.", ""),
    ("created", ReadOnly, "Read from front's created or date, else the day its file was made; write `front`.", ""),
];

const NOTE_FACTS: &[Fact] = &[
    ("uri", ReadOnly, "String", "Its address, sioul:note/<path>.", "Made from its path: write `path`.", ""),
    ("body", ReadWrite, "String", "Its text after the front matter, masked as any text given to agents; \"\" for a picture, a PDF or a sound.", "", "Written whole over the note, its front matter kept as it is, under the notes' lock, as the Notes page saves a note; a picture, a PDF or a sound has none."),
];

const BOOKMARK_FORM: &[FormRule] = &[
    ("format", Internal, "Its file's format number: Sioul's own.", ""),
    ("id", ReadOnly, "Made once with the bookmark: its address is sioul:bookmark/<id>.", ""),
    ("address", ReadOnly, "Given when the bookmark is made: another address is another bookmark (add_bookmark), as in the Bookmarks page.", ""),
    ("file", ReadOnly, "The name of a file kept in the store when the bookmark is made: another file is another bookmark, added in the Bookmarks page.", ""),
    ("links", ReadWrite, "", "Each an address Sioul knows or a web page, as link checks them; a thing kept from agents refused."),
    ("made", ReadOnly, "Stamped when it is made.", ""),
    ("changed", ReadOnly, "Stamped at each change.", ""),
    ("other", Internal, "Keys a newer Sioul wrote that this one does not know: kept as they are and written back, never read or changed here.", ""),
];

const BOOKMARK_FACTS: &[Fact] = &[("uri", ReadOnly, "String", "Its address, sioul:bookmark/<id>.", "Made from its id.", "")];

/// What a capture saved as it ran.
const CAPTURED: &str = "Written by the capture as it ran: what it saved, never changed after.";

const CAPTURE_FORM: &[FormRule] = &[
    ("format", Internal, "Its record's format number: Sioul's own.", ""),
    ("bookmark", ReadOnly, CAPTURED, ""),
    ("id", ReadOnly, CAPTURED, ""),
    ("started", ReadOnly, CAPTURED, ""),
    ("ended", ReadOnly, CAPTURED, ""),
    ("how", ReadOnly, CAPTURED, ""),
    ("ended_by", ReadOnly, CAPTURED, ""),
    ("next", ReadOnly, CAPTURED, ""),
    ("session", ReadOnly, CAPTURED, ""),
    ("skipped", ReadOnly, CAPTURED, ""),
    ("agents", ReadOnly, "The person's own word on agents for this capture, on its card: agents never change their own access.", ""),
    ("keep", ReadWrite, "", "As its card's Keep this one and Let go write it: kept, it is never removed to make room; let go, it goes when a newer capture comes, never at once, so that Undo puts it back whole."),
    ("engine", ReadOnly, CAPTURED, ""),
    ("sioul", ReadOnly, CAPTURED, ""),
    ("resumed", ReadOnly, "Written when the capture is taken up again where it stopped.", ""),
    ("device", Internal, "Which device took it last, so that another waits before going on with it: Sioul's own.", ""),
    ("page", ReadOnly, CAPTURED, ""),
];

const SITE_FORM: &[FormRule] = &[
    ("id", ReadOnly, "Made once with the site: its address is sioul:site/<id>.", ""),
    ("url", ReadWrite, "", "https only, as the Sites page takes it: a site's sign-in never travels in clear."),
    ("kind", ReadWrite, "", "One of mailbox, chat, video, social, dating, other; written as the site's `site` key."),
    ("announced_by", ReadWrite, "", "The domains whose mail announces it (example.org); [] for its own address's domain again."),
    ("area", ReadWrite, "", "work, admin, household, leisure, joined by +; \"\" for as its type goes."),
    ("personal", ReadOnly, "Computed from its area: admin or leisure; write `area`.", ""),
];

const SITE_FACTS: &[Fact] = &[
    ("uri", ReadOnly, "String", "Its address, sioul:site/<id>.", "Made from its id.", ""),
    ("person", ReadWrite, "String", "Whom it is opened for, as its card's « Ouvert pour » says: a person of the household by id (`persons` gives them), \"\" for the person themself.", "", "A person open to agents, by id or address, or \"\"; a tie kept on this computer (its ties' file), never in config.toml."),
];

/// A device's facts: its own.
const OF_THE_DEVICE: &str = "The device's own: what its entry in the sharing says of it.";

const DEVICE_FORM: &[FormRule] = &[
    ("name", ReadWrite, "", "As its card names it: one line, 60 characters at most; \"\" for its system's name again."),
    ("area", ReadWrite, "", "What it is for: work, admin, household, leisure, joined by +; \"\" for everything."),
    ("at", ReadWrite, "", "A cell by time (work, admin, leisure, meals, sleep): the areas that come forward on it then, joined by +, or none; a time left out is as its areas say."),
    ("changed", ReadOnly, "Stamped when what it is for or a cell changes.", ""),
    ("number", ReadWrite, "", "A phone's own number, as its card takes it (a whole number, keyed as Sioul keys numbers); \"\" for the one Android gives again."),
    ("calls", ReadOnly, "What a phone lets ring: written key by key through the devices tool (set calls.…), the card's own door, which says what it rings more than the phone did.", ""),
    ("code_fetch", ReadOnly, "A phone's faster fetch for codes after an unlock, said for that phone: written through the devices tool (set code_fetch: on, off or usual), as the phone's card writes it.", ""),
    ("messages", ReadWrite, "", "What each app of a phone sends to the person's computers, by its package or its name: {\"Signal\": {\"send\": \"words\", \"answers\": true}}. `send`: off, who (who and when), words, or usual (the words for the phone's SMS app, nothing for another); `answers`: whether the computers may reply. An app left out stays as it is. Needs the row of the phone's messages."),
];

const DEVICE_FACTS: &[Fact] = &[
    ("id", ReadOnly, "String", "Its id in the sharing: the devices tool names it by it.", OF_THE_DEVICE, ""),
    ("here", ReadOnly, "bool", "It is this computer.", OF_THE_DEVICE, ""),
    ("system", ReadOnly, "String", "As its system names it: a computer's host name, a phone's model.", OF_THE_DEVICE, ""),
    ("form", ReadOnly, "String", "What it is: phone, tablet, computer; \"\" when its entry does not say.", OF_THE_DEVICE, ""),
    ("state", ReadOnly, "String", "How it is now, as a code: in-use, closed, quiet, silent, off, ahead, older, unread, holds.", OF_THE_DEVICE, ""),
    ("joined", ReadOnly, "bool", "A sharing folder is set on this computer, so that it is among the devices of the sharing.", OF_THE_DEVICE, ""),
    ("number_android", ReadOnly, "String", "The number its entry says Android gives; \"\" none.", OF_THE_DEVICE, ""),
    ("calls_offered", ReadOnly, "bool", "Its card has a section Calls: a phone, or a device that screens calls.", OF_THE_DEVICE, ""),
    ("reads_calls_lines", ReadOnly, "bool", "Its Sioul reads a phone's own table of calls.", OF_THE_DEVICE, ""),
    ("messages_applied", ReadOnly, "Option<Value>", "What a phone last said it applies: `part` (it shares its messages; off, nothing leaves it), `follows` (its Sioul reads `messages`), `sms_app`, and `apps` by package (name, send, answers): not yet as `messages` says, it has not read the change yet. Null for a device that is no phone.", OF_THE_DEVICE, ""),
    ("shares", ReadOnly, "BTreeMap<String,bool>", "What it shares with your other devices, part by part; null when it does not say.", "Chosen on each device alone: this computer's, one part at a time through the devices tool (set shares.<part>: on or off).", ""),
    ("dnd", ReadOnly, "Option<Device>", "Its do-not-disturb as it last wrote it (kind, name, pressed, on, until, why, silenced, line, at, via, mode…); null when it never wrote one.", "Written by that device alone, as its switch and its system say.", ""),
];

/// The rules of the types step 8 of the plan brings (`rules_of`).
fn shared_rules(kind: &str) -> Option<(&'static [FormRule], &'static [Fact], &'static [(&'static str, &'static str)])> {
    match kind {
        "text" => Some((TEXT_FORM, TEXT_FACTS, &[])),
        "text-draft" => Some((TEXT_DRAFT_FORM, &[], &[])),
        "call" => Some((CALL_FORM, CALL_FACTS, &[])),
        "phone-message" => Some((PHONE_MESSAGE_FORM, PHONE_MESSAGE_FACTS, &[])),
        "note" => Some((NOTE_FORM, NOTE_FACTS, &[])),
        "bookmark" => Some((BOOKMARK_FORM, BOOKMARK_FACTS, &[])),
        "capture" => Some((CAPTURE_FORM, &[], &[])),
        "site" => Some((SITE_FORM, SITE_FACTS, &[])),
        "device" => Some((DEVICE_FORM, DEVICE_FACTS, &[])),
        _ => None,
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
        check("time", serde_json::to_value(crate::timelog::Session { id: "s-1".into(), task: "t-1".into(), project: "p".into(), unbilled: true, invoice: "2030-001".into(), start: 1, minutes: 25, done: true, note: "a word".into(), did: "the draft".into(), kind: Some(crate::timelog::Kind::Typed), other: crate::later::Later::default() }).unwrap());
        check("timer", serde_json::to_value(crate::timelog::Running { task: "t-1".into(), start: 1, planned: 25, paused_at: Some(2), paused: 3, busy: true }).unwrap());
        check("background", serde_json::to_value(crate::background::Held { since: 1, back_at: Some(2), line: "the build runs".into(), planned: 10, asks: "2 decisions".into(), asked_by: "agent".into(), asked_at: Some(3), waits: "first".into() }).unwrap());
        check("background-stretch", serde_json::to_value(crate::background::Stretch { task: "t-1".into(), start: 1, minutes: 15, ended: "hand".into(), corrected: true }).unwrap());
        check("routine", serde_json::to_value(crate::routines::Routine { id: "morning".into(), title: "Morning".into(), auto: true, steps: vec![crate::routines::Step { title: "Water".into(), minutes: 5, open: "porch".into() }], ..Default::default() }).unwrap());
        check("project", serde_json::to_value(crate::projects::ProjectEdit { title: "Garden".into(), kind: "project".into(), status: "waiting".into(), client: "Someone".into(), rate: 40.0, budget: "home".into(), area: "admin".into(), ai: Some(true), outcome: Some("Planted".into()), waiting_for: Some("The council".into()), look_again: Some("2030-01-15".into()), record: Some("Garden/plan.md".into()), helper: Some("sioul:contact/alex".into()), dossier_parts: Some("steps+papers".into()), created: Some("2029-01-01T09:00:00Z".into()), changed: Some("2029-06-01T09:00:00Z".into()) }).unwrap());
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
            what_comes: said.clone(),
            care: said.clone(),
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
            signature_below: true,
            original_goes: crate::compose::OriginalGoes::InText,
            quote_plain: true,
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
        for written in ["account", "to", "cc", "bcc", "subject", "body", "attachments", "dropped", "sign", "encrypt", "signature_below", "original_goes", "links"] {
            assert!(writable("draft").iter().any(|w| w == written), "draft: {written}");
        }
        for never in ["id", "kind", "in_reply_to", "references", "for_task", "invoice", "calendar", "outbox", "queued", "waiting"] {
            assert!(readable("draft").iter().any(|r| r == never) && !writable("draft").iter().any(|w| w == never), "draft: {never} read, never written");
        }
        for internal in ["original", "copy_as_received", "after_sync", "taken_from", "quote_plain"] {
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

    /// Money's records, clients and rules (step 6 of the plan of 12 December 2026).
    const STEP_6: [&str; 8] = ["budget", "recurring", "reserve", "money-account", "bank-rule", "invoice", "client", "rule"];

    /// Each step-6 record's table holds every field of its structs once; no
    /// rule names a field gone; each field read only or internal says why;
    /// none is still a known gap.
    #[test]
    fn every_field_of_the_money_records_has_its_place() {
        for kind in STEP_6.iter().chain(&["movement", "setting"]) {
            let table = table(kind).unwrap_or_else(|| panic!("{kind}: a table"));
            let names: Vec<&str> = table.iter().map(|f| f.name.as_str()).collect();
            let mut unique = names.clone();
            unique.sort_unstable();
            unique.dedup();
            assert_eq!(unique.len(), names.len(), "{kind}: a field twice");
            assert!(stale_rules(kind).is_empty(), "{kind}: rules for fields gone: {:?}", stale_rules(kind));
            for field in &table {
                assert!(field.access == ReadWrite || !field.reason.is_empty(), "{kind}: {} is {:?} with no reason", field.name, field.access);
                assert!(!field.about.is_empty(), "{kind}: {} says nothing of what it holds", field.name);
            }
            assert!(!KNOWN_GAPS.iter().any(|(gap, _)| gap == kind), "{kind}: tabled, no longer a known gap");
        }
        for kind in STEP_6 {
            assert!(!form_fields(kind).is_empty() && !read_fields(kind).is_empty(), "{kind}: the build's catalogue has its structs");
            let names = readable(kind);
            for form in form_fields(kind) {
                assert!(table(kind).unwrap().iter().any(|f| f.name == form), "{kind}: the form's {form} has no place");
            }
            for (read, record) in read_fields(kind) {
                assert!(names.contains(&record) || table(kind).unwrap().iter().any(|f| f.name == record), "{kind}: the file's {read} has no place in the record");
            }
        }
    }

    /// The forms as serde writes them are in their tables, and what agents
    /// never write is read only: an invoice's number and its issue, a
    /// client's “Kept from AI agents”, a rule's switch, the person's switches
    /// for agents among the settings.
    #[test]
    fn what_agents_never_write_of_money_and_settings_is_read_only() {
        let names = |kind: &str| -> Vec<String> { table(kind).unwrap_or_default().into_iter().map(|f| f.name).collect() };
        let preset = crate::budget::PresetEdit { budget: "home".into(), label: "Rent".into(), amount: -650.0, every: "month".into(), day: 5, low: Some(600.0), links: vec!["sioul:project/home".into()], ..Default::default() };
        for key in serde_json::to_value(&preset).unwrap().as_object().unwrap().keys() {
            assert!(names("recurring").contains(key), "recurring: {key}");
        }
        let invoice = crate::invoice::Invoice { number: "2030-001".into(), health: true, period_default: true, contact: "c-1".into(), deposit_of: "d-1".into(), set_aside: vec!["s".into()], ..Default::default() };
        for key in serde_json::to_value(&invoice).unwrap().as_object().unwrap().keys() {
            assert!(names("invoice").contains(key), "invoice: {key}");
        }
        for read_only in ["number", "date", "series", "totals", "issuer", "client", "health", "file"] {
            assert!(!writable("invoice").contains(&read_only.to_string()), "invoice: {read_only} is never an agent's to write");
        }
        for written in ["lines", "client_ref", "terms", "notes", "deposits", "payments", "sent"] {
            assert!(writable("invoice").contains(&written.to_string()), "invoice: {written}");
        }
        assert!(!writable("client").contains(&"kept_from_agents".to_string()) && readable("client").contains(&"kept_from_agents".to_string()));
        assert!(!readable("client").contains(&"generation".to_string()), "the store's handle: internal");
        assert!(!writable("rule").contains(&"on".to_string()), "a rule's switch: the person's until step 9 opens it");
        for kind in ["budget", "recurring", "reserve", "money-account", "bank-rule", "movement"] {
            assert!(!writable(kind).is_empty(), "{kind}");
        }
        assert!(!writable("budget").contains(&"id".to_string()) && writable("budget").contains(&"since".to_string()) && writable("budget").contains(&"links".to_string()));
        assert!(writable("money-account").contains(&"exports".to_string()) && writable("reserve").contains(&"links".to_string()));
        // The settings: every key of the catalogue, the person's switches read only.
        let settings = table("setting").unwrap();
        assert!(settings.len() > 100, "every key of config.toml: {}", settings.len());
        for field in &settings {
            let theirs = is_access_switch(&field.name) || field.name == SCANS_FOLDER || is_account_identity(&field.name);
            assert_eq!(field.access == ReadOnly, theirs, "{}: read only exactly when it is one of the person's switches for agents, or where scans arrive", field.name);
        }
        for switch in ["mcp.texts", "mcp.outside_projects", "mcp.spam", "mcp.work_accounts", SCANS_FOLDER] {
            assert!(settings.iter().any(|f| f.name == switch && f.access == ReadOnly), "{switch}");
        }
        for key in ACCOUNT_IDENTITY {
            assert!(settings.iter().any(|f| f.name == format!("account[].{key}") && f.access == ReadOnly) && is_account_identity(&format!("account.work.{key}")), "{key}");
        }
        assert!(!is_account_identity("account.work.host") && !is_account_identity("site.work.kind") && !is_account_identity("account"));
        for key in ["reading.size", "language", "invoice.terms_days", "dnd.code_fetch"] {
            assert!(settings.iter().any(|f| f.name == key && f.access == ReadWrite), "{key}");
        }
        assert!(is_access_switch("clients.protect.agents_files") && !is_access_switch("clients.protect.rules_files") && holds_access_switch("clients.protect") && holds_access_switch("clients") && !holds_access_switch("reading"));
        // The health marks of the clients' template, and the tables that hold one; its other keys stay an agent's to write.
        for mark in ["clients.folder.consents.health", "clients.kind.visit.health", "clients.kind.visit.field.skin.health"] {
            assert!(is_access_switch(mark) && holds_access_switch(mark.rsplit_once('.').unwrap().0), "{mark}");
        }
        assert!(holds_access_switch("clients.folder") && holds_access_switch("clients.kind.visit.field") && !is_access_switch("clients.kind.visit.name") && !holds_access_switch("clients.kind.visit.name") && !is_access_switch("clients.word"));
        assert!(is_access_switch("mcp") && is_access_switch("mcp.texts") && !is_access_switch("mcpx"));
        // The person's own health: its row writes the persons' store, and no agent's tool writes it.
        assert!(is_access_switch(crate::agents::OWN_HEALTH_KEY) && !is_access_switch("agents"));
    }

    /// The developers' note lists each field of each step-6 table with its access, and the person's switches for agents.
    #[test]
    fn the_developers_note_lists_every_money_field() {
        let note = crate::files::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/mcp.md")).expect("docs/mcp.md");
        let headings = [
            ("budget", "#### A budget's fields"),
            ("recurring", "#### A recurring payment's fields"),
            ("reserve", "#### A reserve's fields"),
            ("money-account", "#### A bank account's fields"),
            ("bank-rule", "#### A bank rule's fields"),
            ("movement", "#### A movement's fields"),
            ("invoice", "#### An invoice's fields"),
            ("client", "#### A client's fields"),
            ("rule", "#### A rule's fields"),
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
        let settings = note.split("#### The settings' fields").nth(1).expect("docs/mcp.md has no “#### The settings' fields”").split("\n#").next().unwrap_or_default();
        for switch in ACCESS_SWITCHES {
            assert!(settings.contains(&format!("`{switch}`")), "docs/mcp.md, “The settings' fields”: the switch {switch}");
        }
    }

    /// The types step 8 of the plan brings (12 December 2026).
    const SHARED: [&str; 9] = ["text", "text-draft", "call", "phone-message", "note", "bookmark", "capture", "site", "device"];

    /// Each of them has a table holding every field of its structs once; no
    /// rule names a field gone; each field read only or internal says why.
    #[test]
    fn every_field_of_the_shared_records_has_its_place() {
        for kind in SHARED {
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
            assert!(TYPES.contains(&kind), "{kind} is a type");
        }
    }

    /// Their structs as serde writes them are in their tables; what agents
    /// write of each, and what they never write: the phone's own records,
    /// what a capture saved, the person's word on agents.
    #[test]
    fn the_shared_records_as_written_are_in_their_tables() {
        use serde_json::json;
        let check = |kind: &str, value: Value| {
            let names: Vec<String> = table(kind).unwrap_or_default().into_iter().map(|f| f.name).collect();
            for key in value.as_object().expect("an object").keys() {
                assert!(names.contains(key), "{kind}: {key}");
            }
        };
        let part = crate::texts::Part { seq: 1, ct: "image/jpeg".into(), name: "a.jpg".into(), size: 3, text: "words".into(), hash: "ab".into(), state: "here".into(), fields: [("cid".to_string(), json!("x"))].into() };
        let text = crate::texts::Text {
            id: "sms-1@2".into(),
            at: 2,
            sent: 1,
            thread: "7".into(),
            direction: "in".into(),
            with: vec!["+33199001234".into()],
            from: "+33199001234".into(),
            body: "Hello".into(),
            sub: 1,
            picture: true,
            parts: vec![part],
            fields: [("date".to_string(), json!(2))].into(),
            addrs: vec![[("type".to_string(), json!(137))].into()],
            key: "k".into(),
            deleted: 3,
            moved: "sms-1@4".into(),
            device: "phone-1".into(),
            also: vec!["phone-2/sms-9".into()],
            // Fields a later branch adds (text-objects' fingerprint) as their default.
            ..Default::default()
        };
        check("text", serde_json::to_value(&text).unwrap());
        check("text-draft", serde_json::to_value(crate::textdraft::TextDraft { id: "a".repeat(32), to: "01 99 00 12 34".into(), conversation: "+33199001234".into(), body: "See you.".into(), written: 1, by: "an agent".into() }).unwrap());
        let held = crate::calls::Held { at: 1, key: "+33199001234".into(), number: "0199001234".into(), hidden: false, presentation: 1, who: "safe".into(), name: "Noa".into(), column: "work".into(), why: "safe".into(), rang: true, verified: "passed".into(), called: true, device: "phone-1".into() };
        check("call", serde_json::to_value(&held).unwrap());
        let object = crate::calls::Object { address: "sioul:call/phone-1:1-in".into(), phone: "phone-1".into(), at: 1, key: "+33199001234".into(), hidden: false, out: false, answered: true, seconds: 60, kind: "incoming".into(), screened: Some(held) };
        check("call", serde_json::to_value(&object).unwrap());
        let line = crate::phonemsgs::Line {
            at: 1,
            id: "1-ab".into(),
            app: "org.example.chat".into(),
            label: "Chat".into(),
            kind: "chat".into(),
            talk: "t".into(),
            notice: "n".into(),
            title: "Friends".into(),
            group: true,
            name: "Noa".into(),
            key: "+33199001234".into(),
            who: "safe".into(),
            always: true,
            circle: true,
            text: "Hello".into(),
            picture: true,
            code: true,
            withheld: true,
            shows: 2,
            pad: "  ".into(),
            device: "phone-1".into(),
            ..Default::default()
        };
        check("phone-message", serde_json::to_value(&line).unwrap());
        let note = crate::notes::Note {
            path: "admin/letters.md".into(),
            kind: crate::notes::NoteKind::Text,
            title: "Letters".into(),
            tags: vec!["admin".into()],
            aliases: vec!["Mail".into()],
            links: vec![crate::notes::NoteLink { target: "sioul:task/a".into(), anchor: String::new(), text: "links".into(), line: 1 }],
            checkboxes: vec![crate::notes::Checkbox { line: 5, done: false, text: "Post it".into() }],
            front: [("tags".to_string(), vec!["admin".to_string()])].into(),
            modified: 1,
            created: Some(1),
        };
        check("note", serde_json::to_value(&note).unwrap());
        let bookmark = crate::bookmarks::Bookmark { format: 1, id: "a".repeat(16), title: "A list".into(), address: Some("https://example.org/list".into()), file: Some("Norm.pdf".into()), folder: "Health".into(), categories: vec!["HDS".into()], note: "A note.".into(), links: vec!["sioul:project/home".into()], made: "2026-12-14T10:00:00+01:00".into(), changed: "2026-12-14T10:00:00+01:00".into(), other: Default::default() };
        check("bookmark", serde_json::to_value(&bookmark).unwrap());
        let page = crate::bookmarks::capture::Page { n: 1, address: "https://example.org/list".into(), title: "A list".into(), saved: "2026-12-14T10:00:00+01:00".into(), text_hash: "sha256:ab".into(), rows: 12, bytes: crate::bookmarks::capture::Bytes { html: 1, mhtml: 2, md: 3 }, asked: "https://example.org/l".into(), depth: 1 };
        let record = crate::bookmarks::capture::Record {
            format: 1,
            bookmark: "a".repeat(16),
            id: "20261214-100000".into(),
            started: "2026-12-14T10:00:00+01:00".into(),
            ended: "2026-12-14T10:01:00+01:00".into(),
            how: crate::bookmarks::capture::How::Follow,
            ended_by: crate::bookmarks::capture::EndedBy::End,
            next: Some(crate::bookmarks::pager::Rule::Rel),
            session: Some("bank".into()),
            skipped: 1,
            agents: Some("open".into()),
            keep: true,
            engine: "Qt WebEngine".into(),
            sioul: "0.5.2".into(),
            resumed: "2026-12-14T11:00:00+01:00".into(),
            device: "desk".into(),
            pages: vec![page],
        };
        check("capture", serde_json::to_value(&record).unwrap());
        let site = crate::sites::Site {
            id: "bank".into(),
            name: "Bank".into(),
            url: "https://bank.example".into(),
            kind: "mailbox".into(),
            categories: vec!["Money".into()],
            realtime: true,
            muted: true,
            background: true,
            microphone: true,
            camera: true,
            screen: true,
            clipboard: true,
            discard: true,
            announced_by: vec!["bank.example".into()],
            area: crate::areas::Area { work: false, admin: true, leisure: false, household: false },
            personal: true,
        };
        check("site", serde_json::to_value(&site).unwrap());
        let device = crate::device_said::Said { name: Some("Pocket".into()), area: Some("admin".into()), at: [("meals".to_string(), "leisure".to_string())].into(), changed: Some(1), number: Some("+33199001234".into()), calls: None, code_fetch: Some(true), messages: [("org.signal".to_string(), crate::device_said::AppMessages { send: Some(crate::phonemsgs::Send::Words), answers: Some(false), name: "Signal".into() })].into() };
        check("device", serde_json::to_value(&device).unwrap());
        assert_eq!(writable("text"), ["read", "archived", "mark"], "a text is the phone's: what Sioul keeps of it alone");
        assert_eq!(writable("call"), ["mark"]);
        assert_eq!(writable("phone-message"), ["mark"]);
        assert_eq!(writable("text-draft"), ["to", "body"]);
        assert_eq!(writable("note"), ["path", "front", "body"]);
        assert_eq!(writable("bookmark"), ["title", "folder", "categories", "note", "links"]);
        assert_eq!(writable("capture"), ["keep"], "the person's word on agents is never an agent's");
        assert_eq!(writable("device"), ["name", "area", "at", "number", "messages"]);
        for written in ["name", "url", "kind", "categories", "realtime", "muted", "background", "microphone", "camera", "screen", "clipboard", "discard", "announced_by", "area"] {
            assert!(writable("site").iter().any(|w| w == written), "site: {written}");
        }
        assert!(!readable("phone-message").contains(&"pad".to_string()) && !readable("bookmark").contains(&"format".to_string()), "internal");
    }

    /// The developers' note lists each field of each of them with its access.
    #[test]
    fn the_developers_note_lists_every_shared_field() {
        let note = crate::files::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/mcp.md")).expect("docs/mcp.md");
        let headings = [
            ("text", "#### A text's fields"),
            ("text-draft", "#### A text draft's fields"),
            ("call", "#### A call's fields"),
            ("phone-message", "#### A phone message's fields"),
            ("note", "#### A note's fields"),
            ("bookmark", "#### A bookmark's fields"),
            ("capture", "#### A capture's fields"),
            ("site", "#### A site's fields"),
            ("device", "#### A device's fields"),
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
            file_updated: Some(x()),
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
            other: crate::later::Later::default(),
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
            other: crate::later::Later::default(),
        };
        check("contract", serde_json::to_value(contract).unwrap());
        let item = crate::supplies::Item { id: "i".into(), came_in: "2030-01-02".into(), expiry: "2031-01-02".into(), batch: "b".into(), order: "o".into(), order_mail: "mid:o@example.org".into(), serial: "s".into(), full: Some(crate::supplies::Qty::whole(30)), opened: "2030-02-03".into(), keeps_months: Some(24), expiry_was: Vec::new() };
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
            ("letter", &["id", "file", "source", "reading", "said", "by_agent", "task_elsewhere", "problem", "linked", "extra", "markdown", "attachments", "text"]),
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
            ("letter", &["sender", "sender_address", "subject", "amount", "appointment", "registered", "addressee", "reference", "received", "tags", "state", "folder", "sent_on", "sent_how", "tracking", "project", "task", "status"]),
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
