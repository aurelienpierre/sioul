// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! « Correct… » on a letter read from its scan (docs/porch.md, "Paper
//! letters"; `LetterRecordForm.qml`): its data record shown field by field,
//! read again from its kept text, and put right through
//! `Letters::correct_at`, with Undo. And the subject of the letters whose
//! record holds none, read from their kept texts in the background, kept in
//! memory and shown, never written.

use crate::backend::{QtThread, Shared, load_config, say, tr};
use serde_json::{Value, json};
use sioul_core::letters::{Field, Kind, Letter, Letters, Put, Reading, Refused, SenderBlock, State};
use sioul_core::money::Money;
use sioul_core::storage::Places;
use sioul_core::words::Words;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

static BUSY: Mutex<()> = Mutex::new(());
/// The subjects read from kept texts, by letter and scan read ("" for none said).
static SUBJECTS: Mutex<BTreeMap<(String, String), String>> = Mutex::new(BTreeMap::new());

/// Whether « Correct… » is offered: a letter read from a scan, whatever its
/// state, never one written in Sioul (its editor holds it).
pub(crate) fn corrects(letter: &Letter) -> bool {
    letter.markdown.is_empty()
}

/// Whether a block of an address is the household's own (`sendercard::ours`), as it is now.
fn household() -> impl Fn(&SenderBlock) -> bool {
    let persons = sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path());
    let names = crate::persons::own_names(&load_config());
    move |block| crate::sendercard::ours(block, &persons, &names)
}

/// The names of the fields, as the form labels them.
fn named(fields: &[Field]) -> String {
    let name = |field: &Field| match field {
        Field::Deadline => "dated-letter-deadline",
        Field::Appointment => "dated-letter-appointment",
        Field::Sender => "letter-record-sender",
        Field::SenderAddress => "letter-record-sender-address",
        Field::Subject => "letter-record-subject",
        Field::Kind => "letter-record-kind",
        Field::Dated => "letter-record-dated",
        Field::Amount => "letter-record-amount",
        Field::Reference => "letter-record-reference",
        // Neither has a field of its own in the form.
        Field::Addressee | Field::Why | Field::Registered => "letter-record-addressee",
    };
    fields.iter().map(|f| tr().text(name(f), None)).collect::<Vec<_>>().join(", ")
}

/// A correction refused, in words.
pub(crate) fn refusal(why: Refused) -> String {
    match why {
        Refused::Gone => tr().text("letter-record-gone", None),
        Refused::Elsewhere(fields) => say("letter-record-elsewhere", &[("fields", named(&fields))]),
        Refused::Unread(Field::Amount) => tr().text("invoices-amount-unread", None),
        Refused::Unread(_) => tr().text("dated-letter-bad-date", None),
        Refused::File(e) => e,
    }
}

/// A field's value (`Reading::value`) as the form shows it: an amount with
/// the decimal mark of the window's language, the rest as it is.
fn shown(field: Field, value: &str, language: &str) -> String {
    if field == Field::Amount && language == "fr" { value.replace('.', ",") } else { value.to_string() }
}

/// What the form holds of a field, as `Reading::value` writes it.
fn typed(field: Field, text: &str, language: &str) -> Result<String, String> {
    let text = text.trim();
    let mut read = Reading::default();
    let value = match field {
        _ if text.is_empty() => String::new(),
        Field::Amount => {
            let amount = crate::invoices::read_amount_in(text, language).ok_or_else(|| refusal(Refused::Unread(field)))?;
            read.amount = Some(Money::from_units(amount));
            read.value(field)
        }
        Field::Appointment => {
            let (day, time) = text.split_once('T').unwrap_or((text, ""));
            if day.trim().is_empty() {
                // An hour alone is no appointment: said, never dropped.
                return Err(tr().text("letter-record-no-day", None));
            }
            if !time.trim().is_empty() && sioul_core::zone::hour_typed(time).is_none() {
                return Err(tr().text("dated-letter-bad-time", None));
            }
            text.to_string()
        }
        _ => text.to_string(),
    };
    if read.put(field, &value) { Ok(read.value(field)) } else { Err(refusal(Refused::Unread(field))) }
}

