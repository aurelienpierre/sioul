// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What each kind of server keeps, so that moving a task or a contact never
//! loses something silently, and so that what a server cannot do shows greyed
//! with its reason rather than hidden (docs/google.md).
//!
//! A CalDAV or CardDAV server keeps everything Sioul writes. Google keeps
//! less: its CalDAV holds events but no tasks and makes no calendar; its
//! CardDAV writes vCard 3.0 and drops labels and birthdays without a year;
//! Google Tasks keeps a title, notes, a status, a date and one level of steps.

use crate::config::{Account, AccountKind};
use crate::tasks::Task;
use crate::vdir::{Collection, Kind};

/// Who keeps a collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    /// This computer only.
    Local,
    /// A CalDAV/CardDAV server that keeps what it is given.
    Dav,
    /// Google, over its CalDAV and CardDAV.
    Google,
    /// Google Tasks, over its own API.
    GoogleTasks,
}

/// Who keeps an account's collections.
pub fn provider_of(account: Option<&Account>) -> Provider {
    match account {
        None => Provider::Local,
        Some(a) if a.auth.as_deref() == Some("google") => Provider::Google,
        Some(a) if a.host.as_deref().is_some_and(|h| h.ends_with("googleusercontent.com") || h.ends_with("googleapis.com") || h == "www.google.com") => Provider::Google,
        Some(a) if a.kind == AccountKind::Dav => Provider::Dav,
        Some(_) => Provider::Local,
    }
}

/// Who keeps a collection: a Google account's task lists are Google Tasks'.
pub fn provider_of_collection(account: Option<&Account>, collection: &Collection) -> Provider {
    match provider_of(account) {
        Provider::Google if collection.kind == Kind::Calendars && collection.components.iter().any(|c| c.eq_ignore_ascii_case("VTODO")) => Provider::GoogleTasks,
        provider => provider,
    }
}

/// The task form's fields a list kept by `provider` does not keep: shown
/// greyed, with why. "steps" when the task is a step already (one level only).
pub fn task_fields_lost(provider: Provider, is_step: bool) -> Vec<&'static str> {
    if provider != Provider::GoogleTasks {
        return Vec::new();
    }
    let mut lost = vec!["start", "due_hour", "estimate", "priority", "project", "kind", "office", "non_negotiable", "dependant", "categories", "assigned_to", "billable", "busy", "energy", "repeat", "waits", "margins", "costs", "pay"];
    if is_step {
        lost.push("steps");
    }
    lost
}

/// Whether the task list "account/id" keeps one level of steps (Google
/// Tasks): a step of a step refused there (`composed::demote`, `composed::item_to_step`).
pub fn one_level(config: &crate::config::Config, list_id: &str) -> bool {
    crate::tasks::lists().iter().find(|c| format!("{}/{}", c.account, c.id) == list_id).is_some_and(|c| provider_of_collection(config.account(&c.account), c) == Provider::GoogleTasks)
}

/// Whether a provider can make, rename and delete a calendar or an address
/// book; Google Tasks makes task lists.
pub fn makes_collections(provider: Provider) -> bool {
    !matches!(provider, Provider::Google)
}

/// The longest notes a Google Tasks list keeps, in characters (its API's
/// limit): longer, they lose their tail there, a checklist its last items.
pub const GOOGLE_NOTES: usize = 8192;

/// Whether notes would lose their tail in a list kept by `provider`: said,
/// and nothing written, before it happens.
pub fn notes_too_long(provider: Provider, notes: &str) -> bool {
    provider == Provider::GoogleTasks && notes.chars().count() > GOOGLE_NOTES
}

/// What a task uses that a list kept by `provider` would not keep, as words'
/// keys ("waits", "repeat"…): what to say before moving it there.
pub fn task_losses(task: &Task, to: Provider) -> Vec<&'static str> {
    if to != Provider::GoogleTasks {
        return Vec::new();
    }
    let mut lost = Vec::new();
    let mut add = |used: bool, what: &'static str| {
        if used {
            lost.push(what);
        }
    };
    add(task.relations.iter().any(|r| !r.kind.is_empty() && !r.kind.eq_ignore_ascii_case("PARENT") && !r.kind.eq_ignore_ascii_case("CHILD")), "waits");
    add(!task.start.is_empty(), "start");
    add(task.due.contains('T'), "due-time");
    add(!task.repeat.is_empty(), "repeat");
    add(task.priority > 0, "priority");
    add(!task.kind.is_empty() || task.office_hours, "kind");
    // Not negotiable: a concept line of Sioul's own, which Google Tasks does not keep.
    add(task.non_negotiable, "non-negotiable");
    add(task.dependant, "dependant");
    add(task.estimate > 0, "estimate");
    add(!task.links.is_empty(), "links");
    // Tied to an appointment: Google keeps no link, so the tie is undone with the move (part E0.9).
    add(crate::pairs::appointment_of(task).is_some(), "appointment");
    add(!task.contacts.is_empty(), "contacts");
    add(!task.categories.is_empty(), "categories");
    // Google's tasks name nobody: whom it is assigned to would be lost.
    add(!task.assigned_to.is_empty(), "assigned");
    add(task.billable.is_some(), "billable");
    add(task.busy, "busy");
    add(!task.energy.is_empty(), "energy");
    add(!task.margins.is_empty(), "margins");
    add(task.demands != crate::demands::Demands::default(), "costs");
    // Its supplies, planned or used, and a task to resupply's mark: lines of Sioul's own (docs/supplies.md).
    add(!task.supplies.is_empty() || task.used_said || !task.resupply.is_empty(), "supplies");
    // What there is to pay for it, lines of Sioul's own too.
    add(!task.to_pay.is_empty(), "pay");
    // Google keeps its own order of steps, which Sioul does not write.
    add(task.parent().is_some() && task.sort_order.is_some(), "order");
    lost
}

