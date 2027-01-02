// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The sender of a message and their contact card (SenderCard.qml; docs/client.md, "A
//! sender's contact card"): one way for a text, another app's message, an e-mail and a paper
//! letter. Known, their card opens; else a new card is filled with what the message gives (a
//! number, an e-mail address, a postal address), or that one line is added to a card there.
//!
//! What this file does is read only: a new card is made by its side card, a line is added by
//! `things::add_line`, each after the person asked for it. Nothing here is offered to agents.
//!
//! I/O: every address book, the texts or a letter's text, off the window's thread (`act_off`).

use crate::backend::{load_config, tr};
use serde_json::{Value, json};
use sioul_core::contacts::{self, Contact};
use sioul_core::letters::SenderBlock;
use sioul_core::persons::Persons;
use sioul_core::phones::Region;

/// The most cards a search gives.
const MOST: usize = 40;

/// Who sent a message, as it gives them: the one line a card would hold of them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Sender {
    /// "phones", "emails" or "addresses".
    field: &'static str,
    /// The number as it is shown, the mail address, or the postal address on its lines; "" when
    /// the message gives none (a letter whose address could not be read).
    value: String,
    /// Their name as the message gives it; "" for none.
    name: String,
}

/// `Sioul::act_off`'s "sender-card": "find" ({text} a text's address, {letter} a letter's id,
/// {phone} or {email}, with {name}): `found`'s answer; "search" ({query, field, value}): the
/// cards a line can be added to, `rows`.
pub(crate) fn call(shared: &crate::backend::Shared, verb: &str, asked: &Value) -> Value {
    let region = sioul_core::reach::region(&load_config());
    let text = |key: &str| asked[key].as_str().unwrap_or_default();
    match verb {
        "find" => match sender_of(asked, region) {
            Ok(sender) => found(&sender, &cards(shared), region),
            Err(problem) => json!({ "problem": problem }),
        },
        "search" => {
            let all = cards(shared);
            json!({ "cards": rows(contacts::search(&all, text("query")).into_iter(), text("field"), text("value"), region) })
        }
        _ => json!({ "problem": format!("{verb}: not an act") }),
    }
}

/// Whether an address block of a letter is the household's own: someone of it named there
/// (`names`: the names you go by), or the home of one of them. A place of work is not one, since
/// an employer writes from there.
pub(crate) fn ours(block: &SenderBlock, persons: &Persons, names: &[String]) -> bool {
    let home = |person: &sioul_core::persons::Person| person.place("home").is_some_and(|home| sioul_core::letters::same_place(block, &home.lines, &home.postcode));
    !persons.addressed(&block.name, names).is_empty() || home(&persons.me) || persons.persons.iter().filter(|p| p.relation().holds_papers()).any(home)
}

/// Every card, less those being deleted (within their seconds of « Undo »: `mail::hidden_pim`).
fn cards(shared: &crate::backend::Shared) -> Vec<Contact> {
    let (removed, _) = crate::mail::hidden_pim(shared);
    contacts::all().into_iter().filter(|c| !removed.contains(std::path::Path::new(&c.key))).collect()
}

/// The name a letter's sender goes by: as `letters::read` took it, unless that is someone of the
/// household (`persons.addressed`: the addressee stands first in some letters), or a name with
/// a civility; then the first line over the address found (`block`), else none.
fn letter_name(sender: &str, block: Option<&SenderBlock>, persons: &Persons, names: &[String]) -> String {
    let read = sioul_core::letters::first_column(sender);
    if persons.addressed(&read, names).is_empty() && sioul_core::letters::without_civility(&read).is_none() {
        return read;
    }
    let over = block.and_then(|b| b.name.lines().next()).unwrap_or_default();
    sioul_core::letters::without_civility(over).unwrap_or(over).trim().to_string()
}

