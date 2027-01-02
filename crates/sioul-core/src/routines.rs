// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Step by step (« Pas à pas »; docs/tasks.md, "Step by step"; once named
//! Routines): a sequence of steps played one at a time, the next one said
//! before it comes, so nothing is decided while doing (Routinery). A step
//! given minutes has a timer, one without has none: a countdown is pressure
//! for someone who avoids demands (docs/research/protected-time.md, KT24).
//! Moving on when a step's time is up is each sequence's choice: it helps
//! some and pressures others. Skipping costs nothing and is never counted.
//! Kept in the configuration (`[[routine]]`), so they travel with your
//! settings. A task's own steps play the same way, nothing written.

use serde::{Deserialize, Serialize};

/// One step: what, for how long, and what it opens (`porch`, `sioul:task/<UID>`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    /// What to do in this step, shown while it lasts.
    pub title: String,
    /// Its minutes, for a timer; 0, none: Done moves on. An older Sioul (up
    /// to 0.5.x) plays a step of 0 minutes as one whose time is up at once,
    /// asking "done, or a few more minutes?".
    #[serde(default)]
    pub minutes: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub open: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Routine {
    /// Stable identifier used to keep this routine and its steps distinct.
    pub id: String,
    /// Name shown when choosing or running this routine.
    pub title: String,
    /// The next step starts by itself when a step's time is up.
    #[serde(default)]
    pub auto: bool,
    /// The ordered timed steps in this routine (`[[routine.step]]`).
    #[serde(default, rename = "step")]
    pub steps: Vec<Step>,
    /// The routine (a task « quand je veux ») this sequence became (chores-routines
    /// R7, `sequence_task`), by its UID; "" while it is not converted. The entry is
    /// kept for a device of the sharing that runs an older Sioul, which plays it
    /// still; a newer one lists the routine instead.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub converted: String,
}

/// The UID of the routine a sequence becomes (R7): made from the sequence's
/// id alone, so that two devices converting it make one task.
pub fn sequence_uid(id: &str) -> String {
    let safe: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c.to_ascii_lowercase() } else { '-' }).collect();
    format!("sioul-sequence-{safe}")
}

/// A checklist item as a sequence's step reads (`parse_steps`'s form), what it
/// opens at its end between angle brackets: « `10 min Ouvrir le Porche <porch>` ».
fn item_of(step: &Step) -> String {
    let words = steps_text(std::slice::from_ref(step));
    if step.open.is_empty() { words } else { format!("{words} <{}>", step.open) }
}

/// A step read from a checklist item (`item_of`'s form).
fn step_of_item(text: &str) -> Step {
    let text = text.trim();
    match text.strip_suffix('>').and_then(|t| t.rsplit_once(" <")) {
        Some((words, open)) if !open.contains(char::is_whitespace) => Step { open: open.to_string(), ..item_step(words) },
        _ => item_step(text),
    }
}

/// A checklist item's words as a step: minutes only from a duration said
/// first with its unit (« 10 min … », « 10min … », « 1 h … », the form
/// `item_of` writes), never from a bare number, at the start or at the end
/// (« Relire le chapitre 3 », « Appeler le 15 »: review 24 R24-15).
fn item_step(line: &str) -> Step {
    let words: Vec<&str> = line.split_whitespace().collect();
    let unit = |w: &str| matches!(w.to_lowercase().as_str(), "min" | "mn" | "minutes" | "minute" | "h" | "heure" | "heures" | "hour" | "hours");
    let said = |number: &str, unit_word: &str| -> Option<u32> {
        let n: u32 = number.trim_start_matches('~').parse().ok()?;
        if matches!(unit_word.to_lowercase().as_str(), "h" | "heure" | "heures" | "hour" | "hours") { n.checked_mul(60) } else { Some(n) }
    };
    if let Some(first) = words.first() {
        let bare = first.trim_start_matches('~');
        let digits: String = bare.chars().take_while(char::is_ascii_digit).collect();
        let rest = &bare[digits.len()..];
        let found = if !digits.is_empty() && !rest.is_empty() && unit(rest) {
            said(&digits, rest).map(|m| (m, 1))
        } else if !digits.is_empty() && rest.is_empty() && words.get(1).is_some_and(|w| unit(w)) {
            said(&digits, words[1]).map(|m| (m, 2))
        } else {
            None
        };
        if let Some((minutes, skip)) = found {
            let title = words[skip.min(words.len())..].join(" ");
            if !title.is_empty() {
                return Step { title, minutes, open: String::new() };
            }
        }
    }
    Step { title: line.to_string(), minutes: 0, open: String::new() }
}

/// A sequence « Pas à pas » as the routine it becomes (chores-routines §7,
/// R7): a task « quand je veux », at rest, its steps its checklist one line a
/// step (minutes kept as the line's words, what it opens at its end), « moves
/// on by itself » as `PLAY_AUTO_CONCEPT`, its UID `sequence_uid`. Stamped at
/// `now`.
pub fn sequence_task(routine: &Routine, zone: &jiff::tz::TimeZone, now: &jiff::Zoned) -> Result<(String, String), String> {
    let notes = routine.steps.iter().map(|s| format!("- [ ] {}", item_of(s))).collect::<Vec<_>>().join("\n");
    let minutes: u32 = routine.steps.iter().map(|s| s.minutes).sum();
    let edit = crate::tasks::TaskEdit { title: routine.title.clone(), notes, rhythm: crate::tasks::Rhythm::WhenWanted, play_auto: routine.auto, estimate: minutes, ..crate::tasks::TaskEdit::default() };
    let uid = sequence_uid(&routine.id);
    Ok((uid.clone(), crate::tasks::new_task(&edit, &uid, zone, now)?))
}


/// "10 min Open the Porch", "Open the Porch 10", "Open the Porch ~10m", "Make tea (5)": one step a line.
pub fn parse_steps(text: &str) -> Vec<Step> {
    text.lines().map(str::trim).filter(|l| !l.is_empty()).map(parse_step).collect()
}

fn minutes_word(word: &str) -> Option<u32> {
    let word = word.trim_matches(|c: char| c == '~' || c == '(' || c == ')' || c == ',');
    let lower = word.to_lowercase();
    let digits: String = lower.chars().take_while(char::is_ascii_digit).collect();
    let rest = &lower[digits.len()..];
    let number: u32 = digits.parse().ok()?;
    match rest {
        "" | "m" | "min" | "mn" | "minutes" | "minute" => Some(number),
        "h" => number.checked_mul(60),
        _ => None,
    }
}

fn parse_step(line: &str) -> Step {
    let words: Vec<&str> = line.split_whitespace().collect();
    // At the start: "10 min …", "10min …", "~10m …".
    if let Some(first) = words.first().and_then(|w| minutes_word(w)) {
        let skip = if words.get(1).is_some_and(|w| matches!(w.to_lowercase().as_str(), "min" | "mn" | "minutes" | "minute")) { 2 } else { 1 };
        let title = words[skip.min(words.len())..].join(" ");
        if !title.is_empty() {
            return Step { title, minutes: first, open: String::new() };
        }
    }
    // At the end: "… 10", "… 10 min", "… ~10m", "… (5)".
    let n = words.len();
    if n >= 2 && matches!(words[n - 1].to_lowercase().as_str(), "min" | "mn" | "minutes" | "minute")
        && let Some(minutes) = minutes_word(words[n - 2])
    {
        return Step { title: words[..n - 2].join(" "), minutes, open: String::new() };
    }
    if n >= 2
        && let Some(minutes) = minutes_word(words[n - 1])
    {
        return Step { title: words[..n - 1].join(" "), minutes, open: String::new() };
    }
    // No minutes said: no timer (design 11.4, part 2; until 13 December 2026, five minutes).
    Step { title: line.to_string(), minutes: 0, open: String::new() }
}

/// The steps as one line each, as the form shows them: "10 min Open the Porch",
/// a step without a timer by its words alone.
pub fn steps_text(steps: &[Step]) -> String {
    steps.iter().map(|s| if s.minutes == 0 { s.title.clone() } else { format!("{} min {}", s.minutes, s.title) }).collect::<Vec<_>>().join("\n")
}

/// The routines as the configuration holds them now, changed by `change` and
/// written back, the whole under the file's lock, which the sharing takes
/// too: a routine another device's change brought in meanwhile is never
/// written over with an older list.
pub fn change(config_path: &std::path::Path, change: impl FnOnce(&mut Vec<Routine>)) -> Result<(), String> {
    #[derive(Deserialize, Default)]
    struct Listed {
        #[serde(default)]
        routine: Vec<Routine>,
    }
    crate::filelock::with_lock(config_path, || {
        let fail = |e: String| format!("{}: {e}", config_path.display());
        let text = match crate::files::read_to_string(config_path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(fail(e.to_string())),
        };
        let mut routines = toml::from_str::<Listed>(&text).map_err(|e| fail(e.to_string()))?.routine;
        change(&mut routines);
        save(config_path, &routines)
    })
}

