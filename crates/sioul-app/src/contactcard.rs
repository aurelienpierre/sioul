// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A contact on the one side card (card-unity step 13e): its reader and its writers for
//! `things`, by its file (`Contact::key`), as the Contacts page names it.
//!
//! Every write goes through the card's own writer (`contacts::with_field`: `apply` over the
//! card's own reading, `edit_of`), so a contact is written as the old form wrote it: every
//! line the card does not show (a picture, its groups, another program's lines and
//! parameters, Apple's grouped labels, unknown TYPE words, PREF) back as it was read, a value
//! written back as read writing nothing. A card in an address book you only read is shown and
//! never written. Its book changed is a move through the moves' journal (`vdir::move_item`),
//! asked first by the window when the book would not keep everything or when it changes who
//! reaches the person (`move_check`). Delete is the mail queue's ten-second removal
//! (`mail::schedule_removal`): nothing reaches the address book's server before « Annuler »'s
//! time is over (the owner's decision of 25 December 2026, 4). The office mark is a pill
//! whose ✕ takes it off (`contacts::not_office`, decision 2).
//!
//! I/O: off the window's thread (the forms' thread, an ask), never on it.

use crate::backend::{Shared, load_config, tr};
use serde_json::{Value, json};
use sioul_core::contacts;
use sioul_core::vdir::{self, Collection, Kind};
use std::path::{Path, PathBuf};

/// The fields of the card, as `contacts::card_fields` names them: every one kept as it is on a
/// card of a book you only read.
const FIELDS: &[&str] = &["name", "book", "categories", "emails", "phones", "addresses", "org", "title", "kind", "birthday", "urls", "notes"];

/// The card's file, its address book and its text; gone said in words.
fn opened(key: &str) -> Result<(PathBuf, Collection, String), String> {
    let gone = || tr().text("contact-gone", None);
    let path = crate::pim::ours(key).filter(|p| p.starts_with(Kind::Contacts.root())).ok_or_else(gone)?;
    let book = crate::pim::collection_of(&path).ok_or_else(gone)?;
    let text = crate::files::read_to_string(&path).map_err(|_| gone())?;
    Ok((path, book, text))
}

/// Whether a card's book can only be read (its server's word, or the book's mark).
fn read_only(path: &Path, book: &Collection) -> bool {
    book.read_only || vdir::address_book_read_only(path) == Some(true)
}

/// A book's place, "account/id", as a card's `book` and the books' list name it.
fn place_of(book: &Collection) -> String {
    format!("{}/{}", book.account, book.id)
}

/// The card's address (`sioul:contact/<UID>`) by its file: what its ties and its links' bar
/// name it by; "" when the file is gone or has no UID.
pub(crate) fn uri_of(key: &str) -> String {
    let Ok((path, book, text)) = opened(key) else { return String::new() };
    let uid = contacts::contact_quiet(&sioul_core::lines::unfold(&text), &path, &book).uid;
    if uid.trim().is_empty() { String::new() } else { sioul_core::links::contact_uri(uid.trim()) }
}

/// The card's record: its fields (`contacts::card_fields`), its book by place, and for its own
/// block (ContactBlock.qml) its UID, its picture, its hours, its point (`geo`); on a card of a book you only read,
/// every field kept as it is (`fixed`), why (`says`), and Delete greyed (`stays`).
pub(crate) fn read(key: &str) -> Result<Value, String> {
    let (path, book, text) = opened(key)?;
    let mut record = contacts::card_fields(&text);
    let contact = contacts::of_text(&path, &text, &book).unwrap_or_default();
    let only_read = read_only(&path, &book);
    record["book"] = json!(place_of(&book));
    record["book_name"] = json!(book.label(&load_config(), tr()));
    record["uid"] = json!(contact.uid);
    record["photo"] = json!(contact.photo);
    record["photo_web"] = json!(contact.photo_web);
    record["hours"] = serde_json::to_value(&contact.hours).unwrap_or(Value::Null);
    record["office"] = json!(contact.card == "org");
    // Its own point (`GEO`, "48.85;2.35"), which places its address with nothing sent (`map::first_placed`).
    record["geo"] = json!(contact.geo);
    record["read_only"] = json!(only_read);
    if only_read {
        record["fixed"] = json!(FIELDS);
        record["says"] = json!(tr().text("contact-read-only", None));
        record["stays"] = json!(true);
    }
    Ok(record)
}

/// What one field's write changed in its card's file, for its « Annuler » (review 66 R66-2): the
/// file, its text before, and `written`, the text the writer wrote, byte for byte, which Undo
/// compares the file with (`put_back`) and the card's answer reads its field from
/// (`field_written`); never a second read of the file, which a sync or MCP could write first
/// (review 79 R79-N1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Kept {
    pub(crate) path: PathBuf,
    pub(crate) before: String,
    pub(crate) written: String,
}

