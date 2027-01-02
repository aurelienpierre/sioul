// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Routines (`[[routine]]`, docs/tasks.md, "Routines"), every field read and
//! written by agents (step 4 of the plan of 12 December 2026; docs/mcp.md,
//! "Every field"): `routines` gives each one whole in `fields`;
//! `add_routine`, `update_routine` and `delete_routine` write them one at a
//! time, as the Routines page saves one (`routines::change`, under the
//! configuration's lock), into the default profile's config.toml in the
//! sealed store (`settings::writable_config`), and say it in the window with
//! Undo. The admin window's own routine, made by Sioul from what is there
//! now, is the page's, not the configuration's: it is not listed.

use super::kept::{object_of, patched, whole};
use super::tools::{Answer, Args};
use crate::{Session, one_line};
use serde_json::{Map, Value, json};
use sioul_core::links::{self, Loaded};
use sioul_core::routines::Routine;
use std::path::Path;

/// A routine's whole record, as `routines` gives it in `fields`.
pub(super) fn routine_record(routine: &Routine) -> Map<String, Value> {
    whole("routine", object_of(routine))
}

/// Every routine (chores-routines §6.5, R7): `tasks`, each routine of the
/// person's tasks (a task that comes back, an agent may see), with its
/// address, rhythm, state (open, resting, stopped), next turn, last time
/// done, domain, what waits, its steps as ▶ plays them, whether each moves
/// on by itself, and the sequence it came from; filtered by `area` and
/// `state`. `routines`, as before, the sequences « Pas à pas » not converted
/// yet (a device that runs an older Sioul made them), each whole in `fields`.
pub fn routines(s: &Session, args: &Args) -> Result<Answer, String> {
    let mut lines = Vec::new();
    let mut out = Vec::new();
    let states = sioul_core::routines::states(&s.config_path);
    for routine in sioul_core::routines::unconverted(&s.config.routines, &states) {
        let minutes: u32 = routine.steps.iter().map(|step| step.minutes).sum();
        lines.push(format!("{} <{}>: {} steps, {minutes} min{}.", one_line(&routine.title), routine.id, routine.steps.len(), if routine.auto { ", each step starting by itself" } else { "" }));
        out.push(json!({ "routine": routine.id, "title": routine.title, "fields": routine_record(routine) }));
    }
    let area = args.text("area")?.map(|a| sioul_core::areas::Area::parse(&a).ok_or_else(|| format!("“area” is a domain: work, admin, household, leisure; not “{}”.", one_line(&a)))).transpose()?;
    let state = args.text("state")?;
    if state.as_deref().is_some_and(|w| !matches!(w, "open" | "resting" | "stopped")) {
        return Err("“state” is open, resting or stopped.".into());
    }
    let loaded = Loaded::read(&s.config);
    let consent = super::access::of(s, &loaded);
    let now = sioul_core::zone::now();
    let sessions = sioul_core::timelog::sessions();
    let estimate = s.config.tasks.estimate.unwrap_or(30);
    let areas = sioul_core::areas::TaskAreas::of_config(&s.config, &loaded.projects);
    let mut tasks = Vec::new();
    // Every list says how many were left out, never which (review 24 R24-17).
    let left_out = loaded.tasks.iter().filter(|t| t.comes_back() && t.parent().is_none() && !consent.allows(&links::task_uri(&t.uid))).count();
    for task in loaded.tasks.iter().filter(|t| t.comes_back() && t.parent().is_none() && consent.allows(&links::task_uri(&t.uid))) {
        let is = if task.status == sioul_core::tasks::Status::Cancelled {
            "stopped"
        } else if !task.status.is_open() {
            continue;
        } else if task.resting() || sioul_core::tasks::turn_day(task).is_some_and(|d| d > now.date()) {
            "resting"
        } else {
            "open"
        };
        if state.as_deref().is_some_and(|w| w != is) || area.is_some_and(|a| !areas.of(task).meets(a)) {
            continue;
        }
        let rhythm = if task.template() { "when-wanted".to_string() } else { format!("{}, every {}{}", task.repeat, task.every.max(1), if task.rhythm == sioul_core::tasks::Rhythm::SinceDone { ", since the last time" } else { "" }) };
        let played = sioul_core::routines::played(task, &loaded.tasks);
        let sequence = s.config.routines.iter().find(|r| r.converted == task.uid || (r.converted.is_empty() && states.get(&r.id).map(String::as_str) == Some(sioul_core::routines::CONVERTED) && sioul_core::routines::sequence_uid(&r.id) == task.uid));
        lines.push(format!("{} <{}>: {rhythm}, {is}.", one_line(&task.title), links::task_uri(&task.uid)));
        tasks.push(json!({
            "uri": links::task_uri(&task.uid), "uid": task.uid, "title": task.title, "rhythm": rhythm, "state": is,
            "next_turn": if task.template() && !task.called() { Value::Null } else { json!(sioul_core::tasks::turn_day(task).map(|d| d.to_string())) },
            "last_done": task.turn.filter(|t| t.how == sioul_core::tasks::TurnEnd::Done).map(|t| super::fields::local_time(t.at)),
            "area": areas.of(task).id(), "amount": sioul_core::amount::now_of(task, &loaded.tasks, estimate, &sessions, now.date(), now.time_zone()),
            "auto": task.play_auto, "steps": played.map(|p| p.steps).unwrap_or_default(),
            "sequence": sequence.map(|r| r.id.clone()), "fields": sequence.map_or(Value::Null, |r| Value::Object(routine_record(r))),
        }));
    }
    if out.is_empty() && tasks.is_empty() {
        lines.push("No routine yet (the admin window's routine is Sioul's, made from what is there now).".into());
    }
    if left_out > 0 {
        lines.push(format!("{left_out} left out (kept from agents)."));
    }
    Ok(Answer { text: lines.join("\n"), data: json!({ "routines": out, "tasks": tasks, "left_out": left_out }) })
}

