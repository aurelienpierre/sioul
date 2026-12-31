// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The usual bag of a rotation (docs/client.md, "Rotations"; the custody
//! design's §5.3): the things that go along at every handover, written in the
//! form « Roulement » or by an agent.
//!
//! - **The bag is a task called when wanted** (`Rhythm::WhenWanted`), « Le sac
//!   habituel », in the list the holders share: its things are the checklist in
//!   its notes, readable and editable in any program. Its UID comes from the
//!   rotation's, the same on each of the person's devices.
//! - **One rule of the person** calls it for each turn that comes after another
//!   holder's (`task/hand-over`, `wiring::eachtime`): seen, changed and turned
//!   off on the Rules page like any other. Turned off here, the rule stays,
//!   off, and so does the bag.
//!
//! Nothing here is a new format.

use crate::agentwrites::FileChange;
use crate::rotation::Rotation;
use crate::tasks::{Rhythm, TaskEdit};
use crate::wiring::store::{Condition, Param, Rule, Rules, Then, When};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The bag as the form shows it and as it is given back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Bag {
    /// Whether each handover gets its task.
    pub on: bool,
    /// The task list it is in, or goes to when it is made ("account/id"; "" the usual one).
    pub list: String,
    /// The things of every handover, one each.
    pub items: Vec<String>,
}

/// Its task's UID: the rotation's own.
pub fn uid(rotation: &str) -> String {
    crate::rotation::derived("bag", rotation)
}

/// Its rule's identifier.
pub fn rule_id(rotation: &str) -> String {
    format!("handover-{}", crate::config::slug(rotation))
}

/// Its task's file, when it is here.
fn file(rotation: &str) -> Option<(crate::vdir::Collection, PathBuf)> {
    let name = format!("{}.ics", uid(rotation));
    crate::vdir::collections(crate::vdir::Kind::Calendars).into_iter().map(|c| (c.dir.join(&name), c)).find(|(path, _)| crate::files::exists(path)).map(|(path, c)| (c, path))
}

/// The bag of the rotation `id` as it stands (reads its task and the rules:
/// never on the window's thread).
pub fn read(id: &str, rules: &Path) -> Bag {
    if id.trim().is_empty() {
        return Bag::default();
    }
    let on = Rules::load(rules).is_ok_and(|r| r.get(&rule_id(id)).is_some_and(|r| r.on));
    let Some((list, path)) = file(id) else { return Bag::default() };
    let notes = crate::files::read_to_string(&path).ok().and_then(|t| crate::tasks::task_of_text(&t, &crate::zone::current())).map(|t| t.notes).unwrap_or_default();
    Bag { on, list: format!("{}/{}", list.account, list.id), items: crate::checklist::items(&notes).into_iter().map(|i| i.text).collect() }
}

/// The notes with these things as their list: the ones kept keep the lines
/// under them, the words that are no list stay first.
fn notes_with(notes: &str, items: &[String], group: &str) -> String {
    let kept = crate::checklist::items(notes);
    let mut out: Vec<String> = Vec::new();
    let free = crate::checklist::free_text(notes);
    if !free.trim().is_empty() {
        out.extend([free.trim().to_string(), String::new()]);
    }
    out.push(format!("{group}:"));
    for item in items {
        out.push(format!("- [ ] {item}"));
        let detail = kept.iter().find(|i| i.text == *item).map(|i| i.detail.as_slice()).unwrap_or_default();
        out.extend(detail.iter().map(|d| format!("  {d}")));
    }
    out.join("\n")
}

/// The rule that calls the bag for the turns laid in the rotation's agenda.
pub fn rule(rotation: &Rotation, on: bool, by: &str) -> Rule {
    let when = When { kind: "event".into(), event: "time-comes".into(), conditions: vec![Condition { field: "calendar".into(), test: "is".into(), value: vec![rotation.calendar.clone()], until: String::new() }], ..When::default() };
    let with = [("template".to_string(), Param::Text(uid(&rotation.id))), ("rotation".to_string(), Param::Text(rotation.id.clone()))].into_iter().collect();
    Rule { id: rule_id(&rotation.id), on, when, then: Then { kind: "task".into(), action: "hand-over".into(), with }, by: by.to_string(), ..Rule::default() }
}

