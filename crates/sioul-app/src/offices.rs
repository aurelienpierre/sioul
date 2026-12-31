// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! An office's opening hours on its card, in the window (OpeningHours.qml):
//! what is true now, the hours in words, where they come from; changed by
//! hand; looked up when the person asks, from the administration's
//! directory and the map's search service (`sioul_core::hourslookup`), only
//! on a card that says it is an organisation's or already holds hours, which
//! any other card can be made with one link ("This is an office, a shop or
//! a practice"); "Call back…", a task that follows them. The card is written
//! only through the contacts' own writers (`contacts::with_hours`,
//! `contacts::as_office`), then sent, and the tasks that involve the office
//! are planned again (`work::show_work`); when it gets hours for the first
//! time by the person's act, its open calls and outings are ticked
//! (`work::tick_for_office`). Each entry's work is a function of its own
//! that needs no window (`card_saved`, `pick_read`, `call_back_edit`…), what
//! the tests run; the window's part (notices, views shown again) is around it.

use crate::backend::{QtThread, Shared, load_config, offline, say, tell, tr};
use crate::pim;
use cxx_qt_lib::QString;
use serde::{Deserialize, Serialize};
use sioul_core::contacts::{self, Contact};
use sioul_core::hourslookup::{self, Asked, Found};
use sioul_core::opening::{self, CardHours, Hours};
use sioul_core::vdir;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// One set of hours, as the card's section says it.
#[derive(Serialize, Default)]
struct HoursView {
    /// As the card keeps them.
    value: String,
    /// The short form the form shows, in the window's words ("lu-ve 9:00-12:00").
    short: String,
    /// One line per run of days: "Monday to Friday: 9:00–12:00".
    lines: Vec<String>,
    /// Closed on public holidays (`Hours::holidays_off`).
    holidays_off: bool,
    /// Sioul counts none of it: shown as written.
    unread: bool,
    /// Why, when there is more to say ("Di" in doubt, too long); "" otherwise.
    doubt: String,
    /// What it could not count, as written (cut at `opening::MOST_HOURS`).
    rest: Vec<String>,
    /// "Typed by you on …", "From … checked on …".
    source: String,
    /// Checked more than a year ago.
    stale: bool,
    /// The days closed still to come its value says ("Closed on Thursday 24 December").
    closed: Vec<String>,
    /// What is true now: "Open until 12:00"; "" when it counts no hours.
    now: String,
    /// The record's page on its source's site ("See its page"), https; "" none.
    page: String,
    /// The office's own site ("Its site"), the card's first web address, for
    /// hours from the State's directory; "" otherwise.
    site: String,
}

/// `card`: the card's own days closed (`CardHours::closed`), which its hours follow and the section says once.
fn hours_view(hours: &Hours, card: &CardHours, holidays: &std::collections::BTreeSet<jiff::civil::Date>, now: &jiff::Zoned) -> HoursView {
    let parsed = hours.read();
    let followed = opening::Followed { windows: parsed.windows.clone(), holidays_off: hours.holidays_off(), closed: card.closed_with(hours), whose: opening::Whose::Usual };
    HoursView {
        value: opening::cut(&hours.value, opening::MOST_HOURS),
        short: opening::short_form(&parsed.windows, tr()),
        lines: opening::day_lines(&parsed.windows, tr()),
        holidays_off: hours.holidays_off(),
        unread: parsed.windows.is_empty(),
        doubt: if parsed.doubt.is_empty() { String::new() } else { tr().text(parsed.doubt, None) },
        rest: parsed.rest,
        source: opening::source_line(hours, tr()),
        stale: opening::stale(hours, now.date()),
        closed: opening::closed_lines(&parsed.closed, now.date(), tr()),
        now: opening::now_line(&followed, holidays, now, None, tr()),
        page: if opening::web_page(&hours.page) { hours.page.trim().to_string() } else { String::new() },
        site: String::new(),
    }
}

/// A set of hours of the State's directory with its links: its page, and
/// the office's own site (the card's first web address).
fn directory_view(hours: &Hours, contact: &Contact, holidays: &std::collections::BTreeSet<jiff::civil::Date>, now: &jiff::Zoned) -> HoursView {
    let mut view = hours_view(hours, &contact.hours, holidays, now);
    if hours.from_directory() {
        view.site = contact.urls.iter().map(|u| u.trim()).find(|u| u.to_ascii_lowercase().starts_with("https://") || u.to_ascii_lowercase().starts_with("http://")).unwrap_or_default().to_string();
    }
    view
}

/// What a set of hours would be picked as (`pick`): the office as found, for "Follow these instead".
fn as_found(hours: &Hours, name: &str) -> Found {
    Found { source: hours.source.clone(), name: name.to_string(), hours: hours.value.clone(), holidays_open: hours.holidays_open, updated: hours.updated.clone(), reference: hours.reference.clone(), page: hours.page.clone(), ..Found::default() }
}

/// The offices the State's directory gave for this card, when it gave
/// several and the card follows none of its hours (decided 15 December 2026,
/// point 6): offered quietly on the card, never a notice. Read from the
/// device's book alone: nothing is asked here.
fn choices(contact: &Contact) -> Vec<FoundView> {
    if contact.card != "org" || contact.hours.open.as_ref().is_some_and(|h| h.from_directory()) || contact.hours.other.is_some() {
        return Vec::new();
    }
    let words = sioul_core::words::Words::of(&load_config()).offices.clone();
    let Some(spotted) = sioul_core::publicservices::spot_in(&words, &[contact.org.as_str(), contact.name.as_str()]) else { return Vec::new() };
    let all = sioul_core::communes::all();
    let home = sioul_core::publicservices::Home::at(&sioul_core::persons::Persons::default_path());
    let places: Vec<&str> = contact.addresses.iter().map(|a| a.value.as_str()).collect();
    let Some(question) = sioul_core::publicservices::question_for(Some(&spotted), "", &places, home.as_ref(), &all) else { return Vec::new() };
    let book = sioul_core::publicservices::Book::load(&sioul_core::publicservices::Book::path());
    let found = book.answers.get(&question.key()).map(|a| a.found.clone()).unwrap_or_default();
    if found.len() < 2 {
        return Vec::new();
    }
    found.into_iter().map(|f| FoundView { lines: opening::day_lines(&opening::parse(&f.hours).windows, tr()), source_name: tr().text("hours-source-label-directory", None), found: f }).collect()
}

/// The public holidays around now, as the tasks read them (`quiet::Situation::now`).
pub(crate) fn holidays_now(now: &jiff::Zoned) -> std::collections::BTreeSet<jiff::civil::Date> {
    let from = now.date().yesterday().unwrap_or(now.date());
    let until = now.date().checked_add(jiff::Span::new().days(20)).unwrap_or(now.date());
    opening::public_holidays(&load_config(), now.time_zone(), from, until)
}

/// Whether Sioul knows any public holidays: a subscribed calendar of them (Settings ▸ Hours).
fn holidays_known() -> bool {
    let config = load_config();
    sioul_core::subscribed::holidays(&config, sioul_core::zone::now().time_zone()).iter().any(|h| h.holidays == sioul_core::subscribed::Holidays::Public)
}

