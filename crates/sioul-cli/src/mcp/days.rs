// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! « La journée » for agents (bullet journal 15o, phase 1; docs/days.md):
//! `day` reads a day, what Sioul places on it (its appointments, the tasks
//! due or starting that day) and the lines the person wrote; `write_day`
//! adds, changes, strikes, ties or takes out one line, said in the window
//! with Undo. Both also hold how the day went (docs/reviews.md), while the
//! person's own health is open to agents. The page is a note: the notes' access rule holds (its folder
//! in a project closed to agents is refused; in none, while things outside
//! projects are open).

use super::access;
use super::items::say_in_window;
use super::tools::{Answer, Args};
use super::write::{known, may_write};
use crate::{Session, one_line};
use serde_json::json;
use sioul_core::agentwrites::FileChange;
use sioul_core::days::{self, Edit, Line};
use sioul_core::links::{self, Loaded};
use sioul_core::reviews::{self, Felt, Kind, Mix, Review, Reviews};

/// The day asked (`date`), today when left out.
fn day_asked(args: &Args) -> Result<jiff::civil::Date, String> {
    Ok(args.date("date")?.unwrap_or_else(|| sioul_core::zone::now().date()))
}

/// The days' folder, and the day's file as the notes name it (from the notes folder).
fn where_of(s: &Session, day: jiff::civil::Date) -> Result<(std::path::PathBuf, String), String> {
    let dir = s.config.days_dir().ok_or_else(|| s.tr.text("error-no-store", None))?;
    let folder = days::folder_of(s.config.days_folder.as_deref().unwrap_or_default());
    Ok((dir, format!("{}/{day}.md", folder.to_string_lossy().replace('\\', "/"))))
}

/// Refused when the day's page is kept from agents: its folder in a project closed to them.
fn readable(consent: &sioul_core::consent::Consent, note: &str) -> Result<(), String> {
    if let Some(closed) = consent.note_projects(note).into_iter().find(|p| !consent.is_open(p)) {
        return Err(access::closed_project(&closed));
    }
    if consent.allows_note(note) { Ok(()) } else { Err(access::kept("This day's page")) }
}

