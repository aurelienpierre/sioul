// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What events and tasks need, and the task that gathers it (docs/supplies.md,
//! "What it needs"; the shared ties' design, part 4).
//!
//! - **A need** is a line of an event or a task: a quantity, a unit, a name
//!   (« 250 g Beurre doux », « 6 Œufs », « Champagne »), written as RFC 5545's
//!   `RESOURCES` (§3.8.1.10), one line per need, the quantity in the text so
//!   that another program keeps it and may show it. A list with commas, as
//!   other programs write it, is read as several needs. An event that may not
//!   be written (a meeting with others, a calendar only read) keeps its needs
//!   in the person's own file (`own_time::Own::needs`).
//! - **A task that gathers** carries the concept `GATHERS_CONCEPT`. Its set is
//!   what it is before: the events it is tied to « Avant » and the tasks that
//!   wait for it; its own needs count too.
//! - **The sum** is computed, never stored: needs of one name (case and
//!   accents apart) in units that convert (`mg`, `g`, `kg`; `ml`, `cl`, `l`)
//!   make one line; other units stay apart; no word is cut to its root.
//! - **What each person has** is a line of the task that gathers,
//!   `X-SIOUL-HAS`, one per person and per thing, stamped (`SINCE`): two
//!   versions merge by the later word (`linemerge`). Missing is what is
//!   needed less everything held, never under zero; the earlier event is
//!   served first.
//!
//! Nothing here moves a stock: a need is words, what a person has is words
//! (phase C of the design, each person's own Stocks, waits for the owner's word).

use crate::lines;
use crate::supplies::Qty;
use serde::{Deserialize, Serialize};

/// A need's line (RFC 5545 §3.8.1.10).
pub const RESOURCES: &str = "RESOURCES";

/// What a person has of a thing, in a task that gathers.
pub const HAS: &str = "X-SIOUL-HAS";

/// The mark of a task that gathers (« Les courses »), as a task's type is written.
pub const GATHERS_CONCEPT: &str = "tag:aurelienpierre.com,2026:sioul/supplies/gathers";

/// The mark of a list to bring (« La liste à emporter »), as a task's type
/// is written: the task whose checklist the preset `bring-list-follows`
/// keeps up (rules phase 21); no other task's notes are ever written by it.
pub const BRINGS_CONCEPT: &str = "tag:aurelienpierre.com,2026:sioul/supplies/brings";

/// The longest name kept; a longer one is cut (a line, never a page).
const NAME_MOST: usize = 200;

/// A unit Sioul converts, and how many of the dimension's smallest it is.
fn unit_of(word: &str) -> Option<(Dim, i64)> {
    match word.trim().to_lowercase().as_str() {
        "mg" => Some((Dim::Mass, 1)),
        "g" => Some((Dim::Mass, 1_000)),
        "kg" => Some((Dim::Mass, 1_000_000)),
        "ml" => Some((Dim::Volume, 1)),
        "cl" => Some((Dim::Volume, 10)),
        "l" => Some((Dim::Volume, 1_000)),
        _ => None,
    }
}

/// What a unit measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Dim {
    Mass,
    Volume,
}

/// One need: a name, and a quantity in a unit when it says one. Read from
/// {name, quantity, unit}, or from its words as typed (« 250 g beurre »),
/// so that a card's field and an agent may give either.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize)]
pub struct Need {
    pub name: String,
    /// None: a need with no quantity (« Champagne »).
    #[serde(default)]
    pub quantity: Option<Qty>,
    /// `mg`, `g`, `kg`, `ml`, `cl`, `l`, or "" (a count, or no quantity).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
}

impl<'de> Deserialize<'de> for Need {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Need, D::Error> {
        #[derive(Deserialize)]
        struct Fields {
            name: String,
            #[serde(default)]
            quantity: Option<Qty>,
            #[serde(default)]
            unit: String,
        }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Said {
            Words(String),
            Fields(Fields),
        }
        match Said::deserialize(deserializer)? {
            Said::Words(words) => parse(&words).ok_or_else(|| serde::de::Error::custom("a need names something")),
            Said::Fields(f) => Ok(Need { name: f.name, quantity: f.quantity, unit: f.unit }),
        }
    }
}

impl Need {
    /// The need as written and shown: « 250 g Beurre doux ».
    pub fn text(&self) -> String {
        let mut out = String::new();
        if let Some(q) = self.quantity {
            out.push_str(&q.text());
            out.push(' ');
            if !self.unit.is_empty() {
                out.push_str(&self.unit);
                out.push(' ');
            }
        }
        out.push_str(&self.name);
        out
    }

    /// Its line: `RESOURCES:250 g Beurre doux`, a comma in its name escaped.
    pub fn line(&self) -> String {
        format!("{RESOURCES}:{}", lines::escape(&self.text()))
    }

    /// The need as a form gives it, made plain: its name on one line, trimmed,
    /// cut to `NAME_MOST`; a unit Sioul does not know moved into the name; a
    /// quantity under zero dropped. None without a name.
    pub fn cleaned(&self) -> Option<Need> {
        let plain = |text: &str| text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
        let name = plain(&self.name);
        let unit = self.unit.trim().to_lowercase();
        let (unit, name) = if unit.is_empty() || unit_of(&unit).is_some() { (unit, name) } else { (String::new(), format!("{} {name}", plain(&self.unit))) };
        let name: String = name.trim().chars().take(NAME_MOST).collect();
        if name.is_empty() {
            return None;
        }
        let quantity = self.quantity.filter(|q| *q >= Qty::ZERO);
        Some(Need { name, unit: if quantity.is_some() { unit } else { String::new() }, quantity })
    }
}

/// A need as typed or read from a line's text: « 250 g Beurre doux »,
/// « 250g beurre », « 6 Œufs », « Champagne », « 1,5 l lait ». None when it
/// has no name.
pub fn parse(text: &str) -> Option<Need> {
    let text: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let mut words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return None;
    }
    let mut quantity = None;
    let mut unit = String::new();
    // The first word: a number, a unit stuck to it maybe ("250g").
    let first = words[0];
    let digits = first.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).unwrap_or(first.len());
    if digits > 0
        && let Some(q) = Qty::parse(&first[..digits])
    {
        let rest = &first[digits..];
        if rest.is_empty() {
            quantity = Some(q);
            words.remove(0);
            if words.len() > 1 && unit_of(words[0]).is_some() {
                unit = words.remove(0).to_lowercase();
            }
        } else if unit_of(rest).is_some() && words.len() > 1 {
            quantity = Some(q);
            unit = rest.to_lowercase();
            words.remove(0);
        }
    }
    Need { name: words.join(" "), quantity, unit }.cleaned()
}

/// What a need's unit measures, as two lines of a thing compare it: "mass",
/// "volume", or "" for a count or no unit (a unit Sioul does not convert is
/// in the name). « 250 g » and « 0,25 kg » of one thing are one line.
pub fn dimension_of(unit: &str) -> &'static str {
    match unit_of(unit) {
        Some((Dim::Mass, _)) => "mass",
        Some((Dim::Volume, _)) => "volume",
        None => "",
    }
}

