// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What opens each tool to agents (Settings ▸ AI agents, `sioul_core::agents`,
//! docs/mcp.md "What reaches agents"): the rows of the types it reaches (off,
//! read, or read and write), a protection's switch, or the consent thing by
//! thing alone.
//!
//! A tool of a type that is off is neither listed nor answered. A tool that
//! writes is listed and answered while its types are read and written; one
//! that also reads (an `action` that lists or reads) is listed while they are
//! read, its writing calls refused until they are written. A tool of several
//! types (a task made an event) needs each of them. Every tool has its line
//! here: `every_tool_has_its_gate` fails until a new one does, and a tool
//! without one is never offered.

use super::tools::Tool;
use serde_json::Value;
use sioul_core::agents::{self, Access, Protection};
use sioul_core::links;

/// What opens a tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// The rows of these types (`agents::TYPES`' ids): to read, each one read;
    /// to write, each one read and written.
    Type(&'static [&'static str]),
    /// A protection's switch: the tool is there only while it is open.
    Protection(Protection),
    /// A file named by the call's `file` argument, of one of these types:
    /// a paper's (`sioul:paper/…`) or a letter's (`sioul:letter/…`) file,
    /// else a file of the notes folder (`file_type`). A call that reads
    /// needs that type read; a call that writes needs it read and written,
    /// since what it writes goes beside the file, into the same place. The
    /// consent is then asked file by file, as for any thing.
    File(&'static [&'static str]),
    /// No row of its own: every kind of thing, each one asked of the consent
    /// (`Consent::allows`, which keeps the kinds of a type that is off), or
    /// nothing of the person's (Sioul's documentation, what now is for, an
    /// address's form). `link` and `unlink` write at both ends: each end's
    /// type read and written (`refusal`).
    Any,
}