/// A new sequence made a routine with its own write (chores-routines R7;
/// review 24 R24-5, R24-6): its task « quand je veux » written first in the
/// list new tasks go to (`routines::sequence_task`; one there already, made by
/// another device from the same id, is kept as it is), then the sequence
/// written marked `converted` in the same write as its entry; when that write
/// fails, the task this call wrote is taken back and nothing is kept. Without
/// a task list, the sequence alone is written, played from where it is. The
/// sentence said and the task's address.
pub(super) fn add_converted(s: &Session, path: &Path, asked: Asked) -> Result<(Option<String>, Option<String>), String> {
    let Some(routine) = asked.routine.clone() else { return Ok((written(path, &asked)?, None)) };
    let Ok(list) = super::write::target_list(s, None) else { return Ok((written(path, &asked)?, None)) };
    let (zone, now) = (sioul_core::zone::current(), sioul_core::zone::now());
    let (uid, text) = sioul_core::routines::sequence_task(&routine, &zone, &now)?;
    let file = list.dir.join(format!("{uid}.ics"));
    let wrote = !crate::files::exists(&file);
    if wrote {
        sioul_core::vdir::write_item(&file, &text).map_err(|e| format!("{e} Nothing was written."))?;
    }
    let marked = Asked { routine: Some(Routine { converted: uid.clone(), ..routine.clone() }), ..asked };
    let said = match written(path, &marked) {
        Ok(said) => said,
        Err(e) => {
            // Only what this call wrote is taken back (R24-6).
            if wrote {
                let _ = crate::files::remove_file(&file);
            }
            return Err(format!("{e} Nothing was kept."));
        }
    };
    // `[sequences]`, which outlives the entry's mark on an older device's save (R24-3).
    if let Err(e) = sioul_core::routines::mark(path, &[(routine.id.clone(), uid.clone())], true) {
        eprintln!("sioul mcp: the sequence's state is not kept: {e}");
    }
    if wrote {
        super::items::say_in_window(s.say("agent-routine-made", &[("title", one_line(&routine.title))]), vec![sioul_core::agentwrites::FileChange { path: file, before: None, after: Some(text) }]);
    }
    Ok((said, Some(links::task_uri(&uid))))
}

