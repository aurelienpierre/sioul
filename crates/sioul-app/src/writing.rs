// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The letters' editor (LetterEditor.qml, docs/letters.md, "The editor in
//! the window"): a written letter's header as a form and its body as text,
//! or the whole source as text; the page rendered in memory shortly after
//! the typing stops, into the cache, never into the letters' folder; the
//! draft saved (its source and its PDF) when the editor leaves it or
//! exports it; "Mark as sent" and "Back to draft". Every render goes through
//! `sioul_core::letter::render`, the one the agents and the command line use.

use crate::backend::{json, load_config, tr};
use serde_json::{Value, json};
use sioul_core::letter::{self, Context, Header, Recipient, written};
use sioul_core::letters::{Letters, State};
use std::path::PathBuf;

/// The previews kept in the cache: the newest few, the PDF viewer reading one while the next is made.
const PREVIEWS_KEPT: usize = 4;

/// The render's context: today, and the Letters page's defaults. No profile
/// until the persons' records carry places (branch my-profile): the sender
/// is what the letter writes.
fn context(profile: &dyn letter::Profile) -> Context<'_> {
    let config = load_config();
    let mut c = Context::new(sioul_core::zone::now().date(), profile);
    if let Some(format) = config.letters.format.clone() {
        c.format = format;
    }
    if let Some(envelope) = config.letters.envelope.clone() {
        c.envelope = envelope;
    }
    if let Some(shows) = config.letters.from_shows.clone() {
        c.from_shows = shows;
    }
    c
}

/// A header's fields as the form shows them: one recipient, the sender written out.
pub(crate) fn fields_of(h: &Header) -> Value {
    let to = h.to.first().cloned().unwrap_or_default();
    json!({
        "id": h.id, "format": h.format, "envelope": h.envelope, "language": h.language,
        "from_name": h.from.name, "from_address": h.from.address, "from_person": h.from.person, "from_place": h.from.place,
        "to_name": to.name, "to_attention": to.attention, "to_address": to.address, "to_contact": to.contact, "to_person": to.person,
        "place": h.place, "date": h.date, "our_ref": h.our_ref, "your_ref": h.your_ref, "subject": h.subject,
        "opening": h.opening, "closing": h.closing, "signature": h.signature,
        "registered": h.registered.is_some(), "enclosures": h.enclosures.join("\n"), "cc": h.cc.join("\n"), "ps": h.ps,
        "font_size": h.font_size.unwrap_or(0.0), "paper": h.paper,
    })
}

/// The form's fields over a header: what the form shows replaced, the rest kept as it was.
pub(crate) fn header_with(mut h: Header, fields: &Value) -> Header {
    let text = |k: &str| fields.get(k).and_then(Value::as_str).map(str::to_string);
    let lines = |k: &str| text(k).map(|t| t.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect::<Vec<_>>());
    for (key, field) in [("format", &mut h.format), ("envelope", &mut h.envelope), ("place", &mut h.place), ("date", &mut h.date), ("our_ref", &mut h.our_ref), ("your_ref", &mut h.your_ref), ("subject", &mut h.subject), ("opening", &mut h.opening), ("closing", &mut h.closing), ("signature", &mut h.signature), ("ps", &mut h.ps), ("paper", &mut h.paper)] {
        if let Some(value) = text(key) {
            *field = value.trim().to_string();
        }
    }
    for (key, field) in [("from_name", &mut h.from.name), ("from_address", &mut h.from.address)] {
        if let Some(value) = text(key) {
            *field = value.trim().to_string();
        }
    }
    if h.from.person.is_empty() {
        h.from.person = "me".into();
        h.from.place = "home".into();
    }
    if ["to_name", "to_attention", "to_address", "to_contact"].iter().any(|k| fields.get(*k).is_some()) {
        let mut first = h.to.first().cloned().unwrap_or_default();
        for (key, field) in [("to_name", &mut first.name), ("to_attention", &mut first.attention), ("to_address", &mut first.address), ("to_contact", &mut first.contact)] {
            if let Some(value) = text(key) {
                *field = value.trim().to_string();
            }
        }
        let empty = first == Recipient::default();
        match (h.to.is_empty(), empty) {
            (true, true) => {}
            (true, false) => h.to.push(first),
            (false, _) => h.to[0] = first,
        }
    }
    if let Some(enclosures) = lines("enclosures") {
        h.enclosures = enclosures;
    }
    if let Some(cc) = lines("cc") {
        h.cc = cc;
    }
    if let Some(on) = fields.get("registered").and_then(Value::as_bool) {
        h.registered = if on { Some(h.registered.clone().unwrap_or_default()) } else { None };
    }
    if let Some(size) = fields.get("font_size").and_then(Value::as_f64) {
        h.font_size = (size >= 8.0).then_some((size as f32).min(12.0));
    }
    h
}