/// Every tool and what opens it, in `tools::all`'s order.
pub const GATES: &[(&str, Gate)] = &[
    ("porch", Gate::Type(&["mail"])),
    ("search_mail", Gate::Type(&["mail"])),
    ("mailbox", Gate::Type(&["mail"])),
    ("read_message", Gate::Type(&["mail"])),
    ("get_draft", Gate::Type(&["mail"])),
    ("list_tasks", Gate::Type(&["tasks"])),
    ("get_task", Gate::Type(&["tasks"])),
    ("agenda", Gate::Type(&["agenda"])),
    ("get_event", Gate::Type(&["agenda"])),
    ("search_contacts", Gate::Type(&["contacts"])),
    ("get_contact", Gate::Type(&["contacts"])),
    // A public service's hours, read from the device's book of the State's directory, written nowhere.
    ("look_up_hours", Gate::Type(&["contacts"])),
    // Places on the map, at the agent's request, written nowhere (places §8).
    ("find_places", Gate::Type(&["contacts"])),
    ("budgets", Gate::Type(&["money"])),
    ("movements", Gate::Type(&["money"])),
    ("get_movement", Gate::Type(&["money"])),
    ("money_mail", Gate::Type(&["money", "mail"])),
    ("search_notes", Gate::Type(&["notes"])),
    ("read_note", Gate::Type(&["notes"])),
    ("day", Gate::Type(&["notes"])),
    ("list_projects", Gate::Type(&["projects"])),
    ("get_project", Gate::Type(&["projects"])),
    ("list_rules", Gate::Type(&["rules"])),
    ("links", Gate::Any),
    ("find", Gate::Any),
    ("phone_messages", Gate::Type(&["phone"])),
    ("calls", Gate::Protection(Protection::Calls)),
    ("texts", Gate::Type(&["texts"])),
    ("search_texts", Gate::Type(&["texts"])),
    ("draft_text", Gate::Type(&["texts"])),
    ("papers", Gate::Type(&["papers"])),
    ("persons", Gate::Type(&["people"])),
    // The person's own health: its own row (Settings ▸ AI agents, “Your own health”), not a type's.
    ("health", Gate::Protection(Protection::OwnHealth)),
    ("profile", Gate::Type(&["people"])),
    ("contracts", Gate::Type(&["contracts"])),
    ("letters", Gate::Type(&["letters"])),
    ("get_paper", Gate::Type(&["papers"])),
    ("get_letter", Gate::Type(&["letters"])),
    ("get_contract", Gate::Type(&["contracts"])),
    ("supplies", Gate::Type(&["supplies"])),
    ("get_supply", Gate::Type(&["supplies"])),
    ("supplies_for", Gate::Type(&["tasks", "agenda"])),
    ("time", Gate::Type(&["time"])),
    ("invoices", Gate::Type(&["invoices"])),
    ("external_invoices", Gate::Type(&["invoices"])),
    ("filed_invoices", Gate::Type(&["invoices"])),
    ("books", Gate::Type(&["invoices"])),
    ("get_invoice", Gate::Type(&["invoices"])),
    ("money_records", Gate::Type(&["money"])),
    ("clients", Gate::Type(&["clients"])),
    ("reminders", Gate::Type(&["tasks", "agenda"])),
    ("routines", Gate::Type(&["tasks"])),
    // The routines Sioul offers: its own presets, read as the routines are.
    ("routine_presets", Gate::Type(&["tasks"])),
    ("now", Gate::Any),
    ("find_time", Gate::Type(&["agenda"])),
    ("rotations", Gate::Type(&["agenda"])),
    ("weather", Gate::Type(&["settings"])),
    // Sioul's own tables of fields: nothing of the person's.
    ("field_groups", Gate::Any),
    ("docs", Gate::Any),
    ("check_address", Gate::Any),
    // A PDF form in the notes folder, papers or letters: read as its place is read; each file asked of the consent too.
    ("pdf_form", Gate::File(FORMS)),
    ("edit_config", Gate::Type(&["settings"])),
    ("hours", Gate::Type(&["settings"])),
    ("meal_now", Gate::Type(&["settings"])),
    ("say_now", Gate::Type(&["settings"])),
    // Where the person says they are; `[mcp] whereabouts` closes it (`nowsaid::place_now`).
    ("place_now", Gate::Type(&["settings"])),
    // One day's meal, nap or night changed: the person's own health, a write.
    ("need_day", Gate::Protection(Protection::OwnHealth)),
    // The record of sleep, read and changed: the person's own health.
    ("sleep", Gate::Protection(Protection::OwnHealth)),
    ("update_sleep", Gate::Protection(Protection::OwnHealth)),
    // The gestures of the day, read and changed: the person's own health.
    ("gestures", Gate::Protection(Protection::OwnHealth)),
    ("update_gestures", Gate::Protection(Protection::OwnHealth)),
    // What a medicine says besides its times, changed: the person's own health.
    ("update_medicine", Gate::Protection(Protection::OwnHealth)),
    // The readings of the body's charge, read and changed: the person's own health.
    ("readings", Gate::Protection(Protection::OwnHealth)),
    ("update_reading", Gate::Protection(Protection::OwnHealth)),
    ("agenda_settings", Gate::Type(&["settings", "agenda"])),
    ("devices", Gate::Type(&["settings"])),
    // What each view's head shows on this device (viewdisplay): a setting of the window.
    ("view_display", Gate::Type(&["settings"])),
    ("edit_rule", Gate::Type(&["rules"])),
    ("preview_rule", Gate::Type(&["rules"])),
    ("add_task", Gate::Type(&["tasks"])),
    ("draft_invoice", Gate::Type(&["invoices"])),
    ("add_steps", Gate::Type(&["tasks"])),
    ("complete_task", Gate::Type(&["tasks"])),
    ("call_template", Gate::Type(&["tasks"])),
    ("call_routine", Gate::Type(&["tasks"])),
    ("put_off", Gate::Type(&["tasks"])),
    ("day_weather", Gate::Type(&["tasks"])),
    ("add_event", Gate::Type(&["agenda"])),
    ("update_event", Gate::Type(&["agenda"])),
    ("delete_event", Gate::Type(&["agenda"])),
    ("update_task", Gate::Type(&["tasks"])),
    ("move_step", Gate::Type(&["tasks"])),
    ("check_item", Gate::Type(&["tasks"])),
    ("set_checklist", Gate::Type(&["tasks"])),
    ("convert_item", Gate::Type(&["tasks"])),
    ("delete_task", Gate::Type(&["tasks"])),
    ("task_to_event", Gate::Type(&["tasks", "agenda"])),
    ("attach_to_event", Gate::Type(&["tasks", "agenda"])),
    ("detach_from_event", Gate::Type(&["tasks", "agenda"])),
    ("event_to_task", Gate::Type(&["agenda", "tasks"])),
    ("add_note", Gate::Type(&["notes"])),
    ("write_day", Gate::Type(&["notes"])),
    ("draft_reply", Gate::Type(&["mail"])),
    ("draft_message", Gate::Type(&["mail"])),
    ("update_message", Gate::Type(&["mail"])),
    ("delete_message", Gate::Type(&["mail"])),
    ("unsubscribe", Gate::Protection(Protection::Unsubscribe)),
    ("update_draft", Gate::Type(&["mail"])),
    ("delete_draft", Gate::Type(&["mail"])),
    ("link", Gate::Any),
    ("unlink", Gate::Any),
    ("add_paper", Gate::Type(&["papers"])),
    ("update_paper", Gate::Type(&["papers"])),
    ("add_letter", Gate::Type(&["letters"])),
    ("update_letter", Gate::Type(&["letters"])),
    ("draft_dossier", Gate::Type(&["projects", "letters"])),
    ("draft_letter", Gate::Type(&["letters"])),
    ("update_letter_draft", Gate::Type(&["letters"])),
    ("render_letter", Gate::Type(&["letters"])),
    ("add_contract", Gate::Type(&["contracts"])),
    ("update_contract", Gate::Type(&["contracts"])),
    ("add_supply", Gate::Type(&["supplies"])),
    ("update_supply", Gate::Type(&["supplies"])),
    ("supply_stock", Gate::Type(&["supplies"])),
    ("prepare_supplies", Gate::Type(&["tasks", "agenda"])),
    ("add_movement", Gate::Type(&["money"])),
    ("update_movement", Gate::Type(&["money"])),
    ("delete_movement", Gate::Type(&["money"])),
    ("same_movement", Gate::Type(&["money"])),
    ("update_money_record", Gate::Type(&["money"])),
    ("add_money_record", Gate::Type(&["money"])),
    ("update_invoice", Gate::Type(&["invoices"])),
    ("invoice_paid", Gate::Type(&["invoices"])),
    ("update_client", Gate::Type(&["clients"])),
    ("add_client", Gate::Type(&["clients"])),
    ("client_template", Gate::Type(&["clients"])),
    ("update_external_invoice", Gate::Type(&["invoices"])),
    ("file_invoice", Gate::Type(&["invoices"])),
    ("update_filed_invoice", Gate::Type(&["invoices"])),
    ("delete_filed_invoice", Gate::Type(&["invoices"])),
    ("set_project_state", Gate::Type(&["projects"])),
    ("add_time", Gate::Type(&["time"])),
    ("update_time", Gate::Type(&["time"])),
    ("delete_time", Gate::Type(&["time"])),
    ("timer", Gate::Type(&["time"])),
    ("add_routine", Gate::Type(&["tasks"])),
    ("update_routine", Gate::Type(&["tasks"])),
    ("delete_routine", Gate::Type(&["tasks"])),
    ("update_reminder", Gate::Type(&["tasks", "agenda"])),
    ("update_calendar", Gate::Type(&["agenda"])),
    ("add_calendar", Gate::Type(&["agenda"])),
    ("update_rotation", Gate::Type(&["agenda"])),
    ("add_project", Gate::Type(&["projects"])),
    ("update_project", Gate::Type(&["projects"])),
    ("update_profile", Gate::Type(&["people"])),
    ("add_contact", Gate::Type(&["contacts"])),
    ("update_contact", Gate::Type(&["contacts"])),
    // A filled copy goes beside its form: written only where the form's place is written.
    ("fill_pdf_form", Gate::File(FORMS)),
    // The brands a forged message may borrow (Settings ▸ Words).
    ("brands", Gate::Type(&["settings"])),
    ("bookmarks", Gate::Type(&["bookmarks"])),
    ("read_bookmark", Gate::Type(&["bookmarks"])),
    ("search_bookmarks", Gate::Type(&["bookmarks"])),
    ("add_bookmark", Gate::Type(&["bookmarks"])),
    ("update_bookmark", Gate::Type(&["bookmarks"])),
    ("update_capture", Gate::Type(&["bookmarks"])),
    // The folder trees of notes, letters and mail (one tool for the three): each of the three
    // read to list them, read and written to change them; a note moved, the notes' row.
    ("folders", Gate::Type(&["notes", "letters", "mail"])),
    ("change_folder", Gate::Type(&["notes", "letters", "mail"])),
    ("move_note", Gate::Type(&["notes"])),
    ("spam_status", Gate::Type(&["spam"])),
    ("spam_eval", Gate::Type(&["spam"])),
    ("spam_dry_run", Gate::Type(&["spam"])),
    ("spam_review", Gate::Type(&["spam"])),
    ("spam_job", Gate::Type(&["spam"])),
    ("spam_label", Gate::Type(&["spam"])),
    ("spam_fetch", Gate::Type(&["spam"])),
    ("spam_train", Gate::Type(&["spam"])),
    ("update_text", Gate::Type(&["texts"])),
    ("update_text_draft", Gate::Type(&["texts"])),
    ("update_call", Gate::Protection(Protection::Calls)),
    ("update_phone_message", Gate::Type(&["phone"])),
    ("update_note", Gate::Type(&["notes"])),
    ("sites", Gate::Type(&["sites"])),
    ("add_site", Gate::Type(&["sites"])),
    ("update_site", Gate::Type(&["sites"])),
    // What needs fixing names accounts and servers, as the settings do; each issue then follows its own type's row.
    ("issues", Gate::Type(&["settings"])),
    // So does what left this computer, each line behind its part's rows too.
    ("connections", Gate::Type(&["settings"])),
    // Where tasks are done, and how the plan lays them.
    ("travel", Gate::Type(&["tasks"])),
    ("update_travel", Gate::Type(&["tasks"])),
    // What this very page says, so that an agent names the row that keeps something.
    ("access", Gate::Any),
    ("refresh", Gate::Type(&["settings"])),
];