/// The sender asked about; what went wrong when their message is gone.
fn sender_of(asked: &Value, region: Option<&'static Region>) -> Result<Sender, String> {
    let text = |key: &str| asked[key].as_str().unwrap_or_default().trim().to_string();
    let number = |number: &str, name: String| {
        let shown = sioul_core::calls::shown_number(&sioul_core::porch::number_key(number, region).unwrap_or_else(|| number.to_string()), region);
        // A number alone is no name, nor are the words the Porch says for none (`phonemsgs`' `who`).
        let said = ["calls-who-stranger", "phonemsgs-who-someone"].iter().any(|words| name == tr().text(words, None));
        let name = if name == shown || name == number || said { String::new() } else { name };
        Sender { field: "phones", value: shown, name }
    };
    if !text("text").is_empty() {
        let object = crate::texts::object(&text("text")).ok_or_else(|| tr().text("text-card-gone", None))?;
        // Several people, a short number or a service's name: no number a card could hold.
        return Ok(if object.number.is_empty() { Sender { field: "phones", value: String::new(), name: object.who } } else { number(&object.number, object.who) });
    }
    if !text("letter").is_empty() {
        let gone = || tr().text("sender-letter-gone", None);
        let letters = load_config().places().and_then(|places| sioul_core::letters::Letters::load_at(&places).ok()).ok_or_else(gone)?;
        let letter = letters.get(&text("letter")).ok_or_else(gone)?;
        let persons = Persons::load(&Persons::default_path());
        let names = crate::persons::own_names(&load_config());
        let block = letters.sender_address(letter, &|block| ours(block, &persons, &names));
        let name = letter_name(&letter.reading.sender, block.as_ref(), &persons, &names);
        return Ok(Sender { field: "addresses", value: block.map(|b| b.address()).unwrap_or_default(), name });
    }
    if !text("phone").is_empty() {
        return Ok(number(&text("phone"), text("name")));
    }
    let email = text("email");
    // A name that only repeats the address is no name.
    let name = if text("name").eq_ignore_ascii_case(&email) { String::new() } else { text("name") };
    Ok(Sender { field: "emails", value: email, name })
}

/// Whether a card holds this line already, however it writes it.
fn holds(values: &[&str], field: &str, value: &str, region: Option<&Region>) -> bool {
    let plain = |text: &str| sioul_core::text::fold(text).into_iter().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect::<String>().to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    match field {
        "phones" => {
            let key = sioul_core::porch::number_key(value, region);
            key.is_some() && values.iter().any(|v| sioul_core::porch::number_key(v, region) == key)
        }
        "emails" => values.iter().any(|v| v.trim().eq_ignore_ascii_case(value.trim())),
        _ => values.iter().any(|v| plain(v) == plain(value)),
    }
}

/// A contact's lines of `field`.
fn lines_of<'a>(contact: &'a Contact, field: &str) -> Vec<&'a str> {
    match field {
        "phones" => &contact.phones,
        "emails" => &contact.emails,
        _ => &contact.addresses,
    }
    .iter()
    .map(|l| l.value.as_str())
    .collect()
}

/// Cards as the sheet lists them, [{key, name, detail}]: those a line can be added to alone (not
/// one in an address book you only read, nor one that holds it already), `MOST` at most.
fn rows<'a>(cards: impl Iterator<Item = &'a Contact>, field: &str, value: &str, region: Option<&Region>) -> Vec<Value> {
    cards.filter(|c| !c.read_only && !holds(&lines_of(c, field), field, value, region)).take(MOST).map(row).collect()
}

/// One card in a list: its name, and what tells two of the same name apart.
fn row(contact: &Contact) -> Value {
    let first = |list: &[contacts::Labeled]| list.iter().map(|l| l.value.trim().to_string()).find(|v| !v.is_empty());
    let name = [&contact.name, &contact.org].into_iter().map(|n| n.trim().to_string()).find(|n| !n.is_empty()).or_else(|| first(&contact.emails)).unwrap_or_default();
    let org = (!contact.org.trim().is_empty() && contact.org.trim() != name).then(|| contact.org.trim().to_string());
    let detail = [org, first(&contact.phones), first(&contact.emails), (!contact.book.is_empty()).then(|| contact.book.clone())].into_iter().flatten().collect::<Vec<_>>().join("  ·  ");
    json!({ "key": contact.key, "name": name, "detail": detail })
}

