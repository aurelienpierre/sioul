// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Consent per project, as every tool keeps to it (docs/mcp.md, "Per-project
//! access"; the rule itself is the core's: `sioul_core::consent`).
//!
//! Each project is open to agents as its switch says (`ai = true` in
//! `sioul-projects.toml`; on for a new one, absent is closed); things in no
//! project follow `[mcp] outside_projects`, open unless the person closes it. A tool that lists leaves out what is closed and says
//! how many things it left out, never which: the agent knows something is
//! there and does not invent it. A tool that reads one thing, or writes into
//! one, refuses a closed one, saying so plainly.
//!
//! The mail of work and school Microsoft accounts is kept whatever its
//! projects, unless the person opens it (`[mcp] work_accounts`): Microsoft's
//! terms count the organisation among whom must allow it (docs/microsoft.md).
//!
//! Settings ▸ AI agents (`sioul_core::agents`) adds its own: a type whose row
//! is off keeps every thing of its kind, and the calls and the texts each
//! follow their own switch and row (`Consent::follow`).

use crate::Session;
use sioul_core::consent::Consent;
use sioul_core::links::{self, Kind, LocalLinks, Loaded, World};
use sioul_core::mailindex::MailIndex;
use sioul_core::tasks::Task;

/// What a thing kept from agents is called where its words would be.
pub const KEPT: &str = "(kept from agents)";

/// What the person opened to agents, and what each thing belongs to, from
/// everything read; mail as the Porch's checks take it (`porch::Gate`), so
/// that forged mail claiming a client never reaches an agent through the
/// client's project. The gate remembers its verdicts for the server's life.
/// The person's own health reaches agents while its row "Your own health"
/// of Settings ▸ AI agents is open (`Consent::follow`, the owner's decision
/// of 12 December 2026; unsaid, as `[mcp] open_unsaid` says); closed, the
/// pharmacy and renewal errands are kept whatever their projects
/// (`Consent::keep_errands`): their tasks, steps and time blocks.
pub fn of(s: &Session, loaded: &Loaded) -> Consent {
    let gate = sioul_core::porch::Gate::load(&s.config, jiff::Timestamp::now().as_second());
    let mut consent = Consent::of(loaded, s.config.mcp.outside_projects(), Some(std::sync::Arc::new(gate)));
    // Settings ▸ AI agents: the calls and the texts by their own switch and row, the types kept.
    consent.follow(&sioul_core::agents::Access::of(&s.config));
    // An optional feature that is off: its things leave find and links, as its tools do (docs/features.md).
    consent.keep_features(&sioul_core::features::Features::read(&s.config));
    consent.keep_accounts(kept_accounts(&s.config), &loaded.mail);
    if !consent.own_health {
        let recorded = sioul_core::health::HealthState::errand_uids(&sioul_core::health::HealthState::default_path());
        consent.keep_errands(loaded, recorded.as_ref());
    }
    // What another shares for its availability alone never reaches an agent (several agendas, part 4).
    consent.keep_private(&loaded.events);
    // What is a person's (docs/persons.md): each person is closed until opened on their
    // page; their health papers reach an agent only when their switch for health is on too.
    consent.keep_persons(kept_for_persons(s, loaded));
    // For clients' sake (docs/clients.md): a client follows what its cards and projects are
    // kept from; what the person set; invoices that reveal care.
    let for_clients = sioul_core::clients::protect::kept_for_agents(&s.config, loaded, &consent);
    WHO_UNKNOWN.with(|unknown| unknown.set(for_clients.unknown));
    consent.keep_persons(for_clients.things);
    // Their mail, from or to any of their addresses, and what was made of it.
    consent.keep_addresses(for_clients.mail, loaded);
    // A closed person's agendas, and the health and dentist events of an agenda whose
    // person's health is not open to agents (a child's as anyone's).
    let (closed, health_kept) = agendas_for_persons(s);
    consent.keep_agendas(loaded, &closed, &health_kept);
    tie_budgets(s, &mut consent);
    // A leg follows its appointment: a ride to what is kept is kept (review 13 R13-8).
    consent.keep_legs(&loaded.events);
    consent
}