/// Where a PDF form may be: the notes folder, a paper's file, a letter's scan.
const FORMS: &[&str] = &["notes", "papers", "letters"];

/// The type of the file a call names by its address (`Gate::File`): a
/// paper's, a letter's, else the notes folder's (a `sioul:note/…` address
/// or a path inside the folder).
pub fn file_type(address: &str) -> &'static str {
    let address = address.trim();
    if address.starts_with("sioul:paper/") {
        "papers"
    } else if address.starts_with("sioul:letter/") {
        "letters"
    } else {
        "notes"
    }
}

/// What opens this tool; none for a tool without its line, never offered.
pub fn gate(tool: &str) -> Option<Gate> {
    GATES.iter().find(|(name, _)| *name == tool).map(|(_, gate)| *gate)
}

/// The tools that write and also read, by their `action`: the actions that only read.
const READING: &[(&str, &[&str])] = &[("edit_config", &["list", "read"]), ("brands", &["list"]), ("hours", &["list"]), ("agenda_settings", &["list"]), ("devices", &["list"]), ("view_display", &["list"]), ("client_template", &["list"]), ("refresh", &["list"])];

/// A tool marked as writing that changes nothing the person keeps: a rule's
/// preview, which only reads what the rule would do.
const READ_ONLY: &[&str] = &["preview_rule"];