/// What a change of the bag did, so that one Undo takes it back.
#[derive(Debug, Clone, Default)]
pub struct Set {
    /// Its task written, when its things changed.
    pub files: Vec<FileChange>,
    /// The rule as it was, when it was put (None within: there was none).
    pub rule: Option<(String, Option<Rule>)>,
}

/// The bag set as `given`, checked before anything is written: its task made
/// in the list given (else `usual`) or its things changed where it is, its rule on or off.
pub fn set(rotation: &Rotation, given: &Bag, usual: Option<&crate::vdir::Collection>, rules_path: &Path, by: &str, tr: &crate::i18n::Translator, now: &jiff::Zoned) -> Result<Set, String> {
    let zone = now.time_zone();
    let items: Vec<String> = given.items.iter().map(|i| i.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|i| !i.is_empty()).collect();
    let stood = read(&rotation.id, rules_path);
    let here = file(&rotation.id);
    if given.on && items.is_empty() {
        return Err(tr.text("rotation-bag-empty", None));
    }
    if !given.on && here.is_none() {
        return Ok(Set::default());
    }
    let mut done = Set::default();
    let group = tr.text("handover-bag", None);
    if let Some((list, path)) = &here {
        if items != stood.items && !items.is_empty() {
            if list.read_only {
                return Err(tr.text("bins-refused-list", None));
            }
            let before = crate::files::read_to_string(path).map_err(|e| e.to_string())?;
            let task = crate::tasks::task_of_text(&before, zone).ok_or_else(|| tr.text("undo-too-late", None))?;
            let notes = notes_with(&task.notes, &items, &group);
            let after = crate::tasks::apply(&before, &TaskEdit { notes, ..TaskEdit::of(&task) }, zone, now)?;
            crate::vdir::write_item(path, &after)?;
            done.files.push(FileChange { path: path.clone(), before: Some(before), after: Some(after) });
        }
    } else {
        let named = |c: &crate::vdir::Collection| format!("{}/{}", c.account, c.id) == given.list;
        let list = crate::vdir::collections(crate::vdir::Kind::Calendars).into_iter().filter(|c| c.takes("VTODO")).find(named).or_else(|| usual.cloned()).ok_or_else(|| tr.text("task-no-list-yet", None))?;
        if list.read_only {
            return Err(tr.text("bins-refused-list", None));
        }
        let edit = TaskEdit { title: group.clone(), notes: notes_with("", &items, &group), rhythm: Rhythm::WhenWanted, ..TaskEdit::default() };
        let text = crate::tasks::new_task(&edit, &uid(&rotation.id), zone, now)?;
        let path = list.dir.join(format!("{}.ics", uid(&rotation.id)));
        crate::vdir::write_item(&path, &text)?;
        done.files.push(FileChange { path, before: None, after: Some(text) });
    }
    let new = rule(rotation, given.on, by);
    let at = now.timestamp().as_second();
    let put = Rules::change(rules_path, |rules| {
        let before = rules.get(&new.id).cloned();
        // The same already: nothing to write, but for an agent's that the person saves, theirs from now on.
        let theirs = |b: &Rule| b.by_agent() && !new.by_agent();
        if before.as_ref().is_some_and(|b| b.on == new.on && b.when == new.when && b.then == new.then && !theirs(b)) || (before.is_none() && !new.on) {
            return Ok(None);
        }
        rules.put(new.clone(), at).map(|id| Some((id, before)))
    })
    .and_then(|r| r);
    match put {
        Ok(rule) => done.rule = rule,
        Err(problem) => {
            let _ = undo(&done, rules_path, at);
            return Err(tr.text(&problem, None));
        }
    }
    Ok(done)
}

