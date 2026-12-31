// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Calendars and task lists, every field read and written by agents (step 4
//! of the plan of 12 December 2026; docs/mcp.md, "Every field"):
//! `agenda_settings` gives each one whole in `fields`; `update_calendar`
//! writes them as Agenda ⚙'s card does: its name and colour in its folder
//! (`vdir::rename_collection`, `recolour_collection`), which the next sync
//! tells its server, and what the person says of it in the configuration
//! (`[agenda.calendars."<place>"]`, through `settings::agenda_change`'s
//! checks and the agenda's own writers, in the sealed store), said in the
//! window with one Undo. `add_calendar` makes one, on this device only or
//! on an account's server, only under a name the person gave (the rule of
//! 3 December 2026: Sioul never makes a server's calendar by itself).

use super::kept::{object_of, whole};
use super::settings::{AgendaChange, agenda_change, agenda_written};
use super::tools::{Answer, Args};
use crate::{Session, one_line};
use serde_json::{Map, Value, json};
use sioul_core::agendas::{self, Agenda, Owner, OwnerFrom, Whose};
use sioul_core::agentwrites::FileChange;
use sioul_core::vdir::{self, Collection, Kind};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A calendar or a task list by its place, account/id.
fn collection_of(place: &str) -> Option<Collection> {
    vdir::collections(Kind::Calendars).into_iter().find(|c| agendas::place(c) == place)
}

/// A calendar's or a task list's whole record, as `agenda_settings` gives
/// it in `fields`: what the person said of it (`agendas::Said`), whose it
/// is and where that comes from, who sees it, what its server allows, its
/// place, name, colour, what it takes, and where it is kept.
pub(super) fn calendar_record(s: &Session, agenda: &Agenda, collection: &Collection, owners: &Owners) -> Map<String, Value> {
    let mut record = object_of(&agenda.said);
    let (owner, from) = owner_word(agenda, owners);
    record.insert("owner".into(), owner);
    record.insert("owner_from".into(), json!(from));
    record.insert("seen_by".into(), seen_by(collection, owners));
    record.insert("server_access".into(), json!(if !agenda.server_read_only { "write" } else if collection.busy_only() { "availability" } else { "read" }));
    record.insert("kind".into(), json!(if collection.takes("VTODO") && !collection.takes("VEVENT") { "list" } else { "agenda" }));
    record.insert("place".into(), json!(agenda.id));
    record.insert("display_name".into(), json!(collection.name));
    record.insert("colour".into(), json!(collection.color));
    record.insert("read_only".into(), json!(collection.read_only));
    record.insert("components".into(), json!(collection.components));
    record.insert("kept".into(), json!(collection.place(&s.config)));
    whole("calendar", record)
}

/// The record of the agenda at `place`, as it reads now; none when gone.
pub(super) fn calendar_fields(s: &Session, agenda: &Agenda, owners: &Owners) -> Value {
    collection_of(&agenda.id).map_or(Value::Null, |c| Value::Object(calendar_record(s, agenda, &c, owners)))
}

/// Whose it is as `update_calendar` takes it, and where that comes from:
/// "me", "program", a person's address, or a card's while no person of the
/// household is named; null when nothing says it here, its server's word
/// then (`owner_from`).
fn owner_word(agenda: &Agenda, owners: &Owners) -> (Value, &'static str) {
    let card = || owners.cards.get(&agenda.id).map(|uid| json!(sioul_core::links::contact_uri(uid)));
    match agenda.owner_from {
        OwnerFrom::Said => {
            let owner = match agenda.whose {
                Whose::Yours => json!("me"),
                Whose::Shared => json!("program"),
                _ if agenda.person_id.is_empty() => card().unwrap_or(Value::Null),
                _ => json!(sioul_core::persons::uri(&agenda.person_id)),
            };
            (owner, "said")
        }
        // A card's line from before the owner had words: the window gives it its words once.
        from => match card() {
            Some(card) => (card, "card"),
            None => (Value::Null, if from == OwnerFrom::Server { "server" } else { "default" }),
        },
    }
}

