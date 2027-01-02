// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Boxes read to come in together, in the window (docs/supplies.md, "Several
//! boxes"; `BoxesRead.qml`): the boxes that wait (`sioul_core::boxes`), each
//! with the supply its code names, what the person types and answers of them,
//! and the writing of one or of all, with « Annuler ». Every act is the
//! forms' thread's (`supplies::act`, "boxes").
//!
//! On a computer with Tesseract, the picture around each code of a photo is
//! read there for its lot number and its date, on a thread of its own, and
//! proposed to check (`boxes::propose`). Nothing of it leaves the computer.

use crate::backend::{QtThread, Shared, load_config, say, tr};
use crate::supplies::{asked_text, device, health_ids, months_words, root};
use serde::Serialize;
use sioul_core::boxes::{self, BoxRead, Printed, Written};
use sioul_core::supplies::{List, Refused};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// One box that waits, as the page shows it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
struct Row {
    #[serde(flatten)]
    one: BoxRead,
    /// The supply that has its code: its id and name, "" for none.
    supply: String,
    known: String,
    /// That supply is archived: written, it is back in use.
    archived: bool,
    /// What that supply says already, shown in pale: a box says only what it changes.
    usual_area: String,
    usual_place: String,
    usual_category: String,
    usual_keeps: String,
}

fn rows(boxes: Vec<BoxRead>, list: &List) -> Vec<Row> {
    boxes
        .into_iter()
        .map(|one| match boxes::supply_of(list, &one.code) {
            Some(supply) => Row {
                supply: supply.id.clone(),
                known: supply.name_shown().to_string(),
                archived: supply.archived,
                usual_area: supply.area.clone(),
                usual_place: supply.place.clone(),
                usual_category: supply.category.clone(),
                usual_keeps: months_words(supply.keeps_months),
                one,
            },
            None => Row { one, ..Row::default() },
        })
        .collect()
}

/// The boxes that wait, as an answer's `boxes`; what went wrong beside them.
fn shown(problem: String) -> (String, serde_json::Value) {
    let list = root().and_then(|root| List::load(&root).ok()).unwrap_or_default();
    match boxes::read(&boxes::path()) {
        Ok(read) => (problem, serde_json::json!({ "boxes": rows(read, &list) })),
        // No `boxes`: the page keeps those it shows.
        Err(refused) => (if problem.is_empty() { refused.sentence(tr()) } else { problem }, serde_json::json!({})),
    }
}

/// The boxes that wait said again to the page, after what no act of its own changed.
fn tell_page(qt: &QtThread) {
    let (problem, more) = shown(String::new());
    let mut answer = serde_json::json!({ "kind": "supply", "act": "boxes", "id": "", "problem": problem });
    answer["boxes"] = more["boxes"].clone();
    let answer = answer.to_string();
    let _ = qt.queue(move |mut sioul| sioul.as_mut().thing_written(cxx_qt_lib::QString::from("boxes"), cxx_qt_lib::QString::from(&answer)));
}

/// The act "boxes" {do, …}: "read"; "add" {codes, as a reader gives them, each with `near`, the
/// pictures around it, when the computer made them}; "set" {box, field, words}; "checked" {box};
/// "answer" {box, what}; "leave" {box}; "spread" {box}; "write" {box, typed: {box: {field: words}}}; "write-all" {typed}. What went
/// wrong, and {boxes: those that wait now, line: what was done, in words, added: each code's box}.
pub(crate) fn act(qt: &QtThread, shared: &Arc<Shared>, asked: &serde_json::Value) -> (String, serde_json::Value) {
    let Some(root) = root() else { return (tr().text("error-no-store", None), serde_json::json!({})) };
    let path = boxes::path();
    let one = asked_text(asked, "box");
    let what = asked_text(asked, "do");
    let done: Result<serde_json::Value, Refused> = match what.as_str() {
        "read" => Ok(serde_json::json!({})),
        "add" => add(qt, &path, asked),
        "set" => boxes::set(&path, &one, &asked_text(asked, "field"), &asked_text(asked, "words")).map(|()| serde_json::json!({})),
        "checked" => boxes::checked(&path, &one).map(|()| serde_json::json!({})),
        "answer" => boxes::answer(&path, &one, &asked_text(asked, "what")).map(|()| serde_json::json!({})),
        "spread" => boxes::spread(&path, &root, &one).map(|()| serde_json::json!({})),
        "leave" => leave(qt, shared, &path, &one),
        "write" | "write-all" => {
            let ids: Result<Vec<String>, Refused> = if what == "write" { Ok(vec![one]) } else { boxes::read(&path).map(|all| all.into_iter().map(|b| b.id).collect()) };
            ids.and_then(|ids| {
                // What is typed, kept first: a word that cannot be kept holds the writing back.
                for id in &ids {
                    for (field, words) in asked["typed"][id.as_str()].as_object().into_iter().flatten() {
                        boxes::set(&path, id, field, words.as_str().unwrap_or_default())?;
                    }
                }
                Ok(write(qt, shared, &path, &root, &ids))
            })
        }
        _ => Ok(serde_json::json!({ "problem": tr().text("task-save-failed-unknown", None) })),
    };
    let (problem, more) = match done {
        Ok(more) => (more["problem"].as_str().unwrap_or_default().to_string(), more),
        Err(refused) => (refused.sentence(tr()), serde_json::json!({})),
    };
    let (problem, mut answer) = shown(problem);
    for (key, value) in more.as_object().into_iter().flatten().filter(|(key, _)| *key != "problem") {
        answer[key] = value.clone();
    }
    (problem, answer)
}