/// What a health tool says while the person keeps their own health from agents.
pub const OWN_HEALTH_CLOSED: &str = "The person's own health is kept from agents (Settings ▸ AI agents, “Your own health”). Sioul neither reads nor writes it for an agent; ask the person if it matters.";

/// What a health tool says while the person's list of people cannot be read
/// on this computer (lost, or unreadable): their health kept closed, never
/// said to be their own act (review S7 of 13 December 2026).
pub const OWN_HEALTH_UNREAD: &str = "The person's own health is kept from agents: Sioul could not read their list of people on this computer (it was lost or cannot be read), so it keeps their health closed until the list comes back from their other devices, or until they set “Your own health” in Settings ▸ AI agents, which then starts a new list. The person did not close it themselves. Sioul neither reads nor writes it for an agent; ask the person if it matters.";

/// What a tool says of where the person is, and of what recognises their places, while the
/// person keeps both from agents (`[mcp] whereabouts`).
pub const WHEREABOUTS_CLOSED: &str = "Where the person is, and the networks and points of their places, are kept from agents until the person opens them. Nothing was read or written; do not look for it another way.";

/// Why the person's own health is kept from agents, as a tool says it:
/// closed in Settings ▸ AI agents (or unsaid on a new profile), or kept
/// closed because their list of people does not read here (`Persons::lost`).
pub fn own_health_refusal() -> String {
    let unread = sioul_core::persons::Persons::read(&sioul_core::persons::Persons::default_path()).map_or(true, |p| p.lost);
    if unread { OWN_HEALTH_UNREAD.to_string() } else { OWN_HEALTH_CLOSED.to_string() }
}

/// Each budget's own links to projects given to `consent`
/// (`Consent::tie_budgets`), so that a budget tied to a closed project by
/// its links alone is kept from agents by every tool alike: its lines and
/// presets (`read::open_ledger`) and the rules that name it (`rule_open`).
/// No budgets' file, nothing to give.
pub fn tie_budgets(s: &Session, consent: &mut Consent) {
    if let Some(ledger) = s.config.records_root().and_then(|root| sioul_core::budget::Ledger::load(&root).ok()) {
        consent.tie_budgets(&ledger.budgets);
    }
}

/// The agendas kept for the persons' sake, by place, and the agendas, by
/// place, whose health and dentist events are kept from agents until their
/// person's switch for health opens them (`persons::Persons::closed_agendas`,
/// `persons::Persons::health_kept_agendas`, `Consent::keep_agendas`).
fn agendas_for_persons(s: &Session) -> (std::collections::BTreeSet<String>, std::collections::BTreeSet<String>) {
    use sioul_core::agendas;
    use sioul_core::persons::Persons;
    let papers = s.config.records_root().and_then(|root| sioul_core::papers::Wallet::load(&root).ok()).map(|w| w.papers).unwrap_or_default();
    let own = sioul_core::persons::own_names(&s.config, &Persons::load(&Persons::default_path()));
    let persons = Persons::as_read(&Persons::default_path(), &s.config.agenda.calendars, &papers, &own);
    let all: Vec<agendas::Agenda> = agendas::all(&s.config).into_iter().map(|a| a.with_persons(&persons)).collect();
    (persons.closed_agendas(&all), persons.health_kept_agendas(&all))
}

/// The agendas an agent may see and set (`agenda_settings`), with the
/// household as read: every agenda but a closed person's
/// (`persons::Persons::closed_agendas`) and Sioul's own calendars of busy
/// blocks (`Agenda::mirror`); and the places of those kept for a person's sake.
pub(super) fn open_agendas(s: &Session) -> (Vec<sioul_core::agendas::Agenda>, std::collections::BTreeSet<String>, sioul_core::persons::Persons) {
    open_agendas_in(&s.config)
}

