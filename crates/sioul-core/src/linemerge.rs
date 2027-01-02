// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Two people who changed different lines of one shared task or event keep
//! both changes (docs/tasks.md, "Two people, one thing"; rule 3 of the shared
//! ties' design). The sync calls it when an item changed on both sides and
//! this device kept the version both last agreed on (`vdir::synced_base`).
//!
//! The lines of one thing fall in four groups:
//!
//! - **facts**, each merged on its own: ties (`RELATED-TO`, Sioul's waits,
//!   `LINK`), concepts, a task's priority, categories one by one, needs (`RESOURCES`), what each
//!   person has (`X-SIOUL-HAS`), stock lines, and a task's assignees. A line
//!   added on one side is kept, a line removed on one side is removed. The
//!   same fact changed on both: the newer side wins (its `LAST-MODIFIED`) and
//!   the other is said lost, for the caller to keep among the earlier
//!   versions; what a person has is settled by its own `SINCE`, nothing lost.
//! - **the notes**, merged item by item (`checklist::merge_notes`).
//! - **stamps** (`DTSTAMP`, `LAST-MODIFIED`, `SEQUENCE`), never a difference.
//! - **everything else** (dates, the title, the state, alarms, the time
//!   zones, another program's lines) as one whole: taken from the side that
//!   changed it; changed on both sides, no merge (`None`), and the caller
//!   sets one version aside, as before.
//!
//! Never merged (`None`): a repeating thing (a rule, extra or removed dates,
//! a time of it changed), a file holding more than one task or event, a
//! change of type, an event with an organizer or guests, a task with an
//! organizer. The caller's own guard (`agenda::may_change`) still refuses
//! a meeting with others whatever this says.

use crate::checklist::{Lost, merge_notes};
use crate::lines;
use std::collections::BTreeMap;

/// One task or event of a file, its lines sorted out.
struct Split {
    /// Up to its own `BEGIN` line, included.
    before: Vec<String>,
    /// `VTODO` or `VEVENT`.
    kind: String,
    /// Its own lines; a nested part (an alarm) as one entry of several lines.
    body: Vec<Vec<String>>,
    /// From its own `END` line on.
    after: Vec<String>,
}

/// The lines that make a thing repeat, or a time of it changed.
const REPEATS: &[&str] = &["RRULE", "RDATE", "EXDATE", "EXRULE", "RECURRENCE-ID"];

/// Lines rewritten at every change: never a difference that matters.
const STAMPS: &[&str] = &["DTSTAMP", "LAST-MODIFIED", "SEQUENCE"];

fn split(text: &str) -> Option<Split> {
    let all = lines::unfold(text);
    let mut out = Split { before: Vec::new(), kind: String::new(), body: Vec::new(), after: Vec::new() };
    // 0: before the thing; 1: in it; 2: after it.
    let (mut part, mut depth) = (0, 0usize);
    let mut nested: Vec<String> = Vec::new();
    for line in all {
        let name = lines::name(&line);
        let value = lines::value(&line).trim().to_ascii_uppercase();
        match part {
            0 => {
                if name == "BEGIN" && (value == "VTODO" || value == "VEVENT") {
                    out.kind = value;
                    part = 1;
                }
                out.before.push(line);
            }
            1 => {
                if depth == 0 && name == "END" && value == out.kind {
                    part = 2;
                    out.after.push(line);
                    continue;
                }
                if name == "BEGIN" {
                    depth += 1;
                }
                if depth > 0 {
                    nested.push(line);
                    if name == "END" {
                        depth -= 1;
                        if depth == 0 {
                            out.body.push(std::mem::take(&mut nested));
                        }
                    }
                } else {
                    out.body.push(vec![line]);
                }
            }
            _ => {
                // A second task or event in one file: a time of a series, or two things.
                if name == "BEGIN" && (value == "VTODO" || value == "VEVENT") {
                    return None;
                }
                out.after.push(line);
            }
        }
    }
    (part == 2).then_some(out)
}

/// The most lines, and the most categories, a thing merged by lines may have.
const MOST: usize = 2_000;

/// Whether a thing is past `MOST` lines or categories.
fn too_big(text: &str) -> bool {
    let unfolded = lines::unfold(text);
    unfolded.len() > MOST || unfolded.iter().filter(|l| lines::name(l) == "CATEGORIES").map(|l| category_values(lines::value(l)).len()).sum::<usize>() > MOST
}

/// What a line of a thing's own is, for the merge.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Role {
    Stamp,
    Notes,
    /// A categories line: its values merged one by one.
    Category,
    /// A fact, by its key.
    Fact(String),
    Whole,
}

