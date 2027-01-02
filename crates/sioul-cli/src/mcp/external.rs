// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! External invoices for agents (docs/mcp.md, "External invoices"): the
//! invoices an extension brought from a service (`invoice::external`), read
//! with every field of their record, their ties and what is at odds; the
//! person's own fields written (its client, project and appointment, "not
//! this one", a note), each change said in the window with Undo. The
//! service's fields are the service's: changed there, never here. Kept from
//! agents as an invoice is: its project closed (or none while things outside
//! projects are closed), its address kept, or its client's file holding a
//! health mark.

use super::access;
use super::tools::{Answer, Args};
use crate::Session;
use serde_json::{Map, Value, json};
use sioul_core::agentwrites::FileChange;
use sioul_core::clients::for_invoices::HealthRead;
use sioul_core::consent::Consent;
use sioul_core::invoice::{self, external};
use sioul_core::invoice::external::ties::{self, Tie, Ties, World};
use sioul_core::links::{self, Loaded};

/// This device's id, as the life files name it.
fn device() -> String {
    sioul_sync::share::Here::load(&sioul_core::config::state_dir()).id
}

/// The project ids a tie names (the hand's or the one found).
fn project_of(found: &Ties) -> Vec<String> {
    found.project.one().map(links::id_of).into_iter().collect()
}

/// Every client an external invoice may be for, by id: the one tied (by
/// the person or a rule), each offered (by proof or a name), the one its
/// customer's proof names and the one a rule found, even where the person
/// said "not this one" since: whatever the presets did or did not do yet.
fn clients_of(record: &external::Record, found: &Ties, world: &World) -> std::collections::BTreeSet<String> {
    let address = record.address();
    let mut clients: std::collections::BTreeSet<String> = match &found.client {
        Tie::Hand(one) | Tie::Found(one) => [one.clone()].into(),
        Tie::Offered(all) => all.iter().cloned().collect(),
        Tie::None => Default::default(),
    };
    clients.extend(ties::proven_client(record, world));
    clients.extend(world.hand_client.get(&address).cloned());
    let prefix = sioul_core::clients::address::PREFIX;
    clients.extend(world.found.get(&address).into_iter().flatten().filter_map(|a| a.strip_prefix(prefix)).map(str::to_string));
    clients
}

/// Whether an agent may read and write it: its address not kept, every
/// project it is in open (none: while things outside projects are open),
/// and no client it may be for holding a health mark in its file: tied,
/// found by its customer's card or only offered, the presets on or off
/// (`clients_of`), nor the client holding the card it bills; the clients as `read`.
fn allowed(consent: &Consent, record: &external::Record, found: &Ties, world: &World, read: &HealthRead) -> bool {
    allowed_by(consent, record, found, world, &|reference, card| read.at_issue(reference, card, None))
}

/// `allowed`, the health of a client asked of `health` (a client's address
/// and no card, or no address and a card's UID: `protect::health_at_issue`).
fn allowed_by(consent: &Consent, record: &external::Record, found: &Ties, world: &World, health: &dyn Fn(&str, &str) -> bool) -> bool {
    let address = record.address();
    let mut projects: Vec<String> = project_of(found);
    projects.extend(consent.projects_of(&address));
    if !consent.allows(&address) || !consent.allows_projects(projects.iter().map(String::as_str)) {
        return false;
    }
    let card = (!found.contact.is_empty()).then(|| found.contact.clone()).or_else(|| world.cards.get(&record.customer).cloned());
    let marked = clients_of(record, found, world).iter().any(|id| health(&sioul_core::clients::address::client_uri(id), "")) || card.is_some_and(|card| health("", &card));
    !marked
}