/// Who sees it, as its server last answered on this device: each one's
/// name there, what they may do, and the one card agents may see that has
/// that name as an address; and whether anyone with its link reads it. Null
/// while its server has not said.
fn seen_by(collection: &Collection, owners: &Owners) -> Value {
    let state = vdir::State::load(&collection.state_path());
    if !state.writers_known {
        return Value::Null;
    }
    let people: Vec<Value> = state
        .shared_with
        .iter()
        .map(|who| {
            let name = who.trim().trim_start_matches("group:");
            let contact = owners.emails.get(&name.to_lowercase()).and_then(Option::as_ref).map(|uid| sioul_core::links::contact_uri(uid));
            json!({ "name": name, "contact": contact, "access": if state.writers.contains(who) { "write" } else { "read" } })
        })
        .collect();
    json!({ "people": people, "link": state.published })
}

/// The cards read once for a whole answer, among those agents may see: the
/// one whose `FBURL` or `CALURI` line names each agenda's address, by place
/// (shared availability, design §3); and the card of each e-mail address,
/// none when several have it.
pub(super) struct Owners {
    cards: BTreeMap<String, String>,
    emails: BTreeMap<String, Option<String>>,
}

pub(super) fn owners(s: &Session) -> Owners {
    let loaded = sioul_core::links::Loaded::read(&s.config);
    let consent = super::access::of(s, &loaded);
    owners_in(s, &loaded.contacts, |uid| consent.allows(&sioul_core::links::contact_uri(uid)))
}

fn owners_in(s: &Session, contacts: &[sioul_core::contacts::Contact], seen: impl Fn(&str) -> bool) -> Owners {
    use sioul_core::contacts::address_key;
    let mut by_key: BTreeMap<String, String> = BTreeMap::new();
    let mut emails: BTreeMap<String, Option<String>> = BTreeMap::new();
    // The window's order (review 29 R29-11): a person's card first, then by UID.
    let persons = sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path());
    for card in sioul_core::together::in_owner_order(contacts, &persons).into_iter().filter(|c| seen(&c.uid)) {
        for url in card.busy_urls.iter().chain(&card.calendar_urls) {
            by_key.entry(address_key(url)).or_insert_with(|| card.uid.clone());
        }
        for email in &card.emails {
            emails.entry(email.value.trim().to_lowercase()).and_modify(|uid| if uid.as_ref() != Some(&card.uid) { *uid = None }).or_insert_with(|| Some(card.uid.clone()));
        }
    }
    let addresses = agendas::addresses(&vdir::collections(Kind::Calendars), &s.config);
    let cards = addresses.iter().filter_map(|(place, url)| by_key.get(&address_key(url)).map(|uid| (place.clone(), uid.clone()))).collect();
    Owners { cards, emails }
}

/// Every agenda and task list with its whole record, for the person's own
/// eyes (`sioul agendas`): nothing kept back.
pub(crate) fn every_record(s: &Session) -> Vec<(Agenda, Map<String, Value>)> {
    let owners = owners_in(s, &sioul_core::links::Loaded::read(&s.config).contacts, |_| true);
    let collections = vdir::collections(Kind::Calendars);
    let record = |a: Agenda| {
        let record = calendar_record(s, &a, collections.iter().find(|c| agendas::place(c) == a.id)?, &owners);
        Some((a, record))
    };
    agendas::all(&s.config).into_iter().filter_map(record).collect()
}

/// Whose an agenda is to be, checked whole before anything is written.
struct OwnerAsked {
    owner: Owner,
    /// The cards' files: the line in that person's card, out of any other.
    writes: Vec<(PathBuf, String)>,
    /// What the answer says of the cards.
    told: Vec<String>,
}

