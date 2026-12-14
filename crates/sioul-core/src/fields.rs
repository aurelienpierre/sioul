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
    "task", "event", "routine", "reminder", "project", "time", "link", "calendar", "contact", "person", "message", "draft", "text", "call", "phone-message", "note", "bookmark", "capture", "paper", "letter", "contract", "supply", "health", "device", "site", "money-account", "budget",
    "movement", "invoice", "external-invoice", "client", "rule", "setting",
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
    ("text", "step 8: texts, calls, notes, bookmarks, sites, devices"),
    ("call", "step 8: texts, calls, notes, bookmarks, sites, devices"),
    ("phone-message", "step 8: texts, calls, notes, bookmarks, sites, devices"),
    ("note", "step 8: texts, calls, notes, bookmarks, sites, devices"),
    ("bookmark", "step 8: texts, calls, notes, bookmarks, sites, devices"),
    ("capture", "step 8: texts, calls, notes, bookmarks, sites, devices"),
    ("site", "step 8: texts, calls, notes, bookmarks, sites, devices"),
    ("device", "step 8: texts, calls, notes, bookmarks, sites, devices"),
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
    ("status", ReadOnly, "String", "Where it stands in Sioul's words: draft, unpaid (not paid yet, never late), partly-paid, paid, cancelled, credit-note.", "Computed from the service's state.", ""),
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
        // No form: an external invoice's record is the service's, its fields all facts.
        "external-invoice" => Some((&[], EXTERNAL_FACTS, &[])),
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
        for (kind, heading) in [("task", "#### A task's fields"), ("event", "#### An event's fields"), ("external-invoice", "#### An external invoice's fields")] {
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
}
