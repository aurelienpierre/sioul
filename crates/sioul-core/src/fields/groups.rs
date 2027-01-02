// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Each data type's fields in named groups, so that an agent reads and is
//! told only the part it needs (docs/mcp.md, "The groups"): a task's days,
//! its place, what it waits for. A type's table (`fields::table`) says how
//! each field is reached; here, which group it is in. A group is no part of
//! a field's name: `fields` stays flat, and a field that moves to another
//! group breaks no call.
//!
//! The rules, held by the tests below: each field of a type is in one group
//! of it, and one only (a field added to a form fails them until it is
//! placed here); a group holds thirteen fields at most; none has the name of
//! a field of its own type, so that a group's name given for a field is told
//! apart from it; the same word means the same thing in every type.
//!
//! What a type without groups says: the settings (`edit_config` names each
//! by its key) and the person's health have none.

use super::{Access, Field, table};

/// A group of a type's fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Group {
    pub name: &'static str,
    /// What it holds, in a line.
    pub about: &'static str,
    pub fields: &'static [&'static str],
}

const WHAT: &str = "What it is: its title or name, its words, its type, its topics, its state.";
const IDENTITY: &str = "Its address and id, where it is kept, when it was made and changed: mostly stamped by Sioul.";
const TIED_TO: &str = "What it is tied to.";
const WHEN: &str = "Its days and hours.";
const WHO: &str = "Who it is: names, relation, what makes it this person or this client.";
const MONEY: &str = "Its amounts.";

const fn group(name: &'static str, about: &'static str, fields: &'static [&'static str]) -> Group {
    Group { name, about, fields }
}

