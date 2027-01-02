// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Phones and moments in the rules (docs/rules.md, "Phones and moments"),
//! phase 6: each type's reader, what happened to its objects, and the
//! bookmarks' actions with their Undo.
//!
//! - **A text of a phone** (`texts::Text`, `sioul:text/<fingerprint>`): it
//!   arrives, it is sent. Named by its fingerprint (`texts::Print::key`), the
//!   same on every phone and every computer that carries it, so that a rule
//!   acts on it once whatever device reads it first. Who it is with reads as a
//!   call's (their card, their number, their circle), and only from a whole
//!   phone number: a sender that is a name or a short code, which anyone can
//!   write, reads as nobody. Its lines are sealed at rest: the program that
//!   holds the key reads them and gives them to the engine (`of_texts`,
//!   `Engine::reread`); the core alone reads none. No action: sending is
//!   the phone's and the person's.
//! - **The clock**: a moment of the day begins (work, admin, leisure, a
//!   meal, the night, a pause), a day comes. What now is for is the one place
//!   that says it (`reach::Clock`, `quiet::mode`). A moment is named by its
//!   kind and its end, so that every device names it alike; one whose end
//!   moves (a meal pushed by an appointment, "A little longer") begins again.
//!   Its rules tell; the notice waits through a pause or a do-not-disturb,
//!   as every notice of the rules does (`Engine::moment`).
//! - **A bookmark** (`bookmarks::Bookmark`): it is added, it changes, it is
//!   removed. A rule gives it a category, files it in one of your folders
//!   while it is in none, ties it (`none/tie`), each through the bookmarks'
//!   own door (`bookmarks::change`), each with its Undo while it is as the
//!   rule left it.
//! - **A project** (`projects::Project`): it is made, its state changes.
//!   "Tie it to…" ties anything to a project already.

use crate::bookmarks::{self, Bookmark};
use crate::links;
use crate::wiring::acts::Act;
use crate::wiring::dispatch::{Call, Doing, Mode, Undoing};
use crate::wiring::engine::Engine;
use crate::wiring::kept::param;
use crate::wiring::objects::{Happening, Item, Mark, Moment, moment_object};
use jiff::Zoned;
use std::collections::BTreeMap;

fn one(text: &str) -> Vec<String> {
    let text = text.trim();
    if text.is_empty() { Vec::new() } else { vec![text.to_string()] }
}

fn config_here() -> Option<crate::config::Config> {
    crate::config::Config::load(&crate::config::default_path()).ok()
}

/// The day of the week and the time of day of an instant, as conditions read them ("mon", "09:05").
fn day_and_hour(at: &Zoned) -> (String, String) {
    let index = usize::try_from(at.weekday().to_monday_zero_offset()).unwrap_or(0);
    (crate::rules::DAYS[index % 7].to_string(), format!("{:02}:{:02}", at.hour(), at.minute()))
}

/// The made and changed of what you keep (`objects::lifecycle`'s rule):
/// "made" once seen after the first look, "changes" against what this
/// device saw.
fn lifecycle(item: &Item, before: Option<&Mark>, moment: &Moment) -> Vec<Happening> {
    let mut out = Vec::new();
    if item.created > 0 {
        out.push(Happening { event: "is-made", at: item.created, object: item.address.clone() });
    }
    let digest = item.digest();
    if before.is_some_and(|b| b.digest != digest) {
        out.push(Happening { event: "changes", at: moment.now, object: moment_object(&item.address, "changes", &digest) });
    }
    out
}

// ---------------------------------------------------------------- texts

/// How many days of texts a pass reads: the week a rule acts within
/// (`engine::NEWEST`) and one more. An older text that reaches a computer
/// late is never acted on.
pub const TEXT_DAYS: i64 = 8;

/// The texts as the core reads them: none. Their lines are sealed at rest
/// and the core holds no key; the program that does gives them to the
/// engine (`of_texts`, through `Engine::reread`).
pub fn texts_here() -> Vec<Item> {
    Vec::new()
}

/// Whether a sender is a whole phone number ("+33…"): only such a number
/// names someone. A name or a short code is written by whoever sends.
fn proven(key: &str) -> bool {
    key.strip_prefix('+').is_some_and(|digits| digits.len() >= 6 && digits.chars().all(|c| c.is_ascii_digit()))
}