/// Whose `agenda` is made to be, as its row's menu does
/// (`together::owner_change`): the words of the configuration, and the line
/// in the owner's card. Refused, nothing written: Sioul's own copy of the
/// person's busy times; a person or a card unknown or kept from agents;
/// someone's agenda given to anyone else (what reaches an agent of it
/// follows that person's switches); a person whose health reaches agents.
/// The cards are left as they are, and the answer says so, without the
/// permission « Share your availabilities », for one of the person's own
/// agendas (its address given to whoever reads the card), for a card kept
/// from agents and for one whose address book cannot be written.
fn owner_change(s: &Session, agenda: &Agenda, persons: &sioul_core::persons::Persons, wanted: &Value) -> Result<OwnerAsked, String> {
    use sioul_core::contacts::address_key;
    use sioul_core::together::{self, OwnerRefused};
    let wanted = match text_of("owner", wanted)?.as_str() {
        mine if mine == sioul_core::persons::uri(sioul_core::persons::ME) => "me".to_string(),
        other => other.to_string(),
    };
    let nobody = || format!("“{}” is no one of the household open to agents; `persons` lists them. Nothing was changed.", one_line(&wanted));
    if !matches!(wanted.as_str(), "" | "me" | "program") && !wanted.starts_with("sioul:person/") && !wanted.starts_with("sioul:contact/") {
        return Err(format!("“owner” is me, program, a person (sioul:person/…), a contact (sioul:contact/…), or null for what its server says; not “{}”. Nothing was changed.", one_line(&wanted)));
    }
    let loaded = sioul_core::links::Loaded::read(&s.config);
    let consent = super::access::of(s, &loaded);
    let seen = |uid: &str| consent.allows(&sioul_core::links::contact_uri(uid));
    if let Some(card) = wanted.strip_prefix("sioul:contact/").and_then(|uid| loaded.contacts.iter().find(|c| c.uid == uid))
        && !seen(&card.uid)
    {
        return Err(super::access::kept("This contact"));
    }
    if let Some(id) = wanted.strip_prefix("sioul:person/")
        && !persons.persons.iter().any(|p| p.agents && p.id == id)
    {
        return Err(nobody());
    }
    let addresses = agendas::addresses(&vdir::collections(Kind::Calendars), &s.config);
    let address = addresses.get(&agenda.id).map(String::as_str);
    let change = together::owner_change(agenda, address, &loaded.contacts, persons, &wanted).map_err(|refused| match refused {
        OwnerRefused::NoCard if wanted.starts_with("sioul:person/") => nobody(),
        OwnerRefused::NoCard => format!("“owner”: no contact “{}” here; search_contacts gives contacts' addresses (sioul:contact/…). Nothing was changed.", one_line(&wanted)),
        _ => "This is Sioul's own copy of the person's busy times: it is no one's agenda. Nothing was changed.".to_string(),
    })?;
    let same = matches!(&change.owner, Owner::Person(id) if *id == agenda.person_id);
    if agenda.whose.a_person() && !same {
        return Err("This agenda is someone's own and stays theirs for agents: what reaches an agent of it follows that person's switches. The person changes whose it is in Agenda ⚙ ▸ Your agendas. Nothing was changed.".into());
    }
    if let Owner::Person(id) = &change.owner
        && !same
    {
        // A card may be a person's: they are open to agents, or nothing is written.
        let person = persons.persons.iter().find(|p| p.agents && p.id == *id).ok_or_else(|| super::access::kept("This contact"))?;
        if persons.health_open(id) {
            return Err(format!("{}'s health reaches agents: an agent never gives them another agenda, whose health would then reach agents too. The person changes whose it is in Agenda ⚙ ▸ Your agendas. Nothing was changed.", one_line(&person.name)));
        }
    }
    let mut asked = OwnerAsked { owner: change.owner, writes: change.writes, told: Vec::new() };
    if let (Some(_), Some(left)) = (change.card, &change.left) {
        asked.told.push(match left {
            OwnerRefused::ReadOnly(_) => "Their contact card is left as it is: its address book cannot be written.".into(),
            _ => "Their contact card is left as it is: this agenda has no address to write in it.".into(),
        });
    }
    if asked.writes.is_empty() {
        return Ok(asked);
    }
    let key = address.map(address_key).unwrap_or_default();
    let kept = loaded.contacts.iter().filter(|c| change.card.is_some_and(|card| card.uid == c.uid) || c.busy_urls.iter().chain(&c.calendar_urls).any(|u| address_key(u) == key)).any(|c| !seen(&c.uid));
    let why = if !sioul_core::agents::Access::of(&s.config).opens(sioul_core::agents::Protection::ShareAvailability) {
        Some("writing an agenda's address into a card gives it to whoever reads the card, which needs the person's special permission “Share your availabilities” (Settings ▸ AI agents)")
    } else if change.card.is_some() && agenda.whose == Whose::Yours {
        Some("an agent never writes the address of one of the person's own agendas into a card")
    } else if kept {
        Some("one of them is kept from agents")
    } else {
        None
    };
    if let Some(why) = why {
        asked.writes.clear();
        asked.told.push(format!("The contact cards are left as they are: {why}. Sioul's settings alone say whose it is."));
    } else if let Some(card) = change.card {
        // Who reads the card it goes into, when its book is shared.
        asked.told.extend(together::audience_line(&s.tr, &card.name, &sioul_core::contacts::book_seen_by(Path::new(&card.key))));
    }
    Ok(asked)
}