/// What became of each sequence, kept in the configuration's own table
/// `[sequences]` (review 24 R24-2, R24-3): `<id> = "converted"` once made a
/// routine, `"kept"` once the person undid that. It outlives `converted` on
/// the entry, which an older Sioul's writer drops when it saves any sequence,
/// and travels with the settings as an entry of its own: a sequence converted
/// or kept is never converted again, on any device. An older Sioul keeps the
/// table as it keeps every key it does not know.
pub const STATES: &str = "sequences";
/// A sequence made a routine (`STATES`).
pub const CONVERTED: &str = "converted";
/// A sequence whose conversion was undone: it stays a sequence (`STATES`).
pub const KEPT: &str = "kept";

/// The states `[sequences]` says, by the sequence's id, from a configuration's text.
pub fn states_of(text: &str) -> std::collections::BTreeMap<String, String> {
    let Ok(doc) = text.parse::<toml_edit::DocumentMut>() else { return Default::default() };
    doc.get(STATES).and_then(|t| t.as_table_like()).map(|t| t.iter().filter_map(|(k, v)| v.as_str().map(|v| (k.to_string(), v.to_string()))).collect()).unwrap_or_default()
}

/// The states at `config_path` now; none when it is not there or does not read.
pub fn states(config_path: &std::path::Path) -> std::collections::BTreeMap<String, String> {
    crate::files::read_to_string(config_path).map(|t| states_of(&t)).unwrap_or_default()
}

/// The sequences still to be made routines: not marked on their entry, not
/// said converted or kept in `[sequences]`, with steps.
pub fn waiting<'a>(sequences: &'a [Routine], states: &std::collections::BTreeMap<String, String>) -> Vec<&'a Routine> {
    sequences.iter().filter(|r| r.converted.is_empty() && !states.contains_key(&r.id) && !r.steps.is_empty()).collect()
}

/// The sequences still played as sequences (listed, played by the window and
/// MCP): neither marked converted on their entry nor in `[sequences]`.
pub fn unconverted<'a>(sequences: &'a [Routine], states: &std::collections::BTreeMap<String, String>) -> Vec<&'a Routine> {
    sequences.iter().filter(|r| r.converted.is_empty() && states.get(&r.id).is_none_or(|s| s != CONVERTED)).collect()
}

/// Sequences marked made routines (`converted`: each entry's mark its
/// routine's UID, `[sequences]` « converted »), or kept as sequences (the
/// marks taken off, `[sequences]` « kept »), in one write under the file's lock.
pub fn mark(config_path: &std::path::Path, marks: &[(String, String)], converted: bool) -> Result<(), String> {
    crate::filelock::with_lock(config_path, || {
        let fail = |e: String| format!("{}: {e}", config_path.display());
        let text = match crate::files::read_to_string(config_path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(fail(e.to_string())),
        };
        #[derive(Deserialize, Default)]
        struct Listed {
            #[serde(default)]
            routine: Vec<Routine>,
        }
        let mut routines = toml::from_str::<Listed>(&text).map_err(|e| fail(e.to_string()))?.routine;
        for routine in routines.iter_mut() {
            if let Some((_, uid)) = marks.iter().find(|(id, _)| *id == routine.id) {
                routine.converted = if converted { uid.clone() } else { String::new() };
            }
        }
        let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| fail(e.to_string()))?;
        if !doc.contains_key(STATES) {
            doc.insert(STATES, toml_edit::Item::Table(toml_edit::Table::new()));
        }
        let table = doc[STATES].as_table_mut().ok_or_else(|| fail(format!("{STATES} is not a table")))?;
        for (id, _) in marks {
            table.insert(id, toml_edit::value(if converted { CONVERTED } else { KEPT }));
        }
        let temporary = config_path.with_extension("toml.new");
        crate::files::write(&temporary, doc.to_string()).and_then(|()| crate::files::rename(&temporary, config_path)).map_err(|e| fail(e.to_string()))?;
        save_locked(config_path, &routines)
    })
}

/// The sequences as the configuration at `config_path` holds them now; none
/// when it is not there yet.
pub fn read_from(config_path: &std::path::Path) -> Result<Vec<Routine>, String> {
    #[derive(Deserialize, Default)]
    struct Listed {
        #[serde(default)]
        routine: Vec<Routine>,
    }
    match crate::files::read_to_string(config_path) {
        Ok(text) => toml::from_str::<Listed>(&text).map(|l| l.routine).map_err(|e| format!("{}: {e}", config_path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("{}: {e}", config_path.display())),
    }
}

/// The routines written back into the configuration, the rest of it as
/// written, read and written under the file's lock.
pub fn save(config_path: &std::path::Path, routines: &[Routine]) -> Result<(), String> {
    crate::filelock::with_lock(config_path, || save_locked(config_path, routines))
}

fn save_locked(config_path: &std::path::Path, routines: &[Routine]) -> Result<(), String> {
    let fail = |e: String| format!("{}: {e}", config_path.display());
    // No configuration yet: it is made. One there but unreadable (its rights, an
    // encoding other than UTF-8) or not TOML is left alone: written over, every setting would go.
    let text = match crate::files::read_to_string(config_path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(fail(e.to_string())),
    };
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| fail(e.to_string()))?;
    doc.remove("routine");
    if !routines.is_empty() {
        let mut list = toml_edit::ArrayOfTables::new();
        for routine in routines {
            let mut table = toml_edit::Table::new();
            table["id"] = toml_edit::value(&routine.id);
            table["title"] = toml_edit::value(&routine.title);
            if routine.auto {
                table["auto"] = toml_edit::value(true);
            }
            if !routine.converted.is_empty() {
                table["converted"] = toml_edit::value(&routine.converted);
            }
            let mut steps = toml_edit::ArrayOfTables::new();
            for step in &routine.steps {
                let mut s = toml_edit::Table::new();
                s["title"] = toml_edit::value(&step.title);
                s["minutes"] = toml_edit::value(i64::from(step.minutes));
                if !step.open.is_empty() {
                    s["open"] = toml_edit::value(&step.open);
                }
                steps.push(s);
            }
            table.insert("step", toml_edit::Item::ArrayOfTables(steps));
            list.push(table);
        }
        doc.insert("routine", toml_edit::Item::ArrayOfTables(list));
    }
    let temporary = config_path.with_extension("toml.new");
    crate::files::write(&temporary, doc.to_string()).and_then(|()| crate::files::rename(&temporary, config_path)).map_err(|e| format!("{}: {e}", config_path.display()))
}

// ---------------------------------------------------------------- the routines Sioul offers

/// One routine Sioul offers (chores-routines §4.9, step R4), as
/// `data/routines.toml` holds it; its words in the language packs
/// (`routine-preset-<id>`, `-step-<n>`, `-item-<n>`, `-list`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Shipped {
    pub id: String,
    /// Its group in the offered list: linen, everyday, deep, house, kitchen, body, outside, papers.
    pub group: String,
    /// "when-wanted", or "daily", "weekly", "monthly" with `every`.
    pub rhythm: String,
    #[serde(default)]
    pub every: u32,
    /// The delay in winter, `every` being the summer one (since-done only).
    #[serde(default)]
    pub winter: u32,
    /// Counted from the last time done (a delay), not on fixed dates.
    #[serde(default)]
    pub since_done: bool,
    /// What an undone turn does: "waits" (unsaid), "skips", "adds".
    #[serde(default)]
    pub tight: String,
    /// The short length, and the long one (0: none), minutes.
    pub minutes: u32,
    #[serde(default)]
    pub long: u32,
    /// At the person's home.
    #[serde(default)]
    pub home: bool,
    /// What it is for: "household", "admin", "leisure", or "" (nothing said).
    #[serde(default)]
    pub area: String,
    /// Only by daylight (« De jour »).
    #[serde(default)]
    pub daylight: bool,
    /// Its steps: [minutes, wait before the next one, longest wait or 0].
    #[serde(default)]
    pub steps: Vec<[u32; 3]>,
    /// Its steps done at home, by their number from 1, when the routine is not.
    #[serde(default)]
    pub home_steps: Vec<usize>,
    /// How many items its checklist holds.
    #[serde(default)]
    pub items: usize,
    /// A checklist heading of its own (`-list`), its items the person's.
    #[serde(default)]
    pub list: bool,
    /// A form it opens rather than being taken alone (`bins::FORM`): "" none.
    #[serde(default)]
    pub form: String,
}