/// The forms of a number a condition can name: its key, and its national
/// form in `region` ("+33612…" also "0612…").
fn number_forms(key: &str, region: Option<&crate::phones::Region>) -> Vec<String> {
    let mut out = vec![key.to_string()];
    if let Some(region) = region
        && let Some(rest) = key.strip_prefix('+').and_then(|k| k.strip_prefix(region.calling))
    {
        out.push(format!("{}{rest}", region.trunk));
    }
    out
}

/// One text as a rule reads it. `who`: the other person's number as Sioul
/// keys it (the writer, in a group); `card`: their card's UID when your
/// address books have that number; `circle`: their circle for you
/// (`call::circle_of`); `phone`: the phone's name and its id. A sender
/// that is no whole number reads as nobody: no card, no number, no circle.
pub fn of_text(text: &crate::texts::Text, who: &str, card: Option<(&str, &str)>, circle: &str, phone: &str, region: Option<&crate::phones::Region>, zone: &jiff::tz::TimeZone) -> Item {
    // Its fingerprint as `one_each` made it from the whole line (the window's texts keep no raw
    // columns, which a group's picture message's people come from), else made here.
    let key = if text.print.is_empty() { crate::texts::Print::of(text).key(region) } else { text.print.clone() };
    let out = text.direction == "out";
    let mut fields: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    let mut contacts = Vec::new();
    let mut title = who.to_string();
    if proven(who) {
        fields.insert("number", number_forms(who, region));
        fields.insert("circle", one(circle));
        if let Some((uid, name)) = card {
            fields.insert("card", one(uid));
            contacts.push(links::contact_uri(uid));
            if !name.trim().is_empty() {
                title = name.trim().to_string();
            }
        }
    }
    let mut words: Vec<String> = one(&text.body);
    words.extend(text.parts.iter().filter(|p| p.ct.starts_with("text/plain")).flat_map(|p| one(&p.text)));
    words.dedup();
    fields.insert("words", words);
    if text.picture || text.parts.iter().any(|p| p.ct.starts_with("image/")) {
        fields.insert("picture", vec!["yes".into()]);
    }
    if text.sub >= 0 {
        fields.insert("sim", vec![text.sub.to_string()]);
    }
    fields.insert("phone", [phone, text.device.as_str()].into_iter().map(str::trim).filter(|p| !p.is_empty()).map(str::to_string).collect());
    let at = jiff::Timestamp::from_millisecond(text.at).unwrap_or(jiff::Timestamp::UNIX_EPOCH).to_zoned(zone.clone());
    let (weekday, hour) = day_and_hour(&at);
    fields.insert("date", vec![at.date().to_string()]);
    fields.insert("weekday", vec![weekday]);
    fields.insert("hour", vec![hour]);
    fields.retain(|_, v| !v.is_empty());
    let mut memo = BTreeMap::new();
    memo.insert("at", text.at.div_euclid(1000).to_string());
    memo.insert("way", if out { "out" } else { "in" }.to_string());
    // One place for every phone: a text restored onto a new phone is the one seen already, by its fingerprint.
    Item { kind: "text", address: links::text_uri(&key), title, contacts, fields, memo, ..Item::default() }
}

/// The texts of the last `TEXT_DAYS` days, each once (`texts::one_each`), as
/// rules read them: whom each is with by `senders` (their card, their
/// circle), each phone by the name you gave it (`phones`: id → name). A
/// text deleted on the phone is left alone.
pub fn of_texts(texts: Vec<crate::texts::Text>, senders: &crate::porch::Senders, phones: &BTreeMap<String, String>, now_ms: i64, zone: &jiff::tz::TimeZone) -> Vec<Item> {
    let recent: Vec<crate::texts::Text> = texts.into_iter().filter(|t| t.deleted == 0 && now_ms - t.at <= TEXT_DAYS * 86_400_000 && t.at <= now_ms + 3_600_000).collect();
    of_these_texts(recent, senders, phones, zone)
}

