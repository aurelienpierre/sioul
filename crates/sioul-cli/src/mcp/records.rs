// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The tools that read the person's records, all read-only: papers,
//! contracts and paper letters (what each is, what ends and when, the notice
//! a contract needs, a letter's sender, kind and date asked); time and
//! invoices (time noted per project, what is billable and not billed yet,
//! invoices issued and whether they are paid); reminders (dates asked,
//! waits, payments, papers' and contracts' dates); and the moment now (what
//! now is for, do-not-disturb, what reaches the person now), so that an
//! agent respects their hours.
//!
//! Each keeps to what the person opened to agents (`access`): a thing of a
//! closed project, or in no project while those are closed, is left out and
//! counted. Every field of a paper, a letter, a contract comes whole by its
//! own tool (`filed`: get_paper, get_letter, get_contract); account and social
//! security numbers are masked on the way out, as everywhere.

use super::access;
use super::tools::{Answer, Args};
use crate::{Session, one_line};
use jiff::civil::Date;
use jiff::{Timestamp, ToSpan, Zoned};
use serde_json::{Value, json};
use sioul_core::consent::Consent;
use sioul_core::links::{self, Loaded};
use sioul_core::{contracts, invoice, letters, papers, reminders, timelog, timereport};

/// What the person opened to agents, from everything read.
fn consent(s: &Session) -> (Consent, Loaded) {
    let loaded = Loaded::read(&s.config);
    (access::of(s, &loaded), loaded)
}

/// Unix seconds as a moment in the person's time zone, for data.
fn instant(seconds: i64) -> String {
    Timestamp::from_second(seconds).map(|t| t.to_zoned(sioul_core::zone::current()).strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()).unwrap_or_default()
}

/// Where Sioul's lists are: papers, contracts and letters among them.
fn store(s: &Session) -> Result<std::path::PathBuf, String> {
    s.config.records_root().ok_or_else(|| s.tr.text("error-no-store", None))
}