/// The card of a contact, read now, with its book.
fn card(key: &str) -> Option<(PathBuf, Contact)> {
    let path = pim::ours(key)?;
    let book = pim::collection_of(&path)?;
    let contact = contacts::read(&path, &book)?;
    Some((path, contact))
}

/// The person's region is France: the administration's directory is asked
/// for an office with no address there, or whose postal code's line is last.
fn region_france() -> bool {
    crate::eventplace::service() == sioul_sync::suggest::Service::Ban
}

/// Why the map's search service is not asked now: "off" (None chosen in
/// Contacts ⚙), "waiting" (it refused today), or "".
fn map_stopped() -> &'static str {
    match sioul_sync::geocode::stopped_now() {
        Some(sioul_sync::SyncError::Said(sioul_sync::geocode::SAID_OFF, _)) => "off",
        Some(_) => "waiting",
        None => "",
    }
}

/// A card's hours section: {name, card ("org", "person", ""), read_only,
/// open, phone (each a `HoursView` or null), closed (the days closed still to
/// come, {from, to} each) and closed_lines (the same in words), note (its second lines' text
/// added, review 20), numbers, asked (what a lookup would send; null on a
/// card that is neither an organisation's nor holds hours), mark (the link
/// "This is an office, a shop or a practice" offered), sources (who it would
/// be sent to, in words; "" when nobody can be asked), map ("off",
/// "waiting" or ""), map_name, holidays_known, offline, other (another
/// source's hours beside those followed: {view, follow}, or null), choices
/// (the offices the State's directory gave when it gave several)}. Hours
/// from the directory carry their page and the office's site. "" for a card
/// that is gone.
/// Read each time the section shows and each minute after (what is true
/// now changes).
pub(crate) fn contact_hours(key: &str) -> String {
    let Some((_, contact)) = card(key) else { return String::new() };
    let now = sioul_core::zone::now();
    let holidays = holidays_now(&now);
    let asked = Asked::of(&contact, region_france());
    let map = map_stopped();
    let sources = asked.as_ref().map(|a| sources_named(a, map)).unwrap_or_default();
    serde_json::json!({
        "name": contact.name,
        "card": contact.card,
        "read_only": contact.read_only,
        "open": contact.hours.open.as_ref().map(|h| directory_view(h, &contact, &holidays, &now)),
        // Another source's hours beside those followed (the directory's beside yours): never counted;
        // "Follow these instead" picks them (`follow`, as a lookup's pick).
        "other": contact.hours.other.as_ref().map(|h| serde_json::json!({ "view": directory_view(h, &contact, &holidays, &now), "follow": as_found(h, &contact.name) })),
        "choices": choices(&contact),
        "phone": contact.hours.phone.as_ref().map(|h| hours_view(h, &contact.hours, &holidays, &now)),
        "note": contact.hours.clone().folded().note,
        // The days it is closed besides, those still to come: in words, and as its form changes them.
        "closed_lines": opening::closed_lines(&contact.hours.closed, now.date(), tr()),
        "closed": contact.hours.closed.iter().filter(|c| c.to >= now.date()).collect::<Vec<_>>(),
        "numbers": contact.phones.iter().map(|p| p.value.clone()).collect::<Vec<_>>(),
        "mark": asked.is_none() && contact.card != "org" && !contact.read_only,
        "asked": asked,
        "sources": sources,
        "map": map,
        "map_name": map_name(),
        "holidays_known": holidays_known(),
        "offline": offline(),
        // OpenStreetMap's reference of the place its hours come from: « Les chercher à nouveau… » asks by it.
        "reference": contact.hours.open.as_ref().filter(|h| h.source == opening::MAP).and_then(|h| hourslookup::osm_reference_of(&h.reference)).unwrap_or_default(),
    })
    .to_string()
}

/// The map's search service, named: "OpenStreetMap", or "the map's search
/// service (geo.example.org)" for another address chosen in Contacts ⚙.
fn map_name() -> String {
    match sioul_core::mapsearch::service(&load_config().map) {
        sioul_core::mapsearch::Service::At(address) if address != sioul_core::mapsearch::DEFAULT => {
            let host = address.strip_prefix("https://").unwrap_or(&address).split(['/', '?', '#']).next().unwrap_or("").to_string();
            say("hours-source-name-map-at", &[("host", host)])
        }
        _ => tr().text("hours-source-name-map", None),
    }
}

/// "the administration's directory (service-public.gouv.fr) and
/// OpenStreetMap", one of them, or "" when neither can be asked: the
/// directory for an office in France whose name has words of its own, the
/// map unless it is stopped (`map`: "off", "waiting").
fn sources_named(asked: &Asked, map: &str) -> String {
    let directory = asked.asks_directory().then(|| tr().text("hours-source-name-directory", None));
    let map = map.is_empty().then(map_name);
    match (directory, map) {
        (Some(directory), Some(map)) => say("hours-sources-both", &[("directory", directory), ("map", map)]),
        (Some(one), None) | (None, Some(one)) => one,
        (None, None) => String::new(),
    }
}

/// What the form typed reads as: {written, short (in the window's words),
/// lines, days (seven, Monday first, each "09:00-12:00, 14:00-17:00" or ""
/// when closed), rest, holidays_off, holidays_said, doubt}, for its line
/// "Reads as…", its rows day by day and its tick for public holidays.
pub(crate) fn read_hours(text: &str) -> String {
    let parsed = opening::parse(text);
    let days: Vec<String> = (0..7)
        .map(|d| {
            let mut ranges: Vec<String> = parsed.windows.iter().filter(|w| w.weekday().is_some_and(|wd| wd.to_monday_zero_offset() as usize == d)).map(|w| format!("{}-{}", w.start, w.end_text())).collect();
            ranges.sort();
            ranges.join(", ")
        })
        .collect();
    serde_json::json!({
        "written": opening::written(&parsed.windows, parsed.holidays_off),
        "short": opening::short_form(&parsed.windows, tr()),
        "lines": opening::day_lines(&parsed.windows, tr()),
        "days": days,
        "rest": parsed.rest,
        "holidays_off": parsed.holidays_off,
        "holidays_said": parsed.holidays_said,
        "doubt": if parsed.doubt.is_empty() { String::new() } else { tr().text(parsed.doubt, None) },
    })
    .to_string()
}

/// What the form gives back: the hours typed (the short form or the map's
/// syntax), the phone's ("" when they do not differ), the free line, and
/// its tick "Open on public holidays".
#[derive(Deserialize, Default)]
struct Typed {
    #[serde(default)]
    open: String,
    #[serde(default)]
    phone: String,
    #[serde(default)]
    note: String,
    #[serde(default)]
    holidays_open: bool,
    /// The days closed, as its rows hold them; None from a form that does not say them: the card's stay.
    #[serde(default)]
    closed: Option<Vec<opening::Closure>>,
}