/// `of_texts` without the last days' bound: these texts, each once, named
/// as rules read them, a text deleted on the phone too. For the tie index,
/// which names every text something is tied to, whatever its age
/// (docs/texts.md, "A text is an object").
pub fn of_these_texts(texts: Vec<crate::texts::Text>, senders: &crate::porch::Senders, phones: &BTreeMap<String, String>, zone: &jiff::tz::TimeZone) -> Vec<Item> {
    let region = senders.region();
    crate::texts::one_each(texts, region)
        .iter()
        .map(|t| {
            let who = if t.direction != "out" && !t.from.trim().is_empty() { t.from.clone() } else { t.with.first().cloned().unwrap_or_default() };
            let who = crate::phones::key(&who, region);
            let (card, circle) = if proven(&who) {
                let card = senders.contacts.cards_of_number(&who).first().and_then(|&i| senders.contacts.card(i)).filter(|c| !c.uid.trim().is_empty()).map(|c| (c.uid.trim().to_string(), c.name.clone()));
                (card, super::call::circle_of(senders.judge_number(&who).who))
            } else {
                (None, "")
            };
            let phone = phones.get(&t.device).map_or("", String::as_str);
            of_text(t, &who, card.as_ref().map(|(u, n)| (u.as_str(), n.as_str())), circle, phone, region, zone)
        })
        .collect()
}

/// A text: it arrives (theirs), it is sent (yours), at its own time, once
/// this device saw it after its first look at texts (the history there
/// then makes nothing new; a restore onto a new phone brings texts seen
/// already, by their fingerprint).
pub fn text_happened(item: &Item, _: Option<&Mark>, _: &Moment) -> Vec<Happening> {
    if item.created == 0 {
        return Vec::new();
    }
    let at = item.memo.get("at").and_then(|a| a.parse::<i64>().ok()).unwrap_or(item.created);
    let event = if item.memo.get("way").is_some_and(|w| w == "out") { "is-sent" } else { "arrives" };
    vec![Happening { event, at, object: item.address.clone() }]
}

// ---------------------------------------------------------------- the clock

/// What a moment of the day is, as rules name it (`declare::MOMENTS`):
/// the pause first; each kind open when hours overlap, « Ménage »'s as leisure; nothing
/// when no hours are set at all (`areas::Time::Any`: everything comes).
pub fn moments_of(mode: &crate::quiet::Mode) -> Vec<&'static str> {
    use crate::areas::Time;
    if mode.reason == crate::quiet::Reason::Paused {
        return vec!["pause"];
    }
    match mode.time {
        Time::Work => vec!["work"],
        Time::Admin => vec!["admin"],
        // The hours of « Ménage » are leisure's for who may reach the person, and for the rules (M2).
        Time::Leisure | Time::Household => vec!["leisure"],
        Time::Meals => vec!["meals"],
        Time::Sleep => vec!["sleep"],
        // Hours that overlap: each kind open says its moment, « Ménage »'s as leisure (review 23 R23-14).
        Time::Several(open) => {
            let mut moments = Vec::new();
            if open.work {
                moments.push("work");
            }
            if open.admin {
                moments.push("admin");
            }
            if open.household {
                moments.push("leisure");
            }
            moments
        }
        Time::Any => Vec::new(),
    }
}