fn role(kind: &str, line: &str) -> Role {
    let name = lines::name(line);
    if STAMPS.contains(&name.as_str()) {
        return Role::Stamp;
    }
    let value = lines::value(line);
    let lower = |s: &str| s.trim().to_lowercase();
    match name.as_str() {
        "DESCRIPTION" => Role::Notes,
        "CATEGORIES" => Role::Category,
        "RELATED-TO" => {
            let reltype = lines::param(line, "RELTYPE").unwrap_or_default().to_ascii_uppercase();
            // A step has one bigger task: its line is one fact, whatever it names.
            if reltype.is_empty() || reltype == "PARENT" { Role::Fact("RELATED-TO;PARENT".into()) } else { Role::Fact(format!("RELATED-TO;{reltype};{}", value.trim())) }
        }
        // By what it names: a link by UID is one fact in either form (`interop::own_form`).
        "LINK" => Role::Fact(format!("LINK;{}", crate::tasks::link_of(line).uri)),
        // A task's type is one fact, whatever it names: changed on both sides, one is kept (review 26 R26-9).
        "CONCEPT" if crate::tasks::kind_of_concept(value).is_some() => Role::Fact("CONCEPT;task-type".into()),
        "CONCEPT" => Role::Fact(format!("CONCEPT;{}", value.trim())),
        // A need is one fact by its name and what its unit measures: its quantity or its unit
        // changed on both sides is one change, the newer kept (« 250 g » here, « 0,25 kg » there:
        // one line, never two; review 26 R26-9); another program's comma list: by its words.
        "RESOURCES" => {
            let needs = crate::supplyneeds::of_value(value);
            match needs.as_slice() {
                [one] => Role::Fact(format!("RESOURCES;{};{}", crate::supplyneeds::key(&one.name), crate::supplyneeds::dimension_of(&one.unit))),
                _ => Role::Fact(format!("RESOURCES;{}", lines::unescape(value).trim().to_lowercase())),
            }
        }
        // A sum to pay is one fact by its words: its amount changed on both sides is one change.
        "X-SIOUL-PAY" => Role::Fact(format!("PAY;{}", lower(&lines::param(line, "X-SIOUL-WORDS").unwrap_or_default()))),
        "X-SIOUL-HAS" => Role::Fact(format!("HAS;{};{}", lower(value), lower(&lines::param(line, "X-SIOUL-OF").unwrap_or_default()))),
        "X-SIOUL-SUPPLY" => Role::Fact(format!("SUPPLY;{};{}", lines::param(line, "X-SIOUL-ID").unwrap_or_default(), lower(&lines::param(line, "X-SIOUL-BY").unwrap_or_default()))),
        // How important a task is, a word given alone by a quick gesture, is one fact: a title or a date
        // changed on the other side meets it without either being set aside.
        "PRIORITY" if kind == "VTODO" => Role::Fact("PRIORITY".into()),
        // A task's people are its assignees; an event's are guests, never merged (see `merge`).
        "ATTENDEE" if kind == "VTODO" => Role::Fact(format!("ATTENDEE;{}", lower(value))),
        _ => Role::Whole,
    }
}

/// The values of a categories line, each as written (escapes kept), split at
/// commas that are not escaped.
fn category_values(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                current.push(c);
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            }
            ',' => out.push(std::mem::take(&mut current)),
            _ => current.push(c),
        }
    }
    out.push(current);
    out.into_iter().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect()
}

/// A thing's lines, sorted for the merge.
struct Sorted {
    /// Every line not a fact, the notes or a stamp, in order (nested parts joined).
    whole: Vec<String>,
    /// Its notes, unescaped; None when it has none.
    notes: Option<String>,
    /// More than one notes line: never merged.
    notes_twice: bool,
    /// Facts by key, each with its lines, in the order first met.
    facts: Vec<(String, Vec<String>)>,
    /// Categories by their words in lower case, each as written.
    categories: Vec<(String, String)>,
    modified: String,
}

fn sorted(thing: &Split) -> Sorted {
    let mut out = Sorted { whole: Vec::new(), notes: None, notes_twice: false, facts: Vec::new(), categories: Vec::new(), modified: String::new() };
    out.whole.extend(thing.before.iter().cloned());
    for entry in &thing.body {
        if entry.len() != 1 {
            out.whole.push(entry.join("\n"));
            continue;
        }
        let line = &entry[0];
        match role(&thing.kind, line) {
            Role::Stamp => {
                if lines::name(line) == "LAST-MODIFIED" {
                    out.modified = lines::value(line).trim().to_string();
                }
            }
            Role::Notes => {
                out.notes_twice |= out.notes.is_some();
                out.notes = Some(lines::unescape(lines::value(line)));
            }
            Role::Category => {
                for value in category_values(lines::value(line)) {
                    let key = lines::unescape(&value).trim().to_lowercase();
                    if !out.categories.iter().any(|(k, _)| *k == key) {
                        out.categories.push((key, value));
                    }
                }
            }
            Role::Fact(key) => match out.facts.iter_mut().find(|(k, _)| *k == key) {
                Some((_, all)) => all.push(line.clone()),
                None => out.facts.push((key, vec![line.clone()])),
            },
            Role::Whole => out.whole.push(line.clone()),
        }
    }
    out.whole.extend(thing.after.iter().cloned());
    out
}

