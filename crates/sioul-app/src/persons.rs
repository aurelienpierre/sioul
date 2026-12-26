// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Persons, for the window (docs/persons.md): the household at the head of
//! the Contacts page (« Proches »), a person's page, their form, their
//! cards, and the persons a paper is for.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::backend::{json, load_config, say, tr};
use serde::{Deserialize, Serialize};
use sioul_core::config::Config;
use sioul_core::links::LocalLinks;
use sioul_core::papers::{Paper, Wallet};
use sioul_core::persons::{self, ME, Person, Persons, Relation};
use std::collections::{BTreeMap, BTreeSet};

/// Your names: your accounts' display names, then those you gave yourself
/// on your page (`persons::own_names`): what a holder text names you by.
pub(crate) fn own_names(config: &Config) -> Vec<String> {
    persons::own_names(config, &Persons::load(&Persons::default_path()))
}

/// The papers of the wallet, none when there is no notes folder or it does not read.
fn papers_of(config: &Config) -> Vec<Paper> {
    config.records_root().and_then(|root| Wallet::load(&root).ok()).map(|w| w.papers).unwrap_or_default()
}

/// The store, its old texts read once on this device and written then
/// (`Persons::read_names`); a store that does not read is taken as read in
/// memory, never written over.
pub(crate) fn store() -> Persons {
    let config = load_config();
    let path = Persons::default_path();
    let persons = Persons::load(&path);
    if persons.names_read >= persons::NAMES_READ {
        return persons;
    }
    let papers = papers_of(&config);
    let own = own_names(&config);
    match persons::change(&path, |p| {
        p.read_names(&config.agenda.calendars, &papers, &own);
        p.clone()
    }) {
        Ok(after) => {
            note_made(&persons, &after, &config, &papers);
            after
        }
        Err(_) => Persons::as_read(&path, &config.agenda.calendars, &papers, &own),
    }
}

// ---------------------------------------------------------------- made from older texts

/// The persons Sioul made from older texts on this device (the first read of
/// agendas' and papers' names, `read_names`; an agenda's role typed before,
/// `tie_roles`), each with what named them, until said once on the Porch in
/// an admin window (docs/persons.md, "Made from older texts"). This
/// device's own: `$XDG_STATE_HOME/sioul/persons-made.toml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Made {
    #[serde(default, rename = "made")]
    persons: Vec<MadeOne>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct MadeOne {
    id: String,
    name: String,
    /// What named them: "the agenda “Léa”", "the paper “Lease”".
    #[serde(default)]
    from: Vec<String>,
}

fn made_path() -> std::path::PathBuf {
    sioul_core::config::state_dir().join("persons-made.toml")
}

/// Those made, added to what waits to be said (each once, by id).
fn keep_made(made: Vec<MadeOne>) {
    if made.is_empty() {
        return;
    }
    let path = made_path();
    let _ = sioul_core::filelock::with_lock(&path, || {
        let mut kept: Made = crate::files::read_to_string(&path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
        for one in made {
            if !kept.persons.iter().any(|p| p.id == one.id) {
                kept.persons.push(one);
            }
        }
        let text = toml::to_string(&kept).map_err(|e| e.to_string())?;
        sioul_core::filelock::replace(&path, text.as_bytes()).map_err(|e| e.to_string())
    });
}

/// The persons in `after` and not in `before`, each with the agendas and the
/// papers that name them, kept to be said.
fn note_made(before: &Persons, after: &Persons, config: &Config, papers: &[Paper]) {
    let local = LocalLinks::load(&LocalLinks::default_path());
    let own = own_names(config);
    let agendas = sioul_core::agendas::all(config);
    let made: Vec<MadeOne> = after
        .persons
        .iter()
        .filter(|p| before.get(&p.id).is_none())
        .map(|person| {
            let mut from: Vec<String> = config
                .agenda
                .calendars
                .iter()
                .filter(|(_, said)| {
                    let relation = match said.whose_word() {
                        Some(sioul_core::agendas::Whose::Child) => Relation::Child,
                        Some(sioul_core::agendas::Whose::Partner) => Relation::Partner,
                        Some(sioul_core::agendas::Whose::Parent) => Relation::OtherParent,
                        _ => return after.parent_of_agenda(said).is_some_and(|p| p.id == person.id),
                    };
                    after.of_agenda(said, relation).is_some_and(|p| p.id == person.id) || after.parent_of_agenda(said).is_some_and(|p| p.id == person.id)
                })
                .map(|(place, _)| say("persons-made-agenda", &[("name", agendas.iter().find(|a| a.id == *place).map_or_else(|| place.clone(), |a| a.name.clone()))]))
                .collect();
            from.extend(papers.iter().filter(|p| after.holders_of(p, &local, &own).has(&person.id)).map(|p| say("persons-made-paper", &[("name", p.title.clone())])));
            MadeOne { id: person.id.clone(), name: person.name.clone(), from }
        })
        .collect();
    keep_made(made);
}

/// The card the Porch shows once, in an admin window, as JSON: the persons
/// made and what named each, `[{"id", "name", "from"}]`; `[]` when there is
/// none, outside admin hours, or once said.
pub(crate) fn made_card() -> String {
    made_card_in(admin_now(&load_config()))
}

/// `made_card`, `admin` saying whether now is an admin window (`admin_now`).
fn made_card_in(admin: bool) -> String {
    let kept: Made = crate::files::read_to_string(made_path()).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
    if kept.persons.is_empty() || !admin {
        return "[]".into();
    }
    let store = Persons::load(&Persons::default_path());
    // Those since joined into another or said to be no person are not said.
    let rows: Vec<serde_json::Value> = kept.persons.iter().filter(|p| store.get(&p.id).is_some()).map(|p| serde_json::json!({ "id": p.id, "name": p.name, "from": p.from.join(", ") })).collect();
    json(&rows)
}

/// The card said: not shown again, on this device.
pub(crate) fn made_said() {
    let path = made_path();
    let _ = sioul_core::filelock::with_lock(&path, || crate::files::remove_file(&path).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }));
}

/// "You" (« Vous »).
pub(crate) fn you() -> String {
    tr().text("persons-you", None)
}

/// Who someone is to you, in words: "Child", "Léa’s other parent".
fn relation_label(store: &Persons, person: &Person) -> String {
    match person.relation() {
        Relation::OtherParent => {
            let children: Vec<String> = person.of.iter().filter_map(|id| store.get(id)).map(|c| c.name.clone()).collect();
            if children.is_empty() { tr().text("person-relation-other-parent-alone", None) } else { say("person-relation-other-parent", &[("child", children.join(", "))]) }
        }
        Relation::Unsaid => tr().text("person-relation-unsaid", None),
        relation => tr().text(&format!("person-relation-{}", relation.id()), None),
    }
}

/// One line under a name: "Child · 12 · lives with you".
fn line_of(store: &Persons, person: &Person, today: jiff::civil::Date) -> String {
    let mut parts = vec![relation_label(store, person)];
    if let Some(age) = person.age(today) {
        parts.push(say("person-age", &[("n", age.to_string())]));
    }
    if person.lives_with == Some(true) {
        parts.push(tr().text("person-lives-with", None));
    }
    parts.join(" · ")
}

#[derive(Serialize)]
struct Chip {
    id: String,
    name: String,
    relation: String,
    line: String,
}

fn chip(store: &Persons, person: &Person, today: jiff::civil::Date) -> Chip {
    Chip { id: person.id.clone(), name: person.name.clone(), relation: person.relation().id().to_string(), line: line_of(store, person, today) }
}

fn you_chip() -> Chip {
    Chip { id: ME.into(), name: you(), relation: Relation::Me.id().into(), line: String::new() }
}

#[derive(Serialize)]
struct Choice {
    id: &'static str,
    label: String,
}

/// The household, as JSON: you first, then the others in their order
/// (`Persons::household`), children's other parents apart; the relations a
/// form offers. A person whose Delete waits for Undo's seconds (`hidden`, their
/// addresses: `mail::hidden_later`) is left out meanwhile (review 62 R62-10).
pub(crate) fn household(hidden: &BTreeSet<String>) -> String {
    let store = store();
    let today = sioul_core::zone::now().date();
    let (inside, others) = store.household(today);
    let shown = |p: &&Person| !hidden.contains(&persons::uri(&p.id));
    let mut persons = vec![you_chip()];
    persons.extend(inside.into_iter().filter(shown).map(|p| chip(&store, p, today)));
    let others: Vec<Chip> = others.into_iter().filter(shown).map(|p| chip(&store, p, today)).collect();
    let relations: Vec<Choice> = Relation::CHOSEN.iter().map(|r| Choice { id: r.id(), label: tr().text(&format!("person-relation-{}", match r { Relation::Unsaid => "unsaid", Relation::OtherParent => "other-parent-alone", other => other.id() }), None) }).collect();
    json(&serde_json::json!({ "persons": persons, "others": others, "relations": relations, "labels": labels() }))
}

/// The labels the form offers, by list ("place", "phone", "email"): {id, label}.
fn labels() -> serde_json::Value {
    let list = |kind: &str, ids: &[&str]| ids.iter().map(|id| serde_json::json!({ "id": id, "label": crate::eventplace::label_said(id, kind) })).collect::<Vec<_>>();
    serde_json::json!({ "place": list("place", &persons::PLACE_LABELS), "phone": list("phone", &persons::PHONE_LABELS), "email": list("email", &persons::EMAIL_LABELS) })
}

/// A person's phones, e-mail addresses and places as the page and the form
/// show them: each with its id, its label as stored and as said, and its value.
fn details(person: &Person) -> serde_json::Value {
    let reach = |list: &BTreeMap<String, persons::Reach>, kind: &str| {
        let mut rows: Vec<(&String, &persons::Reach)> = list.iter().filter(|(_, r)| !r.value.trim().is_empty()).collect();
        rows.sort_by_key(|(id, r)| (r.order, (*id).clone()));
        rows.into_iter().map(|(id, r)| serde_json::json!({ "id": id, "label": r.label, "said": crate::eventplace::label_said(&r.label, kind), "value": r.value })).collect::<Vec<_>>()
    };
    let mut places: Vec<(&String, &persons::Place)> = person.places.iter().filter(|(_, p)| !p.is_empty()).collect();
    places.sort_by_key(|(id, p)| (p.order, (*id).clone()));
    let language = tr().language().to_string();
    let home = person.country().unwrap_or_default();
    let places: Vec<serde_json::Value> = places
        .into_iter()
        .map(|(id, p)| serde_json::json!({ "id": id, "label": p.label, "said": crate::eventplace::label_said(&p.label, "place"), "name": p.name, "lines": p.lines.join("\n"), "postcode": p.postcode, "city": p.city, "state": p.state, "country": p.country, "value": p.text(&home, &language) }))
        .collect();
    // Their signature, as the form shows it (a data URL; "" for none).
    let signature = person.signature().map(|s| s.data_url()).unwrap_or_default();
    serde_json::json!({ "phones": reach(&person.phones, "phone"), "emails": reach(&person.emails, "email"), "places": places, "signature": signature })
}

/// The persons a paper may be for, as the form's chooser offers them: you,
/// then the household (never a child's other parent); never one whose Delete
/// waits for Undo's seconds (`hidden`, their addresses: review 62 R62-10).
pub(crate) fn paper_choices(store: &Persons, hidden: &BTreeSet<String>) -> Vec<serde_json::Value> {
    let today = sioul_core::zone::now().date();
    let (inside, _) = store.household(today);
    let inside = inside.into_iter().filter(|p| !hidden.contains(&persons::uri(&p.id)));
    std::iter::once(serde_json::json!({ "id": ME, "name": you() })).chain(inside.map(|p| serde_json::json!({ "id": p.id, "name": p.name }))).collect()
}

#[derive(Serialize)]
struct CardRow {
    uid: String,
    key: String,
    name: String,
    detail: String,
}