/// `open_agendas`, as a configuration says them (one just written: `update_calendar`).
pub(super) fn open_agendas_in(config: &sioul_core::config::Config) -> (Vec<sioul_core::agendas::Agenda>, std::collections::BTreeSet<String>, sioul_core::persons::Persons) {
    use sioul_core::agendas;
    use sioul_core::persons::Persons;
    let papers = config.records_root().and_then(|root| sioul_core::papers::Wallet::load(&root).ok()).map(|w| w.papers).unwrap_or_default();
    let own = sioul_core::persons::own_names(config, &Persons::load(&Persons::default_path()));
    let persons = Persons::as_read(&Persons::default_path(), &config.agenda.calendars, &papers, &own);
    let all: Vec<agendas::Agenda> = agendas::all(config).into_iter().filter(|a| !a.mirror).map(|a| a.with_persons(&persons)).collect();
    let closed = persons.closed_agendas(&all);
    let open = all.into_iter().filter(|a| !closed.contains(&a.id)).collect();
    (open, closed, persons)
}

/// The papers and persons kept from agents for the persons' sake
/// (`persons::Persons::kept_from_agents`): the store as this device reads
/// it, old texts read as Sioul's window reads them when they were not yet.
/// A wallet that does not read keeps nothing more here: its papers are not
/// given either (`records::papers` fails).
fn kept_for_persons(s: &Session, loaded: &Loaded) -> std::collections::BTreeSet<String> {
    let papers = s.config.records_root().and_then(|root| sioul_core::papers::Wallet::load(&root).ok()).map(|w| w.papers).unwrap_or_default();
    let letters: Vec<(String, String)> = s.config.records_root().and_then(|root| sioul_core::letters::Letters::load(&root).ok()).map(|l| l.list.into_iter().map(|l| (l.id, l.reading.addressee)).collect()).unwrap_or_default();
    kept_for_persons_in(s, &loaded.local, &papers, &letters)
}

/// The same over the papers and letters given (`letters`: each one's id and
/// addressee): what an agent's new or changed paper or letter would be once
/// written, so that it never writes one it could not see.
pub(super) fn kept_for_persons_in(s: &Session, local: &LocalLinks, papers: &[sioul_core::papers::Paper], letters: &[(String, String)]) -> std::collections::BTreeSet<String> {
    use sioul_core::persons::Persons;
    let own = sioul_core::persons::own_names(&s.config, &Persons::load(&Persons::default_path()));
    let persons = Persons::as_read(&Persons::default_path(), &s.config.agenda.calendars, papers, &own);
    // The person's own health papers follow "Your own health" (Settings ▸ AI agents).
    let own_health = sioul_core::agents::Access::of(&s.config).opens(sioul_core::agents::Protection::OwnHealth);
    let mut kept = persons.kept_from_agents(papers, local, &own, own_health);
    kept.extend(persons.kept_letters(letters, local, &own));
    kept
}

/// What an answer listing tasks, events or time says when the errands'
/// record does not read here (`Consent::health_unread`): the doubt, never
/// the record read as empty (review of 36002ea, can-wait 10), and nothing
/// of what that record is about (the check of ef8c0ca, item 2).
pub fn health_doubt(consent: &Consent) -> Option<String> {
    consent.health_unread.then(|| "(A record Sioul keeps could not be read here: what it keeps from agents may not all be left out. If something here looks like it should not be, leave it and ask the person.)".to_string())
}

/// The accounts whose mail is kept from agents whatever its projects, with
/// their mail folders: work and school Microsoft accounts (switched off ones
/// too: their mail stays on disk), unless `[mcp] work_accounts` opens them.
pub fn kept_accounts(config: &sioul_core::config::Config) -> Vec<(String, std::path::PathBuf)> {
    sioul_core::consent::kept_accounts(config)
}

/// The same for mail alone, lighter: the projects, Sioul's own ties, the
/// cards while a client may be kept (their addresses say which mail), and
/// `index` (the mail's headers), which comes back with it.
pub fn for_mail(s: &Session, index: MailIndex) -> (Consent, MailIndex) {
    let projects = s.config.records_root().and_then(|root| sioul_core::projects::ProjectStore::load(&root).ok()).map(|store| store.projects).unwrap_or_default();
    let contacts = if sioul_core::clients::protect::keeps_someone(&s.config) { sioul_core::contacts::all() } else { Vec::new() };
    let loaded = Loaded { projects, contacts, mail: index.into(), local: LocalLinks::load(&LocalLinks::default_path()), ..Loaded::default() };
    let consent = of(s, &loaded);
    (consent, std::sync::Arc::unwrap_or_clone(loaded.mail))
}