/// Hours as typed: what Sioul counts, written in the map's syntax (`PH off`
/// unless the value or the tick says public holidays are open), typed by
/// you today. Hours that count the same as the card's (the same days, the
/// same public holidays) are the card's own, kept as they are with their
/// source, their day and the part Sioul cannot count (review 20: a save that
/// changes nothing writes nothing). What it cannot count goes to the free
/// line (`rest`), the card's former uncounted part too when they change or
/// are emptied; the days closed typed among them ("2026 Dec 24 off"), and
/// those the former value said, go to the card's own (`closed`). An empty
/// field takes the hours off.
fn typed_hours(text: &str, was: Option<&Hours>, holidays_tick: bool, today: jiff::civil::Date, rest: &mut Vec<String>, closed: &mut Vec<opening::Closure>) -> Option<Hours> {
    // The card's part Sioul cannot count, when it counts the rest: shown apart in the form, so
    // moved to the free line when the hours change. Hours it counts none of were in the field itself.
    let card_rest = was.map(Hours::read).filter(|p| !p.windows.is_empty()).map(|p| p.rest.join("; ")).unwrap_or_default();
    if text.trim().is_empty() {
        if !card_rest.is_empty() {
            rest.push(card_rest);
        }
        return None;
    }
    let parsed = opening::parse(text);
    closed.extend(parsed.closed.iter().copied());
    let holidays_off = if parsed.holidays_said { parsed.holidays_off } else { !holidays_tick };
    let typed_rest = parsed.rest.join("; ");
    if let Some(was) = was
        && was.read().windows == parsed.windows
        && (parsed.windows.is_empty() || was.holidays_off() == holidays_off)
    {
        let kept = was.read().rest;
        if !typed_rest.is_empty() && !kept.iter().any(|k| typed_rest.contains(k.as_str())) {
            rest.push(typed_rest);
        }
        return Some(was.clone());
    }
    if !typed_rest.is_empty() {
        rest.push(typed_rest);
    }
    if !card_rest.is_empty() {
        rest.push(card_rest);
    }
    if parsed.windows.is_empty() {
        return None;
    }
    closed.extend(was.map(|w| w.read().closed).unwrap_or_default());
    Some(Hours { value: opening::written(&parsed.windows, holidays_off), source: opening::TYPED.into(), checked: today.to_string(), holidays_open: !holidays_off, ..Hours::default() })
}

/// The card's hours once the form is saved (`typed`, as JSON) on `today`:
/// each set as `typed_hours` reads it, what Sioul cannot count added to the
/// free line (nothing typed dropped), the text of second lines folded in;
/// the days closed as its rows say them, those over before `today` let go.
fn saved_hours(card: &CardHours, typed: &Typed, today: jiff::civil::Date) -> CardHours {
    let mut rest = Vec::new();
    let mut closed = typed.closed.clone().unwrap_or_else(|| card.closed.clone());
    let open = typed_hours(&typed.open, card.open.as_ref(), typed.holidays_open, today, &mut rest, &mut closed);
    let phone = typed_hours(&typed.phone, card.phone.as_ref(), typed.holidays_open, today, &mut rest, &mut closed);
    let mut closed = opening::closures(closed);
    // Only a save that changes them lets go of those that are over: one that changes nothing writes nothing.
    let coming = |list: &[opening::Closure]| list.iter().copied().filter(|c| c.to >= today).collect::<Vec<_>>();
    closed = if coming(&closed) == coming(&card.closed) { card.closed.clone() } else { coming(&closed) };
    let mut note = opening::cut(typed.note.trim(), opening::MOST_NOTE);
    for part in rest {
        if !note.contains(&part) {
            note = if note.is_empty() { part } else { format!("{note}; {part}") };
        }
    }
    CardHours { open, phone, note, other: card.other.clone(), closed, extra: card.extra.clone() }.folded()
}

/// What writing a card's hours did.
#[derive(Debug, Default, PartialEq, Eq)]
struct Written {
    /// The card changed (nothing written when its hours say the same).
    changed: bool,
    /// Its open calls and outings ticked, the card having got hours for the first time.
    ticked: usize,
}

/// Writes a card's hours through the contacts' writer, by the person's act
/// on this device, and sends it; when it gets hours Sioul counts for the
/// first time, its open calls and outings are ticked (`work::tick_for_office`).
/// Nothing written when nothing changes. No window needed: the tests run it.
fn card_saved(shared: &Shared, path: &Path, _contact: &Contact, hours: &CardHours) -> Result<Written, String> {
    let text = crate::files::read_to_string(path).map_err(|e| e.to_string())?;
    let Some(written) = contacts::with_hours(&text, hours) else { return Ok(Written::default()) };
    vdir::write_item(path, &written)?;
    if let Some(account) = pim::account_of(path) {
        pim::nudge(shared, &account);
    }
    if let Ok(mut cache) = shared.loaded.lock() {
        *cache = None;
    }
    // Its open calls and outings now follow its hours through the rules' preset
    // `place-hours-followed` (places §7), which the window's next pass runs, with Undo.
    Ok(Written { changed: true, ticked: 0 })
}

/// The window told: the contacts and the plan read again.
fn shown(qt: &QtThread, shared: &Arc<Shared>, written: &Written) {
    if written.changed {
        pim::show_pim(qt, shared);
        // The tasks that involve the office follow its hours: the plan read again.
        crate::work::show_work(qt, shared);
    }
}

/// Saves the hours the form gives on a card. Returns {"ok", "changed", "ticked"} or {"error"}.
pub(crate) fn save_contact_hours(qt: &QtThread, shared: &Arc<Shared>, key: &str, typed: &str) -> String {
    match saved(shared, key, typed) {
        Ok(written) => {
            if written.changed {
                tell(qt, shared, if written.ticked > 0 { say("hours-saved-ticked", &[("count", written.ticked.to_string())]) } else { tr().text("hours-saved", None) });
            }
            shown(qt, shared, &written);
            serde_json::json!({ "ok": true, "changed": written.changed, "ticked": written.ticked }).to_string()
        }
        Err(e) => serde_json::json!({ "error": e }).to_string(),
    }
}

fn saved(shared: &Shared, key: &str, typed: &str) -> Result<Written, String> {
    let typed = serde_json::from_str::<Typed>(typed).map_err(|e| e.to_string())?;
    let (path, contact) = card(key).ok_or_else(|| tr().text("contact-gone", None))?;
    if contact.read_only {
        return Err(tr().text("hours-read-only", None));
    }
    let hours = saved_hours(&contact.hours, &typed, sioul_core::zone::now().date());
    card_saved(shared, &path, &contact, &hours)
}

/// What the mark is called among the changes to cards kept to be undone
/// (`sioul_core::duplicates::Done::kind`).
pub(crate) const MARKED: &str = "office";

/// An act of an office's hours on its card (`hours_act`), on the forms' thread, never the
/// window's: "mark" {key} (`mark_office`), "call-back" {key} (`call_back`),
/// "call-when-open" {key} (`call_when_open`), "pick" {key, found}
/// (`pick`, `found` one office as the lookup gave it), "add" {key, what, value} (`add_to_card`).
/// Its answer: what the act gives, with {kind "hours", act, key}.
pub(crate) fn act(qt: &QtThread, shared: &Arc<Shared>, act: &str, json: &str) -> String {
    let asked: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let text = |name: &str| asked[name].as_str().unwrap_or_default().to_string();
    let key = text("key");
    let answer = match act {
        "mark" => mark_office(qt, shared, &key),
        "call-back" => call_back(qt, shared, &key),
        "call-when-open" => call_when_open(qt, shared, &key),
        "pick" => pick(qt, shared, &key, &asked["found"].to_string()),
        "add" => add_to_card(qt, shared, &key, &text("what"), &text("value")),
        // The hours typed in its form (OpeningHoursForm.qml), as `typed` {open, phone, note, holidays_open}.
        "save" => save_contact_hours(qt, shared, &key, &asked["typed"].to_string()),
        _ => serde_json::json!({ "error": tr().text("task-save-failed-unknown", None) }).to_string(),
    };
    let mut answer: serde_json::Value = serde_json::from_str(&answer).unwrap_or_default();
    answer["kind"] = serde_json::json!("hours");
    answer["act"] = serde_json::json!(act);
    answer["key"] = serde_json::json!(key);
    answer.to_string()
}

