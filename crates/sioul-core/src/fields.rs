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
    "movement", "invoice", "client", "rule", "setting", "recurring", "reserve",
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
        "budget" => Some((BUDGET_FORM, BUDGET_FACTS, &[])),
        "recurring" => Some((RECURRING_FORM, RECURRING_FACTS, &[])),
        "reserve" => Some((RESERVE_FORM, RESERVE_FACTS, &[])),
        "money-account" => Some((ACCOUNT_FORM, ACCOUNT_FACTS, &[])),
        "invoice" => Some((INVOICE_FORM, INVOICE_FACTS, &[])),
        "client" => Some((CLIENT_FORM, &[], &[])),
        "rule" => Some((RULE_FORM, RULE_FACTS, &[])),
        "movement" => Some((&[], MOVEMENT_FACTS, &[])),
        _ => None,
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

// ---------------------------------------------------------------- money, clients, rules, settings (step 6)

const BUDGET_FORM: &[FormRule] = &[
    ("personal", ReadOnly, "The older word for leisure money (an area of \"personal\"): area writes what a budget is for.", ""),
    ("area", ReadWrite, "", "As its card writes it: work, admin, leisure, joined by +; \"\" for your own admin."),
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
];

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
const ON_A_DRAFT: &str = "On a draft, through the editor's own change (invoice::edit::save), merged into the draft as it is now";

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
    ("penalty_rate", ReadOnly, "From Settings ▸ Invoices, frozen at issue.", ""),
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
    ("declined", ReadWrite, "", "The day it was said to be no client, out of every list; null brings it back."),
    ("joined", ReadOnly, "Same as…, in the window, joins it into another client: the join moves its files and its ties with it.", ""),
    ("folders_version", ReadOnly, "The folder template's version its file was made with: written when its file is made.", ""),
    ("own_folders", ReadOnly, "Folders of its file alone: made in its file's page, with the folders themselves on the disk.", ""),
    ("generation", Internal, "The store's version of the record as read: Sioul's own handle to write it safely.", ""),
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
/// tied to a client; the master switch of AI agents). Agents never change
/// their own access.
pub const ACCESS_SWITCHES: &[&str] = &["mcp", "clients.protect.agents_files", "clients.protect.keep_tied", "features.ai"];

/// Whether a setting's key is one of the person's switches for agents (`ACCESS_SWITCHES`), or below one.
pub fn is_access_switch(key: &str) -> bool {
    let key = key.trim().trim_matches('.');
    ACCESS_SWITCHES.iter().any(|switch| key == *switch || key.starts_with(&format!("{switch}.")))
}

/// Whether a setting's key is a table that holds one of the person's
/// switches for agents (`clients`, `clients.protect`): written whole, it
/// would change them; each of its other keys is written alone.
pub fn holds_access_switch(key: &str) -> bool {
    let key = key.trim().trim_matches('.');
    !key.is_empty() && ACCESS_SWITCHES.iter().any(|switch| switch.starts_with(&format!("{key}.")))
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

    /// Money's records, clients and rules (step 6 of the plan of 12 December 2026).
    const STEP_6: [&str; 7] = ["budget", "recurring", "reserve", "money-account", "invoice", "client", "rule"];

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
        for kind in ["budget", "recurring", "reserve", "money-account", "movement"] {
            assert!(!writable(kind).is_empty(), "{kind}");
        }
        assert!(!writable("budget").contains(&"id".to_string()) && writable("budget").contains(&"since".to_string()) && writable("budget").contains(&"links".to_string()));
        assert!(writable("money-account").contains(&"exports".to_string()) && writable("reserve").contains(&"links".to_string()));
        // The settings: every key of the catalogue, the person's switches read only.
        let settings = table("setting").unwrap();
        assert!(settings.len() > 100, "every key of config.toml: {}", settings.len());
        for field in &settings {
            let switch = is_access_switch(&field.name);
            assert_eq!(field.access == ReadOnly, switch, "{}: read only exactly when it is one of the person's switches for agents", field.name);
        }
        for switch in ["mcp.texts", "mcp.outside_projects", "mcp.spam", "mcp.work_accounts"] {
            assert!(settings.iter().any(|f| f.name == switch && f.access == ReadOnly), "{switch}");
        }
        for key in ["reading.size", "language", "invoice.terms_days", "dnd.code_fetch"] {
            assert!(settings.iter().any(|f| f.name == key && f.access == ReadWrite), "{key}");
        }
        assert!(is_access_switch("clients.protect.agents_files") && !is_access_switch("clients.protect.rules_files") && holds_access_switch("clients.protect") && holds_access_switch("clients") && !holds_access_switch("reading"));
        assert!(is_access_switch("mcp") && is_access_switch("mcp.texts") && !is_access_switch("mcpx"));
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