/// A new card's first fields, as its side card starts with them (`CardHost.startNew`): the name,
/// and the one line of `field`; each left out when empty. « Add… » fills from it too
/// (`work::add_fill`).
pub(crate) fn new_card(name: &str, field: &str, value: &str) -> Value {
    let mut fill = json!({});
    if !name.is_empty() {
        fill["name"] = json!(name);
    }
    if !value.is_empty() {
        fill[field] = json!([{ "label": "", "value": value }]);
    }
    fill
}

/// A name as the sheet's title says it: 80 characters at most, a hostile one of thousands would
/// leave no room under it.
fn short(name: &str) -> String {
    let line = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= 80 { line } else { line.chars().take(79).chain(std::iter::once('…')).collect() }
}

/// The one card meant among those that hold the same number or address: the only one; the only
/// one under the message's own name; else the only one you can write, when all bear one name (a
/// colleague's book read only, your own beside it). None: several people's, to choose from.
fn one_of<'a>(cards: &[&'a Contact], name: &str) -> Option<&'a Contact> {
    let only = |list: Vec<&'a Contact>| if list.len() == 1 { Some(list[0]) } else { None };
    let key = |c: &Contact| sioul_core::persons::key(&c.name);
    let alike = cards.windows(2).all(|two| key(two[0]) == key(two[1]));
    only(cards.to_vec()).or_else(|| if name.trim().is_empty() { None } else { only(cards.iter().copied().filter(|c| key(c) == sioul_core::persons::key(name)).collect()) }).or_else(|| if alike { only(cards.iter().copied().filter(|c| !c.read_only).collect()) } else { None })
}

/// The sender of an e-mail as it opens: their card's file, as « Contact card » would open it
/// (`one_of`), "" for none; and whether several people's cards hold the address.
pub(crate) fn of_email(address: &str, name: &str) -> (String, bool) {
    of_email_in(&contacts::all(), address, name)
}

fn of_email_in(all: &[Contact], address: &str, name: &str) -> (String, bool) {
    let holders: Vec<&Contact> = all.iter().filter(|c| holds(&lines_of(c, "emails"), "emails", address, None)).collect();
    let one = one_of(&holders, name);
    (one.map(|c| c.key.clone()).unwrap_or_default(), one.is_none() && !holders.is_empty())
}

/// Who they are to you: {field, value, name (cut for a title), key (their card's file, "" for
/// none), card (its name), whole (the card says all the message gives: it opens at once), near
/// (cards of the same name, offered first to add the line to), holders (several people's cards
/// hold that number or address, or bear the name of a letter without one: one to open is chosen), same (several cards bear the name),
/// fill (a new card's fields)}. A number or a mail address finds the card that holds it
/// (`one_of`); a letter's sender, its one card of that very name, or the one of them that has
/// the address.
fn found(sender: &Sender, all: &[Contact], region: Option<&Region>) -> Value {
    let mut named = contacts::named(all, &sender.name);
    // A letter's name was read without its civility: a card may be written with one (a shop's
    // name may begin like one too).
    if named.is_empty() && sender.field == "addresses" && !sender.name.trim().is_empty() {
        let key = sioul_core::persons::key(&sender.name);
        named = all.iter().filter(|c| sioul_core::letters::without_civility(&c.name).is_some_and(|name| sioul_core::persons::key(name) == key)).collect();
    }
    let holders: Vec<&Contact> = match sender.field {
        _ if sender.value.is_empty() => Vec::new(),
        "phones" => contacts::by_number(all, &sender.value, region),
        "emails" => all.iter().filter(|c| holds(&lines_of(c, "emails"), "emails", &sender.value, region)).collect(),
        _ => named.iter().copied().filter(|c| holds(&lines_of(c, "addresses"), "addresses", &sender.value, region)).collect(),
    };
    let held = one_of(&holders, &sender.name).or_else(|| if sender.field == "addresses" && named.len() == 1 { named.first().copied() } else { None });
    let same = held.is_none() && named.len() > 1 && sender.field == "addresses";
    // No address to add: the cards of that name are only there to be opened.
    let listed = if same && sender.value.is_empty() { &named } else { &holders };
    let several: Vec<Value> = if held.is_none() { listed.iter().take(MOST).map(|c| row(c)).collect() } else { Vec::new() };
    let whole = held.is_some_and(|c| c.read_only || sender.value.is_empty() || holds(&lines_of(c, sender.field), sender.field, &sender.value, region));
    let card = held.map(row).unwrap_or_default();
    json!({
        "field": sender.field,
        "value": sender.value,
        "name": short(&sender.name),
        "key": card["key"].as_str().unwrap_or_default(),
        "card": short(card["name"].as_str().unwrap_or_default()),
        "holders": several,
        "same": same,
        "whole": whole,
        "near": rows(named.into_iter(), sender.field, &sender.value, region),
        "fill": new_card(&sender.name, sender.field, &sender.value),
    })
}