/// The sender's address the form opens with: the record's own, emptied by
/// the person included; else the one the letter's text gives
/// (`Letters::sender_address`), the record left as it is until Save.
fn address_shown(letters: &Letters, letter: &Letter, own: &dyn Fn(&SenderBlock) -> bool) -> String {
    let held = &letter.reading.sender_address;
    if !held.is_empty() || letter.is_said(Field::SenderAddress) { held.clone() } else { address_read(letters, letter, own) }
}

/// The address `Letters::sender_address` gives, as the record writes one.
fn address_read(letters: &Letters, letter: &Letter, own: &dyn Fn(&SenderBlock) -> bool) -> String {
    let mut read = Reading::default();
    let _ = read.put(Field::SenderAddress, &letters.sender_address(letter, own).map(|block| block.address()).unwrap_or_default());
    read.sender_address
}

/// Whom a letter is for, which the form shows and « For… » changes:
/// {persons: their ids, for: in words}.
fn whom(letter: &Letter) -> Value {
    let (persons, words) = crate::persons::letter_whom(letter);
    json!({ "persons": persons, "for": words })
}

/// A letter as the form opens it: each field with what the record holds
/// (`was`), what is shown (`shown`) and whether it is to check; `event`:
/// whether the agenda has the event of its appointment.
fn opened(letters: &Letters, letter: &Letter, looked: &Words, language: &str, own: &dyn Fn(&SenderBlock) -> bool, event: bool) -> Value {
    let fields: serde_json::Map<String, Value> = Field::SHOWN
        .into_iter()
        .map(|field| {
            let was = letter.reading.value(field);
            let shows = match field {
                Field::SenderAddress => address_shown(letters, letter, own),
                // Its text says it, its record not yet.
                Field::Subject if letter.subject_held().is_none() => sioul_core::letters::subject_of(looked, &letters.text(letter)),
                _ => shown(field, &was, language),
            };
            // An address the record does not hold is a guess.
            let check = letter.to_check(looked, field) || (field == Field::SenderAddress && shows != was);
            (field.id().to_string(), json!({ "was": was, "shown": shows, "check": check }))
        })
        .collect();
    let file = letters.file_path(letter);
    use crate::files::Probe as _;
    json!({
        "id": letter.id,
        "file": file.display().to_string(),
        "gone": !file.present_file(),
        "task": !letter.task.is_empty(),
        "event": event,
        "sent": letter.state != State::Received,
        "kinds": Kind::ALL.iter().map(|k| json!({ "id": k.id(), "label": tr().text(&format!("letter-kind-{}", k.id()), None) })).collect::<Vec<_>>(),
        "fields": fields,
    })
}

/// What a letter's kept text says now, by field: those the person said are
/// left out, and those the text says nothing of; `why`: the words that set
/// its deadline, {date, words}. Of a letter sent or a draft, the person's
/// own, the text says only its subject, its date and its reference, as when
/// it is added (`add_letter`). Nothing is written.
fn read_again(letters: &Letters, letter: &Letter, looked: &Words, language: &str, own: &dyn Fn(&SenderBlock) -> bool) -> Value {
    let text = letters.text(letter);
    if text.trim().is_empty() {
        return json!({ "problem": tr().text("letter-record-no-text", None) });
    }
    let mut reading = sioul_core::letters::read(looked, &text, letter.received.unwrap_or_else(|| sioul_core::zone::now().date()));
    if letter.state != State::Received {
        reading = Reading { subject: reading.subject, dated: reading.dated, reference: reading.reference, ..Reading::default() };
    }
    reading.sender_address = address_read(letters, letter, own);
    let read = Letter { reading, ..Letter::default() };
    let fields: serde_json::Map<String, Value> = Field::SHOWN
        .into_iter()
        .filter(|f| !letter.is_said(*f) && !read.reading.holds_nothing(*f))
        .map(|field| {
            let value = read.reading.value(field);
            // The same value as an agent's is still the agent's.
            let check = if value == letter.reading.value(field) { letter.to_check(looked, field) } else { field == Field::SenderAddress || read.to_check(looked, field) };
            (field.id().to_string(), json!({ "shown": shown(field, &value, language), "check": check }))
        })
        .collect();
    json!({ "problem": "", "fields": fields, "why": { "date": read.reading.value(Field::Deadline), "words": read.reading.why } })
}

