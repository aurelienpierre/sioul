// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A project on one page: everything dated in it on one line of
//! time (tasks asked and done, events, mail, notes changed, time noted,
//! invoices), what is coming first, then what happened, newest first. Mail
//! belongs to it by its routes or by a link; the rest by its project (REFID) or
//! a link.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::i18n::Translator;
use crate::notes;
use crate::plan::Plan;
use crate::projects::Project;
use crate::tasks::Task;
use crate::invoice::Invoice;
use crate::links::{self, Kind, Loaded};
use crate::mailindex::{MailIndex, Threads};
use crate::porch::{Admission, Gate};
use crate::tasks::Status;
use crate::timereport::{Entry, duration};
use jiff::Timestamp;
#[cfg(test)]
use jiff::tz::TimeZone;
use serde::Serialize;
use std::collections::BTreeMap;

/// One thing on the project's line of time.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Moment {
    pub when: i64,
    /// "Monday 5 October", in words.
    pub date: String,
    /// "task", "event", "mail", "note", "time", "invoice".
    pub kind: String,
    pub title: String,
    /// "Done", "Date asked", "From Jane", "2 h 30 noted"…
    pub detail: String,
    /// What opens it: its address, for the window's `openThing`.
    pub uri: String,
    pub key: String,
    /// Still to come.
    pub coming: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct InvoiceRow {
    pub number: String,
    pub date: String,
    pub total: String,
    /// Settled: paid, or credited.
    pub paid: bool,
    /// "invoice", "credit-note", "deposit".
    pub kind: String,
    /// "issued", "sent", "partly-paid", "paid", "credited", "credit-note".
    pub status: String,
    /// A credit note's words: what it credits, what it has to pay back; empty for an invoice.
    pub note: String,
    /// A credit note with money to pay back, or paid back: its box says "Paid back".
    pub pay_back: bool,
}

/// A project's page.
#[derive(Debug, Clone, Serialize)]
pub struct ProjectView {
    pub id: String,
    pub title: String,
    /// Work for a client, its time billable (`Project::is_for_client`).
    pub for_client: bool,
    /// Its `status` as written.
    pub status: String,
    /// Where it stands (`Project::state`): "open", "waiting", "closed", "archived".
    pub state: String,
    pub client: String,
    pub rate: f64,
    pub budget: String,
    /// What its form's switches show (`projects::form_area`), in the files'
    /// words ("admin+leisure"; an older "personal" read so, all three beside a
    /// client); "" when unsaid.
    pub area: String,
    /// Open to AI agents (`Project::ai`).
    pub ai: bool,
    /// Said by hand, as written (its form and agents change them): what
    /// should be true when it is done, what it waits for, the day to look
    /// again, its main note or file (`Project::outcome`, `waiting_for`,
    /// `look_again`, `record`); "" unsaid.
    pub outcome: String,
    pub waiting_for: String,
    pub look_again: String,
    pub record: String,
    /// Who helps with it, a card's address, and what the page made for them
    /// holds (`Project::helper`, `Project::dossier_parts`); "" unsaid.
    pub helper: String,
    pub dossier_parts: String,
    /// Its other files, as its record names them (`Project::files`).
    pub files: Vec<String>,
    pub open_tasks: usize,
    pub done_tasks: usize,
    /// All the time noted, and what is left to bill.
    pub time: String,
    pub unbilled: String,
    pub unbilled_amount: String,
    pub moments: Vec<Moment>,
    pub invoices: Vec<InvoiceRow>,
    /// Its letters, papers, drafts and contracts, by the ties Sioul knows
    /// (`papers_of`); empty until `gather` is given the tie index's world.
    pub papers: Vec<Named>,
    /// The supplies its models of task, its open tasks and its ties name, and
    /// those whose tasks to resupply come to it (`supplies_of`, by `gather`).
    pub supplies: Vec<Named>,
    /// Where things stand, at the top of its page (`standing`).
    pub standing: Standing,
}

/// A thing "Where things stand" names: what it is, what it says, what opens it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Named {
    pub title: String,
    /// "Waits for “Send the form”.", "Date asked", "Not found on this device."…
    pub detail: String,
    /// Its day in words, for a date ("Tuesday 20 January"); "" for none.
    pub date: String,
    /// When, Unix seconds, for a date; 0 for none.
    pub when: i64,
    /// What it is, for the window's `openThing`: "task", "event", "note";
    /// "file" or "folder" (opened by the system, by `key`); "missing" for a
    /// file not found on this device; "" for words said by hand.
    pub kind: String,
    /// Its address, "" for none.
    pub uri: String,
    /// Its file, its whole path.
    pub key: String,
    /// The address of what its `detail` names (the task a step waits for),
    /// "" for none: an agent that may not see it is not told its name.
    pub about: String,
}

/// Where a project stands, made each time from what is there (B48,
/// 3 December 2026: "help resume a matter"): nothing in it is kept apart,
/// nothing to keep up to date but the few words said by hand (`outcome`,
/// `waiting_for`, `look_again`, `record`). No percentage, no score.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Standing {
    /// What should be true when it is done, as its record says; "" unsaid.
    pub outcome: String,
    /// The one next step: the first of its tasks the plan offers now
    /// (`Plan::ready`, in its order); none when none is free to start.
    pub next: Option<Named>,
    /// One thing it waits for: the first of its tasks, in the plan's order,
    /// that waits on another task (not merely on the next step), a day, its
    /// appointment's date, or a task that waits for it; else what was said
    /// by hand (`waiting_for`, `look_again`).
    pub blocker: Option<Named>,
    /// It waits: said so (`State::Waiting`), or it has open tasks and none
    /// is free to start, one at least waiting (`waits_now`).
    pub waiting: bool,
    /// What it waits for, said by hand; "" unsaid.
    pub waiting_for: String,
    /// The day to look at it again, "2026-12-20"; "" for none.
    pub look_again: String,
    /// The day to look again has come: today, or before.
    pub look_now: bool,
    /// The next date set from outside: the nearest date asked of one of its
    /// open tasks (today included), or the nearest of its events to come.
    pub next_date: Option<Named>,
    /// Its main note or file (`Project::record`), found or not.
    pub record: Option<Named>,
    /// Its other notes and files: those its record names (`files`), then the
    /// notes tied to it, its main one left out.
    pub others: Vec<Named>,
}

/// Every project, for the list: current ones first (open and waiting), then
/// the closed, then the archived; those for a client first.
#[derive(Debug, Clone, Serialize)]
pub struct ProjectRow {
    pub id: String,
    pub title: String,
    /// Work for a client, its time billable.
    pub for_client: bool,
    /// Its `status` as written.
    pub status: String,
    /// Where it stands (`Project::state`): "open", "waiting", "closed", "archived".
    pub state: String,
    pub client: String,
    pub open_tasks: usize,
    pub unbilled: String,
    /// What it is for, in the files' words ("work", "admin+leisure"):
    /// `Project::area_of`, what its record says; "" when it says none. The
    /// Projects page's filter lists it while one of them is ticked, and a
    /// project that says none only when every area is (docs/areas.md;
    /// issue #5: never inferred from its client nor its tasks). Until 0.0.11,
    /// `personal`.
    pub area: String,
    /// Open to AI agents (`Project::ai`).
    pub ai: bool,
    /// It waits: said so, or its open tasks all wait (`waits_now`).
    pub waiting: bool,
    /// The day to look at it again has come (`Project::look_again`).
    pub look_now: bool,
    /// When it was made and last changed (`Project::created`, `changed`), as
    /// written; "" when its record says none: the list's « Par création » and
    /// « Par modification » put those last.
    pub created: String,
    pub changed: String,
}