/// A source's form: `{fields, body, error, line}`; a header that does not
/// read gives its line and why, the text left as it is.
pub(crate) fn fields(source: &str) -> String {
    match letter::header::parse(source) {
        Ok(Some((h, body))) => json(&json!({ "fields": fields_of(&h), "body": body, "error": "", "line": 0 })),
        Ok(None) => json(&json!({ "fields": fields_of(&Header::default()), "body": source, "error": tr().text("letter-editor-not-a-letter", None), "line": 1 })),
        Err(e) => json(&json!({ "fields": Value::Null, "body": "", "error": e.message, "line": e.line })),
    }
}

/// The source the form and the body make, over the source as it was (its
/// other keys kept): a new letter's when `before` is empty.
pub(crate) fn compose(before: &str, form: &str, body: &str) -> String {
    let base = letter::header::parse(before).ok().flatten().map(|(h, _)| h).unwrap_or_default();
    let fields: Value = serde_json::from_str(form).unwrap_or(Value::Null);
    letter::header::write(&header_with(base, &fields), body)
}

/// The page of a source, rendered into the cache: `{pdf, pages, remarks,
/// error}`. Each preview its own file, named by what it holds, so that the
/// viewer reads it anew; the older ones beyond a few removed.
pub(crate) fn preview(source: &str) -> String {
    let profile = sioul_core::persons::here();
    let rendered = match letter::render(source, &context(&profile)) {
        Ok(r) => r,
        Err(e) => return json(&json!({ "pdf": "", "pages": 0, "remarks": [], "error": e.to_string() })),
    };
    let folder = sioul_core::config::cache_dir().join("letter-preview");
    if crate::files::create_dir_all(&folder).is_err() {
        return json(&json!({ "pdf": "", "pages": 0, "remarks": [], "error": folder.display().to_string() }));
    }
    let digest = rendered.pdf.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
    let path = folder.join(format!("{digest:016x}.pdf"));
    if let Err(e) = crate::files::write(&path, &rendered.pdf) {
        return json(&json!({ "pdf": "", "pages": 0, "remarks": [], "error": e.to_string() }));
    }
    prune(&folder, &path);
    json(&json!({ "pdf": path.display().to_string(), "pages": rendered.pages, "remarks": rendered.remarks.iter().map(|r| r.say(tr())).collect::<Vec<_>>(), "error": "" }))
}

/// The previews beyond the newest few removed, `keep` never.
fn prune(folder: &std::path::Path, keep: &std::path::Path) {
    let Ok(entries) = crate::files::read_dir(folder) else { return };
    let mut all: Vec<(std::time::SystemTime, PathBuf)> = entries.filter_map(Result::ok).filter_map(|e| Some((crate::files::metadata(e.path()).ok()?.modified().ok()?, e.path()))).collect();
    all.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, path) in all.into_iter().skip(PREVIEWS_KEPT) {
        if path != keep {
            let _ = crate::files::remove_file(&path);
        }
    }
}

/// A letter as the editor opens it: `{id, source, state, pdf, folder, written, error}`.
pub(crate) fn open(id: &str) -> String {
    let result = (|| {
        let places = load_config().places().ok_or_else(|| tr().text("papers-no-store", None))?;
        let all = Letters::load_at(&places)?;
        let letter = all.get(id).cloned().ok_or_else(|| tr().text("letter-editor-gone", None))?;
        let source = written::source_path(&all, &letter).map(|p| crate::files::read_to_string(&p).unwrap_or_default()).unwrap_or_default();
        let pdf = all.docs.path_of(&letter.file);
        Ok::<Value, String>(json!({ "id": letter.id, "source": source, "state": letter.state.id(), "pdf": pdf.display().to_string(), "folder": pdf.parent().map(|p| p.display().to_string()).unwrap_or_default(), "written": !letter.markdown.is_empty(), "error": "" }))
    })();
    json(&result.unwrap_or_else(|e| json!({ "id": id, "error": e })))
}

