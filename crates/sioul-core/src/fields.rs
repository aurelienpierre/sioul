// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Each data type's fields, and how agents reach each one (the standing rule
//! of 12 December 2026: every field of every data type the person opened to
//! agents is read and written through MCP; docs/mcp.md, "Every field").
//!
//! A type's table starts from the struct the window's form writes
//! (`tasks::TaskEdit`, `agenda::EventEdit`), read when Sioul is built with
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
    "task", "event", "routine", "reminder", "project", "time", "link", "calendar", "contact", "person", "message", "draft", "text", "text-draft", "call", "phone-message", "note", "bookmark", "capture", "paper", "letter", "contract", "supply", "health", "device", "site", "money-account", "budget",
    "movement", "invoice", "client", "rule", "setting",
];

/// The types without a table yet, each with the step of the plan that brings
/// it (`mcp/field-audit/plan.md`, 12 December 2026): the guard test lets
/// them pass until then. Each step takes its types out of this list.
pub const KNOWN_GAPS: &[(&str, &str)] = &[
    ("contact", "step 3: contacts and persons"),
    ("person", "step 3: contacts and persons"),
    ("routine", "step 4: time, routines, projects, calendars"),
    ("reminder", "step 4: time, routines, projects, calendars"),
    ("project", "step 4: time, routines, projects, calendars"),
    ("time", "step 4: time, routines, projects, calendars"),
    ("calendar", "step 4: time, routines, projects, calendars"),
    ("paper", "step 5: papers, letters, contracts, supplies"),
    ("letter", "step 5: papers, letters, contracts, supplies"),
    ("contract", "step 5: papers, letters, contracts, supplies"),
    ("supply", "step 5: papers, letters, contracts, supplies"),
    ("money-account", "step 6: money and settings"),
    ("budget", "step 6: money and settings"),
    ("movement", "step 6: money and settings"),
    ("invoice", "step 6: money and settings"),
    ("client", "step 6: money and settings"),
    ("setting", "step 6: money and settings"),
    ("rule", "step 6: money and settings"),
    ("message", "step 7: mail"),
    ("draft", "step 7: mail"),
    ("health", "step 9: the Agents page and its switches (the person's own health)"),
    ("link", "step 4: a tie's label and relation (link and unlink make and undo ties since step 1)"),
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
    ("set_aside", ReadOnly, "String", "Set aside by itself once its appointment was over: that appointment's UID.", PAIRING, ""),
    ("brought_back", ReadOnly, "bool", "Brought back since it was set aside.", PAIRING, ""),
    ("set_aside_end", ReadOnly, "i64", "The appointment's end when it set the task aside, Unix seconds.", PAIRING, ""),
    ("untied", ReadOnly, "Vec<String>", "The appointments it was untied from whose event could not be written.", PAIRING, ""),
    ("holder", ReadOnly, "Option<Holder>", "Who takes a child's task.", "Set on the child's page; written through MCP with the persons (step 3 of the plan).", ""),
    ("elsewhere", ReadOnly, "bool", "Someone else takes it, or nobody yet, in a child's list.", "Computed from the child's holders.", ""),
    ("supplies_used", ReadOnly, "Vec<Use>", "What it used, once done.", "Noted by Sioul when it is done; put right through MCP with the supplies (step 5 of the plan).", ""),
    ("used_said", ReadOnly, "bool", "It says what it used.", "Noted with supplies_used.", ""),
    ("resupply", ReadOnly, "String", "The supply a resupply task refills.", "Written by Sioul when it makes the resupply task.", ""),
    ("origin", ReadOnly, "String", "The message a project's route made it from (mid:…).", "Written once by the route that made it.", ""),
    ("brought", ReadOnly, "Option<About>", "What an extension brought it from: the service's state, labels, people assigned.", "The service's own: changed there.", ""),
];

/// The task's read fields (`tasks::Task`) under another name in the record.
const TASK_READ_AS: &[(&str, &str)] = &[("key", "file"), ("completed", "done_on"), ("felt", "felt_days"), ("after", "after_appointment"), ("list", "list_name"), ("list_id", "list"), ("color", "list_color")];

const EVENT_FORM: &[FormRule] = &[
    ("start", ReadWrite, "", "In the person's time zone; its own clock is `clock`."),
    ("end", ReadWrite, "", "In the person's time zone; its own clock is `clock`."),
    ("margins", ReadWrite, "", "For a meeting with others, in the person's own file (own_time), never in the meeting."),
    ("demands", ReadWrite, "", "For a meeting with others, in the person's own file (own_time), never in the meeting."),
    ("remind", ReadWrite, "", "For a meeting with others, in the person's own file (own_time), never in the meeting."),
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
        "task" => Some((TASK_FORM, TASK_FACTS, TASK_READ_AS)),
        "event" => Some((EVENT_FORM, EVENT_FACTS, EVENT_READ_AS)),
        _ => shared_rules(kind),
    }
}