/// Whether this call writes: its tool writes, and its action is not one that only reads.
pub fn writes(tool: &Tool, arguments: &Value) -> bool {
    if !tool.writes || READ_ONLY.contains(&tool.name) {
        return false;
    }
    match READING.iter().find(|(name, _)| *name == tool.name) {
        Some((_, reading)) => !arguments.get("action").and_then(Value::as_str).is_some_and(|action| reading.contains(&action)),
        None => true,
    }
}

/// Whether some call of this tool only reads.
fn reads_at_times(tool: &Tool) -> bool {
    !tool.writes || READ_ONLY.contains(&tool.name) || READING.iter().any(|(name, _)| *name == tool.name)
}

/// Whether the tool is listed now.
pub fn offered(tool: &Tool, access: &Access) -> bool {
    match gate(tool.name) {
        Some(Gate::Type(types)) => types.iter().all(|t| access.reach(t).reads()) && (reads_at_times(tool) || types.iter().all(|t| access.reach(t).writes())),
        Some(Gate::Protection(protection)) => access.opens(protection),
        Some(Gate::File(types)) => types.iter().any(|t| access.reach(t).reads() && (reads_at_times(tool) || access.reach(t).writes())),
        Some(Gate::Any) => access.on,
        None => false,
    }
}

/// Why this call is refused by Settings ▸ AI agents, in one sentence the
/// agent can say to the person; none when it may run. Refused before it
/// runs: nothing is read nor written.
pub fn refusal(tool: &Tool, arguments: &Value, access: &Access) -> Option<String> {
    if !access.on {
        return Some(OFF.to_string());
    }
    let writing = writes(tool, arguments);
    match gate(tool.name) {
        None => Some(format!("“{}” is not open to agents: Sioul does not know what it reaches.", tool.name)),
        Some(Gate::Protection(protection)) => (!access.opens(protection)).then(|| closed(protection)),
        Some(Gate::Type(types)) => types.iter().find_map(|t| type_refusal(t, writing, access)),
        Some(Gate::File(_)) => type_refusal(file_type(arguments.get("file").and_then(Value::as_str).unwrap_or_default()), writing, access),
        Some(Gate::Any) if matches!(tool.name, "link" | "unlink") => ["from", "to"]
            .iter()
            .filter_map(|end| arguments.get(*end).and_then(Value::as_str))
            .filter_map(|uri| agents::type_of_kind(links::kind_of(uri.trim())))
            .find_map(|t| type_refusal(t.id, true, access)),
        Some(Gate::Any) => None,
    }
}