/// The routines Sioul offers, in their order (`data/routines.toml`).
pub fn shipped() -> Vec<Shipped> {
    #[derive(Deserialize)]
    struct File {
        routine: Vec<Shipped>,
    }
    toml::from_str::<File>(include_str!("../data/routines.toml")).map(|f| f.routine).unwrap_or_default()
}

/// The routines no longer offered, each with those offered in its stead. A
/// task taken from one keeps its id, its words and its turns; the offer
/// does not count it as one of the new ones. Never used again as an id.
pub const RETIRED: &[(&str, &[&str])] = &[
    ("hand-wash", &["hand-laundry"]),
    ("clean-house", &["daily-clean", "clean-toilet", "clean-kitchen", "wash-floors", "clean-shower", "bathroom-sink", "dusting"]),
    ("vacuum", &["daily-clean"]),
    ("clean-bathroom", &["bathroom-sink", "clean-shower", "clean-toilet"]),
];

/// The ids of the offered routines already taken among `tasks` (`tasks::PRESET`).
pub fn taken(tasks: &[crate::tasks::Task]) -> std::collections::BTreeSet<String> {
    tasks.iter().filter(|t| !t.preset.is_empty() && t.parent().is_none()).map(|t| t.preset.clone()).collect()
}

/// A routine offered, as the person's own (chores-routines §4.9): the
/// routine's task with its rhythm (starting `today` when it has one), its
/// lengths, place, domain, what an undone turn does, its checklist, marked
/// with the id it came from (`tasks::PRESET`); then each of its steps, a task
/// under it, each waiting for the one before by a written wait (its gap, its
/// longest time), which the person may untie. `uid` makes each new task's
/// UID; `south`: the seasons of the person's home are the south's. Every
/// file as (UID, text), the routine's first. Its words in `tr`'s language.
pub fn take(preset: &Shipped, tr: &crate::i18n::Translator, uid: &mut dyn FnMut() -> String, south: bool, today: jiff::civil::Date, zone: &jiff::tz::TimeZone, now: &jiff::Zoned) -> Result<Vec<(String, String)>, String> {
    use crate::tasks::{Gap, Rhythm, TaskEdit, Tight};
    // One taken through its form (the bins: the collection days first, `bins::make`).
    if !preset.form.is_empty() {
        return Err(tr.text("routine-needs-form", None));
    }
    let word = |suffix: &str| tr.text(&format!("routine-preset-{}{suffix}", preset.id), None);
    let home = || Some(crate::location::Place { mine: vec!["home".into()], ..crate::location::Place::default() });
    let mut notes = Vec::new();
    if preset.list {
        notes.push(word("-list"));
    }
    for n in 1..=preset.items {
        notes.push(format!("- [ ] {}", word(&format!("-item-{n}"))));
    }
    let when_wanted = preset.rhythm == "when-wanted";
    let edit = TaskEdit {
        title: word(""),
        notes: notes.join("\n"),
        estimate: preset.minutes,
        estimate_long: preset.long,
        start: if when_wanted { String::new() } else { today.to_string() },
        repeat: if when_wanted { String::new() } else { preset.rhythm.clone() },
        every: if when_wanted { 0 } else { preset.every.max(1) },
        rhythm: if when_wanted { Rhythm::WhenWanted } else if preset.since_done { Rhythm::SinceDone } else { Rhythm::Fixed },
        every_winter: if preset.since_done { preset.winter } else { 0 },
        south: south && preset.since_done && preset.winter > 0,
        tight: Tight::parse(&preset.tight),
        area: preset.area.clone(),
        place: if preset.home { home() } else { None },
        daylight: preset.daylight,
        ..TaskEdit::default()
    };
    let root = uid();
    let text = crate::tasks::new_task(&edit, &root, zone, now)?;
    let text = crate::tasks::replace_lines(&text, |l| crate::lines::name(l) == crate::tasks::PRESET, vec![format!("{}:{}", crate::tasks::PRESET, preset.id)], now)?;
    let mut out = vec![(root.clone(), text)];
    let mut before: Option<(usize, [u32; 3])> = None;
    for (n, step) in preset.steps.iter().enumerate() {
        let here = preset.home || preset.home_steps.contains(&(n + 1));
        // Its domain is the routine's (review 23 R23-6): the wash's steps are laid in the hours of « Ménage ».
        let edit = TaskEdit { title: word(&format!("-step-{}", n + 1)), estimate: step[0], parent: root.clone(), sort_order: Some(i64::try_from(n).unwrap_or(0) * 1000), place: if here { home() } else { None }, daylight: preset.daylight, area: preset.area.clone(), ..TaskEdit::default() };
        let id = uid();
        let text = crate::tasks::new_task(&edit, &id, zone, now)?;
        // The wait before it, written in the step before (FINISHTOSTART with its GAP): one the person sees and may untie.
        if let Some((at, wait)) = before {
            let gap = Gap { minutes: i64::from(wait[1]), most: i64::from(wait[2]), ..Gap::default() };
            out[at].1 = crate::tasks::set_gap(&out[at].1, &id, gap, now)?;
        }
        out.push((id, text));
        before = Some((out.len() - 1, *step));
    }
    Ok(out)
}

// ---------------------------------------------------------------- the tab « Routines »

/// One routine's row in the tab « Routines » (chores-routines §5.1, step R5).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Row {
    pub uid: String,
    pub title: String,
    /// What its open turn asks, said: « 10 min », « environ 30 min »; "" at rest.
    pub length: String,
    /// The minutes of that (0 at rest).
    pub minutes: u32,
    /// A word on it: its rhythm today; at rest when it comes back (« revient
    /// demain », « quand je veux · la dernière fois samedi »).
    pub word: String,
    /// It has steps or a checklist: ▶ plays them.
    pub steps: bool,
    /// What ▶ plays (`played`): its open steps, then its checklist's open
    /// items; None when it has neither.
    pub play: Option<Routine>,
    /// Its turn as planned (« Prévoir… », `runs::Run`), for the panel to change; None for none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<crate::runs::Asked>,
}

/// One routine Sioul offers, as « Proposées » lists it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Offered {
    pub id: String,
    pub title: String,
    pub group: String,
    /// What it will do, before it is taken: « 10 ou 20 min · chaque jour · s'ajoute ».
    pub said: String,
    /// The form « Ajouter » opens rather than taking it (`Shipped::form`): "" none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub form: String,
    /// The day of its first run, were it added now (`runs::first_day`), and
    /// that in words: « première fois le 23 janvier »; "" for « quand je veux ».
    pub first: String,
    pub first_said: String,
}

/// The tab « Routines » as it reads now: today's open turns (the plan's
/// order is the caller's), those at rest, those stopped, and what Sioul
/// offers that is not taken; the sum of today's. Read from the tasks loaded
/// and the offered list, no file: what the window's thread may make.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct View {
    /// A routine is taken, whatever the head leaves out: the offer may be folded.
    pub any: bool,
    pub today: Vec<Row>,
    /// « Aujourd'hui · environ 1 h 05 »: the heading, with its sum.
    pub today_said: String,
    pub resting: Vec<Row>,
    pub stopped: Vec<Row>,
    pub offered: Vec<Offered>,
    /// « Le créneau des démarches » listed under « Vos démarches », ▶ alone
    /// (R7): made by Sioul from what is there each time, never recorded;
    /// shown unless the head's words, domains, categories or states leave it out.
    pub admin: bool,
    /// What « Vos démarches »'s ▶ plays, made by the caller with the plan it
    /// holds (never on the window's thread, review 24 R24-13); none here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub admin_play: Option<Routine>,
    /// Routines never done fall together, and can be spread (`runs::spread`):
    /// « 15 routines jamais faites tombent le même jour. »; "" when none do.
    pub spread: String,
}

/// What the first runs' days and the planned runs' limits are read with.
pub struct Days<'a> {
    pub tasks: &'a [crate::tasks::Task],
    pub sessions: &'a [crate::timelog::Session],
    /// The task timed now.
    pub running: Option<&'a str>,
    pub settings: &'a crate::plan::Settings,
    pub south: bool,
    pub now: &'a jiff::Zoned,
}

/// A first run's day in words: `id` ends with -today, -tomorrow or -on.
pub fn first_said(tr: &crate::i18n::Translator, id: &str, title: &str, day: jiff::civil::Date, today: jiff::civil::Date) -> String {
    let mut args = crate::i18n::args();
    args.set("title", title.to_string());
    args.set("day", tr.day_month(day));
    let end = match (day - today).get_days() {
        0 => "today",
        1 => "tomorrow",
        _ => "on",
    };
    tr.text(&format!("{id}-{end}"), Some(&args))
}