/// Lines of an answer: each one line, whatever was written in it.
fn rows(lines: &[String]) -> String {
    lines
        .iter()
        .map(|line| {
            let words = line.trim_start_matches(' ');
            format!("{}{}", &line[..line.len() - words.len()], one_line(words))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn day(date: Option<Date>) -> String {
    date.map(|d| d.to_string()).unwrap_or_default()
}

// Papers, contracts, letters.

pub fn papers(s: &Session, _args: &Args) -> Result<Answer, String> {
    let wallet = papers::Wallet::load(&store(s)?)?;
    let (consent, loaded) = consent(s);
    let today = sioul_core::zone::now().date();
    let before = wallet.papers.len();
    // A paper is in no project unless tied to one; a closed person's, and the health papers of one whose health is not open, are kept (`access::of`).
    let shown: Vec<&papers::Paper> = wallet.papers.iter().filter(|p| consent.allows(&links::paper_uri(&p.id))).collect();
    // Whom each is for, by address: the persons opened to agents, and you (`sioul:person/me`).
    let own = sioul_core::persons::own_names(&s.config, &sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path()));
    let persons = sioul_core::persons::Persons::as_read(&sioul_core::persons::Persons::default_path(), &s.config.agenda.calendars, &wallet.papers, &own);
    let closed = before - shown.len();
    let mut lines = Vec::new();
    let mut out = Vec::new();
    for paper in shown {
        let kind = s.tr.text(&format!("paper-kind-{}", paper.kind.id()), None);
        let (standing, said) = match paper.standing(today) {
            papers::Standing::Valid(until) => ("valid", format!("holds until {until}")),
            papers::Standing::Renew(until) => ("renew", format!("holds until {until}; renewing starts now")),
            papers::Standing::Ended(until) => ("ended", format!("ended on {until}")),
            papers::Standing::Fresh(issued) => ("fresh", format!("issued on {issued}, recent enough to send")),
            papers::Standing::Old(issued) => ("old", format!("issued on {issued}, older than what is usually asked")),
            papers::Standing::Undated => ("undated", String::new()),
        };
        let holder = if paper.holder.is_empty() { String::new() } else { format!(" · {}", paper.holder) };
        let tail = if said.is_empty() { String::new() } else { format!(" · {said}") };
        lines.push(format!("{} ({kind}){holder}{tail}  <{}>", paper.title, links::paper_uri(&paper.id)));
        out.push(json!({
            "uri": links::paper_uri(&paper.id), "kind": paper.kind.id(), "kind_said": kind, "title": paper.title, "holder": paper.holder,
            "issued": day(paper.issued), "until": day(paper.until), "renew_from": day(paper.renew_from()), "standing": standing,
            "renewal": paper.renewal, "file": paper.file, "notes": paper.notes, "tags": paper.tags,
            "for": persons.holders_of(paper, &loaded.local, &own).persons.iter().map(|id| links::person_uri(id)).collect::<Vec<_>>(),
        }));
    }
    if out.is_empty() && closed == 0 {
        lines.push("No paper is kept in the wallet yet.".into());
    }
    lines.extend(access::left_out(closed));
    Ok(Answer { text: rows(&lines), data: json!({ "papers": out, "kept_from_agents": closed }) })
}

/// The persons opened to agents (docs/persons.md), each with what links to
/// them by address, as the consent lets each thing through; never a date of
/// birth, whether they live with the person, nor their cards. Those not
/// opened are counted, never named.
pub fn persons(s: &Session, _args: &Args) -> Result<Answer, String> {
    use sioul_core::persons::{self, Persons, Relation};
    let (consent, loaded) = consent(s);
    let own = sioul_core::persons::own_names(&s.config, &sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path()));
    let root = s.config.records_root();
    let wallet = root.as_deref().and_then(|r| papers::Wallet::load(r).ok()).map(|w| w.papers).unwrap_or_default();
    let store = Persons::as_read(&Persons::default_path(), &s.config.agenda.calendars, &wallet, &own);
    let letters = root.as_deref().and_then(|r| letters::Letters::load(r).ok()).map(|l| l.list).unwrap_or_default();
    let ledger = root.as_deref().and_then(|r| sioul_core::budget::Ledger::load_file(&r.join(sioul_core::budget::LEDGER)).ok());
    let agendas: Vec<sioul_core::agendas::Agenda> = sioul_core::agendas::all(&s.config).into_iter().map(|a| a.with_persons(&store)).collect();
    let opened: Vec<&persons::Person> = store.persons.iter().filter(|p| p.agents).collect();
    let closed = store.persons.len() - opened.len();
    let mut lines = Vec::new();
    let mut out = Vec::new();
    for person in opened {
        let relation = match person.relation() {
            Relation::Unsaid => "in-household",
            other => other.id(),
        };
        let papers: Vec<String> = wallet.iter().filter(|p| store.holders_of(p, &loaded.local, &own).has(&person.id)).map(|p| links::paper_uri(&p.id)).filter(|u| consent.allows(u)).collect();
        let letters_for: Vec<String> = letters.iter().filter(|l| store.letter_for(&l.id, &l.reading.addressee, &loaded.local, &own).contains(&person.id)).map(|l| links::letter_uri(&l.id)).filter(|u| consent.allows(u)).collect();
        let places: Vec<String> = agendas.iter().filter(|a| a.person_id == person.id || a.parent_person == person.id).map(|a| a.id.clone()).collect();
        let budgets: Vec<String> = ledger.iter().flat_map(|l| l.budgets.iter()).filter(|b| sioul_core::budget::person_of(b).as_deref() == Some(person.id.as_str()) && consent.allows_projects(consent.budget_projects(&b.id).iter().map(String::as_str))).map(|b| b.id.clone()).collect();
        let sites: Vec<String> = persons::sites_for(&loaded.local, &person.id).iter().map(|id| links::site_uri(id)).collect();
        lines.push(format!("{} ({relation})  <{}>", person.name, persons::uri(&person.id)));
        // Every field of theirs (`profile`'s `fields`): their date of birth, household, cards…, a card kept from agents left out.
        let fields = super::profile::person_record(&consent, &store, person, super::mask::of(s)).0;
        out.push(json!({ "uri": persons::uri(&person.id), "name": person.name, "relation": relation, "papers": papers, "letters": letters_for, "agendas": places, "budgets": budgets, "sites": sites, "fields": fields }));
    }
    if out.is_empty() && closed == 0 {
        lines.push("No one of the person's household is kept in Sioul yet.".into());
    }
    if closed > 0 {
        lines.push(format!("({closed} {} of the household the person has not opened to agents: left out on purpose. Do not guess who; ask the person if it matters.)", if closed == 1 { "person" } else { "persons" }));
    }
    Ok(Answer { text: rows(&lines), data: json!({ "persons": out, "kept_from_agents": closed }) })
}

pub fn contracts(s: &Session, _args: &Args) -> Result<Answer, String> {
    let list = contracts::Contracts::load(&store(s)?)?;
    let (consent, _) = consent(s);
    let today = sioul_core::zone::now().date();
    // A contract follows the projects it is tied to; in none, as things outside projects do.
    let shown: Vec<&contracts::Contract> = list.list.iter().filter(|c| consent.allows(&links::contract_uri(&c.id))).collect();
    let closed = list.list.len() - shown.len();
    let mut lines = Vec::new();
    let mut out = Vec::new();
    for contract in shown {
        let kind = s.tr.text(&format!("contract-kind-{}", contract.kind.id()), None);
        let renews = contract.next_renewal(today);
        let cancel_by = contract.cancel_by(today);
        let mut said = Vec::new();
        if !contract.party.is_empty() {
            said.push(contract.party.clone());
        }
        if let Some(ended) = contract.ended {
            said.push(format!("ended on {ended}"));
        } else {
            if let Some(renews) = renews {
                said.push(format!("renews on {renews}"));
            }
            if contract.notice_days > 0 {
                said.push(format!("{} days' notice", contract.notice_days));
            }
            if let Some(by) = cancel_by {
                said.push(format!("to stop it, notice sent by {by}"));
            }
        }
        said.push(format!("<{}>", links::contract_uri(&contract.id)));
        lines.push(format!("{} ({kind}) · {}", contract.title, said.join(" · ")));
        // Its paper, when the agent may see it.
        let paper = Some(contract.paper.as_str()).filter(|p| !p.is_empty() && consent.allows(&links::paper_uri(p))).unwrap_or_default();
        out.push(json!({
            "id": contract.id, "uri": links::contract_uri(&contract.id), "reference": contract.reference, "preset": contract.preset, "cancel": contract.cancel, "notes": contract.notes, "paper": paper,
            "kind": contract.kind.id(), "kind_said": kind, "title": contract.title, "party": contract.party, "started": day(contract.started),
            "renews": day(renews), "every": contract.every, "notice_days": contract.notice_days, "cancel_by": day(cancel_by),
            "ended": day(contract.ended), "covers": contract.covers, "open": contract.is_open(),
        }));
    }
    if out.is_empty() && closed == 0 {
        lines.push("No contract is kept yet.".into());
    }
    lines.extend(access::left_out(closed));
    Ok(Answer { text: rows(&lines), data: json!({ "contracts": out, "kept_from_agents": closed }) })
}

pub fn letters(s: &Session, args: &Args) -> Result<Answer, String> {
    let limit = args.number("limit", 30, 1, 500)? as usize;
    // Where this device keeps them, so that each one's folder reads from its scan's place.
    let all = match s.config.places() {
        Some(places) => letters::Letters::load_at(&places)?,
        None => letters::Letters::load(&store(s)?)?,
    };
    let (consent, _) = consent(s);
    // A letter is in its project; in none, as things outside projects are.
    // A letter for someone of the household kept from agents is kept too (`access::of`, docs/persons.md).
    let mut shown: Vec<&letters::Letter> = all.list.iter().filter(|l| consent.allows_letter(&l.id, &l.project)).collect();
    let closed = all.list.len() - shown.len();
    shown.sort_by_key(|l| std::cmp::Reverse(l.received));
    let mut lines = Vec::new();
    let mut out = Vec::new();
    for letter in shown.iter().take(limit) {
        let r = &letter.reading;
        let kind = s.tr.text(&format!("letter-kind-{}", r.kind.id()), None);
        let folder = all.folder_of(letter);
        let mut said = vec![format!("{} · {kind} · {}", if r.sender.is_empty() { "(sender not read)" } else { r.sender.as_str() }, letter.state.id())];
        if !folder.is_empty() {
            said.push(format!("in {folder}"));
        }
        if !r.subject.is_empty() {
            said.push(r.subject.clone());
        }
        if let Some(dated) = r.dated {
            said.push(format!("dated {dated}"));
        }
        if let Some(received) = letter.received.filter(|_| letter.state == letters::State::Received) {
            said.push(format!("received {received}"));
        }
        if let Some(amount) = r.amount {
            said.push(s.tr.money(amount));
        }
        if let Some(deadline) = r.deadline {
            said.push(format!("asked by {deadline}"));
        }
        if let Some((date, time)) = r.appointment {
            said.push(match time {
                Some((h, m)) => format!("appointment {date} {h:02}:{m:02}"),
                None => format!("appointment {date}"),
            });
        }
        said.push(format!("<{}>", links::letter_uri(&letter.id)));
        lines.push(said.join(" · "));
        if !r.why.is_empty() {
            lines.push(format!("    {}", r.why));
        }
        out.push(json!({
            "id": letter.id, "uri": links::letter_uri(&letter.id), "state": letter.state.id(), "folder": folder, "sender": r.sender, "subject": r.subject, "kind": r.kind.id(), "kind_said": kind, "received": day(letter.received), "dated": day(r.dated),
            "deadline": day(r.deadline), "why": r.why, "amount": r.amount.map(|a| s.tr.money(a)), "registered": r.registered,
            "project": letter.project, "status": letter.status, "task": if letter.task.is_empty() { String::new() } else { links::task_uri(&letter.task) }, "said": letter.said_now(), "by_agent": letter.by_agent,
        }));
    }
    if out.is_empty() && closed == 0 {
        lines.push("No paper letter is kept yet.".into());
    } else if shown.len() > limit {
        lines.push(format!("… {} more", shown.len() - limit));
    }
    lines.extend(access::left_out(closed));
    Ok(Answer { text: rows(&lines), data: json!({ "letters": out, "kept_from_agents": closed }) })
}

/// The stretch of an entry of the Time page, by its key and its words, never by its place: another
/// one may be of a task kept from agents.
pub(super) fn stretch_of<'a>(stretches: &'a [sioul_core::timelog::Session], e: &timereport::Entry) -> Option<&'a sioul_core::timelog::Session> {
    stretches.iter().find(|s| s.key() == e.key && s.task == e.task && s.note == e.note && s.invoice == e.invoice)
}