/// The addresses of the external invoices kept for a client's health, as
/// `allowed` tells it: what `access::of` adds to the consent, so that no
/// other tool names one (`links`, a describe). Every one while who the
/// clients are cannot be told.
pub(super) fn kept(loaded: &Loaded) -> std::collections::BTreeSet<String> {
    let records = external::all_in(&invoice::folder());
    if records.is_empty() {
        return Default::default();
    }
    // The clients read once, whatever the number of their invoices.
    let read = HealthRead::of(&sioul_core::clients::for_invoices::opening());
    let world = ties::world(loaded, &invoice::folder(), &records, None);
    kept_among(&records, &world, read.blind(), &|reference, card| read.at_issue(reference, card, None))
}

/// `kept`, the health of a client asked of `health` as `allowed_by` does;
/// `blind` while who the clients are cannot be told whole.
fn kept_among(records: &[external::Record], world: &World, blind: bool, health: &dyn Fn(&str, &str) -> bool) -> std::collections::BTreeSet<String> {
    let open = Consent::new(&[], true);
    records.iter().filter(|r| blind || !allowed_by(&open, r, &ties::ties(r, world, &[], None), world, health)).map(external::Record::address).collect()
}

/// Every external invoice with its ties, as the world says now.
fn read_all(s: &Session, loaded: &Loaded) -> (Vec<(external::Record, Ties)>, World) {
    let dir = invoice::folder();
    let records = external::all_in(&dir);
    let pattern = invoice::life::pattern_of(&s.config.invoice, invoice::Kind::Invoice).ok();
    let world = ties::world(loaded, &dir, &records, pattern.as_ref());
    let tied = records
        .iter()
        .map(|r| {
            let others: Vec<external::Record> = records.iter().filter(|o| o.extension == r.extension && o.key != r.key).cloned().collect();
            let pdf = (r.factur_x && external::kept_file_matches(&dir, r)).then(|| crate::files::read(external::pdf_path(&dir, &r.extension, &r.key)).ok()).flatten();
            (r.clone(), ties::ties(r, &world, &others, pdf.as_deref()))
        })
        .collect();
    (tied, world)
}

/// A tie as agents read it: how it is known, and what it names.
fn tie_value(tie: &Tie) -> Value {
    match tie {
        Tie::None => json!({ "tie": "none", "items": [] }),
        Tie::Hand(one) | Tie::Found(one) => json!({ "tie": tie.word(), "items": [one] }),
        Tie::Offered(all) => json!({ "tie": "offered", "items": all }),
    }
}

/// A conflict in words, for agents (English, as every tool's text).
fn conflict_words(conflict: &ties::Conflict, source: &str) -> String {
    use ties::Conflict as C;
    match conflict {
        C::OtherClient { billed, tied } => format!("{source} bills client {billed}, but the person tied it to client {tied}."),
        C::SharedCard { card } => format!("Two customers of {source} are on one card ({card})."),
        C::SameNumber { number } => format!("Number {number} is also one of the person's own invoices'."),
        C::SameShape => "Its number has the shape of the person's own: Sioul never gives a number it holds.".into(),
        C::Gone => format!("It is no longer in {source}; a numbered invoice stays, marked so."),
        C::NoFile => format!("Its PDF could not be fetched yet; the next refresh asks {source} again."),
        C::NotFacturX => format!("{source} says it carries Factur-X data, but its PDF holds none."),
    }
}