/// Whether its name and colour are the person's to change, as Agenda ⚙'s
/// card offers it: one of this device's own, one made here not sent yet,
/// or one its server says is the person's; never one it lets be read only.
fn own(agenda: &Agenda, collection: &Collection) -> bool {
    let state = vdir::State::load(&collection.state_path());
    let yours = collection.account == vdir::LOCAL || state.pending || state.owned == Some(true);
    yours && !agenda.server_read_only && !collection.read_only
}

/// A field's value as a text, trimmed; null as "".
fn text_of(key: &str, value: &Value) -> Result<String, String> {
    match value {
        Value::String(text) => Ok(text.trim().to_string()),
        Value::Null => Ok(String::new()),
        _ => Err(format!("“{key}” is a text.")),
    }
}

/// A colour as Agenda ⚙ takes it: #rrggbb, or "" for none.
fn colour_of(text: &str) -> Result<String, String> {
    let ok = text.is_empty() || (text.len() == 7 && text.starts_with('#') && text[1..].chars().all(|c| c.is_ascii_hexdigit()));
    if ok { Ok(text.to_ascii_lowercase()) } else { Err(format!("“colour” is a colour as #rrggbb, or null for none; not “{}”.", one_line(text))) }
}

/// What `fields` asks of an agenda, checked before anything is written.
#[derive(Default)]
struct Asked {
    name: Option<String>,
    colour: Option<String>,
    said: Vec<AgendaChange>,
    standing: Vec<(sioul_core::holders::Kind, Option<sioul_core::holders::Who>)>,
}