/// Every project, for the list, each with what its record says it is for
/// (`Project::area_of`), and whether it waits as `plan` says its tasks wait
/// (none: as its state says).
pub fn rows(loaded: &Loaded, entries: &[Entry], projects: &[Project], plan: Option<&Plan>) -> Vec<ProjectRow> {
    let today = crate::zone::now().date();
    let mut out: Vec<ProjectRow> = projects
        .iter()
        .map(|c| {
            let unbilled: u32 = entries.iter().filter(|e| e.project == c.id && e.billable && e.invoice.is_empty()).map(|e| e.minutes).sum();
            ProjectRow {
                id: c.id.clone(),
                title: c.title.clone(),
                for_client: c.is_for_client(),
                status: c.status.clone().unwrap_or_default(),
                state: c.state().id().to_string(),
                client: c.client.clone().unwrap_or_default(),
                open_tasks: loaded.tasks.iter().filter(|t| t.status.is_open() && t.projects.iter().any(|x| x == &c.id)).count(),
                unbilled: if unbilled > 0 { duration(unbilled) } else { String::new() },
                area: c.area_of().map(crate::areas::Area::id).unwrap_or_default(),
                ai: c.ai,
                waiting: waits_now(c, loaded.tasks.iter().filter(|t| t.status.is_open() && t.projects.iter().any(|x| x == &c.id)), plan),
                look_now: c.is_current() && c.look_again_on().is_some_and(|day| day <= today),
                created: c.created.clone().unwrap_or_default(),
                changed: c.changed.clone().unwrap_or_default(),
            }
        })
        .collect();
    let order = |state: &str| match crate::projects::State::parse(state).unwrap_or(crate::projects::State::Closed) {
        crate::projects::State::Open | crate::projects::State::Waiting => 0,
        crate::projects::State::Closed => 1,
        crate::projects::State::Archived => 2,
    };
    out.sort_by_key(|r| (order(&r.state), !r.for_client, r.title.to_lowercase()));
    out
}

/// What a message is to projects (`porch::Admission`), read once per
/// message (by `Gate`), for every project that asks.
pub type Admissions = BTreeMap<String, Option<Admission>>;

/// The mail a project takes, as its page shows it and agents' consent reads
/// it (`consent::Consent::of`): by its routes on the sender and the subject,
/// by a tie (`tied`: the messages' addresses, `by_hand` those you tied
/// yourself), then the rest of their conversations (`threads`). With `gate`,
/// each as the Porch takes it: never what it sets aside, nor by its sender's
/// address or domain when nothing authenticates it; what you tied by hand,
/// as you tied it; conversations followed through the messages of their own
/// people only (`ProjectStore::in_conversation`): a proven sender among those
/// who wrote or received a proven message taken, your own addresses, a
/// sender the routes name; a tie counts only for a Message-ID this device's
/// copies show from one sender (`Gate::contested`). Without, every message
/// as it stands. Each message's id, and whether its sender is proven
/// (always, without a gate).
pub fn mail_of(mail: &MailIndex, threads: &Threads<'_>, project: &Project, tied: &std::collections::BTreeSet<String>, by_hand: &std::collections::BTreeSet<String>, gate: Option<&Gate>, admissions: &mut Admissions) -> Vec<(String, bool)> {
    let mut admit = |id: &str, path: &std::path::Path| match gate {
        Some(gate) => admissions.entry(id.to_string()).or_insert_with(|| gate.admission_of_file(path)).clone(),
        None => Some(Admission::Admitted),
    };
    let mut seeds: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    // The seeds whose people a conversation follows: proven, their id one sender's.
    let mut proven_seeds: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for (id, message) in mail.iter() {
        let uri = links::mail_uri(id);
        let hand = by_hand.contains(&uri);
        let routed = |address: &str| project.routes.iter().any(|r| r.takes_header(address, &message.subject));
        if !(hand || tied.contains(&uri) || routed(&message.address)) {
            continue;
        }
        // A tie counts for an id this device's copies show from one sender alone (`Gate::contested`).
        let one_sender = !(hand || tied.contains(&uri)) || !gate.is_some_and(|gate| gate.contested(id));
        let is_tied = tied.contains(&uri) && one_sender;
        let admission = admit(id, &message.path);
        let taken = hand
            || ((is_tied || routed(&message.address))
                && match admission {
                    Some(Admission::Admitted) => true,
                    // Nothing proves its sender: a tie, or a route that names no sender.
                    Some(Admission::Unproven) => is_tied || routed(""),
                    _ => false,
                });
        if taken {
            seeds.insert(id.clone());
            if admission == Some(Admission::Admitted) && one_sender {
                proven_seeds.insert(id.clone());
            }
        }
    }
    // Who belongs to these conversations: read from the proven messages taken (their headers), when one is reached.
    let mut people: Option<std::collections::BTreeSet<String>> = None;
    let mut belongs = |gate: &Gate, address: &str| {
        let people = people.get_or_insert_with(|| {
            let mut out: std::collections::BTreeSet<String> = gate.own_addresses().iter().map(|a| a.trim().to_ascii_lowercase()).collect();
            for id in &proven_seeds {
                let Some(message) = mail.get(id) else { continue };
                out.insert(message.address.clone());
                out.extend(crate::mailcache::headers_of(&message.path).map(|raw| crate::projects::people_in(&raw)).unwrap_or_default());
            }
            out
        });
        let address = address.trim().to_ascii_lowercase();
        !address.is_empty() && (people.contains(&address) || project.routes.iter().any(|r| r.names_sender(&address)))
    };
    let shown = threads.through(&seeds, |id, message| {
        by_hand.contains(&links::mail_uri(id))
            || match gate {
                Some(gate) => admit(id, &message.path) == Some(Admission::Admitted) && belongs(gate, &message.address),
                None => true,
            }
    });
    shown
        .into_iter()
        .map(|id| {
            let proven = mail.get(&id).is_some_and(|message| admit(&id, &message.path) == Some(Admission::Admitted));
            (id, proven)
        })
        .collect()
}

/// The messages you tied to a project yourself (`links.toml`, any tie but
/// the "project" ones Sioul makes as mail arrives), by their address.
fn tied_by_hand(loaded: &Loaded, world: &links::World<'_>, project: &str) -> std::collections::BTreeSet<String> {
    loaded
        .local
        .links
        .iter()
        .filter(|edge| !matches!(edge.how.as_str(), "project" | "case"))
        .filter_map(|edge| {
            let (from, to) = (world.canonical(&edge.from), world.canonical(&edge.to));
            if from == project { Some(to) } else if to == project { Some(from) } else { None }
        })
        .filter(|uri| links::kind_of(uri) == Kind::Mail)
        .collect()
}