/// `view` with the day each offered routine would first be done, the limit
/// of each run planned, and whether routines never done are to be spread.
/// Read from what is loaded: no file.
pub fn with_days(mut view: View, tr: &crate::i18n::Translator, days: &Days) -> View {
    let (today, zone, estimate) = (days.now.date(), days.now.time_zone(), days.settings.default_estimate);
    let load = crate::runs::load(days.tasks, estimate, today, crate::runs::AHEAD, &Default::default());
    let presets = shipped();
    for offered in &mut view.offered {
        let Some(preset) = presets.iter().find(|p| p.id == offered.id) else { continue };
        if let Some(day) = crate::runs::first_day(preset, &load, days.south, today, &crate::runs::fits(days.settings, &preset.area)) {
            offered.first = day.to_string();
            offered.first_said = first_said(tr, "routine-tab-first", "", day, today);
        }
    }
    for row in &mut view.today {
        let Some(task) = days.tasks.iter().find(|t| t.uid == row.uid) else { continue };
        if let Some(by) = task.run.as_ref().and_then(|run| run.by) {
            let at = days.now.timestamp().as_second();
            let timing = crate::runs::timing(task, days.tasks, by, days.settings, at, zone);
            row.word = crate::runs::limit_said(tr, by, &timing, at, zone);
        }
    }
    let crowd = crate::runs::crowd(days.tasks, days.sessions, days.running, today, zone);
    if crowd > 0 && !crate::runs::spread(days.tasks, days.sessions, days.running, estimate, today, zone, days.settings).is_empty() {
        let mut args = crate::i18n::args();
        args.set("count", crowd as i64);
        view.spread = tr.text("routine-spread-line", Some(&args));
    }
    view
}

/// What ▶ plays of a routine or a task (« Pas à pas », chores-routines
/// §4.2): its open steps in their order, each opening its card, then the
/// open items of its checklist, each read as a sequence's step is (« 10 min
/// Ranger le salon »: ten minutes on its timer). None when nothing is open.
pub fn played(task: &crate::tasks::Task, tasks: &[crate::tasks::Task]) -> Option<Routine> {
    let mut steps: Vec<Step> = crate::tasks::steps_of(tasks, &task.uid).into_iter().filter(|s| s.status.is_open()).map(|s| Step { title: s.named(), minutes: 0, open: format!("sioul:task/{}", s.uid) }).collect();
    steps.extend(crate::checklist::items(&task.notes).into_iter().filter(|i| i.mark == crate::checklist::Mark::Open).map(|i| step_of_item(&i.text)));
    (!steps.is_empty()).then(|| Routine { id: format!("task:{}", task.uid), title: task.named(), auto: task.play_auto, steps, converted: String::new() })
}

/// What the tab's head asks (chores-routines §5.1): the search's words, the
/// domains ticked (None: every one), the categories ticked (any of them, or
/// `taskview::NONE` for none), and the states shown, "today" (« À faire »)
/// and "resting" (« Au repos »), the usual two when none is said; "stopped"
/// (« Arrêtées ») unfolds the stopped ones, which are listed whatever it says.
/// Domain and categories follow « Liste »'s (decided on 22 December 2026, 16o).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Narrow {
    pub words: String,
    pub areas: Option<crate::areas::Area>,
    pub categories: Vec<String>,
    pub states: Vec<String>,
}

impl Narrow {
    /// The head's choices as JSON, {words, areas: ["work", …] or null, hours, categories, states},
    /// for the tests alone: the window builds its `Narrow` from the view's display (`work::routines_shown`;
    /// review 24 R24-17). `hours`: « Selon vos heures » ticked, the domains being those the hours admit now (`said`).
    #[cfg(test)]
    pub fn of_json(text: &str, said: crate::areas::Area) -> Narrow {
        #[derive(Deserialize, Default)]
        #[serde(default)]
        struct Asked {
            words: String,
            areas: Option<Vec<String>>,
            hours: bool,
            categories: Vec<String>,
            states: Vec<String>,
        }
        let asked: Asked = serde_json::from_str(text).unwrap_or_default();
        let areas = if asked.hours { Some(said) } else { asked.areas.map(|a| crate::areas::Area::parse(&a.join("+")).unwrap_or_default()) };
        Narrow { words: asked.words, areas: areas.filter(|a| *a != crate::areas::Area::ALL), categories: asked.categories, states: asked.states }
    }

    /// A state shown: the usual two when none is said.
    fn shows(&self, state: &str) -> bool {
        if self.states.is_empty() { state != "stopped" } else { self.states.iter().any(|s| s == state) }
    }

    /// Whether a routine stays: its words, one of its domains ticked (`of`), one of its categories ticked.
    /// One taken from an offer is found by that offer's words too (`offered`, by id), as it was before it was taken.
    fn keeps(&self, task: &crate::tasks::Task, of: &crate::areas::TaskAreas, offered: &std::collections::BTreeMap<String, String>) -> bool {
        let none = crate::taskview::NONE;
        (crate::taskview::holds_words(task, &self.words) || offered.get(&task.preset).is_some_and(|said| self.held_in(said)))
            && self.areas.is_none_or(|shown| of.of(task).meets(shown))
            && (self.categories.is_empty() || self.categories.iter().any(|c| (c == none && task.categories.is_empty()) || task.categories.iter().any(|t| t.to_lowercase() == c.to_lowercase())))
    }

    /// Whether `said` holds every word searched.
    fn held_in(&self, said: &str) -> bool {
        let fold = |t: &str| crate::text::fold(t).into_iter().collect::<String>();
        let held = fold(said);
        self.words.split_whitespace().all(|w| held.contains(fold(w).as_str()))
    }

    /// Whether an offered routine stays: the words said of it (`title`), its domain ticked (one that says none, every one).
    fn keeps_offered(&self, title: &str, area: &str) -> bool {
        self.held_in(title)
            && self.areas.is_none_or(|shown| crate::areas::Area::parse(area).is_none_or(|a| a.meets(shown)))
            && self.categories.is_empty()
    }
}