/// "This is an office, a shop or a practice": the card marked as an
/// organisation's through the contacts' writer (`contacts::as_office`), so
/// that a lookup is offered on it; said with Undo, as the contacts' other
/// changes are, the card as it was kept thirty days with them
/// (`duplicates::put_back`; Contacts ▸ Duplicates, "Done lately"), so that a
/// press by mistake on a person's card is taken back. Returns {"ok"} or {"error"}.
pub(crate) fn mark_office(qt: &QtThread, shared: &Arc<Shared>, key: &str) -> String {
    match marked(shared, key) {
        Ok(Some((id, name))) => {
            pim::show_pim(qt, shared);
            crate::mail::offer_back(qt, shared, say("hours-marked", &[("name", name)]), move |qt, shared| crate::duplicates::put_back(qt, shared, &id).unwrap_or_else(|e| e));
            serde_json::json!({ "ok": true }).to_string()
        }
        Ok(None) => serde_json::json!({ "ok": true }).to_string(),
        Err(e) => serde_json::json!({ "error": e }).to_string(),
    }
}

/// The card marked, kept as it was among the changes to cards
/// (`sioul_core::duplicates::apply`): what was done's id and the card's
/// name; None when it said so already.
fn marked(shared: &Shared, key: &str) -> Result<Option<(String, String)>, String> {
    let (path, contact) = card(key).ok_or_else(|| tr().text("contact-gone", None))?;
    if contact.read_only {
        return Err(tr().text("hours-read-only", None));
    }
    let text = crate::files::read_to_string(&path).map_err(|e| e.to_string())?;
    let Some(written) = contacts::as_office(&text) else { return Ok(None) };
    let change = sioul_core::duplicates::Change { path: path.clone(), before: Some(text), after: Some(written) };
    let done = sioul_core::duplicates::apply(&sioul_core::duplicates::undo_dir(), MARKED, vec![contact.name.clone()], vec![change], jiff::Timestamp::now().as_second())?;
    if let Some(account) = pim::account_of(&path) {
        pim::nudge(shared, &account);
    }
    if let Ok(mut cache) = shared.loaded.lock() {
        *cache = None;
    }
    Ok(Some((done.id, contact.name)))
}

/// The task "Call back…" makes for a card: "Call ‹name›", a call, that card
/// attached; ticked "Needs an open office" only when the card is an office's
/// (an organisation's, or one with hours Sioul counts): a friend's card makes
/// a plain call (review 12).
fn call_back_edit(contact: &Contact) -> sioul_core::tasks::TaskEdit {
    sioul_core::tasks::TaskEdit {
        title: say("hours-call-back-title", &[("name", contact.name.clone())]),
        kind: "call".into(),
        office_hours: contact.card == "org" || contact.hours.counts(),
        contacts: vec![sioul_core::tasks::ContactRef { name: contact.name.clone(), uri: sioul_core::links::contact_uri(contact.uid.trim()) }],
        ..sioul_core::tasks::TaskEdit::default()
    }
}

/// Whether a press of "Call back…" on `key` makes its task: not a second
/// press within a second (two quick presses make one task). The last press,
/// its card and when, kept by `Shared` (`call_back_last`), never a static.
fn call_back_now(shared: &Shared, key: &str) -> bool {
    let mut last = shared.call_back_last.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let again = last.as_ref().is_some_and(|(k, at)| k == key && at.elapsed() < std::time::Duration::from_secs(1));
    if !again {
        *last = Some((key.to_string(), std::time::Instant::now()));
    }
    !again
}

/// "Call back…" on a card: the task "Call ‹name›" (`call_back_edit`), in
/// the usual list; for an office, proposed from its next opening. One press,
/// no form. Returns {"uid"}, {"again"} for a second press within a second,
/// or {"error"}.
pub(crate) fn call_back(qt: &QtThread, shared: &Arc<Shared>, key: &str) -> String {
    let fail = |e: String| serde_json::json!({ "error": e }).to_string();
    let Some((_, contact)) = card(key) else { return fail(tr().text("contact-gone", None)) };
    if !call_back_now(shared, key) {
        return serde_json::json!({ "again": true }).to_string();
    }
    let edit = call_back_edit(&contact);
    match crate::work::create_task(qt, shared, &edit, "") {
        Ok(uid) => {
            tell(qt, shared, say(if edit.office_hours { "hours-call-back-made" } else { "hours-call-back-made-plain" }, &[("title", edit.title.clone())]));
            serde_json::json!({ "uid": uid }).to_string()
        }
        Err(e) => fail(e),
    }
}

/// What a call's row on the Porch says of an office that does not answer now ("Closed: opens
/// Monday at 9:00"), by its card's key; None while it answers, and for a card whose hours say nothing.
pub(crate) fn closed_now(key: &str, holidays: &std::collections::BTreeSet<jiff::civil::Date>, now: &jiff::Zoned) -> Option<String> {
    let (_, contact) = card(key)?;
    let followed = opening::Followed::of_phone(&contact.hours)?;
    if followed.open_until(holidays, now).is_some() {
        return None;
    }
    Some(opening::now_line(&followed, holidays, now, None, tr())).filter(|line| !line.is_empty())
}

/// Whether a task is a call to make now, of the person's own: one that comes back, one asked for a
/// later day or given to someone is another call, never changed for this one.
fn waits_for_this(t: &sioul_core::tasks::Task, today: &str) -> bool {
    let by_today = |day: &str| day.get(..10).unwrap_or_default() <= today;
    t.kind == "call" && t.status.is_open() && !t.read_only && !t.comes_back() && t.assigned_to.is_empty() && by_today(&t.start) && by_today(&t.due)
}

/// "Call back when it is open" on a call's row of the Porch: the call that waits for this card
/// already (the rules make one of a missed call) comes forward when it answers, else the task
/// "Call back…" makes (`call_back`).
fn call_when_open(qt: &QtThread, shared: &Arc<Shared>, key: &str) -> String {
    let fail = |e: String| serde_json::json!({ "error": e }).to_string();
    let Some((_, contact)) = card(key) else { return fail(tr().text("contact-gone", None)) };
    let uri = sioul_core::links::contact_uri(contact.uid.trim());
    let zone = sioul_core::zone::current();
    let today = sioul_core::zone::now().date().to_string();
    let waits = sioul_core::tasks::all(&zone).into_iter().find(|t| t.contacts.iter().any(|c| c.uri == uri) && waits_for_this(t, &today));
    let Some(task) = waits else { return call_back(qt, shared, key) };
    if !task.office_hours {
        let edit = sioul_core::tasks::TaskEdit { office_hours: true, ..sioul_core::tasks::TaskEdit::of(&task) };
        if let Err(e) = crate::work::change_task(qt, shared, &task.uid, |text| sioul_core::tasks::apply(text, &edit, &zone, &sioul_core::zone::now())) {
            return fail(e);
        }
    }
    tell(qt, shared, say("hours-call-back-waits", &[("title", task.title.clone())]));
    serde_json::json!({ "uid": task.uid }).to_string()
}