/// A routine named by a task's address or UID (one that comes back), for
/// update_routine and delete_routine: the arguments as update_task and
/// delete_task take them. None for a sequence's id (`[[routine]]`).
fn as_task(s: &Session, args: &Args) -> Result<Option<Map<String, Value>>, String> {
    let mut wanted = args.needed("routine")?;
    if !wanted.starts_with("sioul:task/")
        && let Some(sequence) = s.config.routines.iter().find(|r| r.id == wanted)
    {
        // A converted sequence's id names its routine, the task (review 24 R24-7); the entry is an older device's.
        let states = sioul_core::routines::states(&s.config_path);
        if sioul_core::routines::unconverted(std::slice::from_ref(sequence), &states).is_empty() {
            wanted = if sequence.converted.is_empty() { sioul_core::routines::sequence_uid(&sequence.id) } else { sequence.converted.clone() };
        } else {
            return Ok(None);
        }
    }
    let mut map = args.joined(Map::new());
    map.remove("routine");
    map.insert("task".into(), Value::String(wanted.strip_prefix("sioul:task/").unwrap_or(&wanted).to_string()));
    Ok(Some(map))
}

/// What an agent's change of the routines asks, checked before anything is
/// written: the routine by its id, as it will be (none: taken out), and the
/// window's sentence.
#[derive(Clone)]
pub(super) struct Asked {
    pub(super) id: String,
    pub(super) routine: Option<Routine>,
    pub(super) line: String,
}

/// A routine as asked checked as the Routines page checks it: a title on one
/// line, one step at least, each with a title and its minutes; a step opens
/// nothing, the Porch, or a task an agent may see (one it opened already stays).
fn checked(s: &Session, before: Option<&Routine>, routine: &mut Routine) -> Result<(), String> {
    routine.title = one_line(routine.title.trim());
    if routine.title.is_empty() {
        return Err(s.tr.text("routine-no-title", None));
    }
    if routine.steps.is_empty() {
        return Err(s.tr.text("routine-no-steps", None));
    }
    let loaded = Loaded::read(&s.config);
    let consent = super::access::of(s, &loaded);
    let opened_before = |open: &str| before.is_some_and(|r| r.steps.iter().any(|step| step.open == open));
    for step in &mut routine.steps {
        step.title = one_line(step.title.trim());
        step.open = step.open.trim().to_string();
        if step.title.is_empty() {
            return Err("Each step of a routine has a title.".into());
        }
        if !(1..=600).contains(&step.minutes) {
            return Err(format!("“{}”: a step's minutes are a whole number from 1 to 600.", step.title));
        }
        let task = step.open.strip_prefix("sioul:task/").map(str::to_string);
        let fits = match task {
            _ if step.open.is_empty() || step.open == "porch" || opened_before(&step.open) => true,
            Some(uid) => loaded.tasks.iter().any(|t| t.uid == uid) && consent.allows(&links::task_uri(&uid)),
            None => false,
        };
        if !fits {
            return Err(format!("“{}”: a step opens nothing (\"\"), the Porch (\"porch\"), or a task an agent may see (sioul:task/<uid>); not “{}”.", step.title, one_line(&step.open)));
        }
    }
    Ok(())
}

/// The change asked of the routine `id` (none: a new one) by `given` (its
/// fields; none: taken out), checked. None when it changes nothing.
pub(super) fn asked(s: &Session, id: Option<&str>, given: Option<&Map<String, Value>>) -> Result<Option<Asked>, String> {
    let found = match id {
        Some(id) => Some(s.config.routines.iter().find(|r| r.id == id).ok_or_else(|| format!("No routine “{}”: routines gives their ids.", one_line(id)))?),
        None => None,
    };
    let Some(given) = given else {
        let old = found.ok_or("A routine to take out is named by its id.")?;
        return Ok(Some(Asked { id: old.id.clone(), routine: None, line: s.say("agent-routine-taken-out", &[("title", one_line(&old.title))]) }));
    };
    let blank = Routine::default();
    let base = found.unwrap_or(&blank);
    let changed = super::fields::changed("routine", &routine_record(base), given)?;
    if changed.is_empty() && found.is_some() {
        return Ok(None);
    }
    let mut routine: Routine = patched("routine", base, &changed)?;
    checked(s, found, &mut routine)?;
    let key = match found {
        Some(old) => {
            routine.id.clone_from(&old.id);
            "agent-routine-changed"
        }
        None => {
            // Its id made from its title, as the window makes one: never the admin window's.
            let taken: Vec<String> = s.config.routines.iter().map(|r| r.id.clone()).chain(std::iter::once("admin".to_string())).collect();
            routine.id = sioul_core::projects::new_id(&routine.title, &taken);
            "agent-routine-made"
        }
    };
    let line = s.say(key, &[("title", one_line(&routine.title))]);
    Ok(Some(Asked { id: routine.id.clone(), routine: Some(routine), line }))
}