/// The codes of the health list, none when health is off.
fn codes_of_health() -> Result<Vec<String>, Refused> {
    crate::supplies::health_root().map_or(Ok(Vec::new()), |health| boxes::codes_of(&health))
}

/// Codes read added to those that wait, and what it did in words: "3 boxes read · 1 code read again".
fn add(qt: &QtThread, path: &Path, asked: &serde_json::Value) -> Result<serde_json::Value, Refused> {
    let codes = asked["codes"].as_array().cloned().unwrap_or_default();
    let today = sioul_core::zone::now().date();
    let readings: Vec<sioul_core::barcodes::Reading> = codes.iter().map(|code| crate::supplies::reading_of(code, today)).collect();
    let to_check: Vec<Vec<&str>> = codes.iter().zip(&readings).map(|(code, reading)| if code["typed"] == true { boxes::to_check_of_typed(code["text"].as_str().unwrap_or(""), reading) } else { Vec::new() }).collect();
    let done = boxes::add_read(path, &readings, &to_check, &codes_of_health()?)?;
    let counted = |word: &str, n: usize| (n > 0).then(|| tr().text(word, Some(&tr().counted(n))));
    let line = [counted("boxes-added", done.new), counted("boxes-again", done.again), counted("boxes-medicines", done.medicines), counted("boxes-others", done.others)].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    let near = codes.iter().zip(&done.boxes).filter(|(_, id)| !id.is_empty()).map(|(code, id)| (id.clone(), code["near"].as_array().into_iter().flatten().filter_map(|p| p.as_str()).filter(|p| !p.is_empty()).map(str::to_string).collect())).filter(|(_, pictures): &(String, Vec<String>)| !pictures.is_empty()).collect();
    read_print(qt, near);
    Ok(serde_json::json!({ "line": line, "added": done.boxes }))
}

/// A box taken out of those that wait, offered back.
fn leave(qt: &QtThread, shared: &Arc<Shared>, path: &Path, id: &str) -> Result<serde_json::Value, Refused> {
    let Some(was) = boxes::read(path)?.into_iter().find(|b| b.id == id) else { return Ok(serde_json::json!({})) };
    boxes::leave(path, id)?;
    let name = if was.name.trim().is_empty() { was.code.clone() } else { was.name.trim().to_string() };
    crate::mail::offer_back(qt, shared, say("boxes-left", &[("what", name)]), move |qt, _| {
        let back = boxes::put_back(&boxes::path(), &was);
        tell_page(qt);
        back.err().map(|refused| refused.sentence(tr())).unwrap_or_default()
    });
    Ok(serde_json::json!({}))
}