/// Field `field` as the card reads it (`read`: `card_fields`) from the text its write wrote: the
/// writer's own layout (a 4.0 number as `tel:`, an address's lines), never a second read of the
/// file, which a sync, MCP or another device could have written meanwhile and which the card
/// would then take as its own write (review 78 R78-N2).
pub(crate) fn field_written(kept: &Kept, field: &str) -> Value {
    contacts::card_fields(&kept.written)[field].clone()
}

/// One field of the card written alone, every other line as its file holds it: the card's key
/// as it is now (another book's file once moved), the accounts whose sync is to run (none when
/// nothing was written), and the file's text before and after for « Annuler » (`Kept`: none
/// when nothing was written, nor for a move, which a move back takes back). Refused on a card
/// of a book you only read. A list written whole (web addresses, categories) given with the
/// list as the card read it (`as_read`) is refused when the file no longer says it, compared with
/// the text the write goes over (`contacts::with_field_as_read`, review 72 R72-N1).
pub(crate) fn write_field(key: &str, field: &str, value: &Value, as_read: Option<&Value>) -> Result<(String, Vec<String>, Option<Kept>), String> {
    let (path, book, text) = opened(key)?;
    if read_only(&path, &book) {
        return Err(tr().text("contact-read-only", None));
    }
    if field == "book" {
        return moved(&path, value.as_str().unwrap_or_default().trim()).map(|(now, accounts)| (now, accounts, None));
    }
    // Read before another device changed its lines: refused in the window's words (review 68 R68-1).
    let written = contacts::with_field_as_read(&text, field, value, as_read).map_err(|problem| if problem == contacts::CHANGED_SINCE { tr().text(contacts::CHANGED_SINCE, None) } else { problem })?;
    match written {
        Some(written) => {
            vdir::write_item(&path, &written)?;
            let accounts = crate::pim::account_of(&path).into_iter().collect();
            // What « Annuler » must find there to put the text back: the text written.
            Ok((key.to_string(), accounts, Some(Kept { path, before: text, written })))
        }
        None => Ok((key.to_string(), Vec::new(), None)),
    }
}

/// A field's write taken back (its « Annuler », review 66 R66-2): the card's text as it was before
/// it, byte for byte (its PREF, parameters, groups, an address's parts and its name line, as
/// MCP's Undo puts a whole file back), never the field written again over the card; only while
/// its file still holds what that write wrote (`Kept::written`, never a read after it that a sync
/// could have written first, review 79 R79-N1), the same lines in any folding, the properties in
/// any order, each property's own lines in theirs, REV and PRODID aside (`same_lines`: a server
/// that answered the write's PUT without an ETag has the card fetched again, laid out its own way,
/// review 68 R68-N4). Changed since (another device,
/// by hand, a server that changed a line): nothing is written, and it says so. The accounts
/// whose sync is to run.
pub(crate) fn put_back(kept: &Kept) -> Result<Vec<String>, String> {
    let now = crate::files::read_to_string(&kept.path).map_err(|_| tr().text("contact-gone", None))?;
    if now != kept.written && !same_lines(&now, &kept.written) {
        return Err(tr().text("contact-changed-since", None));
    }
    vdir::write_item(&kept.path, &kept.before)?;
    Ok(crate::pim::account_of(&kept.path).into_iter().collect())
}

/// Whether two texts of one card say the same lines, whatever the order of their properties,
/// their folding and their line ends, REV and PRODID aside (which a server stamps as it stores a
/// card): what a card fetched again after its PUT (no ETag in the server's answer) says of the
/// text Sioul wrote. Each property's own lines keep their order (review 80 R80-5): ez-vcard pairs
/// a 3.0 card's LABELs with its addresses by their order, and the first number is the one called,
/// so two of them swapped elsewhere is a change. Any line changed, added, taken out or moved
/// among its property's, a parameter's case included: not the same.
fn same_lines(a: &str, b: &str) -> bool {
    let lines = |text: &str| {
        let mut by_name: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
        for line in sioul_core::lines::unfold(text).into_iter().map(|l| l.trim_end().to_string()).filter(|l| !l.is_empty()) {
            let name = sioul_core::lines::name(&line);
            if !matches!(name.as_str(), "REV" | "PRODID") {
                by_name.entry(name).or_default().push(line);
            }
        }
        by_name
    };
    lines(a) == lines(b)
}

/// The books a card's « Carnet » offers ([{value: place, word}]): those it can go into, as the
/// page's chooser offered them (`pim::books`), its own first when it can only be read (shown,
/// never offered to move into).
pub(crate) fn books(record: &Value) -> Vec<Value> {
    let config = load_config();
    let mut out: Vec<Value> = contacts::writable_books().into_iter().map(|b| json!({ "value": place_of(&b), "word": b.label(&config, tr()) })).collect();
    let own = record["book"].as_str().unwrap_or_default();
    if !own.is_empty() && !out.iter().any(|b| b["value"] == own) {
        out.insert(0, json!({ "value": own, "word": record["book_name"].as_str().unwrap_or(own) }));
    }
    out
}