/// A draft saved: its source written and its PDF rendered beside it
/// (`written::save`); a new one (`id` empty) made under draft/ in `folder`.
/// Returns `{id, pdf, error}`.
pub(crate) fn save(id: &str, source: &str, folder: &str) -> String {
    let result = (|| {
        let (h, body) = match letter::header::parse(source) {
            Ok(Some(found)) => found,
            Ok(None) => return Err(tr().text("letter-editor-not-a-letter", None)),
            Err(e) => return Err(format!("{e}")),
        };
        let places = load_config().places().ok_or_else(|| tr().text("papers-no-store", None))?;
        let profile = sioul_core::persons::here();
        let ctx = context(&profile);
        let (letter, _) = Letters::try_change_at(&places, |all| if id.is_empty() { written::create(all, h.clone(), &body, folder, &ctx) } else { written::save(all, id, &h, &body, &ctx) })?;
        Ok(json!({ "id": letter.id, "pdf": places.letters.path_of(&letter.file).display().to_string(), "error": "" }))
    })();
    json(&result.unwrap_or_else(|e| json!({ "id": id, "pdf": "", "error": e })))
}

/// "Mark as sent": the day (ISO), how it went and its tracking number;
/// written out, rendered one last time, filed under sent/. What went wrong, else "".
pub(crate) fn mark_sent(id: &str, day: &str, how: &str, tracking: &str) -> String {
    let result = (|| {
        let day: jiff::civil::Date = day.trim().parse().map_err(|_| tr().text("letter-editor-bad-day", None))?;
        let places = load_config().places().ok_or_else(|| tr().text("papers-no-store", None))?;
        let profile = sioul_core::persons::here();
        let ctx = context(&profile);
        Letters::try_change_at(&places, |all| written::mark_sent(all, id, &ctx, day, how, tracking))?;
        Ok::<(), String>(())
    })();
    result.err().unwrap_or_default()
}

/// "Back to draft": its signature removed, filed under draft/ again. What went wrong, else "".
pub(crate) fn back_to_draft(id: &str) -> String {
    let result = (|| {
        let places = load_config().places().ok_or_else(|| tr().text("papers-no-store", None))?;
        Letters::try_change_at(&places, |all| written::back_to_draft(all, id))?;
        Ok::<(), String>(())
    })();
    result.err().unwrap_or_default()
}

/// The cards matching `query`, each with its first postal address, for the
/// form's recipient: `[{label, name, address, contact}]`, ten at most.
pub(crate) fn recipients(query: &str) -> String {
    if query.trim().chars().count() < 2 {
        return "[]".into();
    }
    let all = sioul_core::contacts::all();
    let found: Vec<Value> = sioul_core::contacts::search(&all, query)
        .into_iter()
        .filter(|c| c.addresses.iter().any(|a| !a.value.trim().is_empty()))
        .take(10)
        .map(|c| {
            let name = if c.name.trim().is_empty() { c.org.clone() } else { c.name.clone() };
            let address = c.addresses.iter().find(|a| !a.value.trim().is_empty()).map(|a| a.value.clone()).unwrap_or_default();
            let first = address.lines().next().unwrap_or("").to_string();
            json!({ "label": format!("{name} · {first}"), "name": name, "address": address, "contact": sioul_core::links::contact_uri(&c.uid) })
        })
        .collect();
    json(&found)
}

/// The usual greetings and closings of a format in its language, for the form: `{openings, closings, envelopes}`.
pub(crate) fn usual(format: &str) -> String {
    let wanted = if format.is_empty() { load_config().letters.format.unwrap_or_else(|| "fr".into()) } else { format.to_string() };
    let format = letter::format::get(&wanted).or_else(|| letter::format::get("fr")).unwrap_or_default();
    let words = format.words(&format.language);
    json(&json!({ "openings": words.openings, "closings": words.closings, "envelopes": format.envelopes.iter().map(|e| json!({ "id": e.id, "name": e.name })).collect::<Vec<_>>() }))
}