/// A day: what Sioul places on it and the lines written, each line numbered from 1.
pub fn day(s: &Session, args: &Args) -> Result<Answer, String> {
    let day = day_asked(args)?;
    let (dir, note) = where_of(s, day)?;
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    readable(&consent, &note)?;
    let page = days::page_of(&days::day_text(&dir, day));
    let zone = sioul_core::zone::current();
    let on_day = |at: i64| jiff::Timestamp::from_second(at).ok().is_some_and(|t| t.to_zoned(zone.clone()).date() == day);
    let mut events: Vec<&sioul_core::agenda::EventRef> = loaded.events.iter().filter(|e| e.task.is_empty() && on_day(e.start) && consent.allows(&links::event_uri(&e.uid))).collect();
    events.sort_by_key(|e| e.start);
    let today = day.to_string();
    let tasks: Vec<&sioul_core::tasks::Task> = loaded.tasks.iter().filter(|t| t.status.is_open() && (t.due.get(..10) == Some(today.as_str()) || t.start.get(..10) == Some(today.as_str())) && consent.allows(&links::task_uri(&t.uid))).collect();
    // Each task's facts on that day (tasks-availability T2, `days::of_the_day`): the hour it is asked
    // by, dated that day, its minutes, put back for later today.
    let now = sioul_core::zone::now();
    let of_today = (day == now.date()).then(|| sioul_core::today::Today::load(&sioul_core::today::Today::default_path(), day));
    let later = of_today.as_ref().map(|t| t.later.clone()).unwrap_or_default();
    // Today: what was asked for an earlier day and is still open (`days::from_before`), whether the
    // plan gives it an hour today or not: the plan is not made here.
    let before: Vec<(String, String, String, u32)> = of_today
        .map(|t| days::from_before(day, None, &loaded.tasks, &later, &t.aside, &sioul_core::agendas::out_of_plan(&s.config)))
        .unwrap_or_default()
        .into_iter()
        .filter(|f| consent.allows(&links::task_uri(&f.uid)))
        .filter_map(|f| {
            let task = loaded.tasks.iter().find(|t| t.uid == f.uid)?;
            Some((links::task_uri(&f.uid), task.title.clone(), f.asked_before.map(|d| d.to_string()).unwrap_or_default(), f.minutes))
        })
        .collect();
    let facts = days::of_the_day(day, &zone, None, &loaded.tasks, &later);
    let fact = |uid: &str| facts.iter().find(|f| f.uid == uid).cloned().unwrap_or_default();
    let lines: Vec<serde_json::Value> = page.lines.iter().enumerate().map(|(n, (_, l))| json!({ "line": n + 1, "words": l.words, "link": l.link, "struck": l.struck })).collect();
    let mut text = vec![format!("{day}")];
    text.extend(events.iter().map(|e| format!("  ▏ {}  <{}>", one_line(&e.summary), links::event_uri(&e.uid))));
    text.extend(tasks.iter().map(|t| format!("  ○ {}  <{}>", one_line(&t.title), links::task_uri(&t.uid))));
    text.extend(before.iter().map(|(uri, title, asked, _)| format!("  ○ {} (asked for {asked})  <{uri}>", one_line(title))));
    text.extend(page.lines.iter().enumerate().map(|(n, (_, l))| format!("{}. {}{}", n + 1, if l.struck { "(struck) " } else { "" }, one_line(&l.words))));
    if page.lines.is_empty() {
        text.push("Nothing written on this day.".into());
    }
    let review = reviewed(s, day);
    if let Some(said) = &review {
        text.push(review_words(said));
    }
    Ok(Answer {
        text: text.join("\n"),
        data: json!({
            "date": today,
            "events": events.iter().map(|e| json!({ "uri": links::event_uri(&e.uid), "title": e.summary, "start": e.start, "end": e.end })).collect::<Vec<_>>(),
            "tasks": tasks.iter().map(|t| {
                let f = fact(&t.uid);
                let by = jiff::Timestamp::from_second(f.by).ok().filter(|_| f.by > 0).map(|b| b.to_zoned(zone.clone()).strftime("%Y-%m-%dT%H:%M").to_string()).unwrap_or_default();
                json!({ "uri": links::task_uri(&t.uid), "title": t.title, "by": by, "dated_today": f.dated_today, "minutes": f.minutes, "put_back": f.put_back })
            }).collect::<Vec<_>>(),
            "before": before.iter().map(|(uri, title, asked, minutes)| json!({ "uri": uri, "title": title, "asked_before": asked, "minutes": minutes })).collect::<Vec<_>>(),
            "lines": lines,
            "note": note,
            "review": review,
        }),
    })
}

/// One of a day's two reviews as data: "" where nothing was said.
fn review_json(review: Option<&Review>) -> serde_json::Value {
    let Some(r) = review else { return serde_json::Value::Null };
    let at = jiff::Timestamp::from_second(r.at).ok().filter(|_| r.at > 0).map(|t| t.to_zoned(sioul_core::zone::current()).strftime("%Y-%m-%dT%H:%M").to_string()).unwrap_or_default();
    json!({ "at": at, "felt": r.felt.map_or("", Felt::id), "mix": r.mix.map_or("", Mix::id), "memo": r.memo })
}

/// How the day went, as the person said it (docs/reviews.md); None while their own health is
/// closed to agents, as the hours in bed and a watch's readings.
fn reviewed(s: &Session, day: jiff::civil::Date) -> Option<serde_json::Value> {
    sioul_core::agents::Access::of(&s.config).opens(sioul_core::agents::Protection::OwnHealth).then(|| {
        let kept = Reviews::load_between(&Reviews::default_path(), day, day).day(day).cloned().unwrap_or_default();
        json!({
            "weather": kept.weather.map_or("", sioul_core::today::Weather::word),
            "later": kept.later.map_or("", sioul_core::today::Weather::word),
            "work": review_json(kept.work.as_ref()),
            "night": review_json(kept.night.as_ref()),
        })
    })
}

/// The same in one line of text.
fn review_words(review: &serde_json::Value) -> String {
    let word = |v: &serde_json::Value| v.as_str().filter(|t| !t.is_empty()).map(one_line).unwrap_or_else(|| "not said".into());
    let one = |name: &str| match &review[name] {
        serde_json::Value::Null => "not given".to_string(),
        r => format!("felt {}, mix {}, note: {}", word(&r["felt"]), word(&r["mix"]), word(&r["memo"])),
    };
    format!("How it went: weather {}; end of work: {}; before sleep: {}.", word(&review["weather"]), one("work"), one("night"))
}