/// The tab « Routines » made from `tasks` on `today` (`estimate`: the
/// settings' estimate for one that says none), in `tr`'s words, narrowed as
/// its head asks (`narrow`, the domains of each read by `of`). What waits of
/// a routine is counted as every reader counts it (`amount::now_of`, the
/// minutes worked in `sessions` off; review 23 R23-10).
#[allow(clippy::too_many_arguments)]
pub fn view(tasks: &[crate::tasks::Task], sessions: &[crate::timelog::Session], tr: &crate::i18n::Translator, today: jiff::civil::Date, estimate: u32, zone: &jiff::tz::TimeZone, narrow: &Narrow, of: &crate::areas::TaskAreas) -> View {
    use crate::tasks::Status;
    let say = |id: &str, args: &[(&str, String)]| {
        let mut a = crate::i18n::args();
        for (k, v) in args {
            // A count chooses its variant as a number (« chaque jour », « tous les 2 jours »).
            match v.parse::<i64>() {
                Ok(n) if matches!(*k, "every" | "winter" | "count") => a.set(*k, n),
                _ => a.set(*k, v.clone()),
            }
        }
        tr.text(id, Some(&a))
    };
    let length = |minutes: u32| match (minutes / 60, minutes % 60) {
        (0, m) => say("task-minutes-short", &[("minutes", m.to_string())]),
        (h, 0) => say("task-hours-short", &[("hours", h.to_string())]),
        (h, m) => say("task-hours-minutes-short", &[("hours", h.to_string()), ("minutes", format!("{m:02}"))]),
    };
    let has_steps = |t: &crate::tasks::Task| tasks.iter().any(|s| s.parent() == Some(t.uid.as_str())) || !crate::checklist::done_items(&t.notes).is_empty() || t.notes.contains("- [ ]");
    let rhythm = |t: &crate::tasks::Task| match (t.repeat.as_str(), t.every.max(1)) {
        ("", _) => tr.text("routine-tab-when-wanted", None),
        (unit, every) => say(&format!("routine-tab-every-{unit}"), &[("every", every.to_string())]),
    };
    let planned = |t: &crate::tasks::Task| t.run.as_ref().map(|r| crate::runs::Asked { note: r.note.clone(), by: r.by });
    let last = |t: &crate::tasks::Task| t.turn.and_then(|turn| jiff::Timestamp::from_second(turn.at).ok()).map(|at| say("routine-tab-last", &[("day", tr.day_short(at.to_zoned(zone.clone()).date()))]));
    // What an offer is found by: its name, its group's (« ménage ») and its steps'.
    let presets = shipped();
    let words_of: std::collections::BTreeMap<String, String> = presets
        .iter()
        .map(|p| {
            let steps = (1..=p.steps.len()).map(|n| format!("routine-preset-{}-step-{n}", p.id));
            let keys = [format!("routine-preset-{}", p.id), format!("routine-group-{}", p.group)].into_iter().chain(steps);
            (p.id.clone(), keys.map(|k| tr.text(&k, None)).collect::<Vec<_>>().join(" "))
        })
        .collect();
    let mut out = View::default();
    let mut total = 0u32;
    let mut about = false;
    let mut routines: Vec<&crate::tasks::Task> = tasks.iter().filter(|t| t.comes_back() && t.parent().is_none()).collect();
    out.any = routines.iter().any(|t| t.status.is_open() || t.status == Status::Cancelled);
    routines.retain(|t| narrow.keeps(t, of, &words_of));
    routines.sort_by_key(|a| a.title.to_lowercase());
    for t in routines {
        if t.status == Status::Cancelled {
            out.stopped.push(Row { uid: t.uid.clone(), title: t.title.clone(), word: rhythm(t), ..Row::default() });
            continue;
        }
        if !t.status.is_open() {
            continue;
        }
        let day = crate::tasks::turn_day(t);
        let open_today = !t.resting() && day.is_none_or(|d| d <= today);
        if (open_today && !narrow.shows("today")) || (!open_today && !narrow.shows("resting")) {
            continue;
        }
        if open_today {
            let usual = crate::amount::usual_of(t, estimate, today);
            let (minutes, said) = match crate::amount::now_of(t, tasks, estimate, sessions, today, zone) {
                Some(amount) => {
                    let (m, roughly) = crate::amount::rounded(&amount);
                    about |= roughly;
                    (amount.minutes, if roughly { say("routine-tab-about", &[("length", length(m))]) } else { length(m) })
                }
                None => (usual, length(usual)),
            };
            total += minutes;
            out.today.push(Row { uid: t.uid.clone(), title: t.named(), length: said, minutes, word: rhythm(t), steps: has_steps(t), play: played(t, tasks), run: planned(t) });
        } else {
            let word = if t.resting() {
                last(t).map_or_else(|| tr.text("routine-tab-when-wanted", None), |l| format!("{} · {l}", tr.text("routine-tab-when-wanted", None)))
            } else {
                match day {
                    Some(d) if d == today.tomorrow().unwrap_or(today) => tr.text("routine-tab-back-tomorrow", None),
                    Some(d) => say("routine-tab-back-on", &[("day", tr.day_short(d))]),
                    None => rhythm(t),
                }
            };
            out.resting.push(Row { uid: t.uid.clone(), title: t.named(), word, steps: has_steps(t), play: played(t, tasks), run: planned(t), ..Row::default() });
        }
    }
    let sum = length(total);
    out.today_said = if about { say("routine-tab-today-about", &[("length", sum)]) } else { say("routine-tab-today", &[("length", sum)]) };
    out.admin = narrow.shows("resting") && narrow.keeps_offered(&tr.text("routine-admin", None), "admin");
    let taken = taken(tasks);
    for preset in presets.into_iter().filter(|p| !taken.contains(&p.id)) {
        let title = tr.text(&format!("routine-preset-{}", preset.id), None);
        let group = tr.text(&format!("routine-group-{}", preset.group), None);
        if !narrow.keeps_offered(words_of.get(&preset.id).map_or("", String::as_str), &preset.area) {
            continue;
        }
        let lengths = if preset.long > 0 { say("routine-tab-lengths", &[("short", preset.minutes.to_string()), ("long", preset.long.to_string())]) } else { length(preset.minutes) };
        let rhythm = match (preset.rhythm.as_str(), preset.since_done, preset.winter) {
            _ if preset.form == crate::bins::FORM => tr.text("routine-tab-collections", None),
            ("when-wanted", _, _) => tr.text("routine-tab-when-wanted", None),
            (unit, true, w) if w > 0 => say(&format!("routine-tab-since-{unit}-season"), &[("every", preset.every.max(1).to_string()), ("winter", w.to_string())]),
            (unit, true, _) => say(&format!("routine-tab-since-{unit}"), &[("every", preset.every.max(1).to_string())]),
            (unit, false, _) => say(&format!("routine-tab-every-{unit}"), &[("every", preset.every.max(1).to_string())]),
        };
        let mut parts = vec![lengths, rhythm];
        if matches!(preset.tight.as_str(), "skips" | "adds") {
            parts.push(tr.text(&format!("routine-tab-tight-{}", preset.tight), None));
        }
        out.offered.push(Offered { id: preset.id.clone(), title, group, said: parts.join(" · "), form: preset.form.clone(), ..Offered::default() });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_read_from_lines() {
        let steps = parse_steps("10 min Open the Porch\nAnswer the two cards 20\nFile ~5m\nMake tea (3)\n\n2h Deep clean\nJust this");
        let pairs: Vec<(&str, u32)> = steps.iter().map(|s| (s.title.as_str(), s.minutes)).collect();
        assert_eq!(pairs, vec![("Open the Porch", 10), ("Answer the two cards", 20), ("File", 5), ("Make tea", 3), ("Deep clean", 120), ("Just this", 0)], "no minutes said: no timer");
        assert_eq!(parse_steps(&steps_text(&steps)), steps);
        assert_eq!(steps_text(&parse_steps("Just this\n5 min Water")), "Just this\n5 min Water", "a step without a timer by its words alone");
    }

    #[test]
    fn saved_in_the_configuration() {
        let dir = std::env::temp_dir().join(format!("sioul-routines-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "# mine\nlanguage = \"fr\"\n").unwrap();
        let routine = Routine { id: "morning".into(), title: "Morning".into(), auto: true, steps: parse_steps("5 min Water\n10 min Stretch"), ..Routine::default() };
        save(&path, std::slice::from_ref(&routine)).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# mine\nlanguage = \"fr\""), "{text}");
        let config: crate::config::Config = toml::from_str(&text).unwrap();
        assert_eq!(config.routines, vec![routine.clone()]);
        save(&path, &[]).unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains("routine"));
        // A configuration that cannot be read (here, not UTF-8) or is not TOML is never written over.
        for broken in [b"# mine\nlanguage = \"fran\xe7ais\"\n".to_vec(), b"language = = \"fr\"\n".to_vec()] {
            std::fs::write(&path, &broken).unwrap();
            assert!(save(&path, std::slice::from_ref(&routine)).is_err());
            assert_eq!(std::fs::read(&path).unwrap(), broken);
        }
        assert_eq!(parse_steps("Rest 99999999h"), vec![Step { title: "Rest 99999999h".into(), minutes: 0, open: String::new() }], "too long: no time read, no timer");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review 24 R24-2, R24-3: a sequence converted, then kept by Undo, is
    /// never waiting again; nor one whose entry's mark an older Sioul dropped
    /// when it saved the sequences (`[sequences]` outlives it).
    #[test]
    fn a_sequence_converted_or_kept_never_waits_again() {
        crate::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-routines-states-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let step = Step { title: "Water".into(), minutes: 5, open: String::new() };
        let morning = Routine { id: "morning".into(), title: "Morning".into(), steps: vec![step.clone()], ..Routine::default() };
        let evening = Routine { id: "evening".into(), title: "Evening".into(), steps: vec![step], ..Routine::default() };
        std::fs::write(&path, "language = \"en\"\n").unwrap();
        save(&path, &[morning.clone(), evening.clone()]).unwrap();
        let all = || read_from(&path).unwrap();
        assert_eq!(waiting(&all(), &states(&path)).len(), 2);
        mark(&path, &[("morning".into(), sequence_uid("morning")), ("evening".into(), sequence_uid("evening"))], true).unwrap();
        assert!(waiting(&all(), &states(&path)).is_empty());
        assert!(unconverted(&all(), &states(&path)).is_empty());
        // Undo: evening kept a sequence, listed again, never converted again.
        mark(&path, &[("evening".into(), sequence_uid("evening"))], false).unwrap();
        assert!(waiting(&all(), &states(&path)).is_empty(), "kept");
        assert_eq!(unconverted(&all(), &states(&path)).iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["evening"]);
        // An older Sioul's save drops the entries' marks; `[sequences]` stays.
        save(&path, &[morning, evening]).unwrap();
        assert!(all().iter().all(|r| r.converted.is_empty()), "the marks gone");
        assert!(waiting(&all(), &states(&path)).is_empty(), "never converted again");
        assert_eq!(std::fs::read_to_string(&path).unwrap().matches("language").count(), 1, "the rest of the settings kept");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Chores-routines R7: a sequence becomes a routine « quand je veux » whose checklist is its
    /// steps, minutes and what each opens kept in the lines, « moves on by itself » kept; its UID
    /// is made from the sequence's id (two devices make one task); ▶ plays it as the sequence
    /// played; the mark `converted` is written and read back in the settings.
    #[test]
    fn a_sequence_becomes_a_routine_played_alike() {
        let zone = jiff::tz::TimeZone::UTC;
        let now: jiff::Zoned = "2026-12-23T09:00[UTC]".parse().unwrap();
        let sequence = Routine { id: "Morning admin".into(), title: "Morning admin".into(), auto: true, steps: vec![Step { title: "Open the Porch".into(), minutes: 10, open: "porch".into() }, Step { title: "Make tea".into(), minutes: 0, open: String::new() }], ..Routine::default() };
        let (uid, text) = sequence_task(&sequence, &zone, &now).unwrap();
        assert_eq!(uid, "sioul-sequence-morning-admin");
        assert_eq!(sequence_task(&sequence, &zone, &now).unwrap(), (uid.clone(), text.clone()), "two devices, one task");
        let task = crate::tasks::task_of_text(&text, &zone).unwrap();
        assert!(task.resting() && task.play_auto && task.comes_back(), "{text}");
        assert_eq!(task.notes, "- [ ] 10 min Open the Porch <porch>\n- [ ] Make tea");
        let played = played(&task, std::slice::from_ref(&task)).expect("its steps");
        assert_eq!((played.auto, played.steps.clone()), (true, sequence.steps.clone()), "played as the sequence was");
        // The mark, in the settings.
        let dir = std::env::temp_dir().join(format!("sioul-r7-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let marked = Routine { converted: uid.clone(), ..sequence.clone() };
        save(&path, std::slice::from_ref(&marked)).unwrap();
        let config: crate::config::Config = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(config.routines, vec![marked]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Chores-routines R4: every offered routine reads, has its words in French and English
    /// (its name, each step, each item, its heading), and is taken into files that read back
    /// as it says; the design holds (chores-routines, amendment of 23 December 2026: the wash and the sheets every week on
    /// fixed dates, waiting; kefir and kombucha since the last time, by the season; the dishes
    /// every day, adding up); « Lessive » and « Pain au levain » carry their steps and waits.
    #[test]
    fn the_offered_routines_read_and_are_taken_whole() {
        use crate::tasks::{Rhythm, Tight, task_of_text};
        let all = shipped();
        assert_eq!(all.len(), 58, "every routine of the file");
        let mut groups: Vec<&str> = all.iter().map(|p| p.group.as_str()).collect();
        groups.dedup();
        assert_eq!(groups, ["linen", "everyday", "deep", "house", "kitchen", "body", "outside", "papers"], "each group once, under one heading, in this order");
        let (en, fr) = (crate::i18n::Translator::new("en"), crate::i18n::Translator::new("fr"));
        let zone = jiff::tz::TimeZone::UTC;
        let now: jiff::Zoned = "2026-12-23T09:00[UTC]".parse().unwrap();
        let today = now.date();
        let mut ids = std::collections::BTreeSet::new();
        for preset in &all {
            assert!(ids.insert(preset.id.clone()), "one id each: {}", preset.id);
            let mut keys = vec![format!("routine-preset-{}", preset.id), format!("routine-group-{}", preset.group)];
            keys.extend((1..=preset.steps.len()).map(|n| format!("routine-preset-{}-step-{n}", preset.id)));
            keys.extend((1..=preset.items).map(|n| format!("routine-preset-{}-item-{n}", preset.id)));
            if preset.list {
                keys.push(format!("routine-preset-{}-list", preset.id));
            }
            for key in &keys {
                for tr in [&en, &fr] {
                    assert_ne!(tr.text(key, None), *key, "{key} has its words");
                }
            }
            let mut n = 0;
            // One with a form is taken through it alone (the bins: `bins::make`).
            if !preset.form.is_empty() {
                assert_eq!(preset.form, crate::bins::FORM);
                assert!(take(preset, &fr, &mut || { n += 1; format!("{}-{n}", preset.id) }, false, today, &zone, &now).is_err(), "{} through its form", preset.id);
                continue;
            }
            let files = take(preset, &fr, &mut || { n += 1; format!("{}-{n}", preset.id) }, false, today, &zone, &now).unwrap();
            assert_eq!(files.len(), 1 + preset.steps.len(), "{}", preset.id);
            let routine = task_of_text(&files[0].1, &zone).unwrap();
            assert_eq!((routine.title.as_str(), routine.preset.as_str(), routine.estimate), (fr.text(&format!("routine-preset-{}", preset.id), None).as_str(), preset.id.as_str(), preset.minutes), "{}", preset.id);
            assert!(routine.comes_back(), "{} comes back", preset.id);
            assert_eq!(taken(std::slice::from_ref(&routine)), std::collections::BTreeSet::from([preset.id.clone()]), "taken, it is said so");
            for (step, (_, text)) in preset.steps.iter().zip(&files[1..]) {
                let read = task_of_text(text, &zone).unwrap();
                assert_eq!((read.parent(), read.estimate, read.area.as_str()), (Some(routine.uid.as_str()), step[0], preset.area.as_str()), "{}: a step carries the routine's domain", preset.id);
            }
        }
        let read = |id: &str| {
            let preset = all.iter().find(|p| p.id == id).unwrap();
            let mut n = 0;
            let files = take(preset, &fr, &mut || { n += 1; format!("{id}-{n}") }, false, today, &zone, &now).unwrap();
            files.iter().map(|(_, t)| task_of_text(t, &zone).unwrap()).collect::<Vec<_>>()
        };
        let laundry = read("laundry");
        assert_eq!((laundry[0].repeat.as_str(), laundry[0].every, laundry[0].rhythm, laundry[0].tight), ("weekly", 1, Rhythm::Fixed, Tight::Unsaid), "every week, fixed, it waits");
        assert_eq!(laundry[1..].iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["Lancer la machine", "Étendre", "Plier et ranger"]);
        // Review 23 R23-6: once « Ménage » has hours, the wash's steps are laid in them alone.
        let household = crate::areas::TaskAreas { household_hours: true, ..crate::areas::TaskAreas::usual() };
        assert!(laundry[1..].iter().all(|t| household.of(t) == crate::areas::Area::HOUSEHOLD), "{:?}", laundry[1..].iter().map(|t| t.area.clone()).collect::<Vec<_>>());
        let waits = |all: &[crate::tasks::Task], uid: &str| crate::tasks::waits_of(all, uid).1.values().copied().collect::<Vec<i64>>();
        assert_eq!((waits(&laundry, &laundry[2].uid), waits(&laundry, &laundry[3].uid)), (vec![90], vec![1440]), "1 h 30, then a day");
        // By hand, apart from the machine: when wanted, a soak of half an hour, a day to dry.
        let by_hand = read("hand-laundry");
        assert_eq!((by_hand[0].title.as_str(), by_hand[0].rhythm, by_hand[0].estimate), ("Lessive à la main", Rhythm::WhenWanted, 25));
        assert_eq!(by_hand[1..].iter().map(|t| (t.title.as_str(), t.estimate)).collect::<Vec<_>>(), [("Faire tremper", 5), ("Laver", 5), ("Rincer", 5), ("Essorer et étendre", 5), ("Plier et ranger", 5)]);
        assert_eq!(by_hand[2..].iter().map(|t| waits(&by_hand, &t.uid)).collect::<Vec<_>>(), [vec![30], vec![], vec![], vec![1440]]);
        for pair in by_hand[1..].windows(2) {
            assert_eq!(crate::tasks::waits_of(&by_hand, &pair[1].uid).0, [pair[0].uid.clone()], "{} waits for the step before", pair[1].title);
        }
        // Every day the vacuum cleaner or the broom alone; the rest of the cleaning from time to time.
        let daily = &read("daily-clean")[0];
        assert_eq!((daily.repeat.as_str(), daily.every, daily.rhythm, daily.tight, daily.notes.as_str()), ("daily", 1, Rhythm::Fixed, Tight::Skips, ""));
        for (id, days) in [("clean-toilet", 7), ("clean-kitchen", 7), ("wash-floors", 14), ("clean-shower", 14), ("bathroom-sink", 14), ("dusting", 14), ("clean-fridge", 30), ("descale-kettle", 60), ("descale-coffee-machine", 90), ("descale-washing-machine", 90), ("descale-dishwasher", 180), ("clean-dryer", 30), ("windows", 90), ("defrost-freezer", 180)] {
            let deep = &read(id)[0];
            assert_eq!((deep.repeat.as_str(), deep.every, deep.rhythm), ("daily", days, Rhythm::SinceDone), "{id}");
            assert_eq!(all.iter().find(|p| p.id == id).unwrap().group, "deep", "{id}");
        }
        let coffee = read("descale-coffee-machine");
        assert_eq!(coffee.iter().map(|t| (t.title.as_str(), t.estimate)).collect::<Vec<_>>(), [("Détartrer la cafetière", 10), ("Lancer le détartrage", 5), ("Rincer", 5)]);
        assert_eq!(waits(&coffee, &coffee[2].uid), [30], "the product works half an hour");
        let washer = read("descale-washing-machine");
        assert_eq!(washer.iter().map(|t| (t.title.as_str(), t.estimate)).collect::<Vec<_>>(), [("Détartrer le lave-linge", 10), ("Lancer un cycle avec le détartrant", 5), ("Lancer un cycle à vide pour rincer", 5)]);
        assert_eq!(waits(&washer, &washer[2].uid), [120], "the cycle runs first");
        assert_eq!((read("descale-dishwasher").len(), read("clean-dryer").len()), (1, 1), "no step");
        let sheets = read("bedsheets");
        assert_eq!((sheets[0].repeat.as_str(), sheets[0].rhythm, sheets[0].tight), ("weekly", Rhythm::Fixed, Tight::Unsaid));
        let (kefir, kombucha) = (read("kefir"), read("kombucha"));
        assert_eq!((kefir[0].every, kefir[0].every_winter, kefir[0].rhythm), (2, 4, Rhythm::SinceDone));
        assert_eq!((kombucha[0].every, kombucha[0].every_winter, kombucha[0].rhythm), (7, 14, Rhythm::SinceDone));
        let dishes = read("dishes");
        assert_eq!((dishes[0].repeat.as_str(), dishes[0].tight, dishes[0].area.as_str()), ("daily", Tight::Adds, "household"));
        let bins = all.iter().find(|p| p.id == "bins").unwrap();
        assert_eq!((bins.form.as_str(), bins.rhythm.as_str(), bins.tight.as_str()), (crate::bins::FORM, "when-wanted", "skips"), "the bins go through « Collectes »");
        for key in ["routine-preset-bins-out", "routine-preset-bins-back", "routine-tab-collections", "routine-needs-form"] {
            for tr in [&en, &fr] {
                assert_ne!(tr.text(key, None), key, "{key} has its words");
            }
        }
        // Review 23 R23-7: the design's accepted Q8 (chores-routines), these « sautent », « quand je veux » as they are.
        for id in ["cook", "shower", "shave", "makeup", "tomorrow-bag"] {
            let routine = &read(id)[0];
            assert_eq!((routine.rhythm, routine.tight), (Rhythm::WhenWanted, Tight::Skips), "{id}");
        }
        let bread = read("sourdough");
        assert_eq!(bread.len(), 14, "thirteen steps");
        assert_eq!(bread[9].title, "Mettre au réfrigérateur");
        let cold = crate::tasks::waits_of(&bread, &bread[10].uid);
        assert_eq!(cold.1.values().copied().collect::<Vec<_>>(), [870], "14 h 30 in the cold before the oven");
        // The shopping: the pantry first, at home, then the shop, by a written wait the person may untie.
        let shopping = read("shopping");
        assert_eq!(crate::tasks::waits_of(&shopping, &shopping[2].uid).0, [shopping[1].uid.clone()], "the shop's step waits for the pantry's");
        assert!(shopping[1].relations.iter().any(|r| r.kind == "FINISHTOSTART" && r.uid == shopping[2].uid), "written in the file: untied there");
        assert!(shopping[1].place.mine.contains(&"home".to_string()) && shopping[2].place.mine.is_empty());
        // Taken in the English words, with seasons of the south.
        let kefir_preset = all.iter().find(|p| p.id == "kefir").unwrap();
        let south = take(kefir_preset, &en, &mut || "k".into(), true, today, &zone, &now).unwrap();
        assert!(south[0].1.contains("SUMMARY:Bottle the kefir") && south[0].1.contains("X-SIOUL-SOUTH=1"), "{}", south[0].1);
    }

    /// A routine taken whose id is no longer offered stays as it is, its words and
    /// its last turn its own; the new chores are offered beside it.
    #[test]
    fn a_routine_taken_and_no_longer_offered_stays_as_it_is() {
        use crate::tasks::{Status, task_of_text};
        let fr = crate::i18n::Translator::new("fr");
        let zone = jiff::tz::TimeZone::UTC;
        let now: jiff::Zoned = "2026-12-23T09:00[UTC]".parse().unwrap();
        let offered: std::collections::BTreeSet<String> = shipped().into_iter().map(|p| p.id).collect();
        let none = view(&[], &[], &fr, now.date(), 30, &zone, &Narrow::default(), &crate::areas::TaskAreas::usual());
        for (id, instead) in RETIRED {
            assert!(!offered.contains(*id), "{id} is never an id again");
            assert!(!instead.is_empty() && instead.iter().all(|i| offered.contains(*i)), "{id}: what is offered instead");
            // As an older Sioul wrote it: its own title, the id it came from; one step under it.
            let old = Shipped { id: (*id).into(), rhythm: "daily".into(), every: 7, since_done: true, minutes: 15, area: "household".into(), steps: vec![[5, 0, 0]], ..Shipped::default() };
            let mut n = 0;
            let files = take(&old, &fr, &mut || { n += 1; format!("old-{n}") }, false, now.date(), &zone, &now).unwrap();
            let own = files[0].1.replace(&format!("SUMMARY:routine-preset-{id}"), "SUMMARY:Mon ancien nom");
            let done = crate::tasks::set_status(&own, Status::Completed, &zone, &now).unwrap();
            assert!(done.contains(&format!("X-SIOUL-PRESET:{id}")), "a turn done keeps its mark: {done}");
            let tasks: Vec<_> = [&done, &files[1].1].iter().map(|t| task_of_text(t, &zone).unwrap()).collect();
            assert_eq!((tasks[0].title.as_str(), tasks[0].preset.as_str()), ("Mon ancien nom", *id));
            assert!(tasks[0].turn.is_some(), "its last turn: {done}");
            assert_eq!(taken(&tasks), std::collections::BTreeSet::from([(*id).to_string()]));
            let v = view(&tasks, &[], &fr, now.date(), 30, &zone, &Narrow::default(), &crate::areas::TaskAreas::usual());
            assert_eq!(v.resting.iter().map(|r| (r.title.as_str(), r.steps)).collect::<Vec<_>>(), [("Mon ancien nom", true)], "{id} listed with its own words");
            assert_eq!(v.offered, none.offered, "{id}: every new chore is offered beside it");
        }
    }

    /// Chores-routines R5: the tab's sections from the tasks loaded: today's open turns with what
    /// they ask (« environ » once it adds up), the sum in the heading; those at rest saying when
    /// they come back; those stopped; the offered ones not taken, each saying what it will do.
    #[test]
    fn a_routine_plays_its_open_steps_then_its_checklist() {
        use crate::tasks::{Relation, Rhythm, Status, Task};
        let wash = Task { uid: "w".into(), title: "Lessive".into(), rhythm: Rhythm::WhenWanted, notes: "Avant :\n- [ ] 10 min Trier\n- [x] Vider les poches\n- [-] Détacher\n- [ ] Étendre".into(), ..Task::default() };
        let step = |uid: &str, title: &str, status: Status| Task { uid: uid.into(), title: title.into(), status, relations: vec![Relation { kind: "PARENT".into(), uid: "w".into(), ..Relation::default() }], ..Task::default() };
        let tasks = vec![wash.clone(), step("s1", "Lancer la machine", Status::NeedsAction), step("s2", "Acheter de la lessive", Status::Completed)];
        let got = played(&wash, &tasks).expect("something to play");
        assert_eq!((got.id.as_str(), got.title.as_str(), got.auto), ("task:w", "Lessive", false));
        let steps: Vec<(&str, u32, &str)> = got.steps.iter().map(|s| (s.title.as_str(), s.minutes, s.open.as_str())).collect();
        assert_eq!(steps, [("Lancer la machine", 0, "sioul:task/s1"), ("Trier", 10, ""), ("Étendre", 0, "")], "open steps first, then the open items, timed as a sequence's lines");
        assert!(played(&Task { notes: "- [x] fait".into(), ..wash.clone() }, &[]).is_none(), "nothing open: no ▶");
        // Review 24 R24-15: a number that is no duration said first never becomes minutes.
        let free = Task { notes: "- [ ] Relire le chapitre 3\n- [ ] Appeler le 15\n- [ ] 3 pommes\n- [ ] 1 h Repasser\n- [ ] 5min Arroser <porch>".into(), ..wash.clone() };
        let got = played(&free, &[]).expect("something to play");
        let steps: Vec<(&str, u32, &str)> = got.steps.iter().map(|s| (s.title.as_str(), s.minutes, s.open.as_str())).collect();
        assert_eq!(steps, [("Relire le chapitre 3", 0, ""), ("Appeler le 15", 0, ""), ("3 pommes", 0, ""), ("Repasser", 60, ""), ("Arroser", 5, "porch")]);
    }

    #[test]
    fn the_tab_says_today_s_turns_those_at_rest_and_what_is_offered() {
        use crate::tasks::{Rhythm, Status, Task, Tight};
        let fr = crate::i18n::Translator::new("fr");
        let today: jiff::civil::Date = "2026-12-23".parse().unwrap();
        let zone = jiff::tz::TimeZone::UTC;
        let dishes = Task { uid: "d".into(), title: "Vaisselle".into(), repeat: "daily".into(), every: 1, start: "2026-12-21".into(), estimate: 10, tight: Tight::Adds, preset: "dishes".into(), ..Task::default() };
        let sheets = Task { uid: "s".into(), title: "Draps".into(), repeat: "weekly".into(), every: 1, start: "2026-12-24".into(), estimate: 30, ..Task::default() };
        let wash = Task { uid: "w".into(), title: "Lessive".into(), rhythm: Rhythm::WhenWanted, estimate: 25, ..Task::default() };
        let gone = Task { uid: "g".into(), title: "Piano".into(), repeat: "daily".into(), every: 1, start: "2026-12-01".into(), status: Status::Cancelled, ..Task::default() };
        let once = Task { uid: "o".into(), title: "Ampoule".into(), ..Task::default() };
        let tasks = [dishes, sheets, wash, gone, once];
        let of = crate::areas::TaskAreas::usual();
        let v = view(&tasks, &[], &fr, today, 30, &zone, &Narrow::default(), &of);
        assert_eq!(v.today.iter().map(|r| (r.title.as_str(), r.length.as_str(), r.minutes)).collect::<Vec<_>>(), [("Vaisselle", "environ 30 min", 30)]);
        assert_eq!(v.today_said, "Aujourd’hui · environ 30 min");
        assert_eq!(v.resting.iter().map(|r| (r.title.as_str(), r.word.as_str())).collect::<Vec<_>>(), [("Draps", "revient demain"), ("Lessive", "quand je veux")]);
        assert_eq!(v.stopped.iter().map(|r| r.title.as_str()).collect::<Vec<_>>(), ["Piano"]);
        assert_eq!(v.offered.len(), 57, "the dishes taken");
        let laundry = v.offered.iter().find(|o| o.id == "laundry").unwrap();
        assert_eq!((laundry.title.as_str(), laundry.group.as_str(), laundry.said.as_str()), ("Lessive à la machine", "Linge", "25 min · chaque semaine"));
        assert_eq!(v.offered.iter().find(|o| o.id == "kefir").unwrap().said, "5 ou 10 min · tous les 2 à 4 jours, selon la saison");
        assert!(v.offered.iter().all(|o| o.id != "dishes"));
        let bins = v.offered.iter().find(|o| o.id == "bins").unwrap();
        assert_eq!(bins.form, crate::bins::FORM, "its « Ajouter » opens « Collectes »");
        assert!(bins.said.ends_with(" · avant et après chaque collecte · saute"), "{}", bins.said);
        // The head's search, domain, category and state (R5): what they leave out is gone.
        let narrowed = |json: &str| view(&tasks, &[], &fr, today, 30, &zone, &Narrow::of_json(json, crate::areas::Area::ALL), &of);
        let titles = |rows: &[Row]| rows.iter().map(|r| r.title.clone()).collect::<Vec<_>>();
        let found = narrowed(r#"{"words":"lessi"}"#);
        assert_eq!((titles(&found.today), titles(&found.resting)), (vec![], vec!["Lessive".to_string()]));
        assert!(found.offered.iter().all(|o| o.title.to_lowercase().contains("lessi")) && !found.offered.is_empty(), "the offer narrowed by its words");
        // Each chore found by the word one thinks of.
        for (words, id) in [("lessive", "laundry"), ("lessive", "hand-laundry"), ("main", "hand-laundry"), ("LESSIVE MAIN", "hand-laundry"), ("balai", "daily-clean"), ("aspirateur", "daily-clean"), ("sol", "wash-floors"), ("vitres", "windows"), ("cafetiere", "descale-coffee-machine"), ("lave-linge", "descale-washing-machine"), ("seche", "clean-dryer"), ("ménage", "daily-clean"), ("grand ménage", "wash-floors"), ("laver à la main", "hand-laundry")] {
            let json = serde_json::json!({ "words": words }).to_string();
            assert!(narrowed(&json).offered.iter().any(|o| o.id == id), "« {words} » finds {id}");
        }
        // Once taken, found by the same words, whatever its own title; and something is taken, whatever the words leave out.
        let floor = Task { uid: "f".into(), title: "Le carrelage".into(), rhythm: Rhythm::WhenWanted, preset: "wash-floors".into(), ..Task::default() };
        let taken_floor = view(&[floor], &[], &fr, today, 30, &zone, &Narrow::of_json(r#"{"words":"ménage"}"#, crate::areas::Area::ALL), &of);
        assert_eq!(titles(&taken_floor.resting), ["Le carrelage"]);
        let nothing = narrowed(r#"{"words":"balai"}"#);
        assert!(nothing.any && nothing.today.is_empty() && nothing.resting.is_empty());
        assert!(!view(&[], &[], &fr, today, 30, &zone, &Narrow::default(), &of).any);
        // One closed for good shows nowhere: the offer stays open by itself.
        let over = Task { uid: "o".into(), title: "Finie".into(), rhythm: Rhythm::WhenWanted, status: Status::Completed, ..Task::default() };
        assert!(!view(&[over], &[], &fr, today, 30, &zone, &Narrow::default(), &of).any);
        let mut household = tasks.to_vec();
        household[0].area = "household".into();
        household[1].area = "admin".into();
        let home = view(&household, &[], &fr, today, 30, &zone, &Narrow::of_json(r#"{"areas":["household"]}"#, crate::areas::Area::ALL), &of);
        assert_eq!((titles(&home.today), titles(&home.resting)), (vec!["Vaisselle".to_string()], vec!["Lessive".to_string()]), "a routine that says no domain is of every domain");
        assert!(home.offered.iter().all(|o| shipped().iter().find(|p| p.id == o.id).is_some_and(|p| p.area.is_empty() || p.area.contains("household"))));
        assert_eq!(narrowed(r#"{"areas":["work","admin","household","leisure"]}"#), v, "every domain ticked: nothing left out");
        let mut tagged = tasks.to_vec();
        tagged[1].categories = vec!["Linge".into()];
        let linen = view(&tagged, &[], &fr, today, 30, &zone, &Narrow::of_json(r#"{"categories":["linge","none"]}"#, crate::areas::Area::ALL), &of);
        assert_eq!((titles(&linen.today), titles(&linen.resting)), (vec!["Vaisselle".to_string()], vec!["Draps".to_string(), "Lessive".to_string()]), "categories combine with OR, « none » for none");
        assert!(linen.offered.is_empty(), "the offer carries no category");
        assert!(v.admin, "the admin hours' sequence, under « Vos démarches »");
        assert!(v.admin_play.is_none(), "made by the caller, with its plan (review 24 R24-13)");
        assert!(!narrowed(r#"{"areas":["household"]}"#).admin && !narrowed(r#"{"words":"lessive"}"#).admin, "left out with the admin domain or by the words");
        let resting = narrowed(r#"{"states":["resting"]}"#);
        assert!(resting.today.is_empty() && resting.resting.len() == 2 && resting.stopped.len() == 1, "the stopped are listed whatever the state says");
        let hours = view(&household, &[], &fr, today, 30, &zone, &Narrow::of_json(r#"{"hours":true,"areas":null}"#, crate::areas::Area::ADMIN), &of);
        assert_eq!(titles(&hours.resting), vec!["Draps".to_string(), "Lessive".to_string()], "« Selon vos heures »: the domains the hours admit");
    }
}