/// What the agent is told when things were left out: how many, never which.
pub fn left_out(count: usize) -> Option<String> {
    (count > 0).then(|| {
        let things = if count == 1 { "1 more thing belongs".to_string() } else { format!("{count} more things belong") };
        let doubt = if WHO_UNKNOWN.with(std::cell::Cell::get) { format!(" {CLIENTS_UNKNOWN}") } else { String::new() };
        format!("({things} to projects the person keeps from agents, to no project while those are kept from agents, to a work or school account kept from agents, to someone of the household or a client kept from agents, or are health or a type of thing kept from agents: left out on purpose. Do not guess what they are; ask the person if it matters.{doubt})")
    })
}

/// What a refusal and a count add while a client's file does not open here: every card, and the
/// mail with it, is kept, which nothing in Settings opens (`protect::Kept::unknown`).
const CLIENTS_UNKNOWN: &str = "On this computer a client's file, or all of them, does not open now: who is kept from agents can't be told, so every contact and their mail are kept until it opens. Nothing in Settings changes that; the Clients page says it to the person.";

/// A thing the agent asked for by its address, kept from agents.
pub fn kept(what: &str) -> String {
    let doubt = if WHO_UNKNOWN.with(std::cell::Cell::get) { format!(" {CLIENTS_UNKNOWN}") } else { String::new() };
    format!(
        "{what} is kept from agents: it belongs to a project the person has not opened to agents, to no project while things outside projects are closed to them, to a work or school account kept from agents, to someone of the household the person has not opened to agents, or to a client kept from them, or it is health or a type of thing kept from agents. Sioul neither reads nor writes it for an agent. The person opens each of these in Settings ▸ AI agents.{doubt}"
    )
}

/// Whether the texts reach agents, as a consent read them (`Consent::texts`,
/// the texts' row): the one place that asks it for a
/// text's address (`texts`, `search_texts`, `link`, `links`, `find`).
pub fn texts_open(consent: &Consent) -> bool {
    consent.texts
}

/// A text asked for by its address while texts are kept from agents (`texts_open`).
pub const TEXTS_CLOSED: &str = "The texts of the person's phones are kept from agents unless the person opens them (Settings ▸ AI agents, “Texts”; [mcp] texts = true).";

/// A call asked for by its address while calls are kept from agents (`Consent::calls`).
pub const CALLS_CLOSED: &str = "The calls of the person's phones are kept from agents unless the person opens them (Settings ▸ AI agents, “Calls”; until set, the calls follow the texts' row). A missed call the person is to return comes as a task.";