/// What a lookup answers the window (`hours_found`): the offices found,
/// each with its hours in words; the sources that did not answer, said.
#[derive(Serialize)]
struct FoundView {
    #[serde(flatten)]
    found: Found,
    /// Its hours in words, one line per run of days.
    lines: Vec<String>,
    /// Its source, named.
    source_name: String,
}

/// The words the window sends with a press of Look up: what the person saw
/// (`Asked`), and the press's number, which its answer carries back.
#[derive(Deserialize)]
struct Press {
    #[serde(flatten)]
    asked: Asked,
    #[serde(default)]
    press: u64,
    /// The card's OpenStreetMap reference (« Les chercher à nouveau… »): the
    /// map is asked by it alone (`/lookup`), never by the words.
    #[serde(default)]
    reference: String,
}

/// What a press may ask, on the card as it is now: refused for a card that
/// is neither an organisation's nor holds hours (`Asked::of`, in the core:
/// never a person's name), and for words that are not the press's.
fn asked_for(contact: &Contact, typed: &str) -> Result<(Asked, u64), String> {
    let refused = || tr().text("hours-lookup-person", None);
    let card = Asked::of(contact, region_france()).ok_or_else(refused)?;
    let press: Press = serde_json::from_str(typed).map_err(|e| e.to_string())?;
    // What may go to the directory is what the card says of where it is, as Sioul reads it.
    // A town hall is asked of the map as it names them there ("Hôtel de Ville, <town>"), by the country's words.
    let words = sioul_core::words::Words::of(&load_config()).offices.clone();
    Ok((Asked { france: card.france && hourslookup::in_france(&press.asked.place, region_france()), ..press.asked }.town_hall_by(&words), press.press))
}

/// Looks the hours of a card up, because the person pressed Look up: what
/// they saw (the words, which they may have corrected), to the directory
/// when the office is in France and to the map's search service unless it
/// is stopped, both at once, one request each, on threads; the answer comes
/// in `hours_found`, with the press's number (an earlier press never fills a
/// later list). Never for a card that is neither an organisation's nor holds
/// hours; never in the demo, which answers from its examples, stays off the
/// network and says so.
pub(crate) fn look_up(qt: &QtThread, key: &str, typed: &str) {
    let key = key.to_string();
    let answer = |qt: &QtThread, key: String, value: serde_json::Value| {
        let _ = qt.queue(move |mut sioul| sioul.as_mut().hours_found(QString::from(&key), QString::from(&value.to_string())));
    };
    let press = serde_json::from_str::<serde_json::Value>(typed).ok().and_then(|v| v["press"].as_u64()).unwrap_or(0);
    let Some((_, contact)) = card(&key) else { return answer(qt, key, serde_json::json!({ "press": press, "found": [], "failed": [tr().text("contact-gone", None)] })) };
    let asked = match asked_for(&contact, typed) {
        Ok((asked, _)) => asked,
        Err(e) => return answer(qt, key, serde_json::json!({ "press": press, "found": [], "failed": [e] })),
    };
    let map_stopped = sioul_sync::geocode::stopped_now();
    // Asked again by its reference (places §4): the map's lookup, its reference alone.
    let reference = serde_json::from_str::<Press>(typed).ok().and_then(|p| hourslookup::osm_reference_of(&p.reference));
    let qt = qt.clone();
    crate::spawn_named("offices", move || {
        let language = tr().text("qt-locale", None).replace('_', "-");
        let mut found: Vec<Found> = Vec::new();
        let mut failed: Vec<String> = Vec::new();
        let mut said = |source: &str, result: Result<Vec<Found>, sioul_sync::SyncError>| match result {
            Ok(more) => found.extend(more),
            // Sioul's own sentence (the map's service refused): said as it is.
            Err(sioul_sync::SyncError::Said(id, detail)) => failed.push(sioul_sync::SyncError::Said(id, detail).sentence(tr(), source)),
            Err(e) => failed.push(say("hours-lookup-failed", &[("source", source.to_string()), ("error", e.sentence(tr(), source))])),
        };
        if offline() {
            // The demo's examples, read as a real answer is.
            if asked.asks_directory() {
                said("service-public.gouv.fr", hourslookup::directory_answer(include_str!("../../sioul-core/tests/fixtures/hours-directory.json")).map_err(sioul_sync::SyncError::Server));
            }
            if map_stopped.is_none() {
                said("OpenStreetMap", hourslookup::map_answer(include_str!("../../sioul-core/tests/fixtures/hours-nominatim.json")).map_err(sioul_sync::SyncError::Server));
            }
        } else {
            // Both at once: the slower never waits for the other.
            let directory = asked.asks_directory().then(|| {
                let asked = asked.clone();
                crate::spawn_named("offices", move || sioul_sync::hours::directory(&asked))
            });
            let map = map_stopped.is_none().then(|| {
                let asked = asked.clone();
                let reference = reference.clone();
                crate::spawn_named("offices", move || match reference {
                    Some(reference) => sioul_sync::hours::look_again(&reference, &language, &[]).map(|found| found.into_iter().map(|p| p.found).collect()),
                    None => sioul_sync::hours::map(&asked, &language),
                })
            });
            if let Some(directory) = directory {
                said("service-public.gouv.fr", directory.join().unwrap_or_else(|_| Err(sioul_sync::SyncError::Server("?".into()))));
            }
            if let Some(map) = map {
                said("OpenStreetMap", map.join().unwrap_or_else(|_| Err(sioul_sync::SyncError::Server("?".into()))));
            }
        }
        let views: Vec<FoundView> = found
            .into_iter()
            .map(|f| {
                let lines = opening::day_lines(&opening::parse(&f.hours).windows, tr());
                let source_name = tr().text(if f.source == opening::DIRECTORY { "hours-source-label-directory" } else { "hours-source-name-map" }, None);
                FoundView { found: f, lines, source_name }
            })
            .collect();
        answer(&qt, key, serde_json::json!({ "press": press, "found": views, "failed": failed, "offline": offline() }));
    });
}

/// One office of the list as the window gives it back, read: its source
/// one of the two, its hours as Sioul writes them, the rest as given.
fn found_of(text: &str) -> Result<Found, String> {
    let mut found: Found = serde_json::from_str(text).map_err(|e| e.to_string())?;
    found.source = if found.source == opening::DIRECTORY { opening::DIRECTORY.into() } else { opening::MAP.into() };
    let parsed = opening::parse(&found.hours);
    found.holidays_open = found.holidays_open || (parsed.holidays_said && !parsed.holidays_off);
    found.hours = opening::written(&parsed.windows, !found.holidays_open);
    Ok(found)
}