/// Each field changed, checked as Agenda ⚙'s card checks it: a name; a
/// colour; whose it is, its person, what it is for and busy time as
/// agenda_settings checks them; all day or outside work; read and write,
/// read or availability; its tasks in the plan or not; its events' titles
/// shown or not; a child's other parent, how they answer, who usually takes
/// each kind of event, for a child's agenda alone.
fn asked(agenda: &Agenda, persons: &sioul_core::persons::Persons, changed: &Map<String, Value>) -> Result<Asked, String> {
    use sioul_core::holders::{Kind as Of, Who};
    let mut asked = Asked::default();
    // The agenda as it will be once `whose` is written: its person and a child's fields are
    // checked against it, so that one change says whose it is and who, as Agenda ⚙'s card does.
    let mut will_be = agenda.clone();
    if let Some(whose) = changed.get("whose").map(|v| text_of("whose", v)).transpose()?.as_deref().and_then(Whose::parse) {
        will_be.whose = whose;
    }
    let child_only = |key: &str| -> Result<(), String> {
        if will_be.whose == Whose::Child { Ok(()) } else { Err(format!("“{key}” is a child's agenda's: this one is not (whose).")) }
    };
    for (key, value) in changed {
        match key.as_str() {
            "display_name" => {
                let name = one_line(&text_of(key, value)?);
                if name.is_empty() {
                    return Err("“display_name” is its name: never empty.".into());
                }
                asked.name = Some(name);
            }
            "colour" => asked.colour = Some(colour_of(&text_of(key, value)?)?),
            "whose" | "area" | "busy_time" => asked.said.push(agenda_change(agenda, persons, key, &text_of(key, value)?)?),
            "person" => asked.said.push(agenda_change(&will_be, persons, key, &text_of(key, value)?)?),
            "reaches" => {
                let text = text_of(key, value)?;
                let word = if text.is_empty() { String::new() } else { agendas::Reaches::parse(&text).map(|r| r.id().to_string()).ok_or("“reaches” is all-day or outside-work, or null.")? };
                asked.said.push(AgendaChange::Field("reaches", word));
            }
            "access" => {
                let text = text_of(key, value)?;
                let word = if text.is_empty() { String::new() } else { agendas::Access::parse(&text).map(|a| a.id().to_string()).ok_or("“access” is write, read or availability, or null.")? };
                asked.said.push(AgendaChange::Field("access", word));
            }
            "titles" => {
                let text = text_of(key, value)?.to_ascii_lowercase();
                if !matches!(text.as_str(), "" | "shown") {
                    return Err("“titles” is shown, or null for plain busy bands.".into());
                }
                asked.said.push(AgendaChange::Field("titles", text));
            }
            "plan" => {
                let text = text_of(key, value)?.to_ascii_lowercase();
                let word = match text.as_str() {
                    "" | "yes" => String::new(),
                    "no" => "no".to_string(),
                    _ => return Err("“plan” is no (its tasks kept out of the plan), or null.".into()),
                };
                asked.said.push(AgendaChange::Field("plan", word));
            }
            "what_comes" => {
                let text = text_of(key, value)?.to_ascii_lowercase();
                let word = match text.as_str() {
                    "" | "yes" => String::new(),
                    "no" => "no".to_string(),
                    _ => return Err("“what_comes” is no (its events left out of What comes), or null.".into()),
                };
                asked.said.push(AgendaChange::Field("what_comes", word));
            }
            "parent" => {
                child_only(key)?;
                asked.said.push(AgendaChange::Field("parent", one_line(&text_of(key, value)?)));
            }
            "parent_address" => {
                child_only(key)?;
                let address = text_of(key, value)?.trim_start_matches("mailto:").trim().to_string();
                if !address.is_empty() && (!address.contains('@') || address.contains(char::is_whitespace)) {
                    return Err(format!("“parent_address” is an e-mail address; not “{}”.", one_line(&address)));
                }
                asked.said.push(AgendaChange::Field("parent_address", address));
            }
            "parent_answers" => {
                child_only(key)?;
                let text = text_of(key, value)?;
                let word = if text.is_empty() { String::new() } else { agendas::Answers::parse(&text).map(|a| a.id().to_string()).ok_or("“parent_answers” is sioul or mail, or null.")? };
                asked.said.push(AgendaChange::Field("parent_answers", word));
            }
            "parent_person" => {
                child_only(key)?;
                let text = text_of(key, value)?;
                let id = if text.is_empty() { String::new() } else { super::settings::person_named(persons, Whose::Parent, &text)?.id.clone() };
                asked.said.push(AgendaChange::Field("parent_person", id));
            }
            "holders" => {
                child_only(key)?;
                let wanted: BTreeMap<String, String> = if value.is_null() { BTreeMap::new() } else { super::fields::read("holders", value)? };
                for (kind, who) in &wanted {
                    let of = Of::parse(kind).ok_or_else(|| format!("“holders”: {} is no kind of a child's event ({}).", one_line(kind), Of::ALL.iter().map(|k| k.id()).collect::<Vec<_>>().join(", ")))?;
                    let who = Who::parse(who).ok_or_else(|| format!("“holders”: {} is me or other.", one_line(who)))?;
                    if agenda.said.holders.get(of.id()).map(String::as_str) != Some(who.id()) {
                        asked.standing.push((of, Some(who)));
                    }
                }
                for kind in agenda.said.holders.keys().filter(|k| !wanted.contains_key(*k)) {
                    if let Some(of) = Of::parse(kind) {
                        asked.standing.push((of, None));
                    }
                }
            }
            other => return Err(format!("“{}” is not written here.", one_line(other))),
        }
    }
    Ok(asked)
}