/// A change of the bag taken back: its task as it was while it is as written,
/// its rule as it was. Whether everything went.
pub fn undo(set: &Set, rules_path: &Path, now: i64) -> Result<bool, String> {
    if let Some((id, before)) = &set.rule {
        Rules::change(rules_path, |rules| match before {
            Some(rule) => rules.put(rule.clone(), now).map(|_| ()),
            None => {
                rules.remove(id);
                Ok(())
            }
        })??;
    }
    let mut whole = true;
    for file in &set.files {
        if crate::files::read_to_string(&file.path).ok() != file.after {
            whole = false;
            continue;
        }
        match &file.before {
            Some(text) => crate::vdir::write_item(&file.path, text)?,
            None => crate::vdir::remove_item(&file.path)?,
        }
    }
    Ok(whole)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bag made with its rule, changed (what stays keeps its detail), turned off (kept, and so
    /// its rule), and each step undone. Invented names only.
    #[test]
    fn the_usual_bag_is_a_task_and_a_rule_of_the_person() {
        crate::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-bag-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let rules = dir.join("rules.toml");
        let list = crate::vdir::create_fresh(crate::vdir::Kind::Calendars, crate::vdir::LOCAL, "Bag tasks", None, &["VTODO"]).unwrap();
        let place = format!("{}/{}", list.account, list.id);
        let (tr, zone) = (crate::i18n::Translator::new("en"), crate::zone::current());
        let now = "2026-12-20T12:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap();
        let rotation = Rotation { id: "bag-test".into(), about: "Children".into(), calendar: "local/turns".into(), ..Rotation::default() };
        let given = |on: bool, items: &[&str]| Bag { on, list: place.clone(), items: items.iter().map(|i| i.to_string()).collect() };
        let set = |bag: &Bag| super::set(&rotation, bag, None, &rules, "", &tr, &now);
        assert!(set(&given(true, &["  "])).is_err(), "nothing to take: refused before anything is written");
        assert!(set(&given(false, &["Kits"])).unwrap().rule.is_none() && file("bag-test").is_none());
        let made = set(&given(true, &["Sports kits", " Soft  toys "])).unwrap();
        assert_eq!(read("bag-test", &rules), given(true, &["Sports kits", "Soft toys"]));
        let path = file("bag-test").unwrap().1;
        let task = || crate::tasks::task_of_text(&std::fs::read_to_string(&path).unwrap(), &zone).unwrap();
        assert!(task().template() && task().due.is_empty());
        assert_eq!(task().notes, "The usual bag:\n- [ ] Sports kits\n- [ ] Soft toys");
        // What stays keeps its detail and the words that are no list.
        let detailed = TaskEdit { notes: "Both schools.\n\nThe usual bag:\n- [ ] Sports kits\n  In the blue bag.\n- [ ] Soft toys".into(), ..TaskEdit::of(&task()) };
        let text = crate::tasks::apply(&std::fs::read_to_string(&path).unwrap(), &detailed, &zone, &now).unwrap();
        crate::vdir::write_item(&path, &text).unwrap();
        assert!(set(&given(true, &["Sports kits", "Soft toys"])).unwrap().files.is_empty(), "nothing changed, nothing written");
        let changed = set(&given(true, &["Sports kits", "The flute"])).unwrap();
        assert!(changed.rule.is_none());
        assert_eq!(task().notes, "Both schools.\n\nThe usual bag:\n- [ ] Sports kits\n  In the blue bag.\n- [ ] The flute");
        assert!(undo(&changed, &rules, 5).unwrap());
        assert_eq!(read("bag-test", &rules).items, ["Sports kits", "Soft toys"]);
        // Off: the bag and its rule stay, off; Undo turns it on again.
        let off = set(&given(false, &["Sports kits", "Soft toys"])).unwrap();
        assert!(!read("bag-test", &rules).on && path.is_file());
        assert!(undo(&off, &rules, 6).unwrap() && read("bag-test", &rules).on);
        crate::vdir::write_item(&path, made.files[0].after.as_deref().unwrap()).unwrap();
        assert!(undo(&made, &rules, 7).unwrap());
        assert_eq!((read("bag-test", &rules), path.is_file()), (Bag::default(), false));
    }
}