/// La Poste's page for an online registered letter, opened by "Send through La Poste online".
pub(crate) const LA_POSTE_ONLINE: &str = "https://www.laposte.fr/lettre-recommandee-en-ligne";

/// Whether a letter is a draft (as `State` says it): the editor writes only those.
pub(crate) fn is_draft(state: &str) -> bool {
    State::of(state) == Some(State::Draft)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "---\nletter: 1\nformat: fr\nfrom:\n  name: Camille Exemple\n  address: |-\n    8 impasse des Glycines\n    69007 Lyon\nto:\n  - name: Lucie Exemple\n    address: |-\n      3 rue B\n      75001 Paris\ndate: 2026-12-12\nsubject: Essai\nkept_by_a_later_sioul: yes\n---\n\nBonjour.\n";

    /// The form shows a source's fields; written back with a change, the rest is kept.
    #[test]
    fn the_form_and_the_text_are_one_file() {
        let shown: Value = serde_json::from_str(&fields(SOURCE)).unwrap();
        assert_eq!(shown["error"], "");
        assert_eq!(shown["fields"]["to_name"], "Lucie Exemple");
        assert_eq!(shown["fields"]["to_address"], "3 rue B\n75001 Paris");
        assert_eq!(shown["fields"]["from_name"], "Camille Exemple");
        assert_eq!(shown["body"], "Bonjour.\n");
        let changed = compose(SOURCE, &json!({ "subject": "Autre objet", "to_attention": "Service clients", "registered": true, "enclosures": "Copie\n\nRelevé" }).to_string(), "Nouveau corps.");
        let (h, body) = letter::header::parse(&changed).unwrap().unwrap();
        assert_eq!((h.subject.as_str(), h.to[0].attention.as_str(), h.to[0].name.as_str()), ("Autre objet", "Service clients", "Lucie Exemple"));
        assert_eq!(h.registered, Some(String::new()));
        assert_eq!(h.enclosures, vec!["Copie".to_string(), "Relevé".to_string()]);
        assert!(changed.contains("kept_by_a_later_sioul: yes"), "{changed}");
        assert_eq!(body, "Nouveau corps.\n");
        // A new letter from the form alone.
        let new = compose("", &json!({ "to_name": "Water Board", "to_address": "1 rue A\n69001 Lyon", "subject": "Hello" }).to_string(), "Body.");
        let (h, _) = letter::header::parse(&new).unwrap().unwrap();
        assert_eq!((h.to.len(), h.from.person.as_str(), h.from.place.as_str()), (1, "me", "home"));
    }

    /// A header that does not read names its line; a file without one is said not to be a letter.
    #[test]
    fn a_broken_header_is_said_with_its_line() {
        let broken: Value = serde_json::from_str(&fields("---\nletter: 1\nsubject: [x\n---\nBody")).unwrap();
        assert!(broken["line"].as_u64().unwrap() >= 3 && broken["error"] != "", "{broken}");
        let plain: Value = serde_json::from_str(&fields("Just text")).unwrap();
        assert_ne!(plain["error"], "");
        assert_eq!(plain["body"], "Just text");
    }

    /// A font size under 8 clears it; above 12 is held at 12; the recipient
    /// emptied on a new letter adds none.
    #[test]
    fn the_form_s_numbers_and_empty_fields() {
        let h = header_with(Header::default(), &json!({ "font_size": 14.0, "to_name": "", "to_address": "" }));
        assert_eq!(h.font_size, Some(12.0));
        assert!(h.to.is_empty());
        let h = header_with(h, &json!({ "font_size": 0.0 }));
        assert_eq!(h.font_size, None);
        assert!(is_draft("draft") && !is_draft("sent"));
        let usual: Value = serde_json::from_str(&usual("us")).unwrap();
        assert_eq!(usual["envelopes"][0]["id"], "us10");
        assert!(usual["closings"].as_array().unwrap().iter().any(|c| c == "Sincerely,"));
    }
}