/// The clock now, as rules read it: the day (`sioul:clock/day-<date>`) and
/// each moment it is, one object per moment (`sioul:clock/<moment>`), which
/// stays the same while the moment lasts: its end moved ("A little longer",
/// a meal pushed, a time zone) or admin hours beginning inside work's never
/// make it another (review of rules-3-4, C1). Its memo keeps when it began
/// (`began`, by the hours, the same on every device; a pause: when it
/// began, `paused`) and when it ends.
pub fn of_clock(mode: &crate::quiet::Mode, paused: Option<i64>, now: &Zoned, began: &BTreeMap<&'static str, i64>) -> Vec<Item> {
    let (weekday, hour) = day_and_hour(now);
    let today = now.date();
    let mut day = Item { kind: "clock", address: format!("sioul:clock/day-{today}"), title: today.to_string(), list: "day".into(), ..Item::default() };
    day.fields.insert("weekday", vec![weekday.clone()]);
    day.fields.insert("hour", vec!["00:00".into()]);
    let midnight = |date: jiff::civil::Date| date.to_zoned(now.time_zone().clone()).ok().map(|z| z.timestamp().as_second());
    if let Some(next) = today.tomorrow().ok().and_then(midnight) {
        day.memo.insert("until", next.to_string());
    }
    let mut out = vec![day];
    let until = mode.until.as_ref().map(|u| u.timestamp().as_second());
    for moment in moments_of(mode) {
        let start = if moment == "pause" { paused } else { began.get(moment).copied() };
        let mut item = Item { kind: "clock", address: format!("sioul:clock/{moment}"), title: moment.to_string(), list: "moment".into(), ..Item::default() };
        item.fields.insert("moment", vec![moment.to_string()]);
        item.fields.insert("weekday", vec![weekday.clone()]);
        item.fields.insert("hour", vec![hour.clone()]);
        // Its start unknown (the hours read nothing before it): today's, the same on every device.
        if let Some(start) = start.or_else(|| midnight(today)) {
            item.memo.insert("began", start.to_string());
        }
        if let Some(until) = until {
            item.memo.insert("until", until.to_string());
        }
        out.push(item);
    }
    out
}

