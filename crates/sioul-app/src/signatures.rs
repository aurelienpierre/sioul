// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The form « Name and signature » of an address (AccountsPage.qml;
//! docs/client.md, "Your signature"): what it opens with, a picture chosen
//! made ready, and what is saved. Each reads or writes files, on a thread
//! of its own, and answers by `signature_answered` (`call`); the preview is
//! made of the form's words and pictures alone, at once.
//!
//! A picture chosen stays in the form, written in as a data URL, until Save:
//! a form given up leaves nothing behind.

use crate::backend::{QtThread, Shared, say, show, tr};
use cxx_qt_lib::QString;
use serde_json::{Value, json};
use sioul_core::config::{self, Writing};
use sioul_core::mailsign::{self, Block, Link, Picture, Place};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};

static TICKETS: AtomicI32 = AtomicI32::new(0);

/// What the form holds.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Form {
    id: String,
    name: String,
    signature: String,
    /// A picture's data URL; the name of one kept that has not reached this
    /// device, which Save leaves as it is; "" for none.
    photo: String,
    logo: String,
    links: Vec<Link>,
    in_replies: bool,
    /// What the form opened with, given back with Save: only what differs from it is written.
    #[serde(skip_serializing_if = "Option::is_none")]
    opened: Option<Box<Form>>,
}

/// What a form's picture is.
enum Held {
    None,
    Here(Picture),
    /// Kept on another device, by its name.
    Elsewhere(String),
}

fn held(text: &str) -> Held {
    match text {
        "" => Held::None,
        name if mailsign::is_name(name) => Held::Elsewhere(name.to_string()),
        url => Picture::from_data_url(url).map_or(Held::None, Held::Here),
    }
}

/// Asks "form" (what an address's form opens with, `args` its id), "photo"
/// or "logo" (a file chosen, `args` its address) or "save" (`args` the
/// form): a ticket now, the answer by `signature_answered`.
pub(crate) fn call(qt: &QtThread, shared: &Arc<Shared>, action: &str, args: &str) -> i32 {
    let ticket = TICKETS.fetch_add(1, Ordering::Relaxed) + 1;
    let (qt, shared, action, args) = (qt.clone(), Arc::clone(shared), action.to_string(), args.to_string());
    crate::spawn_named("signature", move || {
        let work = || match (action.as_str(), Place::parse(&action)) {
            (_, Some(place)) => chosen(place, &args),
            ("form", _) => form(&args),
            ("save", _) => save(&args),
            _ => json!({}),
        };
        // A panic still answers: the form never waits for nothing.
        let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|_| json!({ "problem": tr().text("signature-picture-unread", None) }));
        if action == "save" {
            show(&qt, &shared);
        }
        let _ = qt.queue(move |mut sioul| sioul.as_mut().signature_answered(ticket, QString::from(&answer.to_string())));
    });
    ticket
}

/// The form of the address `id` as its settings are; {"problem"} when they
/// do not read: never an empty form, which Save would write over them.
fn form(id: &str) -> Value {
    let read = config::Config::load(&crate::backend::config_path()).and_then(|config| match config.account(id) {
        Some(_) => serde_json::to_value(form_from(&config, &mailsign::folder(), id)).map_err(|e| e.to_string()),
        None => Err(tr().text("mail-no-account", None)),
    });
    read.unwrap_or_else(|problem| json!({ "problem": problem }))
}

fn form_from(config: &config::Config, folder: &Path, id: &str) -> Form {
    let Some(account) = config.account(id) else { return Form::default() };
    let picture = |name: &Option<String>| {
        let name = name.as_deref().map(str::trim).unwrap_or_default();
        mailsign::kept(folder, name).map_or_else(|| if mailsign::is_name(name) { name.to_string() } else { String::new() }, |p| p.data_url())
    };
    Form {
        id: account.id.clone(),
        name: account.name.clone().unwrap_or_default(),
        signature: account.signature.clone().unwrap_or_default(),
        photo: picture(&account.signature_photo),
        logo: picture(&account.signature_logo),
        links: account.signature_links.iter().filter_map(|l| Link::read(l)).collect(),
        in_replies: account.signature_pictures_in_replies,
        opened: None,
    }
}

/// The file chosen for `place`, made small and clean: {"picture"}, or {"problem"} in words.
fn chosen(place: Place, url: &str) -> Value {
    let made = crate::chosen::take(url).and_then(|file| mailsign::pictures::from_file(file.path(), place).map_err(|refused| tr().text(refused.message(), None)));
    match made {
        Ok(picture) => json!({ "picture": picture.data_url() }),
        Err(problem) => json!({ "problem": problem }),
    }
}