/// The books a card can go into (`contacts::writable_books`): open, and not refused by their
/// server (`pim::books`' own list).
fn target_of(place: &str) -> Option<Collection> {
    vdir::collections(Kind::Contacts).into_iter().find(|c| !c.read_only && !vdir::State::load(&c.state_path()).refused && place_of(c) == place)
}

/// The card moved into the book at `place` through the moves' journal (`vdir::move_item`: a
/// step cut short is finished, never both, never neither); its new key and both accounts.
/// The same book: as it is.
fn moved(from: &Path, place: &str) -> Result<(String, Vec<String>), String> {
    let target = target_of(place).ok_or_else(|| tr().text("dav-no-book", None))?;
    if from.parent() == Some(target.dir.as_path()) {
        return Ok((from.display().to_string(), Vec::new()));
    }
    let to = contacts::new_path(&target);
    vdir::move_item(from, &to)?;
    let accounts = [crate::pim::account_of(from), Some(target.account.clone())].into_iter().flatten().collect();
    Ok((to.display().to_string(), accounts))
}

/// What moving the card into the book at `place` would cost, asked before the move as the
/// page's chooser asked it before the side card: {losses: \[words\], reach: \[sentences\]}, each
/// empty when nothing is to be said. Read off the window's thread (`ask("contact-move")`).
pub(crate) fn move_check(asked: &str) -> String {
    let asked: Value = serde_json::from_str(asked).unwrap_or_default();
    let (key, place) = (asked["key"].as_str().unwrap_or_default(), asked["book"].as_str().unwrap_or_default());
    let nothing = || json!({ "key": key, "book": place, "losses": [], "reach": [] }).to_string();
    let (Ok((path, book, text)), Some(target)) = (opened(key), target_of(place)) else { return nothing() };
    if path.parent() == Some(target.dir.as_path()) {
        return nothing();
    }
    let config = load_config();
    let provider = sioul_core::capabilities::provider_of(config.account(&target.account));
    let losses: Vec<String> = sioul_core::capabilities::contact_losses(&text, provider).iter().map(|l| tr().text(&format!("loss-{l}"), None)).collect();
    let reach = contacts::read(&path, &book).map(|card| sioul_core::addressbooks::reach_of_move(&[&card], &target, &config, &sioul_core::porch::Senders::load(&config), tr())).unwrap_or_default();
    json!({ "key": key, "book": place, "name": target.label(&config, tr()), "losses": losses, "reach": if reach.crosses { reach.said } else { Vec::new() } }).to_string()
}

/// A new card made from its side card's record, written once into its book: the one its
/// `book` names, else the one Sioul chooses first (`pim::new_contact_book`), kept as the book
/// of the last card made here when chosen; the accounts' sync run. Its key.
pub(crate) fn make(shared: &Shared, record: &Value) -> Result<String, String> {
    let chosen = record["book"].as_str().unwrap_or_default().trim().to_string();
    let book = if chosen.is_empty() {
        let place = crate::pim::new_contact_book(shared);
        contacts::writable_books().into_iter().find(|b| place_of(b) == place).ok_or_else(|| tr().text("dav-no-book", None))?
    } else {
        contacts::book_to_write(&chosen).map_err(|refused| match refused {
            contacts::BookRefused::Gone => tr().text("contact-book-gone", None),
            contacts::BookRefused::Closed(book) => crate::backend::say("contact-book-closed", &[("book", book.label(&load_config(), tr()))]),
        })?
    };
    let path = made_in(&book, record)?;
    if !chosen.is_empty() {
        crate::work::keep_contact_book(shared, &chosen);
    }
    if let Some(account) = crate::pim::account_of(&path) {
        crate::pim::nudge(shared, &account);
    }
    Ok(path.display().to_string())
}