/// A name as the sum compares it: trimmed, its spaces made one, lowercase,
/// without its accents (`words::folded`). « Œuf » and « Œufs » are two.
pub fn key(name: &str) -> String {
    crate::words::folded(&name.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// The needs a `RESOURCES` line's value holds, each of its values (split at
/// commas not escaped) read as one.
pub fn of_value(value: &str) -> Vec<Need> {
    crate::tasks::split_list(value).iter().filter_map(|v| parse(&lines::unescape(v))).collect()
}

/// The range of the main task or event of `source` (not a time of a series
/// changed) and the positions of its own lines (not its alarms').
fn main_lines(source: &[String]) -> Option<(std::ops::Range<usize>, Vec<usize>)> {
    let (mut start, mut nested, mut is_override, mut kind) = (None, 0usize, false, String::new());
    for (i, line) in source.iter().enumerate() {
        let name = lines::name(line);
        let value = lines::value(line).trim().to_ascii_uppercase();
        match (name.as_str(), start) {
            ("BEGIN", None) if value == "VTODO" || value == "VEVENT" => {
                start = Some(i);
                (nested, is_override, kind) = (0, false, value);
            }
            ("BEGIN", Some(_)) => nested += 1,
            ("END", Some(_)) if nested > 0 => nested -= 1,
            ("RECURRENCE-ID", Some(_)) if nested == 0 => is_override = true,
            ("END", Some(begin)) if value == kind => {
                if !is_override {
                    let mut own = Vec::new();
                    let mut depth = 0usize;
                    for (j, line) in source.iter().enumerate().take(i).skip(begin + 1) {
                        match lines::name(line).as_str() {
                            "BEGIN" => depth += 1,
                            "END" => depth = depth.saturating_sub(1),
                            _ if depth == 0 => own.push(j),
                            _ => {}
                        }
                    }
                    return Some((begin..i + 1, own));
                }
                start = None;
            }
            _ => {}
        }
    }
    None
}

/// The main task's or event's own lines of a text.
pub(crate) fn own_lines_of(text: &str) -> Vec<String> {
    let source = lines::unfold(text);
    main_lines(&source).map(|(_, own)| own.into_iter().map(|i| source[i].clone()).collect()).unwrap_or_default()
}

/// The needs a task's or an event's text says (its `RESOURCES` lines).
pub fn needs_in(text: &str) -> Vec<Need> {
    own_lines_of(text).iter().filter(|l| lines::name(l) == RESOURCES).flat_map(|l| of_value(lines::value(l))).collect()
}

/// Whether a task's text is a task that gathers.
pub fn gathers_in(text: &str) -> bool {
    own_lines_of(text).iter().any(|l| lines::name(l) == "CONCEPT" && lines::value(l).trim() == GATHERS_CONCEPT)
}

/// The main task's or event's own lines that `drop` picks taken out, `added`
/// put before its end (before its alarms), its stamps written anew (`now`).
/// None when the text holds neither.
pub fn rewritten(text: &str, drop: impl Fn(&str) -> bool, added: &[String], now: &jiff::Timestamp) -> Option<String> {
    let source = lines::unfold(text);
    let (range, own) = main_lines(&source)?;
    let stamp = now.strftime("%Y%m%dT%H%M%SZ").to_string();
    let mut out: Vec<String> = Vec::with_capacity(source.len() + added.len() + 2);
    out.extend(source[..=range.start].iter().cloned());
    let mut first_nested = None;
    for (i, line) in source.iter().enumerate().take(range.end - 1).skip(range.start + 1) {
        if !own.contains(&i) {
            first_nested.get_or_insert(out.len());
            out.push(line.clone());
            continue;
        }
        let name = lines::name(line);
        if drop(line) || name == "DTSTAMP" || name == "LAST-MODIFIED" {
            continue;
        }
        out.push(line.clone());
    }
    let mut new: Vec<String> = added.to_vec();
    new.push(format!("DTSTAMP:{stamp}"));
    new.push(format!("LAST-MODIFIED:{stamp}"));
    let at = first_nested.unwrap_or(out.len());
    out.splice(at..at, new);
    out.extend(source[range.end - 1..].iter().cloned());
    Some(lines::fold(&out))
}

/// The text with `needs` as its needs (each made plain, in order), every
/// other line kept; the text as it is when they are already these.
pub fn with_needs(text: &str, needs: &[Need], now: &jiff::Timestamp) -> Option<String> {
    let wanted: Vec<Need> = needs.iter().filter_map(Need::cleaned).collect();
    if needs_in(text) == wanted {
        return Some(text.to_string());
    }
    rewritten(text, |l| lines::name(l) == RESOURCES, &wanted.iter().map(Need::line).collect::<Vec<_>>(), now)
}

/// The text marked as a task that gathers, or no longer.
pub fn with_gathers(text: &str, on: bool, now: &jiff::Timestamp) -> Option<String> {
    if gathers_in(text) == on {
        return Some(text.to_string());
    }
    let added = if on { vec![crate::tasks::concept_line(GATHERS_CONCEPT)] } else { Vec::new() };
    rewritten(text, |l| lines::name(l) == "CONCEPT" && lines::value(l).trim() == GATHERS_CONCEPT, &added, now)
}

// ---------------------------------------------------------------- an event's needs

/// An event's needs as shown: the person's own file's when it holds some
/// (an event that may not be written), else the event's own lines.
pub fn event_needs(uid: &str, text: &str, own: &crate::own_time::OwnTime) -> Vec<Need> {
    match own.events.get(uid).filter(|o| !o.needs.is_empty()) {
        Some(mine) => mine.needs.iter().filter_map(|n| parse(n)).collect(),
        None => needs_in(text),
    }
}

/// An event's needs set (`needs`; none empties them) at their `home`
/// (`event_categories::home`, the same door as its categories): in the
/// event through its one writer (`vdir::write_item`, which refuses a meeting
/// with others), the person's own for it taken out; or in the person's own
/// file, the event's file never touched. Whether anything changed.
pub fn set_event_needs(path: &std::path::Path, home: crate::event_categories::Home, own_path: &std::path::Path, needs: &[Need], now: &jiff::Timestamp) -> Result<bool, String> {
    use crate::own_time::Own;
    let text = crate::files::read_to_string(path).map_err(|e| e.to_string())?;
    let uid = crate::meeting_lines::uid_of(&text);
    if uid.is_empty() {
        return Err("This event's file does not read.".into());
    }
    let wanted: Vec<Need> = needs.iter().filter_map(Need::cleaned).collect();
    let kept = |own: Own| if own == Own::default() { None } else { Some(own) };
    // Your own file changed on its entry as it holds it under its lock (`own_time::update`,
    // review 39 R39-2); checked before the event's file is written (R39-3).
    match home {
        crate::event_categories::Home::Event => {
            let clears = crate::own_time::load(own_path).events.get(&uid).is_some_and(|m| !m.needs.is_empty());
            if clears {
                crate::own_time::writable(own_path)?;
            }
            let new = with_needs(&text, &wanted, now).ok_or("This event's file does not read.")?;
            let written = new != text;
            if written {
                crate::vdir::write_item(path, &new)?;
            }
            let cleared = clears && crate::own_time::update(own_path, &uid, |m| m.and_then(|m| kept(Own { needs: Vec::new(), ..m.clone() })))?.1;
            Ok(written || cleared)
        }
        crate::event_categories::Home::OwnFile => crate::own_time::update(own_path, &uid, |mine| kept(Own { needs: wanted.iter().map(Need::text).collect(), ..mine.cloned().unwrap_or_default() })).map(|(_, written)| written),
    }
}

// ---------------------------------------------------------------- the set of a task that gathers

/// The relation of a plain tie from a task that gathers to one more thing
/// it gathers for (a second meal: a task is « Avant » one appointment).
pub const GATHERS_REL: &str = "tag:aurelienpierre.com,2026:sioul/rel/gathers";

/// What a task that gathers is before: its appointment, the things tied to
/// it as gathered for (`GATHERS_REL`), and the tasks that wait for it; by
/// address, each once.
pub fn set_of(task: &crate::tasks::Task, tasks: &[crate::tasks::Task]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |uri: String| {
        if !out.contains(&uri) {
            out.push(uri);
        }
    };
    if let Some(uid) = crate::pairs::appointment_of(task) {
        push(crate::links::event_uri(&uid));
    }
    for link in task.links.iter().filter(|l| l.rel == GATHERS_REL) {
        let uri = link.uri.trim();
        let id = crate::links::id_of(uri);
        if uri.starts_with("sioul:task/") {
            push(crate::links::task_uri(&id));
        } else if uri.starts_with("sioul:event/") || uri.starts_with("uid:") {
            push(crate::links::event_uri(&id));
        }
    }
    for uid in crate::tasks::frees_of(tasks, &task.uid) {
        push(crate::links::task_uri(&uid));
    }
    out
}

/// The sources of a task that gathers: what its set needs, then its own
/// needs; `event` gives an event's title, start and needs by UID (None: not
/// here, or kept from whoever asks), the same for `task` beside `tasks`.
/// Those left out are counted.
pub fn sources_of(task: &crate::tasks::Task, tasks: &[crate::tasks::Task], event: impl Fn(&str) -> Option<Source>, allowed: impl Fn(&str) -> bool) -> (Vec<Source>, usize) {
    let mut out = Vec::new();
    let mut left = 0;
    for uri in set_of(task, tasks) {
        if !allowed(&uri) {
            left += 1;
            continue;
        }
        let id = crate::links::id_of(&uri);
        let found = if uri.starts_with("sioul:event/") {
            event(&id)
        } else {
            tasks.iter().find(|t| t.uid == id).map(|t| Source { uri: uri.clone(), title: t.title.clone(), when: 0, needs: t.supplies_needed.clone() })
        };
        if let Some(source) = found.filter(|s| !s.needs.is_empty()) {
            out.push(source);
        }
    }
    if !task.supplies_needed.is_empty() {
        out.push(Source { uri: crate::links::task_uri(&task.uid), title: task.title.clone(), when: 0, needs: task.supplies_needed.clone() });
    }
    (out, left)
}

// ---------------------------------------------------------------- « Préparer ce qu'il faut »

/// What the sheet « Préparer ce qu'il faut » makes (B5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prepare {
    /// « Les courses »: a task that gathers, before the things chosen.
    Shopping,
    /// « La liste à emporter »: a plain checklist in a task before the first thing.
    Bring,
}

impl Prepare {
    pub fn parse(word: &str) -> Option<Prepare> {
        match word.trim() {
            "shopping" => Some(Prepare::Shopping),
            "bring" => Some(Prepare::Bring),
            _ => None,
        }
    }
}

/// Where a person's name goes in a group's words (`group`, the language's
/// `supplies-group`: « Noé : » with a narrow no-break space in French, "Noé:"
/// in English; review 26 R26-12).
pub const WHO: &str = "\u{1}";

/// A group's words for `who`, from the language's `group` (`WHO` for the name).
pub fn group_words(group: &str, who: &str) -> String {
    if group.contains(WHO) { group.replace(WHO, who) } else { format!("{who}:") }
}

/// The list to bring's notes (B5, design §4.6): one group per person who
/// said they have something, their name as the line gives it (else their
/// address), then « À trouver : » for what nobody holds yet; each item a
/// need's words. Ticks of a list made before are the person's: never written here.
pub fn bring_notes(lines: &[Line], to_find: &str, group: &str) -> String {
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    let mut find: Vec<String> = Vec::new();
    for line in lines {
        let item = |q: Option<Qty>| Need { name: line.name.clone(), quantity: q, unit: if q.is_some() { line.unit.clone() } else { String::new() } }.text();
        let holders: Vec<&HeldShown> = line.held.iter().filter(|h| h.quantity.is_some_and(|q| !q.is_zero())).collect();
        for h in &holders {
            let who = group_words(group, if h.who.trim().is_empty() { &h.by } else { h.who.trim() });
            let shown = item(h.quantity.map(|q| line.needed.map_or(q, |n| q.min(n))));
            match groups.iter_mut().find(|(w, _)| *w == who) {
                Some((_, items)) => items.push(shown),
                None => groups.push((who, vec![shown])),
            }
        }
        if holders.is_empty() || line.missing.is_some_and(|m| !m.is_zero()) {
            find.push(item(line.missing.filter(|m| !m.is_zero()).or(line.needed)));
        }
    }
    let mut out: Vec<String> = Vec::new();
    for (who, items) in groups {
        out.push(who);
        out.extend(items.iter().map(|i| format!("- [ ] {i}")));
        out.push(String::new());
    }
    if !find.is_empty() {
        out.push(to_find.to_string());
        out.extend(find.iter().map(|i| format!("- [ ] {i}")));
    }
    out.join("\n").trim_end().to_string()
}

/// The task the sheet makes for `things` (the earlier first), not written:
/// its title from `title_of` and the first thing's title, before the first
/// event (« Avant »), tied to the others as gathering for them; « Les
/// courses » marked as gathering, « La liste à emporter » with its checklist
/// (`bring_notes`, from what the things need and `held`). None without a thing.
pub fn prepared(what: Prepare, things: &[Source], held: &[Held], title: &str, to_find: &str, group: &str) -> Option<crate::tasks::TaskEdit> {
    use crate::tasks::{Link, TaskEdit};
    let mut ordered: Vec<&Source> = things.iter().collect();
    ordered.sort_by_key(|s| (s.when == 0, s.when));
    let first = ordered.first()?;
    let mut links: Vec<Link> = Vec::new();
    let mut before = false;
    for thing in &ordered {
        let rel = if !before && thing.uri.starts_with("sioul:event/") {
            before = true;
            crate::pairs::APPOINTMENT
        } else {
            GATHERS_REL
        };
        links.push(Link { uri: thing.uri.clone(), label: String::new(), rel: rel.to_string() });
    }
    let mut edit = TaskEdit { title: format!("{title}{}", first.title.trim()), links, ..TaskEdit::default() };
    match what {
        Prepare::Shopping => edit.gathers = true,
        Prepare::Bring => {
            edit.notes = bring_notes(&sum(things, held), to_find, group);
            edit.brings = true;
        }
    }
    Some(edit)
}

// ---------------------------------------------------------------- the list to bring follows (rules phase 21)

/// What a thing needs, as a rule compares it the next time it looks (the
/// memo of « its needs change »): their words in order, one a line; "" for none.
pub fn needs_words(needs: &[Need]) -> String {
    needs.iter().map(Need::text).collect::<Vec<_>>().join("\n")
}

/// What people said they have, as a rule compares it the next time it
/// looks (the memo of « what people have changes »): each word's person,
/// thing, quantity, unit and part bought, sorted, one a line; never when it
/// was said, so that the same word said again changes nothing; "" for none.
pub fn held_words(held: &[Held]) -> String {
    let mut said: Vec<String> = held.iter().map(|h| format!("{}\t{}\t{}\t{}\t{}", h.by, key(&h.name), h.quantity.map(|q| q.text()).unwrap_or_default(), h.unit, h.bought.text())).collect();
    said.sort();
    said.join("\n")
}

/// The line that names the group `item` is in: the first line above it with
/// words (a group's name may stand a blank line above its first item).
fn header_of(lines: &[&str], item: &crate::checklist::Item) -> Option<usize> {
    (0..item.line).rev().find(|&i| !lines[i].trim().is_empty())
}

/// A group's name as two lists compare it (`key`, its colon left out).
fn group_key(name: &str) -> String {
    key(name.trim().trim_end_matches([':', ' ', '\u{a0}', '\u{202f}']))
}

/// Whether two items name the same thing: their names as the sum compares
/// them, in units of the same kind (« 250 g » and « 1 kg » alike, « 6 » and
/// « 8 » alike); words that are no need compared whole.
fn same_thing(a: &str, b: &str) -> bool {
    match (parse(a), parse(b)) {
        (Some(x), Some(y)) => key(&x.name) == key(&y.name) && unit_of(&x.unit).map(|(d, _)| d) == unit_of(&y.unit).map(|(d, _)| d),
        _ => key(a) == key(b),
    }
}

/// The name of the group « À trouver : » the list already holds, in any of
/// `words` (each language's: two people's Sioul in two languages keep one
/// group); its line as written. None when the list holds none.
pub fn to_find_in(notes: &str, words: &[String]) -> Option<String> {
    let lines: Vec<&str> = notes.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    let keys: Vec<String> = words.iter().map(|w| group_key(w)).filter(|k| !k.is_empty()).collect();
    let item = crate::checklist::items(notes).into_iter().find(|i| keys.contains(&group_key(&i.group)))?;
    header_of(&lines, &item).map(|h| lines[h].trim().to_string())
}

/// The list to bring's notes kept up (design §4.6, preset
/// `bring-list-follows`): each item of `fresh` (what `bring_notes` writes
/// now) is looked for in `notes` by its group and its thing (`same_thing`).
/// Found and not ticked yet, it takes its new words (a quantity changed);
/// found and ticked, it is never touched; not found, it is added at the end
/// of its group, or with its group's line in a group of its own, before
/// « À trouver : » (`to_find`) when the list has it, else at the end.
/// Nothing is ever taken out, nor moved; the rest of the notes stays as it
/// is. The same notes and the same `fresh` give the same text on every
/// device. None when nothing changes.
pub fn followed(notes: &str, fresh: &str, to_find: &str) -> Option<String> {
    use crate::checklist::Mark;
    let lines: Vec<&str> = notes.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    let fresh_lines: Vec<&str> = fresh.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    let old = crate::checklist::items(notes);
    let new = crate::checklist::items(fresh);
    let mut used = vec![false; old.len()];
    let mut replaced: std::collections::BTreeMap<usize, String> = std::collections::BTreeMap::new();
    // Items added to a group the notes have, by the line they go before.
    let mut inserted: std::collections::BTreeMap<usize, Vec<String>> = std::collections::BTreeMap::new();
    // Groups the notes do not have yet: their line, then their items, in the order first met.
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for item in &new {
        let group = group_key(&item.group);
        let found = old.iter().enumerate().find(|(i, o)| !used[*i] && group_key(&o.group) == group && same_thing(&o.text, &item.text)).map(|(i, _)| i);
        if let Some(at) = found {
            used[at] = true;
            let o = &old[at];
            if o.mark == Mark::Open && o.text != item.text {
                let line = lines[o.line].trim_end();
                if let Some(prefix) = line.strip_suffix(o.text.as_str()) {
                    replaced.insert(o.line, format!("{prefix}{}", item.text));
                }
            }
            continue;
        }
        let entry = format!("- [ ] {}", item.text);
        // The group's last item in the notes, and the lines indented under it.
        if let Some(last) = old.iter().rfind(|o| group_key(&o.group) == group) {
            let mut end = last.line + 1;
            while end < lines.len() && lines[end].starts_with([' ', '\t']) && !lines[end].trim().is_empty() {
                end += 1;
            }
            inserted.entry(end).or_default().push(entry);
            continue;
        }
        // The group's line as `fresh` writes it (the language's words, `supplies-group`): `bring_notes` always
        // writes one; a `fresh` with none gives the group's name alone, never a colon of another language (R27-11).
        let name = if item.group.is_empty() { String::new() } else { header_of(&fresh_lines, item).map_or_else(|| item.group.clone(), |h| fresh_lines[h].trim().to_string()) };
        match groups.iter_mut().find(|(n, _)| group_key(n) == group) {
            Some((_, items)) => items.push(entry),
            None => groups.push((name, vec![entry])),
        }
    }
    if replaced.is_empty() && inserted.is_empty() && groups.is_empty() {
        return None;
    }
    // New groups go before « À trouver : » when the notes have it, else at the end.
    let find_key = group_key(to_find);
    let before = old.iter().find(|o| group_key(&o.group) == find_key && !find_key.is_empty()).and_then(|o| header_of(&lines, o));
    let mut blocks: Vec<String> = Vec::new();
    for (name, items) in &groups {
        if !name.is_empty() {
            blocks.push(name.clone());
        }
        blocks.extend(items.iter().cloned());
        blocks.push(String::new());
    }
    let mut out: Vec<String> = Vec::with_capacity(lines.len() + blocks.len() + 4);
    for (i, line) in lines.iter().enumerate() {
        if before == Some(i) {
            out.extend(blocks.iter().cloned());
        }
        if let Some(added) = inserted.get(&i) {
            out.extend(added.iter().cloned());
        }
        out.push(replaced.get(&i).cloned().unwrap_or_else(|| (*line).to_string()));
    }
    if let Some(added) = inserted.get(&lines.len()) {
        out.extend(added.iter().cloned());
    }
    if before.is_none() && !blocks.is_empty() {
        while out.last().is_some_and(|l| l.trim().is_empty()) {
            out.pop();
        }
        if !out.is_empty() {
            out.push(String::new());
        }
        blocks.pop();
        out.extend(blocks);
    }
    let text = out.join("\n");
    (text != notes).then_some(text)
}

// ---------------------------------------------------------------- what people have

/// What one person has of one thing, said in a task that gathers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Held {
    /// The person, by a mail address, lowercase, without "mailto:".
    pub by: String,
    /// Their name as the line gives it (`CN`); "" for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub who: String,
    /// The thing, by its name as the need says it.
    pub name: String,
    /// What they hold of it in all; None: unsaid again.
    #[serde(default)]
    pub quantity: Option<Qty>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// The part of it bought for this.
    #[serde(default)]
    pub bought: Qty,
    /// When it was said, `YYYYMMDDTHHMMSSZ`.
    #[serde(default)]
    pub since: String,
}

