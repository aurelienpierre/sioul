// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The people's pictures in the window (`sioul_core::faces`): each row asks
//! for its sender's picture as kept here; what is missing waits in a short
//! list, and the minute's tick asks the web for it, off the window's thread,
//! on the networks Mail's settings allow (`[mail] pictures_network`), then
//! shows the mail again.

use crate::backend::{QtThread, Shared, load_config, offline};
use sioul_core::faces::{Faces, Wanted};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// The contacts' photos are read again after this long.
const FRESH: Duration = Duration::from_secs(120);
/// At most this many addresses wait for their picture; at most this many asked a tick.
const WAITING: usize = 300;
const A_TICK: usize = 40;
/// At most this many steps for one address in a tick: Gravatar, the host's
/// icon, the registrable domain's, the links' site and its icon.
const STEPS: usize = 6;

/// What is known now of the people's pictures, read again every two minutes.
pub(crate) fn faces(shared: &Shared) -> Arc<Faces> {
    let mut kept = shared.faces.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((at, faces)) = kept.as_ref()
        && at.elapsed() < FRESH
    {
        return faces.clone();
    }
    let config = load_config();
    let words = sioul_core::words::Words::of(&config);
    let faces = Arc::new(Faces::new(&sioul_core::contacts::all(), config.mail.gravatar(), words.brands.shared.clone(), sioul_core::reach::region(&config)).with_words(&words).with_sites(&sioul_core::sites::sites(&config)));
    *kept = Some((Instant::now(), faces.clone()));
    faces
}

/// Whether a row may ask the web for its sender's picture: never for spam,
/// forged or hostile mail, nor for anything in a Junk or Trash folder (review
/// of 10 December, F4), so that Sioul never fetches from a spammer's host.
/// Any other sender's site is asked, a stranger's too (`Faces::wanted`).
pub(crate) fn asks(spam: &str, trust_level: &str, hostile: bool, role: sioul_core::folders::Role) -> bool {
    use sioul_core::folders::Role;
    spam.is_empty() && trust_level != "forged" && !hostile && !matches!(role, Role::Junk | Role::Trash)
}

/// The picture beside `address`, as a URL, "" for its initials; when the row
/// `asks`, what is missing noted for the next tick. `file`: the row's
/// message, read for its links only when its sender is `verified`
/// (`sioul_core::faces::linked_domain`), never another's.
pub(crate) fn row_picture(shared: &Shared, faces: &Faces, address: &str, asks: bool, file: &str, trust_level: &str) -> String {
    if asks { picture(shared, faces, address, if trust_level == "verified" { file } else { "" }) } else { faces.picture(address) }
}

/// The picture beside `address`, as a URL, "" for its initials; what is
/// missing noted, for the next tick, with `file` (a verified message of
/// theirs, "" for none).
pub(crate) fn picture(shared: &Shared, faces: &Faces, address: &str, file: &str) -> String {
    if faces.wanted(address).is_some()
        && let Ok(mut waiting) = shared.faces_wanted.lock()
    {
        let address = sioul_core::faces::normal(address);
        let room = waiting.len() < WAITING;
        match waiting.get_mut(&address) {
            Some(kept) if kept.is_empty() => *kept = file.to_string(),
            Some(_) => {}
            None if room => {
                waiting.insert(address, file.to_string());
            }
            None => {}
        }
    }
    faces.picture(address)
}

/// Whether pictures from the web may come on the network this device is on:
/// the senders' pictures, and a message's own without a click (review S3).
pub(crate) fn network_allows(config: &sioul_core::config::Config) -> bool {
    let metered = if cfg!(target_os = "android") { crate::spam::phone_power().metered } else { sioul_sync::power::kept_power().and_then(|p| p.metered) };
    config.mail.pictures_on(metered == Some(true))
}