// Time and invoices.

pub fn time(s: &Session, args: &Args) -> Result<Answer, String> {
    let today = sioul_core::zone::now().date();
    let to = args.date("to")?.unwrap_or(today);
    let from = args.date("from")?.unwrap_or_else(|| to.checked_sub(30.days()).unwrap_or(to));
    if to < from {
        return Err("“to” comes before “from”.".into());
    }
    let project = args.text("project")?;
    let (consent, loaded) = consent(s);
    if let Some(id) = &project {
        if !loaded.projects.iter().any(|c| &c.id == id) {
            return Err(format!("No project “{}”: list_projects gives their ids.", one_line(id)));
        }
        if !consent.is_open(id) {
            return Err(access::closed_project(id));
        }
    }
    let stretches = timelog::sessions();
    let entries = timereport::entries(&stretches, &loaded.tasks, &loaded.projects, &sioul_core::zone::current());
    let in_range: Vec<&timereport::Entry> = entries.iter().filter(|e| e.day >= from && e.day <= to && project.as_ref().is_none_or(|p| &e.project == p)).collect();
    // Time of a project kept from agents, or of a task kept from them; in none, as things outside projects are.
    // The errands' record not read here: a session of a task not known here may be a gone
    // errand's, its note naming it: left out, the doubt said (the check of ef8c0ca, item 2).
    let unknown = |uid: &str| consent.health_unread && !loaded.tasks.iter().any(|t| t.uid == uid);
    let allowed = |e: &timereport::Entry| consent.allows_projects([e.project.as_str()]) && (e.task.is_empty() || (consent.allows(&links::task_uri(&e.task)) && !unknown(&e.task)));
    let shown: Vec<&timereport::Entry> = in_range.iter().copied().filter(|e| allowed(e)).collect();
    let closed = in_range.len() - shown.len();
    let title_of = |id: &str| loaded.projects.iter().find(|c| c.id == id).map_or_else(|| "(no project)".to_string(), |c| c.title.clone());
    // By project: all the time, the billable part, what is left to bill.
    let mut by_project: std::collections::BTreeMap<&str, (u32, u32, u32)> = Default::default();
    for e in &shown {
        let sums = by_project.entry(e.project.as_str()).or_default();
        sums.0 += e.minutes;
        if e.billable {
            sums.1 += e.minutes;
            if e.invoice.is_empty() {
                sums.2 += e.minutes;
            }
        }
    }
    let mut lines = vec![format!("Time noted from {from} to {to}:")];
    let mut projects = Vec::new();
    for (id, (all, billable, unbilled)) in &by_project {
        let mut said = vec![timereport::duration(*all)];
        if *billable > 0 {
            said.push(format!("{} billable", timereport::duration(*billable)));
        }
        if *unbilled > 0 {
            said.push(format!("{} not billed yet", timereport::duration(*unbilled)));
        }
        let address = if id.is_empty() { String::new() } else { format!("  <{}>", links::project_uri(id)) };
        lines.push(format!("  {}: {}{address}", title_of(id), said.join(" · ")));
        projects.push(json!({ "project": id, "title": title_of(id), "minutes": all, "billable_minutes": billable, "unbilled_minutes": unbilled }));
    }
    // Each entry with every field of its stretch, as update_time takes them (the standing rule of 12 December 2026).
    let sessions: Vec<Value> = shown
        .iter()
        .map(|e| {
            let fields = stretch_of(&stretches, e).map_or(Value::Null, |stretch| Value::Object(super::timenoted::time_record(&loaded, stretch)));
            json!({
                "start": instant(e.start), "day": e.day.to_string(), "minutes": e.minutes, "project": e.project, "title": e.title,
                "task": if e.task.is_empty() { String::new() } else { links::task_uri(&e.task) }, "note": e.note, "billable": e.billable, "invoice": e.invoice,
                "fields": fields,
            })
        })
        .collect();
    // The timer running now, every field of it, when its task reaches the agent (`timer` sets it).
    let running = super::timenoted::timer_shown(&consent, &loaded).map_or(Value::Null, Value::Object);
    // The tasks in the background now, and the stretches they spent there in the range (TODO 15p):
    // apart from the sessions, never added to their minutes.
    let zone = sioul_core::zone::current();
    let instant = |day: Date| day.to_zoned(zone.clone()).map_or(0, |z| z.timestamp().as_second());
    let background = super::timenoted::background_shown(&consent, &loaded);
    let background_stretches = super::timenoted::background_stretches_shown(&consent, &loaded, instant(from), to.tomorrow().map_or(i64::MAX, instant));
    for held in &background {
        let back = held["back_at"].as_i64().map_or_else(String::new, |at| format!(", back at {}", local_time(at)));
        lines.push(format!("  In the background now: {} (since {}){back}", held["title"].as_str().unwrap_or_default(), held["when"].as_str().unwrap_or_default()));
    }
    let away: u32 = background_stretches.iter().filter_map(|s| s["minutes"].as_u64()).map(|m| u32::try_from(m).unwrap_or(0)).sum();
    if away > 0 {
        lines.push(format!("  In the background, apart from the time above: {}", timereport::duration(away)));
    }
    if shown.is_empty() {
        lines.push("  Nothing noted then.".into());
    } else {
        lines.push(String::new());
        for e in shown.iter().rev().take(60) {
            let billed = if !e.invoice.is_empty() { format!(" · billed ({})", e.invoice) } else if e.billable { " · billable".into() } else { String::new() };
            lines.push(format!("  {} · {} · {}{billed}", e.day, timereport::duration(e.minutes), e.title));
        }
        if shown.len() > 60 {
            lines.push(format!("  … {} more, in the data", shown.len() - 60));
        }
    }
    lines.extend(access::left_out(closed));
    lines.extend(access::health_doubt(&consent));
    Ok(Answer { text: rows(&lines), data: json!({ "from": from.to_string(), "to": to.to_string(), "projects": projects, "sessions": sessions, "running": running, "background": background, "background_stretches": background_stretches, "kept_from_agents": closed }) })
}