thread_local! {
    /// Whether the consent read last for this call could tell which clients are kept (`of`).
    static WHO_UNKNOWN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The project the call answered now was refused for (`closed_project`).
    static REFUSED: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// The project a call was refused for since last asked, forgotten here.
pub fn take_refused() -> Option<String> {
    REFUSED.with(|refused| refused.borrow_mut().take())
}

/// Where the projects whose refusal the window said are kept (`mcp/refused.json`, by id: when, ms).
pub fn refused_path() -> std::path::PathBuf {
    sioul_core::config::state_dir().join("mcp").join("refused.json")
}

/// A call refused for a project the person keeps from agents, said to the
/// person in the window's status line, once for each project, and only while
/// their window is open: they may be the one who asked the agent. A line, no
/// notification; the agent reads nothing of it. Whether it was said.
pub fn say_refused(s: &Session, id: &str) -> bool {
    if !sioul_core::reminders::window_alive(&sioul_core::reminders::window_lock()) {
        return false;
    }
    let path = refused_path();
    let now = jiff::Timestamp::now().as_millisecond();
    let first = sioul_core::filelock::with_lock(&path, || {
        let mut said: std::collections::BTreeMap<String, i64> = crate::files::read_to_string(&path).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        if said.insert(id.to_string(), now).is_some() {
            return Ok(false);
        }
        sioul_core::filelock::replace(&path, serde_json::to_string(&said).unwrap_or_default().as_bytes()).map(|()| true).map_err(|e| e.to_string())
    });
    if first != Ok(true) {
        return false;
    }
    let title = s.config.records_root().and_then(|root| sioul_core::projects::ProjectStore::load(&root).ok()).and_then(|store| store.projects.into_iter().find(|p| p.id == id)).map(|p| p.title).filter(|title| !title.trim().is_empty()).unwrap_or_else(|| id.to_string());
    let mut args = sioul_core::i18n::args();
    args.set("project", title);
    sioul_core::agentwrites::note(&sioul_core::agentwrites::Said { at: now, line: s.tr.text("agent-refused-project", Some(&args)), files: Vec::new() }).is_ok()
}

/// A project named by the agent, closed to agents.
pub fn closed_project(id: &str) -> String {
    REFUSED.with(|refused| *refused.borrow_mut() = Some(id.to_string()));
    format!("The project “{}” is closed to agents: Sioul neither reads it nor writes into it for an agent. The person opens it in Settings ▸ AI agents.", crate::one_line(id))
}

/// A new thing in no project, while those are closed to agents.
pub const OUTSIDE_CLOSED: &str = "Things in no project are closed to agents (Settings ▸ AI agents, “Things in no project”): Sioul writes nothing outside a project for an agent. Give a project open to agents (list_projects lists them), or ask the person.";

/// Whether a message reaches the agent, its whole text read when its file is known.
pub fn allows_mail(consent: &Consent, world: &World, uri: &str) -> bool {
    let id = links::id_of(&world.canonical(uri));
    let card = world.mail.get(uri).and_then(|m| sioul_core::maildir::read_one(&m.path));
    consent.allows_mail(Some(&id), card.as_ref())
}

/// Whether a thing reaches the agent, by its address; a message read whole.
pub fn allows(consent: &Consent, world: &World, uri: &str) -> bool {
    let uri = world.canonical(uri);
    match links::kind_of(&uri) {
        Kind::Mail => allows_mail(consent, world, &uri),
        // A call is outside projects, behind the texts' switch (`Consent::calls`), and kept with any
        // card its number is on (the index ties it to every one: `ties::CallSource::cards`), as the
        // calls tool keeps it. A call the index does not know (gone from its phone's month) has no card
        // to read: the switch and outside projects alone decide, and the calls tool never gives its
        // address anyway.
        Kind::Call => consent.outside && consent.allows(&uri) && world.ties.is_none_or(|t| t.index.node(&uri).is_none_or(|node| t.index.ties_of(node).filter(|seen| seen.how == sioul_core::ties::How::Contact).all(|seen| consent.allows(t.index.address(seen.other))))),
        _ => consent.allows(&uri),
    }
}

/// What an agent may follow in the chain of ties (`chain::walk`): the
/// window's own rule (the Porch's checks, availability-only events), and at
/// every step what the agent may see (`allows`). A thing kept from agents is
/// neither shown nor walked through: going through it would tell that an
/// open thing is tied to a closed one, and the chain's words would name it.
pub struct AgentRule<'a> {
    pub window: &'a sioul_core::ties::Gates,
    pub consent: &'a Consent,
    pub world: &'a World<'a>,
}

impl sioul_core::ties::Rule for AgentRule<'_> {
    fn admission(&self, uri: &str, path: &std::path::Path) -> Option<sioul_core::porch::Admission> {
        self.window.admission(uri, path)
    }

    fn busy(&self, uri: &str) -> bool {
        self.window.busy(uri)
    }

    fn shows(&self, uri: &str) -> bool {
        allows(self.consent, self.world, uri)
    }

    /// Never which cards are a person, nor a child's other parent: the persons tool gives neither.
    fn follows_how(&self, how: sioul_core::ties::How) -> bool {
        !matches!(how, sioul_core::ties::How::Card | sioul_core::ties::How::Parent)
    }
}