/// The form saved: its fields (`puts`, each {field, was, shown, now}),
/// every one of them said with `all`; `why`: the words of a deadline read
/// again ({date, words}), kept while the form holds that day. The letter
/// before and after.
fn save_in(places: &Places, asked: &Value, language: &str) -> Result<(Letter, Letter), String> {
    let text = |value: &Value, key: &str| value[key].as_str().unwrap_or_default().to_string();
    let mut puts = Vec::new();
    for put in asked["puts"].as_array().into_iter().flatten() {
        let Some(field) = Field::of(&text(put, "field")) else { continue };
        let (was, showed, now) = (text(put, "was"), text(put, "shown"), text(put, "now"));
        // Left as it was shown: the record's own value, never written another way.
        let first = if showed == shown(field, &was, language) { was.clone() } else { typed(field, &showed, language)? };
        let now = if now == showed { first.clone() } else { typed(field, &now, language)? };
        puts.push(Put { field, was, shown: first, now });
    }
    let why = &asked["why"];
    if puts.iter().any(|p| p.field == Field::Deadline && !p.now.is_empty() && p.now == text(why, "date")) {
        puts.push(Put { field: Field::Why, was: String::new(), shown: String::new(), now: text(why, "words") });
    }
    Letters::correct_at(places, &Words::of(&load_config()), &text(asked, "id"), &puts, asked["all"] == true).map_err(refusal)
}

/// The Undo of `save_in`.
fn unsave_in(places: &Places, id: &str, was: &Letter, to: &Letter) -> String {
    match Letters::uncorrect_at(places, id, was, to) {
        Ok(()) => String::new(),
        Err(Refused::Elsewhere(_)) => tr().text("undo-too-late", None),
        Err(why) => refusal(why),
    }
}

/// « Correct… », asked off the window's thread (`actOff` "letter-record"):
/// {verb: "open" | "read" | "whom" | "save", id, …}.
pub(crate) fn call(qt: &QtThread, shared: &Arc<Shared>, asked: &Value) -> Value {
    let config = load_config();
    let problem = |said: String| json!({ "problem": said });
    let Some(places) = config.places() else { return problem(tr().text("papers-no-store", None)) };
    let (id, language) = (asked["id"].as_str().unwrap_or_default(), tr().language());
    if asked["verb"] == "save" {
        return match save_in(&places, asked, language) {
            Err(why) => problem(why),
            Ok((was, now)) => {
                if was != now {
                    let id = id.to_string();
                    crate::mail::offer_back(qt, shared, tr().text("letter-record-saved", None), move |qt, shared| {
                        let Some(places) = load_config().places() else { return tr().text("papers-no-store", None) };
                        let problem = unsave_in(&places, &id, &was, &now);
                        crate::agenda::show_agenda(qt, shared);
                        problem
                    });
                    // The Porch's letters and the agenda's marks follow.
                    crate::backend::show(qt, shared);
                    crate::agenda::show_agenda(qt, shared);
                }
                problem(String::new())
            }
        };
    }
    let letters = match Letters::load_at(&places) {
        Ok(letters) => letters,
        Err(e) => return problem(e),
    };
    let Some(letter) = letters.get(id).filter(|l| corrects(l)) else { return problem(refusal(Refused::Gone)) };
    let looked = Words::of(&config);
    match asked["verb"].as_str() {
        Some("open") => {
            let mut form = opened(&letters, letter, &looked, language, &household(), has_event(shared, &letters, letter));
            form["whom"] = whom(letter);
            form
        }
        Some("read") => read_again(&letters, letter, &looked, language, &household()),
        // Chosen with « For… » while the form is open.
        Some("whom") => whom(letter),
        _ => problem("letter-record: no such verb".into()),
    }
}