/// A person's page, as JSON: their name and line, their papers with where
/// each stands, their cards, and the switch for agents. "null" when gone.
pub(crate) fn page(id: &str) -> String {
    let store = store();
    let config = load_config();
    let today = sioul_core::zone::now().date();
    let me = id == ME;
    // You: as your page says you (`[me]`), shown as "You".
    let person = if me { store.me() } else {
        match store.get(id) {
            Some(p) => p.clone(),
            None => return "null".into(),
        }
    };
    let own_name = person.name.clone();
    let person = if me { Person { name: you(), ..person } } else { person };
    let own = own_names(&config);
    let local = LocalLinks::load(&LocalLinks::default_path());
    let papers: Vec<serde_json::Value> = match config.places().map(|places| Wallet::load_at(&places)) {
        Some(Ok(wallet)) => {
            let mut theirs: Vec<&Paper> = wallet.papers.iter().filter(|p| store.holders_of(p, &local, &own).has(id)).collect();
            // In the Papers page's order: identity, health, home, money, warranties, others.
            let family = |p: &Paper| ["identity", "health", "home", "money", "legal", "warranty", "other"].iter().position(|f| *f == p.kind.family()).unwrap_or(7);
            theirs.sort_by(|a, b| (family(a), a.kind.id(), &a.title).cmp(&(family(b), b.kind.id(), &b.title)));
            theirs.into_iter().map(|p| crate::papers::view_json(&wallet, p, &store, &local, &own, today)).collect()
        }
        _ => Vec::new(),
    };
    let contacts = sioul_core::contacts::all();
    let cards: Vec<CardRow> = person
        .cards
        .iter()
        .filter_map(|uid| contacts.iter().find(|c| &c.uid == uid))
        .map(|c| CardRow { uid: c.uid.clone(), key: c.key.clone(), name: c.name.clone(), detail: c.emails.first().map(|e| e.value.clone()).or_else(|| c.phones.first().map(|p| p.value.clone())).unwrap_or_default() })
        .collect();
    let of: Vec<serde_json::Value> = person.of.iter().filter_map(|c| store.get(c)).map(|c| serde_json::json!({ "id": c.id, "name": c.name })).collect();
    // Their agendas; a child's other parent's, the children's agendas they share (docs/persons.md).
    let agendas: Vec<serde_json::Value> = if me {
        Vec::new()
    } else {
        sioul_core::agendas::all(&config)
            .into_iter()
            .filter(|a| a.person_id == person.id || (a.whose == sioul_core::agendas::Whose::Child && a.parent_person == person.id))
            .map(|a| serde_json::json!({ "id": a.id, "name": a.name, "child": a.whose == sioul_core::agendas::Whose::Child, "whose": if a.person_id == person.id { String::new() } else { a.person.clone() } }))
            .collect()
    };
    json(&serde_json::json!({
        "id": person.id,
        "me": me,
        "name": person.name,
        // The name the form edits: yours as you said it, theirs.
        "form_name": own_name,
        "full_name": person.full_name,
        "usual_name": person.usual_name,
        "details": details(&person),
        "relation": person.relation().id(),
        "line": if me { String::new() } else { line_of(&store, &person, today) },
        "born": person.born.map(|d| d.to_string()).unwrap_or_default(),
        "lives_with": person.lives_with == Some(true),
        "agents": me || person.agents,
        // Their health, by its own switch, shown while they are open: it reaches agents only then (docs/persons.md).
        "agents_health": !me && person.agents_health,
        "holds_papers": person.relation().holds_papers(),
        "of": of,
        "papers": papers,
        "cards": cards,
        // What reaches you from them (the circle Your people, docs/attention.md §1.2): a line, said; their
        // cards' sheets, each a door; with no card tied, that Sioul cannot recognise them yet.
        "reaches": if !me && person.in_circle(today) {
            serde_json::json!({
                "line": say("person-reaches", &[("name", person.name.clone())]),
                "untied": if cards.is_empty() { say("person-reaches-untied", &[("name", person.name.clone())]) } else { String::new() },
            })
        } else {
            serde_json::Value::Null
        },
        "sheet_label": tr().text("person-card-sheet", None),
        "agendas": agendas,
        "letters": letters_for(&store, &config, &local, &own, &person.id),
        // Money: the budgets for them (`sioul:person/<id>` among a budget's links).
        "budgets": budgets_for(&config, &person.id),
        // The sites you open for them (`sioul:site/<id>` → `sioul:person/<id>`, how `for`).
        "sites": sites_for(&config, &local, &person.id),
        // The hand-over line due on a child's page, once, in an admin window (16, 18): "" none.
        "handover": handover_line(&store, &person, today),
        "handover_age": if handover_line(&store, &person, today).is_empty() { 0 } else { store.handover(&person.id, today).unwrap_or(0) },
        // "Ends…" for anyone but you and a child; a partner's papers handed back.
        "can_end": !me && person.relation() != Relation::Child && person.until.is_none(),
        "partner": person.relation() == Relation::Partner,
        "ended": person.until.map(|d| d.to_string()).unwrap_or_default(),
        // "Same as…": the others of the same side, to join into this one.
        "same_as": store.persons.iter().filter(|p| p.id != person.id && p.relation().holds_papers() == person.relation().holds_papers()).map(|p| serde_json::json!({ "id": p.id, "name": p.name })).collect::<Vec<_>>(),
    }))
}

/// The letters for a person (`Persons::letter_for`): their sender, kind and day, by id.
fn letters_for(store: &Persons, config: &Config, local: &LocalLinks, own: &[String], id: &str) -> Vec<serde_json::Value> {
    let Some(letters) = config.places().and_then(|places| sioul_core::letters::Letters::load_at(&places).ok()) else { return Vec::new() };
    let today = sioul_core::zone::now().date();
    let mut theirs: Vec<&sioul_core::letters::Letter> = letters.list.iter().filter(|l| store.letter_for(&l.id, &l.reading.addressee, local, own).iter().any(|p| p == id)).collect();
    theirs.sort_by_key(|l| std::cmp::Reverse(l.received));
    theirs
        .into_iter()
        .map(|l| serde_json::json!({ "id": l.id, "sender": if l.reading.sender.is_empty() { tr().text("letter-unknown-sender", None) } else { l.reading.sender.clone() }, "kind_label": tr().text(&format!("letter-kind-{}", l.reading.kind.id()), None), "received": l.received.map(|d| tr().day_in(d, today)).unwrap_or_default() }))
        .collect()
}

/// The budgets for a person, by id and title (`budget::person_of`).
fn budgets_for(config: &Config, id: &str) -> Vec<serde_json::Value> {
    let Some(ledger) = config.records_root().and_then(|root| sioul_core::budget::Ledger::load_file(&root.join(sioul_core::budget::LEDGER)).ok()) else { return Vec::new() };
    ledger.budgets.iter().filter(|b| sioul_core::budget::person_of(b).as_deref() == Some(id)).map(|b| serde_json::json!({ "id": b.id, "title": b.title })).collect()
}

/// The sites opened for a person (`persons::sites_for`), by id and name.
fn sites_for(config: &Config, local: &LocalLinks, id: &str) -> Vec<serde_json::Value> {
    let ids = persons::sites_for(local, id);
    sioul_core::sites::sites(config).into_iter().filter(|s| ids.contains(&s.id)).map(|s| serde_json::json!({ "id": s.id, "name": s.name, "url": s.url })).collect()
}

/// A site's person chosen ("Odile's ameli account, which you open for
/// Odile"), by id; "" nobody. Returns what went wrong, else "".
pub(crate) fn set_site_for(site: &str, person: &str) -> String {
    let person = person.trim();
    // Untied ("") without reading the persons.
    if !person.is_empty() && store().get(person).is_none() {
        return tr().text("person-gone", None);
    }
    LocalLinks::change(&LocalLinks::default_path(), |local| persons::tie_site(local, site, person)).err().unwrap_or_default()
}

/// The person a site is opened for, as JSON {id, name}, or "null".
pub(crate) fn site_person(site: &str) -> String {
    let store = store();
    let local = LocalLinks::load(&LocalLinks::default_path());
    match persons::site_for(&local, site).and_then(|id| store.get(&id).cloned()) {
        Some(p) => json(&serde_json::json!({ "id": p.id, "name": p.name })),
        None => "null".into(),
    }
}

/// Whether now is an admin window: admin's hours open (docs/areas.md).
fn admin_now(config: &Config) -> bool {
    use sioul_core::areas::Time;
    let now = sioul_core::zone::now();
    let overrides = sioul_core::quiet::Overrides::load(&sioul_core::quiet::Overrides::default_path());
    let blocks = sioul_core::quiet::Blocks::read_now(&now);
    match sioul_core::quiet::mode(&config.day_hours(), &sioul_core::vacations::DaysOff::of(&config), &overrides, &blocks, &now).time {
        Time::Admin | Time::Any => true,
        Time::Several(open) => open.admin,
        _ => false,
    }
}

/// The hand-over line due on a child's page (`Persons::handover`), said in
/// an admin window only; "" otherwise.
fn handover_line(store: &Persons, person: &Person, today: jiff::civil::Date) -> String {
    let Some(age) = store.handover(&person.id, today) else { return String::new() };
    if !admin_now(&load_config()) {
        return String::new();
    }
    say(if age >= 18 { "person-handover-18" } else { "person-handover-16" }, &[("name", person.name.clone())])
}

/// Where a person's act is told once made (`act_off`): its token and its answer; the window's
/// `thing_written`, or a test's.
pub(crate) type Tell = std::sync::Arc<dyn Fn(String, String) + Send + Sync>;

/// Where an act's « Annuler » is offered (`act_off`): its line and the files as they were
/// before it; the window's status line (`mail::offer_back`, backend's `person_act`), or a test's.
pub(crate) type Offer = std::sync::Arc<dyn Fn(String, Vec<sioul_core::agentwrites::FileChange>) + Send + Sync>;

/// A person's act on their page or in the household (PersonBlock.qml, Household.qml,
/// ContactsPage.qml), made by the forms' thread, never the window's (the standing rule of 15
/// December 2026: each locked, read and wrote the persons, the ties and the agendas' settings
/// there): "link-card" {id, uid, linked}, "not-a-person" {id}, "same-as" {keep, other},
/// "handover" {id, age}; and the doors review 63 R63-10 named, each one the window's thread
/// called: "remove" {id, to_me} (« Remove… », its answer's `line` and `undo` beside),
/// "undo-remove" {undo}, "end" {id, ending} (« Ends… », `saved` and `taken_out`), "keeps"
/// {id, folder} (« What Sioul keeps… », `html`, `pdf`, `files`, `folder`), "agenda-person"
/// {place, field, person}, "make-person-of" {name}, "letter-for" {letter, persons} (a JSON
/// list of ids, as text). Told once made (`tell`): `token` and {kind "person", id, act,
/// problem, …what the act gives}, `problem` what went wrong, "" for nothing; an act that
/// breaks is told too. "not-a-person" offers its « Annuler » (`offer`, review 62 R62-9).
pub(crate) fn act_off(queue: &crate::eventwrites::Queue, token: String, act: String, json: String, tell: Tell, offer: Offer) {
    queue.put(
        "formwrites",
        Box::new(move || {
            let asked: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
            let broke = || (asked["id"].as_str().unwrap_or_default().to_string(), tr().text("task-save-failed-unknown", None), serde_json::Value::Null);
            let (id, problem, more) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| act_now(&act, &asked, &offer))).unwrap_or_else(|_| broke());
            let mut answer = serde_json::json!({ "kind": "person", "id": id, "act": act, "problem": problem });
            if let (Some(answer), serde_json::Value::Object(more)) = (answer.as_object_mut(), more) {
                for (key, value) in more {
                    answer.entry(key).or_insert(value);
                }
            }
            tell(token, answer.to_string());
        }),
    );
}

/// `act_off`'s work: whom the act is about, what went wrong ("" for nothing), and what else the
/// act gives (an object's fields, else null). I/O: the forms' thread.
fn act_now(act: &str, asked: &serde_json::Value, offer: &Offer) -> (String, String, serde_json::Value) {
    let text = |key: &str| asked[key].as_str().unwrap_or_default().to_string();
    let said = |id: String, problem: String| (id, problem, serde_json::Value::Null);
    match act {
        "link-card" => said(text("id"), link_card(&text("id"), &text("uid"), asked["linked"].as_bool().unwrap_or(false))),
        "not-a-person" => said(text("id"), not_a_person_undone_by(&text("id"), offer)),
        "same-as" => said(text("keep"), same_as(&text("keep"), &text("other"))),
        "handover" => said(text("id"), handover_said(&text("id"), asked["age"].as_u64().and_then(|a| u8::try_from(a).ok()).unwrap_or(0))),
        "remove" => answered(text("id"), &remove(&text("id"), asked["to_me"].as_bool().unwrap_or(false))),
        "undo-remove" => said(String::new(), undo_remove(&text("undo"))),
        "end" => answered(text("id"), &end(&text("id"), &text("ending"))),
        "keeps" => answered(text("id"), &keeps(&text("id"), &text("folder"))),
        "agenda-person" => said(text("person"), set_agenda_person(&text("place"), &text("field"), &text("person"))),
        "make-person-of" => said(String::new(), make_person_of(&text("name"))),
        "letter-for" => said(text("letter"), set_letter_for(&text("letter"), &text("persons"))),
        _ => said(text("id"), tr().text("task-save-failed-unknown", None)),
    }
}

/// An act whose door answers JSON ({…} or {"error"}): its error as the act's problem, its other
/// fields given beside.
fn answered(id: String, text: &str) -> (String, String, serde_json::Value) {
    let more: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    let problem = more["error"].as_str().unwrap_or_default().to_string();
    (id, problem, more)
}

/// A hand-over line shown: said, on every device, never again (`Person::handed`).
pub(crate) fn handover_said(id: &str, age: u8) -> String {
    persons::change(&Persons::default_path(), |store| {
        if let Some(person) = store.get_mut(id) {
            person.handed = person.handed.max(age);
        }
    })
    .err()
    .unwrap_or_default()
}

/// What the person's form gives back.
#[derive(Deserialize)]
struct PersonEdit {
    #[serde(default)]
    name: String,
    #[serde(default)]
    full_name: String,
    #[serde(default)]
    relation: String,
    #[serde(default)]
    born: String,
    #[serde(default)]
    lives_with: bool,
    /// A child's other parent: which children, by id.
    #[serde(default)]
    of: Vec<String>,
    /// A card to link at once (a contact's "This is one of your people…").
    #[serde(default)]
    card: String,
    /// The name they go by (format 3).
    #[serde(default)]
    usual_name: String,
    /// Their phones, e-mail addresses and places, in the form's order; each
    /// with the id it had (none for a new one). Missing: left as they are.
    #[serde(default)]
    phones: Option<Vec<ReachEdit>>,
    #[serde(default)]
    emails: Option<Vec<ReachEdit>>,
    #[serde(default)]
    places: Option<Vec<PlaceEdit>>,
    /// Their signature, a picture as the form shows it (a data URL), ""
    /// to take it out (format 4). Missing: left as it is.
    #[serde(default)]
    signature: Option<String>,
}

#[derive(Deserialize)]
struct ReachEdit {
    #[serde(default)]
    id: String,
    #[serde(default)]
    label: String,
    #[serde(default)]
    value: String,
}

