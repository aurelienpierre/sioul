// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! « In writing » (docs/written-kit.md): how to communicate with the person,
//! said once in one of their notes (« the sheet »), and the sentences they
//! send again and again, each a small note of one folder, put into a mail, a
//! letter or a text at one press.
//!
//! Nothing new is kept but where the two are (`Config::written`): they are
//! notes, edited, searched, carried and read as every other. The starting
//! texts (`data/phrases/<language>.toml`) are written into the notes only
//! when the person asks (`start`).

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::letter::{self, Context, Header, Rendered, Unread};
use crate::i18n::Translator;
use crate::links::Loaded;
use crate::notes;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The starting texts, by language.
const FILES: &[(&str, &str)] = &[("en", include_str!("../data/phrases/en.toml")), ("fr", include_str!("../data/phrases/fr.toml"))];

/// What an insert with nothing to fill it leaves in the text: a place to
/// write in, seen before it is sent, never a sentence with a hole.
pub const TO_FILL: &str = "…";

/// Where the sheet and the sentences are (`[written]`), from the notes
/// folder. An older Sioul passes the table over.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct WrittenSettings {
    /// The note that says how to communicate with you.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    /// The folder of the notes that are your ready sentences.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phrases: Option<String>,
}

impl WrittenSettings {
    /// The sheet's path in the notes; none unsaid, or leading out of them.
    pub fn sheet(&self) -> Option<String> {
        inside(self.sheet.as_deref())
    }

    /// The sentences' folder in the notes; none unsaid, or leading out of them.
    pub fn phrases(&self) -> Option<String> {
        inside(self.phrases.as_deref())
    }
}

fn inside(path: Option<&str>) -> Option<String> {
    path.map(str::trim).filter(|p| !p.is_empty()).and_then(notes::normalize)
}

/// A ready sentence: its note, and its name, which is the note's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Phrase {
    pub path: String,
    pub name: String,
}

/// The sentences of `folder`: its own text notes, by name, never those of a
/// folder below it, a hidden one, nor the sheet (`sheet`) when it is there.
pub fn list(root: &Path, folder: &str, sheet: Option<&str>) -> Vec<Phrase> {
    let Some(folder) = notes::normalize(folder) else { return Vec::new() };
    let Ok(entries) = crate::files::read_dir(root.join(&folder)) else { return Vec::new() };
    let mut out: Vec<Phrase> = entries
        .flatten()
        .filter_map(|entry| {
            let path = format!("{folder}/{}", entry.file_name().to_string_lossy());
            let listed = notes::Listed::at(root, &path)?;
            (listed.kind == notes::NoteKind::Text && sheet != Some(path.as_str())).then(|| Phrase { name: notes::text_stem(&listed.name).to_string(), path })
        })
        .collect();
    out.sort_by_cached_key(|p| (p.name.to_lowercase(), p.path.clone()));
    out
}

/// A note of the kit as it is used: its words alone, without its front
/// matter nor the title it opens with.
pub fn words(root: &Path, path: &str) -> Result<String, String> {
    let gone = || format!("{path}: not a note");
    let listed = notes::normalize(path).and_then(|p| notes::Listed::at(root, &p)).filter(|l| l.kind == notes::NoteKind::Text).ok_or_else(gone)?;
    let text = crate::files::read_to_string(&listed.path).map_err(|e| format!("{path}: {e}"))?;
    Ok(untitled(notes::body_of(&text)).to_string())
}

/// Words as someone reads them on a screen held out to them: the marks of Markdown taken off (a
/// heading's, a list's, bold), the lines as they are.
pub fn plain(words: &str) -> String {
    let line = |line: &str| {
        let bare = line.trim_start_matches('#');
        let line = if bare.len() < line.len() && bare.starts_with(' ') { bare.trim_start() } else { line };
        let line = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")).map_or_else(|| line.to_string(), |item| format!("• {item}"));
        line.replace("**", "")
    };
    words.lines().map(line).collect::<Vec<_>>().join("\n")
}

/// A note's body without the title on its first line, trimmed.
fn untitled(body: &str) -> &str {
    let body = body.trim();
    match body.strip_prefix("# ") {
        Some(rest) => rest.split_once('\n').map_or("", |(_, after)| after).trim(),
        None => body,
    }
}

/// What the braces of a sentence are filled with; "" where nothing is known.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Inserts {
    /// The person's written name (`{name}`).
    pub name: String,
    /// The address it leaves from (`{email}`).
    pub email: String,
    /// The day of the appointment or the call it is about (`{date}`): never
    /// today's in its place, which would say a wrong day.
    pub date: String,
    /// Whom it is for (`{to.name}`).
    pub to_name: String,
    /// The task it is about (`{task}`), and its project (`{project}`).
    pub task: String,
    pub project: String,
}

/// The names of the inserts, as they are written between braces.
pub const INSERTS: [&str; 6] = ["name", "email", "date", "to.name", "task", "project"];