/// Whether the agenda has the event of a letter's appointment: one that
/// stands for it on its day, or the one made for it, moved since.
fn has_event(shared: &Shared, letters: &Letters, letter: &Letter) -> bool {
    if letter.reading.appointment.is_none() {
        return false;
    }
    let zone = sioul_core::zone::current();
    let removed = crate::mail::hidden_pim(shared).0;
    crate::dated::event_standing(shared, letters, letter, &sioul_core::tasks::all(&zone), &zone).is_some()
        || sioul_core::dated::event_made(letters, letter, &sioul_core::agenda::event_refs(), None, &|key| removed.contains(std::path::Path::new(key))).is_some()
}

/// A letter's subject as its card shows it: its record's, else the one its
/// kept text says once read (`read_subjects`); a letter written in Sioul
/// has its own line.
pub(crate) fn subject_shown(letter: &Letter) -> String {
    if !letter.markdown.is_empty() {
        return if letter.reading.subject.is_empty() { letter.reading.why.clone() } else { letter.reading.subject.clone() };
    }
    match letter.subject_held() {
        Some(subject) => subject.to_string(),
        None => SUBJECTS.lock().ok().and_then(|s| s.get(&(letter.id.clone(), letter.source.clone())).cloned()).unwrap_or_default(),
    }
}

/// The subjects no record holds, read from the kept texts on a thread of
/// their own, once each; the page is told when one was found.
pub(crate) fn read_subjects(qt: &QtThread) {
    let qt = qt.clone();
    crate::spawn_named("letters", move || {
        let Some(_busy) = crate::backend::one_at_a_time(&BUSY) else { return };
        let config = load_config();
        let Some(letters) = config.places().and_then(|places| Letters::load_at(&places).ok()) else { return };
        if subjects_of(&letters, || Words::of(&config)) {
            let _ = qt.queue(|mut sioul| sioul.as_mut().letters_changed());
        }
    });
}