/// A child's, a partner's or another parent's agenda given its person by the
/// name it says, found in the household or made there, as the window does
/// once whose it is, its name or a child's other parent changes
/// (`persons::tie_role`): the agenda's key written beside the name. A key
/// stays, even one that names nobody here (a person deleted, or not arrived
/// yet): never given to a namesake by the agenda's name (docs/persons.md,
/// review 65 R65-1). The household's store as changed, for Undo; none when
/// it did not change.
fn tie_role(path: &Path, place: &str) -> Result<Option<FileChange>, String> {
    use sioul_core::persons::{self, Persons, Relation};
    let config = sioul_core::config::Config::load(path)?;
    let Some(said) = config.agenda.calendars.get(place) else { return Ok(None) };
    let relation = match said.whose_word() {
        Some(Whose::Child) => Relation::Child,
        Some(Whose::Partner) => Relation::Partner,
        Some(Whose::Parent) => Relation::OtherParent,
        _ => return Ok(None),
    };
    let text = |field: &Option<String>| field.as_deref().map(str::trim).unwrap_or_default().to_string();
    let mut wanted = vec![("person", relation, text(&said.name), text(&said.person))];
    if relation == Relation::Child {
        wanted.push(("parent_person", Relation::OtherParent, text(&said.parent), text(&said.parent_person)));
    }
    let store = Persons::default_path();
    let before = crate::files::read_to_string(&store).ok();
    for (field, relation, name, key) in wanted {
        if name.is_empty() || !key.is_empty() {
            continue;
        }
        if let Some(id) = persons::change(&store, |all| all.for_role(relation, &name))? {
            agendas::set_field(path, place, field, &id)?;
        }
    }
    let change = FileChange::of(&store, before);
    Ok((change.before != change.after).then_some(change))
}

/// Changes a calendar's or a task list's fields, as Agenda ⚙'s card does.
pub fn update_calendar(s: &Session, args: &Args) -> Result<Answer, String> {
    update_calendar_with(s, args, super::settings::writable_config)
}