/// What the card lacks that the office picked has: {phone, address}, each
/// "" when the card has it already (the same number written otherwise,
/// "+33 1 23…" and "01 23…", by its last nine digits).
fn offers(contact: &Contact, found: &Found) -> serde_json::Value {
    let tail = |p: &str| {
        let digits: Vec<char> = p.chars().filter(char::is_ascii_digit).collect();
        digits[digits.len().saturating_sub(9)..].iter().collect::<String>()
    };
    let has_number = tail(&found.phone).is_empty() || contact.phones.iter().any(|p| tail(&p.value) == tail(&found.phone));
    serde_json::json!({
        "phone": if has_number { String::new() } else { found.phone.trim().to_string() },
        "address": if contact.addresses.is_empty() { found.address.trim().to_string() } else { String::new() },
    })
}

/// One office of the list picked: its hours on the card, with their source
/// and today (`hourslookup::picked`: nothing there emptied, the free line
/// added to, the tick for public holidays as the source says). Returns
/// {"ok", "changed", "ticked", "offers": {"phone", "address"}} (what the card
/// lacks, offered, never written by itself) or {"error"}.
pub(crate) fn pick(qt: &QtThread, shared: &Arc<Shared>, key: &str, found: &str) -> String {
    match picked(shared, key, found) {
        Ok((written, offers)) => {
            // Said only when something was written (review 17).
            if written.changed {
                tell(qt, shared, if written.ticked > 0 { say("hours-saved-ticked", &[("count", written.ticked.to_string())]) } else { tr().text("hours-saved", None) });
            }
            shown(qt, shared, &written);
            serde_json::json!({ "ok": true, "changed": written.changed, "ticked": written.ticked, "offers": offers }).to_string()
        }
        Err(e) => serde_json::json!({ "error": e }).to_string(),
    }
}

fn picked(shared: &Shared, key: &str, found: &str) -> Result<(Written, serde_json::Value), String> {
    let found = found_of(found)?;
    let (path, contact) = card(key).ok_or_else(|| tr().text("contact-gone", None))?;
    if contact.read_only {
        return Err(tr().text("hours-read-only", None));
    }
    let hours = hourslookup::picked(&contact.hours, &found, sioul_core::zone::now().date()).folded();
    let written = card_saved(shared, &path, &contact, &hours)?;
    Ok((written, offers(&contact, &found)))
}

/// A number or an address a lookup found, added to the card because the
/// person pressed its offer (`what`: "phone" or "address"). Returns {"ok"} or {"error"}.
pub(crate) fn add_to_card(qt: &QtThread, shared: &Arc<Shared>, key: &str, what: &str, value: &str) -> String {
    match added(shared, key, what, value) {
        Ok(changed) => {
            if changed {
                tell(qt, shared, tr().text("contact-saved", None));
                pim::show_pim(qt, shared);
            }
            serde_json::json!({ "ok": true }).to_string()
        }
        Err(e) => serde_json::json!({ "error": e }).to_string(),
    }
}