#[derive(Deserialize)]
struct PlaceEdit {
    #[serde(default)]
    id: String,
    #[serde(default)]
    label: String,
    /// The place's own name: "Office", a school's name.
    #[serde(default)]
    name: String,
    /// The street, on lines.
    #[serde(default)]
    lines: String,
    #[serde(default)]
    postcode: String,
    #[serde(default)]
    city: String,
    /// The state or region, where addresses carry one.
    #[serde(default)]
    state: String,
    /// An ISO code, or a country's name in English or French.
    #[serde(default)]
    country: String,
}

/// A form's phones or e-mail addresses made the person's list, each keeping its id and what a later version wrote in it.
fn reaches_of(given: Vec<ReachEdit>, before: &BTreeMap<String, persons::Reach>) -> BTreeMap<String, persons::Reach> {
    let given: Vec<(String, persons::Reach)> = given
        .into_iter()
        .filter(|r| !r.value.trim().is_empty())
        .map(|r| {
            let kept = before.get(r.id.trim()).cloned().unwrap_or_default();
            (r.id, persons::Reach { label: r.label.trim().to_string(), value: r.value.trim().to_string(), ..kept })
        })
        .collect();
    persons::keyed(given, before, |r, at| r.order = at)
}

/// A form's places made the person's list, as `reaches_of`.
fn places_of(given: Vec<PlaceEdit>, before: &BTreeMap<String, persons::Place>) -> BTreeMap<String, persons::Place> {
    let given: Vec<(String, persons::Place)> = given
        .into_iter()
        .map(|p| {
            let kept = before.get(p.id.trim()).cloned().unwrap_or_default();
            let country = p.country.trim();
            let country = sioul_core::clients::country(country).map_or_else(|| country.to_uppercase(), |c| c.code.to_string());
            let place = persons::Place { label: p.label.trim().to_string(), name: p.name.trim().to_string(), lines: p.lines.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect(), postcode: p.postcode.trim().to_string(), city: p.city.trim().to_string(), state: p.state.trim().to_string(), country, ..kept };
            (p.id, place)
        })
        .filter(|(_, p)| !p.is_empty())
        .collect();
    persons::keyed(given, before, |p, at| p.order = at)
}

/// The profile's fields of a form set on a person: the name they go by,
/// and each list the form gave.
fn set_profile(person: &mut Person, edit: &mut PersonEdit) {
    person.usual_name = edit.usual_name.trim().to_string();
    if let Some(phones) = edit.phones.take() {
        person.phones = reaches_of(phones, &person.phones);
    }
    if let Some(emails) = edit.emails.take() {
        person.emails = reaches_of(emails, &person.emails);
    }
    if let Some(places) = edit.places.take() {
        person.places = places_of(places, &person.places);
    }
    // A picture the form had from the backend (pdfforms.rs), read again
    // here: one that does not read leaves the kept one as it was.
    match edit.signature.take().as_deref().map(str::trim) {
        Some("") => person.signature = String::new(),
        Some(picture) => {
            if let Ok(made) = sioul_core::signature::Signature::from_data_url(picture) {
                person.signature = made.to_base64();
            }
        }
        None => {}
    }
}

/// You saved from your page's form: your names, date of birth, phones,
/// e-mail addresses and places (`[me]`); nothing is required. Returns
/// {"id": "me"} or {"error"}.
fn save_me(mut edit: PersonEdit, born: Option<jiff::civil::Date>) -> String {
    let saved = persons::change(&Persons::default_path(), |store| {
        let mut me = store.me();
        me.name = edit.name.trim().to_string();
        me.full_name = edit.full_name.trim().to_string();
        me.born = born;
        set_profile(&mut me, &mut edit);
        store.put(me)
    });
    match saved {
        Ok(id) => serde_json::json!({ "id": id }).to_string(),
        Err(error) => serde_json::json!({ "error": error }).to_string(),
    }
}

/// A person saved from the form: new when `id` is empty. A new name
/// rewrites the papers' holder texts that named the old one, so that older
/// versions show the new one. Returns {"id"} or {"error"}.
pub(crate) fn save(id: &str, edit: &str) -> String {
    let answer = |r: Result<String, String>| match r {
        Ok(id) => serde_json::json!({ "id": id }).to_string(),
        Err(error) => serde_json::json!({ "error": error }).to_string(),
    };
    let mut edit: PersonEdit = match serde_json::from_str(edit) {
        Ok(edit) => edit,
        Err(e) => return answer(Err(e.to_string())),
    };
    let born = match edit.born.trim() {
        "" => None,
        text => match text.parse::<jiff::civil::Date>() {
            Ok(d) => Some(d),
            Err(_) => return answer(Err(say("papers-bad-date", &[("date", text.to_string())]))),
        },
    };
    if id == ME {
        return save_me(edit, born);
    }
    let name = edit.name.trim().to_string();
    if name.is_empty() {
        return answer(Err(tr().text("person-no-name", None)));
    }
    let relation = Relation::parse(&edit.relation);
    // The store as old texts read it first, so that a new person never takes a name read from them.
    let _ = store();
    let path = Persons::default_path();
    let mut renamed: Option<(String, String)> = None;
    let saved = persons::change(&path, |store| {
        let side = relation.holds_papers();
        if store.persons.iter().any(|p| p.id != id && p.relation().holds_papers() == side && p.named(&name)) {
            return Err(say("person-name-taken", &[("name", name.clone())]));
        }
        let mut person = store.get(id).cloned().unwrap_or_default();
        if !person.id.is_empty() && persons::key(&person.name) != persons::key(&name) {
            renamed = Some((person.name.clone(), name.clone()));
        }
        person.name = name.clone();
        person.full_name = edit.full_name.trim().to_string();
        // A word this Sioul does not know stays as written, unless another is chosen.
        if Relation::parse(&person.relation) != relation || person.id.is_empty() {
            person.relation = relation.id().to_string();
        }
        person.born = born;
        person.lives_with = edit.lives_with.then_some(true).or(person.lives_with.map(|_| false));
        person.of = if relation == Relation::OtherParent { edit.of.iter().filter(|c| store.get(c).is_some_and(|p| p.relation() == Relation::Child)).cloned().collect() } else { Vec::new() };
        set_profile(&mut person, &mut edit);
        // Made or named by hand: a person, whatever was said of the name before.
        store.a_person_again(&person.names());
        let id = store.put(person);
        if !edit.card.trim().is_empty() {
            store.link_card(&id, &edit.card);
        }
        Ok(id)
    });
    let saved = match saved {
        Ok(inner) => inner,
        Err(e) => Err(e),
    };
    if let (Ok(id), Some((old, new))) = (&saved, renamed) {
        rename_texts(id, &old, &new);
    }
    answer(saved)
}

/// The persons an agenda's "Whose name" and "The other parent" offer, by
/// the agenda's whose: a child's, a partner's, another parent's; someone
/// else's, any of your people but you (docs/persons.md). Never one whose
/// Delete waits for Undo's seconds (`hidden`, their addresses: review 62 R62-10).
pub(crate) fn agenda_choices(store: &Persons, hidden: &BTreeSet<String>) -> serde_json::Value {
    let today = sioul_core::zone::now().date();
    let shown = |p: &&sioul_core::persons::Person| !p.ended(today) && !hidden.contains(&persons::uri(&p.id));
    let list = |relation: Relation| store.persons.iter().filter(|p| p.relation() == relation).filter(shown).map(|p| serde_json::json!({ "id": p.id, "name": p.name })).collect::<Vec<_>>();
    let anyone: Vec<serde_json::Value> = store.persons.iter().filter(|p| p.relation() != Relation::Me).filter(shown).map(|p| serde_json::json!({ "id": p.id, "name": p.name })).collect();
    serde_json::json!({ "child": list(Relation::Child), "partner": list(Relation::Partner), "parent": list(Relation::OtherParent), "someone": anyone })
}

/// An agenda's person chosen (`field`: "person", whose it is, or
/// "parent_person", a child's other parent), by id: the key written, and the
/// person's name beside it (`name`, `parent`), which older versions show; ""
/// takes both out. Returns what went wrong, else "".
pub(crate) fn set_agenda_person(place: &str, field: &str, id: &str) -> String {
    let name_field = match field {
        "person" => "name",
        "parent_person" => "parent",
        _ => return format!("{field}: not a person of an agenda"),
    };
    let store = store();
    let name = match id.trim() {
        "" => String::new(),
        id => match store.get(id) {
            Some(person) => person.name.clone(),
            None => return tr().text("person-gone", None),
        },
    };
    let path = crate::backend::config_path();
    sioul_core::agendas::set_field(&path, place, field, id.trim()).and_then(|()| sioul_core::agendas::set_field(&path, place, name_field, &name)).err().unwrap_or_default()
}

/// An agenda's role given its person (docs/persons.md, "Agendas"): a
/// child's, a partner's or another parent's agenda with no key finds the
/// person its name names or makes them (`Persons::for_role`),
/// and keeps their key (`person`); a child's agenda's other parent alike
/// (`parent`, `parent_person`). A key stays, even one that names nobody here
/// (a person deleted, or not arrived yet). Returns what went wrong, else "".
pub(crate) fn tie_role(place: &str) -> String {
    tie_role_noting(place, false)
}

/// `tie_role`; `noting`, the persons it made kept for the Porch's card (made from older texts).
fn tie_role_noting(place: &str, noting: bool) -> String {
    use sioul_core::agendas::Whose;
    let config = load_config();
    let Some(said) = config.agenda.calendars.get(place) else { return String::new() };
    let relation = match said.whose_word() {
        Some(Whose::Child) => Relation::Child,
        Some(Whose::Partner) => Relation::Partner,
        Some(Whose::Parent) => Relation::OtherParent,
        _ => return String::new(),
    };
    let text = |field: &Option<String>| field.as_deref().map(str::trim).unwrap_or_default().to_string();
    let mut wanted = vec![("person", relation, text(&said.name), text(&said.person))];
    if relation == Relation::Child {
        wanted.push(("parent_person", Relation::OtherParent, text(&said.parent), text(&said.parent_person)));
    }
    // The store as old texts read it first, as a new person from the form.
    let known = store();
    let path = crate::backend::config_path();
    for (field, relation, name, key) in wanted {
        // A key stays, even one that names nobody here (a person deleted, or not arrived yet):
        // never given to a namesake by the agenda's name, which would open an agenda kept from
        // agents to someone else (review 64 R64-1). Only an agenda with no key finds its person.
        if name.is_empty() || !key.is_empty() {
            continue;
        }
        match persons::change(&Persons::default_path(), |store| store.for_role(relation, &name)) {
            Ok(Some(id)) => {
                if noting && known.get(&id).is_none() {
                    let agenda = sioul_core::agendas::all(&config).into_iter().find(|a| a.id == place).map_or_else(|| place.to_string(), |a| a.name);
                    keep_made(vec![MadeOne { id: id.clone(), name: name.clone(), from: vec![say("persons-made-agenda", &[("name", agenda)])] }]);
                }
                if let Err(e) = sioul_core::agendas::set_field(&path, place, field, &id) {
                    return e;
                }
            }
            Ok(None) => {}
            Err(e) => return e,
        }
    }
    String::new()
}

/// Every agenda's role given its person (`tie_role`), as the window starts:
/// those whose name was typed before Sioul did so, or came from another
/// device's older version. Nothing is written for an agenda already tied.
pub(crate) fn tie_roles() {
    let config = load_config();
    for place in config.agenda.calendars.keys() {
        let problem = tie_role_noting(place, true);
        if !problem.is_empty() {
            eprintln!("{place}: {problem}");
        }
    }
}

/// A person's new name written into the agendas that named them by the old
/// one or hold their key (`persons::renamed_agendas`), so that older versions show it.
fn rename_agendas(before: &Persons, id: &str, new: &str) {
    let config = load_config();
    let path = crate::backend::config_path();
    for (place, field, value) in persons::renamed_agendas(&config.agenda.calendars, before, id, new) {
        let _ = sioul_core::agendas::set_field(&path, &place, field, &value);
    }
}

/// The papers' holder texts that named a person by `old`, made `new`
/// (`persons::rename_holders`), those tied to them and those matched by text alike.
pub(crate) fn rename_texts(id: &str, old: &str, new: &str) {
    let config = load_config();
    let own = own_names(&config);
    let local = LocalLinks::load(&LocalLinks::default_path());
    // The store as it was before the new name, to see who the old texts named.
    let mut before = Persons::load(&Persons::default_path());
    if let Some(p) = before.get_mut(id) {
        p.name = old.to_string();
    }
    if let Some(places) = config.places() {
        let _ = Wallet::change_at(&places, |wallet| persons::rename_holders(&mut wallet.papers, &before, &local, &own, id, new));
    }
    rename_agendas(&before, id, new);
}

/// The switch "Open to AI agents" on a person's page; returns what went wrong, else "".
pub(crate) fn set_agents(id: &str, on: bool) -> String {
    persons::change(&Persons::default_path(), |store| {
        if let Some(person) = store.get_mut(id) {
            person.agents = on;
        }
    })
    .err()
    .unwrap_or_default()
}

/// The switch "Health reaches AI agents" on a person's page, under "Open to
/// AI agents" (docs/persons.md): their health papers and the health and
/// dentist events of their agendas reach an agent only while both are on.
/// Returns what went wrong, else "".
pub(crate) fn set_agents_health(id: &str, on: bool) -> String {
    if id == persons::ME {
        return String::new();
    }
    persons::change(&Persons::default_path(), |store| {
        if let Some(person) = store.get_mut(id) {
            person.agents_health = on;
        }
    })
    .err()
    .unwrap_or_default()
}