pub fn invoices(s: &Session, _args: &Args) -> Result<Answer, String> {
    let (consent, _) = consent(s);
    let folder = invoice::folder();
    let all = invoice::all_in(&folder);
    let drafts = invoice::drafts_in(&folder);
    // Drafts first, then invoices, newest first; each project's as the person opened it.
    let every: Vec<&invoice::Invoice> = drafts.iter().chain(all.iter().rev()).filter(|i| !i.unreadable).collect();
    // One naming a client whose file holds a health mark reaches an agent only while agents may read clients' files (`[clients.protect] agents_files`).
    let shown: Vec<&&invoice::Invoice> = every.iter().filter(|i| super::invoices::shows(s, &consent, i)).collect();
    let closed = every.len() - shown.len();
    let mut lines = Vec::new();
    let mut out = Vec::new();
    for i in shown {
        let status = i.status(&all);
        let client = i.client.first_line();
        let amount = s.tr.money_in(i.total(), &i.currency);
        let name = if i.number.is_empty() { format!("draft {}", i.draft) } else { i.number.clone() };
        let kind = match i.kind {
            invoice::Kind::Invoice => "",
            invoice::Kind::CreditNote => " · credit note",
            invoice::Kind::Deposit => " · deposit invoice",
        };
        let left = i.left(&all);
        let due = if matches!(status, invoice::Status::Issued | invoice::Status::Sent | invoice::Status::PartlyPaid) && !i.due.is_empty() { format!(" (due {})", i.due) } else { String::new() };
        let words = match status {
            invoice::Status::Draft => "draft, not numbered".to_string(),
            invoice::Status::Issued | invoice::Status::Sent => "not paid yet".to_string(),
            invoice::Status::PartlyPaid => format!("partly paid, {} left", s.tr.money_in(sioul_core::money::Money(left), &i.currency)),
            invoice::Status::Paid => "paid".to_string(),
            invoice::Status::Credited => "credited".to_string(),
            invoice::Status::CreditNote => format!("credits {}", i.corrects.as_ref().map(|c| c.number.as_str()).unwrap_or("an invoice")),
            invoice::Status::ToPayBack => format!("credits {}, {} to pay back", i.corrects.as_ref().map(|c| c.number.as_str()).unwrap_or("an invoice"), s.tr.money_in(sioul_core::money::Money(left), &i.currency)),
        };
        let words = if i.copy_of.is_empty() { words } else { format!("{words} (a copy the sync made of draft {})", i.copy_of) };
        lines.push(format!("{name}{kind} · {} · {client} · {amount} · {words}{due}", if i.date.is_empty() { "—" } else { i.date.as_str() }));
        out.push(json!({
            "number": i.number,
            "draft": i.draft,
            "kind": i.kind.id(),
            "status": status.id(),
            "date": i.date,
            "due": i.due,
            "project": i.project,
            "project_title": i.project_title,
            "client": client,
            "client_kind": i.client.kind,
            "amount": amount,
            "left": s.tr.money_in(sioul_core::money::Money(left), &i.currency),
            "currency": i.currency,
            "paid": status.settled(),
            "corrects": i.corrects.as_ref().map(|c| c.number.clone()).unwrap_or_default(),
        }));
    }
    if out.is_empty() && closed == 0 {
        lines.push("No invoice issued yet.".into());
    }
    lines.extend(access::left_out(closed));
    Ok(Answer { text: rows(&lines), data: json!({ "invoices": out, "kept_from_agents": closed }) })
}