/// Why type `id` refuses a call that reads, or writes (`writing`); none when it may.
pub(super) fn type_refusal(id: &str, writing: bool, access: &Access) -> Option<String> {
    let reach = access.reach(id);
    if !reach.reads() {
        Some(format!("“{}” is kept from agents: the person keeps its row off (Settings ▸ AI agents, “What agents reach”). Sioul neither lists, reads nor writes it for an agent; ask the person if it matters.", type_name(id)))
    } else if writing && !reach.writes() {
        Some(format!("“{}” is read only for agents: the person lets agents read it, not change it (Settings ▸ AI agents, “What agents reach”). Nothing was written; tell the person what you would change.", type_name(id)))
    } else {
        None
    }
}

/// A type's name as the page says it, in English, the agents' language.
fn type_name(id: &str) -> String {
    sioul_core::i18n::Translator::new("en").text(&format!("set-ai-type-{id}"), None)
}

/// What a call is told while AI agents are off (the general switch, once Sioul has one).
pub const OFF: &str = "Sioul's AI agents are off: the person has not turned them on (Settings ▸ AI agents). Nothing can be read or written until they do.";

/// Why a tool of an optional feature that is off is refused (docs/features.md):
/// one sentence; none when its feature is on or it belongs to none. Asked
/// after the page's own refusal, before anything runs.
pub fn feature_off(tool: &str, config: &sioul_core::config::Config) -> Option<String> {
    let feature = sioul_core::features::of_tool(tool)?;
    let tr = sioul_core::i18n::Translator::new("en");
    (!sioul_core::features::on(config, feature)).then(|| format!("“{tool}” is off: the person turned {} off in Sioul (Settings ▸ Features). Its data is kept; nothing was read or written.", feature.name(&tr)))
}