/// A data type's table: the form's fields in their order, then the facts
/// beside them; None for a type without one yet (`KNOWN_GAPS`).
pub fn table(kind: &str) -> Option<Vec<Field>> {
    let (form, facts, _) = rules_of(kind)?;
    let mut out: Vec<Field> = struct_fields(kind, "form")
        .into_iter()
        .map(|(name, shape, about)| {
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

const DRAFT_FORM: &[FormRule] = &[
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
    ("page", ReadOnly, CAPTURED, ""),
];

const SITE_FORM: &[FormRule] = &[
    ("id", ReadOnly, "Made once with the site: its address is sioul:site/<id>.", ""),
    ("url", ReadWrite, "", "https only, as the Sites page takes it: a site's sign-in never travels in clear."),
    ("kind", ReadWrite, "", "One of mailbox, chat, video, social, dating, other; written as the site's `site` key."),
    ("announced_by", ReadWrite, "", "The domains whose mail announces it (example.org); [] for its own address's domain again."),
    ("area", ReadWrite, "", "work, admin, leisure, joined by +; \"\" for as its type goes."),
    ("personal", ReadOnly, "Computed from its area: admin or leisure; write `area`.", ""),
];

const SITE_FACTS: &[Fact] = &[("uri", ReadOnly, "String", "Its address, sioul:site/<id>.", "Made from its id.", "")];

/// A device's facts: its own.
const OF_THE_DEVICE: &str = "The device's own: what its entry in the sharing says of it.";

const DEVICE_FORM: &[FormRule] = &[
    ("name", ReadWrite, "", "As its card names it: one line, 60 characters at most; \"\" for its system's name again."),
    ("area", ReadWrite, "", "What it is for: work, admin, leisure, joined by +; \"\" for everything."),
    ("at", ReadWrite, "", "A cell by time (work, admin, leisure, meals, sleep): the areas that come forward on it then, joined by +, or none; a time left out is as its areas say."),
    ("changed", ReadOnly, "Stamped when what it is for or a cell changes.", ""),
    ("number", ReadWrite, "", "A phone's own number, as its card takes it (a whole number, keyed as Sioul keys numbers); \"\" for the one Android gives again."),
    ("calls", ReadOnly, "What a phone lets ring: written key by key through the devices tool (set calls.…), the card's own door, which says what it rings more than the phone did.", ""),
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
    ("dnd", ReadOnly, "Option<Device>", "Its do-not-disturb as it last wrote it (kind, name, pressed, on, until, why, silenced, line, at, via, mode…); null when it never wrote one.", "Written by that device alone, as its switch and its system say.", ""),
];

/// The rules of the types step 8 of the plan brings (`rules_of`).
fn shared_rules(kind: &str) -> Option<(&'static [FormRule], &'static [Fact], &'static [(&'static str, &'static str)])> {
    match kind {
        "text" => Some((TEXT_FORM, TEXT_FACTS, &[])),
        "text-draft" => Some((DRAFT_FORM, &[], &[])),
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

    /// Each type's table holds every field of the form's struct and of the
    /// struct read from its file, once; no rule of the table names a field
    /// gone; every type is either tabled or a known gap, never both.
    #[test]
    fn every_field_has_its_place() {
        for kind in ["task", "event"] {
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
        let edit = crate::tasks::TaskEdit { wait_gaps: [("a".to_string(), 60)].into(), wait_months: [("b".to_string(), 2)].into(), errand: Some("refill".into()), ..Default::default() };
        let names = readable("task");
        for key in serde_json::to_value(&edit).unwrap().as_object().unwrap().keys() {
            assert!(names.contains(key), "{key}");
        }
        let event = crate::agenda::EventEdit { busy: Some(true), ..Default::default() };
        let names = readable("event");
        for key in serde_json::to_value(&event).unwrap().as_object().unwrap().keys() {
            assert!(names.contains(key), "{key}");
        }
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
        for (kind, heading) in [("task", "#### A task's fields"), ("event", "#### An event's fields")] {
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
        let bookmark = crate::bookmarks::Bookmark { format: 1, id: "a".repeat(16), title: "A list".into(), address: Some("https://example.org/list".into()), file: Some("Norm.pdf".into()), folder: "Health".into(), categories: vec!["HDS".into()], note: "A note.".into(), links: vec!["sioul:project/home".into()], made: "2026-12-14T10:00:00+01:00".into(), changed: "2026-12-14T10:00:00+01:00".into() };
        check("bookmark", serde_json::to_value(&bookmark).unwrap());
        let page = crate::bookmarks::capture::Page { n: 1, address: "https://example.org/list".into(), title: "A list".into(), saved: "2026-12-14T10:00:00+01:00".into(), text_hash: "sha256:ab".into(), rows: 12, bytes: crate::bookmarks::capture::Bytes { html: 1, mhtml: 2, md: 3 } };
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
            area: crate::areas::Area { work: false, admin: true, leisure: false },
            personal: true,
        };
        check("site", serde_json::to_value(&site).unwrap());
        let device = crate::device_said::Said { name: Some("Pocket".into()), area: Some("admin".into()), at: [("meals".to_string(), "leisure".to_string())].into(), changed: Some(1), number: Some("+33199001234".into()), calls: None };
        check("device", serde_json::to_value(&device).unwrap());
        assert_eq!(writable("text"), ["read", "archived", "mark"], "a text is the phone's: what Sioul keeps of it alone");
        assert_eq!(writable("call"), ["mark"]);
        assert_eq!(writable("phone-message"), ["mark"]);
        assert_eq!(writable("text-draft"), ["to", "body"]);
        assert_eq!(writable("note"), ["path", "front", "body"]);
        assert_eq!(writable("bookmark"), ["title", "folder", "categories", "note", "links"]);
        assert_eq!(writable("capture"), ["keep"], "the person's word on agents is never an agent's");
        assert_eq!(writable("device"), ["name", "area", "at", "number"]);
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
}