// The books.

/// The books (`sioul_core::books`), read-only, of a year (this one by
/// default): the receipts book's rows and totals, the declarations of
/// turnover, the VAT summary, the DES, the thresholds watched. Each kept to
/// what the person opened to agents: an invoice's payments only when its
/// project is open; a receipt no invoice describes only when its budget is
/// open (as the `budgets` tool's gate says); the rest left out and counted,
/// and every total then counts only what is shown. The thresholds, which
/// add up everything, are given only when nothing is kept from agents.
pub fn books(s: &Session, args: &Args) -> Result<Answer, String> {
    use sioul_core::books::{self, declarations, des, thresholds, vat};
    let today = sioul_core::zone::now().date();
    let year = i16::try_from(args.number("year", i64::from(today.year()), 2000, 2100)?).unwrap_or(today.year());
    let (consent, _) = consent(s);
    let folder = invoice::folder();
    let loaded = books::load(&s.config, &folder, today);
    let currency = loaded.settings.currency.clone();
    let money = |m: i64| s.tr.money_in(sioul_core::money::Money(m), &currency);
    // What is open: invoices by their project; budgets by the budgets' gate.
    let (open_budgets, kept_labels): (std::collections::BTreeSet<String>, std::collections::BTreeSet<String>) = loaded
        .money
        .as_ref()
        .map(|m| {
            let (ledger, _, kept) = super::read::open_ledger(m.counted.clone(), &consent);
            (ledger.budgets.iter().map(|b| b.id.clone()).collect(), kept)
        })
        .unwrap_or_default();
    // As `invoices` gives them (`invoices::shows`): one for a client whose file holds a health mark
    // follows `[clients.protect] agents_files` (review S4 of 13 December 2026), its payments and its
    // client too, counted with the rest.
    let invoice_open = |i: &invoice::Invoice| super::invoices::shows(s, &consent, i);
    let kept_numbers: std::collections::BTreeSet<&str> = loaded.invoices.iter().filter(|i| !invoice_open(i)).map(|i| i.number.as_str()).filter(|n| !n.is_empty()).collect();
    let shown_invoices: Vec<invoice::Invoice> = loaded.invoices.iter().filter(|i| invoice_open(i)).cloned().collect();
    let input = books::Input { invoices: &shown_invoices, ..loaded.input() };
    let (first, last) = (Date::new(year, 1, 1).unwrap_or(today), Date::new(year, 12, 31).unwrap_or(today).min(today));
    // The year's periods, a first declaration begun the year before whole (the review of phase 4, P4-11).
    let periods = declarations::periods_of_year(&loaded.input(), year, today);
    let start = periods.iter().map(|p| p.0).min().map_or(first, |p| p.min(first));
    // Rows of every invoice's (to keep a payment's bank line from coming back as a receipt of its own), then those open.
    // Up to the last period's day to declare by (today at most): a refund made by then, of money of that period, counts in it.
    let span = books::rows(&loaded.input(), start, declarations::due_of(&loaded.settings, last).min(today).max(last), &s.tr);
    let every: Vec<books::Row> = span.iter().filter(|r| r.day >= first && r.day <= last).cloned().collect();
    // A receipt no invoice describes: its budget open; one an invoice says (matched or paid): its project too.
    let movement = |r: &books::Row| r.payment.is_empty() && !r.address.starts_with("sioul:invoice/");
    let open_row = |r: &books::Row| (!movement(r) || (open_budgets.contains(&r.budget) && !kept_labels.contains(&r.client))) && (r.invoice.is_empty() || (consent.allows_projects([r.project.as_str()]) && !kept_numbers.contains(r.invoice.as_str())));
    let shown: Vec<books::Row> = every.iter().filter(|r| open_row(r)).cloned().collect();
    let closed = every.len() - shown.len();
    let mut lines = vec![format!("The books of {year}, in {currency}.")];
    let total: i64 = shown.iter().filter_map(|r| r.without_tax).sum();
    lines.push(format!("Received excluding VAT: {}{}.", money(total), if closed > 0 { " (only what is shown)" } else { "" }));
    // Each declaration adds up everything, as the thresholds do: its amounts
    // only while nothing is kept from agents; else its period and its day alone.
    let open_span: Vec<books::Row> = span.iter().filter(|r| open_row(r)).cloned().collect();
    let all_open = span.len() == open_span.len() && shown_invoices.len() == loaded.invoices.len();
    let declared: Vec<declarations::Declaration> = periods.iter().map(|(a, b, f)| declarations::of_rows(&loaded.settings, &open_span, *a, *b, *f, &s.tr)).collect();
    for d in &declared {
        if all_open {
            lines.extend(declarations::sentences(&s.tr, d, &currency));
        } else {
            lines.push(format!("{}: to declare by {}.", declarations::period_name(&s.tr, d), d.due));
        }
    }
    if !all_open && !declared.is_empty() {
        lines.push("The amounts to declare are not given while things are kept from agents: each adds up everything.".into());
    }
    let summaries = vat::between(&input, first, last);
    for summary in &summaries {
        lines.extend(vat::sentences(&s.tr, summary, &currency));
    }
    let des_months = des::between(&input, first, last);
    for d in &des_months {
        lines.extend(des::sentences(&s.tr, d, &currency));
    }
    // Each thing kept counted once: a payment kept, and an invoice kept that has no payment that year.
    let kept_rows: std::collections::BTreeSet<&str> = every.iter().filter(|r| !open_row(r)).map(|r| r.invoice.as_str()).collect();
    let kept = closed + loaded.invoices.iter().filter(|i| !invoice_open(i) && !kept_rows.contains(i.number.as_str())).count();
    let watched = if kept == 0 && year == today.year() { thresholds::watch(&loaded.input(), today, &s.tr) } else { Vec::new() };
    lines.extend(watched.iter().map(|w| thresholds::sentence(&s.tr, w, &currency)));
    if kept > 0 && year == today.year() {
        lines.push("The thresholds are not given while things are kept from agents: they add up everything.".into());
    }
    if shown.is_empty() && kept == 0 {
        lines.push("No payment received that year.".into());
    }
    lines.extend(access::left_out(kept));
    let data = json!({
        "year": year,
        "currency": currency,
        "rows": shown.iter().map(|r| json!({
            "day": r.day.to_string(), "client": r.client, "nature": r.nature, "invoice": r.invoice, "means": r.means, "cash": r.cash,
            "amount": r.amount.map(&money), "without_tax": r.without_tax.map(&money),
            "foreign": r.foreign.as_ref().map(|(m, code)| s.tr.money_in(sioul_core::money::Money(*m), code)),
            "address": r.address,
        })).collect::<Vec<_>>(),
        "declarations": declared.iter().map(|d| if all_open { json!({
            "from": d.from.to_string(), "to": d.to.to_string(), "due": d.due.to_string(), "to_declare": money(d.declared), "at_least": d.least(), "contributions": money(d.contributions),
            "activities": d.lines.iter().map(|l| json!({ "activity": l.activity, "name": l.name, "turnover": money(l.turnover) })).collect::<Vec<_>>(),
        }) } else { json!({ "from": d.from.to_string(), "to": d.to.to_string(), "due": d.due.to_string(), "withheld": true }) }).collect::<Vec<_>>(),
        "vat": summaries.iter().map(|v| json!({ "from": v.from.to_string(), "to": v.to.to_string(), "tax": money(v.tax), "base": money(v.base),
            "rates": v.entries.iter().map(|e| json!({ "category": e.category, "rate": s.tr.percent_bp(e.rate), "base": money(e.base), "tax": money(e.tax) })).collect::<Vec<_>>() })).collect::<Vec<_>>(),
        "des": des_months.iter().map(|d| json!({ "month": d.key(), "due": d.due.to_string(), "total": money(d.total),
            "invoices": d.invoices.iter().map(|c| json!({ "number": c.number, "client": c.client, "vat": c.vat, "amount": s.tr.money_in(sioul_core::money::Money(c.amount), &c.currency) })).collect::<Vec<_>>() })).collect::<Vec<_>>(),
        "thresholds": watched.iter().map(|w| json!({ "id": w.id, "kind": w.kind, "amount": money(w.amount), "turnover": money(w.turnover), "near": w.near.map(|d| d.to_string()), "crossed": w.crossed.map(|d| d.to_string()) })).collect::<Vec<_>>(),
        "kept_from_agents": kept,
    });
    Ok(Answer { text: rows(&lines), data })
}

