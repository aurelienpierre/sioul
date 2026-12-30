// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `sioul agendas`: every agenda, then every list of tasks, with what
//! Agenda ⚙ and Tasks ⚙ ▸ Task lists show of it: whose it is and where that
//! comes from, who sees it, what you may do with it, and whether it counts
//! as your busy time (docs/client.md, "Several agendas"). It only reads: a
//! change goes through the window, an agent (`update_calendar`) or
//! `sioul settings set`. `--json` gives each one's fields as
//! `agenda_settings` gives them to an agent, nothing kept back.

use crate::{Session, one_line};
use serde_json::{Map, Value, json};
use sioul_core::agendas::{Access, Agenda, BusySource, Whose};

pub(crate) fn run(s: &Session, as_json: bool) -> Result<(), String> {
    let records = crate::mcp::agenda_records(s);
    if as_json {
        let all: Vec<Value> = records.into_iter().map(|(a, fields)| json!({ "agenda": a.id, "name": a.name, "fields": fields })).collect();
        println!("{}", serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?);
        return Ok(());
    }
    for line in lines(s, &records) {
        println!("{line}");
    }
    Ok(())
}

/// The agendas, then the lists of tasks alone, each under its page's title:
/// its name and place, then what is said of it, a line each.
fn lines(s: &Session, records: &[(Agenda, Map<String, Value>)]) -> Vec<String> {
    if records.is_empty() {
        return vec![one_line(&s.tr.text("agenda-no-calendar", None))];
    }
    let mut out = Vec::new();
    for (kind, title) in [("agenda", "set-agendas"), ("list", "set-task-lists")] {
        let here: Vec<_> = records.iter().filter(|(_, fields)| fields["kind"] == kind).collect();
        if here.is_empty() {
            continue;
        }
        out.push(s.tr.text(title, None));
        for (agenda, fields) in here {
            out.push(format!("  {} · {}", one_line(&agenda.name), agenda.id));
            let mut said = |key: &str, words: String| {
                if !words.is_empty() {
                    out.push(format!("    {}: {words}", s.tr.text(key, None)));
                }
            };
            said("agenda-whose", whose(s, agenda, fields));
            said("agenda-sharing", seen_by(s, &fields["seen_by"]));
            said("agenda-access", may(s, agenda, fields));
            if kind == "agenda" {
                said("agenda-col-busy", busy(s, agenda));
            }
        }
    }
    out
}

fn whose(s: &Session, agenda: &Agenda, fields: &Map<String, Value>) -> String {
    let named = agenda.whose.a_person() && !agenda.person.trim().is_empty();
    let words = if named { one_line(&agenda.person) } else { s.tr.text(short(agenda.whose), None) };
    match fields["owner_from"].as_str() {
        Some("server") => format!("{words} ({})", s.tr.text("agenda-owner-server", None)),
        Some("card") => format!("{words} ({})", s.tr.text("agenda-owner-from-card", None)),
        _ => words,
    }
}

fn short(whose: Whose) -> &'static str {
    match whose {
        Whose::Yours => "agenda-whose-short-yours",
        Whose::Child => "agenda-whose-short-child",
        Whose::Parent => "agenda-whose-short-parent",
        Whose::Partner => "agenda-whose-short-partner",
        Whose::Someone => "agenda-whose-short-someone",
        Whose::Shared => "agenda-whose-short-shared",
    }
}

/// Who sees it, as its server last answered; "" while it has not said.
fn seen_by(s: &Session, seen: &Value) -> String {
    let Some(people) = seen["people"].as_array() else { return String::new() };
    let mut out: Vec<String> = people
        .iter()
        .map(|p| s.say(if p["access"] == "write" { "agenda-sharing-write" } else { "agenda-sharing-read" }, &[("who", one_line(p["name"].as_str().unwrap_or_default()))]))
        .collect();
    if seen["link"] == true {
        out.push(s.tr.text("agenda-sharing-link", None));
    }
    if out.is_empty() { s.tr.text("agenda-sharing-only-you", None) } else { out.join(" ") }
}