/// Whether a thing may be merged by its lines at all.
fn mergeable(thing: &Split) -> bool {
    !thing.body.iter().any(|entry| {
        entry.len() == 1 && {
            let name = lines::name(&entry[0]);
            REPEATS.contains(&name.as_str()) || name == "ORGANIZER" || (thing.kind == "VEVENT" && name == "ATTENDEE")
        }
    })
}

/// A line's `SINCE` as written, when it is no later than `now` (both
/// `YYYYMMDDTHHMMSSZ`); a stamp in the future reads as none, so that a line
/// dated ahead never wins over a word said since.
fn since(line: &str, now: &str) -> String {
    let said = lines::param(line, "SINCE").unwrap_or_default();
    if said.len() == 16 && said.ends_with('Z') && said.as_str() <= now { said } else { String::new() }
}

/// What a person has, said on both sides of one thing: the later `SINCE`;
/// alike, the line itself decides, so that every device keeps the same.
fn later_word(mine: &[String], theirs: &[String], now: &str) -> Vec<String> {
    let best = |all: &[String]| all.iter().map(|l| (since(l, now), l.clone())).max();
    match (best(mine), best(theirs)) {
        (Some(a), Some(b)) => vec![if a >= b { a.1 } else { b.1 }],
        (Some(a), None) => vec![a.1],
        (None, Some(b)) => vec![b.1],
        (None, None) => Vec::new(),
    }
}

/// `base`, `mine` and `theirs` merged by their lines, as the module says;
/// `now` as `YYYYMMDDTHHMMSSZ` (UTC). The merge is laid on the side whose
/// whole lines win (the server's when neither changed them), its lines in
/// their order, facts the other side added at its end. None when it may not
/// merge, or both changed its whole lines.
pub fn merge(base: &str, mine: &str, theirs: &str, now: &str) -> Option<(String, Lost)> {
    // A thing past `MOST` lines, or categories, is set aside as before, never merged: the merge
    // compares lines with lines, and one crafted by a sharee would stall the sync (review 26 R26-8).
    if [base, mine, theirs].iter().any(|text| too_big(text)) {
        return None;
    }
    let (b, m, t) = (split(base)?, split(mine)?, split(theirs)?);
    if b.kind != m.kind || m.kind != t.kind || ![&b, &m, &t].iter().all(|x| mergeable(x)) {
        return None;
    }
    let (sb, sm, st) = (sorted(&b), sorted(&m), sorted(&t));
    if sb.notes_twice || sm.notes_twice || st.notes_twice {
        return None;
    }
    // The whole: one side changed it, or neither.
    let mine_wins = if sm.whole == st.whole || sm.whole == sb.whole {
        false
    } else if st.whole == sb.whole {
        true
    } else {
        return None;
    };
    let mine_newer = sm.modified > st.modified;
    let mut lost = false;
    // The notes, item by item.
    let notes = match (&sb.notes, &sm.notes, &st.notes) {
        (_, None, None) => None,
        (b, m, t) => {
            let (text, gave) = merge_notes(b.as_deref().unwrap_or(""), m.as_deref().unwrap_or(""), t.as_deref().unwrap_or(""), mine_newer);
            lost |= gave != Lost::Nothing;
            Some(text)
        }
    };
    // The facts, one by one.
    let of = |s: &Sorted, key: &str| s.facts.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()).unwrap_or_default();
    let (lead, other) = if mine_wins { (&sm, &st) } else { (&st, &sm) };
    let mut keys: Vec<String> = Vec::new();
    for (key, _) in lead.facts.iter().chain(&other.facts).chain(&sb.facts) {
        if !keys.contains(key) {
            keys.push(key.clone());
        }
    }
    let mut facts: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for key in &keys {
        let (fb, fm, ft) = (of(&sb, key), of(&sm, key), of(&st, key));
        let merged = if fm == ft || fm == fb {
            ft
        } else if ft == fb {
            fm
        } else if key.starts_with("HAS;") {
            later_word(&fm, &ft, now)
        } else {
            lost = true;
            if mine_newer { fm } else { ft }
        };
        facts.insert(key.clone(), merged);
    }
    // The categories, one by one: added on one side kept, removed on one side gone.
    let has = |s: &Sorted, key: &str| s.categories.iter().any(|(k, _)| k == key);
    let mut categories: Vec<(String, String)> = Vec::new();
    for (key, value) in lead.categories.iter().chain(&other.categories) {
        let kept = match (has(&sb, key), has(&sm, key), has(&st, key)) {
            (true, m, t) => m && t,
            (false, m, t) => m || t,
        };
        if kept && !categories.iter().any(|(k, _)| k == key) {
            categories.push((key.clone(), value.clone()));
        }
    }
    let lead_split = if mine_wins { &m } else { &t };
    let out = laid(lead_split, lead, &notes, &facts, &keys, &categories, sm.modified.clone().max(st.modified.clone()));
    let lost = match (lost, mine_newer) {
        (false, _) => Lost::Nothing,
        (true, true) => Lost::Theirs,
        (true, false) => Lost::Mine,
    };
    Some((lines::fold(&out), lost))
}