/// The change written into the configuration at `path`, under its lock, as
/// the Routines page writes it (`routines::change`): the routine in its
/// place, or at the end when new, or taken out; said in the window with
/// Undo. The sentence said; none when the file did not change.
pub(super) fn written(path: &Path, asked: &Asked) -> Result<Option<String>, String> {
    super::settings::change_and_say(
        path,
        || {
            sioul_core::routines::change(path, |list| match &asked.routine {
                Some(routine) => match list.iter_mut().find(|r| r.id == asked.id) {
                    Some(place) => *place = routine.clone(),
                    None => list.push(routine.clone()),
                },
                None => list.retain(|r| r.id != asked.id),
            })
        },
        |_| asked.line.clone(),
    )
}

/// The answer once written: the sentence, and the routine as it is.
fn answer(asked: Option<Asked>, written: Option<String>) -> Answer {
    let fields = asked.as_ref().and_then(|a| a.routine.as_ref()).map_or(Value::Null, |r| Value::Object(routine_record(r)));
    let id = asked.map(|a| a.id).unwrap_or_default();
    Answer { text: super::settings::told(written.clone()), data: json!({ "routine": id, "changed": written.is_some(), "fields": fields }) }
}

/// The routines Sioul offers (chores-routines §4.9, step R4), each said
/// whole and whether it is taken already (a task an agent may see carries its
/// id, `tasks::PRESET`). Read only.
pub fn routine_presets(s: &Session, _args: &Args) -> Result<Answer, String> {
    let loaded = Loaded::read(&s.config);
    let consent = super::access::of(s, &loaded);
    let seen: Vec<sioul_core::tasks::Task> = loaded.tasks.iter().filter(|t| consent.allows(&links::task_uri(&t.uid))).cloned().collect();
    let taken = sioul_core::routines::taken(&seen);
    let word = |key: String| s.tr.text(&key, None);
    let first_of = first_days(s, &loaded.tasks, &sioul_core::zone::now());
    let mut lines = Vec::new();
    let mut out = Vec::new();
    for preset in sioul_core::routines::shipped() {
        let title = word(format!("routine-preset-{}", preset.id));
        let rhythm = match (preset.rhythm.as_str(), preset.since_done, preset.winter) {
            ("when-wanted", _, _) => "when wanted".to_string(),
            (unit, true, winter) if winter > 0 => format!("every {} to {winter} {unit} periods since the last time, by the season", preset.every.max(1)),
            (unit, true, _) => format!("every {} {unit} periods since the last time", preset.every.max(1)),
            (unit, false, _) => format!("{unit}, every {}", preset.every.max(1)),
        };
        let is_taken = taken.contains(&preset.id);
        let first = first_of(&preset).filter(|_| !is_taken);
        lines.push(format!("{} <{}>: {rhythm}, {} min{}{}.", one_line(&title), preset.id, preset.minutes, if preset.long > 0 { format!(" or {}", preset.long) } else { String::new() }, match first.filter(|_| !is_taken) {
            Some(day) => format!(", first run {day} if added now"),
            None if is_taken => ", taken".to_string(),
            None => String::new(),
        }));
        let steps: Vec<Value> = preset.steps.iter().enumerate().map(|(n, st)| json!({ "title": word(format!("routine-preset-{}-step-{}", preset.id, n + 1)), "minutes": st[0], "wait": st[1], "at_most": st[2] })).collect();
        let items: Vec<String> = (1..=preset.items).map(|n| word(format!("routine-preset-{}-item-{n}", preset.id))).collect();
        out.push(json!({
            "preset": preset.id, "title": title, "group": preset.group, "group_title": word(format!("routine-group-{}", preset.group)),
            "rhythm": preset.rhythm, "every": preset.every, "since_done": preset.since_done, "every_winter": preset.winter,
            "tight": if preset.tight.is_empty() { "waits" } else { preset.tight.as_str() }, "minutes": preset.minutes, "long": preset.long,
            "home": preset.home, "home_steps": preset.home_steps, "area": preset.area, "daylight": preset.daylight, "steps": steps, "items": items, "list": preset.list, "form": preset.form, "taken": is_taken, "first": first,
        }));
    }
    Ok(Answer { text: lines.join("\n"), data: json!({ "presets": out }) })
}