/// A card's list of `field` (`contacts::card_fields`: each line paired with its own) with
/// `value` after its lines; None when it holds it already; refused for any other field and for
/// nothing to add.
pub(crate) fn with_line(record: &Value, field: &str, value: &str, region: Option<&Region>) -> Result<Option<Value>, String> {
    if !["phones", "emails", "addresses"].contains(&field) || value.trim().is_empty() {
        return Err(tr().text("thing-gone", None));
    }
    let mut list = record[field].as_array().cloned().unwrap_or_default();
    let values: Vec<&str> = list.iter().filter_map(|l| l["value"].as_str()).collect();
    if holds(&values, field, value, region) {
        return Ok(None);
    }
    list.push(json!({ "label": "", "value": value.trim() }));
    Ok(Some(Value::Array(list)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use contacts::Labeled;

    fn card(key: &str, name: &str, phone: &str, email: &str) -> Contact {
        let list = |value: &str| if value.is_empty() { Vec::new() } else { vec![Labeled { label: String::new(), value: value.into() }] };
        Contact { key: key.into(), uid: key.into(), name: name.into(), phones: list(phone), emails: list(email), ..Contact::default() }
    }

    fn france() -> Option<&'static Region> {
        sioul_core::phones::chosen(Some("FR"), "fr_FR")
    }

    /// A number finds its card however the card writes it; one nobody has fills a new card with
    /// the number and offers the cards of the same name first, never one you only read.
    #[test]
    fn a_number_opens_its_card_or_fills_one() {
        let mut locked = card("locked", "Noa Linden", "", "");
        locked.read_only = true;
        let all = [card("a", "Lou Exemple", "+33 1 99 00 12 34", ""), card("b", "Noa Linden", "", "noa@example.org"), locked];
        let known = sender_of(&json!({ "phone": "01 99 00 12 34", "name": "01 99 00 12 34" }), france()).unwrap();
        assert_eq!(known, Sender { field: "phones", value: "01 99 00 12 34".into(), name: String::new() }, "a number is no name");
        let answer = found(&known, &all, france());
        assert_eq!((answer["key"].as_str(), answer["whole"].as_bool()), (Some("a"), Some(true)));
        let new = sender_of(&json!({ "phone": "+33199005678", "name": "Noa Linden" }), france()).unwrap();
        let answer = found(&new, &all, france());
        assert_eq!((answer["key"].as_str(), answer["whole"].as_bool()), (Some(""), Some(false)));
        assert_eq!(answer["fill"], json!({ "name": "Noa Linden", "phones": [{ "label": "", "value": "01 99 00 56 78" }] }));
        assert_eq!(answer["near"].as_array().unwrap().iter().map(|r| r["key"].as_str().unwrap()).collect::<Vec<_>>(), ["b"]);
    }

    /// A landline on two people's cards: neither opens, both are listed; the one the message
    /// names does, and your own card before its read-only twin. The Porch's words for nobody
    /// name nobody; a name of thousands of characters is cut in the title alone.
    #[test]
    fn one_number_on_two_cards_opens_neither() {
        let all = [card("a", "Lou Exemple", "+33 1 99 00 12 34", ""), card("b", "Noa Linden", "01 99 00 12 34", "")];
        let of = |name: &str, all: &[Contact]| found(&sender_of(&json!({ "phone": "+33199001234", "name": name }), france()).unwrap(), all, france());
        let answer = of("", &all);
        assert_eq!((answer["key"].as_str(), answer["holders"].as_array().unwrap().len(), answer["near"].as_array().unwrap().len()), (Some(""), 2, 0));
        assert_eq!(of("Noa Linden", &all)["key"], "b");
        let mut twin = card("c", "Lou Exemple", "01 99 00 12 34", "");
        twin.read_only = true;
        assert_eq!(of("", &[twin, card("a", "lou exemple", "+33 1 99 00 12 34", "")])["key"], "a");
        for nobody in ["calls-who-stranger", "phonemsgs-who-someone"] {
            assert_eq!(of(&tr().text(nobody, None), &[])["fill"].get("name"), None);
        }
        let long = of(&"é".repeat(3000), &[]);
        assert_eq!(long["name"].as_str().unwrap().chars().count(), 80);
        assert_eq!(long["fill"]["name"].as_str().unwrap().chars().count(), 3000);
    }

    /// An e-mail address finds its card, its case aside; a new card takes the address and the name.
    #[test]
    fn an_address_opens_its_card_or_fills_one() {
        let all = [card("b", "Noa Linden", "", "Noa@Example.org")];
        let of = |email: &str, name: &str| found(&sender_of(&json!({ "email": email, "name": name }), france()).unwrap(), &all, france());
        assert_eq!(of("noa@example.org", "Someone")["key"], "b");
        let new = of("kim@example.org", "Kim");
        assert_eq!((new["key"].as_str(), &new["fill"]), (Some(""), &json!({ "name": "Kim", "emails": [{ "label": "", "value": "kim@example.org" }] })));
        // A shared address, as the message opens: neither card, said; the one it names.
        let shared = [card("a", "Lou Exemple", "", "us@example.org"), card("b", "Noa Linden", "", "US@example.org")];
        assert_eq!(of_email_in(&shared, "us@example.org", ""), (String::new(), true));
        assert_eq!(of_email_in(&shared, "us@example.org", "Noa Linden"), ("b".into(), false));
        assert_eq!(of_email_in(&shared, "kim@example.org", ""), (String::new(), false));
        // A sender who writes the name of someone you know is not them: their card is only offered.
        let posing = of("other@example.net", "Noa Linden");
        assert_eq!((posing["key"].as_str(), posing["near"][0]["key"].as_str()), (Some(""), Some("b")));
        assert_eq!(of("kim@example.org", "KIM@example.org")["fill"].get("name"), None, "an address is no name");
    }

    /// A block naming you, or at your home, is the household's; the sender's is not.
    #[test]
    fn the_household_s_block_is_no_sender() {
        let mut persons = Persons::default();
        // Each under an id of its own, as Sioul keeps them, its label said.
        persons.me.places.insert("pl1".into(), sioul_core::persons::Place { label: "home".into(), lines: vec!["3 place Basse".into()], postcode: "69001".into(), city: "Lyon".into(), ..Default::default() });
        persons.me.places.insert("pl2".into(), sioul_core::persons::Place { label: "work".into(), lines: vec!["12 rue Haute".into()], postcode: "69006".into(), city: "Lyon".into(), ..Default::default() });
        let block = |name: &str, street: &str, postcode: &str| SenderBlock { name: name.into(), lines: vec![street.into()], postcode: postcode.into(), city: "LYON".into() };
        let names = vec!["Camille Martin".to_string()];
        assert!(ours(&block("MARTIN Camille", "9 rue Neuve", "69002"), &persons, &names));
        for street in ["3 PLACE BASSE", "3, pl. Basse", "Lieu de consommation : 3 place Basse"] {
            assert!(ours(&block("", street, "69001"), &persons, &[]), "{street}");
        }
        assert!(!ours(&block("", "13 place Basse", "69001"), &persons, &[]));
        // A sender named after the addressee, or across two columns: the letterhead's own name.
        let dossiers = block("Centre des dossiers\nService 2", "12 rue Haute", "69006");
        assert_eq!(letter_name("Camille MARTIN", Some(&dossiers), &persons, &names), "Centre des dossiers");
        assert_eq!(letter_name("Camille MARTIN", None, &persons, &names), "", "never your own card");
        assert_eq!(letter_name("Example Water                    Mme Camille MARTIN", Some(&dossiers), &persons, &names), "Example Water");
        assert_eq!(letter_name("Madame Anne DURAND", Some(&block("Madame Anne DURAND", "12 rue Haute", "69006")), &persons, &names), "Anne DURAND");
        assert!(!ours(&block("Example Water", "12 rue Haute", "69006"), &persons, &names), "one's place of work may write");
    }

    /// A letter's sender is known by their one card of that name; an address the card lacks is
    /// offered; two cards of that name, neither is taken for theirs.
    #[test]
    fn a_letter_s_sender_is_known_by_name() {
        let sender = Sender { field: "addresses", value: "12 rue Haute\n69006 LYON".into(), name: "Example Water".into() };
        let mut water = card("w", "Example Water", "", "");
        let answer = found(&sender, std::slice::from_ref(&water), france());
        assert_eq!((answer["key"].as_str(), answer["whole"].as_bool(), answer["near"][0]["key"].as_str()), (Some("w"), Some(false), Some("w")));
        water.addresses = vec![Labeled { label: String::new(), value: "12, rue Haute\n69006 Lyon".into() }];
        assert_eq!(found(&sender, std::slice::from_ref(&water), france())["whole"], true);
        let none = Sender { value: String::new(), ..sender.clone() };
        assert_eq!(found(&none, std::slice::from_ref(&water), france())["whole"], true, "nothing to add: the card opens");
        assert_eq!(found(&none, &[], france())["fill"], json!({ "name": "Example Water" }));
        let two = [card("w", "Example Water", "", ""), card("x", "example water", "", "")];
        let answer = found(&sender, &two, france());
        assert_eq!((answer["key"].as_str(), answer["near"].as_array().unwrap().len(), answer["same"].as_bool()), (Some(""), 2, Some(true)));
        let answer = found(&none, &two, france());
        assert_eq!((answer["holders"].as_array().unwrap().len(), answer["same"].as_bool()), (2, Some(true)), "one to open is chosen");
        let shop = Sender { name: "BRICOLAGE".into(), ..none.clone() };
        assert_eq!(found(&shop, &[card("m", "Mr Bricolage", "", "")], france())["key"], "m");
        let [mut first, second] = two;
        first.addresses = vec![Labeled { label: String::new(), value: sender.value.clone() }];
        assert_eq!(found(&sender, &[first, second], france())["key"], "w", "the one of them that has the address");
    }

    /// The line added is the last; every line the card holds goes back paired with its own; one
    /// it holds already adds nothing; no other field, nothing empty.
    #[test]
    fn a_line_is_added_after_the_card_s_own() {
        let text = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:zz\r\nFN:Lou\r\nTEL;TYPE=CELL;PREF=1:+33 1 99 00 12 34\r\nitem1.TEL:+33 1 99 00 12 35\r\nitem1.X-ABLabel:club\r\nEND:VCARD\r\n";
        let record = contacts::card_fields(text);
        let list = with_line(&record, "phones", "01 99 00 56 78", france()).unwrap().unwrap();
        let written = contacts::with_field(text, "phones", &list).unwrap().unwrap();
        let (before, after) = (sioul_core::lines::unfold(text), sioul_core::lines::unfold(&written));
        for line in before.iter().filter(|l| l.contains("TEL") || l.contains("X-ABLabel")) {
            assert!(after.contains(line), "{line} kept: {written}");
        }
        assert_eq!(contacts::card_fields(&written)["phones"].as_array().unwrap().len(), 3, "{written}");
        assert_eq!(with_line(&contacts::card_fields(&written), "phones", "+33199005678", france()).unwrap(), None, "there already");
        assert!(with_line(&record, "notes", "x", france()).is_err() && with_line(&record, "emails", " ", france()).is_err());
    }
}