/// Every field agents read of one external invoice (`fields::readable("external-invoice")`).
fn fields_of(record: &external::Record, found: &Ties, world: &World, lives: &invoice::lives::Lives) -> Map<String, Value> {
    let address = record.address();
    let source = sioul_core::extensions::category(&record.extension);
    let mut out = match serde_json::to_value(record) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    };
    out.remove("format");
    // Every field of the record, an empty one included: each the service's.
    let empty = |out: &mut Map<String, Value>, key: &str, value: Value| {
        out.entry(key.to_string()).or_insert(value);
    };
    for key in ["number", "state", "date", "due", "service_from", "service_to", "currency", "total", "before_tax", "tax", "left", "label", "customer", "customer_name", "credits", "external_reference", "purchase_order", "e_invoicing", "updated", "file_name", "file_sha256", "file_updated"] {
        empty(&mut out, key, json!(""));
    }
    for key in ["draft", "paid", "factur_x", "gone"] {
        empty(&mut out, key, json!(false));
    }
    empty(&mut out, "paid_on", json!([]));
    empty(&mut out, "lines", json!([]));
    let dir = invoice::folder();
    out.insert("address".into(), json!(address));
    out.insert("source".into(), json!(source));
    out.insert("status".into(), json!(external::status(record)));
    out.insert("has_file".into(), json!(external::kept_file_matches(&dir, record)));
    out.insert("client".into(), tie_value(&found.client));
    out.insert("contact".into(), json!(found.contact));
    out.insert("project".into(), tie_value(&found.project));
    out.insert("event".into(), tie_value(&found.event));
    let not_this: Vec<&String> = world.refused.iter().filter(|(invoice, _)| *invoice == address).map(|(_, other)| other).collect();
    out.insert("not_this".into(), json!(not_this));
    out.insert("others".into(), json!(found.others));
    out.insert("conflicts".into(), json!(found.conflicts.iter().map(|c| conflict_words(c, &source)).collect::<Vec<_>>()));
    out.insert("note".into(), json!(lives.notes.get(&address).cloned().unwrap_or_default()));
    out
}

/// One line of the list.
fn line_of(s: &Session, record: &external::Record) -> String {
    let source = sioul_core::extensions::category(&record.extension);
    let name = if record.number.is_empty() { format!("{source} draft") } else { format!("{source} {}", record.number) };
    let amount = external::cents(&record.total).map(|c| s.tr.money_in(sioul_core::money::Money(c), if record.currency.is_empty() { "EUR" } else { &record.currency })).unwrap_or_default();
    let words = match external::status(record) {
        "draft" => "a draft at the service, not numbered",
        "unpaid" => "not paid yet",
        "partly-paid" => "partly paid",
        "paid" => "paid",
        "cancelled" => "cancelled",
        "other" => "in another state at the service",
        _ => "a credit note",
    };
    let gone = if record.gone { " · no longer at the service" } else { "" };
    format!("{name} · {} · {} · {amount} · {words}{gone} · {}", if record.date.is_empty() { "—" } else { record.date.as_str() }, crate::one_line(&record.customer_name), record.address())
}

/// `external_invoices`: every external invoice, newest first, each with
/// every field; or one, by its `address`.
pub fn external_invoices(s: &Session, args: &Args) -> Result<Answer, String> {
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let (all, world) = read_all(s, &loaded);
    let lives = invoice::lives::Lives::load(&invoice::folder());
    let read = HealthRead::of(&sioul_core::clients::for_invoices::opening());
    if let Some(address) = args.text("address")? {
        let (record, found) = all.iter().find(|(r, _)| r.address() == address).ok_or_else(|| format!("Sioul keeps no external invoice at “{}”: external_invoices lists them.", crate::one_line(&address)))?;
        if !allowed(&consent, record, found, &world, &read) {
            return Err(access::kept("This invoice"));
        }
        let fields = fields_of(record, found, &world, &lives);
        return Ok(Answer { text: line_of(s, record), data: json!({ "fields": fields }) });
    }
    let shown: Vec<&(external::Record, Ties)> = all.iter().filter(|(r, t)| allowed(&consent, r, t, &world, &read)).collect();
    let kept = all.len() - shown.len();
    let mut lines: Vec<String> = shown.iter().map(|(r, _)| line_of(s, r)).collect();
    if lines.is_empty() && kept == 0 {
        lines.push("No external invoice: none brought by an extension.".into());
    } else if !lines.is_empty() {
        lines.push("Kept read only: their service's fields change at the service; update_external_invoice writes the person's own (client, project, event, not_this, note). Never counted in the books.".into());
    }
    lines.extend(access::left_out(kept));
    let invoices: Vec<Value> = shown.iter().map(|(r, t)| Value::Object(fields_of(r, t, &world, &lives))).collect();
    Ok(Answer { text: lines.join("\n"), data: json!({ "invoices": invoices, "kept_from_agents": kept }) })
}

