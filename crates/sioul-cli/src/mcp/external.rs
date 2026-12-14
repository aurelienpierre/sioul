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
    found.project.one().map(|a| links::id_of(a)).into_iter().collect()
}

/// Whether an agent may read and write it: its address not kept, every
/// project it is in open (none: while things outside projects are open), its
/// client's file holding no health mark.
fn allowed(consent: &Consent, record: &external::Record, found: &Ties) -> bool {
    let address = record.address();
    let mut projects: Vec<String> = project_of(found);
    projects.extend(consent.projects_of(&address));
    let health = found.client.one().is_some_and(|id| sioul_core::clients::protect::health_at_issue(&sioul_core::clients::door::opening(), &sioul_core::clients::address::client_uri(id), "", None));
    consent.allows(&address) && consent.allows_projects(projects.iter().map(String::as_str)) && !health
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
    for key in ["number", "state", "date", "due", "service_from", "service_to", "currency", "total", "before_tax", "tax", "left", "label", "customer", "customer_name", "credits", "external_reference", "purchase_order", "e_invoicing", "updated", "file_name", "file_sha256"] {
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
    if let Some(address) = args.text("address")? {
        let (record, found) = all.iter().find(|(r, _)| r.address() == address).ok_or_else(|| format!("Sioul keeps no external invoice at “{}”: external_invoices lists them.", crate::one_line(&address)))?;
        if !allowed(&consent, record, found) {
            return Err(access::kept("This invoice"));
        }
        let fields = fields_of(record, found, &world, &lives);
        return Ok(Answer { text: line_of(s, record), data: json!({ "fields": fields }) });
    }
    let shown: Vec<&(external::Record, Ties)> = all.iter().filter(|(r, t)| allowed(&consent, r, t)).collect();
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
    if !allowed(&consent, record, found) {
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