/// One project's page, `now` in Unix seconds. Its mail is what `gate`, the
/// Porch's checks, lets a project take. `currency`: what its client is billed
/// in (`invoice::life::client_currency`), in which its time left to bill is
/// said, as its rate is.
#[allow(clippy::too_many_arguments)]
pub fn view(loaded: &Loaded, project: &Project, entries: &[Entry], invoices: &[Invoice], default_rate: f64, currency: &str, now: i64, tr: &Translator, gate: &Gate, plan: Option<&Plan>) -> ProjectView {
    let zone = crate::zone::current();
    let words = |when: i64| Timestamp::from_second(when).map(|t| tr.day(t.to_zoned(zone.clone()).date())).unwrap_or_default();
    let mut moments: Vec<Moment> = Vec::new();
    let mut push = |when: i64, kind: &str, title: String, detail: String, uri: String, key: String| {
        if when > 0 {
            moments.push(Moment { when, date: words(when), kind: kind.into(), title, detail, uri, key, coming: when > now });
        }
    };
    let me = links::project_uri(&project.id);
    let world = loaded.world();
    let tied: Vec<links::Related> = world.related(&me);
    let in_project = |uri: &str| tied.iter().any(|r| r.uri == uri);
    // Tasks: when asked, when done.
    let (mut open, mut done) = (0, 0);
    for task in &loaded.tasks {
        if !task.projects.iter().any(|c| c == &project.id) && !in_project(&links::task_uri(&task.uid)) {
            continue;
        }
        let uri = links::task_uri(&task.uid);
        if task.status.is_open() {
            open += 1;
        } else if task.status == Status::Completed {
            done += 1;
        }
        if let Some(at) = task.completed {
            push(at, "task", task.title.clone(), tr.text("project-done", None), uri.clone(), task.key.clone());
        }
        if task.status.is_open()
            && let Some(due) = task.due_date().and_then(|d| d.to_zoned(zone.clone()).ok())
        {
            push(due.timestamp().as_second(), "task", task.title.clone(), tr.text("project-asked", None), uri, task.key.clone());
        }
    }
    // Events.
    for event in loaded.events.iter().filter(|e| e.projects.iter().any(|c| c == &project.id) || in_project(&links::event_uri(&e.uid))) {
        push(event.start, "event", event.summary.clone(), String::new(), links::event_uri(&event.uid), event.key.clone());
    }
    // Mail: by its routes, or tied to the project; then the rest of their
    // conversations. Each as the Porch takes it (`porch::Admission`, read by
    // `gate`): never what it sets aside, nor by its sender's address or domain
    // when nothing authenticates it; what you tied by hand, as you tied it.
    let by_hand = tied_by_hand(loaded, &world, &me);
    let tied_mail: std::collections::BTreeSet<String> = tied.iter().filter(|r| r.kind == Kind::Mail).map(|r| r.uri.clone()).collect();
    // Each subject shown without a filter's tags before it (`subject::shown`).
    let looked = crate::words::current();
    for (id, proven) in mail_of(&loaded.mail, &loaded.mail.threads(), project, &tied_mail, &by_hand, Some(gate), &mut Admissions::new()) {
        let Some(mail) = loaded.mail.get(&id) else { continue };
        let mut args = crate::i18n::args();
        args.set("sender", mail.from.clone());
        // A sender nothing proves is said so, as the Porch says it.
        let detail = tr.text(if proven { "project-from" } else { "project-from-unproven" }, Some(&args));
        let subject = crate::subject::shown(&looked, &mail.subject);
        push(mail.date, "mail", if subject.trim().is_empty() { tr.text("mail-no-subject", None) } else { subject.to_string() }, detail, links::mail_uri(&id), mail.path.display().to_string());
    }
    // Notes: those of the project's record, or tied to it.
    if let Some(vault) = loaded.vault.as_deref() {
        for note in vault.notes.iter().filter(|n| project.files.iter().chain(project.record.iter()).any(|f| f == &n.path) || in_project(&n.uri())) {
            push(note.modified, "note", note.title.clone(), tr.text("project-note-changed", None), note.uri(), vault.root.join(&note.path).display().to_string());
        }
    }
    // Time: a line a day.
    let mut by_day: BTreeMap<jiff::civil::Date, (i64, u32)> = BTreeMap::new();
    for entry in entries.iter().filter(|e| e.project == project.id) {
        let day = by_day.entry(entry.day).or_insert((entry.start, 0));
        day.0 = day.0.max(entry.start);
        day.1 += entry.minutes;
    }
    for (_, (when, minutes)) in by_day {
        let mut args = crate::i18n::args();
        args.set("time", duration(minutes));
        push(when, "time", tr.text("project-time-noted", Some(&args)), String::new(), String::new(), String::new());
    }
    // Invoices.
    for invoice in invoices.iter().filter(|i| i.project == project.id) {
        let at = invoice.date.parse::<jiff::civil::Date>().ok().and_then(|d| d.to_zoned(zone.clone()).ok()).map_or(0, |z| z.timestamp().as_second());
        let mut args = crate::i18n::args();
        args.set("number", invoice.number.clone());
        // A credit note is named so: "Invoice 2026-006" with its amount read as money expected.
        let words = match invoice.kind {
            crate::invoice::Kind::CreditNote => "project-credit-note",
            crate::invoice::Kind::Deposit => "project-deposit",
            crate::invoice::Kind::Invoice => "project-invoice",
        };
        push(at, "invoice", tr.text(words, Some(&args)), tr.money_in(invoice.total(), &invoice.currency), String::new(), invoice.number.clone());
    }
    // Where things stand: from its tasks, events, record and the plan.
    let standing = standing(loaded, project, &tied, plan, now, tr);
    // What is coming, the nearest first; then what happened, the newest first.
    moments.sort_by_key(|m| if m.coming { (0, m.when) } else { (1, -m.when) });
    moments.truncate(300);
    let all: u32 = entries.iter().filter(|e| e.project == project.id).map(|e| e.minutes).sum();
    let unbilled: u32 = entries.iter().filter(|e| e.project == project.id && e.billable && e.invoice.is_empty()).map(|e| e.minutes).sum();
    let rate = project.rate.unwrap_or(default_rate);
    ProjectView {
        id: project.id.clone(),
        title: project.title.clone(),
        for_client: project.is_for_client(),
        status: project.status.clone().unwrap_or_default(),
        state: project.state().id().to_string(),
        client: project.client.clone().unwrap_or_default(),
        rate,
        budget: project.budget.clone().unwrap_or_default(),
        area: crate::projects::area_words(project.area.as_deref()),
        ai: project.ai,
        outcome: project.outcome.clone().unwrap_or_default(),
        waiting_for: project.waiting_for.clone().unwrap_or_default(),
        look_again: project.look_again.clone().unwrap_or_default(),
        record: project.record.clone().unwrap_or_default(),
        helper: project.helper.clone().unwrap_or_default(),
        dossier_parts: project.dossier_parts.clone().unwrap_or_default(),
        files: project.files.clone(),
        open_tasks: open,
        done_tasks: done,
        time: if all > 0 { duration(all) } else { String::new() },
        unbilled: if unbilled > 0 { duration(unbilled) } else { String::new() },
        // Line by line, as the invoice made of it rounds them (the review of phase 3, F18).
        // In its client's currency (euros said for francs before).
        unbilled_amount: if unbilled > 0 && rate > 0.0 { tr.money_in(crate::money::Money(crate::invoice::life::time_amount(entries, project, (rate * 100.0).round() as i64)), currency) } else { String::new() },
        moments,
        invoices: invoices
            .iter()
            .filter(|i| i.project == project.id)
            .rev()
            .map(|i| {
                let status = i.status(invoices);
                let note = match &i.corrects {
                    Some(cited) if i.kind == crate::invoice::Kind::CreditNote => {
                        let mut args = crate::i18n::args();
                        args.set("number", cited.number.clone());
                        let credits = tr.text("invoice-credits", Some(&args));
                        let back = i.to_pay_back(invoices);
                        if back > 0 {
                            let mut args = crate::i18n::args();
                            args.set("amount", tr.money_in(crate::money::Money(back), &i.currency));
                            format!("{credits} · {}", tr.text("invoice-to-pay-back", Some(&args)))
                        } else {
                            credits
                        }
                    }
                    _ => String::new(),
                };
                // A credit note's box: "Paid back", while it has money to pay back or paid some.
                let pay_back = i.kind == crate::invoice::Kind::CreditNote && i.pay_back_share(invoices) > 0;
                let paid = if i.kind == crate::invoice::Kind::CreditNote { pay_back && status == crate::invoice::Status::CreditNote } else { status.settled() };
                InvoiceRow { number: i.number.clone(), date: i.date.clone(), total: tr.money_in(i.total(), &i.currency), paid, kind: i.kind.id().into(), status: status.id().into(), note, pay_back }
            })
            .collect(),
        papers: Vec::new(),
        supplies: Vec::new(),
        standing,
    }
}