/// The day of an offered routine's first run, were it added now
/// (`runs::first_day`), as the window's row says it: counted over every
/// routine, those kept from agents too, which are never named by it.
fn first_days(s: &Session, tasks: &[sioul_core::tasks::Task], now: &jiff::Zoned) -> impl Fn(&sioul_core::routines::Shipped) -> Option<jiff::civil::Date> + use<> {
    use sioul_core::runs;
    // The plan's own settings: the days off and today's hours left, as the window's.
    let settings = super::read::Desk::read(s).settings;
    let load = runs::load(tasks, settings.default_estimate, now.date(), runs::AHEAD, &Default::default());
    let (south, today) = (sioul_core::tasks::south_of(&s.config), now.date());
    move |preset| runs::first_day(preset, &load, south, today, &runs::fits(&settings, &preset.area))
}

/// A routine Sioul offers taken, as « Proposées » ▸ « Ajouter » takes it
/// (`routines::take`): the routine and its steps written in `list` (else the
/// list new tasks go to), each step waiting for the one before by a written
/// wait; said in the window with Undo. Refused, nothing written, when no such
/// routine is offered or things in no project are closed to agents.
fn take_preset(s: &Session, id: &str, list: Option<&str>, first: Option<jiff::civil::Date>, collections: Option<&Value>) -> Result<Answer, String> {
    if let Some((old, instead)) = sioul_core::routines::RETIRED.iter().find(|(old, _)| *old == id.trim()) {
        let instead: Vec<String> = instead.iter().map(|i| format!("“{}” <{i}>", one_line(&s.tr.text(&format!("routine-preset-{i}"), None)))).collect();
        return Err(format!("The routine “{old}” is no longer offered. Offered instead: {}. One taken earlier stays as it is. Nothing was written.", instead.join(", ")));
    }
    let preset = sioul_core::routines::shipped().into_iter().find(|p| p.id == id.trim()).ok_or_else(|| format!("No routine “{}” is offered: routine_presets gives their ids. Nothing was written.", one_line(id)))?;
    let loaded = Loaded::read(&s.config);
    let consent = super::access::of(s, &loaded);
    super::write::may_write(&consent, &[])?;
    // Taken once (review 23 R23-8): a second take would write a second routine and its steps.
    if let Some(taken) = loaded.tasks.iter().find(|t| t.preset == preset.id && t.parent().is_none() && consent.allows(&links::task_uri(&t.uid))) {
        return Err(format!("“{}” is taken already: {}. Nothing was written.", one_line(&s.tr.text(&format!("routine-preset-{}", preset.id), None)), links::task_uri(&taken.uid)));
    }
    if preset.form == sioul_core::bins::FORM {
        return take_bins(s, list, collections);
    }
    if collections.is_some() {
        return Err(format!("“collections” is for the routine “{}” alone. Nothing was written.", sioul_core::bins::PRESET));
    }
    let list = super::write::target_list(s, list)?;
    let (zone, now) = (sioul_core::zone::current(), sioul_core::zone::now());
    let today = now.date();
    if first.is_some_and(|day| day < today) {
        return Err("“first” is a day already past. Nothing was written.".into());
    }
    if first.is_some() && preset.rhythm == "when-wanted" {
        return Err("This routine is done when wanted: it has no first day (“first”); call_template opens its turn. Nothing was written.".into());
    }
    let south = sioul_core::tasks::south_of(&s.config);
    let chosen = first;
    let first = first.or_else(|| first_days(s, &loaded.tasks, &now)(&preset));
    let mut files = sioul_core::routines::take(&preset, &s.tr, &mut sioul_core::vdir::new_name, south, first.unwrap_or(today), &zone, &now)?;
    // A day given is the person's choice: « Étaler » never moves it.
    if let (Some(day), Some(root)) = (chosen, files.first_mut()) {
        root.1 = sioul_core::runs::first_chosen(&root.1, day, &zone, &now).map_err(|e| sioul_core::runs::refusal(&s.tr, e))?;
    }
    let mut written: Vec<sioul_core::agentwrites::FileChange> = Vec::new();
    for (_, text) in &files {
        let path = super::write::free_item(sioul_core::tasks::new_path(&list), || sioul_core::tasks::new_path(&list));
        if let Err(e) = sioul_core::vdir::write_item(&path, text) {
            // A failure halfway takes back what was written (review 23 R23-8): all or nothing.
            for done in &written {
                let _ = crate::files::remove_file(&done.path);
            }
            return Err(format!("{e} Nothing was kept."));
        }
        written.push(sioul_core::agentwrites::FileChange { path, before: None, after: Some(text.clone()) });
    }
    let title = s.tr.text(&format!("routine-preset-{}", preset.id), None);
    super::items::say_in_window(s.say("agent-routine-made", &[("title", one_line(&title))]), written);
    let uid = files.first().map(|(uid, _)| uid.clone()).unwrap_or_default();
    let uri = links::task_uri(&uid);
    let when = first.map(|day| format!(" First run: {day}.")).unwrap_or_default();
    Ok(Answer { text: format!("{}  [{uid}]  <{uri}>, {} steps.{when}", title, files.len() - 1), data: json!({ "preset": preset.id, "first": first, "uid": uid, "uri": uri, "list": format!("{}/{}", list.account, list.id), "steps": files[1..].iter().map(|(u, _)| links::task_uri(u)).collect::<Vec<_>>() }) })
}

