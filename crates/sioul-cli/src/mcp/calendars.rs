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
use sioul_core::agendas::{self, Agenda, Whose};
use sioul_core::agentwrites::FileChange;
use sioul_core::vdir::{self, Collection, Kind};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A calendar or a task list by its place, account/id.
fn collection_of(place: &str) -> Option<Collection> {
    vdir::collections(Kind::Calendars).into_iter().find(|c| agendas::place(c) == place)
}

/// A calendar's or a task list's whole record, as `agenda_settings` gives
/// it in `fields`: what the person said of it (`agendas::Said`), its place,
/// name, colour, what it takes, and where it is kept.
pub(super) fn calendar_record(s: &Session, agenda: &Agenda, collection: &Collection, owners: &Owners) -> Map<String, Value> {
    let mut record = object_of(&agenda.said);
    record.insert("owner".into(), owners.0.get(&agenda.id).map_or(Value::Null, |uid| json!(sioul_core::links::contact_uri(uid))));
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

/// Whose each agenda is as a card, by place (shared availability, design
/// §3): the card whose `FBURL` or `CALURI` line names the agenda's address,
/// among the cards agents may see; read once for a whole answer.
pub(super) struct Owners(BTreeMap<String, String>);

pub(super) fn owners(s: &Session) -> Owners {
    let loaded = sioul_core::links::Loaded::read(&s.config);
    let consent = super::access::of(s, &loaded);
    owners_in(s, &loaded.contacts, &consent)
}

fn owners_in(s: &Session, contacts: &[sioul_core::contacts::Contact], consent: &sioul_core::consent::Consent) -> Owners {
    use sioul_core::contacts::address_key;
    let mut by_key: BTreeMap<String, String> = BTreeMap::new();
    for card in contacts.iter().filter(|c| consent.allows(&sioul_core::links::contact_uri(&c.uid))) {
        for url in card.busy_urls.iter().chain(&card.calendar_urls) {
            by_key.entry(address_key(url)).or_insert_with(|| card.uid.clone());
        }
    }
    let addresses = agendas::addresses(&vdir::collections(Kind::Calendars), &s.config);
    Owners(addresses.iter().filter_map(|(place, url)| by_key.get(&address_key(url)).map(|uid| (place.clone(), uid.clone()))).collect())
}

/// The cards written so that `agenda` is `wanted`'s (`sioul:contact/<UID>`,
/// its UID, or null for nobody): the line (`FBURL` for an agenda read for
/// its availability, else `CALURI`) added in that card, and taken out of any
/// other card that names the agenda. Checked whole before anything is
/// written: refused for one of your own agendas or a mirror (an agent never
/// shares your availability), an agenda with no address (kept on this device
/// only), a card unknown or kept from agents, a card in an address book that
/// cannot be written.
fn owner_change(s: &Session, agenda: &Agenda, wanted: &Value) -> Result<sioul_core::composed::Change, String> {
    use sioul_core::contacts::{self, CalendarLine, address_key};
    if agenda.mirror || (agenda.whose == Whose::Yours && !agenda.read_only()) {
        return Err("“owner” is for another person's agenda: this one is yours (or a calendar of busy blocks Sioul keeps for your availability), and an agent never writes your own agenda's address into a card. Nothing was changed.".into());
    }
    let wanted = text_of("owner", wanted)?;
    let addresses = agendas::addresses(&vdir::collections(Kind::Calendars), &s.config);
    let address = addresses.get(&agenda.id).cloned().ok_or("“owner”: this agenda has no address to write in a card (it is kept on this device only). Nothing was changed.")?;
    let loaded = sioul_core::links::Loaded::read(&s.config);
    let consent = super::access::of(s, &loaded);
    let card_of = |uid: &str| -> Result<(sioul_core::contacts::Contact, PathBuf, String), String> {
        let uri = if uid.starts_with("sioul:contact/") { uid.to_string() } else { sioul_core::links::contact_uri(uid) };
        let card = contacts::card_named(&loaded.contacts, &uri).cloned().ok_or_else(|| format!("“owner”: no contact “{}” here; search_contacts gives contacts' addresses (sioul:contact/…).", one_line(uid)))?;
        if !consent.allows(&sioul_core::links::contact_uri(&card.uid)) {
            return Err(super::access::kept("This contact"));
        }
        let path = PathBuf::from(&card.key);
        if card.read_only || vdir::address_book_read_only(&path) == Some(true) {
            return Err(s.tr.text("contact-read-only", None));
        }
        let text = crate::files::read_to_string(&path).map_err(|e| e.to_string())?;
        Ok((card, path, text))
    };
    let key = address_key(&address);
    let new = if wanted.is_empty() { None } else { Some(card_of(&wanted)?) };
    let mut change = sioul_core::composed::Change::default();
    for card in loaded.contacts.iter().filter(|c| c.busy_urls.iter().chain(&c.calendar_urls).any(|u| address_key(u) == key)) {
        if new.as_ref().is_some_and(|(n, ..)| n.uid == card.uid) {
            continue;
        }
        let (_, path, text) = card_of(&card.uid)?;
        let mut out = text.clone();
        for line in [CalendarLine::Busy, CalendarLine::Calendar] {
            for url in card.busy_urls.iter().chain(&card.calendar_urls).filter(|u| address_key(u) == key) {
                out = contacts::with_calendar_line(&out, line, url, false).unwrap_or(out);
            }
        }
        change.written.push((path, out));
    }
    if let Some((card, path, text)) = new {
        let line = CalendarLine::for_access(agenda.access);
        let other = if line == CalendarLine::Busy { CalendarLine::Calendar } else { CalendarLine::Busy };
        // The other line of the same address goes: one agenda is read one way.
        let mut out = text;
        for url in card.busy_urls.iter().chain(&card.calendar_urls).filter(|u| address_key(u) == key) {
            out = contacts::with_calendar_line(&out, other, url, false).unwrap_or(out);
        }
        out = contacts::with_calendar_line(&out, line, &address, true).unwrap_or(out);
        change.written.push((path, out));
    }
    change.written.retain(|(path, text)| crate::files::read_to_string(path).ok().as_deref() != Some(text.as_str()));
    Ok(change)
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
/// (`persons::tie_role`): the agenda's key written beside the name. The
/// household's store as changed, for Undo; none when it did not change.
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
    let known = Persons::load(&store);
    for (field, relation, name, key) in wanted {
        if name.is_empty() || (!key.is_empty() && known.get(&key).is_some()) {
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
    // Whose it is as a card: the lines in the cards, checked whole before anything is written.
    let owner = changed.remove("owner").map(|wanted| owner_change(s, agenda, &wanted)).transpose()?;
    let asked = asked(agenda, &persons, &changed)?;
    if (asked.name.is_some() || asked.colour.is_some()) && !own(agenda, &collection) {
        return Err(format!("{} Nothing was changed.", s.tr.text("agenda-not-yours-to-change", None)));
    }
    // The configuration first found: refused there (no sealed store), nothing is written at all.
    let path = if asked.said.is_empty() && asked.standing.is_empty() { None } else { Some(config(s)?) };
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
    if let Some(owner) = owner.filter(|c| !c.is_empty()) {
        files.extend(owner.write()?);
    }
    if let Some(path) = &path {
        let was = crate::files::read_to_string(path).ok();
        let mut written = asked.said.iter().try_for_each(|change| agenda_written(s, path, &agenda.id, change)).and_then(|()| asked.standing.iter().try_for_each(|(kind, who)| agendas::set_standing(path, &agenda.id, *kind, *who)));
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
    if account != vdir::LOCAL && !s.config.accounts.iter().any(|a| a.id == account && a.is_dav()) {
        return Err(format!("{} (\"local\", or a calendars account's id.) Nothing was made.", s.tr.text("agenda-new-no-account", None)));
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
    let where_kept = if account == vdir::LOCAL { "It is kept on this computer only.".to_string() } else { "Its account's next sync makes it on its server.".to_string() };
    let fields = calendar_fields(s, &agendas::agenda_of(&made, &s.config), &owners(s));
    Ok(Answer { text: format!("{line} {where_kept}"), data: json!({ "calendar": place, "changed": true, "fields": fields }) })
}