fn added(shared: &Shared, key: &str, what: &str, value: &str) -> Result<bool, String> {
    let (path, contact) = card(key).ok_or_else(|| tr().text("contact-gone", None))?;
    if contact.read_only {
        return Err(tr().text("hours-read-only", None));
    }
    let text = crate::files::read_to_string(&path).map_err(|_| tr().text("contact-gone", None))?;
    let property = if what == "address" { "ADR" } else { "TEL" };
    let Some(written) = contacts::with_value(&text, property, value) else { return Ok(false) };
    vdir::write_item(&path, &written)?;
    if let Some(account) = pim::account_of(&path) {
        pim::nudge(shared, &account);
    }
    if let Ok(mut cache) = shared.loaded.lock() {
        *cache = None;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sioul_core::tasks::{self, TaskEdit};

    /// An address book and a task list of the test's own, in the stand-in
    /// folders; a card written there as a sync writes it.
    struct Place {
        book: vdir::Collection,
        list: vdir::Collection,
    }

    impl Place {
        fn new(name: &str) -> Place {
            sioul_core::config::stand_ins_only();
            let book = vdir::create(vdir::Kind::Contacts, vdir::LOCAL, &format!("{name} book"), None, &[]).unwrap();
            let list = vdir::create(vdir::Kind::Calendars, vdir::LOCAL, &format!("{name} list"), None, &["VTODO"]).unwrap();
            Place { book, list }
        }

        fn card(&self, uid: &str, lines: &str) -> String {
            let path = self.book.dir.join(format!("{uid}.vcf"));
            vdir::write_item(&path, &format!("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:{uid}\r\n{lines}END:VCARD\r\n")).unwrap();
            path.display().to_string()
        }

        fn task(&self, uid: &str, kind: &str, office: &str) -> PathBuf {
            let edit = TaskEdit { title: format!("Task {uid}"), kind: kind.into(), contacts: vec![tasks::ContactRef { name: office.into(), uri: sioul_core::links::contact_uri(office) }], ..TaskEdit::default() };
            let text = tasks::new_task(&edit, uid, &jiff::tz::TimeZone::system(), &jiff::Zoned::now()).unwrap();
            let path = self.list.dir.join(format!("{uid}.ics"));
            vdir::write_item(&path, &text).unwrap();
            path
        }

        fn ticked(path: &Path) -> bool {
            tasks::task_of_text(&std::fs::read_to_string(path).unwrap(), &jiff::tz::TimeZone::system()).unwrap().office_hours
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.book.dir);
            let _ = std::fs::remove_dir_all(&self.list.dir);
        }
    }

    fn typed(open: &str, note: &str, holidays_open: bool) -> String {
        serde_json::json!({ "open": open, "phone": "", "note": note, "holidays_open": holidays_open }).to_string()
    }

    /// The form saved: what Sioul counts written in the map's syntax, what it
    /// cannot count in the free line, the tick for public holidays kept on
    /// the line; saved again unchanged, nothing written, the card's own
    /// uncounted part left where it was (review 20); the card's office's
    /// open calls and outings are never ticked here: the rules' preset
    /// `place-hours-followed` ticks them (places §7, phase 18).
    #[test]
    fn the_form_saved_on_a_card() {
        let place = Place::new("Offices form");
        let shared = Shared::default();
        let key = place.card("form-hall", "FN:Example town hall\r\nORG:Example town hall\r\nX-OTHER-APP:kept\r\n");
        let call = place.task("form-call", "call", "form-hall");
        let letter = place.task("form-letter", "write", "form-hall");
        let written = saved(&shared, &key, &typed("lu-ve 9-12, 14-17; fermé en août", "By appointment", false)).unwrap();
        assert_eq!(written, Written { changed: true, ticked: 0 });
        let (_, contact) = card(&key).unwrap();
        let open = contact.hours.open.clone().unwrap();
        assert_eq!((open.value.as_str(), open.source.as_str()), ("Mo-Fr 09:00-12:00,14:00-17:00; PH off", opening::TYPED));
        assert_eq!(contact.hours.note, "By appointment; fermé en août");
        assert!(std::fs::read_to_string(&key).unwrap().contains("X-OTHER-APP:kept"));
        assert!(!Place::ticked(&call) && !Place::ticked(&letter), "no code ticks them: the rules' preset does");
        let again = saved(&shared, &key, &typed("lu-ve 9-12", "By appointment; fermé en août", false)).unwrap();
        assert_eq!(again, Written { changed: true, ticked: 0 });
        assert!(!Place::ticked(&call));
        // Saved unchanged, written the window's way: nothing written.
        let before = std::fs::read_to_string(&key).unwrap();
        assert_eq!(saved(&shared, &key, &typed("lu-ve 9:00-12:00", "By appointment; fermé en août", false)).unwrap(), Written::default());
        assert_eq!(std::fs::read_to_string(&key).unwrap(), before);
        // Open on public holidays: the tick kept on the line, no PH off.
        saved(&shared, &key, &typed("lu-di 8-20", "", true)).unwrap();
        let open = card(&key).unwrap().1.hours.open.unwrap();
        assert!(open.holidays_open && !open.value.contains("PH"), "{open:?}");
        // The field emptied: the hours taken off the card.
        saved(&shared, &key, &typed("", "", false)).unwrap();
        assert!(card(&key).unwrap().1.hours.is_empty());
    }

    /// The days closed the form gives are kept on the card, those over let go
    /// once they change; a day typed among the hours joins them; a form that
    /// does not say them leaves them; the section says those still to come.
    #[test]
    fn days_closed_are_kept_on_the_card() {
        let card = CardHours { closed: vec![opening::Closure { from: "2026-12-01".parse().unwrap(), to: "2026-12-02".parse().unwrap() }], ..CardHours::default() };
        let today = "2026-12-20".parse().unwrap();
        let read = |json: &str| serde_json::from_str::<Typed>(json).unwrap();
        let said = |hours: &CardHours| hours.closed.iter().map(opening::Closure::written).collect::<Vec<_>>();
        let given = saved_hours(&card, &read(r#"{"open":"mo-fr 9-12; 2026 Dec 31 off","closed":[{"from":"2026-12-24","to":"2026-12-26"}]}"#), today);
        assert_eq!(said(&given), ["2026 Dec 24-2026 Dec 26 off", "2026 Dec 31 off"]);
        assert_eq!((given.open.as_ref().unwrap().value.as_str(), given.note.as_str()), ("Mo-Fr 09:00-12:00; PH off", ""));
        // Nothing changed among those to come, or nothing said of them: the card's stay as they are.
        assert_eq!(said(&saved_hours(&card, &read(r#"{"open":"","closed":[]}"#), today)), said(&card));
        assert_eq!(saved_hours(&given, &read(r#"{"open":"mo-fr 9-12"}"#), today), given);
        assert!(saved_hours(&given, &read(r#"{"open":"mo-fr 9-12","closed":[]}"#), today).closed.is_empty(), "each taken off");
    }

    /// A card from another program, with a part Sioul cannot count, and a
    /// second line of hours: shown, kept where it is while the person
    /// changes nothing in its hours; the second line's text in the free line
    /// at the person's save (review 20).
    #[test]
    fn what_another_program_wrote_is_never_lost() {
        let place = Place::new("Offices other");
        let shared = Shared::default();
        let key = place.card("other-hall", "FN:Example practice\r\nX-SIOUL-OPENING-HOURS:Mo-Fr 09:00-12:00; Aug off\r\nX-SIOUL-OPENING-HOURS:Sa 10:00-12:00\r\n");
        let shown: serde_json::Value = serde_json::from_str(&contact_hours(&key)).unwrap();
        assert_eq!(shown["note"], "Sa 10:00-12:00", "the second line's text shown in the free line");
        // The short form in the window's words ("mo-fr 9:00-12:00", "lu-ve 9:00-12:00").
        let short = opening::short_form(&opening::parse("Mo-Fr 09:00-12:00").windows, tr());
        assert_eq!(shown["open"]["short"], short.as_str());
        // Saved with the hours as the form shows them: the uncounted part stays in the value.
        saved(&shared, &key, &typed(&short, "Sa 10:00-12:00", false)).unwrap();
        let text = std::fs::read_to_string(&key).unwrap();
        assert!(text.contains("X-SIOUL-OPENING-HOURS:Mo-Fr 09:00-12:00\\; Aug off") && text.matches("X-SIOUL-OPENING-HOURS").count() == 1, "{text}");
        assert!(text.contains("X-SIOUL-HOURS-NOTE:Sa 10:00-12:00"), "{text}");
        // The hours changed: the former uncounted part goes to the free line, never dropped.
        saved(&shared, &key, &typed("mo-fr 9:00-13:00", "Sa 10:00-12:00", false)).unwrap();
        let hours = card(&key).unwrap().1.hours;
        assert_eq!(hours.open.unwrap().value, "Mo-Fr 09:00-13:00; PH off");
        assert_eq!(hours.note, "Sa 10:00-12:00; Aug off");
    }

    /// A card that arrives by sync with hours ticks nothing here: the tasks
    /// are read and planned again as an arrival makes them, and no task's
    /// file changes; nor does the person's save (the rules tick, phase 18).
    #[test]
    fn a_card_arriving_by_sync_ticks_nothing() {
        let place = Place::new("Offices sync");
        let shared = Shared::default();
        let call = place.task("sync-call", "call", "sync-hall");
        let before = std::fs::read_to_string(&call).unwrap();
        // Written into its book as a sync writes it.
        let key = place.card("sync-hall", "FN:Example tax office\r\nORG:Example tax office\r\nX-SIOUL-OPENING-HOURS:Mo-Fr 09:00-12:00\\; PH off\r\n");
        assert!(crate::changes::remade(&[sioul_core::changes::Kind::Contacts].into_iter().collect()).work, "the plan is made again");
        crate::work::publish_now(&shared);
        assert_eq!(std::fs::read_to_string(&call).unwrap(), before, "no task written");
        assert!(!Place::ticked(&call));
        crate::work::forget_plan();
        // The person's own save writes no task either: the rules' preset ticks it (phase 18).
        let other = place.card("sync-other", "FN:Example office\r\nORG:Example office\r\n");
        let tied = place.task("sync-tied", "out", "sync-other");
        assert_eq!(saved(&shared, &other, &typed("mo-fr 9-17", "", false)).unwrap().ticked, 0);
        assert!(!Place::ticked(&tied));
        assert!(!key.is_empty());
    }

    /// "This is an office, a shop or a practice": the card marked through
    /// the contacts' writer, a lookup offered from then on; a person's card
    /// read from its text offers none, and a press for it is refused (review 1).
    #[test]
    fn a_lookup_only_for_an_office_s_card() {
        let place = Place::new("Offices mark");
        let shared = Shared::default();
        let key = place.card("mark-jeanne", "FN:Jeanne Exemple\r\nN:Exemple;Jeanne;;;\r\nTEL:01 23 45 67 89\r\nADR:;;1 rue de l'Exemple;Exempleville;;99999;\r\n");
        let shown: serde_json::Value = serde_json::from_str(&contact_hours(&key)).unwrap();
        assert!(shown["asked"].is_null() && shown["mark"] == true, "{shown}");
        let press = serde_json::json!({ "name": "Jeanne Exemple", "place": "99999 Exempleville", "france": true, "press": 1 }).to_string();
        assert!(asked_for(&card(&key).unwrap().1, &press).is_err(), "nothing can be asked for it");
        assert!(marked(&shared, &key).unwrap().is_some());
        let shown: serde_json::Value = serde_json::from_str(&contact_hours(&key)).unwrap();
        assert!(!shown["asked"].is_null() && shown["mark"] == false, "{shown}");
        assert_eq!(shown["card"], "org");
        let (asked, number) = asked_for(&card(&key).unwrap().1, &press).unwrap();
        assert_eq!((asked.name.as_str(), number), ("Jeanne Exemple", 1));
        assert!(marked(&shared, &key).unwrap().is_none(), "marked once");
        // Words typed in the dialog that say another country: the directory is not asked.
        let abroad = serde_json::json!({ "name": "Jeanne Exemple", "place": "1 Example Street\nExampletown\nUnited Kingdom", "france": true, "press": 2 }).to_string();
        assert!(!asked_for(&card(&key).unwrap().1, &abroad).unwrap().0.france);
    }

    /// The mark pressed by mistake on a person's card: kept with the
    /// contacts' other changes, its Undo (`duplicates::put_back`, the core's
    /// `duplicates::undo`) puts the card back byte for byte, a person's
    /// again, no lookup offered; a card changed since is set aside first,
    /// never lost.
    #[test]
    fn the_mark_is_taken_back() {
        let place = Place::new("Offices unmark");
        let shared = Shared::default();
        let key = place.card("unmark-jeanne", "FN:Jeanne Exemple\r\nN:Exemple;Jeanne;;;\r\nORG:\r\nX-OTHER-APP:kept\r\n");
        let before = std::fs::read_to_string(&key).unwrap();
        let (id, name) = marked(&shared, &key).unwrap().unwrap();
        assert_eq!(name, "Jeanne Exemple");
        assert_ne!(std::fs::read_to_string(&key).unwrap(), before);
        let dir = sioul_core::duplicates::undo_dir();
        let kept = sioul_core::duplicates::done(&dir, jiff::Timestamp::now().as_second());
        assert!(kept.iter().any(|d| d.id == id && d.kind == MARKED && d.names == ["Jeanne Exemple"]), "kept with the contacts' changes: {kept:?}");
        let (touched, aside) = sioul_core::duplicates::undo(&dir, &id, &vdir::Kind::Contacts.root()).unwrap();
        assert_eq!((touched, aside), (vec![PathBuf::from(&key)], 0));
        assert_eq!(std::fs::read_to_string(&key).unwrap(), before, "byte for byte");
        let shown: serde_json::Value = serde_json::from_str(&contact_hours(&key)).unwrap();
        assert!(shown["asked"].is_null() && shown["mark"] == true && shown["card"] != "org", "a person's card again: {shown}");
        assert!(sioul_core::duplicates::undo(&dir, &id, &vdir::Kind::Contacts.root()).is_err(), "undone once");
        // Marked again, then changed elsewhere (a sync): Undo puts it back, the newer version set aside.
        let (id, _) = marked(&shared, &key).unwrap().unwrap();
        let elsewhere = std::fs::read_to_string(&key).unwrap().replace("X-OTHER-APP:kept", "X-OTHER-APP:changed");
        vdir::write_item(Path::new(&key), &elsewhere).unwrap();
        let (_, aside) = sioul_core::duplicates::undo(&dir, &id, &vdir::Kind::Contacts.root()).unwrap();
        assert_eq!(aside, 1);
        assert_eq!(std::fs::read_to_string(&key).unwrap(), before);
    }

    /// "Call back…": on an office's card, a call ticked "Needs an open
    /// office"; on a card that is not an office's and has no hours, a plain
    /// call; a second press within a second makes nothing (review 12).
    #[test]
    fn call_back_makes_the_right_task_once() {
        let contact = |card: &'static str, hours: Option<&str>| Contact { uid: "x".into(), name: "Example".into(), card, hours: CardHours { open: hours.map(|v| Hours { value: v.into(), ..Hours::default() }), ..CardHours::default() }, ..Contact::default() };
        assert!(call_back_edit(&contact("org", None)).office_hours);
        assert!(call_back_edit(&contact("", Some("Mo-Fr 09:00-12:00"))).office_hours);
        let friend = call_back_edit(&contact("", None));
        assert!(!friend.office_hours && friend.kind == "call" && friend.title.contains("Example"));
        let shared = Shared::default();
        assert!(call_back_now(&shared, "/books/a.vcf") && !call_back_now(&shared, "/books/a.vcf"), "twice in a second: once");
        assert!(call_back_now(&shared, "/books/b.vcf"), "another card");
    }

    /// A pick: its hours written with their source and the day, the tick for
    /// public holidays as the source says, "kept on the card" said only when
    /// something changed (review 17), what the card lacks offered, never
    /// written by itself.
    #[test]
    fn a_pick_writes_only_what_changes() {
        let place = Place::new("Offices pick");
        let shared = Shared::default();
        let key = place.card("pick-hall", "FN:Example town hall\r\nORG:Example town hall\r\nTEL:01 23 45 67 89\r\n");
        let found = serde_json::json!({ "source": "openstreetmap.org", "name": "Example town hall", "address": "1 Place de l'Exemple\n99999 Exempleville", "phone": "+33 1 23 45 67 89", "hours": "Mo-Su 08:00-20:00", "note": "Aug off", "holidays_open": true }).to_string();
        let (written, offers) = picked(&shared, &key, &found).unwrap();
        assert!(written.changed);
        assert_eq!((offers["phone"].as_str(), offers["address"].as_str()), (Some(""), Some("1 Place de l'Exemple\n99999 Exempleville")), "the same number written otherwise is not offered");
        let hours = card(&key).unwrap().1.hours;
        let open = hours.open.unwrap();
        assert_eq!((open.source.as_str(), open.holidays_open), (opening::MAP, true));
        assert_eq!(hours.note, "Aug off");
        assert!(!picked(&shared, &key, &found).unwrap().0.changed, "picked again: nothing written");
        // Its address added only on the press, once.
        assert!(added(&shared, &key, "address", "1 Place de l'Exemple\n99999 Exempleville").unwrap());
        assert!(!added(&shared, &key, "address", "1 Place de l'Exemple\n99999 Exempleville").unwrap());
        // A source that is neither: read as the map, never as the directory.
        assert_eq!(found_of(&serde_json::json!({ "source": "elsewhere", "name": "x", "hours": "" }).to_string()).unwrap().source, opening::MAP);
    }

    /// The form's reading: the short form in the window's words, a doubt said.
    #[test]
    fn the_form_reads_what_is_typed() {
        let read: serde_json::Value = serde_json::from_str(&read_hours("Mo-Fr 09:00-12:00; PH off")).unwrap();
        assert_eq!(read["days"][0], "09:00-12:00");
        assert_eq!(read["days"][5], "");
        assert!(read["holidays_said"] == true && read["holidays_off"] == true);
        let doubt: serde_json::Value = serde_json::from_str(&read_hours("Di-Fr 09:00-12:00")).unwrap();
        assert!(doubt["lines"].as_array().unwrap().is_empty() && !doubt["doubt"].as_str().unwrap().is_empty());
        let always: serde_json::Value = serde_json::from_str(&read_hours("24/7")).unwrap();
        assert!(always["holidays_said"] == true && always["holidays_off"] == false, "24/7 ticks Open on public holidays");
    }
}