/// The bins taken through their form « Collectes » (`bins::make`): the
/// collection days (a feed's address, or each stream by hand) make an agenda,
/// the two routines and the two rules that call them; refused before anything
/// is written when the form lacks something, while "Turn rules on" is closed
/// (the two rules are on), or, with `fine`, while "Reminders that ring" is.
/// Said in the window with one Undo (the files, the rules, the settings).
fn take_bins(s: &Session, list: Option<&str>, collections: Option<&Value>) -> Result<Answer, String> {
    use sioul_core::agents::{Access, Protection};
    let given = collections.ok_or("The bins need “collections”: either {feed: the town's calendar address} or {streams: [{name, weekday 1–7, fortnight, next_week, at \"04:00\"}]}, with out_from (\"19:00\", the day before), back_by (\"10:00\") and fine (a reminder that rings « Rentrer » 30 min before). Nothing was written.")?;
    let form: sioul_core::bins::Form = serde_json::from_value(given.clone()).map_err(|e| format!("“collections” does not read: {e}. Nothing was written."))?;
    if let Some(word) = form.refusal() {
        return Err(format!("{} Nothing was written.", s.tr.text(word, None)));
    }
    let access = Access::of(&s.config);
    // The collection days make an agenda and its events: refused while the agenda is closed to
    // agents, or read only for them, as add_event and add_calendar are (review 25 R25-11).
    if let Some(refused) = super::reach::type_refusal("agenda", true, &access) {
        return Err(format!("{refused} The bins make an agenda of the collection days. Nothing was written."));
    }
    if !access.opens(Protection::RulesOn) {
        return Err(super::reach::closed(Protection::RulesOn) + " The bins are called by two rules. Nothing was written.");
    }
    if form.fine && !access.opens(Protection::Ring) {
        return Err(super::reach::closed(Protection::Ring) + " Nothing was written.");
    }
    let list = super::write::target_list(s, list)?;
    // The configuration is written only to subscribe to a town's feed: the days typed by hand
    // write none, so they ask for no sealed store (L7 of the final pass).
    let config_path = if form.feed.trim().is_empty() { s.config_path.clone() } else { super::settings::writable_config(s)? };
    let rules_path = sioul_core::wiring::store::path();
    let (rules_before, config_before) = (crate::files::read_to_string(&rules_path).ok(), crate::files::read_to_string(&config_path).ok());
    let places = sioul_core::bins::Places { list: &list, config_path: &config_path, config: &s.config, rules_path: &rules_path, by: sioul_core::wiring::store::BY_AGENT };
    let (zone, now) = (sioul_core::zone::current(), sioul_core::zone::now());
    let made = sioul_core::bins::make(&form, &places, &s.tr, false, &mut sioul_core::vdir::new_name, &zone, &now).map_err(|e| format!("{e} Nothing was kept."))?;
    let mut files = made.files.clone();
    // The agenda it made goes with its Undo once empty, as the window's Undo takes it (review 25 R25-12).
    if let Some((account, id)) = made.agenda.split_once('/')
        && let Some(calendar) = sioul_core::vdir::every_collection(sioul_core::vdir::Kind::Calendars).into_iter().find(|c| c.account == account && c.id == id)
    {
        // Marked as made by this change, and only when it is this device's own (review 26 R26-1).
        files.extend(sioul_core::agentwrites::FileChange::made_collection(&calendar));
    }
    files.push(sioul_core::agentwrites::FileChange::of(&rules_path, rules_before));
    if !made.subscribed.is_empty() {
        files.push(sioul_core::agentwrites::FileChange::of(&config_path, config_before));
    }
    super::items::say_in_window(s.tr.text("bins-made", None), files);
    let agenda = if made.agenda.is_empty() { format!("{}/{}", sioul_core::subscribed::ACCOUNT, made.subscribed) } else { made.agenda.clone() };
    let tasks: Vec<String> = made.tasks.iter().map(|u| links::task_uri(u)).collect();
    Ok(Answer {
        text: format!("{} Agenda {agenda}; tasks {}; rules {}.", s.tr.text("bins-made", None), tasks.join(", "), made.rules.join(", ")),
        data: json!({ "preset": sioul_core::bins::PRESET, "agenda": agenda, "subscribed": made.subscribed, "tasks": tasks, "rules": made.rules, "events": made.files.len().saturating_sub(2) }),
    })
}