/// A card linked to a person (one person's at a time), or taken off them; returns what went wrong, else "".
pub(crate) fn link_card(id: &str, uid: &str, linked: bool) -> String {
    let _ = store();
    persons::change(&Persons::default_path(), |store| if linked { store.link_card(id, uid) } else { store.unlink_card(id, uid) }).err().unwrap_or_default()
}

/// The person a contact card is, as JSON {id, name}, or "null".
pub(crate) fn of_card(uid: &str) -> String {
    let store = store();
    match store.of_card(uid) {
        Some(p) => json(&serde_json::json!({ "id": p.id, "name": p.name })),
        None => "null".into(),
    }
}

/// Cards to link to a person: those whose name, organisation or address
/// holds every word typed, case and accents aside; 30 at most.
pub(crate) fn card_choices(query: &str) -> String {
    let words: Vec<String> = persons::key(query).split_whitespace().map(str::to_string).collect();
    let store = store();
    let rows: Vec<serde_json::Value> = sioul_core::contacts::all()
        .into_iter()
        .filter(|c| {
            let text = persons::key(&format!("{} {} {}", c.name, c.org, c.emails.iter().map(|e| e.value.as_str()).collect::<Vec<_>>().join(" ")));
            words.iter().all(|w| text.contains(w.as_str()))
        })
        .take(30)
        .map(|c| {
            let of = store.of_card(&c.uid).map(|p| p.name.clone()).unwrap_or_default();
            serde_json::json!({ "uid": c.uid, "name": c.name, "detail": c.emails.first().map(|e| e.value.clone()).unwrap_or_else(|| c.org.clone()), "of": of })
        })
        .collect();
    json(&rows)
}

/// Each paper's persons, as the Papers page and the form read them.
pub(crate) struct ForPapers {
    pub store: Persons,
    pub local: LocalLinks,
    pub own: Vec<String>,
}

impl ForPapers {
    pub(crate) fn read(config: &Config) -> ForPapers {
        ForPapers { store: store(), local: LocalLinks::load(&LocalLinks::default_path()), own: own_names(config) }
    }
}

/// The holder label of a paper's persons: "" yours alone, else their names
/// ("You, Léa"), then what names nobody as written.
pub(crate) fn label(store: &Persons, holders: &persons::Holders) -> String {
    if holders.only_me() {
        return String::new();
    }
    let you = you();
    let mut names: Vec<String> = holders.persons.iter().map(|id| store.name_of(id, &you)).filter(|n| !n.is_empty()).collect();
    names.extend(holders.texts.iter().cloned());
    names.join(", ")
}

/// A paper's ties to persons written (`links.toml`), and the holder text
/// older versions show: the chosen persons' names, then the texts kept.
/// Returns that text.
pub(crate) fn tie_paper(paper: &str, chosen: &[String], texts: &[String]) -> Result<String, String> {
    let store = store();
    let chosen: Vec<String> = chosen.iter().filter(|id| *id == ME || store.get(id).is_some_and(|p| p.relation().holds_papers())).cloned().collect();
    let config = load_config();
    // You as your first account's name when you have one, so that an older Sioul shows a name.
    let you = own_names(&config).into_iter().next().unwrap_or_else(you);
    let text = persons::holder_text(&store, &chosen, texts, &you);
    LocalLinks::change(&LocalLinks::default_path(), |local| persons::tie_paper(local, paper, &chosen))?;
    Ok(text)
}

/// The persons each paper is for, by id, for the Papers page's chips: the
/// persons with at least one paper, you first, in the household's order.
pub(crate) fn chips(store: &Persons, holders: &BTreeMap<String, persons::Holders>, hidden: &BTreeSet<String>) -> Vec<serde_json::Value> {
    paper_choices(store, hidden).into_iter().filter(|c| c["id"].as_str().is_some_and(|id| holders.values().any(|h| h.has(id)))).collect()
}

/// A letter's persons chosen (its card's "For"), by id; none: its addressee decides again. Returns what went wrong, else "".
pub(crate) fn set_letter_for(letter: &str, chosen: &str) -> String {
    let chosen: Vec<String> = serde_json::from_str(chosen).unwrap_or_default();
    let store = store();
    let chosen: Vec<String> = chosen.into_iter().filter(|id| id == ME || store.get(id).is_some_and(|p| p.relation().holds_papers())).collect();
    LocalLinks::change(&LocalLinks::default_path(), |local| persons::tie_letter(local, letter, &chosen)).err().unwrap_or_default()
}

/// The persons a letter is for, by id, and in words ("For Léa"; "" yours alone or nobody read).
pub(crate) fn letter_persons(store: &Persons, local: &LocalLinks, own: &[String], letter: &sioul_core::letters::Letter) -> (Vec<String>, String) {
    let ids = store.letter_for(&letter.id, &letter.reading.addressee, local, own);
    let names: Vec<String> = ids.iter().filter(|id| *id != ME).map(|id| store.name_of(id, &you())).filter(|n| !n.is_empty()).collect();
    let said = if names.is_empty() { String::new() } else { say("letter-for", &[("names", names.join(", "))]) };
    (ids, said)
}

/// "Make a person of “…”" on a paper's card: a person of that name, among your people, nothing more said.
pub(crate) fn make_person_of(name: &str) -> String {
    let name = name.trim().to_string();
    if name.is_empty() {
        return tr().text("person-no-name", None);
    }
    let _ = store();
    persons::change(&Persons::default_path(), |store| {
        if store.holder_named(&name, &[]).is_none() {
            let id = store.put(Person { name: name.clone(), ..Person::default() });
            // Said to be no person before: a person now.
            store.not_persons.retain(|n| persons::key(n) != persons::key(&name));
            let _ = id;
        }
    })
    .err()
    .unwrap_or_default()
}

/// "This is not a person": taken out, their name among those that are no
/// person; their ties taken out and the agendas' keys naming them with them;
/// their papers keep their texts. Returns what went wrong, else "".
pub(crate) fn not_a_person(id: &str) -> String {
    if id == ME {
        return String::new();
    }
    if let Err(e) = persons::change(&Persons::default_path(), |store| store.not_a_person_now(id)) {
        return e;
    }
    let _ = LocalLinks::change(&LocalLinks::default_path(), |local| persons::retie(local, id, ""));
    move_agenda_keys(id, "");
    String::new()
}

/// "This is not a person" with its « Annuler » (review 62 R62-9: one press, no question, and
/// nothing to take it back): the files it writes (the persons, the ties, the settings that hold
/// the agendas' keys) read before, then `not_a_person`, then the line « … is no longer among
/// your people » offered with those files as they were (`offer`), which its Undo puts back
/// while each is still as the act left it (`agentwrites::Said::put_back`). Nothing else.
fn not_a_person_undone_by(id: &str, offer: &Offer) -> String {
    let name = Persons::load(&Persons::default_path()).get(id).map(|p| p.name.clone()).unwrap_or_default();
    let was: Vec<(std::path::PathBuf, Option<String>)> = [Persons::default_path(), LocalLinks::default_path(), crate::backend::config_path()]
        .into_iter()
        .map(|path| {
            let text = crate::files::read_to_string(&path).ok();
            (path, text)
        })
        .collect();
    let problem = not_a_person(id);
    if !problem.is_empty() {
        return problem;
    }
    let files: Vec<sioul_core::agentwrites::FileChange> = was.into_iter().map(|(path, before)| sioul_core::agentwrites::FileChange::of(&path, before)).filter(|f| f.before != f.after).collect();
    if !files.is_empty() {
        offer(say("person-removed", &[("name", name)]), files);
    }
    String::new()
}

/// The agendas' person keys naming `from` made `to` ("" takes them out).
fn move_agenda_keys(from: &str, to: &str) {
    let config = load_config();
    let path = crate::backend::config_path();
    for (place, said) in &config.agenda.calendars {
        for (field, value) in [("person", &said.person), ("parent_person", &said.parent_person)] {
            if value.as_deref() == Some(from) {
                let _ = sioul_core::agendas::set_field(&path, place, field, to);
            }
        }
    }
}

/// "Same as…": `other` joined into `keep` (Léa and "Léa M."): what it held
/// and `keep` lacked, its ties, its agendas' keys, and the texts that named it
/// by its name, which now say `keep`'s. Returns what went wrong, else "".
pub(crate) fn same_as(keep: &str, other: &str) -> String {
    let before = store();
    let (Some(kept), Some(_)) = (before.get(keep).cloned(), before.get(other)) else { return tr().text("person-gone", None) };
    let config = load_config();
    let own = own_names(&config);
    let local = LocalLinks::load(&LocalLinks::default_path());
    // The texts first, read with the store as it was: the papers' holders and the agendas' names.
    if let Some(places) = config.places() {
        let _ = Wallet::change_at(&places, |wallet| persons::rename_holders(&mut wallet.papers, &before, &local, &own, other, &kept.name));
    }
    let path = crate::backend::config_path();
    for (place, field, value) in persons::renamed_agendas(&config.agenda.calendars, &before, other, &kept.name) {
        let _ = sioul_core::agendas::set_field(&path, &place, field, &value);
    }
    move_agenda_keys(other, keep);
    let _ = LocalLinks::change(&LocalLinks::default_path(), |local| persons::retie(local, other, keep));
    persons::change(&Persons::default_path(), |store| store.join(keep, other)).err().unwrap_or_default()
}

/// What "Ends…" asks: the day the relation ended, and for a partner, a
/// folder to save their own papers in (to hand back) and whether to take
/// them out of the wallet then.
#[derive(Deserialize)]
struct Ending {
    #[serde(default)]
    until: String,
    #[serde(default)]
    folder: String,
    #[serde(default)]
    take_out: bool,
}

/// "Ends…": the relation's end said (`until`); a partner's own papers (for
/// them alone: those of two stay, the household's past) saved in a folder
/// to hand back, and taken out of the wallet when asked, their files with
/// them only once saved. Returns {"saved", "taken_out"} or {"error"}.
pub(crate) fn end(id: &str, ending: &str) -> String {
    let fail = |e: String| serde_json::json!({ "error": e }).to_string();
    let ending: Ending = match serde_json::from_str(ending) {
        Ok(e) => e,
        Err(e) => return fail(e.to_string()),
    };
    let until = match ending.until.trim() {
        "" => sioul_core::zone::now().date(),
        text => match text.parse::<jiff::civil::Date>() {
            Ok(d) => d,
            Err(_) => return fail(say("papers-bad-date", &[("date", text.to_string())])),
        },
    };
    let store = store();
    let Some(person) = store.get(id).cloned() else { return fail(tr().text("person-gone", None)) };
    let config = load_config();
    let own = own_names(&config);
    let local = LocalLinks::load(&LocalLinks::default_path());
    let (mut saved, mut taken_out) = (0usize, 0usize);
    if person.relation() == Relation::Partner && !ending.folder.trim().is_empty()
        && let Some(places) = config.places()
        && let Ok(wallet) = Wallet::load_at(&places)
    {
        let theirs: Vec<Paper> = wallet.papers.iter().filter(|p| store.holders_of(p, &local, &own).persons == [id.to_string()]).cloned().collect();
        let folder = crate::backend::local_path(ending.folder.trim()).join(&person.name);
        if let Err(e) = crate::files::create_dir_all(&folder) {
            return fail(format!("{}: {e}", folder.display()));
        }
        let mut copied: Vec<String> = Vec::new();
        for paper in &theirs {
            if let Some(file) = wallet.file_path(paper).filter(|f| f.present_file()) {
                let name = file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                if let Err(e) = crate::files::copy(&file, folder.join(&name)) {
                    return fail(format!("{}: {e}", file.display()));
                }
                saved += 1;
            }
            copied.push(paper.id.clone());
        }
        if ending.take_out {
            let _ = Wallet::change_at(&places, |wallet| {
                for id in &copied {
                    if wallet.remove(id) {
                        taken_out += 1;
                    }
                }
            });
            let _ = LocalLinks::change(&LocalLinks::default_path(), |local| copied.iter().fold(false, |changed, paper| persons::tie_paper(local, paper, &[ME.to_string()]) || changed));
        }
    }
    if let Err(e) = persons::change(&Persons::default_path(), |store| {
        if let Some(p) = store.get_mut(id) {
            p.until = Some(until);
        }
    }) {
        return fail(e);
    }
    serde_json::json!({ "saved": saved, "taken_out": taken_out }).to_string()
}

/// "What Sioul keeps about…": the person's papers' files copied into
/// `<folder>/<name>/`, and the page of what Sioul keeps about them, as HTML,
/// with where its PDF goes (written by the window, `PdfWriter`): their
/// papers (kind, dates, where each stands), agendas and letters. Nothing is
/// sent. Returns {"html", "pdf", "files"} or {"error"}.
pub(crate) fn keeps(id: &str, folder: &str) -> String {
    let fail = |e: String| serde_json::json!({ "error": e }).to_string();
    let shown: serde_json::Value = serde_json::from_str(&page(id)).unwrap_or_default();
    if shown.is_null() {
        return fail(tr().text("person-gone", None));
    }
    let name = shown["name"].as_str().unwrap_or_default().to_string();
    let target = crate::backend::local_path(folder.trim()).join(sioul_core::papers::portable_name_of(&name));
    let papers_dir = target.join(sioul_core::papers::portable_name_of(&tr().text("person-keeps-papers", None)));
    if let Err(e) = crate::files::create_dir_all(&papers_dir) {
        return fail(format!("{}: {e}", papers_dir.display()));
    }
    let mut files = 0usize;
    for paper in shown["papers"].as_array().into_iter().flatten() {
        let file = std::path::PathBuf::from(paper["file"].as_str().unwrap_or_default());
        if file.present_file() {
            let name = file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if let Err(e) = crate::files::copy(&file, papers_dir.join(&name)) {
                return fail(format!("{}: {e}", file.display()));
            }
            files += 1;
        }
    }
    let html = keeps_html(&shown);
    let pdf = target.join(format!("{}.pdf", sioul_core::papers::portable_name_of(&tr().text("person-keeps-file", None))));
    serde_json::json!({ "html": html, "pdf": pdf.display().to_string(), "files": files, "folder": target.display().to_string() }).to_string()
}