/// Boxes written, each on its own: one refused stays with what it lacks said (the first of them),
/// and keeps none of the others back. One « Annuler » takes back all that were written.
fn write(qt: &QtThread, shared: &Arc<Shared>, path: &Path, root: &Path, ids: &[String]) -> serde_json::Value {
    let now = sioul_core::zone::now().timestamp().as_second();
    let elsewhere = health_ids();
    let of_health = match codes_of_health() {
        Ok(codes) => codes,
        Err(refused) => return serde_json::json!({ "problem": refused.sentence(tr()) }),
    };
    let (mut written, mut problem) = (Vec::new(), String::new());
    for id in ids {
        match boxes::write(path, root, &device(), id, now, &elsewhere, &of_health) {
            Ok(done) => written.push(done),
            Err(refused) if problem.is_empty() => problem = refused.sentence(tr()),
            Err(_) => {}
        }
    }
    if !written.is_empty() {
        crate::work::show_work(qt, shared);
        let line = match written.as_slice() {
            [one] => say("boxes-written-one", &[("name", one.name.clone())]),
            all => tr().text("boxes-written", Some(&tr().counted(all.len()))),
        };
        crate::mail::offer_back(qt, shared, line, move |qt, shared| {
            let why = taken_back(&written);
            crate::work::show_work(qt, shared);
            tell_page(qt);
            why
        });
    }
    serde_json::json!({ "problem": problem })
}

/// Boxes written taken back, the last first; what could not be, said.
fn taken_back(written: &[Written]) -> String {
    let Some(root) = root() else { return tr().text("error-no-store", None) };
    let mut why = String::new();
    for done in written.iter().rev() {
        match boxes::take_back(&boxes::path(), &root, &device(), done) {
            Ok(true) => {}
            Ok(false) => why = say("boxes-kept-supply", &[("name", done.name.clone())]),
            Err(refused) => why = refused.sentence(tr()),
        }
    }
    why
}

/// The pictures read one after the other, each box's by its id: never two readers at once.
static READING: Mutex<()> = Mutex::new(());

/// What is printed around each code (`near`: the box's id, its pictures in base64) read by
/// Tesseract and proposed to check where they agree (`boxes::agreed`), when this computer has it; the page told after each.
fn read_print(qt: &QtThread, near: Vec<(String, Vec<String>)>) {
    if near.is_empty() || cfg!(target_os = "android") {
        return;
    }
    let qt = qt.clone();
    crate::spawn_named("boxes-print", move || {
        let _one = READING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let folder = sioul_core::config::cache_dir().join("ocr");
        // Those of a reading Sioul was stopped in.
        sioul_sync::ocr::clear_prints(&folder);
        if !sioul_sync::ocr::has_tesseract() {
            return;
        }
        let wanted = sioul_core::words::Words::of(&load_config()).ocr.tesseract.clone();
        let today = sioul_core::zone::now().date();
        for (id, pictures) in near {
            let file = folder.join(format!("box-{id}.jpg"));
            let said: Option<Vec<Printed>> = pictures.iter().map(|picture| sioul_sync::ocr::print_of(picture, &file, &wanted).map(|text| boxes::printed(&text, today))).collect();
            let Some(said) = said else {
                eprintln!("sioul: Tesseract was not done in time; the other pictures are not read");
                return;
            };
            let printed = boxes::agreed(&said);
            if printed == Printed::default() {
                continue;
            }
            match boxes::propose(&boxes::path(), &id, &printed) {
                Ok(()) => tell_page(&qt),
                Err(refused) => eprintln!("sioul: what was read beside a code is not kept: {}", refused.word),
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box shows the supply its code names, archived or not, and what that supply says already.
    #[test]
    fn a_box_shows_the_supply_its_code_names() {
        let list = List::of_text("[[supply]]\nid = \"balm\"\nname = \"Balm\"\nean = \"9520123456788\"\narea = \"household\"\nplace = \"Drawer\"\nkeeps_months = 12\narchived = true\n").unwrap();
        let waits = |code: &str| BoxRead { id: code.into(), code: code.into(), ..BoxRead::default() };
        let rows = rows(vec![waits("09520123456788"), waits("9520123456795")], &list);
        assert_eq!((rows[0].supply.as_str(), rows[0].known.as_str(), rows[0].archived, rows[0].usual_place.as_str(), rows[0].usual_area.as_str()), ("balm", "Balm", true, "Drawer", "household"));
        assert_eq!(sioul_core::supplies::months_typed(&rows[0].usual_keeps), Some(12), "typed back as it is shown");
        assert_eq!(rows[1], Row { one: waits("9520123456795"), ..Row::default() });
        let sent = serde_json::to_value(&rows[0]).unwrap();
        assert_eq!((sent["id"].as_str(), sent["code"].as_str(), sent["known"].as_str()), (Some("09520123456788"), Some("09520123456788"), Some("Balm")));
    }
}