/// `update_calendar`, its configuration found by `config` (the default
/// profile's, in the sealed store; a test's own).
pub(super) fn update_calendar_with(s: &Session, args: &Args, config: impl FnOnce(&Session) -> Result<PathBuf, String>) -> Result<Answer, String> {
    let place = args.needed("calendar")?;
    let given = super::fields::given(args)?.ok_or("update_calendar needs “fields”, as agenda_settings gives them.")?;
    let (open, kept, persons) = super::access::open_agendas(s);
    let Some(agenda) = open.iter().find(|a| a.id == place) else {
        return Err(if kept.contains(&place) { super::access::kept(&place) } else { format!("Sioul has no agenda “{}”; agenda_settings gives them by their place (account/id).", one_line(&place)) });
    };
    let collection = collection_of(&place).ok_or_else(|| format!("No calendar nor task list at “{}” any more; nothing was changed.", one_line(&place)))?;
    let owners = owners(s);
    let record = calendar_record(s, agenda, &collection, &owners);
    let mut changed = super::fields::changed("calendar", &record, &given)?;
    if changed.is_empty() {
        return Ok(Answer { text: super::settings::told(None), data: json!({ "calendar": place, "changed": false, "fields": record }) });
    }
    // Whose it is, as its row's menu gives it: checked whole before anything is written.
    let owner = match changed.remove("owner") {
        Some(_) if changed.contains_key("whose") || changed.contains_key("person") => return Err("“owner” says whose it is on its own: give it without whose or person. Nothing was changed.".into()),
        Some(wanted) => Some(owner_change(s, agenda, &persons, &wanted)?),
        None => None,
    };
    // A child's fields given with their owner are checked against whose it will be.
    let mut will_be = agenda.clone();
    match owner.as_ref().map(|o| &o.owner) {
        Some(Owner::Person(id)) => will_be.whose = persons.get(id).and_then(|p| Whose::of_relation(p.relation())).unwrap_or(Whose::Someone),
        Some(Owner::Contact(_)) => will_be.whose = Whose::Someone,
        Some(Owner::Me) => will_be.whose = Whose::Yours,
        Some(Owner::Program) => will_be.whose = Whose::Shared,
        Some(Owner::Unsaid) | None => {}
    }
    let asked = asked(&will_be, &persons, &changed)?;
    if (asked.name.is_some() || asked.colour.is_some()) && !own(agenda, &collection) {
        return Err(format!("{} Nothing was changed.", s.tr.text("agenda-not-yours-to-change", None)));
    }
    // The configuration first found: refused there (no sealed store), nothing is written at all.
    let path = if owner.is_none() && asked.said.is_empty() && asked.standing.is_empty() { None } else { Some(config(s)?) };
    // Its folder's name and colour, then the configuration: one change, one Undo.
    let watched = [collection.dir.join("displayname"), collection.dir.join("color"), collection.state_path()];
    let before: Vec<Option<String>> = watched.iter().map(|p| crate::files::read_to_string(p).ok()).collect();
    if let Some(name) = &asked.name {
        vdir::rename_collection(&collection, name)?;
    }
    if let Some(colour) = &asked.colour {
        vdir::recolour_collection(&collection, colour)?;
    }
    let mut files: Vec<FileChange> = watched.iter().zip(before).map(|(path, was)| FileChange::of(path, was)).collect();
    if let Some(path) = &path {
        let was = crate::files::read_to_string(path).ok();
        // Whose it is first: a card that cannot be written then takes it back, as in the window.
        let mut written = match &owner {
            None => Ok(()),
            Some(o) => agendas::set_owner(path, &agenda.id, &o.owner, &persons).and_then(|()| {
                let cards = sioul_core::composed::Change { written: o.writes.clone(), ..sioul_core::composed::Change::default() };
                match cards.write() {
                    Ok(cards) => {
                        files.extend(cards);
                        Ok(())
                    }
                    Err(problem) => {
                        let _ = agendas::restore_owner(path, &agenda.id, &agenda.said);
                        Err(problem)
                    }
                }
            }),
        }
        .and_then(|()| asked.said.iter().try_for_each(|change| agenda_written(s, path, &agenda.id, change)))
        .and_then(|()| asked.standing.iter().try_for_each(|(kind, who)| agendas::set_standing(path, &agenda.id, *kind, *who)));
        // Whose it is, its person or a child's other parent changed: its person found or made, as the window does.
        if written.is_ok() && changed.keys().any(|k| matches!(k.as_str(), "whose" | "person" | "parent")) {
            match tie_role(path, &agenda.id) {
                Ok(store) => files.extend(store),
                Err(e) => written = Err(e),
            }
        }
        files.push(FileChange::of(path, was));
        if let Err(e) = written {
            // What was written before the refusal is said, with its Undo.
            files.retain(|f| f.before != f.after);
            if !files.is_empty() {
                super::items::say_in_window(s.say("agent-calendar-changed", &[("name", one_line(&agenda.name))]), files);
            }
            return Err(e);
        }
    }
    files.retain(|f| f.before != f.after);
    if files.is_empty() {
        return Ok(Answer { text: super::settings::told(None), data: json!({ "calendar": place, "changed": false, "fields": record }) });
    }
    let line = s.say("agent-calendar-changed", &[("name", one_line(&agenda.name))]);
    super::items::say_in_window(line.clone(), files);
    let mut text = format!("{line} Sioul's window says so, with Undo.");
    for told in owner.iter().flat_map(|o| &o.told) {
        text.push(' ');
        text.push_str(told);
    }
    if asked.name.is_some() || asked.colour.is_some() {
        text.push_str(" Its next sync tells its server.");
    }
    // As it reads now, the configuration written read again: kept from agents now (a child's,
    // a partner's, a parent's or someone's agenda that names no one open to agents), said plainly.
    let now = path.as_ref().and_then(|p| sioul_core::config::Config::load(p).ok());
    let config = now.as_ref().unwrap_or(&s.config);
    let (open, ..) = super::access::open_agendas_in(config);
    let Some(agenda) = open.iter().find(|a| a.id == place) else {
        text.push_str(" This agenda is now kept from agents: it names no one of the household open to agents. It reaches agents again once the person names whose it is (person) and opens that person to agents on their page.");
        return Ok(Answer { text, data: json!({ "calendar": place, "changed": true, "kept_from_agents": true, "fields": Value::Null }) });
    };
    let fields = collection_of(&place).map_or(Value::Null, |c| Value::Object(calendar_record(s, agenda, &c, &super::calendars::owners(s))));
    Ok(Answer { text, data: json!({ "calendar": place, "changed": true, "kept_from_agents": false, "fields": fields }) })
}