/// Adds a routine, every field in `fields`; or one Sioul offers (`preset`).
pub fn add_routine(s: &Session, args: &Args) -> Result<Answer, String> {
    if let Some(preset) = args.text("preset")? {
        return take_preset(s, &preset, args.text("list")?.as_deref(), args.date("first")?, args.raw("collections"));
    }
    if args.has("first") {
        return Err("“first” goes with “preset”: the day of an offered routine's first run. Nothing was written.".into());
    }
    let given = super::fields::given(args)?.ok_or("add_routine needs “fields”: its title, and its steps (step), each {title, minutes, open}.")?;
    // It writes a task in no project: refused before anything is written while those are closed (review 24 R24-18).
    let loaded = Loaded::read(&s.config);
    super::write::may_write(&super::access::of(s, &loaded), &[])?;
    let asked = asked(s, None, Some(&given))?;
    let path = super::settings::writable_config(s)?;
    // The sequence is a routine at once (R7): a task « quand je veux » whose checklist is its steps, written with it.
    let (said, task) = match asked.clone() {
        Some(asked) => add_converted(s, &path, asked)?,
        None => (None, None),
    };
    let mut answered = answer(asked, said);
    answered.data["task"] = json!(task);
    Ok(answered)
}

/// Changes a routine's fields, merged over it.
pub fn update_routine(s: &Session, args: &Args) -> Result<Answer, String> {
    // A routine that is a task (R7): as update_task.
    if let Some(map) = as_task(s, args)? {
        return super::items::update_task(s, &Args::of(&map));
    }
    let id = args.needed("routine")?;
    let given = super::fields::given(args)?.ok_or("update_routine needs “fields”, as routines gives them.")?;
    let Some(asked) = asked(s, Some(&id), Some(&given))? else {
        return Ok(Answer { text: super::settings::told(None), data: json!({ "routine": id, "changed": false }) });
    };
    let path = super::settings::writable_config(s)?;
    let said = written(&path, &asked)?;
    Ok(answer(Some(asked), said))
}

/// Takes a routine out, as the Routines page does.
pub fn delete_routine(s: &Session, args: &Args) -> Result<Answer, String> {
    // A routine that is a task (R7): as delete_task.
    if let Some(map) = as_task(s, args)? {
        return super::items::delete_task(s, &Args::of(&map));
    }
    let id = args.needed("routine")?;
    let asked = asked(s, Some(&id), None)?;
    let path = super::settings::writable_config(s)?;
    let said = match &asked {
        Some(asked) => written(&path, asked)?,
        None => None,
    };
    Ok(answer(asked, said))
}