/// The merged lines, laid on `lead`'s: its lines in order, each fact's
/// merged lines where its first line was, the rest before its end.
fn laid(lead: &Split, sorted_lead: &Sorted, notes: &Option<String>, facts: &BTreeMap<String, Vec<String>>, keys: &[String], categories: &[(String, String)], modified: String) -> Vec<String> {
    let mut out: Vec<String> = lead.before.clone();
    let mut done: Vec<String> = Vec::new();
    let (mut notes_done, mut categories_done) = (false, false);
    let same_categories = categories.iter().map(|(k, _)| k).eq(sorted_lead.categories.iter().map(|(k, _)| k));
    let categories_line = |head: &str| format!("{head}{}", categories.iter().map(|(_, v)| v.as_str()).collect::<Vec<_>>().join(","));
    for entry in &lead.body {
        if entry.len() != 1 {
            out.extend(entry.iter().cloned());
            continue;
        }
        let line = &entry[0];
        match role(&lead.kind, line) {
            Role::Stamp => {
                if lines::name(line) == "LAST-MODIFIED" && !modified.is_empty() {
                    let value = lines::value(line);
                    out.push(format!("{}{modified}", &line[..line.len() - value.len()]));
                } else {
                    out.push(line.clone());
                }
            }
            Role::Notes => {
                if let Some(text) = notes.as_ref().filter(|_| !notes_done) {
                    let value = lines::value(line);
                    let head = &line[..line.len() - value.len()];
                    out.push(if *text == lines::unescape(value) { line.clone() } else { format!("{head}{}", lines::escape(text)) });
                }
                notes_done = true;
            }
            Role::Category => {
                if same_categories {
                    out.push(line.clone());
                } else if !categories_done && !categories.is_empty() {
                    let value = lines::value(line);
                    out.push(categories_line(&line[..line.len() - value.len()]));
                }
                categories_done = true;
            }
            Role::Fact(key) => {
                if !done.contains(&key) {
                    out.extend(facts.get(&key).into_iter().flatten().cloned());
                    done.push(key);
                }
            }
            Role::Whole => out.push(line.clone()),
        }
    }
    if !notes_done && let Some(text) = notes.as_ref().filter(|t| !t.is_empty()) {
        out.push(format!("DESCRIPTION:{}", lines::escape(text)));
    }
    if !categories_done && !categories.is_empty() {
        out.push(categories_line("CATEGORIES:"));
    }
    for key in keys {
        if !done.contains(key) {
            out.extend(facts.get(key).into_iter().flatten().cloned());
        }
    }
    out.extend(lead.after.iter().cloned());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: &str = "20261223T120000Z";

    fn thing(kind: &str, lines: &[&str]) -> String {
        let mut all = vec!["BEGIN:VCALENDAR".to_string(), "VERSION:2.0".into(), format!("BEGIN:{kind}"), "UID:shared-1".into(), "DTSTAMP:20261220T100000Z".into()];
        all.extend(lines.iter().map(|l| (*l).to_string()));
        all.extend([format!("END:{kind}"), "END:VCALENDAR".into()]);
        lines::fold(&all)
    }

    fn task(lines: &[&str]) -> String {
        thing("VTODO", lines)
    }

    fn has(text: &str, line: &str) -> bool {
        lines::unfold(text).iter().any(|l| l == line)
    }

    /// Two people each add a tie to one shared task: both kept, nothing lost.
    #[test]
    fn two_writers_add_two_ties_both_kept() {
        let base = task(&["SUMMARY:Courses", "LAST-MODIFIED:20261220T100000Z"]);
        let mine = task(&["SUMMARY:Courses", "LAST-MODIFIED:20261221T100000Z", "X-SIOUL-LINK;LINKREL=related;VALUE=UID:meal-1"]);
        let theirs = task(&["SUMMARY:Courses", "LAST-MODIFIED:20261221T110000Z", "X-SIOUL-LINK;LINKREL=related;VALUE=UID:meal-2"]);
        let (merged, lost) = merge(&base, &mine, &theirs, NOW).unwrap();
        assert_eq!(lost, Lost::Nothing);
        assert!(has(&merged, "X-SIOUL-LINK;LINKREL=related;VALUE=UID:meal-1"), "{merged}");
        assert!(has(&merged, "X-SIOUL-LINK;LINKREL=related;VALUE=UID:meal-2"), "{merged}");
        assert!(has(&merged, "LAST-MODIFIED:20261221T110000Z"), "the later stamp: {merged}");
        // Whichever side: the same lines.
        let (other, _) = merge(&base, &theirs, &mine, NOW).unwrap();
        let mut a = lines::unfold(&merged);
        let mut b = lines::unfold(&other);
        a.sort();
        b.sort();
        assert_eq!(a, b);
    }

    /// Said important on one device, its title changed on another: both kept, in either order; said
    /// on both, the newer word, one line.
    #[test]
    fn a_priority_meets_another_change() {
        let base = task(&["SUMMARY:Courses", "LAST-MODIFIED:20261220T100000Z", "PRIORITY:3"]);
        let word = task(&["SUMMARY:Courses", "LAST-MODIFIED:20261221T100000Z", "PRIORITY:9"]);
        let title = task(&["SUMMARY:Courses du samedi", "LAST-MODIFIED:20261221T110000Z", "PRIORITY:3"]);
        for (mine, theirs) in [(&word, &title), (&title, &word)] {
            let (merged, lost) = merge(&base, mine, theirs, NOW).unwrap();
            assert!(has(&merged, "SUMMARY:Courses du samedi") && has(&merged, "PRIORITY:9") && !has(&merged, "PRIORITY:3"), "{merged}");
            assert_eq!(lost, Lost::Nothing);
        }
        let normal = task(&["SUMMARY:Courses", "LAST-MODIFIED:20261221T120000Z"]);
        let (merged, _) = merge(&base, &word, &normal, NOW).unwrap();
        assert!(!merged.contains("PRIORITY"), "the newer word, normal, is no line: {merged}");
    }

    /// One tie in the form written before 30 December 2026 (`VALUE=UID`) and in
    /// the form since is one fact: the rewrite of one side never doubles it.
    #[test]
    fn a_tie_in_both_forms_is_one_tie() {
        let (old, new) = ("X-SIOUL-LINK;LINKREL=related;VALUE=UID:meal-1", "X-SIOUL-LINK;LINKREL=related;VALUE=URI:uid:meal-1");
        let base = task(&["SUMMARY:Courses", "LAST-MODIFIED:20261220T100000Z", old]);
        let mine = task(&["SUMMARY:Courses", "LAST-MODIFIED:20261221T100000Z", new]);
        let theirs = task(&["SUMMARY:Courses du samedi", "LAST-MODIFIED:20261221T110000Z", old]);
        let (merged, _) = merge(&base, &mine, &theirs, NOW).unwrap();
        assert!(has(&merged, "SUMMARY:Courses du samedi"), "{merged}");
        assert_eq!(lines::unfold(&merged).iter().filter(|l| l.contains("meal-1")).count(), 1, "{merged}");
    }

    /// One removes a tie, the other changes the title: the tie gone, the title kept.
    #[test]
    fn one_removes_a_tie_the_other_changes_the_title() {
        let base = task(&["SUMMARY:Courses", "X-SIOUL-LINK;LINKREL=related;VALUE=UID:meal-1", "CATEGORIES:Maison,Repas"]);
        let mine = task(&["SUMMARY:Courses", "CATEGORIES:Maison,Repas"]);
        let theirs = task(&["SUMMARY:Courses du samedi", "X-SIOUL-LINK;LINKREL=related;VALUE=UID:meal-1", "CATEGORIES:Maison,Repas,Fête"]);
        let (merged, lost) = merge(&base, &mine, &theirs, NOW).unwrap();
        assert_eq!(lost, Lost::Nothing);
        assert!(has(&merged, "SUMMARY:Courses du samedi"));
        assert!(!merged.contains("meal-1"), "{merged}");
        assert!(has(&merged, "CATEGORIES:Maison,Repas,Fête"), "{merged}");
        // The title changed here instead: the same, laid on mine.
        let (merged, _) = merge(&base, &theirs.replace("CATEGORIES:Maison,Repas,Fête", "CATEGORIES:Maison,Repas"), &mine.replace("CATEGORIES:Maison,Repas", "CATEGORIES:Repas"), NOW).unwrap();
        assert!(has(&merged, "SUMMARY:Courses du samedi") && !merged.contains("meal-1") && has(&merged, "CATEGORIES:Repas"), "{merged}");
    }

    /// The same fact changed both ways: the newer side wins, the other said lost.
    #[test]
    fn one_fact_changed_both_ways_the_newer_wins() {
        let base = task(&["SUMMARY:Pas", "RELATED-TO;RELTYPE=PARENT:big-1", "LAST-MODIFIED:20261220T100000Z"]);
        let mine = task(&["SUMMARY:Pas", "RELATED-TO;RELTYPE=PARENT:big-2", "LAST-MODIFIED:20261221T100000Z"]);
        let theirs = task(&["SUMMARY:Pas", "RELATED-TO;RELTYPE=PARENT:big-3", "LAST-MODIFIED:20261221T090000Z"]);
        let (merged, lost) = merge(&base, &mine, &theirs, NOW).unwrap();
        assert_eq!(lost, Lost::Theirs);
        assert!(has(&merged, "RELATED-TO;RELTYPE=PARENT:big-2") && !merged.contains("big-3"), "one bigger task: {merged}");
        let (merged, lost) = merge(&base, &theirs, &mine, NOW).unwrap();
        assert_eq!(lost, Lost::Mine);
        assert!(has(&merged, "RELATED-TO;RELTYPE=PARENT:big-2"));
    }

    /// The title changed on both sides: no merge, as before.
    #[test]
    fn whole_lines_changed_on_both_sides_do_not_merge() {
        let base = task(&["SUMMARY:Courses"]);
        let mine = task(&["SUMMARY:Courses A", "X-SIOUL-LINK;VALUE=UID:x"]);
        let theirs = task(&["SUMMARY:Courses B"]);
        assert!(merge(&base, &mine, &theirs, NOW).is_none());
        // A date here, a title there: both whole, so no merge either.
        let mine = task(&["SUMMARY:Courses", "DUE;VALUE=DATE:20261230"]);
        assert!(merge(&base, &mine, &theirs, NOW).is_none());
    }

    /// A repeat, a meeting with others, an event's guests, a time of a series: never merged.
    #[test]
    fn a_repeat_and_a_meeting_are_still_set_aside() {
        let tie = "X-SIOUL-LINK;VALUE=UID:x";
        for extra in ["RRULE:FREQ=WEEKLY", "EXDATE:20261224T090000Z", "RDATE:20261224T090000Z"] {
            let base = task(&["SUMMARY:Courses", extra]);
            let mine = task(&["SUMMARY:Courses", extra, tie]);
            let theirs = task(&["SUMMARY:Courses B", extra]);
            assert!(merge(&base, &mine, &theirs, NOW).is_none(), "{extra}");
            // Added on one side only: no merge either.
            assert!(merge(&task(&["SUMMARY:Courses"]), &mine, &task(&["SUMMARY:Courses B"]), NOW).is_none(), "{extra}");
        }
        let meeting = |l: &[&str]| thing("VEVENT", &[&["SUMMARY:Repas", "ORGANIZER:mailto:a@example.org", "ATTENDEE:mailto:b@example.org"], l].concat());
        assert!(merge(&meeting(&[]), &meeting(&[tie]), &meeting(&["LOCATION:Ici"]), NOW).is_none());
        // Guests without an organizer on an event: guests still, never merged.
        let guests = |l: &[&str]| thing("VEVENT", &[&["SUMMARY:Repas", "ATTENDEE:mailto:b@example.org"], l].concat());
        assert!(merge(&guests(&[]), &guests(&[tie]), &guests(&["LOCATION:Ici"]), NOW).is_none());
        // A task with an organizer: scheduled, never merged.
        let scheduled = |l: &[&str]| task(&[&["SUMMARY:Pas", "ORGANIZER:mailto:a@example.org"], l].concat());
        assert!(merge(&scheduled(&[]), &scheduled(&[tie]), &scheduled(&["LOCATION:Ici"]), NOW).is_none());
        // A file with a time of a series changed.
        let series = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:s\r\nSUMMARY:A\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:s\r\nRECURRENCE-ID:20261224T090000Z\r\nSUMMARY:A\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n".to_string();
        assert!(merge(&series, &series.replace("SUMMARY:A\r\nEND:VEVENT\r\nBEGIN", "SUMMARY:B\r\nEND:VEVENT\r\nBEGIN"), &series, NOW).is_none());
        // A change of type on one side.
        assert!(merge(&task(&["SUMMARY:A"]), &thing("VEVENT", &["SUMMARY:A"]), &task(&["SUMMARY:B"]), NOW).is_none());
    }

    /// A task's assignees are facts: one added on each side, both kept.
    #[test]
    fn a_task_s_assignees_merge_one_by_one() {
        let base = task(&["SUMMARY:Courses", "ATTENDEE;CN=A:mailto:a@example.org"]);
        let mine = task(&["SUMMARY:Courses", "ATTENDEE;CN=A:mailto:a@example.org", "ATTENDEE;CN=B:mailto:b@example.org"]);
        let theirs = task(&["SUMMARY:Courses", "ATTENDEE;CN=C:mailto:c@example.org"]);
        let (merged, lost) = merge(&base, &mine, &theirs, NOW).unwrap();
        assert_eq!(lost, Lost::Nothing);
        assert!(!merged.contains("a@example.org"), "removed there: {merged}");
        assert!(merged.contains("b@example.org") && merged.contains("c@example.org"), "{merged}");
    }

    /// What a person has: the later SINCE wins, nothing lost; a SINCE in the future reads as none.
    #[test]
    fn what_a_person_has_is_settled_by_its_since() {
        let line = |qty: u32, since: &str| format!("X-SIOUL-HAS;CN=Camille;X-SIOUL-OF=\"Beurre doux\";X-SIOUL-QTY={qty};X-SIOUL-UNIT=g;SINCE={since}:mailto:camille@example.org");
        let (early, late, ahead) = (line(100, "20261221T100000Z"), line(250, "20261222T100000Z"), line(999, "20991231T000000Z"));
        let base = task(&["SUMMARY:Courses", &line(0, "20261220T100000Z")]);
        let mine = task(&["SUMMARY:Courses", &late, "LAST-MODIFIED:20261221T000000Z"]);
        let theirs = task(&["SUMMARY:Courses", &early, "LAST-MODIFIED:20261223T000000Z"]);
        let (merged, lost) = merge(&base, &mine, &theirs, NOW).unwrap();
        assert_eq!(lost, Lost::Nothing, "no version set aside for a person's word");
        assert!(has(&merged, &late) && !has(&merged, &early), "{merged}");
        let ahead_task = task(&["SUMMARY:Courses", &ahead, "LAST-MODIFIED:20261224T000000Z"]);
        let (merged, _) = merge(&base, &mine, &ahead_task, NOW).unwrap();
        assert!(has(&merged, &late), "a word dated ahead never wins: {merged}");
        // Two people's lines on one thing: two facts, both kept.
        let other = "X-SIOUL-HAS;CN=Noé;X-SIOUL-OF=\"Beurre doux\";X-SIOUL-QTY=6;SINCE=20261222T110000Z:mailto:noe@example.org";
        let (merged, _) = merge(&base, &mine, &task(&["SUMMARY:Courses", &line(0, "20261220T100000Z"), other]), NOW).unwrap();
        assert!(has(&merged, &late) && has(&merged, other), "{merged}");
    }

    /// Crafted names: quotes, semicolons, commas and colons in a name never make two lines one, nor one two.
    #[test]
    fn crafted_names_stay_in_their_line() {
        let crafted = "X-SIOUL-HAS;X-SIOUL-OF=\"a;b:c,d\";X-SIOUL-QTY=1;SINCE=20261222T100000Z:mailto:x@example.org";
        let plain = "X-SIOUL-HAS;X-SIOUL-OF=a;X-SIOUL-QTY=2;SINCE=20261222T100000Z:mailto:x@example.org";
        let base = task(&["SUMMARY:S"]);
        let (merged, _) = merge(&base, &task(&["SUMMARY:S", crafted]), &task(&["SUMMARY:S", plain]), NOW).unwrap();
        assert!(has(&merged, crafted) && has(&merged, plain), "{merged}");
        // A category with an escaped comma is one category.
        let base = task(&["SUMMARY:S", "CATEGORIES:Un\\, deux"]);
        let (merged, _) = merge(&base, &task(&["SUMMARY:S", "CATEGORIES:Un\\, deux,Trois"]), &base, NOW).unwrap();
        assert!(has(&merged, "CATEGORIES:Un\\, deux,Trois"), "{merged}");
        let (merged, _) = merge(&base, &task(&["SUMMARY:S", "CATEGORIES:Trois"]), &task(&["SUMMARY:T", "CATEGORIES:Un\\, deux"]), NOW).unwrap();
        assert!(has(&merged, "CATEGORIES:Trois") && has(&merged, "SUMMARY:T"), "removed here, kept: {merged}");
        // A tie whose value tries to close the thing stays one line, folded back whole.
        let tie = "X-SIOUL-LINK;VALUE=UID:evil\\nEND:VTODO";
        let (merged, _) = merge(&base, &task(&["SUMMARY:S", "CATEGORIES:Un\\, deux", tie]), &base, NOW).unwrap();
        assert_eq!(lines::unfold(&merged).iter().filter(|l| l.starts_with("END:VTODO")).count(), 1, "{merged}");
    }

    /// Notes and facts together: both sides' ticks and both ties kept.
    #[test]
    fn notes_and_ties_merge_together() {
        let base = task(&["SUMMARY:S", "DESCRIPTION:- [ ] A\\n- [ ] B"]);
        let mine = task(&["SUMMARY:S", "DESCRIPTION:- [x] A\\n- [ ] B", "X-SIOUL-LINK;VALUE=UID:x"]);
        let theirs = task(&["SUMMARY:S", "DESCRIPTION:- [ ] A\\n- [x] B"]);
        let (merged, lost) = merge(&base, &mine, &theirs, NOW).unwrap();
        assert_eq!(lost, Lost::Nothing);
        assert!(has(&merged, "DESCRIPTION:- [x] A\\n- [x] B") && has(&merged, "X-SIOUL-LINK;VALUE=UID:x"), "{merged}");
        // Notes added on one side where none were.
        let (merged, _) = merge(&task(&["SUMMARY:S"]), &task(&["SUMMARY:S", "DESCRIPTION:Hello"]), &task(&["SUMMARY:S", "LOCATION:Ici"]), NOW).unwrap();
        assert!(has(&merged, "DESCRIPTION:Hello") && has(&merged, "LOCATION:Ici"), "{merged}");
    }

    /// A need's quantity changed on both sides: one fact, the newer kept; two
    /// needs added, both kept.
    #[test]
    fn a_need_is_one_fact_by_its_name() {
        let base = task(&["SUMMARY:Courses", "RESOURCES:250 g Beurre", "LAST-MODIFIED:20261220T100000Z"]);
        let mine = task(&["SUMMARY:Courses", "RESOURCES:300 g Beurre", "RESOURCES:6 Œufs", "LAST-MODIFIED:20261221T100000Z"]);
        let theirs = task(&["SUMMARY:Courses", "RESOURCES:400 g beurre", "RESOURCES:Champagne", "LAST-MODIFIED:20261221T090000Z"]);
        let (merged, lost) = merge(&base, &mine, &theirs, NOW).unwrap();
        assert_eq!(lost, Lost::Theirs);
        assert!(has(&merged, "RESOURCES:300 g Beurre") && !merged.contains("400 g"), "{merged}");
        assert!(has(&merged, "RESOURCES:6 Œufs") && has(&merged, "RESOURCES:Champagne"), "{merged}");
    }

    /// Review 26 R26-9: a need whose unit changed on one side and whose
    /// quantity changed on the other is one fact (never two lines, doubling
    /// the sum); a task's type changed on both sides is one type. R26-8: a
    /// thing past the most lines or categories is never merged.
    #[test]
    fn one_fact_stays_one_and_a_huge_thing_is_set_aside() {
        let base = task(&["SUMMARY:Courses", "RESOURCES:250 g Beurre", "LAST-MODIFIED:20261220T100000Z"]);
        let mine = task(&["SUMMARY:Courses", "RESOURCES:0.25 kg Beurre", "LAST-MODIFIED:20261221T100000Z"]);
        let theirs = task(&["SUMMARY:Courses", "RESOURCES:300 g Beurre", "LAST-MODIFIED:20261221T090000Z"]);
        let (merged, _) = merge(&base, &mine, &theirs, NOW).unwrap();
        assert_eq!(merged.matches("RESOURCES:").count(), 1, "{merged}");
        assert!(has(&merged, "RESOURCES:0.25 kg Beurre"), "the newer: {merged}");
        let kind = |k: &str| format!("CONCEPT:{}{k}", crate::tasks::KIND_CONCEPT);
        let base = task(&["SUMMARY:Appeler", "LAST-MODIFIED:20261220T100000Z"]);
        let mine = task(&["SUMMARY:Appeler", &kind("call"), "LAST-MODIFIED:20261221T100000Z"]);
        let theirs = task(&["SUMMARY:Appeler", &kind("write"), "LAST-MODIFIED:20261221T090000Z"]);
        let (merged, _) = merge(&base, &mine, &theirs, NOW).unwrap();
        assert_eq!(merged.matches("task-type/").count(), 1, "one type: {merged}");
        let many: Vec<String> = (0..2_100).map(|i| format!("X-SIOUL-LINK;LINKREL=related;VALUE=UID:t-{i}")).collect();
        let crafted = task(&many.iter().map(String::as_str).collect::<Vec<_>>());
        assert!(merge(&base, &crafted, &theirs, NOW).is_none());
        let values = (0..2_100).map(|i| format!("c{i}")).collect::<Vec<_>>().join(",");
        assert!(merge(&base, &task(&[&format!("CATEGORIES:{values}")]), &theirs, NOW).is_none());
    }

    /// An alarm is part of the whole: added on one side, kept with the other's tie.
    #[test]
    fn an_alarm_is_part_of_the_whole() {
        let alarm = ["BEGIN:VALARM", "ACTION:DISPLAY", "TRIGGER:-PT15M", "END:VALARM"];
        let base = thing("VEVENT", &["SUMMARY:Repas"]);
        let mine = thing("VEVENT", &[&["SUMMARY:Repas"][..], &alarm[..]].concat());
        let theirs = thing("VEVENT", &["SUMMARY:Repas", "RESOURCES:6 Œufs"]);
        let (merged, _) = merge(&base, &mine, &theirs, NOW).unwrap();
        assert!(has(&merged, "TRIGGER:-PT15M") && has(&merged, "RESOURCES:6 Œufs"), "{merged}");
        assert!(split(&merged).is_some(), "still one event: {merged}");
    }
}