// Reminders.

/// The reminders of `all` an agent may see, each with what it is about by
/// its address: a task, an event (by its file), a budget, a paper, a
/// contract; never one kept from agents, nor one whose words name besides
/// a thing kept from them (the task a wait came after; review of 36002ea, low 27).
pub(super) fn reminders_shown<'a>(s: &Session, all: &'a [reminders::Reminder]) -> Vec<(&'a reminders::Reminder, String)> {
    let (consent, loaded) = consent(s);
    all.iter()
        .filter_map(|r| {
            let event = loaded.events.iter().find(|e| e.key == r.target);
            let open = match event {
                Some(event) => consent.allows(&links::event_uri(&event.uid)),
                None if r.target.starts_with("sioul:") => consent.allows(&r.target),
                None => consent.outside,
            };
            let about = event.map_or_else(|| r.target.clone(), |e| links::event_uri(&e.uid));
            (open && r.names.as_deref().is_none_or(|other| consent.allows(other))).then_some((r, about))
        })
        .collect()
}

pub fn reminders(s: &Session, args: &Args) -> Result<Answer, String> {
    let days = args.number("days", 14, 1, 92)?;
    let now = sioul_core::zone::now();
    let stamp = now.timestamp().as_second();
    let (all, _) = reminders::gather_listed(&s.config, &s.tr, &now);
    let (consent, _) = consent(s);
    let coming: Vec<reminders::Reminder> = all.into_iter().filter(|r| r.until > stamp && r.at < stamp + days * 86_400).collect();
    let shown = reminders_shown(s, &coming);
    let closed = coming.len() - shown.len();
    let told = reminders::told_dir();
    let said = crate::remind::log().read();
    let mut lines = Vec::new();
    let mut out = Vec::new();
    for (r, about) in shown {
        let when = crate::date(s, Some(r.at));
        let body = if r.body.is_empty() { String::new() } else { format!(" — {}", r.body) };
        lines.push(format!("{when} · {}{body}", r.title));
        let standing = super::kept::Standing::of(r, &said, &told, stamp);
        let was_told = standing.status == reminders::Standing::Told;
        // Every field (the standing rule of 12 December 2026): update_reminder writes what was said of it.
        let fields = super::kept::reminder_record(r, &about, &standing);
        out.push(json!({ "key": r.key, "at": instant(r.at), "until": instant(r.until), "kind": r.kind, "title": r.title, "body": r.body, "about": about, "work": r.work, "told": was_told, "state": standing.status.as_str(), "source": r.source, "how": r.how, "fields": fields }));
    }
    if out.is_empty() {
        lines.push(s.tr.text("remind-nothing", None));
    }
    lines.extend(access::left_out(closed));
    lines.extend(access::health_doubt(&consent));
    Ok(Answer { text: rows(&lines), data: json!({ "days": days, "reminders": out, "kept_from_agents": closed }) })
}