/// Makes a calendar or a task list, as Agenda ⚙'s “New agenda” does
/// (`servers::make`): on this device only, or on an account's server, which
/// the next sync makes it on; only under the name the person gave, never
/// one an agent chose (the rule of 3 December 2026). Said in the window; it
/// is taken out from Agenda ⚙, as one the person made.
pub fn add_calendar(s: &Session, args: &Args) -> Result<Answer, String> {
    let name = args.line("name")?.unwrap_or_default();
    if name.is_empty() {
        return Err("A calendar or a task list is made only under the name the person typed (`name`): Sioul never makes one by itself, on a server above all, nor names one for the person. Nothing was made.".into());
    }
    let account = args.needed("account")?;
    if ![vdir::LOCAL, vdir::ALONE].contains(&account.as_str()) && !s.config.accounts.iter().any(|a| a.id == account && a.is_dav()) {
        return Err(format!("{} (\"local\", \"local:alone\", or a calendars account's id.) Nothing was made.", s.tr.text("agenda-new-no-account", None)));
    }
    let events = if args.has("events") { args.flag("events")? } else { true };
    let tasks = args.flag("tasks")?;
    if !events && !tasks {
        return Err("A calendar takes events, tasks, or both: give events or tasks. Nothing was made.".into());
    }
    let google = s.config.every_account().find(|a| a.id == account).is_some_and(|a| a.auth.as_deref() == Some("google"));
    // Google's calendars hold events; its task lists are Google Tasks', as the window says.
    let components: Vec<&str> = match (events, tasks) {
        (true, true) if google => vec!["VEVENT"],
        (true, true) => vec!["VEVENT", "VTODO"],
        (false, true) => vec!["VTODO"],
        _ => vec!["VEVENT"],
    };
    let colour = match args.text("colour")? {
        Some(text) => Some(colour_of(&text)?).filter(|c| !c.is_empty()),
        None => None,
    };
    let made = vdir::create(Kind::Calendars, &account, &name, colour.as_deref(), &components)?;
    let place = agendas::place(&made);
    let line = s.say("agent-calendar-made", &[("name", one_line(&name))]);
    // Said, with no Undo: a calendar made is taken out in Agenda ⚙, as one the person made.
    super::items::say_in_window(line.clone(), Vec::new());
    let where_kept = if account == vdir::ALONE { "It is kept on this computer only: the sharing between the person's devices never carries it.".to_string() } else if account == vdir::LOCAL { "It is kept in Sioul alone, on no server; the sharing between the person's devices carries it when it is on.".to_string() } else { "Its account's next sync makes it on its server.".to_string() };
    let fields = calendar_fields(s, &agendas::agenda_of(&made, &s.config), &owners(s));
    Ok(Answer { text: format!("{line} {where_kept}"), data: json!({ "calendar": place, "changed": true, "fields": fields }) })
}