/// The supplies as they stand, for a project's page: the list, the latest
/// word of each movement, and whose stock the person keeps.
#[derive(Debug, Clone, Default)]
pub struct Stock {
    pub list: crate::supplies::List,
    pub latest: BTreeMap<String, crate::supplies::Move>,
    pub stocks: crate::supplies::Stocks,
}

impl Stock {
    /// Read under `root` (the lists' folder), `device` this one's own file of
    /// movements; a list that does not read holds none (its page says why).
    pub fn read(root: &std::path::Path, device: &str, stocks: crate::supplies::Stocks) -> Stock {
        let latest = crate::supplies::latest(&crate::supplies::read_moves(root, device).lines);
        Stock { list: crate::supplies::List::load(root).unwrap_or_default(), latest, stocks }
    }
}

/// What a project's page lists beside its line of time (B18, TODO 33): its
/// papers and its supplies, from the ties `world` knows (the tie index's
/// world, `ties::Built::world`: the one that reads the ties the letters, the
/// papers and the contracts hold) and the supplies as they stand.
pub fn gather(page: &mut ProjectView, loaded: &Loaded, project: &Project, world: &links::World<'_>, stock: &Stock, tr: &Translator) {
    let tied = world.related(&links::project_uri(&project.id));
    page.papers = papers_of(&tied, tr);
    page.supplies = supplies_of(loaded, project, &tied, stock, tr);
}

/// Of the things tied to a project, its letters, papers, drafts and
/// contracts, the newest first, those with no date last: a flat list, each
/// saying what it is.
pub(crate) fn papers_of(tied: &[links::Related], tr: &Translator) -> Vec<Named> {
    let zone = crate::zone::current();
    let mut out: Vec<Named> = tied
        .iter()
        .filter_map(|r| {
            let (kind, word) = match r.kind {
                Kind::Letter => ("letter", "chain-kind-letter"),
                Kind::Paper => ("paper", "chain-kind-paper"),
                Kind::Draft => ("draft", "chain-kind-draft"),
                Kind::Contract => ("contract", "chain-kind-contract"),
                _ => return None,
            };
            let day = r.when.and_then(|when| Timestamp::from_second(when).ok()).map(|t| tr.day(t.to_zoned(zone.clone()).date())).unwrap_or_default();
            let word = tr.text(word, None);
            let title = if r.title.trim().is_empty() { word.clone() } else { r.title.clone() };
            let detail = [word, r.detail.trim().to_string()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
            Some(Named { title, detail, date: day, when: r.when.unwrap_or_default(), kind: kind.into(), uri: r.uri.clone(), key: r.key.clone(), about: String::new() })
        })
        .collect();
    out.sort_by(|a, b| b.when.cmp(&a.when).then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())));
    out
}

/// The supplies a project uses, by name, each with how many are left: those
/// of its models of task (what its routes make uses them) and of its open
/// tasks, those tied to it, and those whose tasks to resupply come to it. One
/// archived is left out, as in the Supplies page's lists.
fn supplies_of(loaded: &Loaded, project: &Project, tied: &[links::Related], stock: &Stock, tr: &Translator) -> Vec<Named> {
    let of_models = project.models.iter().flat_map(|m| &m.supplies);
    let of_tasks = loaded.tasks.iter().filter(|t| t.status.is_open() && (t.projects.iter().any(|p| p == &project.id) || tied.iter().any(|r| r.uri == links::task_uri(&t.uid)))).flat_map(|t| &t.supplies);
    let used: std::collections::BTreeSet<&str> = of_models.chain(of_tasks).map(|u| u.id.as_str()).collect();
    let planned = crate::supplies::planned(&loaded.tasks, &stock.stocks);
    let mut out: Vec<Named> = stock
        .list
        .supplies
        .iter()
        .filter(|s| !s.archived && (used.contains(s.id.as_str()) || s.project == project.id || tied.iter().any(|r| r.uri == links::supply_uri(&s.id))))
        .map(|supply| {
            let stands = crate::supplies::standing(supply, &stock.latest, &planned);
            let mut detail = if stands.none_left {
                tr.text("supplies-none-left", None)
            } else {
                let mut args = crate::i18n::args();
                args.set("quantity", crate::supplies::amount(stands.free, &supply.unit, tr));
                tr.text("supplies-left", Some(&args))
            };
            if stands.low {
                detail = format!("{detail} · {}", tr.text("supplies-low", None));
            }
            Named { title: supply.name_shown().to_string(), detail, kind: "supply".into(), uri: links::supply_uri(&supply.id), key: supply.id.clone(), ..Named::default() }
        })
        .collect();
    out.sort_by_key(|s| s.title.to_lowercase());
    out
}

/// It waits: said so (`State::Waiting`), or, open, it has open tasks
/// (`open`) and none of them is free to start in `plan` while one at least
/// waits (on another task, a day, its appointment). A task kept for later
/// ("someday"), which waits for nothing, makes it wait for nothing either.
pub fn waits_now<'t>(project: &Project, open: impl Iterator<Item = &'t Task>, plan: Option<&Plan>) -> bool {
    if project.state() == crate::projects::State::Waiting {
        return true;
    }
    let (Some(plan), true) = (plan, project.state() == crate::projects::State::Open) else { return false };
    let mut waits = false;
    for task in open {
        if plan.ready.iter().any(|uid| uid == &task.uid) {
            return false;
        }
        waits |= plan.items.get(&task.uid).is_some_and(|item| item.column == crate::plan::Column::Waiting || item.in_loop);
    }
    waits
}