impl Inserts {
    fn get(&self, name: &str) -> Option<&str> {
        Some(match name {
            "name" => &self.name,
            "email" => &self.email,
            "date" => &self.date,
            "to.name" => &self.to_name,
            "task" => &self.task,
            "project" => &self.project,
            _ => return None,
        })
    }

    /// The person as their words name them, and the address of `account`, else the one their letters
    /// show from home, else a mailbox's.
    pub fn own(config: &crate::config::Config, account: &str) -> Inserts {
        let me = crate::persons::here().me();
        let address = config.account(account).and_then(|a| a.address.clone().or_else(|| Some(a.id.clone()).filter(|id| id.contains('@'))));
        let email = address.or_else(|| me.sender_email("home")).or_else(|| config.accounts.iter().filter(|a| a.syncs()).find_map(|a| a.address.clone())).unwrap_or_default();
        Inserts { name: me.written_name(), email, ..Inserts::default() }
    }

    /// What a mail being written says of itself: whom it is for, the first of its recipients that
    /// has a name, and what it is about (`about`), over what is known already.
    pub fn of_draft(mut self, draft: &crate::compose::Draft, loaded: &Loaded, today: jiff::civil::Date, tr: &Translator) -> Inserts {
        if let Some(name) = draft.to.iter().filter_map(|to| to.split_once('<')).map(|(name, _)| name.trim().trim_matches('"').trim()).find(|n| !n.is_empty()) {
            self.to_name = name.to_string();
        }
        let own = Some(crate::links::task_uri(&draft.for_task)).filter(|_| !draft.for_task.trim().is_empty());
        self.about(own.iter().chain(&draft.links), loaded, today, tr)
    }

    /// What the things of `uris` say: the first task its title, its project and the day it was done
    /// (a call made); the first appointment that comes once its day. A task's date asked is no day
    /// to say: it is neither the appointment's nor the call's.
    pub fn about<'a>(mut self, uris: impl IntoIterator<Item = &'a String>, loaded: &Loaded, today: jiff::civil::Date, tr: &Translator) -> Inserts {
        let day = |at: i64| jiff::Timestamp::from_second(at).ok().map(|t| tr.day_in(t.to_zoned(crate::zone::now().time_zone().clone()).date(), today));
        let project = |ids: &[String]| ids.iter().find_map(|id| loaded.projects.iter().find(|p| p.id == *id)).map(|p| p.title.clone());
        for uri in uris {
            let id = crate::links::id_of(uri);
            if uri.starts_with("sioul:task/") && self.task.is_empty() {
                let Some(task) = loaded.tasks.iter().find(|t| t.uid == id) else { continue };
                self.task = task.title.clone();
                self.project = project(&task.projects).unwrap_or(self.project);
                if self.date.is_empty() {
                    self.date = task.completed.and_then(day).unwrap_or_default();
                }
            } else if uri.starts_with("sioul:event/") {
                let Some(event) = loaded.events.iter().find(|e| e.uid == id) else { continue };
                if !event.recurring && event.start != 0 {
                    self.date = day(event.start).unwrap_or(self.date);
                }
                if self.project.is_empty() {
                    self.project = project(&event.projects).unwrap_or_default();
                }
            }
        }
        self
    }

    /// `text` with its inserts filled, and those nothing is known for, each
    /// once: `TO_FILL` stands in their place. Braces around anything else
    /// stay as written.
    pub fn fill(&self, text: &str) -> (String, Vec<&'static str>) {
        let (mut out, mut missing) = (String::with_capacity(text.len()), Vec::new());
        let mut rest = text;
        while let Some(open) = rest.find('{') {
            out.push_str(&rest[..open]);
            let after = &rest[open + 1..];
            let named = after.find('}').and_then(|close| INSERTS.iter().find(|n| **n == &after[..close]).map(|n| (*n, close)));
            let Some((name, close)) = named else {
                out.push('{');
                rest = after;
                continue;
            };
            // On one line: a value from outside never brings lines of its own.
            let value = self.get(name).unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
            if value.is_empty() {
                out.push_str(TO_FILL);
                if !missing.contains(&name) {
                    missing.push(name);
                }
            } else {
                out.push_str(&value);
            }
            rest = &after[close + 1..];
        }
        out.push_str(rest);
        (out, missing)
    }
}

/// A starting text: its name, and its words.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Text {
    pub name: String,
    pub text: String,
    /// "confirm" for the sentence that confirms a call in writing (`callcard::confirmation`).
    #[serde(default)]
    pub role: String,
}

/// The starting texts of a language: the folder offered, the name of the
/// sentences' folder in it, the sheet and the sentences.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Starting {
    pub folder: String,
    pub phrases: String,
    pub sheet: Text,
    #[serde(rename = "phrase")]
    pub list: Vec<Text>,
}

impl Starting {
    /// The sentence that confirms in writing what a call said.
    pub fn confirm(&self) -> Text {
        self.of("confirm")
    }

    /// The sentence that does `role`; empty for none.
    pub fn of(&self, role: &str) -> Text {
        self.list.iter().find(|t| t.role == role).cloned().unwrap_or_default()
    }
}