/// What a call is told while a protection keeps what it asks for: the
/// sentence of each gate, for every tool that asks it (`Access::opens`).
pub fn closed(protection: Protection) -> String {
    match protection {
        Protection::Calls => super::access::CALLS_CLOSED.to_string(),
        Protection::PurgeTrash => "Deleting a message for good from the trash is closed to agents (Settings ▸ AI agents, “Delete mail from the trash for good”): it stays in the trash until the person empties it there. Nothing was deleted.".to_string(),
        // Closed by the person, or kept because their list of people does not read here.
        Protection::OwnHealth => super::access::own_health_refusal(),
        Protection::Codes => "One-time codes and passwords are masked for agents (Settings ▸ AI agents, “One-time codes and passwords”): hidden on purpose; do not look for them another way.".to_string(),
        Protection::Numbers => "Account, card and social security numbers and sign-in links are masked for agents (Settings ▸ AI agents): hidden on purpose; do not look for them another way.".to_string(),
        Protection::RulesOn => "Turning a rule on is a special permission the person has not given (Settings ▸ AI agents, “Turn rules on”).".to_string(),
        Protection::Autoreplies => "Turning on a rule that replies to mail by itself is a special permission the person has not given (Settings ▸ AI agents, “Turn automatic replies on”).".to_string(),
        Protection::Unsubscribe => "Unsubscribing from a mailing list is a special permission the person has not given (Settings ▸ AI agents, “Unsubscribe from lists”).".to_string(),
        Protection::Ring => "A reminder that rings is a special permission the person has not given (Settings ▸ AI agents, “Reminders that ring”). A reminder that tells (how: tell) needs none.".to_string(),
        Protection::ShareAvailability => "Changing an availability (its agendas, how far ahead it shows, its words, how its blocks are rounded, whether it closes at its horizon, whether time for you counts as busy, who sees it, the calendars kept for it; its name aside) is a special permission the person has not given (Settings ▸ AI agents, “Share your availabilities”). Reading them needs none.".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every tool has its line, in the order the tools are listed, and
    /// names only types the page knows: a new tool fails here until it says
    /// what opens it (docs/mcp.md, "What reaches agents").
    #[test]
    fn every_tool_has_its_gate() {
        let listed: Vec<&str> = super::super::tools::all().map(|t| t.name).collect();
        let gated: Vec<&str> = GATES.iter().map(|(name, _)| *name).collect();
        assert_eq!(gated, listed, "one line per tool, in the tools' order");
        for (name, gate) in GATES {
            if let Gate::Type(types) | Gate::File(types) = gate {
                assert!(!types.is_empty() && types.iter().all(|t| agents::type_of(t).is_some()), "{name}: {types:?}");
            }
        }
        for name in READING.iter().map(|(name, _)| *name).chain(READ_ONLY.iter().copied()) {
            assert!(super::super::tools::find(name).is_some_and(|t| t.writes), "{name} writes at times");
        }
        // Every type has a tool of its own.
        for t in &agents::TYPES {
            let tooled = GATES.iter().any(|(_, gate)| matches!(gate, Gate::Type(types) if types.contains(&t.id)));
            assert!(tooled, "{}: no tool", t.id);
        }
    }
}