impl Held {
    /// Its line: `X-SIOUL-HAS;CN=…;X-SIOUL-OF=…;X-SIOUL-QTY=…;X-SIOUL-UNIT=…;X-SIOUL-BOUGHT=…;SINCE=…:mailto:…`.
    pub fn line(&self) -> String {
        let mut out = String::from(HAS);
        if !self.who.trim().is_empty() {
            out.push_str(&format!(";CN={}", lines::param_value(self.who.trim())));
        }
        out.push_str(&format!(";X-SIOUL-OF={}", lines::param_value(&self.name)));
        if let Some(q) = self.quantity {
            out.push_str(&format!(";X-SIOUL-QTY={}", q.text()));
            if !self.unit.is_empty() {
                out.push_str(&format!(";X-SIOUL-UNIT={}", lines::param_value(&self.unit)));
            }
        }
        if !self.bought.is_zero() {
            out.push_str(&format!(";X-SIOUL-BOUGHT={}", self.bought.text()));
        }
        if !self.since.is_empty() {
            out.push_str(&format!(";SINCE={}", self.since));
        }
        out.push_str(&format!(":mailto:{}", self.by));
        out
    }

    /// Whether it is the same person's word on the same thing as `other`.
    pub fn same(&self, other: &Held) -> bool {
        self.by == other.by && key(&self.name) == key(&other.name)
    }
}