/// The starting texts in `language` ("fr", "fr-FR"), English for one that has none.
pub fn starting(language: &str) -> Starting {
    let wanted = language.split(['-', '_']).next().unwrap_or_default().to_lowercase();
    let text = FILES.iter().find(|(l, _)| *l == wanted).or(FILES.first()).map_or("", |(_, text)| text);
    toml::from_str(text).unwrap_or_default()
}

/// The person's sentence of that name, as they keep it; None when they keep none, or an empty one.
pub fn own(root: &Path, written: &WrittenSettings, name: &str, allowed: &dyn Fn(&str) -> bool) -> Option<String> {
    let found = list(root, &written.phrases()?, written.sheet().as_deref()).into_iter().find(|p| p.name.to_lowercase() == name.to_lowercase() && allowed(&p.path))?;
    words(root, &found.path).ok().filter(|words| !words.is_empty())
}

/// The sentence that says « I am stuck » on a task, filled: the person's own, else the starting one.
/// One in no project says nothing of a project.
pub fn stuck(root: Option<&Path>, written: &WrittenSettings, inserts: &Inserts, tr: &Translator) -> String {
    let start = starting(tr.language()).of("stuck");
    let words = root.and_then(|root| own(root, written, &start.name, &|_| true)).unwrap_or(start.text);
    let words = if inserts.project.is_empty() { words.replace(" ({project})", "") } else { words };
    inserts.fill(words.trim()).0
}

/// What `start` wrote, or found there already.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Started {
    pub sheet: String,
    pub phrases: String,
    /// The notes written now.
    pub made: Vec<String>,
}

/// The starting texts put into `folder` of the notes, on the person's press
/// alone: the sheet, and the sentences in a folder of their own below it. A
/// note already there under one of the names stays as it is and is taken as
/// that text: pressed twice, or on two devices, nothing is written over and
/// nothing comes twice. The lock is in `state` (`notes::with_lock_in`).
pub fn start(state: &Path, root: &Path, folder: &str, language: &str) -> Result<Started, String> {
    let texts = starting(language);
    let folder = notes::normalize(folder).ok_or_else(|| format!("{folder}: outside the notes"))?;
    let mut done = Started { phrases: format!("{folder}/{}", texts.phrases), ..Started::default() };
    notes::with_lock_in(state, || {
        let mut put = |folder: &str, text: &Text| -> Result<String, String> {
            let path = format!("{folder}/{}", notes::file_name(&text.name));
            if !root.join(&path).present() {
                notes::write(root, &path, &notes::new_text(&text.name, &[], text.text.trim()))?;
                done.made.push(path.clone());
            }
            Ok(path)
        };
        let sheet = put(&folder, &texts.sheet)?;
        let phrases = format!("{folder}/{}", texts.phrases);
        for text in &texts.list {
            put(&phrases, text)?;
        }
        done.sheet = sheet;
        Ok::<(), String>(())
    })?;
    Ok(done)
}

/// A note printed as a page (`shape: page`, docs/letters.md): the person's
/// name and address at its head, `title`, then `body`; no greeting, no
/// closing, no room for a pen. The same note and the same day give the same
/// file. Braces the letters would read as places to fill are printed as typed.
pub fn page(title: &str, body: &str, language: &str, context: &Context) -> Result<Rendered, Unread> {
    let mut header = Header { shape: letter::PAGE.into(), language: language.to_string(), subject: title.trim().replace('{', "\\{"), ..Header::default() };
    header.from.person = "me".into();
    header.from.place = "home".into();
    letter::render(&letter::header::write(&header, &body.replace('{', "\\{")), context)
}

/// The sheet as a file to attach: its PDF's name and bytes, its inserts filled for the address it
/// leaves with, from the note as it is now.
pub fn sheet_file(root: &Path, sheet: &str, inserts: &Inserts, language: &str, context: &Context) -> Result<(String, Vec<u8>), String> {
    let body = inserts.fill(&words(root, sheet)?).0;
    let name = notes::text_stem(sheet.rsplit('/').next().unwrap_or(sheet)).to_string();
    let made = page(&name, &body, language, context).map_err(|e| e.to_string())?;
    Ok((format!("{name}.pdf"), made.pdf))
}

/// The words of an insert left to fill, for the line that says it.
pub fn insert_words(name: &str, tr: &Translator) -> String {
    tr.text(&format!("written-insert-{}", name.replace('.', "-")), None)
}

/// "To fill: the date, the task.", for the inserts nothing was known for; "" for none.
pub fn to_fill_words(missing: &[&str], tr: &Translator) -> String {
    if missing.is_empty() {
        return String::new();
    }
    let mut args = crate::i18n::args();
    args.set("what", missing.iter().map(|m| insert_words(m, tr)).collect::<Vec<_>>().join(", "));
    tr.text("written-to-fill", Some(&args))
}

#[cfg(test)]
#[path = "phrases_tests.rs"]
mod tests;