/// Every type's groups, in the order they are said.
const GROUPS: &[(&str, &[Group])] = &[
    (
        "task",
        &[
            group("what", WHAT, &["title", "notes", "status", "done_on", "kind", "categories", "priority", "area", "meaning", "projects", "billable", "stopped"]),
            group("steps", "The bigger task it is a step of, and its place among the steps.", &["parent", "sort_order", "parent_area", "play_auto"]),
            group("when", WHEN, &["start", "due", "at", "block_minutes", "non_negotiable", "optional_on", "due_written", "put_back", "firm_by_tie"]),
            group("duration", "How long it takes: its estimate, the time kept around it, whether it counts as busy.", &["estimate", "estimate_long", "estimate_first", "margins", "busy"]),
            group("conditions", "What the hour must be for it: office hours, daylight, dry weather.", &["office_hours", "office_times", "daylight", "dry", "dry_after", "office_hours_from"]),
            group("reminders", "What reminds the person of it.", &["also_remind", "alarms", "alarms_off", "dependant"]),
            group("where", "Its place, and how one gets there.", &["location", "place", "other_places", "way"]),
            group("waits", "What it waits for and what waits for it, with each wait's gap.", &["waits_for", "frees", "wait_gaps", "wait_months", "wait_at_most", "wait_at_end", "relations"]),
            group("prepares", "The appointment or the meal it gets ready for.", &["appointment", "appointment_from", "appointment_by", "occurrence", "after_appointment", "set_aside", "brought_back", "set_aside_end", "untied", "meal", "meal_on", "template", "cancelled_with"]),
            group("uses", "What it needs and what it uses: supplies.", &["supplies", "supplies_used", "used_said", "supplies_needed", "gathers", "brings", "supplies_held", "supplies_list", "turn_used", "turn_used_at", "resupply", "resupply_by"]),
            group("money", "What there is to pay for it.", &["to_pay"]),
            group("health", "Its health errand.", &["errand"]),
            group("recurrence", "How it comes back.", &["repeat", "every", "every_winter", "south", "rhythm", "tight", "series_day", "preset"]),
            group("each_turn", "One turn of a task that comes back: how the last ended, what was said for the open one.", &["turn", "turns", "done_today", "brought_from", "meaning_on", "long_on", "amount_on", "amount"]),
            group("costs", "What it costs and gives back, and how it went.", &["demands", "energy", "felt", "felt_days"]),
            group("people", "The people it involves.", &["assigned_to", "contacts", "holder", "elsewhere", "for_others", "named_above", "not_yours"]),
            group("tied_to", TIED_TO, &["links", "origin", "brought"]),
            group("identity", IDENTITY, &["uid", "file", "list", "list_name", "list_color", "read_only", "created", "modified"]),
        ],
    ),
    (
        "event",
        &[
            group("what", WHAT, &["title", "notes", "status", "categories", "categories_from", "area", "area_own", "meaning", "meaning_on", "projects", "for_you"]),
            group("when", WHEN, &["start", "end", "all_day", "clock", "busy", "margins"]),
            group("recurrence", "How it comes back.", &["repeat", "every", "ends", "until", "count", "pauses", "recurring", "over", "repeats"]),
            group("reminders", "What reminds the person of it.", &["remind", "remind_rings", "also_remind", "alarms_off"]),
            group("where", "Its place, and how one gets there.", &["location", "place", "geo", "way", "driver", "leg_of"]),
            group("tasks", "The tasks to do before it, and the task whose time block it is.", &["before", "task_block"]),
            group("uses", "What it needs and what it uses: supplies.", &["supplies_needed", "own_needs"]),
            group("money", "What there is to pay for it.", &["to_pay", "own_pays"]),
            group("costs", "What it costs and gives back.", &["demands"]),
            group("people", "The people it involves.", &["participants", "with_others", "contacts"]),
            group("tied_to", TIED_TO, &["links", "relations"]),
            group("identity", IDENTITY, &["uid", "file", "calendar", "calendar_name", "read_only", "created", "modified"]),
        ],
    ),
    (
        "external-invoice",
        &[
            group("what", WHAT, &["number", "kind", "draft", "state", "status", "label", "date", "due", "service_from", "service_to"]),
            group("money", MONEY, &["currency", "total", "before_tax", "tax", "left", "paid", "paid_on", "credits", "lines"]),
            group("who", WHO, &["customer", "customer_name", "client", "contact"]),
            group("tied_to", TIED_TO, &["project", "event", "others", "conflicts", "not_this", "note"]),
            group("document", "Its file.", &["file_name", "file_sha256", "file_updated", "has_file", "factur_x", "e_invoicing"]),
            group("identity", IDENTITY, &["address", "source", "extension", "id", "format", "external_reference", "purchase_order", "updated", "gone"]),
        ],
    ),
    (
        "filed-invoice",
        &[
            group("what", WHAT, &["number", "kind", "direction", "day", "due", "order", "service_from", "service_to", "missing", "known_by"]),
            group("money", MONEY, &["currency", "total", "before_tax", "tax", "reference"]),
            group("who", WHO, &["seller", "seller_ids", "buyer", "buyer_ids", "client"]),
            group("tied_to", TIED_TO, &["project", "event", "others"]),
            group("document", "Its file.", &["file_name", "file_type", "file_size", "file_sha256", "state"]),
            group("identity", IDENTITY, &["address", "source", "filed_on", "format"]),
        ],
    ),
    (
        "contact",
        &[
            group("who", WHO, &["name", "parts", "org", "title", "kind", "birthday", "categories", "notes", "photo", "photo_web", "persons"]),
            group("reach", "How to reach them: mail, phone, post, web.", &["emails", "phones", "addresses", "urls", "geo"]),
            group("availability", "When it is open, and where its free time is read.", &["hours", "busy_urls", "calendar_urls"]),
            group("identity", IDENTITY, &["uid", "file", "book", "book_name", "read_only", "changed", "other_lines"]),
        ],
    ),
    (
        "person",
        &[
            group("who", WHO, &["name", "full_name", "usual_name", "relation", "born", "signature"]),
            group("household", "Whom they live with, whose child or parent they are, and since when.", &["lives_with", "of", "since", "until"]),
            group("reach", "Their phones, addresses, places and cards.", &["phones", "emails", "places", "cards"]),
            group("access", "The person's own switches for agents: read only.", &["agents", "agents_health", "health_to_agents", "handed"]),
            group("identity", IDENTITY, &["id", "other"]),
        ],
    ),
    (
        "time",
        &[
            group("what", WHAT, &["task", "project", "title", "note", "did", "done", "start", "when", "minutes", "kind"]),
            group("money", MONEY, &["unbilled", "invoice"]),
            group("identity", IDENTITY, &["id", "key", "other"]),
        ],
    ),
    (
        "timer",
        &[
            group("what", WHAT, &["task", "title", "start", "planned", "paused_at", "paused", "busy", "elapsed"]),
        ],
    ),
    (
        "background",
        &[
            group("what", WHAT, &["task", "title", "since", "when", "back_at", "line", "planned", "asks", "asked_by", "asked_at", "waits"]),
        ],
    ),
    (
        "background-stretch",
        &[
            group("what", WHAT, &["id", "task", "title", "start", "when", "minutes", "ended", "corrected"]),
        ],
    ),
    (
        "routine",
        &[
            group("what", WHAT, &["id", "title", "auto", "step", "converted"]),
        ],
    ),
    (
        "reminder",
        &[
            group("what", WHAT, &["kind", "title", "body", "about", "event", "names", "work", "starts"]),
            group("when", WHEN, &["at", "until", "later_until"]),
            group("telling", "Whether it was told, how it comes, who asked for it.", &["told", "state", "how", "source"]),
            group("identity", IDENTITY, &["key", "target", "held_in", "preset"]),
        ],
    ),
    (
        "project",
        &[
            group("what", WHAT, &["title", "kind", "status", "area", "outcome", "waiting_for", "look_again", "record", "files", "helper", "dossier_parts"]),
            group("money", MONEY, &["client", "rate", "budget"]),
            group("mail", "Which mail belongs to it, and the task a message makes.", &["routes", "models"]),
            group("identity", IDENTITY, &["id", "created", "changed", "ai"]),
        ],
    ),
    (
        "calendar",
        &[
            group("what", WHAT, &["display_name", "colour", "components", "area", "busy_time", "plan", "what_comes", "care", "reaches", "kind"]),
            group("belonging", "Whose agenda it is.", &["whose", "role", "name", "person", "owner", "owner_from"]),
            group("child", "A child's agenda: the other parent and who takes what.", &["parent", "parent_address", "parent_answers", "parent_person", "holders"]),
            group("sharing", "Who sees it, what its server allows, and an agenda shared as availability.", &["access", "titles", "seen_by", "server_access"]),
            group("identity", IDENTITY, &["place", "file", "read_only", "kept"]),
        ],
    ),
    (
        "link",
        &[
            group("what", WHAT, &["uri", "from", "to", "label", "rel", "how", "held_in"]),
        ],
    ),
    (
        "paper",
        &[
            group("what", WHAT, &["kind", "title", "notes", "tags", "holder", "for"]),
            group("when", WHEN, &["issued", "until", "renewal", "renew_from", "standing"]),
            group("document", "Its file.", &["file", "unchecked"]),
            group("identity", IDENTITY, &["id", "added", "projects", "measure", "other"]),
        ],
    ),
    (
        "letter",
        &[
            group("what", WHAT, &["sender", "addressee", "kind", "why", "amount", "reference", "tags", "text", "markdown", "problem", "attachments"]),
            group("when", WHEN, &["dated", "received", "deadline", "appointment"]),
            group("handling", "Where the person stands with it: done or not, its task, its project.", &["status", "state", "task", "project", "linked"]),
            group("sent", "For a letter written here: when and how it left.", &["sent_on", "sent_how", "tracking", "registered"]),
            group("identity", IDENTITY, &["id", "file", "folder", "source", "reading", "task_elsewhere", "extra"]),
        ],
    ),
    (
        "contract",
        &[
            group("what", WHAT, &["kind", "title", "party", "reference", "covers", "notes"]),
            group("when", WHEN, &["started", "renews", "every", "notice_days", "cancel", "ended", "next_renewal", "cancel_by", "open"]),
            group("tied_to", TIED_TO, &["preset", "paper", "projects"]),
            group("identity", IDENTITY, &["id", "other"]),
        ],
    ),
    (
        "supply",
        &[
            group("what", WHAT, &["name", "category", "area", "unit", "note", "picture", "link", "archived", "project", "place", "fields"]),
            group("buying", "What it costs and how it is ordered.", &["buy", "sell", "buy_vat", "bought_by", "packaging", "per_pack", "ean", "ean_also", "sku", "reference"]),
            group("inventory", "What there is, what is planned, and each lot.", &["low_at", "stock", "planned", "free", "low", "none_left", "lots", "moves", "items", "keeps_months", "medicine", "medicine_since", "per_take"]),
            group("identity", IDENTITY, &["id", "opening"]),
        ],
    ),
    (
        "message",
        &[
            group("what", WHAT, &["subject", "who", "address", "day", "time", "attachments", "text", "html", "encrypted", "size"]),
            group("sorting", "What the person said of it: read, kept, moved, put away.", &["read", "flagged", "folder", "junk", "unread", "answered", "role", "kinds", "listed"]),
            group("reading", "What Sioul read in it: its topic, its lane, whether it asks or can wait.", &["topic_id", "topic", "topic_why", "topic_from", "lane", "reasons", "waits", "asks"]),
            group("safety", "How far its origin is proven, and what the checks and the filter say.", &["standing", "trust_level", "trust", "checks", "spam", "flag", "hostile", "marks", "origin", "unconfirmed", "undelivered"]),
            group("envelope", "Its addresses, date and thread, as its sender wrote them.", &["from", "to", "cc", "bcc", "reply_to", "date", "message_id", "in_reply_to", "references", "thread", "member"]),
            group("raw", "Every header.", &["headers"]),
            group("identity", IDENTITY, &["key", "keys", "uri", "account", "server", "face"]),
        ],
    ),
    (
        "draft",
        &[
            group("what", WHAT, &["account", "to", "cc", "bcc", "subject", "body"]),
            group("sending", "Its attachments, its signature and encryption, and the outbox.", &["attachments", "dropped", "sign", "encrypt", "outbox", "queued", "waiting", "signature_below", "original_goes"]),
            group("tied_to", TIED_TO, &["links", "kind", "in_reply_to", "references", "for_task", "invoice", "calendar"]),
            group("identity", IDENTITY, &["id", "original", "copy_as_received", "after_sync", "taken_from", "quote_plain"]),
        ],
    ),
    (
        "budget",
        &[
            group("what", WHAT, &["title", "period", "target", "area", "personal", "starts_with", "since", "set_aside", "declare"]),
            group("tied_to", TIED_TO, &["person", "links"]),
            group("identity", IDENTITY, &["id", "status"]),
        ],
    ),
    (
        "recurring",
        &[
            group("what", WHAT, &["budget", "label", "about", "amount", "estimate", "by_hand", "low", "high"]),
            group("when", WHEN, &["every", "day", "month", "from", "until"]),
            group("tied_to", TIED_TO, &["links"]),
            group("identity", IDENTITY, &["id", "key"]),
        ],
    ),
    (
        "reserve",
        &[
            group("what", WHAT, &["id", "title", "balance", "as_of", "floor", "delay_days", "links", "status", "covers"]),
        ],
    ),
    (
        "money-account",
        &[
            group("what", WHAT, &["id", "title", "kind", "fills", "floor", "topped_up_by", "exports", "links", "balance"]),
        ],
    ),
    (
        "bank-rule",
        &[
            group("what", WHAT, &["id", "account", "words", "direction", "to", "place"]),
        ],
    ),
    (
        "movement",
        &[
            group("what", WHAT, &["day", "who", "way", "amount", "currency", "state", "note", "about", "expected", "category"]),
            group("charges", "The gross amount, the fees and the day it was paid out.", &["gross", "gross_currency", "fees", "fees_unknown", "paid_on", "carried", "carried_by"]),
            group("budget", "The budgets and the account it counts in.", &["budgets", "account", "area"]),
            group("tied_to", TIED_TO, &["ties", "sources"]),
            group("identity", IDENTITY, &["address", "made", "changed", "origin", "aliases"]),
        ],
    ),
    (
        "invoice",
        &[
            group("what", WHAT, &["kind", "language", "currency", "order", "notes", "status", "copy_of"]),
            group("when", WHEN, &["date", "period_from", "period_to", "period_default", "due", "terms"]),
            group("who", WHO, &["client_ref", "client", "contact", "health", "issuer", "project", "project_title"]),
            group("money", MONEY, &["lines", "totals", "deposits", "set_aside", "deposit_of", "corrects", "penalty_rate"]),
            group("paid", "Its payments, when it was sent, what is left.", &["payments", "sent", "left"]),
            group("identity", IDENTITY, &["format", "draft", "series", "number", "file", "file_sha256", "record_sha256", "newer"]),
        ],
    ),
    (
        "client",
        &[
            group("who", WHO, &["name", "cards", "billing", "service", "service_filled"]),
            group("history", "The days it agreed, last came, was archived, brought back, declined or joined another.", &["agreed", "archived", "brought_back", "came", "declined", "joined", "freed"]),
            group("identity", IDENTITY, &["id", "profile", "from", "mark", "kept_from_agents", "folders_version", "own_folders", "generation"]),
        ],
    ),
    (
        "rule",
        &[
            group("what", WHAT, &["when", "then", "sentence", "preset", "origin"]),
            group("running", "Whether it runs, since when, by whom, and why not.", &["id", "on", "since", "by", "runs", "not_running_because", "needs", "unknown"]),
        ],
    ),
    (
        "text",
        &[
            group("what", WHAT, &["at", "with", "from", "body", "sub", "picture", "parts", "sent", "box"]),
            group("sorting", "What the person said of it: read, kept, moved, put away.", &["read", "archived", "mark", "deleted", "moved"]),
            group("identity", IDENTITY, &["id", "thread", "fields", "addrs", "key", "address", "conversation", "phone"]),
        ],
    ),
    (
        "text-draft",
        &[
            group("what", WHAT, &["id", "to", "conversation", "body", "written", "by"]),
        ],
    ),
    (
        "call",
        &[
            group("what", WHAT, &["at", "who", "name", "with", "number", "hidden", "presentation", "out", "answered", "seconds", "kind", "mark"]),
            group("screening", "What the phone's screening did with it, and why.", &["column", "why", "rang", "verified", "called", "screened"]),
            group("identity", IDENTITY, &["key", "address", "phone"]),
        ],
    ),
    (
        "phone-message",
        &[
            group("what", WHAT, &["at", "app", "label", "kind", "title", "name", "who", "text", "picture", "group", "talk"]),
            group("shown", "What the phone showed of it, and the Porch's word.", &["notice", "always", "circle", "code", "withheld", "shows", "mark"]),
            group("identity", IDENTITY, &["id", "key", "phone", "pad"]),
        ],
    ),
    (
        "note",
        &[
            group("what", WHAT, &["path", "kind", "title", "tags", "aliases", "links", "checkboxes", "front", "modified", "created", "uri", "body"]),
        ],
    ),
    (
        "bookmark",
        &[
            group("what", WHAT, &["title", "address", "file", "folder", "categories", "note"]),
            group("tied_to", TIED_TO, &["links"]),
            group("identity", IDENTITY, &["id", "uri", "made", "changed", "format", "other"]),
        ],
    ),
    (
        "capture",
        &[
            group("what", WHAT, &["bookmark", "id", "started", "resumed", "ended", "how", "ended_by", "next", "session", "skipped", "page", "agents", "keep"]),
            group("identity", IDENTITY, &["engine", "sioul", "device", "format"]),
        ],
    ),
    (
        "site",
        &[
            group("what", WHAT, &["name", "url", "kind", "categories", "area", "personal", "person", "announced_by"]),
            group("permissions", "What its page may do: ring, stay open, use the microphone, the camera, the screen.", &["realtime", "muted", "background", "microphone", "camera", "screen", "clipboard", "discard"]),
            group("identity", IDENTITY, &["id", "uri"]),
        ],
    ),
    (
        "device",
        &[
            group("what", WHAT, &["name", "area", "at", "number", "system", "form", "here", "shares"]),
            group("phone", "What a phone lets ring and shares.", &["calls", "calls_offered", "reads_calls_lines", "code_fetch", "number_android", "dnd"]),
            group("apps", "What each app of a phone sends to the computers.", &["messages", "messages_applied"]),
            group("identity", IDENTITY, &["id", "state", "joined", "changed"]),
        ],
    ),
];