/// How many things kept from agents are tied to the things shown (`shown`, by
/// address): counted, never named.
pub fn kept_around(index: &sioul_core::ties::TieIndex, consent: &Consent, world: &World, shown: &[String]) -> usize {
    let mut kept: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    for uri in shown {
        let Some(node) = index.node(uri) else { continue };
        for seen in index.ties_of(node) {
            let other = index.address(seen.other);
            if !allows(consent, world, other) {
                kept.insert(other);
            }
        }
    }
    kept.len()
}

/// Tasks and projects as an agent may see them in a plan: the closed ones
/// stay, so that the plan is the person's, but with nothing of theirs (a
/// title, notes, a place, ties), to be left out wherever they are listed.
pub fn redact(loaded: &mut Loaded, consent: &Consent) {
    for task in loaded.tasks.iter_mut().filter(|t| !consent.allows(&links::task_uri(&t.uid))) {
        *task = Task { title: KEPT.into(), notes: String::new(), location: String::new(), categories: Vec::new(), links: Vec::new(), contacts: Vec::new(), run: task.run.clone().map(|run| sioul_core::runs::Run { note: String::new(), ..run }), ..task.clone() };
    }
    // What a run kept from them is for, gone from its own name and its steps'.
    sioul_core::runs::mark_notes(&mut loaded.tasks);
    for project in loaded.projects.iter_mut().filter(|c| !consent.is_open(&c.id)) {
        project.title = KEPT.into();
        project.client = None;
        project.files.clear();
        project.routes.clear();
        // Where things stand, said by hand: its words too.
        (project.outcome, project.waiting_for, project.look_again, project.record) = (None, None, None, None);
        (project.helper, project.dossier_parts) = (None, None);
    }
}

/// The projects a rule names, in its conditions ("project is …", "is not …")
/// or as a fixed value of its "then" (`tie-to-project`'s project).
pub fn rule_projects(rule: &sioul_core::wiring::store::Rule) -> Vec<String> {
    use sioul_core::wiring::declare::{self, Value};
    let mut out: Vec<String> = rule.when.conditions.iter().filter(|c| c.field == "project").flat_map(|c| c.value.iter().map(|v| v.trim().to_string())).collect();
    let action = declare::of(&rule.then.kind).and_then(|t| t.action(&rule.then.action));
    for (key, param) in &rule.then.with {
        if key == "project" || action.and_then(|a| a.param(key)).is_some_and(|p| p.value == Value::Project) {
            out.extend(param.text());
        }
        // A project's own model, named "<project>/<model>".
        if key == "model" && let Some((project, _)) = param.text().as_deref().and_then(|m| m.split_once('/')) {
            out.push(project.to_string());
        }
    }
    out.retain(|p| !p.is_empty());
    out
}

/// Whether an agent may see a stored rule, preview it, turn it or change
/// it (review of 8 December 2026, B5, B6): every project it names, in a
/// condition or in what it does, open to agents, and every budget's; one naming none, while
/// things outside projects are open; never one this Sioul does not know; one about texts,
/// only while the person lets agents read the texts.
/// A rule kept from agents is answered as a rule that does not exist.
pub fn rule_open(rule: &sioul_core::wiring::store::Rule, consent: &Consent) -> bool {
    // A rule about texts names whom the person texts with and what: behind the texts' row, as the texts are.
    if rule.when.kind == "text" && !consent.texts {
        return false;
    }
    let mut projects = rule_projects(rule);
    // A budget it names ("budget is …", a planned movement's budget): open as
    // `budgets` and `movements` keep it (`Consent::budget_open`: the projects
    // its invoices come from and those its own links name; in none, as things
    // outside projects are), its projects weighed with the rule's own.
    let budgets = rule.when.conditions.iter().filter(|c| c.field == "budget").flat_map(|c| c.value.clone()).chain(rule.then.with.get("budget").and_then(|p| p.text()));
    for budget in budgets.map(|b| b.trim().to_string()).filter(|b| !b.is_empty()) {
        if !consent.budget_open(&budget) {
            return false;
        }
        projects.extend(consent.budget_projects(&budget));
    }
    rule.unknown.is_empty() && consent.allows_projects(projects.iter().map(String::as_str))
}