/// The card a new contact's record makes (`contacts::new_card`: vCard 3.0, its own UID),
/// marked as an organisation's in the same text when its `kind` says so, written once into
/// `book`. Its file.
pub(crate) fn made_in(book: &Collection, record: &Value) -> Result<PathBuf, String> {
    let words = |field: &str| record[field].as_str().unwrap_or_default().trim().to_string();
    let labelled = |field: &str| -> Vec<contacts::Labeled> {
        record[field]
            .as_array()
            .into_iter()
            .flatten()
            .map(|e| contacts::Labeled { label: e["label"].as_str().unwrap_or_default().trim().to_string(), value: e["value"].as_str().map_or_else(|| e.as_str().unwrap_or_default().to_string(), str::to_string).trim().to_string() })
            .filter(|e| !e.value.is_empty())
            .collect()
    };
    let list = |field: &str| -> Vec<String> { record[field].as_array().into_iter().flatten().filter_map(Value::as_str).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect() };
    let edit = contacts::ContactEdit {
        name: words("name"),
        emails: labelled("emails"),
        phones: labelled("phones"),
        org: words("org"),
        title: words("title"),
        addresses: labelled("addresses"),
        birthday: words("birthday"),
        notes: words("notes"),
        urls: list("urls"),
        categories: Some(list("categories")).filter(|c| !c.is_empty()),
        ..contacts::ContactEdit::default()
    };
    if edit.name_or_parts().is_empty() && edit.emails.is_empty() {
        return Err(tr().text("contact-no-name", None));
    }
    let text = contacts::new_card(&edit);
    let text = if words("kind") == "org" { contacts::as_office(&text).unwrap_or(text) } else { text };
    let path = contacts::new_path(book);
    vdir::write_item(&path, &text)?;
    Ok(path)
}

/// A card made a moment ago taken back (its « Annuler »): its file alone removed through the
/// door, which tells its server at the next sync as any card removed here.
pub(crate) fn unmake(shared: &Shared, key: &str) -> Result<(), String> {
    let path = crate::pim::ours(key).ok_or_else(|| tr().text("contact-gone", None))?;
    vdir::remove_item(&path)?;
    if let Some(account) = crate::pim::account_of(&path) {
        crate::pim::nudge(shared, &account);
    }
    Ok(())
}

/// Whether the card may go: a card of a book you only read stays, said why.
pub(crate) fn removable(key: &str) -> Result<(PathBuf, String), String> {
    let path = crate::pim::ours(key).ok_or_else(|| tr().text("contact-gone", None))?;
    if vdir::address_book_read_only(&path) == Some(true) || crate::pim::collection_of(&path).is_some_and(|b| b.read_only) {
        return Err(tr().text("contact-read-only", None));
    }
    let account = crate::pim::account_of(&path).ok_or_else(|| tr().text("contact-gone", None))?;
    Ok((path, account))
}

/// What a new contact's line gives as it is typed (side cards §2.3): its e-mail addresses
/// (words with an « @ » and a dot after it) and its numbers (runs of digits, spaces, dots,
/// dashes and brackets, a « + » first, holding six digits at least), each as an unlabelled
/// entry; the words left its name. Pure reading.
pub(crate) fn line_of(line: &str) -> (String, Vec<String>, Vec<String>) {
    // A run of numbers ended: a phone's when it holds six digits, else words of the name.
    fn close<'a>(number: &mut Vec<&'a str>, name: &mut Vec<&'a str>, phones: &mut Vec<String>) {
        if number.iter().flat_map(|w| w.chars()).filter(char::is_ascii_digit).count() >= 6 {
            phones.push(number.join(" "));
        } else {
            name.extend(number.iter().copied());
        }
        number.clear();
    }
    let (mut emails, mut phones) = (Vec::new(), Vec::new());
    let (mut name, mut number): (Vec<&str>, Vec<&str>) = (Vec::new(), Vec::new());
    for word in line.split_whitespace() {
        let bare = word.trim_matches(|c: char| matches!(c, '<' | '>' | ',' | ';' | '(' | ')'));
        if bare.split_once('@').is_some_and(|(user, host)| !user.is_empty() && host.contains('.') && !host.starts_with('.') && !host.ends_with('.')) {
            close(&mut number, &mut name, &mut phones);
            emails.push(bare.to_string());
            continue;
        }
        if word.chars().all(|c| c.is_ascii_digit() || matches!(c, '+' | '.' | '-' | '(' | ')' | '/')) && word.chars().any(|c| c.is_ascii_digit()) {
            number.push(word);
            continue;
        }
        close(&mut number, &mut name, &mut phones);
        name.push(word);
    }
    close(&mut number, &mut name, &mut phones);
    (name.join(" ").trim().to_string(), emails, phones)
}