/// What a contact's card uses that an address book kept by `provider` would
/// not keep: Google writes vCard 3.0, and drops labels, birthdays without a
/// year, and what only vCard 4.0 has.
pub fn contact_losses(card: &str, to: Provider) -> Vec<&'static str> {
    if to != Provider::Google {
        return Vec::new();
    }
    let lines: Vec<String> = crate::lines::unfold(card).into_iter().map(|l| l.to_ascii_uppercase()).collect();
    let has = |test: &dyn Fn(&str) -> bool| lines.iter().any(|l| test(l));
    let mut lost = Vec::new();
    if has(&|l| l.contains("X-ABLABEL")) {
        lost.push("labels");
    }
    // A day without its year: vCard 4.0's « --0512 », or a 3.0 card's year marked as left out
    // (`contacts::birthday_line`, Apple's and the phones' way).
    if has(&|l| l.starts_with("BDAY") && (l.split_once(':').is_some_and(|(_, v)| v.starts_with("--")) || l.split_once(':').is_some_and(|(head, _)| head.contains("X-APPLE-OMIT-YEAR")))) {
        lost.push("birthday-no-year");
    }
    if has(&|l| ["KIND", "GENDER", "ANNIVERSARY", "MEMBER", "RELATED", "LANG"].iter().any(|p| l.starts_with(&format!("{p}:")) || l.starts_with(&format!("{p};")))) {
        lost.push("vcard4");
    }
    // An office's hours are lines of Sioul's own (`opening`): Google is not
    // known to keep a property it does not know, and Sioul has not tried it.
    if has(&|l| crate::opening::CardHours::is_line(l)) {
        lost.push("hours");
    }
    lost
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn google_keeps_less() {
        let card = "BEGIN:VCARD\r\nVERSION:4.0\r\nFN:Jane\r\nitem1.EMAIL:jane@example.org\r\nitem1.X-ABLabel:Studio\r\nBDAY:--0412\r\nGENDER:F\r\nEND:VCARD\r\n";
        assert_eq!(contact_losses(card, Provider::Google), vec!["labels", "birthday-no-year", "vcard4"]);
        let three = "BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Jane\r\nBDAY;X-APPLE-OMIT-YEAR=1604:1604-04-12\r\nEND:VCARD\r\n";
        assert_eq!(contact_losses(three, Provider::Google), vec!["birthday-no-year"], "a 3.0 card's day without its year");
        let office = "BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Example town hall\r\nX-SIOUL-OPENING-HOURS:Mo-Fr 09:00-12:00\r\nEND:VCARD\r\n";
        assert_eq!(contact_losses(office, Provider::Google), vec!["hours"]);
        assert!(contact_losses(card, Provider::Dav).is_empty());
        let task = Task { repeat: "weekly".into(), estimate: 30, ..Task::default() };
        assert_eq!(task_losses(&task, Provider::GoogleTasks), vec!["repeat", "estimate"]);
        assert!(task_losses(&task, Provider::Dav).is_empty());
        assert!(!makes_collections(Provider::Google) && makes_collections(Provider::Dav) && makes_collections(Provider::GoogleTasks));
        assert!(task_fields_lost(Provider::GoogleTasks, true).contains(&"steps") && task_fields_lost(Provider::Dav, true).is_empty());
        // Whom it is assigned to: kept by CalDAV, not by Google Tasks.
        let assigned = Task { assigned_to: vec![crate::tasks::Assignee { name: "Sam".into(), address: "sam@example.org".into(), contact: String::new() }], ..Task::default() };
        assert_eq!(task_losses(&assigned, Provider::GoogleTasks), vec!["assigned"]);
        assert!(task_losses(&assigned, Provider::Dav).is_empty());
        assert!(task_fields_lost(Provider::GoogleTasks, false).contains(&"assigned_to"));
        // Not negotiable: kept by CalDAV, not by Google Tasks, said before a move and greyed in the form there.
        let held = Task { non_negotiable: true, ..Task::default() };
        assert_eq!(task_losses(&held, Provider::GoogleTasks), vec!["non-negotiable"]);
        assert!(task_losses(&held, Provider::Dav).is_empty());
        assert!(task_fields_lost(Provider::GoogleTasks, false).contains(&"non_negotiable"));
        let needed = Task { dependant: true, ..Task::default() };
        assert_eq!(task_losses(&needed, Provider::GoogleTasks), vec!["dependant"]);
        assert!(task_fields_lost(Provider::GoogleTasks, false).contains(&"dependant"));
        let paid = Task { to_pay: vec![crate::pay::parse("2,10 € bus").unwrap()], ..Task::default() };
        assert_eq!(task_losses(&paid, Provider::GoogleTasks), vec!["pay"]);
        assert!(task_losses(&paid, Provider::Dav).is_empty() && task_fields_lost(Provider::GoogleTasks, false).contains(&"pay"));
    }
}