/// The types whose fields are in groups.
pub fn types() -> Vec<&'static str> {
    GROUPS.iter().map(|(kind, _)| *kind).collect()
}

/// A type's groups, in the order they are said; none for a type without any.
pub fn groups(kind: &str) -> &'static [Group] {
    GROUPS.iter().find(|(k, _)| *k == kind).map_or(&[], |(_, groups)| *groups)
}

/// The group a type's field is in.
pub fn group_of(kind: &str, field: &str) -> Option<&'static Group> {
    groups(kind).iter().find(|g| g.fields.contains(&field))
}

/// A group's fields as their type's table has them, those agents read, in the group's order.
pub fn fields_of(kind: &str, group: &Group) -> Vec<Field> {
    let all = table(kind).unwrap_or_default();
    group.fields.iter().filter_map(|name| all.iter().find(|f| f.name == *name && f.access != Access::Internal).cloned()).collect()
}

#[cfg(test)]
mod tests {
    use super::super::TYPES;
    use super::*;
    use std::collections::BTreeSet;

    /// Every field of every type with a table is in one group of its type,
    /// and one only; no group names a field the table lacks. A field added
    /// to a form fails here until it is placed (the settings aside, each
    /// named by its key).
    #[test]
    fn every_field_is_in_one_group() {
        let mut wrong = Vec::new();
        for kind in TYPES.iter().filter(|kind| **kind != "setting") {
            let Some(table) = table(kind) else { continue };
            let placed: Vec<&str> = groups(kind).iter().flat_map(|g| g.fields.iter().copied()).collect();
            for field in &table {
                let times = placed.iter().filter(|name| **name == field.name).count();
                if times != 1 {
                    wrong.push(format!("{kind}.{} is in {times} groups", field.name));
                }
            }
            wrong.extend(placed.iter().filter(|name| !table.iter().any(|f| f.name == **name)).map(|name| format!("{kind}.{name} is in a group and in no table")));
        }
        assert!(wrong.is_empty(), "each field has its group in fields/groups.rs:\n{}", wrong.join("\n"));
    }