/// Its file put out of the lists for « Annuler »'s ten seconds, then removed by the mail
/// queue's removal (`mail::schedule_removal`), as the page's Delete always did: nothing
/// reaches its server before then (the owner's decision of 25 December 2026, 4).
pub(crate) fn remove(qt: &crate::backend::QtThread, shared: &std::sync::Arc<Shared>, key: &str) -> Result<(), String> {
    let (path, account) = removable(key)?;
    crate::mail::schedule_removal(qt, shared, &account, path, tr().text("undo-contact-deleted", None));
    crate::pim::show_pim(qt, shared);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A book of this device's own for one test, emptied first.
    fn book(id: &str) -> Collection {
        sioul_core::config::stand_ins_only();
        let _ = std::fs::remove_dir_all(Kind::Contacts.root().join(vdir::LOCAL).join(id));
        vdir::prepare(Kind::Contacts, vdir::LOCAL, id, "Zz card", None).unwrap();
        vdir::collections(Kind::Contacts).into_iter().find(|c| c.account == vdir::LOCAL && c.id == id).unwrap()
    }

    /// A card rich in what the side card does not show, as phones and servers write them.
    const RICH: &str = "BEGIN:VCARD\r\nVERSION:3.0\r\nPRODID:-//Example//Phone 1.0//EN\r\nUID:zz-card-rich\r\n\
        FN:Lou Exemple\r\nN:Exemple;Lou;Marie;Dr;\r\nNICKNAME:Lulu\r\nORG:Exemple SARL;Atelier\r\nTITLE:Architecte\r\n\
        EMAIL;TYPE=INTERNET,WORK,PREF:lou@example.org\r\nitem1.EMAIL;TYPE=INTERNET:lou@example.com\r\nitem1.X-ABLabel:club\r\n\
        TEL;TYPE=VOICE,CELL;PREF=1:+33 6 00 00 00 00\r\nTEL;TYPE=X-SECOURS:+33 4 00 00 00 01\r\nTEL;TYPE=WORK,HOME:+33 4 00 00 00 03\r\n\
        ADR;TYPE=HOME;LABEL=\"1 rue\":BP 12;Bât. B;1 rue de l\\'Exemple;Lyon;Rhône;69000;France\r\n\
        BDAY;X-APPLE-OMIT-YEAR=1604:1604-05-12\r\nNOTE:Lunch\\, then the market\r\nURL;TYPE=WORK:https://example.org/lou\r\n\
        CATEGORIES:Amis,Chorale\r\nX-OTHER-APP;X-PARAM=1:keep me\r\nGEO:45.764;4.8357\r\nPHOTO;ENCODING=b;TYPE=JPEG:AAAA\r\n\
        REV:20261001T120000Z\r\nEND:VCARD\r\n";

    /// Every field of a contact's side card, read from its file and sent back as the card sends
    /// it (`things::value_for`): nothing written, the file byte for byte; one field changed
    /// writes that property alone; a label typed keeps the line's TYPE; a card of a book you
    /// only read is never written (card-unity step 13e).
    #[test]
    fn a_contact_read_and_written_back_as_read_changes_nothing() {
        let book = book("zz-card-same");
        let file = book.dir.join("rich.vcf");
        vdir::store_item(&file, RICH).unwrap();
        let key = file.display().to_string();
        let record = read(&key).unwrap();
        assert_eq!((record["book"].as_str(), record["read_only"].as_bool(), record["uid"].as_str()), (Some(format!("{}/{}", vdir::LOCAL, book.id).as_str()), Some(false), Some("zz-card-rich")), "{record}");
        let sheet = sioul_core::sheets::sheet("contact").unwrap();
        for spot in sheet.spots {
            // As the card sends it: a flag ticked or not (the office mark), any other value as held.
            let held = if spot.editor == sioul_core::sheets::Editor::Flag { json!(record[spot.field] == spot.on()) } else { record[spot.field].clone() };
            let sent = crate::things::value_for(spot, &held).unwrap();
            assert_eq!(write_field(&key, spot.field, &sent, None).unwrap(), (key.clone(), Vec::new(), None), "{} written back as read", spot.field);
            assert_eq!(std::fs::read_to_string(&file).unwrap(), RICH, "{}: the file byte for byte", spot.field);
        }
        assert_eq!(uri_of(&key), sioul_core::links::contact_uri("zz-card-rich"));
        // A label typed on a number: its line keeps its TYPE, the label written as phones write one.
        let mut phones = record["phones"].clone();
        phones[2]["label"] = json!("Bureau");
        let sent = crate::things::value_for(sheet.spots.iter().find(|s| s.field == "phones").unwrap(), &phones).unwrap();
        write_field(&key, "phones", &sent, None).unwrap();
        let after = std::fs::read_to_string(&file).unwrap();
        let lines = sioul_core::lines::unfold(&after);
        assert!(lines.contains(&"item2.TEL;TYPE=WORK,HOME:+33 4 00 00 00 03".to_string()) && lines.contains(&"item2.X-ABLabel:Bureau".to_string()), "{after}");
        let others = |t: &str| sioul_core::lines::unfold(t).into_iter().filter(|l| !l.contains("+33 4 00 00 00 03") && !l.starts_with("item2.") && !l.starts_with("REV:")).collect::<Vec<_>>();
        assert_eq!(others(&after), others(RICH), "the other lines as they were");
        assert_eq!(read(&key).unwrap()["phones"][2]["label"], "Bureau", "read back as typed");
        // A book you only read: shown, every field kept, never written.
        let state = vdir::state_path(vdir::LOCAL, Kind::Contacts, &book.id);
        let mut marks = vdir::State::load(&state);
        marks.read_only = true;
        marks.save(&state).unwrap();
        let locked = read(&key).unwrap();
        assert_eq!((locked["read_only"].as_bool(), locked["stays"].as_bool(), locked["fixed"].as_array().map(Vec::len)), (Some(true), Some(true), Some(FIELDS.len())), "{locked}");
        assert!(write_field(&key, "notes", &json!("x"), None).is_err() && removable(&key).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), after, "nothing written");
        let _ = std::fs::remove_dir_all(&book.dir);
    }

    /// A field's « Annuler » puts the card's text back byte for byte (review 66 R66-2): the office
    /// mark's ✕ on a 3.0 card (Apple's mark, its name in its organisation, `N:;;;;`) and on a 4.0
    /// card (`KIND:org`), an address changed (its post-office box, extended line and LABEL), a
    /// number changed (its PREF and X- parameters). Changed since its write (a sync): refused,
    /// said, nothing written. A move into another book taken back by a move back: the card in its
    /// book again, its text as it was, under the key the move back gives, which the card follows
    /// (R66-6); the key it had before is gone.
    #[test]
    fn a_field_s_undo_puts_the_card_back_byte_for_byte() {
        let book = book("zz-card-back");
        let sheet = sioul_core::sheets::sheet("contact").unwrap();
        let spot = |field: &str| sheet.spots.iter().find(|s| s.field == field).unwrap();
        let three = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:zz-back-3\r\nFN:Cabinet Exemple\r\nORG:Cabinet Exemple\r\nN:;;;;\r\nX-ABShowAs:COMPANY\r\nREV:20261001T120000Z\r\nEND:VCARD\r\n";
        let four = "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:zz-back-4\r\nKIND:org\r\nFN:Cabinet Exemple\r\nORG:Cabinet Exemple\r\nN:;;;;\r\nREV:20261001T120000Z\r\nEND:VCARD\r\n";
        let office_off = |_: &Value| json!(false);
        let address = |record: &Value| {
            let mut all = record["addresses"].clone();
            all[0]["value"] = json!("BP 12\nBât. B\n2 rue de l'Exemple\n69000 Lyon\nRhône\nFrance");
            all
        };
        let number = |record: &Value| {
            let mut all = record["phones"].clone();
            all[0]["value"] = json!("+33 6 00 00 00 09");
            all
        };
        let cases: [(&str, &str, &str, &dyn Fn(&Value) -> Value); 4] = [("office-3", three, "kind", &office_off), ("office-4", four, "kind", &office_off), ("address", RICH, "addresses", &address), ("number", RICH, "phones", &number)];
        for (name, text, field, change) in cases {
            let file = book.dir.join(format!("{name}.vcf"));
            vdir::store_item(&file, text).unwrap();
            let key = file.display().to_string();
            let sent = crate::things::value_for(spot(field), &change(&read(&key).unwrap())).unwrap();
            let (now, _, kept) = write_field(&key, field, &sent, None).unwrap();
            let kept = kept.unwrap_or_else(|| panic!("{name}: written"));
            assert_eq!((now.as_str(), kept.before.as_str()), (key.as_str(), text), "{name}");
            assert_ne!(std::fs::read_to_string(&file).unwrap(), text, "{name}: changed");
            put_back(&kept).unwrap();
            assert_eq!(std::fs::read_to_string(&file).unwrap(), text, "{name}: byte for byte");
            // Changed since its write (a sync wrote it): refused, nothing written.
            let (_, _, kept) = write_field(&key, field, &sent, None).unwrap();
            let kept = kept.unwrap();
            let synced = kept.written.replace("END:VCARD", "NOTE:from the server\r\nEND:VCARD");
            vdir::store_item(&file, &synced).unwrap();
            assert_eq!(put_back(&kept), Err(tr().text("contact-changed-since", None)), "{name}");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), synced, "{name}: nothing written");
            // Fetched again after a PUT its server answered without an ETag (review 68 R68-N4): the
            // same lines laid out the server's way (its REV, its order, its line ends): put back.
            vdir::store_item(&file, text).unwrap();
            let (_, _, kept) = write_field(&key, field, &sent, None).unwrap();
            let kept = kept.unwrap_or_else(|| panic!("{name}: written again"));
            let mut lines = sioul_core::lines::unfold(&kept.written);
            let uid = lines.remove(lines.iter().position(|l| l.starts_with("UID:")).unwrap());
            let end = lines.len() - 1;
            lines.insert(end, uid);
            for line in lines.iter_mut().filter(|l| l.starts_with("REV:")) {
                *line = "REV:20300101T000000Z".to_string();
            }
            let refetched = lines.join("\n") + "\n";
            assert_ne!(refetched, kept.written, "{name}");
            vdir::store_item(&file, &refetched).unwrap();
            put_back(&kept).unwrap_or_else(|e| panic!("{name}: refused after the server's own layout: {e}"));
            assert_eq!(std::fs::read_to_string(&file).unwrap(), text, "{name}: put back byte for byte");
            // The same layout with a line changed: refused.
            let (_, _, kept) = write_field(&key, field, &sent, None).unwrap();
            let kept = kept.unwrap();
            let changed = kept.written.replace("FN:", "FN:Autre ");
            vdir::store_item(&file, &changed).unwrap();
            assert_eq!(put_back(&kept), Err(tr().text("contact-changed-since", None)), "{name}: a line changed");
        }
        // Two addresses of one card swapped elsewhere (review 80 R80-5): their 3.0 LABELs pair by
        // order, so the swap is a change, never undone; the same lines with the properties moved
        // (UID before END, as a server lays them out) are put back.
        let two = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:zz-back-two\r\nFN:Lou Exemple\r\nADR;TYPE=HOME:;;1 rue A;Lyon;;69001;France\r\nLABEL;TYPE=HOME:1 rue A\r\nADR;TYPE=HOME:;;2 rue B;Lyon;;69002;France\r\nLABEL;TYPE=HOME:2 rue B\r\nNOTE:avant\r\nREV:20261001T120000Z\r\nEND:VCARD\r\n";
        let file = book.dir.join("two.vcf");
        vdir::store_item(&file, two).unwrap();
        let key = file.display().to_string();
        let (_, _, kept) = write_field(&key, "notes", &json!("après"), None).unwrap();
        let kept = kept.unwrap();
        let (a, b) = ("ADR;TYPE=HOME:;;1 rue A;Lyon;;69001;France", "ADR;TYPE=HOME:;;2 rue B;Lyon;;69002;France");
        assert!(kept.written.contains(a) && kept.written.contains(b), "{}", kept.written);
        let swapped = kept.written.replace(a, "\u{1}").replace(b, a).replace('\u{1}', b);
        assert_ne!(swapped, kept.written);
        vdir::store_item(&file, &swapped).unwrap();
        assert_eq!(put_back(&kept), Err(tr().text("contact-changed-since", None)), "two addresses swapped elsewhere");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), swapped, "nothing written");
        let moved = kept.written.replace("UID:zz-back-two\r\n", "").replace("END:VCARD", "UID:zz-back-two\r\nEND:VCARD");
        assert_ne!(moved, kept.written);
        vdir::store_item(&file, &moved).unwrap();
        put_back(&kept).unwrap_or_else(|e| panic!("refused after the server's own order of properties: {e}"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), two, "put back byte for byte");
        // A move, then a move back: its book again, its text as it was, under the key given back.
        let other = self::book("zz-card-back-to");
        let file = book.dir.join("moved.vcf");
        vdir::store_item(&file, RICH).unwrap();
        let key = file.display().to_string();
        let (there, _, kept) = write_field(&key, "book", &json!(place_of(&other)), None).unwrap();
        assert!(kept.is_none() && Path::new(&there).parent() == Some(other.dir.as_path()), "{there}");
        let (back, _, _) = write_field(&there, "book", &json!(place_of(&book)), None).unwrap();
        assert_eq!(Path::new(&back).parent(), Some(book.dir.as_path()), "{back}");
        assert_eq!((std::fs::read_to_string(&back).unwrap().as_str(), read(&back).unwrap()["uid"].as_str()), (RICH, Some("zz-card-rich")));
        assert!(read(&key).is_err() && read(&there).is_err(), "the keys it had are gone: the card follows the one given back");
        let _ = std::fs::remove_dir_all(&book.dir);
        let _ = std::fs::remove_dir_all(&other.dir);
    }

    /// A change's answer reads its field from the text the writer wrote (`Kept::written`), never a
    /// second read of the file (review 78 R78-N2): a sync that writes the file right after gives
    /// its own lines to a read, never to that answer; and Undo compares the file with that text
    /// alone, so the sync's change is never undone (review 79 R79-N1). Fails without R79-N1:
    /// `Kept` then needs `after`, the read after the write, which Undo compared with instead.
    #[test]
    fn a_change_s_answer_reads_the_text_written() {
        let book = book("zz-card-written");
        let file = book.dir.join("four.vcf");
        vdir::store_item(&file, "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:zz-written-bytes\r\nFN:Lou Exemple\r\nTEL;VALUE=uri;TYPE=cell:tel:+33-6-00-00-00-00\r\nTEL;VALUE=uri;TYPE=work:tel:+33-4-00-00-00-01\r\nREV:20261001T120000Z\r\nEND:VCARD\r\n").unwrap();
        let key = file.display().to_string();
        let sheet = sioul_core::sheets::sheet("contact").unwrap();
        let spot = sheet.spots.iter().find(|s| s.field == "phones").unwrap();
        let mut phones = read(&key).unwrap()["phones"].clone();
        phones[0]["value"] = json!("06 12 34 56 78");
        let sent = crate::things::value_for(spot, &phones).unwrap();
        let (_, _, kept) = write_field(&key, "phones", &sent, None).unwrap();
        let kept = kept.unwrap();
        assert_eq!(kept.written, std::fs::read_to_string(&file).unwrap(), "the text written, byte for byte");
        let written = field_written(&kept, "phones");
        assert_eq!(written, contacts::card_fields(&kept.written)["phones"]);
        assert_eq!((written[0]["value"].as_str(), written[0]["was"].as_str()), (Some("tel:06-12-34-56-78"), Some("tel:06-12-34-56-78")), "the writer's layout: {written}");
        // A sync writes the file again before any second read: the answer keeps what was written.
        let synced = kept.written.replace("tel:+33-4-00-00-00-01", "tel:+33-4-00-00-00-99");
        vdir::store_item(&file, &synced).unwrap();
        assert_eq!(field_written(&kept, "phones")[1]["value"].as_str(), Some("tel:+33-4-00-00-00-01"), "never the sync's line");
        assert_eq!(read(&key).unwrap()["phones"][1]["value"].as_str(), Some("tel:+33-4-00-00-00-99"), "a read says it");
        // Undo compares the file with the text written, never a read after it (review 79 R79-N1):
        // a sync that wrote the file right after the write (before any such read) is never undone.
        let kept_after_sync = Kept { path: file.clone(), before: kept.before.clone(), written: kept.written.clone() };
        assert_eq!(put_back(&kept_after_sync), Err(tr().text("contact-changed-since", None)), "the sync's line kept");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), synced, "nothing written");
        // The text written there again, laid out its server's way (R68-N4): put back.
        let refetched = sioul_core::lines::unfold(&kept.written).into_iter().map(|l| if l.starts_with("REV:") { "REV:20300101T000000Z".to_string() } else { l }).collect::<Vec<_>>().join("\n") + "\n";
        vdir::store_item(&file, &refetched).unwrap();
        put_back(&kept).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), kept.before, "put back byte for byte");
        let _ = std::fs::remove_dir_all(&book.dir);
    }

    /// A contact made on its card is written to its book once, with what its card held, an
    /// office's mark in the same write; its address by its UID; a card with nothing to name it
    /// is refused, nothing written.
    #[test]
    fn a_contact_made_is_written_to_its_book_once() {
        let book = book("zz-card-made");
        let record = json!({ "name": "Cabinet Exemple", "emails": [{ "label": "work", "value": "accueil@example.org" }], "phones": [{ "label": "Standard", "value": "04 00 00 00 00" }], "birthday": "--05-12", "kind": "org", "categories": ["Santé"], "book": format!("{}/{}", vdir::LOCAL, book.id) });
        let path = made_in(&book, &record).unwrap();
        assert_eq!(book.items(), vec![path.clone()], "one file");
        let key = path.display().to_string();
        let read = read(&key).unwrap();
        assert_eq!((read["name"].as_str(), read["kind"].as_str(), read["birthday"].as_str()), (Some("Cabinet Exemple"), Some("org"), Some("--05-12")), "{read}");
        assert_eq!((read["emails"].clone(), read["phones"].clone(), read["categories"].clone()), (json!([{ "label": "work", "value": "accueil@example.org", "was": "accueil@example.org", "at": 0, "of": 1, "was_label": "work" }]), json!([{ "label": "Standard", "value": "04 00 00 00 00", "was": "04 00 00 00 00", "at": 0, "of": 1, "was_label": "Standard" }]), json!(["Santé"])));
        assert!(uri_of(&key).starts_with("sioul:contact/"));
        assert!(made_in(&book, &json!({ "name": " ", "phones": [{ "label": "", "value": "04" }] })).is_err());
        assert_eq!(book.items().len(), 1, "nothing more written");
        let _ = std::fs::remove_dir_all(&book.dir);
    }

    /// A new contact's line: its address and its number read, the rest its name, in any order
    /// (side cards §2.3).
    #[test]
    fn the_line_reads_an_address_and_a_number() {
        assert_eq!(line_of("Jeanne Martin jeanne@example.org 06 12 34 56 78"), ("Jeanne Martin".to_string(), vec!["jeanne@example.org".to_string()], vec!["06 12 34 56 78".to_string()]));
        assert_eq!(line_of("+33 6 12 34 56 78 <lou@example.net> Lou"), ("Lou".to_string(), vec!["lou@example.net".to_string()], vec!["+33 6 12 34 56 78".to_string()]));
        assert_eq!(line_of("Boulangerie du 12"), ("Boulangerie du 12".to_string(), vec![], vec![]), "a short number stays in the name");
        assert_eq!(line_of("Plombier 04.78.00.00.00"), ("Plombier".to_string(), vec![], vec!["04.78.00.00.00".to_string()]));
        assert_eq!(line_of("a@b x@example.org"), ("a@b".to_string(), vec!["x@example.org".to_string()], vec![]), "an address needs its domain");
    }
}