fn may(s: &Session, agenda: &Agenda, fields: &Map<String, Value>) -> String {
    let words = |access: &str| s.tr.text(&format!("agenda-access-short-{access}"), None);
    let server = fields["server_access"].as_str().unwrap_or("write");
    // Its server's own word beside yours, when it allows otherwise.
    if agenda.access.id() == server || agenda.access == Access::Write { words(agenda.access.id()) } else { format!("{} ({})", words(agenda.access.id()), words(server)) }
}

/// Whether it counts as busy time, and why the switch cannot turn it or
/// what its server has yet to hear, as its row says it.
fn busy(s: &Session, agenda: &Agenda) -> String {
    let counts = s.tr.text(if agenda.busy_time.counts { "thing-yes" } else { "thing-no" }, None);
    let why = match agenda.busy_time.from {
        BusySource::Copy => "agenda-busy-short-mirror",
        BusySource::Holidays => "agenda-busy-short-holidays",
        _ if agenda.busy_time.pending => "agenda-busy-short-pending",
        _ if agenda.busy_time.differs => "agenda-busy-short-differs",
        _ => return counts,
    };
    format!("{counts} ({})", s.tr.text(why, None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sioul_core::vdir;

    /// An agenda and a list of tasks, each under its page's title with its
    /// owner, who sees it as its server last answered, and its rights;
    /// `--json`'s fields are `agenda_settings`' own.
    #[test]
    fn each_agenda_says_its_owner_and_who_sees_it() {
        let _home = crate::mcp::tests::home_lock();
        let home = crate::mcp::tests::home();
        let made = |name: &str, takes: &str| vdir::create(vdir::Kind::Calendars, vdir::LOCAL, name, None, &[takes]).unwrap();
        let (agenda, list) = (made("Zz cli swimming", "VEVENT"), made("Zz cli errands", "VTODO"));
        let mut state = vdir::State::load(&agenda.state_path());
        state.shared_with = vec!["zz-kim".into(), "zz-sam".into()];
        state.writers = vec!["zz-kim".into()];
        state.writers_known = true;
        state.published = true;
        state.save(&agenda.state_path()).unwrap();
        let session = Session { config: sioul_core::config::Config::load(&home.config).unwrap(), config_path: home.config.clone(), tr: sioul_core::i18n::Translator::new("en") };
        let records: Vec<_> = crate::mcp::agenda_records(&session).into_iter().filter(|(a, _)| a.name.starts_with("Zz cli ")).collect();
        let said = lines(&session, &records);
        let at = |words: &str| said.iter().position(|l| l.contains(words)).unwrap_or_else(|| panic!("{words}: {said:#?}"));
        let word = |key: &str| session.tr.text(key, None);
        assert!(at(&word("set-agendas")) < at("Zz cli swimming") && at("Zz cli swimming") < at(&word("set-task-lists")) && at(&word("set-task-lists")) < at("Zz cli errands"), "{said:#?}");
        at(&format!("{}: {}", word("agenda-whose"), word("agenda-whose-short-yours")));
        let seen = &said[at(&word("agenda-sharing"))];
        for words in [session.say("agenda-sharing-write", &[("who", "zz-kim".into())]), session.say("agenda-sharing-read", &[("who", "zz-sam".into())]), word("agenda-sharing-link")] {
            assert!(seen.contains(&words), "{words}: {seen}");
        }
        assert_eq!(said.iter().filter(|l| l.contains(&word("agenda-sharing"))).count(), 1, "the list's server has said nothing: {said:#?}");
        let fields = &records.iter().find(|(a, _)| a.name == "Zz cli errands").unwrap().1;
        assert_eq!((&fields["kind"], &fields["seen_by"], &fields["owner_from"]), (&json!("list"), &Value::Null, &json!("default")));
        for made in [agenda, list] {
            let _ = std::fs::remove_file(made.state_path());
            let _ = std::fs::remove_dir_all(&made.dir);
        }
    }
}