/// A client's id, from its id or its address.
fn client_id(value: &str) -> String {
    value.trim().trim_start_matches(sioul_core::clients::address::PREFIX).to_string()
}

/// `update_external_invoice`: the person's own fields of one external
/// invoice, given in `fields` (`client`, `project`, `event`, `not_this`,
/// `note`), each change said in the window with Undo; any of the service's
/// fields refused, saying it is the service's.
pub fn update_external_invoice(s: &Session, args: &Args) -> Result<Answer, String> {
    let address = args.needed("address")?;
    let fields = match args.raw("fields") {
        Some(Value::Object(map)) => map.clone(),
        Some(_) => return Err("“fields” is an object: client, project, event, not_this, note.".into()),
        None => Map::new(),
    };
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let (all, world) = read_all(s, &loaded);
    let (record, found) = all.iter().find(|(r, _)| r.address() == address).ok_or_else(|| format!("Sioul keeps no external invoice at “{}”: external_invoices lists them.", crate::one_line(&address)))?;
    if !allowed(&consent, record, found, &world, &HealthRead::of(&sioul_core::clients::for_invoices::opening())) {
        return Err(access::kept("This invoice"));
    }
    let source = sioul_core::extensions::category(&record.extension);
    let writable = sioul_core::fields::writable("external-invoice");
    let readable = sioul_core::fields::readable("external-invoice");
    for key in fields.keys() {
        if !writable.contains(key) {
            return Err(if readable.contains(key) { format!("{source} keeps this: “{key}” is changed in {source}, never in Sioul.") } else { format!("“{key}” is no field of an external invoice: external_invoices gives its fields.") });
        }
    }
    // What differs from the invoice as `external_invoices` gives it: a field given back as it was
    // read, masked (a note's IBAN or sign-in link), keeps what the mask hides and changes nothing;
    // a mark left in one is refused, nothing written (`fields::changed`, review 83 R83-1).
    let lives = invoice::lives::Lives::load(&invoice::folder());
    let fields = super::fields::changed("external-invoice", &fields_of(record, found, &world, &lives), &fields)?;
    let dir = invoice::folder();
    let device = device();
    let at = jiff::Timestamp::now().as_millisecond();
    let mut files: Vec<FileChange> = Vec::new();
    let mut said: Vec<String> = Vec::new();
    let text_of = |key: &str| -> Result<Option<String>, String> {
        match fields.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(text)) => Ok(Some(text.trim().to_string())),
            Some(_) => Err(format!("“{key}” is a text.")),
        }
    };
    // This device's life file, read once before the note and the refusals change it: one change for Undo.
    let life = invoice::lives::own_path(&dir, &device);
    let life_before = crate::files::read_to_string(&life).ok();
    if let Some(note) = text_of("note")? {
        external::set_note(&dir, &device, &address, &note, at)?;
        said.push(s.tr.text("agent-external-note", None));
    }
    if fields.contains_key("not_this") {
        let wanted: Vec<String> = match fields.get("not_this") {
            Some(Value::Array(items)) => items.iter().map(|v| v.as_str().map(|t| t.trim().to_string()).ok_or_else(|| "“not_this” is a list of addresses.".to_string())).collect::<Result<_, _>>()?,
            Some(Value::Null) => Vec::new(),
            _ => return Err("“not_this” is a list of addresses.".into()),
        };
        let now: Vec<String> = world.refused.iter().filter(|(invoice, _)| *invoice == address).map(|(_, other)| other.clone()).collect();
        let mut changed = false;
        let links_path = sioul_core::links::LocalLinks::default_path();
        let links_before = crate::files::read_to_string(&links_path).ok();
        for (n, other) in wanted.iter().filter(|w| !w.is_empty() && !now.contains(w)).enumerate() {
            external::set_refused(&dir, &device, &address, other, true, at + n as i64)?;
            // A tie a rule found, refused: taken apart too.
            external::untie_found(&address, other)?;
            changed = true;
        }
        files.push(FileChange::of(&links_path, links_before));
        for (n, other) in now.iter().filter(|o| !wanted.contains(o)).enumerate() {
            external::set_refused(&dir, &device, &address, other, false, at + 1_000 + n as i64)?;
            changed = true;
        }
        if changed {
            said.push(s.tr.text("agent-external-not-this", None));
        }
    }
    files.push(FileChange::of(&life, life_before));
    if let Some(client) = text_of("client")? {
        let door = sioul_core::clients::door::opened().map_err(|_| "The person's clients are not open on this computer yet: no client can be tied.".to_string())?;
        let tied: Vec<String> = world.hand_client.get(&address).cloned().into_iter().collect();
        let client = client_id(&client);
        for id in tied.iter().chain(std::iter::once(&client)).filter(|id| !id.is_empty()) {
            let path = external::client_tie_file(id, &address);
            files.push(FileChange { path: path.clone(), before: crate::files::read_to_string(&path).ok(), after: None });
        }
        if client.is_empty() {
            for id in &tied {
                external::untie_client(door.as_ref(), record, id)?;
            }
        } else {
            if !sioul_core::clients::address::valid_id(&client) || !world.clients.iter().any(|c| c.id == client) {
                return Err(format!("No client “{client}” here: a client's id, as list_projects and find give them."));
            }
            external::tie_client(door.as_ref(), record, &client, &tied)?;
        }
        for change in files.iter_mut().filter(|f| f.path.starts_with(sioul_core::config::data_dir().join("clients"))) {
            change.after = crate::files::read_to_string(&change.path).ok();
        }
        said.push(s.tr.text("agent-external-client", None));
    }
    for key in ["project", "event"] {
        let Some(other) = text_of(key)? else { continue };
        if other.is_empty() {
            return Err(format!("To untie its {key}, use unlink with its address."));
        }
        let kind = links::kind_of(&other);
        if (key == "project" && kind != links::Kind::Project) || (key == "event" && kind != links::Kind::Event) {
            return Err(format!("“{key}” is the address of a{}: sioul:{key}/…", if key == "event" { "n appointment" } else { " project" }));
        }
        let other = super::write::known(&loaded.world(), &consent, &other)?;
        let (_, change) = super::write::tie(s, &loaded, &address, &other)?;
        files.extend(change);
        said.push(s.tr.text(&format!("agent-external-{key}"), None));
    }
    files.retain(|f| f.before != f.after);
    if !files.is_empty() {
        let title = if record.number.is_empty() { format!("{source} draft") } else { format!("{source} {}", record.number) };
        super::items::say_in_window(s.say("agent-external-invoice", &[("title", title), ("what", said.join(", "))]), files);
    }
    let written: Vec<&str> = fields.keys().filter(|k| writable.contains(k)).map(String::as_str).collect();
    Ok(Answer { text: if written.is_empty() { "Nothing to change.".into() } else { format!("Written: {}. Said in Sioul's window with Undo.", written.join(", ")) }, data: json!({ "address": address, "written": written }) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sioul_core::invoice::external::ties::Client;

    /// The invoice of the tests: billed by the service to the customer whose mark is `mark-1`.
    fn invoice() -> external::Record {
        external::Record { extension: "zz-ledger".into(), key: "0123456789abcdef0123456789abcdef".into(), id: "1001".into(), number: "F-0042".into(), date: "2026-11-20".into(), customer: "mark-1".into(), customer_name: "North Studio".into(), ..Default::default() }
    }

    /// The client whose file holds a health mark, North Studio, holding the customer's card.
    fn world() -> World {
        World { clients: vec![Client { id: "c-care".into(), name: "North Studio".into(), cards: vec!["card-1".into()], mark: String::new() }], cards: [("mark-1".to_string(), "card-1".to_string())].into(), ..World::default() }
    }

    /// The health of the tests: c-care's file is marked, by its address or by its card.
    fn marked(reference: &str, card: &str) -> bool {
        reference == "sioul:client/c-care" || card == "card-1"
    }

    /// Agents never get the invoice of a health-marked client (the review of
    /// 15 December 2026, S2), whatever the presets did: the client tied by a
    /// rule, only offered by its customer's card because the preset is off or
    /// has not run yet, offered by a name alone, or said "not this one"
    /// since; nor through the card it bills alone. Another client's invoice
    /// stays open.
    #[test]
    fn a_health_marked_client_s_invoice_is_kept_from_agents_tied_proven_or_offered() {
        let open = Consent::new(&[], true);
        let record = invoice();
        let address = record.address();
        // The preset off: nothing tied, the client proven by the customer's card is only offered.
        let off = world();
        let found = ties::ties(&record, &off, &[], None);
        assert_eq!(found.client, Tie::Offered(vec!["c-care".into()]), "the preset off: offered, not tied");
        assert!(!allowed_by(&open, &record, &found, &off, &marked), "proven and offered: kept");
        assert!(allowed_by(&open, &record, &found, &off, &|_, _| false), "no health mark: open");
        // The card alone tells it: the client's own address unknown to the health check.
        assert!(!allowed_by(&open, &record, &found, &off, &|_, card| card == "card-1"), "by the card it bills");
        // Tied by the preset.
        let mut tied = world();
        tied.found.insert(address.clone(), vec!["sioul:client/c-care".into()]);
        let found = ties::ties(&record, &tied, &[], None);
        assert_eq!(found.client, Tie::Found("c-care".into()));
        assert!(!allowed_by(&open, &record, &found, &tied, &marked));
        // Offered by a name alone: no card bound to the customer.
        let named = World { cards: Default::default(), clients: vec![Client { id: "c-care".into(), name: "North Studio".into(), cards: Vec::new(), mark: String::new() }], ..World::default() };
        let found = ties::ties(&record, &named, &[], None);
        assert_eq!(found.client, Tie::Offered(vec!["c-care".into()]), "a name offers");
        assert!(!allowed_by(&open, &record, &found, &named, &|reference, _| reference == "sioul:client/c-care"));
        // "Not this one" said of the client the rule found: the card still names it, still kept.
        let mut refused = tied.clone();
        refused.refused.insert((address.clone(), "sioul:client/c-care".into()));
        let found = ties::ties(&record, &refused, &[], None);
        assert_eq!(found.client, Tie::None);
        assert!(!allowed_by(&open, &record, &found, &refused, &|reference, _| reference == "sioul:client/c-care"));
        // Tied by the person.
        let mut hand = World::default();
        hand.hand_client.insert(address.clone(), "c-care".into());
        let found = ties::ties(&record, &hand, &[], None);
        assert!(!allowed_by(&open, &record, &found, &hand, &marked));
        // Another client, unmarked: open.
        let other = World { clients: vec![Client { id: "c-other".into(), name: "South Studio".into(), cards: vec!["card-2".into()], mark: String::new() }], cards: [("mark-1".to_string(), "card-2".to_string())].into(), ..World::default() };
        let found = ties::ties(&record, &other, &[], None);
        assert!(allowed_by(&open, &record, &found, &other, &marked), "{found:?}");
        // The consent keeps the same ones, for every other tool; all while nothing can be told.
        for (world, kept) in [(&off, 1), (&named, 1), (&refused, 1), (&hand, 1), (&other, 0)] {
            assert_eq!(kept_among(std::slice::from_ref(&record), world, false, &marked).len(), kept);
        }
        // One with no client and no card: nothing tells it from a marked client's while a record does not read.
        let nobody = external::Record { customer: String::new(), customer_name: String::new(), ..record };
        let world = World::default();
        assert!(kept_among(std::slice::from_ref(&nobody), &world, false, &marked).is_empty());
        assert_eq!(kept_among(&[nobody], &world, true, &marked), [address].into());
    }
}