    /// A group is short and has its words; its name is no field's of its
    /// type and is said once in it; every type named is one of Sioul's.
    #[test]
    fn every_group_is_short_and_named_apart_from_the_fields() {
        let mut wrong = Vec::new();
        for (kind, groups) in GROUPS {
            assert!(TYPES.contains(kind), "{kind} is no type");
            let names: BTreeSet<&str> = groups.iter().map(|g| g.name).collect();
            if names.len() != groups.len() {
                wrong.push(format!("{kind}: a group twice"));
            }
            for group in *groups {
                if group.fields.is_empty() || group.fields.len() > 13 {
                    wrong.push(format!("{kind}.{}: {} fields", group.name, group.fields.len()));
                }
                if group.about.trim().is_empty() {
                    wrong.push(format!("{kind}.{}: no words", group.name));
                }
                if table(kind).unwrap_or_default().iter().any(|f| f.name == group.name) {
                    wrong.push(format!("{kind}.{}: a field's name too", group.name));
                }
                if fields_of(kind, group).iter().any(|f| f.about.trim().is_empty()) {
                    wrong.push(format!("{kind}.{}: a field without words", group.name));
                }
            }
        }
        assert_eq!(GROUPS.iter().map(|(kind, _)| kind).collect::<BTreeSet<_>>().len(), GROUPS.len(), "a type twice");
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// The developers' note says each field's group in its table's last
    /// column (docs/mcp.md, "The groups"), and lists no field a type lacks.
    #[test]
    fn the_developers_note_gives_each_field_its_group() {
        const HEADINGS: &[(&str, &str)] = &[
            ("task", "A task's fields"),
            ("event", "An event's fields"),
            ("external-invoice", "An external invoice's fields"),
            ("filed-invoice", "A filed invoice's fields"),
            ("contact", "A contact's fields"),
            ("person", "A person's fields"),
            ("time", "Time noted: a stretch's fields"),
            ("timer", "The timer's fields"),
            ("background", "A task in the background's fields"),
            ("background-stretch", "A stretch in the background's fields"),
            ("routine", "A routine's fields"),
            ("reminder", "A reminder's fields"),
            ("project", "A project's fields"),
            ("calendar", "A calendar's or a task list's fields"),
            ("link", "A tie's fields"),
            ("paper", "A paper's fields"),
            ("letter", "A letter's fields"),
            ("contract", "A contract's fields"),
            ("supply", "A supply's fields"),
            ("message", "A message's fields"),
            ("draft", "A draft's fields"),
            ("budget", "A budget's fields"),
            ("recurring", "A recurring payment's fields"),
            ("reserve", "A reserve's fields"),
            ("money-account", "A bank account's fields"),
            ("bank-rule", "A bank rule's fields"),
            ("movement", "A movement's fields"),
            ("invoice", "An invoice's fields"),
            ("client", "A client's fields"),
            ("rule", "A rule's fields"),
            ("text", "A text's fields"),
            ("text-draft", "A text draft's fields"),
            ("call", "A call's fields"),
            ("phone-message", "A phone message's fields"),
            ("note", "A note's fields"),
            ("bookmark", "A bookmark's fields"),
            ("capture", "A capture's fields"),
            ("site", "A site's fields"),
            ("device", "A device's fields"),
        ];
        let note = crate::files::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/mcp.md")).expect("docs/mcp.md");
        assert_eq!(HEADINGS.iter().map(|(kind, _)| *kind).collect::<BTreeSet<_>>(), types().into_iter().collect::<BTreeSet<_>>(), "each type has its table");
        for (kind, heading) in HEADINGS {
            let section = note.split(&format!("\n#### {heading}\n")).nth(1).unwrap_or_else(|| panic!("docs/mcp.md has no “{heading}”")).split("\n#").next().unwrap_or_default();
            for field in table(kind).unwrap() {
                let group = group_of(kind, &field.name).unwrap().name;
                let row = section.lines().find(|line| line.starts_with(&format!("| `{}` |", field.name))).unwrap_or_else(|| panic!("docs/mcp.md, “{heading}”: no row for {}", field.name));
                assert!(row.ends_with(&format!("| {group} |")), "docs/mcp.md, “{heading}”: {} is in the group {group}: {row}", field.name);
            }
        }
    }
}