/// The links the form holds, an empty line left out; else the first address that cannot be one.
fn links_of(form: &Form) -> Result<Vec<Link>, String> {
    let typed = form.links.iter().filter(|l| !l.label.trim().is_empty() || !l.address.trim().is_empty());
    typed.map(|l| Link::of(&l.label, &l.address).ok_or_else(|| if l.address.trim().is_empty() { l.label.trim() } else { l.address.trim() }.to_string())).collect()
}

/// The form's preview: {"html", "problem"}, the problem a link whose address
/// leads nowhere, "" for none. No file read.
pub(crate) fn preview(text: &str) -> String {
    let form: Form = serde_json::from_str(text).unwrap_or_default();
    let here = |text: &str| match held(text) {
        Held::Here(picture) => Some(picture),
        _ => None,
    };
    let block = Block {
        words: form.signature.trim().to_string(),
        links: form.links.iter().filter_map(|l| Link::of(&l.label, &l.address)).take(mailsign::MOST_LINKS).collect(),
        photo: here(&form.photo),
        logo: here(&form.logo),
        ..Block::default()
    };
    let problem = links_of(&form).err().map(|address| say("signature-link-unread", &[("address", address)])).unwrap_or_default();
    json!({ "html": block.preview(true), "problem": problem }).to_string()
}

/// Keeps the form: {"line"} once written, or {"problem"} and nothing changed.
fn save(text: &str) -> Value {
    let saved = serde_json::from_str::<Form>(text).map_err(|e| e.to_string()).and_then(|form| save_in(&crate::backend::config_path(), &mailsign::folder(), &form).map(|()| form.id));
    match saved {
        Ok(id) => json!({ "line": say("ui-writing-saved", &[("id", id)]) }),
        Err(problem) => json!({ "problem": problem }),
    }
}

fn save_in(path: &Path, folder: &Path, form: &Form) -> Result<(), String> {
    let links = links_of(form).map_err(|address| say("signature-link-unread", &[("address", address)]))?;
    let kept = |text: &str| match held(text) {
        Held::None => Ok(String::new()),
        Held::Elsewhere(name) => Ok(name),
        Held::Here(picture) => mailsign::keep(folder, &picture),
    };
    let writing = Writing {
        name: form.name.clone(),
        signature: form.signature.clone(),
        photo: kept(&form.photo)?,
        logo: kept(&form.logo)?,
        links: links.iter().map(Link::written).collect(),
        pictures_in_replies: form.in_replies,
    };
    // By its name alone: what it opened with is kept already, or let go.
    let named = |text: &str| match held(text) {
        Held::None => String::new(),
        Held::Elsewhere(name) => name,
        Held::Here(picture) => picture.name(),
    };
    let opened = form.opened.as_deref().map(|opened| Writing {
        name: opened.name.clone(),
        signature: opened.signature.clone(),
        photo: named(&opened.photo),
        logo: named(&opened.logo),
        links: opened.links.iter().map(Link::written).collect(),
        pictures_in_replies: opened.in_replies,
    });
    // A picture let go stays kept a while (`tidy`): another device's setting may still name it.
    config::set_writing(path, &form.id, &writing, opened.as_ref())
}

/// At the start, on a thread of its own, where the sharing is off; else after an exchange that
/// went through (`tidy`), whose settings are the last any device wrote.
pub(crate) fn tidy_at_start() {
    if crate::share::here().folder_path().is_none() {
        tidy();
    }
}