// The moment now.

/// What now is for, as the status line says it: its kind ("work",
/// "leisure", "pause"…) and its line ("Leisure until 07:00."; "" when it says
/// nothing).
pub(super) fn moment(s: &Session) -> (String, String) {
    let (kind, line, ..) = moment_read(s);
    (kind, line)
}

/// The moment and what it was read from: its kind and its line, the mode,
/// the overrides, what the hours hold, and now.
pub(super) type Moment = (String, String, sioul_core::quiet::Mode, sioul_core::quiet::Overrides, sioul_core::quiet::Blocks, Zoned);

pub(super) fn moment_read(s: &Session) -> Moment {
    use sioul_core::quiet::{self, Overrides, Reason};
    let config = &s.config;
    let now = sioul_core::zone::now();
    let overrides = Overrides::load(&Overrides::default_path());
    // The times for you of this server's own settings (docs/areas.md, "Time for you").
    let blocks = quiet::Blocks::read_now_with(&now, &config.for_you);
    let mode = quiet::mode(&config.day_hours(), &sioul_core::vacations::DaysOff::of(config), &overrides, &blocks, &now);
    let until = mode.until.as_ref().map(|z| quiet::until_text(&s.tr, z, &now)).unwrap_or_default();
    let mut args = sioul_core::i18n::args();
    args.set("until", until.clone());
    args.set("label", if mode.label.trim().is_empty() { "none".to_string() } else { mode.label.clone() });
    let nothing = sioul_core::pause::nothing_now(&overrides, &config.free_time);
    // What now is for, in the words of the status line.
    let line = match mode.reason {
        Reason::FreeTime => s.tr.text(if nothing { "mode-free-time-nothing" } else { "mode-free-time" }, None),
        Reason::Paused => s.tr.text("mode-paused", None),
        Reason::NoHours => String::new(),
        _ if until.is_empty() => String::new(),
        Reason::Working | Reason::Extended => s.tr.text("home-card-work", Some(&args)),
        Reason::TimeOff => s.tr.text("mode-time-off", Some(&args)),
        Reason::WorkingLate => s.tr.text("mode-working-late", Some(&args)),
        Reason::WorkNow => s.tr.text("mode-work-now-line", Some(&args)),
        Reason::AdminTime => s.tr.text("mode-admin", Some(&args)),
        Reason::HouseholdTime => s.tr.text("mode-household", Some(&args)),
        Reason::DoneForTheDay => s.tr.text("mode-quiet", Some(&args)),
        Reason::Evening | Reason::DayOff => s.tr.text("mode-leisure", Some(&args)),
        Reason::Meal => s.tr.text("mode-meal", Some(&args)),
        Reason::WindingDown => s.tr.text("mode-wind-down", Some(&args)),
        Reason::Nap => s.tr.text("mode-nap", Some(&args)),
        Reason::Sleep => s.tr.text("mode-sleep", Some(&args)),
        // A time for you: its words, and its end only when something else begins then.
        Reason::ForYou => {
            let after = mode.until.as_ref().map(|until| quiet::mode(&config.day_hours(), &sioul_core::vacations::DaysOff::of(config), &overrides, &blocks, until));
            quiet::for_you_line(&s.tr, &mode, after.as_ref(), &now)
        }
    };
    let kind = match mode.reason {
        Reason::Paused => "pause",
        Reason::FreeTime => "free-time",
        _ => mode.time.id(),
    };
    (kind.to_string(), line, mode, overrides, blocks, now)
}

/// Do-not-disturb as `now` gives it: on, the reason said first (`why`), until
/// when, and every reason that holds (`holds`): its own `why`, since, until
/// when (none: until turned off, or a busy stretch's end, never promised),
/// for the switch the device it was pressed on (`from`, its id in the
/// sharing) and whether that device's own do-not-disturb made the press
/// (`via`: "system", a schedule or a mode there; "" the switch).
pub(super) fn dnd_json(dnd: &sioul_core::everywhere::Now) -> Value {
    let holds: Vec<Value> = dnd.holds.iter().map(|h| json!({ "why": h.why.id(), "since": instant(h.since), "until": h.until.map(instant), "from": h.from, "via": h.via })).collect();
    json!({ "on": dnd.on(), "why": dnd.why().map(sioul_core::everywhere::Why::id), "until": dnd.until().map(instant), "holds": holds })
}