/// `write_day`'s action review: one of the day's two reviews (`review` work or night) written as
/// the window's sheet writes it, `felt`, `mix` and `memo` each kept when left out and cleared by
/// "". The person's own words: only with `person_asked`, while their own health is open. It does
/// not close the work day (« Done for today » is theirs). Said in the window with Undo.
fn write_review(s: &Session, args: &Args) -> Result<Answer, String> {
    if !(args.has("person_asked") && args.flag("person_asked")?) {
        return Err("How a day went is the person's own word: write it only when they said it and asked you to, with person_asked true. Nothing was written.".into());
    }
    if !sioul_core::agents::Access::of(&s.config).opens(sioul_core::agents::Protection::OwnHealth) {
        return Err(access::own_health_refusal());
    }
    let now = sioul_core::zone::now();
    let day = day_asked(args)?;
    if day > now.date() {
        return Err(format!("{day} is still to come: how it went cannot be said yet. Nothing was written."));
    }
    let kind = Kind::parse(&args.needed("review")?).ok_or("“review” is work (the end of the work day) or night (before sleep). Nothing was written.")?;
    if !["felt", "mix", "memo"].iter().any(|name| args.has(name)) {
        return Err("Nothing to write: give felt, mix or memo.".into());
    }
    let dir = Reviews::default_path();
    let path = reviews::month_path(&dir, day);
    let mut review = Reviews::load_between(&dir, day, day).day(day).and_then(|d| d.review(kind)).cloned().unwrap_or_default();
    if args.has("felt") {
        review.felt = args.text("felt")?.map(|t| Felt::parse(&t).ok_or("“felt” is light, usual, heavy, gave_back or \"\". Nothing was written.")).transpose()?;
    }
    if args.has("mix") {
        review.mix = args.text("mix")?.map(|t| Mix::parse(&t).ok_or("“mix” is too_much, about_right, too_empty or \"\". Nothing was written.")).transpose()?;
    }
    if args.has("memo") {
        let shown = super::mask::text_as(&review.memo, super::mask::of(s));
        let given = super::fields::unmasked("memo", &json!(args.body("memo")?), Some(&json!(shown)), Some(&json!(review.memo)))?;
        if given.as_str() != Some(review.memo.as_str()) {
            super::fields::refuse_marks("memo", &given)?;
        }
        review.memo = given.as_str().unwrap_or_default().to_string();
    }
    // The fields asked put on the review as it is now, one said in the window meanwhile kept.
    let mut now_there = Reviews::load_between(&dir, day, day).day(day).and_then(|d| d.review(kind)).cloned().unwrap_or_default();
    if args.has("felt") {
        now_there.felt = review.felt;
    }
    if args.has("mix") {
        now_there.mix = review.mix;
    }
    if args.has("memo") {
        now_there.memo = std::mem::take(&mut review.memo);
    }
    now_there.at = now.timestamp().as_second();
    let before = crate::files::read_to_string(&path).ok();
    reviews::save(&dir, day, kind, &now_there, now.time_zone())?;
    let line = s.say("agent-day-reviewed", &[("day", day.to_string())]);
    say_in_window(line.clone(), vec![FileChange::of(&path, before)]);
    Ok(Answer { text: line, data: json!({ "date": day.to_string(), "review": reviewed(s, day) }) })
}

