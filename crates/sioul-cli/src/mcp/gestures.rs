// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The gestures of the day for agents (docs/mcp.md, `gestures` and
//! `update_gestures`; docs/health.md, "A gesture of the day"): what each is
//! and whether its line shows now; one added, changed, taken out, or its line
//! put away, only when the person asked. The person's own health only.

use serde_json::{Value, json};
use sioul_core::gestures::{self, Edit, Gesture, Gestures};
use sioul_core::needs::{Days, Kept, Needs};

use super::health::{days_change, open};
use super::settings::{DAYS, change_and_say, told};
use super::tools::{Answer, Args};
use crate::{Session, one_line};

/// The gestures around now, as the window's card « Now » reads them.
fn around(s: &Session, all: &Gestures, needs: &Needs, now: &jiff::Zoned) -> Vec<Kept> {
    let blocks = sioul_core::quiet::Blocks::read_now_with(now, &s.config.for_you);
    gestures::around(all, needs, &Days::load(&Days::default_path()), &blocks.kept, now)
}

/// One gesture, every field, what a later version added too.
fn gesture_json(id: &str, one: &Gesture, needs: &Needs, shows: bool) -> Value {
    let days: Vec<&str> = DAYS.iter().zip(one.days).filter(|(_, on)| *on).map(|(d, _)| *d).collect();
    let meal = needs.meal_ids().iter().position(|m| *m == one.meal).map(|i| format!("meal:{i}"));
    json!({ "id": id, "name": one.name, "moment": one.moment, "meal": meal, "before": one.before, "days": days, "notice": one.notice, "shows_now": shows, "later": one.other })
}

/// `gestures`: every gesture of the day, and whether its line shows now.
pub fn gestures(s: &Session, _args: &Args) -> Result<Answer, String> {
    open(s)?;
    let now = sioul_core::zone::now();
    let needs = Needs::read(&sioul_core::health::Health::default_path());
    let all = Gestures::load_here();
    let around = around(s, &all, &needs, &now);
    let shown: Vec<&str> = gestures::now_of(&around, now.timestamp().as_second()).into_iter().map(|k| k.key.as_str()).collect();
    let list: Vec<Value> = all.gesture.iter().map(|(id, one)| gesture_json(id, one, &needs, shown.contains(&gestures::key_of(id).as_str()))).collect();
    let said: Vec<String> = all
        .gesture
        .iter()
        .map(|(id, one)| format!("{} [id {id}]: {}{}", one_line(&one.name), one.moment, if shown.contains(&gestures::key_of(id).as_str()) { ", its line shows now" } else { "" }))
        .collect();
    let text = if said.is_empty() { "No gesture of the day.".to_string() } else { said.join("\n") };
    Ok(Answer { text: format!("{text}\nNothing is recorded of them: never ask whether one was done, never remind the person of one, never count them."), data: json!({ "gestures": list, "moments": gestures::MOMENTS }) })
}

/// The change asked, each field given alone.
fn edit_of(args: &Args, needs: &Needs) -> Result<Edit, String> {
    let days = match args.raw("days").filter(|v| !v.is_null()) {
        None => None,
        Some(given) => {
            let mut days = [false; 7];
            for day in given.as_array().ok_or("“days” is a list of days: monday to sunday.")? {
                let day = day.as_str().unwrap_or_default().to_lowercase();
                let at = DAYS.iter().position(|d| *d == day).ok_or_else(|| format!("“{}” is not a day: monday to sunday. Nothing was changed.", one_line(&day)))?;
                days[at] = true;
            }
            Some(days)
        }
    };
    let meal = match args.text("meal")? {
        None => None,
        Some(key) => {
            let at = key.strip_prefix("meal:").and_then(|at| at.parse::<usize>().ok());
            Some(at.and_then(|at| needs.meal_ids().get(at).cloned()).ok_or("“meal” is a usual meal's key, as `now` and `health` give it: meal:0, meal:1… Nothing was changed.")?)
        }
    };
    Ok(Edit {
        name: if args.has("name") { Some(args.line("name")?.unwrap_or_default()) } else { None },
        // A meal named says the moment too.
        moment: args.text("moment")?.or_else(|| meal.is_some().then(|| gestures::AFTER_MEAL.to_string())),
        meal,
        before: if args.has("before") { Some(u32::try_from(args.number("before", 0, 0, i64::from(gestures::BEFORE_MOST))?).unwrap_or(gestures::BEFORE_MIN)) } else { None },
        days,
        notice: if args.has("notice") { Some(args.flag("notice")?) } else { None },
    })
}

/// `update_gestures`: `add`, `change` (`id`, the fields given), `remove`
/// (`id`), or `done` (`id`: its line put away until the next one, as « C'est
/// fait » does). Only when the person asked; said in the window with Undo.
pub fn update_gestures(s: &Session, args: &Args) -> Result<Answer, String> {
    if !(args.has("person_asked") && args.flag("person_asked")?) {
        return Err("The gestures of the day are changed only when the person asked you to, with person_asked true. Nothing was changed.".into());
    }
    open(s)?;
    let action = args.needed("action")?;
    let needs = Needs::read(&sioul_core::health::Health::default_path());
    let path = Gestures::default_path();
    let refused = |why: gestures::Refused| format!("{} Nothing was changed.", why.said(&s.tr));
    let name_of = |id: &str| Gestures::load(&path).gesture.get(id).map(|g| g.name.clone());
    let mut touched = String::new();
    let said = match action.as_str() {
        "add" | "change" => {
            let id = if action == "add" { String::new() } else { args.needed("id")? };
            let edit = edit_of(args, &needs)?;
            let write = || {
                let all = Gestures::change_in(&path, |all| {
                    touched = all.set(&id, &edit, &needs)?;
                    Ok(())
                })
                .map_err(refused)?;
                Ok(all.gesture.get(&touched).map(|one| one.name.clone()).unwrap_or_default())
            };
            change_and_say(&path, write, |name| s.say("agent-gesture-set", &[("name", name.clone())]))?
        }
        "remove" => {
            touched = args.needed("id")?;
            let name = name_of(&touched).unwrap_or_default();
            change_and_say(&path, || Gestures::change_in(&path, |all| all.remove(&touched).map(|_| ())).map_err(refused), |_| s.say("agent-gesture-removed", &[("name", name)]))?
        }
        "done" => {
            touched = args.needed("id")?;
            let name = name_of(&touched).ok_or_else(|| refused(gestures::Refused::Unknown))?;
            let now = sioul_core::zone::now();
            let key = gestures::key_of(&touched);
            let day = gestures::day_of(&around(s, &Gestures::load(&path), &needs, &now), &key, &now);
            let days = Days::default_path();
            change_and_say(&days, || days_change(s, &days, now.date(), false, |days| gestures::done(days, day, &key, true)), |()| s.say("gesture-put", &[("name", name)]))?
        }
        other => return Err(format!("{}: the actions are add, change, remove and done. Nothing was changed.", one_line(other))),
    };
    Ok(Answer { text: told(said.clone()), data: json!({ "action": action, "id": touched, "changed": said.is_some() }) })
}