/// Where a project stands (`Standing`): its tasks (by their project or a
/// tie, `tied`) as `plan` orders them, its events, its record.
pub fn standing(loaded: &Loaded, project: &Project, tied: &[links::Related], plan: Option<&Plan>, now: i64, tr: &Translator) -> Standing {
    let zone = crate::zone::current();
    let today = Timestamp::from_second(now).map_or_else(|_| crate::zone::now().date(), |t| t.to_zoned(zone.clone()).date());
    let in_project = |uri: &str| tied.iter().any(|r| r.uri == uri);
    let mine: Vec<&Task> = loaded.tasks.iter().filter(|t| t.status.is_open() && (t.projects.iter().any(|c| c == &project.id) || in_project(&links::task_uri(&t.uid)))).collect();
    let task_named = |task: &Task, detail: String| Named { title: task.title.clone(), detail, kind: "task".into(), uri: links::task_uri(&task.uid), key: task.key.clone(), ..Named::default() };
    let find = |uid: &str| mine.iter().copied().find(|t| t.uid == uid);
    // The one next step: the first of its tasks the plan offers now.
    let next_task = plan.and_then(|plan| plan.ready.iter().find_map(|uid| find(uid.as_str())));
    let next = next_task.map(|task| task_named(task, String::new()));
    // One thing it waits for: the first of its tasks, in the plan's order, that waits on
    // something else than the next step.
    let title_of = |uid: &str| loaded.tasks.iter().find(|t| t.uid == uid).map(|t| t.title.clone()).unwrap_or_default();
    let blocker = plan.and_then(|plan| {
        plan.order.iter().find_map(|uid| {
            let task = find(uid.as_str())?;
            let item = plan.items.get(uid)?;
            if item.optional {
                return None;
            }
            let mut args = crate::i18n::args();
            let mut about = String::new();
            let detail = if item.in_loop {
                tr.text("project-blocker-loop", None)
            } else if let Some(other) = item.waits_for.iter().find(|w| next_task.is_none_or(|n| &n.uid != *w)) {
                args.set("task", title_of(other.as_str()));
                about = links::task_uri(other);
                tr.text("project-blocker-task", Some(&args))
            } else if !item.waits_for.is_empty() {
                // It waits for the next step alone: the next step says it.
                return None;
            } else if item.parked {
                tr.text("project-blocker-appointment", None)
            } else if let Some(day) = item.not_before.filter(|d| *d > today) {
                args.set("day", tr.day(day));
                tr.text("project-blocker-until", Some(&args))
            } else {
                return None;
            };
            Some(Named { about, ..task_named(task, detail) })
        })
    });
    // Said by hand: what it waits for, and the day to look at it again.
    let look_again_on = project.look_again_on();
    let look_now = look_again_on.is_some_and(|day| day <= today);
    let look_words = look_again_on.map(|day| {
        if look_now {
            tr.text("project-look-now", None)
        } else {
            let mut args = crate::i18n::args();
            args.set("day", tr.day(day));
            tr.text("project-look-again", Some(&args))
        }
    });
    let waiting_for = project.waiting_for.clone().unwrap_or_default();
    let said = (!waiting_for.is_empty() || look_words.is_some()).then(|| Named {
        title: if waiting_for.is_empty() { tr.text("project-waiting-said", None) } else { waiting_for.clone() },
        detail: look_words.clone().unwrap_or_default(),
        date: look_again_on.map(|day| tr.day(day)).unwrap_or_default(),
        ..Named::default()
    });
    // The next date set from outside: a date asked of one of its open tasks, today on; one of its events to come.
    let mut dates: Vec<Named> = Vec::new();
    for task in mine.iter().copied() {
        if let Some(due) = task.due_date().filter(|d| *d >= today) {
            let when = due.to_zoned(zone.clone()).map_or(0, |z| z.timestamp().as_second());
            dates.push(Named { date: tr.day(due), when, ..task_named(task, tr.text("project-asked", None)) });
        }
    }
    for event in loaded.events.iter().filter(|e| !e.cancelled && e.start > now && (e.projects.iter().any(|c| c == &project.id) || in_project(&links::event_uri(&e.uid)))) {
        let day = Timestamp::from_second(event.start).map(|t| tr.day(t.to_zoned(zone.clone()).date())).unwrap_or_default();
        dates.push(Named { title: event.summary.clone(), date: day, when: event.start, kind: "event".into(), uri: links::event_uri(&event.uid), key: event.key.clone(), ..Named::default() });
    }
    let next_date = dates.into_iter().min_by_key(|d| d.when);
    // Its record, then its other files and the notes tied to it.
    let vault = loaded.vault.as_deref();
    let record = project.record.as_deref().map(|path| file_named(vault, path, tr));
    let mut others: Vec<Named> = project.files.iter().map(|path| file_named(vault, path, tr)).collect();
    if let Some(vault) = vault {
        others.extend(tied.iter().filter(|r| r.kind == Kind::Note).filter_map(|r| notes::path_of(&r.uri)).map(|path| file_named(Some(vault), &path, tr)));
    }
    let mut seen: Vec<String> = record.iter().map(|r| r.key.clone()).collect();
    others.retain(|o| {
        let fresh = !seen.contains(&o.key);
        seen.push(o.key.clone());
        fresh
    });
    others.truncate(30);
    Standing {
        outcome: project.outcome.clone().unwrap_or_default(),
        next,
        blocker: blocker.or(said),
        waiting: waits_now(project, mine.iter().copied(), plan),
        waiting_for,
        look_again: look_again_on.map(|day| day.to_string()).unwrap_or_default(),
        look_now,
        next_date,
        record,
        others,
    }
}

/// A file a project names (its record, its files): a note of the notes
/// folder, opened as a note; another file or a folder there or on this
/// device, opened by the system; one not found here, said so.
fn file_named(vault: Option<&notes::Vault>, path: &str, tr: &Translator) -> Named {
    let path = path.trim();
    let given = std::path::Path::new(path);
    // Its place in the notes folder, when it is in it: as written, or a whole path under its root.
    let inside: Option<String> = match vault {
        Some(vault) if crate::projects::names_its_own_place(path) => given.strip_prefix(&vault.root).ok().map(|rest| rest.to_string_lossy().replace('\\', "/")),
        Some(_) => Some(path.trim_start_matches("./").to_string()),
        None => None,
    };
    let whole = match (vault, &inside) {
        (Some(vault), Some(rest)) => vault.root.join(rest.trim_end_matches('/')),
        _ => given.to_path_buf(),
    };
    let name = path.trim_end_matches('/').rsplit(['/', '\\']).next().unwrap_or(path).to_string();
    if let (Some(vault), Some(rest)) = (vault, &inside)
        && let Some(note) = vault.notes.iter().find(|n| n.path == rest.trim_end_matches('/'))
    {
        return Named { title: note.title.clone(), kind: "note".into(), uri: note.uri(), key: whole.display().to_string(), ..Named::default() };
    }
    let key = whole.display().to_string();
    if !crate::projects::names_its_own_place(path) && vault.is_none() {
        return Named { title: name, detail: tr.text("project-record-missing", None), kind: "missing".into(), key: path.to_string(), ..Named::default() };
    }
    if whole.present_dir() {
        Named { title: name, kind: "folder".into(), key, ..Named::default() }
    } else if whole.present() {
        Named { title: name, kind: "file".into(), key, ..Named::default() }
    } else {
        Named { title: name, detail: tr.text("project-record-missing", None), kind: "missing".into(), key, ..Named::default() }
    }
}