pub fn now(s: &Session, _args: &Args) -> Result<Answer, String> {
    use sioul_core::attention::{self, Attention, Row};
    use sioul_core::reach::Channel;
    use sioul_core::everywhere::{self, Why};
    let config = &s.config;
    let (kind, line, mode, overrides, blocks, now) = moment_read(s);
    let kind = kind.as_str();
    let stamp = now.timestamp().as_second();
    let nothing = sioul_core::pause::nothing_now(&overrides, &config.free_time);
    let until = mode.until.as_ref().map(|z| sioul_core::quiet::until_text(&s.tr, z, &now)).unwrap_or_default();
    // Do-not-disturb, on every device: why it holds, until when.
    // As the window reads them: the devices gone from the sharing as As usual, the pause ending Reachable (F1, F7).
    let switch = everywhere::read_switch(&everywhere::own_id());
    let sources = everywhere::sources_at(&overrides, &blocks, &now).with_switch(&switch);
    let dnd = everywhere::now(&config.dnd, &sources, switch.latest().as_ref(), stamp);
    let dnd_until = dnd.until().map(instant).unwrap_or_default();
    // What reaches the person now, row by row of the matrix of what reaches them.
    let matrix = Attention::of(config);
    let mut moment = attention::Now::of(&mode).layers(attention::Slots::load(&attention::Slots::default_path()).at(&now), dnd.gates());
    moment.nothing = mode.free() && nothing;
    moment.reachable = dnd.reachable.is_some();
    let mut reach = Vec::new();
    let mut by_group: std::collections::BTreeMap<&str, Vec<String>> = Default::default();
    // Your people's rows only while Contacts ▸ Your people holds someone, as the window shows them (review L9).
    let people = !sioul_core::persons::Persons::cached().circle(now.date()).is_empty();
    for row in Row::ALL.into_iter().filter(|r| people || !matches!(r, Row::People(_, attention::Person::People))) {
        let level = matrix.level(row, &moment);
        let label = attention::row_label(&s.tr, row);
        let said = attention::level_label(&s.tr, row, level);
        let group = match row {
            Row::People(Channel::Mail, _) => "Mail",
            Row::People(Channel::Calls, _) => "Calls",
            Row::People(Channel::Messages, _) => "Messages from other apps",
            Row::Own(_) => "Sioul's own",
        };
        by_group.entry(group).or_default().push(format!("{label}: {said}"));
        reach.push(json!({ "row": row.id(), "label": label, "level": level.id(), "said": said }));
    }
    let mut lines = vec![format!("Now: {kind}{}", if line.is_empty() { String::new() } else { format!(". {line}") })];
    lines.push(if dnd.on() {
        let why = dnd.why().map(Why::id).unwrap_or_default();
        // Taken from a device's own do-not-disturb (a schedule, a mode): said, with how it ends.
        let system = dnd.holds.iter().any(|h| h.why == Why::Manual && h.via == everywhere::VIA_SYSTEM);
        let source = if system { ", the switch turned on by a device's own do-not-disturb (a schedule, a mode); it ends when that ends, or with As usual" } else { "" };
        format!("Do-not-disturb: on ({why}{source}){}", if dnd_until.is_empty() { String::new() } else { format!(", until {dnd_until}") })
    } else {
        "Do-not-disturb: off".into()
    });
    // The meal whose eating goes on, and whether the person started it by hand ("I'm eating now").
    let eating = sioul_core::needs::Needs::eating(&blocks.kept, stamp);
    if let Some(meal) = eating {
        lines.push(format!("A meal goes on until {}{}.", instant(meal.end), if meal.taken { ", started now by the person (“I'm eating now”)" } else { "" }));
    }
    // The card « Maintenant »: what it offers now, as `say_now` may say it (docs/pauses.md).
    let card = super::nowsaid::card(s, &overrides, &blocks, &mode, &now);
    lines.extend(super::nowsaid::card_lines(&card));
    let at = super::nowsaid::where_of(s, &now);
    if let Some(line) = super::nowsaid::where_line(&at) {
        lines.push(line);
    }
    lines.push("What reaches the person now:".into());
    for group in ["Mail", "Calls", "Messages from other apps", "Sioul's own"] {
        if let Some(rows) = by_group.get(group) {
            lines.push(format!("  {group}: {}", rows.join("; ")));
        }
    }
    lines.push("Respect this: outside work and admin hours, in a meal, asleep, in a pause or in Free time, do not press the person with admin; say what can wait, and when it comes back.".into());
    // A time for you (docs/areas.md, "Time for you"): the person's own; nothing about its use is kept.
    let for_you = blocks.for_you_at(stamp).map(|(block, end)| {
        let open = s.config.for_you.iter().find(|f| f.key() == block.key).map(|f| f.open.clone()).unwrap_or_default();
        json!({ "words": block.name, "until": instant(end), "event": sioul_core::for_you::is_event(block), "open": open })
    });
    if for_you.is_some() {
        lines.push("This time is the person's own: do not remind them of what it is for, and do not ask whether it was used.".into());
    }
    let mut data = json!({
        "time": mode.time.id(), "kind": kind, "reason": serde_json::to_value(&mode.reason).unwrap_or(Value::Null), "quiet": mode.quiet,
        "until": mode.until.as_ref().map(|z| instant(z.timestamp().as_second())), "until_said": until, "line": line,
        "back": mode.back.as_ref().map(|z| instant(z.timestamp().as_second())),
        "dnd": dnd_json(&dnd),
        // The meal going on (its key, for `meal_now`), and whether the person started it now.
        "meal": eating.map(|meal| json!({ "key": meal.key, "since": instant(meal.at), "until": instant(meal.end), "started_now": meal.taken })),
        // The time for you going on: its words, until when, whether it is an event that counts as one, what its words open.
        "for_you": for_you,
        "reaches": reach,
    });
    // Every state the card can set, read here (the standing rule of 12 December 2026).
    data["card"] = card;
    // Where the person is, never a position: null while it is kept from agents, or with no place declared.
    data["where"] = at;
    Ok(Answer { text: rows(&lines), data })
}

/// Unix seconds as the person's local time, "2026-10-05T09:00".
fn local_time(seconds: i64) -> String {
    jiff::Timestamp::from_second(seconds).map(|t| t.to_zoned(sioul_core::zone::current()).strftime("%Y-%m-%dT%H:%M").to_string()).unwrap_or_default()
}