/// When each moment that holds at `now` began, by `holds` (what the hours
/// say each moment is): looked back a quarter of an hour at a time, a day
/// at most, then to the minute. A moment held the whole day back is left
/// out (`of_clock` names it by the day).
pub fn began_of(now: &Zoned, holds: impl Fn(&Zoned) -> Vec<&'static str>) -> BTreeMap<&'static str, i64> {
    let zone = now.time_zone().clone();
    let at = |second: i64| jiff::Timestamp::from_second(second).ok().map(|t| t.to_zoned(zone.clone()));
    let held = |moment: &str, second: i64| at(second).is_some_and(|z| holds(&z).contains(&moment));
    let mut out = BTreeMap::new();
    let now_s = now.timestamp().as_second();
    for moment in holds(now) {
        let mut inside = now_s;
        let outside = (1..=96).map(|step| now_s - step * 15 * 60).find(|second| {
            let before = held(moment, *second);
            if before {
                inside = *second;
            }
            !before
        });
        let Some(mut outside) = outside else { continue };
        while inside - outside > 60 {
            let middle = outside + (inside - outside) / 2;
            if held(moment, middle) { inside = middle } else { outside = middle }
        }
        out.insert(moment, inside - inside.rem_euclid(60));
    }
    out
}

/// The clock as this device reads it now: what now is for, by your hours,
/// Health's meals and nights, your pauses (`reach::Clock`).
pub fn clock_here() -> Vec<Item> {
    let Some(config) = config_here() else { return Vec::new() };
    let now = crate::zone::now();
    let paused = crate::quiet::Overrides::load(&crate::quiet::Overrides::default_path()).paused_from();
    let clock = crate::reach::Clock::load(&config, &now);
    let began = began_of(&now, |at| moments_of(&clock.mode(at)));
    of_clock(&clock.mode(&now), paused, &now, &began)
}

/// The clock: a day comes (at its start), a moment begins (at its start,
/// once this device saw it after its first look at the clock: a rule made
/// in the afternoon does not tell that the morning began). A moment this
/// device saw already begins again only once it ended by its own reckoning
/// and began anew (work after lunch); named by when it began, it is one
/// object on every device, told once.
pub fn clock_happened(item: &Item, before: Option<&Mark>, moment: &Moment) -> Vec<Happening> {
    if item.list == "day" {
        let start = moment.today.to_zoned(moment.zone.clone()).map_or(0, |z| z.timestamp().as_second());
        return vec![Happening { event: "day-comes", at: start, object: item.address.clone() }];
    }
    if item.created == 0 {
        return Vec::new();
    }
    let began = item.memo.get("began").cloned().unwrap_or_default();
    if let Some(before) = before {
        let ended = before.memo.get("until").and_then(|u| u.parse::<i64>().ok()).is_some_and(|until| until <= moment.now);
        if before.memo.get("began") == Some(&began) || !ended {
            return Vec::new();
        }
    }
    let at = began.parse::<i64>().unwrap_or(item.created);
    vec![Happening { event: "moment-begins", at, object: moment_object(&item.address, "moment-begins", &at.to_string()) }]
}

// ---------------------------------------------------------------- where you are

/// The person's places as rules read them (phase 38), elsewhere too: one object each
/// (`sioul:place/me/<id>`, `sioul:place/away`), with the stay under way on the one where they are
/// (`since`, one moment for every device). Left less than ten minutes ago, they are still there
/// (a walk to the letterbox); `until` is then the moment the leaving counts. None while no place
/// has a sign a device recognises and nothing was said.
pub fn of_places(book: &crate::whereabouts::Book, file: &crate::whereabouts::File, now: i64) -> Vec<Item> {
    use crate::whereabouts::{AWAY, FRESH};
    if file.stay.is_none() && !book.places().iter().any(|p| !p.networks.is_empty() || p.point.is_some()) {
        return Vec::new();
    }
    let stay = file.stay.as_ref().filter(|s| s.left == 0 || now - s.left < FRESH);
    let each = |id: &str, title: &str| {
        let mut item = Item { kind: "place", address: format!("sioul:place/{id}"), title: title.to_string(), ..Item::default() };
        item.fields.insert("place", book.names(id));
        if let Some(stay) = stay.filter(|s| book.resolve_or_away(&s.place) == Some(id)) {
            item.memo.insert("since", stay.since.to_string());
            if stay.left > 0 {
                item.memo.insert("until", (stay.left + FRESH).to_string());
            }
        } else if stay.is_none() && !book.places().iter().any(|p| p.id == id && (!p.networks.is_empty() || p.point.is_some())) {
            item.memo.insert("unseen", "1".to_string());
        }
        item
    };
    let mut out: Vec<Item> = book.places().iter().map(|p| each(&p.id, &p.label)).collect();
    out.push(each(AWAY, AWAY));
    out
}

/// The person's places as this device reads them now.
pub fn places_here() -> Vec<Item> {
    let book = crate::whereabouts::Book::of(&crate::persons::Persons::load(&crate::persons::Persons::default_path()).me);
    if book.is_empty() {
        return Vec::new();
    }
    of_places(&book, &crate::whereabouts::File::load(&crate::whereabouts::File::default_path()), crate::zone::now().timestamp().as_second())
}

/// A place: you arrive there, you leave it. Each is named by when the stay began, the same on
/// every device, so that a rule acts once. An arrival of another day is past: never told late. Two
/// devices that saw the same arrival minutes apart saw one (`FRESH`).
pub fn place_happened(item: &Item, before: Option<&Mark>, moment: &Moment) -> Vec<Happening> {
    let since = |memo: &BTreeMap<&'static str, String>| memo.get("since").and_then(|s| s.parse::<i64>().ok());
    let now = since(&item.memo);
    let was = before.and_then(|b| b.memo.get("since")).and_then(|s| s.parse::<i64>().ok());
    if now.zip(was).is_some_and(|(now, was)| (now - was).abs() < crate::whereabouts::FRESH) || (before.is_none() && item.created == 0) {
        return Vec::new();
    }
    let mut out = Vec::new();
    // A place without a sign, only said: that word's end is no leaving, unless they are elsewhere.
    if let Some(was) = was.filter(|_| !item.memo.contains_key("unseen")) {
        out.push(Happening { event: "you-leave", at: moment.now, object: moment_object(&item.address, "you-leave", &was.to_string()) });
    }
    let today = |at: i64| jiff::Timestamp::from_second(at).is_ok_and(|t| t.to_zoned(moment.zone.clone()).date() == moment.today);
    if let Some(now) = now.filter(|at| today(*at)) {
        out.push(Happening { event: "you-arrive", at: now, object: moment_object(&item.address, "you-arrive", &now.to_string()) });
    }
    out
}

// ---------------------------------------------------------------- bookmarks

/// A bookmark as a rule reads it: its title, its folder, its categories,
/// the domain of its address or its file's name, which it is, its projects.
pub fn of_bookmark(mark: &Bookmark) -> Item {
    let mut fields: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    fields.insert("title", one(&mark.title));
    fields.insert("folder", one(&mark.folder));
    fields.insert("category", mark.categories.iter().flat_map(|c| one(c)).collect());
    fields.insert("domain", one(&mark.place()));
    fields.insert("kind", vec![if mark.file.is_some() { "file" } else { "page" }.to_string()]);
    let projects: Vec<String> = mark.links.iter().filter(|l| links::kind_of(l) == links::Kind::Project).map(|l| links::id_of(l)).collect();
    fields.insert("project", projects.clone());
    fields.insert("note", one(&mark.note));
    fields.retain(|_, v| !v.is_empty());
    let made = jiff::Timestamp::strptime("%Y-%m-%dT%H:%M:%S%:z", mark.made.trim()).or_else(|_| mark.made.trim().parse::<jiff::Timestamp>()).map_or(0, |t| t.as_second());
    Item { kind: "bookmark", address: mark.uri(), title: mark.title.clone(), projects, fields, created: made, ..Item::default() }
}

/// Every bookmark of this device's store, while it is open.
pub fn bookmarks_here() -> Vec<Item> {
    bookmarks::opened().and_then(|door| bookmarks::list(door.as_ref())).map(|l| l.bookmarks.iter().map(of_bookmark).collect()).unwrap_or_default()
}

/// A bookmark: added, changed (made and changed as every type says them).
pub fn bookmark_happened(item: &Item, before: Option<&Mark>, moment: &Moment) -> Vec<Happening> {
    lifecycle(item, before, moment)
}

fn bookmark_of(c: &Call<'_, '_>) -> Result<(String, std::sync::Arc<dyn crate::clients::door::Door>), &'static str> {
    let item = c.subject.item().filter(|i| i.kind == "bookmark").ok_or("rules-problem-pair")?;
    let id = bookmarks::id_of(&item.address).ok_or("rules-refused-bookmark-gone")?;
    let door = bookmarks::opened().map_err(|_| "rules-refused-no-bookmarks")?;
    Ok((id, door))
}