/// The pictures no address has named for a month go (`mailsign::tidy`); settings that do not read
/// say nothing of them.
pub(crate) fn tidy() {
    if let Ok(config) = config::Config::load(&crate::backend::config_path())
        && let Err(e) = mailsign::tidy(&mailsign::folder(), &mailsign::unnamed_file(), &config.accounts, sioul_core::zone::now().timestamp().as_second())
    {
        eprintln!("sioul: signatures: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// One pixel.
    const PIXEL: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

    /// A folder of the test's own: its configuration of one address, and its pictures' folder.
    fn home(name: &str, more: &str) -> (PathBuf, PathBuf, PathBuf) {
        let home = std::env::temp_dir().join(format!("sioul-signature-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let path = home.join("config.toml");
        std::fs::write(&path, format!("[[account]]\nid = \"work\"\nkind = \"imap\"\nhost = \"imap.example.org\"\naddress = \"jane@example.org\"\n{more}")).unwrap();
        (home.clone(), path, home.join("signatures"))
    }

    #[test]
    fn a_form_is_kept_and_opened_again() {
        let (home, path, folder) = home("kept", "");
        let photo = Picture::from_data_url(PIXEL).unwrap();
        let link = |label: &str, address: &str| Link { label: label.into(), address: address.into() };
        let mut form = Form { id: "work".into(), name: "Jane".into(), signature: "Jane\nArchitect".into(), photo: photo.data_url(), links: vec![link("Site", "example.org"), link("", " ")], in_replies: true, ..Form::default() };
        save_in(&path, &folder, &form).unwrap();
        let again = form_from(&config::Config::load(&path).unwrap(), &folder, "work");
        assert_eq!((again.name.as_str(), again.signature.as_str(), again.in_replies), ("Jane", "Jane\nArchitect", true));
        assert_eq!(again.photo, photo.data_url());
        assert_eq!(again.links, vec![link("Site", "https://example.org")], "an empty line is no link");
        assert!(folder.join(photo.name()).exists());
        // A link that leads nowhere: said, nothing changed.
        form.links = vec![link("Bad", "javascript:alert(1)")];
        form.name = "Other".into();
        assert!(save_in(&path, &folder, &form).is_err());
        assert_eq!(form_from(&config::Config::load(&path).unwrap(), &folder, "work").name, "Jane");
        // The photo taken off: no longer named, its file kept for a while.
        form.links.clear();
        form.photo.clear();
        save_in(&path, &folder, &form).unwrap();
        assert_eq!(config::Config::load(&path).unwrap().account("work").unwrap().signature_photo, None);
        assert!(folder.join(photo.name()).exists());
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn a_picture_not_arrived_here_yet_stays_named() {
        let (home, path, folder) = home("elsewhere", "signature_logo = \"0123456789abcdef.png\"\n");
        let form = form_from(&config::Config::load(&path).unwrap(), &folder, "work");
        assert_eq!(form.logo, "0123456789abcdef.png");
        save_in(&path, &folder, &form).unwrap();
        assert_eq!(config::Config::load(&path).unwrap().account("work").unwrap().signature_logo.as_deref(), Some("0123456789abcdef.png"));
        let _ = std::fs::remove_dir_all(home);
    }

    /// Save writes what was changed in the form alone: what another device wrote while it was open stays.
    #[test]
    fn save_leaves_what_came_while_the_form_was_open() {
        let (home, path, folder) = home("meanwhile", "signature = \"Jane\"\n");
        let opened = form_from(&config::Config::load(&path).unwrap(), &folder, "work");
        // The logo and the words come from another device; the name is changed here.
        save_in(&path, &folder, &Form { signature: "Jane\nArchitect".into(), logo: PIXEL.into(), ..opened.clone() }).unwrap();
        save_in(&path, &folder, &Form { name: "Jane Doe".into(), opened: Some(Box::new(opened.clone())), ..opened }).unwrap();
        let now = form_from(&config::Config::load(&path).unwrap(), &folder, "work");
        assert_eq!((now.name.as_str(), now.signature.as_str(), now.logo.as_str()), ("Jane Doe", "Jane\nArchitect", PIXEL));
        let _ = std::fs::remove_dir_all(home);
    }

    /// Where the sharing is on, pictures are let go only after an exchange that went through.
    #[test]
    fn pictures_are_let_go_after_an_exchange_alone() {
        let (outside, share, here) = (include_str!("outside.rs"), include_str!("share.rs"), include_str!("signatures.rs"));
        assert!(outside.contains("crate::signatures::tidy_at_start();") && !outside.contains("signatures::tidy();"));
        let after = share.split("fn exchanged(").nth(1).unwrap().split("\n}\n").next().unwrap();
        let whole = after.split("if outcome.problems.is_empty() && outcome.pending == 0").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(whole.contains("crate::signatures::tidy();"), "{whole}");
        assert!(here.contains("if crate::share::here().folder_path().is_none() {\n        tidy();"));
    }

    #[test]
    fn the_preview_draws_the_form_and_says_a_link_that_leads_nowhere() {
        let read = |text: &str| -> Value { serde_json::from_str(&preview(text)).unwrap() };
        let good = read(r#"{"signature":"**Jane**","links":[{"label":"Site","address":"example.org"}]}"#);
        assert!(good["html"].as_str().unwrap().contains("<a href=\"https://example.org\">Site</a>"));
        assert_eq!(good["problem"], "");
        assert_ne!(read(r#"{"links":[{"label":"Site","address":"file:///etc/passwd"}]}"#)["problem"], "");
    }
}