/// A `X-SIOUL-HAS` line read; None when it names no person or no thing.
pub fn held_of(line: &str) -> Option<Held> {
    let by = crate::supplies::owner_of(lines::value(line));
    let name = lines::param(line, "X-SIOUL-OF").map(|n| n.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_string()).unwrap_or_default();
    if by.is_empty() || !by.contains('@') || name.is_empty() {
        return None;
    }
    let unit = lines::param(line, "X-SIOUL-UNIT").map(|u| u.trim().to_lowercase()).filter(|u| unit_of(u).is_some()).unwrap_or_default();
    let quantity = lines::param(line, "X-SIOUL-QTY").and_then(|q| Qty::parse(&q)).filter(|q| *q >= Qty::ZERO);
    let bought = lines::param(line, "X-SIOUL-BOUGHT").and_then(|q| Qty::parse(&q)).filter(|q| *q >= Qty::ZERO).unwrap_or_default();
    let since = lines::param(line, "SINCE").map(|s| s.trim().to_string()).filter(|s| s.len() == 16 && s.ends_with('Z')).unwrap_or_default();
    let who = lines::param(line, "CN").unwrap_or_default().chars().filter(|c| !c.is_control()).collect();
    Some(Held { by, who, name, unit: if quantity.is_some() { unit } else { String::new() }, quantity, bought, since })
}