/// Give a bookmark a category (`bookmark/give-category`): added to its
/// categories, never in place of one; nothing when it has it already.
pub fn run_category(_: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let category = param(c, "category").map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).ok_or("rules-problem-param")?;
    let (id, door) = bookmark_of(c)?;
    let mark = bookmarks::get(door.as_ref(), &id).map_err(|_| "rules-refused-bookmark-gone")?;
    let same = |w: &String| crate::text::fold(w.trim()).into_iter().collect::<String>() == crate::text::fold(&category).into_iter().collect::<String>();
    let act = Act { act: "bookmark-category".into(), result: mark.uri(), digest: category.clone(), ..c.base.clone() };
    if mark.categories.iter().any(same) {
        return Ok(vec![Doing { act, ..Doing::default() }]);
    }
    if c.mode != Mode::Preview {
        let mut categories = mark.categories.clone();
        categories.push(category.clone());
        bookmarks::change(door.as_ref(), &id, bookmarks::Edit { categories: Some(categories), ..bookmarks::Edit::default() }).map_err(|_| "rules-refused-write")?;
    }
    Ok(vec![Doing { act: Act { wrote: true, ..act }, ..Doing::default() }])
}

/// A category a rule gave, taken off while the bookmark still has it.
pub fn back_category(act: &Act, _: &Undoing) -> Result<bool, String> {
    let Some(id) = bookmarks::id_of(&act.result) else { return Ok(true) };
    let Ok(door) = bookmarks::opened() else { return Ok(false) };
    let Ok(mark) = bookmarks::get(door.as_ref(), &id) else { return Ok(true) };
    if !mark.categories.iter().any(|c| c.trim() == act.digest.trim()) {
        return Ok(true);
    }
    let categories = mark.categories.iter().filter(|c| c.trim() != act.digest.trim()).cloned().collect();
    bookmarks::change(door.as_ref(), &id, bookmarks::Edit { categories: Some(categories), ..bookmarks::Edit::default() }).map(|_| true).map_err(|e| e.to_string())
}