/// One line written on a day: add (`words`), change (`line`, `was`, `words`),
/// strike or unstrike (`line`, `was`), tie (`line`, `was`, `link`: a task's or
/// an appointment's address), remove (`line`, `was`). `was` is the line's
/// words as `day` read them: a line changed since is refused, nothing written.
pub fn write_day(s: &Session, args: &Args) -> Result<Answer, String> {
    let day = day_asked(args)?;
    let action = args.needed("action")?;
    if action == "review" {
        return write_review(s, args);
    }
    let (dir, note) = where_of(s, day)?;
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    readable(&consent, &note)?;
    may_write(&consent, &consent.note_projects(&note).into_iter().collect::<Vec<_>>())?;
    // Every check made on the page as it reads (conflict copies joined in memory), before
    // anything is written: a refused call joins nothing and deletes nothing (review 27 R27-2).
    let before = Some(days::day_text(&dir, day)).filter(|t| !t.is_empty());
    let page = days::page_of(before.as_deref().unwrap_or_default());
    let target = || -> Result<(usize, String), String> {
        let n = usize::try_from(args.number("line", 0, 1, 100_000)?).unwrap_or(0);
        let (at, line) = page.lines.get(n.wrapping_sub(1)).ok_or_else(|| format!("No line {n} on {day}: day gives the lines, numbered from 1."))?;
        let was = args.needed("was")?;
        if was.trim() != line.words && was.trim() != line.text() {
            return Err(format!("Line {n} of {day} no longer says “{}”: read the day again. Nothing was written.", one_line(&was)));
        }
        Ok((*at, line.text()))
    };
    let edit = match action.trim() {
        "add" => Edit::Add(Line::of(&args.needed("words")?).ok_or("“words” is the line to write.")?),
        "change" => {
            let (at, was) = target()?;
            Edit::Change { at, was, words: args.needed("words")? }
        }
        "strike" | "unstrike" => {
            let (at, was) = target()?;
            Edit::Strike { at, was, on: action.trim() == "strike" }
        }
        "tie" => {
            let (at, was) = target()?;
            let link = known(&loaded.world(), &consent, &args.needed("link")?)?;
            let id = links::id_of(&link);
            let (link, title) = match links::kind_of(&link) {
                links::Kind::Task => (links::task_uri(&id), loaded.tasks.iter().find(|t| t.uid == id).map(|t| t.title.clone()).unwrap_or_default()),
                links::Kind::Event => (links::event_uri(&id), loaded.events.iter().find(|e| e.uid == id).map(|e| e.summary.clone()).unwrap_or_default()),
                _ => return Err("A line is tied to a task or an appointment alone: sioul:task/… or sioul:event/…".into()),
            };
            Edit::Link { at, was, link, title }
        }
        "remove" => {
            let (at, was) = target()?;
            Edit::Remove { at, was }
        }
        other => return Err(format!("“action” is add, change, strike, unstrike, tie, remove or review; not “{}”.", one_line(other))),
    };
    crate::files::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    // Read again, changed and written under the notes' lock (the one every writer of notes and the
    // plain sync take; review 28 R28-2), as the window writes the page: a line the window wrote
    // meanwhile is kept, and one changed since refuses the change. The copies are joined in memory,
    // every check made, and only then the page written once and the copies it holds taken out
    // (R28-3): a refusal joins nothing and removes nothing.
    let changes: Result<Vec<FileChange>, String> = sioul_core::notes::with_lock_in(&sioul_core::config::state_dir(), || {
        let join = days::join_of(&dir, day);
        let now = Some(join.text.clone()).filter(|t| !t.is_empty());
        if now != before {
            let refreshed = days::page_of(now.as_deref().unwrap_or_default());
            let moved = |at: usize| page.lines.iter().find(|(i, _)| *i == at).map(|(_, l)| l.text()) != refreshed.lines.iter().find(|(i, _)| *i == at).map(|(_, l)| l.text());
            if match &edit { Edit::Add(_) => false, Edit::Change { at, .. } | Edit::Strike { at, .. } | Edit::Link { at, .. } | Edit::Remove { at, .. } => moved(*at) } {
                return Err(format!("That line of {day} changed since: read the day again. Nothing was written."));
            }
        }
        let after = days::edited(now.as_deref().unwrap_or_default(), day, &edit).map_err(|refused| match refused {
            days::Refused::Stale => format!("That line of {day} changed since: read the day again. Nothing was written."),
            days::Refused::Empty => "Nothing to write: the words are empty.".to_string(),
        })?;
        days::write_join(&dir, day, &join, &after)
    });
    // The page as it was before the join and the edit, and each copy taken out: Undo puts all back.
    let changes = changes?;
    let line = s.say("agent-day-written", &[("day", day.to_string())]);
    say_in_window(line.clone(), changes);
    Ok(Answer { text: line, data: json!({ "date": day.to_string(), "note": note, "sent": false }) })
}