/// What people have, as a task's text says it: one line per person and
/// thing, the latest word of each when a file holds two.
pub fn held_in(text: &str) -> Vec<Held> {
    let mut out: Vec<Held> = Vec::new();
    for held in own_lines_of(text).iter().filter(|l| lines::name(l) == HAS).filter_map(|l| held_of(l)) {
        match out.iter_mut().find(|h| h.same(&held)) {
            Some(was) if held.since > was.since => *was = held,
            Some(_) => {}
            None => out.push(held),
        }
    }
    out
}

/// The task's text with `said` as these people's words: each replaces that
/// person's line on that thing, stamped `now` when it says no time; every
/// other line kept.
pub fn with_held(text: &str, said: &[Held], now: &jiff::Timestamp) -> Option<String> {
    let stamp = now.strftime("%Y%m%dT%H%M%SZ").to_string();
    let said: Vec<Held> = said.iter().map(|h| Held { by: crate::supplies::owner_of(&h.by), since: if h.since.is_empty() { stamp.clone() } else { h.since.clone() }, ..h.clone() }).collect();
    let replaced = |line: &str| lines::name(line) == HAS && held_of(line).is_some_and(|h| said.iter().any(|s| s.same(&h)));
    rewritten(text, replaced, &said.iter().map(Held::line).collect::<Vec<_>>(), now)
}

// ---------------------------------------------------------------- the sum

/// A thing that needs, for the sum: an event or a task, by its address.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Source {
    /// `sioul:event/<uid>` or `sioul:task/<uid>`.
    pub uri: String,
    pub title: String,
    /// When it is (its start), Unix seconds; 0 when unsaid: the earlier is served first.
    pub when: i64,
    pub needs: Vec<Need>,
}

/// One person's word on a line, in the line's unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HeldShown {
    pub by: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub who: String,
    pub quantity: Option<Qty>,
    pub bought: Qty,
    pub since: String,
}

/// One line of the sum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    pub name: String,
    /// The unit it is said in; "" for a count or no quantity.
    pub unit: String,
    /// What is needed in all; None when no need of it says a quantity.
    pub needed: Option<Qty>,
    /// What each person said they have.
    pub held: Vec<HeldShown>,
    /// Needed less everything held, never under zero; None without a quantity needed.
    pub missing: Option<Qty>,
    /// A line with no quantity that nobody holds yet.
    pub missing_unsaid: bool,
    /// The things that need it, by address, the earlier first.
    #[serde(rename = "for")]
    pub sources: Vec<String>,
}

/// How needs of one name are grouped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    Converts(Dim),
    /// A count, or a unit that does not convert.
    Count,
    Unsaid,
}

fn group_of(need: &Need) -> Group {
    match (need.quantity, unit_of(&need.unit)) {
        (None, _) => Group::Unsaid,
        (Some(_), Some((dim, _))) => Group::Converts(dim),
        (Some(_), None) => Group::Count,
    }
}

/// A quantity in a unit, in the dimension's smallest (mg, ml); itself for a count.
fn in_smallest(quantity: Qty, unit: &str) -> Qty {
    unit_of(unit).map_or(quantity, |(_, factor)| quantity.times(factor))
}

/// A quantity in the dimension's smallest, said in `unit`.
fn from_smallest(quantity: Qty, unit: &str) -> Qty {
    unit_of(unit).map_or(quantity, |(_, factor)| quantity.divided(factor))
}

/// The unit a total is said in: the largest of those used in which it is 1 or more; else the smallest used.
fn unit_for(total: Qty, used: &[String]) -> String {
    let mut units: Vec<&String> = used.iter().collect();
    units.sort_by_key(|u| std::cmp::Reverse(unit_of(u).map_or(0, |(_, f)| f)));
    units.dedup();
    units.iter().find(|u| from_smallest(total, u) >= Qty::whole(1)).or(units.last()).map(|u| (*u).clone()).unwrap_or_default()
}

/// One group being summed.
struct Gathered {
    key: String,
    group: Group,
    name: String,
    units: Vec<String>,
    total: Qty,
    said: bool,
    sources: Vec<String>,
}

/// Sources ordered as they are served: the earlier first, those with no time last.
fn served(sources: &[Source]) -> Vec<&Source> {
    let mut ordered: Vec<&Source> = sources.iter().collect();
    ordered.sort_by_key(|s| (s.when == 0, s.when));
    ordered
}

/// The sum of `sources`' needs, with what people have (`held`): one line per
/// name and convertible unit, in the order first needed (the earlier source
/// first). Nothing stored: computed for each reading.
pub fn sum(sources: &[Source], held: &[Held]) -> Vec<Line> {
    let mut groups: Vec<Gathered> = Vec::new();
    for source in served(sources) {
        for need in &source.needs {
            let (k, group) = (key(&need.name), group_of(need));
            let at = match groups.iter().position(|g| g.key == k && g.group == group) {
                Some(at) => at,
                None => {
                    groups.push(Gathered { key: k, group, name: need.name.clone(), units: Vec::new(), total: Qty::ZERO, said: false, sources: Vec::new() });
                    groups.len() - 1
                }
            };
            let g = &mut groups[at];
            if let Some(q) = need.quantity {
                g.total = g.total + in_smallest(q, &need.unit);
                g.said = true;
                if !need.unit.is_empty() && !g.units.contains(&need.unit) {
                    g.units.push(need.unit.clone());
                }
            }
            if !g.sources.contains(&source.uri) {
                g.sources.push(source.uri.clone());
            }
        }
    }
    let mut out = Vec::new();
    for g in groups {
        let converts = matches!(g.group, Group::Converts(_));
        let unit = if converts { unit_for(g.total, &g.units) } else { g.units.first().cloned().unwrap_or_default() };
        // What people have of it: the same name, in a unit that converts to this one, or with no unit.
        let mut shown: Vec<HeldShown> = Vec::new();
        let mut held_total = Qty::ZERO;
        for h in held.iter().filter(|h| key(&h.name) == g.key) {
            let fits = match (g.group, unit_of(&h.unit)) {
                (Group::Converts(dim), Some((d, _))) => dim == d,
                (Group::Converts(_), None) | (_, Some(_)) => false,
                (_, None) => true,
            };
            if !fits {
                continue;
            }
            let as_line = |q: Qty| if converts { from_smallest(in_smallest(q, &h.unit), &unit) } else { q };
            let quantity = h.quantity.map(as_line);
            held_total = held_total + quantity.unwrap_or_default();
            shown.push(HeldShown { by: h.by.clone(), who: h.who.clone(), quantity, bought: as_line(h.bought), since: h.since.clone() });
        }
        let needed = g.said.then(|| if converts { from_smallest(g.total, &unit) } else { g.total });
        let missing = needed.map(|n| if n > held_total { n - held_total } else { Qty::ZERO });
        let missing_unsaid = needed.is_none() && !shown.iter().any(|h| h.quantity.is_some_and(|q| !q.is_zero()));
        out.push(Line { name: g.name, unit, needed, held: shown, missing, missing_unsaid, sources: g.sources });
    }
    out
}

fn same_group(line: &Line, need: &Need) -> bool {
    match (unit_of(&line.unit), unit_of(&need.unit)) {
        (Some((a, _)), Some((b, _))) => a == b,
        (None, None) => line.needed.is_some() == need.quantity.is_some(),
        _ => false,
    }
}