/// The kind of a moment, as `links::Kind` names it, for the window's icons.
pub fn kind_icon(kind: &str) -> Kind {
    match kind {
        "task" => Kind::Task,
        "event" => Kind::Event,
        "mail" => Kind::Mail,
        "note" => Kind::Note,
        _ => Kind::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Priority, Source};
    use crate::links::{Edge, LocalLinks};
    use crate::mailindex::MailIndex;
    use crate::porch::{SenderList, Senders};
    use crate::projects::{ProjectStore, Route};
    use crate::tasks::Task;
    use std::path::PathBuf;

    /// Your provider, whose results the checks trust.
    const PROVIDER: &str = "mx.provider.example";

    /// A message as stored: its provider's results (none when ""), the ids it cites.
    fn message(id: &str, from: &str, results: &str, subject: &str, date: i64, cites: &[&str]) -> (String, String) {
        let results = if results.is_empty() { String::new() } else { format!("Authentication-Results: {PROVIDER}; {results}\r\n") };
        let refs = if cites.is_empty() { String::new() } else { format!("References: {}\r\n", cites.iter().map(|c| format!("<{c}>")).collect::<Vec<_>>().join(" ")) };
        let date = Timestamp::from_second(date).unwrap().strftime("%a, %d %b %Y %H:%M:%S +0000");
        (id.to_string(), format!("{results}Message-ID: <{id}>\r\nFrom: {from}\r\nSubject: {subject}\r\nDate: {date}\r\n{refs}\r\nHello.\r\n"))
    }

    /// The messages in a Maildir of their own, indexed, and the Porch's checks
    /// over it: one account, `you@you.example.org`, its provider's results trusted.
    fn mailbox(name: &str, messages: &[(String, String)], projects: &[Project], senders: Senders, now: i64) -> (PathBuf, MailIndex, Gate) {
        let root = std::env::temp_dir().join(format!("sioul-projectview-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("cur")).unwrap();
        for (n, (_, raw)) in messages.iter().enumerate() {
            std::fs::write(root.join("cur").join(format!("{n}.U1-{n}.sioul{}2,S", crate::maildir::INFO)), raw).unwrap();
        }
        let index = MailIndex::build(std::slice::from_ref(&root));
        let source = Source { account: Some("home".into()), address: Some("you@you.example.org".into()), folder: root.clone(), trusted_ids: vec![PROVIDER.into()], priority: Priority::Average, shielded: false, words: crate::words::Words::builtin(), spam: None };
        let store = ProjectStore { root: root.clone(), notes: root.clone(), projects: projects.to_vec(), ties: Default::default(), people: Default::default() };
        let gate = Gate::new(vec![source], Some(store), SenderList::default(), senders, now);
        (root, index, gate)
    }

    /// A Message-ID tied to a project that this device holds from two
    /// senders ties nothing on the project's page: neither copy shows
    /// through the tie, nor brings its conversation in; tied by hand, it
    /// shows, and its people are still not followed. The same id from one
    /// sender shows with its conversation.
    #[test]
    fn a_tie_by_an_id_two_senders_show_brings_nothing() {
        use crate::projects::{MessageCopy, People};
        let now = 1_791_000_000;
        let lumen = Project { id: "lumen".into(), title: "Studio Lumen".into(), ..Project::default() };
        let pass = |domain: &str| format!("spf=pass smtp.mailfrom={domain}; dkim=pass header.d={domain}; dmarc=pass header.from={domain}");
        let quote = message("q1@lumen.example.net", "Jane <jane@lumen.example.net>", &pass("lumen.example.net"), "Quote", now - 3 * 86_400, &[]);
        let other = message("q1@lumen.example.net", "Mallory <mallory@else.example>", &pass("else.example"), "Quote", now - 3 * 86_400 + 60, &[]);
        let reply = message("r1@lumen.example.net", "Jane <jane@lumen.example.net>", &pass("lumen.example.net"), "Re: Quote", now - 2 * 86_400, &["q1@lumen.example.net"]);
        let copy = |from: &str| MessageCopy { from: from.into(), proven: true, people: vec![from.to_string(), "you@you.example.org".into()] };
        // A mailbox and its checks, the copies of each id as `people` gives them.
        let shown = |name: &str, messages: &[(String, String)], people: People, by_hand: &[&str]| -> Vec<String> {
            let root = std::env::temp_dir().join(format!("sioul-projectview-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("cur")).unwrap();
            for (n, (_, raw)) in messages.iter().enumerate() {
                std::fs::write(root.join("cur").join(format!("{n}.U1-{n}.sioul{}2,S", crate::maildir::INFO)), raw).unwrap();
            }
            let mail = MailIndex::build(std::slice::from_ref(&root));
            let source = Source { account: Some("home".into()), address: Some("you@you.example.org".into()), folder: root.clone(), trusted_ids: vec![PROVIDER.into()], priority: Priority::Average, shielded: false, words: crate::words::Words::builtin(), spam: None };
            let store = ProjectStore { root: root.clone(), notes: root.clone(), projects: vec![lumen.clone()], ties: Default::default(), people };
            let gate = Gate::new(vec![source], Some(store), SenderList::default(), Senders::default(), now);
            let tied: std::collections::BTreeSet<String> = [links::mail_uri("q1@lumen.example.net")].into();
            let by_hand: std::collections::BTreeSet<String> = by_hand.iter().map(|id| links::mail_uri(id)).collect();
            let out = mail_of(&mail, &mail.threads(), &lumen, &tied, &by_hand, Some(&gate), &mut Admissions::new()).into_iter().map(|(id, _)| id).collect();
            let _ = std::fs::remove_dir_all(&root);
            out
        };
        let two = || People::of_copies(move |id| if id == "q1@lumen.example.net" { vec![copy("mallory@else.example"), copy("jane@lumen.example.net")] } else { Vec::new() });
        let one = || People::of_copies(move |id| if id == "q1@lumen.example.net" { vec![copy("jane@lumen.example.net")] } else { Vec::new() });
        let both = [quote.clone(), other, reply.clone()];
        assert!(shown("contested", &both, two(), &[]).is_empty(), "no seed through a contested id, so no conversation either");
        assert_eq!(shown("contested-hand", &both, two(), &["q1@lumen.example.net"]), ["q1@lumen.example.net"], "tied by hand: it shows, its people not followed");
        let mut alone = shown("one-sender", &[quote, reply], one(), &[]);
        alone.sort();
        assert_eq!(alone, ["q1@lumen.example.net", "r1@lumen.example.net"], "one sender: the tie and its conversation");
    }

    #[test]
    fn a_project_on_one_line_of_time() {
        let now = 1_791_000_000;
        let lumen = Project {
            id: "lumen".into(),
            title: "Studio Lumen".into(),
            kind: Some("project".into()),
            rate: Some(60.0),
            routes: vec![Route { from_domains: vec!["lumen.example.net".into()], ..Route::default() }],
            ..Project::default()
        };
        let done = Task { uid: "d".into(), title: "Mock-ups".into(), status: Status::Completed, completed: Some(now - 86_400), projects: vec!["lumen".into()], ..Task::default() };
        let coming = Task { uid: "c".into(), title: "Deliver the site".into(), due: "2030-01-15".into(), projects: vec!["lumen".into()], ..Task::default() };
        let other = Task { uid: "o".into(), title: "Housing".into(), projects: vec!["housing".into()], ..Task::default() };
        let messages = [
            message("q@lumen.example.net", "Jane <jane@lumen.example.net>", "dkim=pass header.d=lumen.example.net; dmarc=pass header.from=lumen.example.net", "Quote", now - 3 * 86_400, &[]),
            message("x@else.example.org", "x@else.example.org", "", "Other", now - 86_400, &[]),
            // Your answer to the quote, from your own address: in its conversation, so in the project.
            message("a@you.example.org", "you@you.example.org", "", "Re: Quote", now - 2 * 86_400 - 3600, &["q@lumen.example.net"]),
        ];
        let (root, mail, gate) = mailbox("line", &messages, std::slice::from_ref(&lumen), Senders::default(), now);
        let loaded = Loaded { tasks: vec![done, coming, other], mail: mail.into(), ..Loaded::default() };
        let entries = vec![Entry {
            key: "k".into(),
            start: now - 2 * 86_400,
            day: Timestamp::from_second(now - 2 * 86_400).unwrap().to_zoned(TimeZone::system()).date(),
            minutes: 150,
            project: "lumen".into(),
            task: String::new(),
            title: "Meeting".into(),
            note: String::new(),
            billable: true,
            invoice: String::new(),
        }];
        let tr = Translator::new("en");
        let page = view(&loaded, &lumen, &entries, &[], 40.0, "EUR", now, &tr, &gate, None);
        let line: Vec<(&str, &str, bool)> = page.moments.iter().map(|m| (m.kind.as_str(), m.title.as_str(), m.coming)).collect();
        assert_eq!(line, vec![("task", "Deliver the site", true), ("task", "Mock-ups", false), ("time", "2 h 30 noted", false), ("mail", "Re: Quote", false), ("mail", "Quote", false)]);
        assert_eq!(page.moments.last().map(|m| m.detail.as_str()), Some("From Jane"));
        assert_eq!((page.open_tasks, page.done_tasks, page.unbilled.as_str()), (1, 1, "2 h 30"));
        assert_eq!(page.unbilled_amount, tr.money(crate::money::Money(15000)));
        // Its client billed in francs: what is left to bill said in francs, as its rate is (never euros).
        let francs = view(&loaded, &lumen, &entries, &[], 40.0, "CHF", now, &tr, &gate, None);
        assert_eq!(francs.unbilled_amount, tr.money_in(crate::money::Money(15000), "CHF"));
        assert_ne!(francs.unbilled_amount, page.unbilled_amount, "{}", francs.unbilled_amount);
        let listed = rows(&loaded, &entries, &[Project { id: "housing".into(), title: "Housing".into(), ..Project::default() }, lumen], None);
        assert_eq!(listed[0].id, "lumen", "projects first");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Where things stand (B48, 3 December 2026): what should be true when
    /// it is done, the one next step as the plan offers it, one thing it
    /// waits for (never merely the next step), the next date set from
    /// outside, its record first and its other files after, each found or
    /// said missing; what is said by hand comes when its tasks say nothing;
    /// it waits when said so, or when its open tasks all wait.
    #[test]
    fn where_things_stand_is_made_from_what_is_there() {
        use crate::plan::{Settings, plan};
        use crate::tasks::Relation;
        use std::collections::BTreeSet;
        let now = 1_791_000_000;
        let zone = crate::zone::current();
        let today = Timestamp::from_second(now).unwrap().to_zoned(zone.clone()).date();
        let waits = |mut t: Task, on: &str| {
            t.relations.push(Relation { kind: "DEPENDS-ON".into(), uid: on.into(), gap: 0, months: 0, ..Default::default() });
            t
        };
        let task = |uid: &str, title: &str, project: &str| Task { uid: uid.into(), title: title.into(), estimate: 20, projects: vec![project.into()], ..Task::default() };
        let send = task("send", "Send the form", "lease");
        let answer = waits(task("answer", "Read the answer", "lease"), "send");
        let sign = Task { due: "2030-01-15".into(), ..waits(task("sign", "Sign the lease", "lease"), "letter") };
        let letter = task("letter", "Get the bank's letter", "bank");
        let visit = Task { start: "2030-01-01".into(), ..task("visit", "Visit the flat", "visit") };
        let tasks = vec![send, answer, sign, letter, visit];
        let made = plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        let event = crate::agenda::EventRef { uid: "keys".into(), summary: "Hand over the keys".into(), start: now + 2 * 86_400, end: now + 2 * 86_400 + 3600, projects: vec!["lease".into()], key: "/calendars/keys.ics".into(), ..crate::agenda::EventRef::default() };
        let root = std::env::temp_dir().join(format!("sioul-standing-{}", std::process::id()));
        let lease_note = crate::notes::Note { path: "Housing/lease.md".into(), title: "The lease".into(), ..crate::notes::Note::default() };
        let vault = crate::notes::Vault { root: root.clone(), notes: vec![lease_note], ..crate::notes::Vault::default() };
        let loaded = Loaded { tasks: tasks.clone(), events: vec![event], vault: Some(vault.into()), ..Loaded::default() };
        let tr = Translator::new("en");
        let lease = Project {
            id: "lease".into(),
            title: "Flat".into(),
            outcome: Some("The new lease is signed.".into()),
            record: Some("Housing/lease.md".into()),
            files: vec!["Housing/inventory.pdf".into(), "Housing/lease.md".into()],
            ..Project::default()
        };
        let stands = standing(&loaded, &lease, &[], Some(&made), now, &tr);
        assert_eq!(stands.outcome, "The new lease is signed.");
        assert_eq!(stands.next.as_ref().map(|n| (n.title.as_str(), n.uri.as_str())), Some(("Send the form", "sioul:task/send")));
        // "Read the answer" waits for the next step alone: not a blocker; "Sign the lease" waits for another project's task.
        assert_eq!(stands.blocker.as_ref().map(|b| (b.title.as_str(), b.detail.as_str(), b.about.as_str())), Some(("Sign the lease", "Waits for “Get the bank's letter”.", "sioul:task/letter")));
        assert!(!stands.waiting, "a step is free to start");
        assert_eq!(stands.next_date.as_ref().map(|d| (d.title.as_str(), d.kind.as_str())), Some(("Hand over the keys", "event")), "the nearest: the event before the date asked");
        assert_eq!(stands.record.as_ref().map(|r| (r.title.as_str(), r.kind.as_str(), r.uri.as_str())), Some(("The lease", "note", "sioul:note/Housing/lease.md")));
        let others: Vec<(&str, &str, &str)> = stands.others.iter().map(|o| (o.title.as_str(), o.kind.as_str(), o.detail.as_str())).collect();
        assert_eq!(others, vec![("inventory.pdf", "missing", "Not found on this device.")], "its record is not said twice");
        // Without the event, the date asked is the next date.
        let alone = Loaded { tasks: tasks.clone(), ..Loaded::default() };
        assert_eq!(standing(&alone, &lease, &[], Some(&made), now, &tr).next_date.map(|d| (d.title, d.detail)), Some(("Sign the lease".to_string(), "Date asked".to_string())));
        // Its only task waits for a day: it waits, and says until when.
        let flat = Project { id: "visit".into(), title: "Visit".into(), ..Project::default() };
        let stands = standing(&loaded, &flat, &[], Some(&made), now, &tr);
        assert!(stands.waiting && stands.next.is_none());
        assert!(stands.blocker.as_ref().is_some_and(|b| b.title == "Visit the flat" && b.detail.starts_with("Waits until ")), "{:?}", stands.blocker);
        // Said by hand, with no task: what it waits for, and the day to look again come.
        let deposit = Project { id: "deposit".into(), title: "Deposit".into(), status: Some("waiting".into()), waiting_for: Some("The landlord's answer".into()), look_again: Some(today.to_string()), ..Project::default() };
        let stands = standing(&loaded, &deposit, &[], Some(&made), now, &tr);
        assert!(stands.waiting && stands.look_now);
        assert_eq!(stands.blocker.map(|b| (b.title, b.detail, b.kind)), Some(("The landlord's answer".to_string(), "Time to look at it again.".to_string(), String::new())));
        // Rows say it too: waiting, and the day come.
        let listed = rows(&loaded, &[], &[deposit.clone(), flat.clone(), lease.clone()], Some(&made));
        let said: Vec<(&str, bool, bool)> = listed.iter().map(|r| (r.id.as_str(), r.waiting, r.look_now)).collect();
        assert_eq!(said, vec![("deposit", true, true), ("lease", false, false), ("visit", true, false)]);
        // No plan known: as its state says, no next step.
        assert!(standing(&loaded, &flat, &[], None, now, &tr).next.is_none() && !standing(&loaded, &flat, &[], None, now, &tr).waiting);
    }

    /// B18: a letter, a paper, a draft and a contract tied to a project each
    /// show on its page, the newest first, and nothing else does; TODO 33:
    /// the supplies its models and its open tasks use, those tied to it and
    /// those whose tasks to resupply come to it, never another's nor one archived.
    #[test]
    fn a_project_gathers_its_papers_and_its_supplies() {
        use crate::supplies::{List, Qty, Supply, Use};
        let tr = Translator::new("en");
        let tied = |uri: &str, kind: Kind, title: &str, when: Option<i64>| links::Related { uri: uri.into(), kind, title: title.into(), detail: String::new(), when, key: String::new(), how: "link".into(), found: true, program: false, rid: String::new() };
        let related = [
            tied("sioul:paper/passport", Kind::Paper, "Passport", None),
            tied("sioul:letter/l1", Kind::Letter, "Town hall", Some(1_700_000_000)),
            tied("sioul:draft/d1", Kind::Draft, "", None),
            tied("sioul:contract/c1", Kind::Contract, "Power", Some(1_750_000_000)),
            tied("sioul:contact/jane", Kind::Contact, "Jane", None),
            tied("sioul:task/t9", Kind::Task, "Tied by hand", None),
            tied("sioul:supply/glue", Kind::Supply, "Glue", None),
        ];
        let papers = papers_of(&related, &tr);
        let said: Vec<(&str, &str)> = papers.iter().map(|p| (p.kind.as_str(), p.title.as_str())).collect();
        assert_eq!(said, [("contract", "Power"), ("letter", "Town hall"), ("draft", "Draft"), ("paper", "Passport")]);
        assert!(papers[0].detail.starts_with("Contract") && !papers[0].date.is_empty() && papers[3].date.is_empty(), "{papers:?}");

        let supply = |id: &str| Supply { id: id.into(), name: id.into(), ..Supply::default() };
        let list = List {
            supplies: vec![supply("stamps"), supply("cards"), supply("glue"), supply("other"), Supply { archived: true, ..supply("ink") }, Supply { project: "shop".into(), ..supply("boxes") }, supply("tape"), supply("done")],
            skipped: 0,
        };
        let uses = |id: &str| vec![Use::of(id, Qty::whole(1))];
        let task = |uid: &str, project: &str, supply: &str| Task { uid: uid.into(), projects: if project.is_empty() { Vec::new() } else { vec![project.into()] }, supplies: uses(supply), ..Task::default() };
        let project = Project { id: "shop".into(), models: vec![crate::projects::Model { id: "send".into(), supplies: [uses("stamps"), uses("ink")].concat(), ..Default::default() }], ..Project::default() };
        let loaded = Loaded { tasks: vec![task("t1", "shop", "cards"), task("t2", "else", "other"), task("t9", "", "tape"), Task { status: Status::Completed, ..task("t3", "shop", "done") }], ..Loaded::default() };
        let found = supplies_of(&loaded, &project, &related, &Stock { list, ..Stock::default() }, &tr);
        assert_eq!(found.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(), ["boxes", "cards", "glue", "stamps", "tape"]);
        assert_eq!((found[0].detail.as_str(), found[0].uri.as_str()), ("none left", "sioul:supply/boxes"));
    }

    /// A project's page takes mail as the Porch does: what it sets aside
    /// (forged, a blocked sender, a borrowed name) never shows, by a route, a
    /// conversation or a tie Sioul made; what nothing authenticates comes by
    /// no route on its sender; genuine mail, your own and what you tied by
    /// hand still come.
    #[test]
    fn mail_on_a_project_page_passes_the_porchs_checks() {
        let now = 1_791_000_000;
        let day = |n: i64| now - n * 86_400;
        let lumen = Project {
            id: "lumen".into(),
            title: "Studio Lumen".into(),
            routes: vec![Route { from_domains: vec!["lumen.example.net".into()], ..Route::default() }, Route { subject_contains: vec!["Lumen site".into()], ..Route::default() }],
            ..Project::default()
        };
        let genuine = "spf=pass smtp.mailfrom=lumen.example.net; dkim=pass header.d=lumen.example.net; dmarc=pass header.from=lumen.example.net";
        // The client's domain in From, DMARC failing, no DKIM signature at all.
        let forged = "spf=fail smtp.mailfrom=attacker.example; dkim=none; dmarc=fail header.from=lumen.example.net";
        let failed = "spf=fail smtp.mailfrom=lumen.example.net; dkim=fail header.d=lumen.example.net";
        let messages = [
            message("quote@lumen.example.net", "Jane <jane@lumen.example.net>", genuine, "Quote", day(9), &[]),
            message("forged@lumen.example.net", "Jane <jane@lumen.example.net>", forged, "New bank details", day(8), &[]),
            message("unproven@lumen.example.net", "Jane <jane@lumen.example.net>", failed, "Invoice", day(7), &[]),
            message("subject@lumen.example.net", "Jane <jane@lumen.example.net>", failed, "About the Lumen site", day(6), &[]),
            message("borrowed@lumen.example.net", "PayPal <billing@lumen.example.net>", genuine, "Your account", day(5), &[]),
            message("blocked@lumen.example.net", "Pest <pest@lumen.example.net>", genuine, "Hi", day(5), &[]),
            // A forged answer, citing the quote and an unrelated conversation: neither shown nor joining them.
            message("reply@lumen.example.net", "Jane <jane@lumen.example.net>", forged, "Re: Quote", day(4), &["quote@lumen.example.net", "trip@else.example.org"]),
            message("trip@else.example.org", "Paul <paul@else.example.org>", "dkim=pass header.d=else.example.org", "The trip", day(4), &[]),
            message("mine@you.example.org", "you@you.example.org", "", "Re: Quote", day(3), &["quote@lumen.example.net"]),
            message("tied@lumen.example.net", "Jane <jane@lumen.example.net>", forged, "Tied when it came", day(2), &[]),
            message("hand@lumen.example.net", "Jane <jane@lumen.example.net>", forged, "Tied by hand", day(1), &[]),
        ];
        let senders = Senders { blocked: SenderList::parse("pest@lumen.example.net"), ..Senders::default() };
        let (root, mail, gate) = mailbox("checks", &messages, std::slice::from_ref(&lumen), senders, now);
        let tie = |id: &str, how: &str| Edge { from: links::mail_uri(id), to: links::project_uri("lumen"), how: how.into() };
        let local = LocalLinks { links: vec![tie("tied@lumen.example.net", "project"), tie("hand@lumen.example.net", "link")] };
        let loaded = Loaded { mail: mail.into(), local, ..Loaded::default() };
        let page = view(&loaded, &lumen, &[], &[], 40.0, "EUR", now, &Translator::new("en"), &gate, None);
        let shown: Vec<(&str, &str)> = page.moments.iter().map(|m| (m.title.as_str(), m.detail.as_str())).collect();
        assert_eq!(
            shown,
            vec![
                ("Tied by hand", "From Jane, whose address could not be verified"),
                ("Re: Quote", "From you@you.example.org"),
                ("About the Lumen site", "From Jane, whose address could not be verified"),
                ("Quote", "From Jane"),
            ]
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