/// What Sioul keeps about someone, as the PDF says it (`keeps`): their name
/// and line, then their papers (title, kind, where each stands, its file's
/// name), agendas and letters, from their page (`page`); every word
/// escaped, never read as markup.
pub(crate) fn keeps_html(shown: &serde_json::Value) -> String {
    let name = shown["name"].as_str().unwrap_or_default().to_string();
    let esc = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let mut html = format!("<h1>{}</h1>", esc(&name));
    if let Some(line) = shown["line"].as_str().filter(|l| !l.is_empty()) {
        html.push_str(&format!("<p>{}</p>", esc(line)));
    }
    let section = |title: &str, rows: Vec<String>| if rows.is_empty() { String::new() } else { format!("<h2>{}</h2><ul>{}</ul>", esc(title), rows.into_iter().map(|r| format!("<li>{}</li>", esc(&r))).collect::<String>()) };
    let rows = |key: &str, parts: &[&str]| -> Vec<String> { shown[key].as_array().into_iter().flatten().map(|item| parts.iter().filter_map(|p| item[*p].as_str()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ")).collect() };
    html.push_str(&section(&tr().text("person-papers", None), rows("papers", &["title", "kind_label", "line", "file_name"])));
    html.push_str(&section(&tr().text("person-agendas", None), rows("agendas", &["name"])));
    html.push_str(&section(&tr().text("person-letters", None), rows("letters", &["sender", "kind_label", "received"])));
    // What is not in it, said: their budgets and their sites stay in Sioul.
    html.push_str(&format!("<p>{}</p>", esc(&tr().text("person-keeps-not", None))));
    html.push_str(&format!("<p><small>{}</small></p>", esc(&say("person-keeps-made", &[("date", tr().day(sioul_core::zone::now().date()))]))));
    html
}

// ---------------------------------------------------------------- a person removed

/// What points at a person, as "Remove…" says it before anything is done
/// (docs/persons.md): how many papers, letters, budgets, sites and agendas,
/// whether a card is linked, and whether their health was open to agents.
pub(crate) fn removal(id: &str) -> String {
    if id == ME {
        return "null".into();
    }
    let store = store();
    let Some(person) = store.get(id).cloned() else { return "null".into() };
    let config = load_config();
    let own = own_names(&config);
    let local = LocalLinks::load(&LocalLinks::default_path());
    let papers = config.places().and_then(|places| Wallet::load_at(&places).ok()).map(|w| w.papers.iter().filter(|p| store.holders_of(p, &local, &own).has(id)).count()).unwrap_or(0);
    let letters = letters_for(&store, &config, &local, &own, id).len();
    let budgets = budgets_for(&config, id).len();
    let sites = persons::sites_for(&local, id).len();
    let agendas = config.agenda.calendars.values().filter(|a| a.person.as_deref() == Some(id) || a.parent_person.as_deref() == Some(id)).count();
    let links = local.links.iter().filter(|e| [&e.from, &e.to].iter().any(|end| sioul_core::links::kind_of(end) == sioul_core::links::Kind::Person && sioul_core::links::id_of(end) == id)).count();
    json(&serde_json::json!({
        "id": id, "name": person.name, "papers": papers, "letters": letters, "budgets": budgets, "sites": sites, "agendas": agendas,
        "cards": person.cards.len(), "links": links, "health": person.agents && person.agents_health,
    }))
}

/// Where the last removal's Undo is kept, on this device: the files as they
/// were and as the removal left them (`agentwrites::Said`).
fn removed_path() -> std::path::PathBuf {
    sioul_core::config::state_dir().join("persons-removed.json")
}

/// "Remove…": a person taken out for good (docs/persons.md). With `to_me`,
/// their papers, letters, sites and other ties become yours; without, their
/// ties go and their papers keep their texts, naming nobody. Either way their
/// budgets stay, for nobody (yours), their agendas stay, their key taken out,
/// their cards stay in the address book, and their switches for agents go
/// with them (left with no one, noted as gone with them: `Persons::note_gone`);
/// their names join those that are no person, so that no old
/// text makes them again. The files as they were are kept for Undo. You
/// are never removed. Returns {"line", "undo"} or {"error"}.
pub(crate) fn remove(id: &str, to_me: bool) -> String {
    let fail = |e: String| serde_json::json!({ "error": e }).to_string();
    if id == ME {
        return fail(tr().text("person-me-stays", None));
    }
    let before = store();
    let Some(person) = before.get(id).cloned() else { return fail(tr().text("person-gone", None)) };
    let config = load_config();
    let own = own_names(&config);
    let local = LocalLinks::load(&LocalLinks::default_path());
    let mut paths = vec![Persons::default_path(), LocalLinks::default_path(), crate::backend::config_path()];
    if let Some(places) = config.places() {
        paths.push(places.records.join(sioul_core::papers::MANIFEST));
    }
    if let Some(root) = config.records_root() {
        paths.push(root.join(sioul_core::budget::LEDGER));
    }
    let was: Vec<(std::path::PathBuf, Option<String>)> = paths.into_iter().map(|p| {
        let text = crate::files::read_to_string(&p).ok();
        (p, text)
    }).collect();
    // Their papers' texts first, read with the store as it was; then their ties, budgets, agendas' keys, and them.
    if let Some(places) = config.places()
        && let Err(e) = Wallet::change_at(&places, |wallet| persons::hand_over_holders(&mut wallet.papers, &before, &local, &own, id, to_me))
    {
        return fail(e);
    }
    if let Err(e) = LocalLinks::change(&LocalLinks::default_path(), |local| persons::retie(local, id, if to_me { ME } else { "" })) {
        return fail(e);
    }
    if let Some(root) = config.records_root()
        && let Err(e) = sioul_core::budget::untie_person(&root.join(sioul_core::budget::LEDGER), id)
    {
        return fail(e);
    }
    move_agenda_keys(id, "");
    // Left with no one, they are noted as gone (`[gone.<id>]`), so that a letter whose block names
    // them stays kept or given as it was; made yours, what names them is yours (review 64 R64-2).
    if let Err(e) = persons::change(&Persons::default_path(), |store| {
        if let Some(gone) = store.take_out(id).filter(|_| !to_me) {
            store.note_gone(&gone);
        }
    }) {
        return fail(e);
    }
    let line = say(if to_me { "person-removed-to-me" } else { "person-removed" }, &[("name", person.name.clone())]);
    let files: Vec<sioul_core::agentwrites::FileChange> = was.into_iter().map(|(path, before)| sioul_core::agentwrites::FileChange::of(&path, before)).filter(|f| f.before != f.after).collect();
    let at = sioul_core::zone::now().timestamp().as_millisecond();
    let undo = sioul_core::agentwrites::Said { at, line: line.clone(), files };
    let path = removed_path();
    if let Some(dir) = path.parent() {
        let _ = crate::files::create_dir_all(dir);
    }
    let _ = crate::files::write(&path, serde_json::to_string(&undo).unwrap_or_default());
    sioul_core::changes::said(sioul_core::changes::Kind::Persons);
    sioul_core::changes::said(sioul_core::changes::Kind::Links);
    serde_json::json!({ "line": line, "undo": at.to_string() }).to_string()
}

/// Undo of "Remove…" (`undo`: what `remove` gave): every file put back as it
/// was, while each is still as the removal left it (`Said::put_back`); one
/// changed since (on another device, by you), nothing is put back, and it
/// is said. Returns what went wrong, else "".
pub(crate) fn undo_remove(undo: &str) -> String {
    let path = removed_path();
    let said: Option<sioul_core::agentwrites::Said> = crate::files::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok());
    let Some(said) = said.filter(|s| s.at.to_string() == undo.trim()) else { return tr().text("person-undo-gone", None) };
    if !said.put_back() {
        return tr().text("person-undo-changed", None);
    }
    let _ = crate::files::remove_file(&path);
    for kind in [sioul_core::changes::Kind::Persons, sioul_core::changes::Kind::Links, sioul_core::changes::Kind::Papers, sioul_core::changes::Kind::Money, sioul_core::changes::Kind::Agendas] {
        sioul_core::changes::said(kind);
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window's paths for persons, on this device's own files (stand-in
    /// folders, never the person's): a child and a parent saved from their
    /// form; a paper for the new parent, its tie written and its holder
    /// text the parent's name; the parent renamed, the paper's text and a
    /// child's agenda's words following; a card linked, found again and
    /// offered as theirs; a name taken refused.
    /// A test's own configuration and notes folder, on its thread (`backend::TEST_CONFIG`),
    /// and the persons it made taken out of the shared store when it ends, whatever happened.
    /// The persons and the ties are one pair of files for every test (`test_locks::people`):
    /// held from the start to after that clean-up, so that no other test writes them between a
    /// removal and its Undo (TODO 15az).
    struct OwnSetup {
        root: std::path::PathBuf,
        made: std::cell::RefCell<Vec<String>>,
        _people: std::sync::MutexGuard<'static, ()>,
    }

    impl OwnSetup {
        fn new(name: &str) -> OwnSetup {
            sioul_core::config::stand_ins_only();
            let people = crate::test_locks::people();
            let root = sioul_core::config::data_dir().join(format!("{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("notes")).unwrap();
            let config = root.join("config.toml");
            std::fs::write(&config, format!("case_store = {:?}\n", root.join("notes").display().to_string())).unwrap();
            crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = Some(config));
            OwnSetup { root, made: std::cell::RefCell::new(Vec::new()), _people: people }
        }

        fn notes(&self) -> std::path::PathBuf {
            self.root.join("notes")
        }

        fn made(&self, id: &str) -> String {
            self.made.borrow_mut().push(id.to_string());
            id.to_string()
        }
    }

    impl Drop for OwnSetup {
        fn drop(&mut self) {
            let made = self.made.borrow().clone();
            let _ = persons::change(&Persons::default_path(), |store| {
                for id in &made {
                    store.remove(id);
                    // A Delete's or a « Remove… »'s record of them (`[gone.<id>]`) goes too.
                    store.gone_records.remove(id);
                }
            });
            let _ = LocalLinks::change(&LocalLinks::default_path(), |local| {
                let before = local.links.len();
                local.links.retain(|e| !made.iter().any(|id| e.to == persons::uri(id) || e.from == persons::uri(id)));
                local.links.len() != before
            });
            crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = None);
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    /// An agenda's role finds its person, or makes them (5 November 2026): a
    /// child's agenda naming a child and an other parent nobody knows makes
    /// both, their keys written; a partner's agenda, its name typed, links the
    /// partner already here; tied, nothing more is written or said.
    #[test]
    fn an_agenda_s_role_finds_or_makes_its_person() {
        let own = OwnSetup::new("role");
        let config = crate::backend::config_path();
        for (field, value) in [("whose", "child"), ("name", "Ysolde"), ("parent", "Corentin")] {
            sioul_core::agendas::set_field(&config, "cloud/ysolde", field, value).unwrap();
        }
        let (problem, said) = sioul_core::changes::heard(|| tie_role("cloud/ysolde"));
        assert_eq!(problem, "");
        assert!(said.contains(&sioul_core::changes::Kind::Persons) && said.contains(&sioul_core::changes::Kind::Agendas), "{said:?}");
        let agenda = load_config().agenda.calendars["cloud/ysolde"].clone();
        let store = Persons::load(&Persons::default_path());
        let child = store.get(agenda.person.as_deref().unwrap_or_default()).cloned().unwrap();
        let parent = store.get(agenda.parent_person.as_deref().unwrap_or_default()).cloned().unwrap();
        own.made(&child.id);
        own.made(&parent.id);
        assert_eq!((child.name.as_str(), child.relation()), ("Ysolde", Relation::Child));
        assert_eq!((parent.name.as_str(), parent.relation()), ("Corentin", Relation::OtherParent));
        let (_, again) = sioul_core::changes::heard(|| tie_role("cloud/ysolde"));
        assert!(again.is_empty(), "tied: nothing written: {again:?}");

        let partner = own.made(&persons::change(&Persons::default_path(), |s| s.put(Person { name: "Maëlis".into(), relation: "partner".into(), ..Person::default() })).unwrap());
        assert_eq!(crate::agenda::set_field("cloud/maelis", "whose", "partner"), "");
        assert_eq!(crate::agenda::set_field("cloud/maelis", "name", "maelis"), "", "typed, accents aside");
        assert_eq!(load_config().agenda.calendars["cloud/maelis"].person.as_deref(), Some(partner.as_str()), "the partner here, linked");
        assert_eq!(Persons::load(&Persons::default_path()).persons.iter().filter(|p| p.named("Maëlis")).count(), 1, "never a second");
    }

    /// Review 64 R64-1: a person deleted while a namesake stays here keeps their agenda's key,
    /// which then names nobody: the next start's `tie_role` leaves it so, never giving the agenda
    /// to the namesake by its name (an other parent « Sam » open to agents would open the
    /// partner's agenda, kept from them: an agenda whose key names nobody is kept). An agenda
    /// typed with no key still finds its person by its name.
    #[test]
    fn a_deleted_person_s_agenda_goes_to_no_namesake() {
        let own = OwnSetup::new("persons-namesake");
        let path = Persons::default_path();
        let partner = own.made(&persons::change(&path, |s| s.put(Person { name: "Sam".into(), relation: "partner".into(), ..Person::default() })).unwrap());
        let other = own.made(&persons::change(&path, |s| s.put(Person { name: "Sam".into(), relation: "other-parent".into(), agents: true, ..Person::default() })).unwrap());
        let config = crate::backend::config_path();
        for (field, value) in [("whose", "partner"), ("name", "Sam")] {
            sioul_core::agendas::set_field(&config, "cloud/sam", field, value).unwrap();
        }
        let key = || load_config().agenda.calendars["cloud/sam"].person.clone().unwrap_or_default();
        assert_eq!(tie_role("cloud/sam"), "");
        assert_eq!(key(), partner, "no key: the partner found by the name");
        crate::personcard::remove_now(&path, &partner).unwrap();
        assert!(Persons::load(&path).get(&partner).is_none());
        assert!(!Persons::load(&path).not_a_person("Sam"), "the other Sam still goes by it (R62-13)");
        let (problem, said) = sioul_core::changes::heard(|| tie_role("cloud/sam"));
        assert_eq!(problem, "");
        assert_eq!(key(), partner, "the key stays, naming nobody");
        assert_ne!(key(), other, "never the namesake's");
        assert!(said.is_empty(), "nothing written: {said:?}");
        // Read as agents get it (R65-2): still kept, and still once a new partner « Sam » is made and opened.
        let read = |store: &Persons| {
            let collection = sioul_core::vdir::Collection { kind: sioul_core::vdir::Kind::Calendars, account: "cloud".into(), id: "sam".into(), dir: std::path::PathBuf::from("/nowhere/cloud/sam"), name: "sam".into(), color: None, read_only: false, components: vec!["VEVENT".into()] };
            let config = load_config();
            vec![sioul_core::agendas::Agenda::of(&collection, &config.agenda.calendars["cloud/sam"], &config, false, &|| true).with_persons(store)]
        };
        let now = Persons::load(&path);
        assert!(now.closed_agendas(&read(&now)).contains("cloud/sam"), "kept: its key names nobody");
        let again = own.made(&persons::change(&path, |s| s.put(Person { name: "Sam".into(), relation: "partner".into(), agents: true, agents_health: true, ..Person::default() })).unwrap());
        let now = Persons::load(&path);
        assert!(now.get(&again).is_some_and(|p| p.agents));
        let agendas = read(&now);
        assert_eq!(agendas[0].person_id, "", "never the new namesake's");
        assert!(now.closed_agendas(&agendas).contains("cloud/sam"), "still kept from agents");
        assert!(now.health_kept_agendas(&agendas).contains("cloud/sam"), "its health too");
        assert_eq!(tie_role("cloud/sam"), "");
        assert_eq!(key(), partner, "the key still names the deleted partner");
    }

    /// Persons made from older texts are said once: each with the agenda and
    /// the paper that named them; once said, nothing more; made by nobody, nothing;
    /// outside an admin window, nothing. The admin window is given: what now is
    /// for reads shared files the tests beside it write (a pause in quiet.toml,
    /// the needs, the times for you): the card was said empty in whole runs (CI
    /// of 25 December 2026, then twice here at 23:30 and 23:50 UTC), never alone.
    #[test]
    fn persons_made_from_older_texts_are_said_once() {
        let own = OwnSetup::new("made");
        let config = crate::backend::config_path();
        for (field, value) in [("whose", "child"), ("name", "Ondine")] {
            sioul_core::agendas::set_field(&config, "cloud/ondine", field, value).unwrap();
        }
        let config = load_config();
        let before = Persons::default();
        let mut after = Persons::default();
        let ondine = own.made(&after.put(Person { id: persons::name_id(Relation::Child, "Ondine"), name: "Ondine".into(), relation: "child".into(), ..Person::default() }));
        let papers = vec![Paper { id: "made-id".into(), title: "Identity card".into(), holder: "Ondine".into(), ..Paper::default() }];
        note_made(&before, &before, &config, &papers);
        let none: Vec<serde_json::Value> = serde_json::from_str(&made_card_in(true)).unwrap();
        assert!(none.iter().all(|p| p["id"] != ondine.as_str()), "made by nobody: nothing");
        note_made(&before, &after, &config, &papers);
        persons::change(&Persons::default_path(), |s| s.put(after.get(&ondine).cloned().unwrap())).unwrap();
        let card: Vec<serde_json::Value> = serde_json::from_str(&made_card_in(true)).unwrap();
        let row = card.iter().find(|p| p["id"] == ondine.as_str()).unwrap_or_else(|| panic!("{card:?}"));
        let from = row["from"].as_str().unwrap();
        assert!(from.contains(&say("persons-made-agenda", &[("name", "cloud/ondine".into())])) || from.contains("ondine"), "{from}");
        assert!(from.contains(&say("persons-made-paper", &[("name", "Identity card".into())])), "{from}");
        assert_eq!(made_card_in(false), "[]", "outside an admin window: nothing");
        made_said();
        let after_said: Vec<serde_json::Value> = serde_json::from_str(&made_card_in(true)).unwrap();
        assert!(after_said.iter().all(|p| p["id"] != ondine.as_str()), "said once");
    }

    /// A person whose Delete waits for Undo's seconds (their address among `mail::hidden_later`)
    /// is in neither « Proches » nor any chooser meanwhile: the household, a paper's or a
    /// letter's persons, an agenda's (review 62 R62-10); the others stay.
    #[test]
    fn a_person_whose_delete_waits_is_in_no_chooser() {
        let own = OwnSetup::new("persons-hidden");
        let saved = |edit: serde_json::Value| -> String { own.made(serde_json::from_str::<serde_json::Value>(&save("", &edit.to_string())).unwrap()["id"].as_str().unwrap()) };
        let (tam, ola) = (saved(serde_json::json!({ "name": "Tam", "relation": "child", "lives_with": true })), saved(serde_json::json!({ "name": "Ola", "relation": "child", "lives_with": true })));
        let none = BTreeSet::new();
        let hidden: BTreeSet<String> = [persons::uri(&tam)].into_iter().collect();
        let ids_in = |list: &[serde_json::Value]| list.iter().filter_map(|p| p["id"].as_str().map(str::to_string)).collect::<Vec<_>>();
        let household_ids = |hidden: &BTreeSet<String>| {
            let all: serde_json::Value = serde_json::from_str(&household(hidden)).unwrap();
            ids_in(all["persons"].as_array().unwrap()).into_iter().chain(ids_in(all["others"].as_array().unwrap())).collect::<Vec<_>>()
        };
        assert!(household_ids(&none).contains(&tam) && household_ids(&none).contains(&ola), "both, nothing waiting");
        assert!(!household_ids(&hidden).contains(&tam) && household_ids(&hidden).contains(&ola), "« Proches » without the one whose Delete waits");
        let store = store();
        assert!(ids_in(&paper_choices(&store, &none)).contains(&tam));
        assert!(!ids_in(&paper_choices(&store, &hidden)).contains(&tam) && ids_in(&paper_choices(&store, &hidden)).contains(&ola), "a paper's and a letter's chooser");
        assert!(ids_in(agenda_choices(&store, &none)["child"].as_array().unwrap()).contains(&tam));
        let agenda = agenda_choices(&store, &hidden);
        for list in ["child", "someone"] {
            let ids = ids_in(agenda[list].as_array().unwrap());
            assert!(!ids.contains(&tam) && ids.contains(&ola), "an agenda's {list}: {ids:?}");
        }
    }

    #[test]
    fn a_person_saved_renamed_given_a_paper_and_a_card() {
        let own = OwnSetup::new("persons-window");
        let config = crate::backend::config_path();
        let notes = own.notes();
        let saved = |id: &str, edit: serde_json::Value| -> serde_json::Value { serde_json::from_str(&save(id, &edit.to_string())).unwrap() };
        let wren = saved("", serde_json::json!({ "name": "Wren", "relation": "child", "born": "2015-03-04", "lives_with": true }));
        let wren = own.made(wren["id"].as_str().unwrap_or_else(|| panic!("{wren}")));
        let ivo = own.made(saved("", serde_json::json!({ "name": "Ivo", "relation": "parent" }))["id"].as_str().unwrap());
        assert!(saved("", serde_json::json!({ "name": "WREN", "relation": "kin" }))["error"].is_string(), "a name taken within the household");
        let page_of = |id: &str| serde_json::from_str::<serde_json::Value>(&page(id)).unwrap();
        assert_eq!(page_of(&wren)["lives_with"], true);
        assert!(page_of(&wren)["line"].as_str().unwrap().contains(&tr().text("person-relation-child", None)), "{}", page_of(&wren));
        // A paper for Ivo, as the form's "For" says it: the tie, and the name older versions show.
        assert_eq!(crate::papers::save("", &serde_json::json!({ "kind": "identity", "title": "Identity card", "for": [ivo] }).to_string()), "");
        let wallet = Wallet::load(&notes).unwrap();
        let card = wallet.papers.iter().find(|p| p.title == "Identity card").unwrap().clone();
        assert_eq!(card.holder, "Ivo");
        assert_eq!(persons::tied_persons(&LocalLinks::load(&LocalLinks::default_path()), &card.id), [ivo.clone()]);
        assert_eq!(page_of(&ivo)["papers"].as_array().unwrap().len(), 1);
        // A child's agenda naming Wren by name: renamed, its words follow; the paper's text follows Ivo's new name.
        sioul_core::agendas::set_field(&config, "local/wren-test", "whose", "child").unwrap();
        sioul_core::agendas::set_field(&config, "local/wren-test", "name", "Wren").unwrap();
        assert!(saved(&wren, serde_json::json!({ "name": "Wren B.", "relation": "child", "born": "2015-03-04", "lives_with": true }))["id"].is_string());
        assert!(saved(&ivo, serde_json::json!({ "name": "Ivo B.", "relation": "parent" }))["id"].is_string());
        let said = sioul_core::config::Config::load(&config).unwrap().agenda.calendars["local/wren-test"].clone();
        assert_eq!(said.name.as_deref(), Some("Wren B."));
        assert_eq!(Wallet::load(&notes).unwrap().get(&card.id).unwrap().holder, "Ivo B.");
        // Chosen for an agenda: the key and the name beside it.
        assert_eq!(set_agenda_person("local/wren-test", "person", &wren), "");
        let said = sioul_core::config::Config::load(&config).unwrap().agenda.calendars["local/wren-test"].clone();
        assert_eq!((said.person.as_deref(), said.name.as_deref()), (Some(wren.as_str()), Some("Wren B.")));
        // A card linked: found again, on the page, offered as theirs.
        let book = sioul_core::vdir::create(sioul_core::vdir::Kind::Contacts, sioul_core::vdir::LOCAL, "Persons test", None, &[]).unwrap();
        struct Gone(std::path::PathBuf);
        impl Drop for Gone {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _book = Gone(book.dir.clone());
        std::fs::write(book.dir.join("wren.vcf"), "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:card-wren\r\nFN:Wren Blackwood\r\nEMAIL:wren@example.org\r\nEND:VCARD\r\n").unwrap();
        assert_eq!(link_card(&wren, "card-wren", true), "");
        assert_eq!(serde_json::from_str::<serde_json::Value>(&of_card("card-wren")).unwrap()["id"], wren.as_str());
        assert_eq!(page_of(&wren)["cards"][0]["uid"], "card-wren");
        let offered: serde_json::Value = serde_json::from_str(&card_choices("blackwood")).unwrap();
        assert_eq!((offered[0]["uid"].as_str(), offered[0]["of"].as_str()), (Some("card-wren"), Some("Wren B.")));
        assert_eq!(link_card(&wren, "card-wren", false), "");
        assert_eq!(of_card("card-wren"), "null");
        // Health, by its own switch: off until turned on, and shown on only while the person is open too.
        assert_eq!(page_of(&wren)["agents_health"], false, "off until turned on");
        assert_eq!(set_agents(&wren, true), "");
        assert_eq!(set_agents_health(&wren, true), "");
        assert_eq!(page_of(&wren)["agents_health"], true, "open, and health on");
        assert!(Persons::load(&Persons::default_path()).get(&wren).is_some_and(|p| p.agents && p.agents_health));
        assert_eq!(set_agents_health(&wren, false), "");
        assert_eq!(page_of(&wren)["agents_health"], false);
        assert_eq!(set_agents_health(ME, true), "");
        assert_eq!(page_of(ME)["agents_health"], false, "your own page has no such switch");
    }

    /// Phase 2's paths, on a test's own folders: a letter for whom its block
    /// names, then chosen; what Sioul keeps about someone, their papers'
    /// files copied and the page's words; a partner's end, their own papers
    /// saved to hand back and taken out, one of two kept; "Same as…" moving a
    /// paper's tie and text; "This is not a person" keeping the text, which
    /// "Make a person of" makes a person again.
    #[test]
    fn letters_ends_and_persons_joined_or_gone() {
        let own = OwnSetup::new("persons-phase-2");
        let notes = own.notes();
        let saved = |edit: serde_json::Value| -> String { own.made(serde_json::from_str::<serde_json::Value>(&save("", &edit.to_string())).unwrap()["id"].as_str().unwrap()) };
        let robin = saved(serde_json::json!({ "name": "Robin", "full_name": "Robin Quillfeather", "relation": "partner" }));
        let nell = saved(serde_json::json!({ "name": "Nell", "relation": "child" }));
        let nell_b = saved(serde_json::json!({ "name": "Nell B.", "relation": "kin" }));
        // A letter its block names to Robin; then chosen for Nell.
        let mut letters = sioul_core::letters::Letters { docs: sioul_core::storage::Places::under(&notes).letters, root: notes.clone(), ..Default::default() };
        letters.put(sioul_core::letters::Letter { id: "l-robin".into(), reading: sioul_core::letters::Reading { sender: "Water board".into(), addressee: "QUILLFEATHER Robin".into(), ..Default::default() }, ..Default::default() });
        letters.save().unwrap();
        let page_of = |id: &str| serde_json::from_str::<serde_json::Value>(&page(id)).unwrap();
        assert_eq!(page_of(&robin)["letters"][0]["id"], "l-robin");
        assert_eq!(set_letter_for("l-robin", &serde_json::json!([nell]).to_string()), "");
        assert!(page_of(&robin)["letters"].as_array().unwrap().is_empty() && page_of(&nell)["letters"][0]["id"] == "l-robin");
        // A site opened for Robin, and a budget for Robin (phase 3): on Robin's page.
        let config = crate::backend::config_path();
        let text = std::fs::read_to_string(&config).unwrap();
        std::fs::write(&config, format!("{text}\n[[site]]\nid = \"ameli-robin\"\nname = \"ameli\"\nurl = \"https://ameli.example\"\n")).unwrap();
        assert_eq!(set_site_for("ameli-robin", &robin), "");
        assert_eq!(serde_json::from_str::<serde_json::Value>(&site_person("ameli-robin")).unwrap()["id"], robin.as_str());
        assert_eq!(page_of(&robin)["sites"][0]["id"], "ameli-robin");
        std::fs::write(notes.join(sioul_core::budget::LEDGER), format!("[[budget]]\nid = \"robin-share\"\ntitle = \"Robin's share\"\nperiod = \"month\"\nlinks = [\"sioul:person/{robin}\"]\n")).unwrap();
        assert_eq!(page_of(&robin)["budgets"][0]["id"], "robin-share");
        assert_eq!(set_site_for("ameli-robin", ""), "");
        assert!(page_of(&robin)["sites"].as_array().unwrap().is_empty());
        // Robin's own papers, with files, and one of two.
        let scan = notes.join("scan.pdf");
        std::fs::write(&scan, b"%PDF stand-in").unwrap();
        for (title, holders) in [("Robin's passport", vec![robin.clone()]), ("Lease", vec![ME.to_string(), robin.clone()])] {
            assert_eq!(crate::papers::save("", &serde_json::json!({ "kind": "passport", "title": title, "file": scan.display().to_string(), "for": holders }).to_string()), "");
        }
        let out = own.root.join("out");
        let kept: serde_json::Value = serde_json::from_str(&keeps(&robin, &out.display().to_string())).unwrap();
        assert_eq!(kept["files"], 2, "{kept}");
        assert!(kept["html"].as_str().unwrap().contains("Robin&#39;s passport") || kept["html"].as_str().unwrap().contains("Robin's passport"), "{kept}");
        assert!(kept["pdf"].as_str().unwrap().ends_with(".pdf"));
        let ended: serde_json::Value = serde_json::from_str(&end(&robin, &serde_json::json!({ "until": "2026-11-01", "folder": out.display().to_string(), "take_out": true }).to_string())).unwrap();
        assert_eq!((ended["saved"].as_u64(), ended["taken_out"].as_u64()), (Some(1), Some(1)), "their own one; the lease of two stays: {ended}");
        let wallet = Wallet::load(&notes).unwrap();
        assert!(wallet.papers.iter().all(|p| p.title != "Robin's passport") && wallet.papers.iter().any(|p| p.title == "Lease"));
        assert_eq!(page_of(&robin)["ended"], "2026-11-01");
        // Same as…: Nell B. into Nell, its paper's tie and text with it.
        assert_eq!(crate::papers::save("", &serde_json::json!({ "kind": "identity", "title": "Nell's card", "for": [nell_b] }).to_string()), "");
        assert_eq!(same_as(&nell, &nell_b), "");
        let card = Wallet::load(&notes).unwrap().papers.into_iter().find(|p| p.title == "Nell's card").unwrap();
        assert_eq!((card.holder.as_str(), persons::tied_persons(&LocalLinks::load(&LocalLinks::default_path()), &card.id)), ("Nell", vec![nell.clone()]));
        assert_eq!(page_of(&nell_b), serde_json::Value::Null);
        // This is not a person, then made one again from the paper's card.
        let bank = saved(serde_json::json!({ "name": "Banque Pellucid" }));
        assert_eq!(crate::papers::save("", &serde_json::json!({ "kind": "bank-details", "title": "RIB", "for": [bank] }).to_string()), "");
        assert_eq!(not_a_person(&bank), "");
        let rib = Wallet::load(&notes).unwrap().papers.into_iter().find(|p| p.title == "RIB").unwrap();
        assert_eq!(rib.holder, "Banque Pellucid", "its text kept");
        assert!(store().not_a_person("banque pellucid"));
        assert_eq!(make_person_of("Banque Pellucid"), "");
        let again = store().holder_named("Banque Pellucid", &[]).unwrap();
        own.made(&again);
        assert!(!store().not_a_person("banque pellucid"));
    }

    /// You, saved from your page's form: your names, phones, e-mail
    /// addresses and places, nothing required, the country read to its
    /// code, a place keeping its id when changed, a list the form did not
    /// give left as it is. Then your signature (format 4): a drawing's
    /// picture kept with Save and shown again on your page; Save without it
    /// leaves it as it is; a picture that does not read leaves the kept one;
    /// taken out with "". In this one test, the one that changes you: two
    /// tests changing you at once would each find the other's you (merged
    /// on 15 December 2026, when the window's unit tests came to CI).
    #[test]
    fn you_are_saved_from_your_page_s_form() {
        let _own = OwnSetup::new("persons-you");
        // You as you were, put back whatever happens: other tests read your names.
        struct Me(Person);
        impl Drop for Me {
            fn drop(&mut self) {
                let was = self.0.clone();
                let _ = persons::change(&Persons::default_path(), |s| s.me = was);
            }
        }
        let _me = Me(Persons::load(&Persons::default_path()).me);
        let saved = |id: &str, edit: serde_json::Value| -> serde_json::Value { serde_json::from_str(&save(id, &edit.to_string())).unwrap() };
        let me = saved(ME, serde_json::json!({ "name": "", "full_name": "Alix Exemplaire", "usual_name": "Alix Démo",
            "phones": [{ "label": "mobile", "value": "+33 6 00 00 00 01" }, { "label": "work", "value": "  " }],
            "emails": [{ "label": "work", "value": "a.exemplaire@example.com" }],
            "places": [{ "label": "home", "lines": "1 rue de l'Exemple\nBâtiment B", "postcode": "75011", "city": "Pari", "country": "France" }] }));
        assert_eq!(me["id"], ME, "{me}");
        let page_of = |id: &str| serde_json::from_str::<serde_json::Value>(&page(id)).unwrap();
        let mine = page_of(ME);
        assert_eq!((mine["name"].as_str(), mine["form_name"].as_str(), mine["usual_name"].as_str()), (Some(you().as_str()), Some(""), Some("Alix Démo")));
        assert_eq!(mine["details"]["phones"].as_array().unwrap().len(), 1, "an empty number is no phone: {mine}");
        let home = mine["details"]["places"][0].clone();
        assert_eq!((home["country"].as_str(), home["lines"].as_str()), (Some("FR"), Some("1 rue de l'Exemple\nBâtiment B")));
        let home_id = home["id"].as_str().unwrap().to_string();
        saved(ME, serde_json::json!({ "full_name": "Alix Exemplaire", "places": [{ "id": home_id, "label": "home", "lines": "1 rue de l'Exemple", "postcode": "75011", "city": "Paris", "country": "" }, { "label": "work", "name": "Studio Exemple", "lines": "10 Example Street", "postcode": "10001", "city": "New York", "state": "NY" }] }));
        let again = Persons::load(&Persons::default_path()).me();
        assert_eq!(again.places.get(&home_id).map(|p| p.city.as_str()), Some("Paris"), "the same place, changed");
        let work = again.place("work").unwrap_or_else(|| panic!("{again:?}"));
        assert_eq!((work.name.as_str(), work.state.as_str()), ("Studio Exemple", "NY"), "a place's name and state");
        assert_eq!(page_of(ME)["details"]["places"][1]["state"], "NY");
        // (Its country taken out again at once: your home's country is the region other tests read numbers in.)
        assert_eq!(again.phones.len(), 1, "a list the form did not give stays");
        assert!(own_names(&load_config()).contains(&"Alix Exemplaire".to_string()), "your names name you");
        // Your signature, from the same form.
        let mut ink = sioul_core::signature::Rgba::blank(60, 20);
        for x in 5..55 {
            ink.set(x, 10, [0, 0, 80, 255]);
        }
        let drawn = sioul_core::signature::Signature::from_rgba(ink).unwrap();
        let shown = || page_of(ME)["details"]["signature"].as_str().unwrap_or_default().to_string();
        assert_eq!(saved(ME, serde_json::json!({ "full_name": "Alix Exemplaire", "signature": drawn.data_url() })), serde_json::json!({ "id": ME }));
        assert_eq!(shown(), drawn.data_url());
        saved(ME, serde_json::json!({ "full_name": "Alix Exemplaire" }));
        assert_eq!(shown(), drawn.data_url(), "left as it was");
        saved(ME, serde_json::json!({ "full_name": "Alix Exemplaire", "signature": "data:image/png;base64,AAAA" }));
        assert_eq!(shown(), drawn.data_url(), "a picture that does not read changes nothing");
        saved(ME, serde_json::json!({ "full_name": "Alix Exemplaire", "signature": "" }));
        assert_eq!(shown(), "", "taken out");
    }

    /// "Remove…" of a child with a paper, a budget and a link: given to
    /// you, then undone, then left to nobody; you are never removed.
    #[test]
    fn a_person_removed_and_put_back() {
        let own = OwnSetup::new("persons-remove");
        let notes = own.notes();
        let saved = |id: &str, edit: serde_json::Value| -> serde_json::Value { serde_json::from_str(&save(id, &edit.to_string())).unwrap() };
        // A child with a paper, a budget and a link.
        let pim = own.made(saved("", serde_json::json!({ "name": "Pim", "relation": "child", "places": [{ "label": "school", "city": "Paris" }] }))["id"].as_str().unwrap());
        assert_eq!(crate::papers::save("", &serde_json::json!({ "kind": "identity", "title": "Pim's card", "for": [pim] }).to_string()), "");
        let card = Wallet::load(&notes).unwrap().papers.iter().find(|p| p.title == "Pim's card").unwrap().id.clone();
        std::fs::write(notes.join(sioul_core::budget::LEDGER), format!("[[budget]]\nid = \"pocket\"\ntitle = \"Pocket money\"\nperiod = \"month\"\nlinks = [\"{}\"]\n", persons::uri(&pim))).unwrap();
        LocalLinks::change(&LocalLinks::default_path(), |local| {
            local.add("sioul:project/holidays", &persons::uri(&pim), "about");
            true
        })
        .unwrap();
        let reaches: serde_json::Value = serde_json::from_str(&removal(&pim)).unwrap();
        assert_eq!((reaches["papers"].as_u64(), reaches["budgets"].as_u64(), reaches["links"].as_u64()), (Some(1), Some(1), Some(2)), "{reaches}");
        let holder = || Wallet::load(&notes).unwrap().papers.iter().find(|p| p.id == card).unwrap().holder.clone();
        let budget_links = || sioul_core::budget::Ledger::load_file(&notes.join(sioul_core::budget::LEDGER)).unwrap().budgets[0].links.clone();
        let tied = |thing: &str| LocalLinks::load(&LocalLinks::default_path()).links.iter().filter(|e| e.from == thing || e.to == thing).map(|e| if e.from == thing { e.to.clone() } else { e.from.clone() }).collect::<Vec<_>>();

        // Given to you.
        let done: serde_json::Value = serde_json::from_str(&remove(&pim, true)).unwrap();
        let undo = done["undo"].as_str().unwrap_or_else(|| panic!("{done}")).to_string();
        assert!(Persons::load(&Persons::default_path()).get(&pim).is_none());
        assert_eq!(holder(), "", "the paper is yours");
        assert_eq!(persons::tied_persons(&LocalLinks::load(&LocalLinks::default_path()), &card), [ME]);
        assert!(budget_links().is_empty(), "the budget stays, for nobody");
        assert_eq!(tied("sioul:project/holidays"), [persons::uri(ME)], "the link is yours");
        assert!(!Persons::load(&Persons::default_path()).gone_records.contains_key(&pim), "made yours: no record, what names them is yours (R64-2)");
        // Undone: everything as it was.
        assert_eq!(undo_remove(&undo), "");
        assert_eq!(Persons::load(&Persons::default_path()).get(&pim).map(|p| p.name.clone()).as_deref(), Some("Pim"));
        assert!(!Persons::load(&Persons::default_path()).not_a_person("Pim"));
        assert_eq!((holder(), budget_links()), ("Pim".to_string(), vec![persons::uri(&pim)]));
        assert_eq!(tied("sioul:project/holidays"), [persons::uri(&pim)]);
        assert_eq!(undo_remove(&undo), tr().text("person-undo-gone", None), "undone once");
        // Left to nobody: the paper keeps its text, the ties go.
        let done: serde_json::Value = serde_json::from_str(&remove(&pim, false)).unwrap();
        assert!(done["line"].is_string(), "{done}");
        assert_eq!(holder(), "Pim");
        assert!(persons::tied_persons(&LocalLinks::load(&LocalLinks::default_path()), &card).is_empty() && tied("sioul:project/holidays").is_empty());
        assert!(budget_links().is_empty());
        assert!(Persons::load(&Persons::default_path()).not_a_person("Pim"), "never made again from the paper's text");
        let noted = Persons::load(&Persons::default_path()).gone_records.get(&pim).cloned();
        assert_eq!(noted.map(|g| (g.name, g.relation, g.agents)), Some(("Pim".to_string(), "child".to_string(), false)), "left with no one: noted as gone, closed as they were (R64-2)");
        // You stay.
        assert!(serde_json::from_str::<serde_json::Value>(&remove(ME, true)).unwrap()["error"].is_string());
        assert_eq!(removal(ME), "null");
        persons::change(&Persons::default_path(), |s| s.a_person_again(&["Pim".to_string()])).unwrap();
    }

    /// A person's acts from their page and the household (implementer 62's « Not done »: they
    /// locked, read and wrote the persons on the window's thread): each made by the forms'
    /// thread, never the one that asked, in the order asked, and told by its token with whom it
    /// was about, the act and what went wrong; a card linked then taken off, the hand-over said
    /// at 16, an act it does not know said in words. The window has no synchronous door to them.
    #[test]
    fn a_person_s_acts_are_made_off_the_window_s_thread() {
        let own = OwnSetup::new("persons-acts");
        let made: serde_json::Value = serde_json::from_str(&save("", &serde_json::json!({ "name": "Wren", "relation": "child" }).to_string())).unwrap();
        let wren = own.made(made["id"].as_str().unwrap_or_else(|| panic!("{made}")));
        let queue = crate::eventwrites::Queue::default();
        let here = std::thread::current().id();
        let told = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let tell: Tell = {
            let told = std::sync::Arc::clone(&told);
            std::sync::Arc::new(move |token, answer| told.lock().unwrap().push((token, serde_json::from_str::<serde_json::Value>(&answer).unwrap(), std::thread::current().id())))
        };
        let offered = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let offer: Offer = {
            let offered = std::sync::Arc::clone(&offered);
            std::sync::Arc::new(move |line, files| offered.lock().unwrap().push((line, files)))
        };
        let ask = |token: &str, act: &str, args: serde_json::Value| act_off(&queue, token.to_string(), act.to_string(), args.to_string(), std::sync::Arc::clone(&tell), std::sync::Arc::clone(&offer));
        let cards = || Persons::load(&Persons::default_path()).get(&wren).map(|p| p.cards.clone()).unwrap_or_default();
        ask("t1", "link-card", serde_json::json!({ "id": wren, "uid": "card-wren-acts", "linked": true }));
        assert!(queue.wait_idle(std::time::Duration::from_secs(60)));
        assert_eq!(cards(), ["card-wren-acts"], "linked");
        ask("t2", "handover", serde_json::json!({ "id": wren, "age": 16 }));
        ask("t3", "link-card", serde_json::json!({ "id": wren, "uid": "card-wren-acts", "linked": false }));
        ask("t4", "rename", serde_json::json!({ "id": wren }));
        assert!(queue.wait_idle(std::time::Duration::from_secs(60)));
        assert!(cards().is_empty(), "taken off");
        assert_eq!(Persons::load(&Persons::default_path()).get(&wren).map(|p| p.handed), Some(16), "the hand-over said for good");
        let told = told.lock().unwrap();
        assert_eq!(told.iter().map(|(t, _, _)| t.as_str()).collect::<Vec<_>>(), ["t1", "t2", "t3", "t4"], "each told, in the order asked");
        assert!(told.iter().all(|(_, _, thread)| *thread != here), "never on the thread that asked");
        for (token, answer, _) in told.iter() {
            assert_eq!((answer["kind"].as_str(), answer["id"].as_str()), (Some("person"), Some(wren.as_str())), "{token}: {answer}");
        }
        assert_eq!(told.iter().map(|(_, a, _)| a["act"].as_str().unwrap_or_default().to_string()).collect::<Vec<_>>(), ["link-card", "handover", "link-card", "rename"]);
        assert!(told[..3].iter().all(|(_, a, _)| a["problem"] == ""), "{told:?}");
        assert_eq!(told[3].1["problem"].as_str(), Some(tr().text("task-save-failed-unknown", None).as_str()), "an act it does not know, said");
        drop(told);
        assert!(offered.lock().unwrap().is_empty(), "no « Annuler » but for « This is not a person »");
        // « This is not a person » (review 62 R62-9): gone, their name among those that are no
        // person, and an « Annuler » offered with the files as they were, which puts them back.
        ask("t5", "not-a-person", serde_json::json!({ "id": wren }));
        assert!(queue.wait_idle(std::time::Duration::from_secs(60)));
        assert!(Persons::load(&Persons::default_path()).get(&wren).is_none() && Persons::load(&Persons::default_path()).not_a_person("Wren"));
        let (line, files) = offered.lock().unwrap().pop().expect("an « Annuler » offered");
        assert_eq!(line, say("person-removed", &[("name", "Wren".to_string())]));
        assert!(files.iter().any(|f| f.path == Persons::default_path()), "{files:?}");
        assert!(sioul_core::agentwrites::Said { at: 1, line, files }.put_back(), "put back while nothing changed since");
        assert!(Persons::load(&Persons::default_path()).get(&wren).is_some() && !Persons::load(&Persons::default_path()).not_a_person("Wren"), "back as before");
    }

    /// The doors review 63 R63-10 named, made by the forms' thread as the page's acts are, each
    /// told by its token with what it gives: « Remove… » with its line and its Undo's token, its
    /// Undo, and you never removed (its error said as the act's problem).
    #[test]
    fn the_household_s_other_acts_are_made_off_the_window_s_thread() {
        let own = OwnSetup::new("persons-acts-more");
        let made: serde_json::Value = serde_json::from_str(&save("", &serde_json::json!({ "name": "Ivy", "relation": "child" }).to_string())).unwrap();
        let ivy = own.made(made["id"].as_str().unwrap_or_else(|| panic!("{made}")));
        let queue = crate::eventwrites::Queue::default();
        let here = std::thread::current().id();
        let told = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        // The settings each act read on the queue's thread (`backend::config_path`).
        let read_settings = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let tell: Tell = {
            let (told, read_settings) = (std::sync::Arc::clone(&told), std::sync::Arc::clone(&read_settings));
            std::sync::Arc::new(move |token, answer| {
                read_settings.lock().unwrap().push(crate::backend::config_path());
                told.lock().unwrap().push((token, serde_json::from_str::<serde_json::Value>(&answer).unwrap(), std::thread::current().id()))
            })
        };
        let offer: Offer = std::sync::Arc::new(|_: String, _: Vec<sioul_core::agentwrites::FileChange>| {});
        // Each act reads this test's own settings (`OwnSetup`), never the stand-in the process's
        // other tests share (review 69 R69-8: « Remove… » snapshots them for its Undo): a job
        // first gives the queue's thread this thread's settings and holds it until the act is
        // queued behind it, so that both run on that one thread.
        let settings = crate::backend::config_path();
        let ask = |token: &str, act: &str, args: serde_json::Value| {
            let (go, held) = std::sync::mpsc::channel::<()>();
            let own = settings.clone();
            queue.put(
                "formwrites",
                Box::new(move || {
                    crate::backend::TEST_CONFIG.with(|config| *config.borrow_mut() = Some(own));
                    let _ = held.recv_timeout(std::time::Duration::from_secs(60));
                }),
            );
            act_off(&queue, token.to_string(), act.to_string(), args.to_string(), std::sync::Arc::clone(&tell), std::sync::Arc::clone(&offer));
            let _ = go.send(());
        };
        let last = || told.lock().unwrap().last().cloned().expect("told");
        let here_now = || Persons::load(&Persons::default_path()).get(&ivy).is_some();
        ask("r1", "remove", serde_json::json!({ "id": ivy, "to_me": true }));
        assert!(queue.wait_idle(std::time::Duration::from_secs(60)));
        let (token, answer, thread) = last();
        assert_eq!((token.as_str(), answer["kind"].as_str(), answer["act"].as_str(), answer["id"].as_str(), answer["problem"].as_str()), ("r1", Some("person"), Some("remove"), Some(ivy.as_str()), Some("")), "{answer}");
        assert!(thread != here, "never on the thread that asked");
        assert!(answer["line"].as_str().is_some_and(|l| !l.is_empty()), "its line beside: {answer}");
        let undo = answer["undo"].as_str().unwrap_or_else(|| panic!("its Undo's token: {answer}")).to_string();
        assert!(!here_now(), "removed");
        ask("r2", "undo-remove", serde_json::json!({ "undo": undo }));
        assert!(queue.wait_idle(std::time::Duration::from_secs(60)));
        let (token, answer, _) = last();
        assert_eq!((token.as_str(), answer["act"].as_str(), answer["problem"].as_str()), ("r2", Some("undo-remove"), Some("")), "{answer}");
        assert!(here_now(), "put back");
        ask("r3", "remove", serde_json::json!({ "id": ME, "to_me": true }));
        assert!(queue.wait_idle(std::time::Duration::from_secs(60)));
        let (_, answer, _) = last();
        assert_eq!(answer["problem"].as_str(), Some(tr().text("person-me-stays", None).as_str()), "you stay, said as the act's problem: {answer}");
        // A letter's « Pour… »: tied, then untied, by the forms' thread.
        let letter = sioul_core::links::letter_uri("l-ivy-acts");
        let tied = || LocalLinks::load(&LocalLinks::default_path()).links.iter().any(|e| e.how == persons::ADDRESSED && [(&e.from, &e.to), (&e.to, &e.from)].into_iter().any(|(a, b)| *a == letter && *b == persons::uri(&ivy)));
        ask("r4", "letter-for", serde_json::json!({ "letter": "l-ivy-acts", "persons": serde_json::json!([ivy]).to_string() }));
        assert!(queue.wait_idle(std::time::Duration::from_secs(60)));
        let (_, answer, _) = last();
        assert_eq!((answer["act"].as_str(), answer["id"].as_str(), answer["problem"].as_str()), (Some("letter-for"), Some("l-ivy-acts"), Some("")), "{answer}");
        assert!(tied(), "the letter is for Ivy");
        ask("r5", "letter-for", serde_json::json!({ "letter": "l-ivy-acts", "persons": "[]" }));
        assert!(queue.wait_idle(std::time::Duration::from_secs(60)));
        assert!(!tied(), "and for nobody again");
        // « Make a person of “…” »: made by the forms' thread; no name, said.
        ask("r6", "make-person-of", serde_json::json!({ "name": "Rowan Acts" }));
        assert!(queue.wait_idle(std::time::Duration::from_secs(60)));
        let (_, answer, _) = last();
        assert_eq!((answer["act"].as_str(), answer["problem"].as_str()), (Some("make-person-of"), Some("")), "{answer}");
        let rowan = Persons::load(&Persons::default_path()).persons.iter().find(|p| p.name == "Rowan Acts").map(|p| p.id.clone()).expect("made");
        own.made(&rowan);
        ask("r7", "make-person-of", serde_json::json!({ "name": " " }));
        assert!(queue.wait_idle(std::time::Duration::from_secs(60)));
        assert_eq!(last().1["problem"].as_str(), Some(tr().text("person-no-name", None).as_str()));
        // « What Sioul keeps… »: its page and where its PDF goes, given beside.
        let out = own.root.join("keeps-acts");
        ask("r8", "keeps", serde_json::json!({ "id": ivy, "folder": out.display().to_string() }));
        assert!(queue.wait_idle(std::time::Duration::from_secs(60)));
        let (_, answer, _) = last();
        assert_eq!((answer["act"].as_str(), answer["problem"].as_str()), (Some("keeps"), Some("")), "{answer}");
        assert!(answer["html"].as_str().is_some_and(|h| h.contains("Ivy")) && answer["pdf"].as_str().is_some_and(|p| p.ends_with(".pdf")) && answer["folder"].is_string(), "{answer}");
        // « Ends… »: its day written; a day that does not read, said.
        ask("r9", "end", serde_json::json!({ "id": ivy, "ending": serde_json::json!({ "until": "2026-12-01", "folder": "", "take_out": false }).to_string() }));
        assert!(queue.wait_idle(std::time::Duration::from_secs(60)));
        let (_, answer, _) = last();
        assert_eq!((answer["act"].as_str(), answer["problem"].as_str(), answer["saved"].as_u64(), answer["taken_out"].as_u64()), (Some("end"), Some(""), Some(0), Some(0)), "{answer}");
        assert_eq!(Persons::load(&Persons::default_path()).get(&ivy).and_then(|p| p.until).map(|d| d.to_string()).as_deref(), Some("2026-12-01"));
        ask("r10", "end", serde_json::json!({ "id": ivy, "ending": serde_json::json!({ "until": "someday" }).to_string() }));
        assert!(queue.wait_idle(std::time::Duration::from_secs(60)));
        assert!(last().1["problem"].as_str().is_some_and(|p| !p.is_empty()), "a day that does not read, said");
        assert!(told.lock().unwrap().iter().all(|(_, _, thread)| *thread != here), "never on the thread that asked");
        let read = read_settings.lock().unwrap().clone();
        assert!(!read.is_empty() && read.iter().all(|path| *path == settings), "every act read this test's own settings, {}: {read:?}", settings.display());
    }
}