/// How many of each source's own needs are still missing, the earlier
/// source served first from what is held (« il manque 4 »).
pub fn missing_by_source(sources: &[Source], held: &[Held]) -> Vec<(String, usize)> {
    let lines = sum(sources, held);
    let mut left: Vec<Qty> = lines.iter().map(|l| l.held.iter().filter_map(|h| h.quantity).sum()).collect();
    let mut out = Vec::new();
    for source in served(sources) {
        let mut missing = 0;
        for need in &source.needs {
            let Some(at) = lines.iter().position(|l| key(&l.name) == key(&need.name) && l.sources.contains(&source.uri) && same_group(l, need)) else { continue };
            match need.quantity {
                Some(q) => {
                    let wanted = if unit_of(&need.unit).is_some() { from_smallest(in_smallest(q, &need.unit), &lines[at].unit) } else { q };
                    if left[at] >= wanted {
                        left[at] = left[at] - wanted;
                    } else {
                        left[at] = Qty::ZERO;
                        missing += 1;
                    }
                }
                None => missing += usize::from(lines[at].missing_unsaid),
            }
        }
        out.push((source.uri.clone(), missing));
    }
    out
}

/// A line ticked by `by` (« I got the rest »): their word grows by what is
/// missing, counted as bought; a line with no quantity, by one. None when
/// nothing is missing.
pub fn ticked(line: &Line, by: &str, who: &str, since: &str) -> Option<Held> {
    let by = crate::supplies::owner_of(by);
    let missing = line.missing.filter(|m| !m.is_zero());
    if missing.is_none() && !line.missing_unsaid {
        return None;
    }
    let mine = line.held.iter().find(|h| h.by == by);
    let had = mine.and_then(|h| h.quantity).unwrap_or_default();
    let bought = mine.map(|h| h.bought).unwrap_or_default();
    let added = missing.unwrap_or(Qty::whole(1));
    Some(Held { by, who: who.to_string(), name: line.name.clone(), quantity: Some(had + added), unit: line.unit.clone(), bought: bought + added, since: since.to_string() })
}