/// `read_subjects` over `letters`: whether a subject was found that was not
/// known. A text that is not here yet is looked for again later.
fn subjects_of(letters: &Letters, looked: impl FnOnce() -> Arc<Words>) -> bool {
    let key = |l: &Letter| (l.id.clone(), l.source.clone());
    let wanted: Vec<&Letter> = {
        let Ok(known) = SUBJECTS.lock() else { return false };
        letters.list.iter().filter(|l| l.markdown.is_empty() && l.subject_held().is_none() && !known.contains_key(&key(l))).collect()
    };
    if wanted.is_empty() {
        return false;
    }
    let looked = looked();
    let mut found = false;
    for letter in wanted {
        let text = letters.text(letter);
        if text.is_empty() {
            continue;
        }
        let subject = sioul_core::letters::subject_of(&looked, &text);
        found |= !subject.is_empty();
        if let Ok(mut known) = SUBJECTS.lock() {
            known.insert(key(letter), subject);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places(name: &str) -> Places {
        sioul_core::config::stand_ins_only();
        let root = sioul_core::config::data_dir().join(format!("letter-record-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        Places::under(&root)
    }

    const TEXT: &str = "Exemple Energie\n12 rue des Tilleuls\n99100 VALBOURG\n\nObjet : Relevé de votre compteur\n\nFacture\nMontant à payer : 86,40 €\nÀ payer avant le 30 novembre 2026\n";

    /// A letter read before its subject was: its text kept beside the list.
    fn kept(places: &Places, id: &str) -> Letter {
        let received = "2026-11-02".parse().unwrap();
        let mut reading = sioul_core::letters::read(Words::builtin_ref(), TEXT, received);
        reading.subject.clear();
        let letter = Letter { id: id.into(), file: "letters/inbox/a.pdf".into(), source: "a.pdf|4|1".into(), received: Some(received), status: "new".into(), reading, ..Letter::default() };
        Letters::change_at(places, |letters| letters.put(letter.clone())).unwrap();
        Letters::load_at(places).unwrap().save_text(id, TEXT).unwrap();
        letter
    }

    /// What the form sends: every field as opened, those of `changed` with their new text.
    fn sent(opened: &Value, changed: &[(&str, &str)], all: bool) -> Value {
        let puts: Vec<Value> = opened["fields"].as_object().unwrap().iter().map(|(field, f)| json!({ "field": field, "was": f["was"], "shown": f["shown"], "now": changed.iter().find(|(id, _)| id == field).map_or(f["shown"].clone(), |(_, now)| json!(now)) })).collect();
        json!({ "id": opened["id"], "all": all, "puts": puts })
    }

    /// The form opens with the record and the subject its text says, the
    /// sender marked as a guess; saved without a change, nothing is written;
    /// an amount is read as the language writes it; Undo puts all back.
    #[test]
    fn a_letter_is_put_right_in_its_form() {
        let places = places("form");
        let before = kept(&places, "r1");
        let words = Words::builtin_ref();
        let open = |language: &str| {
            let letters = Letters::load_at(&places).unwrap();
            opened(&letters, letters.get("r1").unwrap(), words, language, &|_| false, false)
        };
        let form = open("fr");
        let field = |form: &Value, id: &str| (form["fields"][id]["was"].as_str().unwrap().to_string(), form["fields"][id]["shown"].as_str().unwrap().to_string(), form["fields"][id]["check"] == true);
        assert_eq!(field(&form, "subject"), (String::new(), "Relevé de votre compteur".into(), false));
        assert_eq!(field(&form, "amount"), ("86.40".into(), "86,40".into(), false));
        assert_eq!(field(&open("en"), "amount").1, "86.40");
        assert!(field(&form, "sender").2, "the letterhead's first line: {form}");
        assert_eq!(field(&form, "sender_address"), (String::new(), "12 rue des Tilleuls\n99100 VALBOURG".into(), true), "read from its text");
        assert!(form["fields"].get("addressee").is_none(), "whom it is for is only shown");
        assert_eq!((form["task"].as_bool(), form["gone"].as_bool(), form["kinds"].as_array().unwrap().len()), (Some(false), Some(true), 10));
        let (was, now) = save_in(&places, &sent(&form, &[], false), "fr").unwrap();
        assert_eq!((&was, &now), (&before, &before), "nothing changed, the subject and the address shown not written");
        let (was, now) = save_in(&places, &sent(&form, &[("amount", "1 086,5"), ("appointment", "2026-12-02T9:05"), ("deadline", "")], false), "fr").unwrap();
        assert_eq!((now.reading.amount, now.reading.appointment, now.reading.deadline), (Some(Money::from_units(1086.5)), Some(("2026-12-02".parse().unwrap(), Some((9, 5)))), None));
        let mut said = now.said_now();
        said.sort_unstable();
        assert_eq!(said, ["amount", "appointment", "deadline"]);
        assert_eq!(now.reading.subject, "", "left as it is");
        assert_eq!(unsave_in(&places, "r1", &was, &now), "");
        assert_eq!(Letters::load_at(&places).unwrap().list, [before.clone()]);
        assert_eq!(unsave_in(&places, "r1", &was, &now), tr().text("undo-too-late", None));
        // Everything is right: the subject its text says is written then.
        let (_, right) = save_in(&places, &sent(&form, &[], true), "fr").unwrap();
        assert_eq!((right.reading.subject.as_str(), right.said_now().len(), right.reading.amount), ("Relevé de votre compteur", 7, before.reading.amount), "all but the two its record holds nothing of, {right:?}");
        assert_eq!(right.reading.sender_address, "12 rue des Tilleuls\n99100 VALBOURG");
        let again = Letters::load_at(&places).unwrap();
        assert!(opened(&again, again.get("r1").unwrap(), words, "fr", &|_| false, false)["fields"].as_object().unwrap().values().all(|f| f["check"] == false));
        let _ = std::fs::remove_dir_all(places.records);
    }

    /// What does not read, an hour without its day, and a field changed
    /// elsewhere are each said in words, and nothing is written.
    #[test]
    fn a_correction_refused_is_said_and_writes_nothing() {
        let places = places("refused");
        kept(&places, "r1");
        let letters = Letters::load_at(&places).unwrap();
        let form = opened(&letters, letters.get("r1").unwrap(), Words::builtin_ref(), "en", &|_| false, false);
        let save = |changed: &[(&str, &str)]| save_in(&places, &sent(&form, changed, false), "en").map(drop);
        let said = |id: &str| Err(tr().text(id, None));
        let before = Letters::load_at(&places).unwrap().list;
        assert_eq!(save(&[("sender", "Another"), ("amount", "12abc")]), said("invoices-amount-unread"));
        assert_eq!(save(&[("sender", "Another"), ("dated", "the 3rd")]), said("dated-letter-bad-date"));
        assert_eq!(save(&[("sender", "Another"), ("appointment", "T14:30")]), said("letter-record-no-day"));
        assert_eq!(save(&[("sender", "Another"), ("appointment", "2026-12-02T25:00")]), said("dated-letter-bad-time"));
        assert_eq!(Letters::load_at(&places).unwrap().list, before);
        Letters::change_at(&places, |letters| letters.list[0].reading.reference = "C-2000".into()).unwrap();
        let before = Letters::load_at(&places).unwrap().list;
        let why = save(&[("sender", "Another"), ("reference", "C-3000")]).unwrap_err();
        assert!(why.contains(&tr().text("letter-record-reference", None)) && !why.contains(&tr().text("letter-record-sender", None)), "{why}");
        assert_eq!(Letters::load_at(&places).unwrap().list, before);
        let _ = std::fs::remove_dir_all(places.records);
    }

    /// « Read again » gives what the kept text says now for the fields nobody
    /// said, and writes nothing; a letter without its text says so.
    #[test]
    fn a_letter_read_again_proposes_and_writes_nothing() {
        let places = places("again");
        kept(&places, "r1");
        Letters::change_at(&places, |letters| {
            let letter = &mut letters.list[0];
            letter.reading.sender = "Mine".into();
            letter.reading.deadline = None;
            letter.confirm(Field::Sender);
            letter.confirm(Field::Deadline);
            letter.reading.amount = None;
            letter.by_agent = vec!["subject".into()];
            letter.reading.subject = "An agent's".into();
        })
        .unwrap();
        let letters = Letters::load_at(&places).unwrap();
        let read = read_again(&letters, letters.get("r1").unwrap(), Words::builtin_ref(), "fr", &|_| false);
        let fields = read["fields"].as_object().unwrap();
        assert!(!fields.contains_key("sender") && !fields.contains_key("deadline") && !fields.contains_key("sender_address") && !fields.contains_key("appointment"), "{read}");
        assert_eq!((fields["amount"]["shown"].as_str(), fields["subject"]["shown"].as_str()), (Some("86,40"), Some("Relevé de votre compteur")));
        assert_eq!(Letters::load_at(&places).unwrap().list, letters.list);
        let gone = Letter { id: "no-text".into(), ..Letter::default() };
        assert_eq!(read_again(&letters, &gone, Words::builtin_ref(), "fr", &|_| false)["problem"], tr().text("letter-record-no-text", None));
        let _ = std::fs::remove_dir_all(places.records);
    }

    /// The sender's address read from the text is proposed, never the
    /// household's; one emptied by the person is not proposed again, and one
    /// said is what the form shows. Of a letter sent, its text says the
    /// person's own: none is proposed, nor an amount.
    #[test]
    fn the_sender_s_address_is_proposed_and_what_was_said_stays() {
        let places = places("address");
        let letter = kept(&places, "r1");
        let words = Words::builtin_ref();
        let shows = |letter: &Letter, own: &dyn Fn(&SenderBlock) -> bool| {
            let letters = Letters::load_at(&places).unwrap();
            let form = opened(&letters, letter, words, "fr", own, false);
            let read = read_again(&letters, letter, words, "fr", own);
            (form["fields"]["sender_address"]["shown"].as_str().unwrap().to_string(), form["fields"]["sender_address"]["check"] == true, read["fields"]["sender_address"]["shown"].as_str().map(str::to_string))
        };
        let read = "12 rue des Tilleuls\n99100 VALBOURG".to_string();
        assert_eq!(shows(&letter, &|_| false), (read.clone(), true, Some(read.clone())));
        assert_eq!(shows(&letter, &|b| b.postcode == "99100"), (String::new(), false, None), "the household's");
        let mut agents = letter.clone();
        agents.reading.sender_address = "9 rue Neuve\n99100 VALBOURG".into();
        agents.wrote_by_agent(Field::SenderAddress);
        assert_eq!(shows(&agents, &|_| false), ("9 rue Neuve\n99100 VALBOURG".into(), true, Some(read)), "an agent's, to check");
        let mut said = agents.clone();
        said.confirm(Field::SenderAddress);
        assert_eq!(shows(&said, &|_| false), ("9 rue Neuve\n99100 VALBOURG".into(), false, None));
        said.reading.sender_address.clear();
        said.confirm(Field::SenderAddress);
        assert_eq!(shows(&said, &|_| false), (String::new(), false, None), "emptied");
        let sent = Letter { state: State::Sent, reading: Reading::default(), ..letter };
        assert_eq!(shows(&sent, &|_| false), (String::new(), false, None));
        let again = read_again(&Letters::load_at(&places).unwrap(), &sent, words, "fr", &|_| false);
        assert_eq!(again["fields"].as_object().unwrap().keys().collect::<Vec<_>>(), ["dated", "subject"], "{again}");
        let _ = std::fs::remove_dir_all(places.records);
    }

    /// A deadline read again is saved with the words that set it; another day
    /// typed over it is not.
    #[test]
    fn a_deadline_read_again_brings_its_words() {
        let places = places("why");
        kept(&places, "r1");
        for (typed, why) in [("2026-11-30", "avant le 30 novembre 2026"), ("2026-12-15", "")] {
            Letters::change_at(&places, |letters| {
                letters.list[0].reading.deadline = None;
                letters.list[0].reading.why.clear();
            })
            .unwrap();
            let letters = Letters::load_at(&places).unwrap();
            let letter = letters.get("r1").unwrap();
            let form = opened(&letters, letter, Words::builtin_ref(), "fr", &|_| false, false);
            let read = read_again(&letters, letter, Words::builtin_ref(), "fr", &|_| false);
            assert_eq!(read["fields"]["deadline"]["shown"], "2026-11-30");
            let mut asked = sent(&form, &[("deadline", typed)], false);
            asked["why"] = read["why"].clone();
            let (_, now) = save_in(&places, &asked, "fr").unwrap();
            assert_eq!((now.reading.value(Field::Deadline).as_str(), now.reading.why.as_str()), (typed, why));
            let line = crate::letters::deadline_line("X".into(), &now.reading.why);
            assert_eq!(line.contains('“') || line.contains('«'), !why.is_empty(), "no empty quotes: {line}");
        }
        let _ = std::fs::remove_dir_all(places.records);
    }

    /// The subject of a letter whose record holds none comes from its kept
    /// text, once, and is never written; one the record holds, emptied
    /// included, is shown as it is.
    #[test]
    fn a_subject_read_from_the_text_is_shown_and_never_written() {
        let places = places("subjects");
        kept(&places, "subject-1");
        let without = kept(&places, "subject-2");
        let list = std::fs::read(Letters::folder(&places.records).join("letters.toml")).unwrap();
        let letters = Letters::load_at(&places).unwrap();
        std::fs::remove_file(Letters::folder(&places.records).join("subject-2.txt")).unwrap();
        assert!(subjects_of(&letters, Words::builtin));
        assert_eq!((subject_shown(&letters.list[0]), subject_shown(&letters.list[1])), ("Relevé de votre compteur".to_string(), String::new()));
        assert!(!subjects_of(&letters, Words::builtin), "nothing new");
        letters.save_text("subject-2", TEXT).unwrap();
        assert!(subjects_of(&letters, Words::builtin), "its text came since");
        assert!(!subjects_of(&letters, || panic!("the words are not read for nothing")));
        assert_eq!(std::fs::read(Letters::folder(&places.records).join("letters.toml")).unwrap(), list, "never written");
        let mut emptied = without.clone();
        emptied.confirm(Field::Subject);
        assert_eq!(subject_shown(&emptied), "");
        let written = Letter { markdown: "letters/sent/a.md".into(), reading: Reading { why: "My request".into(), ..Reading::default() }, ..without.clone() };
        assert_eq!((subject_shown(&written), corrects(&written), corrects(&without)), ("My request".into(), false, true));
        assert!([State::Sent, State::Draft].into_iter().all(|state| corrects(&Letter { state, ..without.clone() })), "a scan, whatever its state");
        let _ = std::fs::remove_dir_all(places.records);
    }
}