/// The pictures waiting, asked of the web: one round at a time; the mail
/// shown again when one came.
pub(crate) fn tick(qt: &QtThread, shared: &Arc<Shared>) {
    if offline() || shared.faces_wanted.lock().map(|w| w.is_empty()).unwrap_or(true) || !network_allows(&load_config()) {
        return;
    }
    if shared.faces_fetching.swap(true, Ordering::SeqCst) {
        return;
    }
    let (qt, shared) = (qt.clone(), shared.clone());
    crate::spawn_named("faces", move || {
        let addresses: Vec<(String, String)> = match shared.faces_wanted.lock() {
            Ok(mut waiting) => {
                let taken: Vec<(String, String)> = waiting.iter().take(A_TICK).map(|(a, f)| (a.clone(), f.clone())).collect();
                for (a, _) in &taken {
                    waiting.remove(a);
                }
                taken
            }
            Err(_) => Vec::new(),
        };
        let faces = faces(&shared);
        let mut came = false;
        for (address, file) in addresses {
            // Gravatar first; when it has none, the sender's host's icon, its
            // registrable domain's, then the site its message's links point
            // to: each step leaves its mark, so the next one is asked at once.
            for _ in 0..STEPS {
                match faces.wanted(&address) {
                    Some(Wanted::Gravatar(hash)) => match sioul_sync::favicon::gravatar(&hash, &faces.folder) {
                        Ok(Some(_)) => {
                            came = true;
                            break;
                        }
                        Ok(None) => said_none(&faces.folder, &hash),
                        Err(_) => break,
                    },
                    Some(Wanted::Icon(domain)) => match sioul_sync::favicon::fetch_domain(&domain, &faces.folder) {
                        Ok(_) => {
                            came = true;
                            break;
                        }
                        Err(_) => said_none(&faces.folder, &domain),
                    },
                    Some(Wanted::Links(domain)) => {
                        // Only a verified message of theirs is read, and only for its links' hosts.
                        if file.is_empty() {
                            break;
                        }
                        let site = crate::files::read(&file).ok().and_then(|raw| sioul_core::faces::linked_domain(&raw, &address, &faces.shared, &faces.brands));
                        sioul_core::faces::note_site(&faces.folder, &domain, site.as_deref());
                    }
                    None => break,
                }
            }
        }
        shared.faces_fetching.store(false, Ordering::SeqCst);
        if came {
            // The rows ask again, the pictures kept now among what they find.
            crate::mail::show_mail(&qt, &shared);
        }
    });
}

/// The web said `name` has no picture: believed a week (`faces::NONE_FRESH`).
fn said_none(folder: &std::path::Path, name: &str) {
    let _ = crate::files::create_dir_all(folder);
    let _ = crate::files::write(sioul_core::faces::none_mark(folder, name), b"");
}

/// A message laid out for reading with its sender's picture as kept
/// (`face`, a file URL, "" for their initials): what the list's row found;
/// nothing is asked of the web for an open message.
pub(crate) fn with_face(reading: &str, shared: &Shared) -> String {
    let Ok(mut value) = serde_json::from_str::<serde_json::Value>(reading) else { return reading.to_string() };
    let address = value.get("from_address").and_then(|a| a.as_str()).unwrap_or_default().to_string();
    match value.as_object_mut() {
        Some(fields) if !address.is_empty() => {
            fields.insert("face".into(), serde_json::Value::String(faces(shared).picture(&address)));
            value.to_string()
        }
        _ => reading.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sioul_core::folders::Role;

    /// Nothing in Junk or Trash, spam, forged or hostile asks the web for its
    /// sender's picture (review of 10 December, F4), in the mailbox, a folder
    /// or a search alike: they all go through `asks` and `row_picture`. Mail
    /// elsewhere, a stranger's too, is noted for the next tick.
    #[test]
    fn junk_and_spam_ask_the_web_nothing() {
        let shared = Shared::default();
        let faces = Faces { gravatar: true, ..Faces::default() };
        let ana = "ana@example.org";
        for (spam, trust, hostile, role, what) in [
            ("", "verified", false, Role::Junk, "in Junk"),
            ("", "verified", false, Role::Trash, "in Trash"),
            ("your provider: spam", "verified", false, Role::Inbox, "spam"),
            ("", "forged", false, Role::Inbox, "forged"),
            ("", "verified", true, Role::Inbox, "hostile"),
        ] {
            assert!(!asks(spam, trust, hostile, role), "{what}");
            row_picture(&shared, &faces, ana, asks(spam, trust, hostile, role), "/mail/cur/1", trust);
            assert!(shared.faces_wanted.lock().unwrap().is_empty(), "{what}: nothing noted for the web");
        }
        assert!(asks("", "verified", false, Role::Inbox));
        row_picture(&shared, &faces, ana, true, "/mail/cur/2", "unverified");
        assert_eq!(shared.faces_wanted.lock().unwrap().get(ana).map(String::as_str), Some(""), "the inbox: asked at the next tick, its message's links not read unverified");
        row_picture(&shared, &faces, ana, true, "/mail/cur/3", "verified");
        assert_eq!(shared.faces_wanted.lock().unwrap().get(ana).map(String::as_str), Some("/mail/cur/3"), "a verified message of theirs: its links may stand in");
    }
}