/// A tick taken back: what was counted as bought taken out of the word again.
pub fn unticked(line: &Line, by: &str, since: &str) -> Option<Held> {
    let by = crate::supplies::owner_of(by);
    let mine = line.held.iter().find(|h| h.by == by && !h.bought.is_zero())?;
    let quantity = mine.quantity.map(|q| if q > mine.bought { q - mine.bought } else { Qty::ZERO });
    Some(Held { by, who: mine.who.clone(), name: line.name.clone(), quantity, unit: line.unit.clone(), bought: Qty::ZERO, since: since.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: i64) -> Option<Qty> {
        Some(Qty::whole(n))
    }

    #[test]
    fn a_need_reads_and_writes_back() {
        assert_eq!(parse("250 g Beurre doux"), Some(Need { name: "Beurre doux".into(), quantity: q(250), unit: "g".into() }));
        assert_eq!(parse("250g beurre"), Some(Need { name: "beurre".into(), quantity: q(250), unit: "g".into() }));
        assert_eq!(parse("6 Œufs"), Some(Need { name: "Œufs".into(), quantity: q(6), unit: String::new() }));
        assert_eq!(parse("Champagne"), Some(Need { name: "Champagne".into(), quantity: None, unit: String::new() }));
        assert_eq!(parse("1,5 L lait").unwrap().text(), "1.5 l lait");
        assert_eq!(parse("1 boîte de tomates").unwrap(), Need { name: "boîte de tomates".into(), quantity: q(1), unit: String::new() });
        assert_eq!(parse("250"), None, "a number alone has no name");
        assert_eq!(parse("250 g"), Some(Need { name: "g".into(), quantity: q(250), unit: String::new() }), "a word after the number is a name");
        assert_eq!(parse("  "), None);
        for text in ["250 g Beurre doux", "6 Œufs", "Champagne", "2 l eau, gazeuse"] {
            let need = parse(text).unwrap();
            let line = need.line();
            assert_eq!(of_value(lines::value(&line)), vec![need.clone()], "{line}");
        }
    }

    /// A need reads from its fields or from its words as typed.
    #[test]
    fn a_need_reads_from_its_words_or_its_fields() {
        let both: Vec<Need> = serde_json::from_str(r#"["250 g beurre", {"name": "Œufs", "quantity": 6}, {"name": "Champagne"}]"#).unwrap();
        assert_eq!(both.iter().map(Need::text).collect::<Vec<_>>(), ["250 g beurre", "6 Œufs", "Champagne"]);
        assert!(serde_json::from_str::<Vec<Need>>(r#"["  "]"#).is_err(), "no name");
    }

    /// Another program's comma list is several needs; a crafted name stays one line.
    #[test]
    fn another_program_s_list_and_crafted_names() {
        let needs = of_value("Lait,6 Œufs, 200 g farine");
        assert_eq!(needs.iter().map(Need::text).collect::<Vec<_>>(), ["Lait", "6 Œufs", "200 g farine"]);
        let crafted = Need { name: "a;b:c,d\r\nEND:VTODO\u{7}".into(), quantity: q(1), unit: String::new() }.cleaned().unwrap();
        let line = crafted.line();
        assert_eq!(lines::unfold(&lines::fold(std::slice::from_ref(&line))).len(), 1, "{line}");
        assert_eq!(of_value(lines::value(&line)), vec![crafted.clone()]);
        assert!(!crafted.name.contains('\n') && !crafted.name.contains('\u{7}'));
        assert_eq!(Need { name: "tomates".into(), quantity: q(1), unit: "boîte".into() }.cleaned().unwrap(), Need { name: "boîte tomates".into(), quantity: q(1), unit: String::new() }, "a unit Sioul does not know is part of the name");
    }

    fn task(extra: &[&str]) -> String {
        let mut all = vec!["BEGIN:VCALENDAR".to_string(), "BEGIN:VTODO".into(), "UID:t".into(), "SUMMARY:Courses".into()];
        all.extend(extra.iter().map(|l| (*l).to_string()));
        all.extend(["BEGIN:VALARM".into(), "ACTION:DISPLAY".into(), "TRIGGER:-PT5M".into(), "END:VALARM".into(), "END:VTODO".into(), "END:VCALENDAR".into()]);
        lines::fold(&all)
    }

    #[test]
    fn needs_gathering_and_words_are_written_in_the_task_alone() {
        let now = jiff::Timestamp::from_second(1_800_000_000).unwrap();
        let text = task(&["RESOURCES:Sel"]);
        let needs = vec![parse("250 g Beurre").unwrap(), parse("6 Œufs").unwrap()];
        let written = with_needs(&text, &needs, &now).unwrap();
        assert_eq!(needs_in(&written), needs);
        assert!(!written.contains("RESOURCES:Sel"), "{written}");
        assert!(written.contains("TRIGGER:-PT5M") && written.contains("LAST-MODIFIED:"), "{written}");
        let unfolded = lines::unfold(&written);
        let alarm = unfolded.iter().position(|l| l == "BEGIN:VALARM").unwrap();
        assert!(unfolded.iter().position(|l| l.starts_with("RESOURCES:")).unwrap() < alarm, "in the task, never its alarm");
        assert_eq!(with_needs(&written, &needs, &now).unwrap(), written, "the same needs: nothing written");
        let gathering = with_gathers(&written, true, &now).unwrap();
        assert!(gathers_in(&gathering) && !gathers_in(&written));
        assert!(!gathers_in(&with_gathers(&gathering, false, &now).unwrap()));
        let camille = Held { by: "MAILTO:Camille@example.org".into(), name: "Beurre".into(), quantity: q(100), unit: "g".into(), ..Held::default() };
        let noe = Held { by: "noe@example.org".into(), who: "Noé".into(), name: "Œufs".into(), quantity: q(6), ..Held::default() };
        let said = with_held(&gathering, &[camille, noe], &now).unwrap();
        let read = held_in(&said);
        assert_eq!(read.len(), 2);
        assert_eq!((read[0].by.as_str(), read[0].since.as_str()), ("camille@example.org", "20270115T080000Z"));
        let again = with_held(&said, &[Held { quantity: q(250), since: "20270116T080000Z".into(), ..read[0].clone() }], &now).unwrap();
        let read = held_in(&again);
        assert_eq!((read.len(), read.iter().find(|h| h.by == "camille@example.org").unwrap().quantity), (2, q(250)), "a person's word replaced, the other's kept");
    }

    fn source(uri: &str, when: i64, needs: &[&str]) -> Source {
        Source { uri: uri.into(), title: uri.into(), when, needs: needs.iter().map(|n| parse(n).unwrap()).collect() }
    }

    #[test]
    fn the_sum_adds_what_converts_and_keeps_the_rest_apart() {
        let sources = [
            source("sioul:event/b", 200, &["200 g Beurre doux", "1 boîte de tomates", "Champagne"]),
            source("sioul:event/a", 100, &["250 g beurre DOUX", "0.5 kg Farine", "6 Œufs", "1 l lait"]),
            source("sioul:task/t", 0, &["300 g farine", "20 cl lait", "6 œufs", "2 Œuf", "50 ml Lait"]),
        ];
        let lines = sum(&sources, &[]);
        let said: Vec<(String, Option<String>, String)> = lines.iter().map(|l| (l.name.clone(), l.needed.map(Qty::text), l.unit.clone())).collect();
        let want = |n: &str, q: Option<&str>, u: &str| (n.to_string(), q.map(str::to_string), u.to_string());
        assert_eq!(
            said,
            [want("beurre DOUX", Some("450"), "g"), want("Farine", Some("800"), "g"), want("Œufs", Some("12"), ""), want("lait", Some("1.25"), "l"), want("boîte de tomates", Some("1"), ""), want("Champagne", None, ""), want("Œuf", Some("2"), "")],
            "{lines:#?}"
        );
        assert_eq!(lines[0].sources, ["sioul:event/a", "sioul:event/b"], "the earlier first");
        assert_eq!(lines[1].sources, ["sioul:event/a", "sioul:task/t"]);
        assert!(lines.iter().find(|l| l.name == "Champagne").unwrap().missing_unsaid);
    }

    #[test]
    fn what_people_have_makes_what_is_missing() {
        let sources = [source("sioul:event/a", 100, &["250 g beurre", "6 œufs"]), source("sioul:event/b", 200, &["200 g beurre", "Champagne"])];
        let held = [
            Held { by: "a@example.org".into(), name: "Beurre".into(), quantity: Some(Qty::parse("0.3").unwrap()), unit: "kg".into(), since: "20261222T100000Z".into(), ..Held::default() },
            Held { by: "b@example.org".into(), name: "ŒUFS".into(), quantity: q(8), since: "20261222T100000Z".into(), ..Held::default() },
            Held { by: "b@example.org".into(), name: "beurre".into(), quantity: q(1), unit: "l".into(), ..Held::default() },
        ];
        let lines = sum(&sources, &held);
        let beurre = &lines[0];
        assert_eq!((beurre.needed, beurre.missing, beurre.held.len()), (q(450), q(150), 1), "a unit that does not fit is not counted: {beurre:?}");
        assert_eq!(lines[1].missing, Some(Qty::ZERO), "more than needed: nothing missing, nothing hidden");
        assert_eq!(lines[1].held[0].quantity, q(8));
        assert_eq!(missing_by_source(&sources, &held), [("sioul:event/a".to_string(), 0), ("sioul:event/b".to_string(), 2)], "the earlier event served first");
        let tick = ticked(beurre, "mailto:A@example.org", "", "20261223T100000Z").unwrap();
        assert_eq!((tick.quantity, tick.bought, tick.unit.as_str()), (q(450), Qty::whole(150), "g"));
        let after = sum(&sources, &[tick, held[1].clone()]);
        assert_eq!(after[0].missing, Some(Qty::ZERO));
        let back = unticked(&after[0], "a@example.org", "20261223T110000Z").unwrap();
        assert_eq!((back.quantity, back.bought), (q(300), Qty::ZERO));
        assert!(ticked(&after[0], "a@example.org", "", "x").is_none(), "nothing missing: nothing to tick");
        let champagne = lines.iter().find(|l| l.name == "Champagne").unwrap();
        assert_eq!(ticked(champagne, "b@example.org", "", "s").unwrap().quantity, q(1));
    }

    /// An event's needs: in the event where it may be written; in the
    /// person's own file for a meeting with others, never the meeting;
    /// read over the event's own.
    #[test]
    fn an_event_s_needs_go_through_their_door() {
        crate::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-event-needs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let event = |uid: &str, extra: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20991020T100000Z\r\nDTSTART:20991029T130000Z\r\nDTEND:20991029T140000Z\r\nSUMMARY:Repas\r\n{extra}END:VEVENT\r\nEND:VCALENDAR\r\n");
        let (path, own_path) = (dir.join("meal.ics"), dir.join("own-time.toml"));
        std::fs::write(&path, event("meal", "")).unwrap();
        let now = jiff::Timestamp::from_second(4_000_000_000).unwrap();
        let needs = vec![parse("6 Œufs").unwrap(), parse("Champagne").unwrap()];
        assert!(set_event_needs(&path, crate::event_categories::Home::Event, &own_path, &needs, &now).unwrap());
        assert_eq!(needs_in(&std::fs::read_to_string(&path).unwrap()), needs);
        // A meeting with others: the person's own file, the meeting untouched.
        let meeting = event("meet", "ORGANIZER:mailto:boss@example.org\r\nATTENDEE:mailto:me@example.org\r\n");
        let meeting_path = dir.join("meet.ics");
        std::fs::write(&meeting_path, &meeting).unwrap();
        assert!(set_event_needs(&meeting_path, crate::event_categories::Home::OwnFile, &own_path, &needs, &now).unwrap());
        assert_eq!(std::fs::read_to_string(&meeting_path).unwrap(), meeting, "never written");
        let own = crate::own_time::load(&own_path);
        assert_eq!(event_needs("meet", &meeting, &own), needs, "read from the person's own file");
        assert_eq!(own.events["meet"].needs, ["6 Œufs", "Champagne"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The set of a task that gathers: its appointment, what it is tied to as
    /// gathering for, the tasks that wait for it; its own needs last.
    #[test]
    fn a_gathering_task_s_set_and_sources() {
        use crate::tasks::{Link, Relation, Task};
        let shop = Task {
            uid: "shop".into(),
            title: "Courses".into(),
            gathers: true,
            links: vec![Link { uri: "sioul:event/meal-1".into(), label: String::new(), rel: crate::pairs::APPOINTMENT.into() }, Link { uri: "uid:meal-2".into(), label: String::new(), rel: GATHERS_REL.into() }],
            supplies_needed: vec![parse("Sacs-poubelle").unwrap()],
            ..Task::default()
        };
        let cook = Task { uid: "cook".into(), title: "Cuisiner".into(), relations: vec![Relation { uid: "shop".into(), kind: "DEPENDS-ON".into(), ..Relation::default() }], supplies_needed: vec![parse("1 l lait").unwrap()], ..Task::default() };
        let tasks = vec![shop.clone(), cook];
        assert_eq!(set_of(&shop, &tasks), ["sioul:event/meal-1", "sioul:event/meal-2", "sioul:task/cook"]);
        let event = |uid: &str| Some(Source { uri: crate::links::event_uri(uid), title: uid.into(), when: if uid == "meal-1" { 200 } else { 100 }, needs: vec![parse("6 œufs").unwrap()] });
        let (sources, left) = sources_of(&shop, &tasks, event, |uri| uri != "sioul:event/meal-2");
        assert_eq!(left, 1, "one kept from whoever asks: counted, never named");
        assert_eq!(sources.iter().map(|s| s.uri.as_str()).collect::<Vec<_>>(), ["sioul:event/meal-1", "sioul:task/cook", "sioul:task/shop"]);
        let lines = sum(&sources, &[]);
        assert_eq!(lines.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["œufs", "lait", "Sacs-poubelle"]);
    }

    /// « Préparer ce qu'il faut »: the shopping before the first meal, tied to
    /// the second as gathering for it; the list to bring, a group per person
    /// who has something and « À trouver : » for the rest.
    #[test]
    fn the_sheet_makes_the_shopping_or_the_list_to_bring() {
        let meals = [source("sioul:event/b", 200, &["200 g beurre", "Champagne"]), source("sioul:event/a", 100, &["250 g beurre", "6 œufs"])];
        let shop = prepared(Prepare::Shopping, &meals, &[], "Courses : ", "À trouver :", "\u{1}\u{202f}:").unwrap();
        assert_eq!(shop.title, "Courses : sioul:event/a");
        assert!(shop.gathers && shop.notes.is_empty());
        assert_eq!(shop.links.iter().map(|l| (l.uri.as_str(), l.rel.as_str())).collect::<Vec<_>>(), [("sioul:event/a", crate::pairs::APPOINTMENT), ("sioul:event/b", GATHERS_REL)]);
        let held = [Held { by: "noe@example.org".into(), who: "Noé".into(), name: "œufs".into(), quantity: q(6), ..Held::default() }, Held { by: "a@example.org".into(), name: "beurre".into(), quantity: q(300), unit: "g".into(), ..Held::default() }];
        let bring = prepared(Prepare::Bring, &meals[1..], &held, "À emporter : ", "À trouver :", "\u{1}\u{202f}:").unwrap();
        assert!(!bring.gathers && bring.brings && !shop.brings, "the list to bring is marked as one, the shopping is not");
        assert_eq!(bring.notes, "a@example.org\u{202f}:\n- [ ] 250 g beurre\n\nNoé\u{202f}:\n- [ ] 6 œufs", "{}", bring.notes);
        let none = prepared(Prepare::Bring, &meals, &[], "À emporter : ", "À trouver :", "\u{1}\u{202f}:").unwrap();
        assert!(none.notes.starts_with("À trouver :\n- [ ] 450 g beurre"), "{}", none.notes);
        let items = crate::checklist::items(&none.notes);
        assert_eq!(items.iter().map(|i| i.group.as_str()).collect::<Vec<_>>(), ["À trouver", "À trouver", "À trouver"], "one group the checklist reads");
        assert!(prepared(Prepare::Shopping, &[], &[], "x", "y", "z").is_none());
    }

    /// The list to bring follows (design §4.6, preset `bring-list-follows`):
    /// a quantity changed on a line not ticked is written anew, a ticked line
    /// is never touched, a new thing joins its group (or a group of its own,
    /// before « À trouver : »), nothing is taken out; the same notes and the
    /// same list give the same text, and nothing the second time.
    #[test]
    fn a_list_to_bring_follows_adds_and_updates_and_never_takes_out() {
        let to_find = "À trouver :";
        let notes = "Pour la sortie.\n\nCamille\u{a0}:\n- [x] 2 Gourdes\n- [ ] 250 g Beurre doux\n\nÀ trouver :\n- [ ] Champagne\n- [ ] 6 Œufs";
        let fresh = "Camille\u{a0}:\n- [ ] 3 Gourdes\n- [ ] 500 g Beurre doux\n- [ ] Pain\n\nNoé\u{a0}:\n- [ ] 6 Œufs\n\nÀ trouver :\n- [ ] Champagne\n- [ ] 1 l Lait";
        let after = followed(notes, fresh, to_find).unwrap();
        assert_eq!(
            after,
            "Pour la sortie.\n\nCamille\u{a0}:\n- [x] 2 Gourdes\n- [ ] 500 g Beurre doux\n- [ ] Pain\n\nNoé\u{a0}:\n- [ ] 6 Œufs\n\nÀ trouver :\n- [ ] Champagne\n- [ ] 6 Œufs\n- [ ] 1 l Lait"
        );
        assert_eq!(followed(&after, fresh, to_find), None, "nothing more to write: a second device writes nothing");
        // A kilogram is the same thing as grams; a line no longer needed stays.
        let kilo = followed(&after, "Camille\u{a0}:\n- [ ] 1 kg Beurre doux", to_find).unwrap();
        assert!(kilo.contains("- [ ] 1 kg Beurre doux\n- [ ] Pain") && kilo.contains("- [x] 2 Gourdes") && kilo.contains("Lait"), "{kilo}");
        // An empty list gets the groups as they are.
        assert_eq!(followed("", "Noé\u{a0}:\n- [ ] 6 Œufs", to_find).as_deref(), Some("Noé\u{a0}:\n- [ ] 6 Œufs"));
        assert_eq!(followed("", "", to_find), None);
    }

    /// « À trouver : » as the list already says it, in any language, so that
    /// two people's Sioul in two languages keep one group.
    #[test]
    fn the_group_to_find_is_the_one_the_list_has() {
        let words = vec!["To find:".to_string(), "À trouver :".to_string()];
        assert_eq!(to_find_in("To find:\n- [ ] Bread", &words).as_deref(), Some("To find:"));
        assert_eq!(to_find_in("Noé\u{a0}:\n- [ ] 6 Œufs\n\nÀ trouver :\n\n- [ ] Pain", &words).as_deref(), Some("À trouver :"));
        assert_eq!(to_find_in("Noé\u{a0}:\n- [ ] 6 Œufs", &words), None);
    }

    /// What a rule compares: the needs' words, and what people have without
    /// when it was said (the same word said again changes nothing).
    #[test]
    fn what_a_rule_compares_of_needs_and_what_people_have() {
        assert_eq!(needs_words(&[parse("250 g Beurre").unwrap(), parse("Pain").unwrap()]), "250 g Beurre\nPain");
        assert_eq!(needs_words(&[]), "");
        let said = Held { by: "a@example.org".into(), name: "Beurre".into(), quantity: q(250), unit: "g".into(), since: "20261222T101500Z".into(), ..Held::default() };
        let again = Held { since: "20261223T101500Z".into(), ..said.clone() };
        let other = Held { by: "b@example.org".into(), ..said.clone() };
        assert_eq!(held_words(&[said.clone(), other.clone()]), held_words(&[other.clone(), again]), "order and time apart");
        assert_ne!(held_words(&[said.clone()]), held_words(&[Held { quantity: q(300), ..said }]));
    }

    #[test]
    fn a_word_that_does_not_read_is_none() {
        assert!(held_of("X-SIOUL-HAS;X-SIOUL-OF=Beurre:not-an-address").is_none());
        assert!(held_of("X-SIOUL-HAS:mailto:a@example.org").is_none(), "no thing");
        let h = held_of("X-SIOUL-HAS;X-SIOUL-OF=\"Beurre; doux\";X-SIOUL-QTY=-3;X-SIOUL-UNIT=parsec;SINCE=nonsense:mailto:a@example.org").unwrap();
        assert_eq!((h.name.as_str(), h.quantity, h.unit.as_str(), h.since.as_str()), ("Beurre; doux", None, "", ""));
        let back = held_of(&Held { by: "a@example.org".into(), who: "A \"B\"".into(), name: "x;y:z".into(), quantity: q(2), unit: "g".into(), bought: Qty::whole(1), since: "20261222T100000Z".into() }.line()).unwrap();
        assert_eq!((back.who.as_str(), back.name.as_str(), back.bought), ("A \"B\"", "x;y:z", Qty::whole(1)));
    }
}