/// File a bookmark in a folder (`bookmark/file-in-folder`): one of your
/// folders that exists (a rule never makes one), and only while the
/// bookmark is in none (never over a folder you chose).
pub fn run_folder(_: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let folder = param(c, "folder").map(|f| f.trim().trim_matches('/').to_string()).filter(|f| !f.is_empty()).ok_or("rules-problem-param")?;
    let (id, door) = bookmark_of(c)?;
    let listed = bookmarks::list(door.as_ref()).map_err(|_| "rules-refused-no-bookmarks")?;
    if !listed.folders.iter().any(|f| f.trim_matches('/') == folder) {
        return Err("rules-refused-no-folder");
    }
    let mark = listed.bookmarks.iter().find(|m| m.id == id).ok_or("rules-refused-bookmark-gone")?;
    let act = Act { act: "bookmark-folder".into(), result: mark.uri(), digest: folder.clone(), ..c.base.clone() };
    if !mark.folder.trim().is_empty() {
        return Ok(vec![Doing { act, ..Doing::default() }]);
    }
    if c.mode != Mode::Preview {
        bookmarks::change(door.as_ref(), &id, bookmarks::Edit { folder: Some(folder.clone()), ..bookmarks::Edit::default() }).map_err(|_| "rules-refused-write")?;
    }
    Ok(vec![Doing { act: Act { wrote: true, ..act }, ..Doing::default() }])
}

/// A bookmark a rule filed, back at the top while it is still in that folder.
pub fn back_folder(act: &Act, _: &Undoing) -> Result<bool, String> {
    let Some(id) = bookmarks::id_of(&act.result) else { return Ok(true) };
    let Ok(door) = bookmarks::opened() else { return Ok(false) };
    let Ok(mark) = bookmarks::get(door.as_ref(), &id) else { return Ok(true) };
    if mark.folder.trim().trim_matches('/') != act.digest.trim() {
        return Ok(false);
    }
    bookmarks::change(door.as_ref(), &id, bookmarks::Edit { folder: Some(String::new()), ..bookmarks::Edit::default() }).map(|_| true).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- projects

/// What a project's state is, as rules name it: open, waiting, closed;
/// a state written otherwise is kept as written.
fn state_of(project: &crate::projects::Project) -> String {
    project.status.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("open").to_ascii_lowercase()
}

/// A project as a rule reads it: its type (for a client, or your own),
/// its client, what it is for, its state.
pub fn of_project(project: &crate::projects::Project) -> Item {
    let mut fields: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    let own = project.kind.as_deref().is_none_or(|k| k.trim() != "project");
    fields.insert("type", vec![if own { "your-own" } else { "for-a-client" }.to_string()]);
    fields.insert("client", project.client.as_deref().map(one).unwrap_or_default());
    let area = project.area_of();
    fields.insert("area", area.map(|a| [(a.work, "work"), (a.admin, "admin"), (a.household, "household"), (a.leisure, "leisure")].into_iter().filter(|(on, _)| *on).map(|(_, id)| id.to_string()).collect()).unwrap_or_default());
    let state = state_of(project);
    fields.insert("state", vec![state.clone()]);
    fields.retain(|_, v| !v.is_empty());
    let mut memo = BTreeMap::new();
    memo.insert("state", state);
    Item { kind: "project", address: links::project_uri(&project.id), title: project.title.clone(), projects: vec![project.id.clone()], fields, memo, ..Item::default() }
}

/// Every project of this device's records.
pub fn projects_here() -> Vec<Item> {
    let Some(places) = config_here().and_then(|c| c.places()) else { return Vec::new() };
    crate::projects::ProjectStore::open(&places).map(|s| s.projects.iter().map(of_project).collect()).unwrap_or_default()
}

/// A project: made (once seen after the first look), its state changes
/// (from the state this device saw to the new one).
pub fn project_happened(item: &Item, before: Option<&Mark>, moment: &Moment) -> Vec<Happening> {
    let mut out = Vec::new();
    if item.created > 0 {
        out.push(Happening { event: "is-made", at: item.created, object: item.address.clone() });
    }
    let now = item.memo.get("state").cloned().unwrap_or_default();
    if let Some(was) = before.and_then(|b| b.memo.get("state")).filter(|was| **was != now) {
        out.push(Happening { event: "state-changes", at: moment.now, object: moment_object(&item.address, "state-changes", &format!("{was}-{now}")) });
    }
    out
}

#[cfg(test)]
#[path = "moments_tests.rs"]
mod tests;
