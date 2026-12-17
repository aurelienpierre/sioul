// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The people's pictures in the window (`sioul_core::faces`): each row asks
//! for its sender's picture as kept here; what is missing waits in a short
//! list, asked of the web as soon as the rows are shown (and at the minute's
//! tick), off the window's thread, on the networks Mail's settings allow
//! (`[mail] pictures_network`). A few sites are asked at once, never one
//! domain twice at once, and the mail is shown again as pictures come, at
//! most once a second.

use crate::backend::{QtThread, Shared, load_config, offline};
use sioul_core::faces::{Faces, Wanted};
use std::collections::BTreeSet;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The contacts' photos are read again after this long.
const FRESH: Duration = Duration::from_secs(120);
/// At most this many addresses wait for their picture.
const WAITING: usize = 300;
/// At most this many steps for one address: Gravatar, the host's icon, the
/// registrable domain's, your site's, the links' site and its icon.
const STEPS: usize = 6;
/// At most this many addresses asked of the web at once, each of another domain.
const AT_ONCE: usize = 6;
/// The mail is shown again at most this often while pictures come.
const REFRESH: Duration = Duration::from_secs(1);
/// An address whose asking stopped short (the network failed, its links
/// not readable yet) waits this long before it is asked again.
const REST: Duration = Duration::from_secs(10 * 60);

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
    // The cards as the local index read them last (its reading kept, order included), rather
    // than every card read again each two minutes (perf, 16 December 2026); read now before any.
    let known = crate::work::loaded_known(shared);
    let read;
    let cards: &[sioul_core::contacts::Contact] = match &known {
        Some(loaded) => &loaded.contacts,
        None => {
            read = sioul_core::contacts::all();
            &read
        }
    };
    let faces = Arc::new(Faces::new(cards, config.mail.gravatar(), words.brands.shared.clone(), sioul_core::reach::region(&config)).with_words(&words).with_sites(&sioul_core::sites::sites(&config)));
    *kept = Some((Instant::now(), faces.clone()));
    faces
}

/// Whether a row may ask the web for its sender's picture: never for spam,
/// forged or hostile mail, nor for anything in a Junk or Trash folder (review
/// of 10 December, F4), so that Sioul never fetches from a spammer's host.
/// Any other sender's site is asked, a stranger's too (`Faces::wanted`).
pub(crate) fn asks(spam: &str, trust_level: &str, hostile: bool, role: sioul_core::folders::Role) -> bool {
    use sioul_core::folders::Role;
    spam.is_empty() && trust_level != "forged" && !hostile && !matches!(role, Role::Junk | Role::Trash | Role::Forged)
}

/// The picture beside `address`, as a URL, "" for its initials; when the row
/// `asks`, what is missing noted for the next tick. `file`: the row's
/// message, read for its links only when its sender is `verified`
/// (`sioul_core::faces::linked_domain`), never another's. A row usurped by
/// a borrowed name, or lying in the folder for usurped mail (`borrowed`:
/// `MailItem::usurped`), gets none, not even one kept already (decided 16
/// December 2026): a forgery of a domain you get genuine mail from would
/// wear that domain's icon. A domain's DMARC failure alone keeps the picture
/// kept (badly configured servers, old keys), though nothing is asked of the
/// web for it (`asks`).
pub(crate) fn row_picture(shared: &Shared, faces: &Faces, address: &str, asks: bool, file: &str, trust_level: &str, borrowed: bool) -> String {
    if borrowed {
        String::new()
    } else if asks {
        picture(shared, faces, address, if trust_level == "verified" { file } else { "" })
    } else {
        faces.picture(address)
    }
}

/// The picture beside `address`, as a URL, "" for its initials; what is
/// missing noted, for the next tick, with `file` (a verified message of
/// theirs, "" for none).
pub(crate) fn picture(shared: &Shared, faces: &Faces, address: &str, file: &str) -> String {
    if faces.wanted(address).is_some()
        && !resting(shared, address)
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

/// Whether `address`'s asking stopped short lately (`REST`).
fn resting(shared: &Shared, address: &str) -> bool {
    let address = sioul_core::faces::normal(address);
    shared.faces_rested.lock().is_ok_and(|rested| rested.get(&address).is_some_and(|at| at.elapsed() < REST))
}

/// The pictures waiting, asked of the web: one run at a time, several sites
/// at once (`drain`); the mail shown again as they come (`as_they_come`).
/// Called at the minute's tick and once the mail's rows are shown.
pub(crate) fn tick(qt: &QtThread, shared: &Arc<Shared>) {
    if offline() || shared.faces_wanted.lock().map(|w| w.is_empty()).unwrap_or(true) || !network_allows(&load_config()) {
        return;
    }
    if shared.faces_fetching.swap(true, Ordering::SeqCst) {
        return;
    }
    let (qt, shared) = (qt.clone(), shared.clone());
    crate::spawn_named("faces", move || {
        let (came, comes) = std::sync::mpsc::channel::<()>();
        let shows = {
            let shared = shared.clone();
            crate::spawn_named("faces-shown", move || as_they_come(&comes, || crate::mail::show_mail(&qt, &shared)))
        };
        // The sender goes with the closure at the end of the run: the last pictures are shown then.
        drain(&shared, AT_ONCE, &|address: &str, file: &str| ask(&shared, address, file), &move || {
            let _ = came.send(());
        });
        let _ = shows.join();
        shared.faces_fetching.store(false, Ordering::SeqCst);
    });
}

/// How one address's asking ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asked {
    /// A picture came.
    Came,
    /// Every step left its mark: nothing more to ask for now.
    Done,
    /// It stopped short and left no mark (the network failed, a domain being
    /// asked by another address, its links not readable): it rests a while.
    Short,
}

/// The addresses waiting in `shared.faces_wanted`, `ask`ed by `at_once`
/// threads, until none waits: two addresses of the same main domain never
/// at once, so that one site is never asked twice at the same time; each
/// picture that came told to `came`.
pub(crate) fn drain(shared: &Shared, at_once: usize, ask: &(dyn Fn(&str, &str) -> Asked + Sync), came: &(dyn Fn() + Sync)) {
    let busy: Mutex<BTreeSet<String>> = Mutex::default();
    let next = || -> Option<(String, String, String)> {
        let mut waiting = shared.faces_wanted.lock().ok()?;
        let mut busy = busy.lock().ok()?;
        let (address, group) = waiting.keys().map(|a| (a.clone(), group_of(a))).find(|(_, group)| !busy.contains(group))?;
        let file = waiting.remove(&address).unwrap_or_default();
        busy.insert(group.clone());
        Some((address, file, group))
    };
    std::thread::scope(|scope| {
        for _ in 0..at_once.max(1) {
            sioul_core::thread_names::spawn_scoped(scope, "faces-ask", || {
                while let Some((address, file, group)) = next() {
                    let asked = ask(&address, &file);
                    if let Ok(mut busy) = busy.lock() {
                        busy.remove(&group);
                    }
                    match asked {
                        Asked::Came => came(),
                        Asked::Short => {
                            if let Ok(mut rested) = shared.faces_rested.lock() {
                                rested.insert(address, Instant::now());
                            }
                        }
                        Asked::Done => {}
                    }
                }
            });
        }
    });
}

/// The main domain of an address (`example.com` for `news@mail.example.com`):
/// the addresses of one domain are asked one after the other.
fn group_of(address: &str) -> String {
    address.rsplit_once('@').map_or_else(|| address.to_string(), |(_, host)| sioul_core::spam::tokenize::registrable(host))
}

/// Calls `show` as pictures come (each one sent on `comes`): at once for the
/// first, then at most once each `REFRESH` for those that came meanwhile,
/// and once more at the end when some came since the last.
fn as_they_come(comes: &Receiver<()>, show: impl Fn()) {
    let mut pending = comes.recv().is_ok();
    while pending {
        show();
        pending = false;
        let until = Instant::now() + REFRESH;
        loop {
            match comes.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(()) => pending = true,
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => {
                    if pending {
                        show();
                    }
                    return;
                }
            }
        }
        if !pending {
            pending = comes.recv().is_ok();
        }
    }
}

/// `address`'s picture asked of the web: Gravatar first; when it has none,
/// the sender's host's icon, its registrable domain's, your site's, then the
/// site its message's links point to: each step leaves its mark, so the next
/// one is asked at once. A domain another address is asking now is left to it.
fn ask(shared: &Shared, address: &str, file: &str) -> Asked {
    let faces = faces(shared);
    for _ in 0..STEPS {
        match faces.wanted(address) {
            Some(Wanted::Gravatar(hash)) => match sioul_sync::favicon::gravatar(&hash, &faces.folder) {
                Ok(Some(_)) => return Asked::Came,
                Ok(None) => said_none(&faces.folder, &hash),
                Err(_) => return Asked::Short,
            },
            Some(Wanted::Icon(domain)) => {
                let Some(_asking) = Asking::take(shared, &domain) else { return Asked::Short };
                match sioul_sync::favicon::fetch_domain(&domain, &faces.folder) {
                    Ok(_) => return Asked::Came,
                    Err(_) => said_none(&faces.folder, &domain),
                }
            }
            Some(Wanted::Links(domain)) => {
                // Only a verified message of theirs is read, and only for its links' hosts.
                if file.is_empty() {
                    return Asked::Short;
                }
                let Ok(raw) = crate::files::read(file) else { return Asked::Short };
                let site = sioul_core::faces::linked_domain(&raw, address, &faces.shared, &faces.brands);
                sioul_core::faces::note_site(&faces.folder, &domain, site.as_deref());
            }
            None => return Asked::Done,
        }
    }
    Asked::Done
}

/// A domain being asked of the web by one address, so that no other asks it
/// at the same time (a links' site several senders share); let go when dropped.
struct Asking<'a> {
    shared: &'a Shared,
    domain: String,
}

impl<'a> Asking<'a> {
    fn take(shared: &'a Shared, domain: &str) -> Option<Asking<'a>> {
        let mut asking = shared.faces_asking.lock().ok()?;
        asking.insert(domain.to_string()).then(|| Asking { shared, domain: domain.to_string() })
    }
}

impl Drop for Asking<'_> {
    fn drop(&mut self) {
        if let Ok(mut asking) = self.shared.faces_asking.lock() {
            asking.remove(&self.domain);
        }
    }
}

/// The web said `name` has no picture: believed a week (`faces::NONE_FRESH`).
fn said_none(folder: &std::path::Path, name: &str) {
    let _ = crate::files::create_dir_all(folder);
    let _ = crate::files::write(sioul_core::faces::none_mark(folder, name), b"");
}

/// A message laid out for reading with its sender's picture as kept
/// (`face`, a file URL, "" for their initials): what the list's row found;
/// nothing is asked of the web for an open message. A message borrowing a
/// name (its banner's claim, `forged`), or usurped by its folder or your
/// word (`standing`), shows none, as its row.
pub(crate) fn with_face(reading: &str, shared: &Shared) -> String {
    with_face_of(reading, |address| faces(shared).picture(address))
}

/// `with_face`, the picture kept for an address given by `kept`.
fn with_face_of(reading: &str, kept: impl FnOnce(&str) -> String) -> String {
    let Ok(mut value) = serde_json::from_str::<serde_json::Value>(reading) else { return reading.to_string() };
    let address = value.get("from_address").and_then(|a| a.as_str()).unwrap_or_default().to_string();
    // Usurped or spam, whoever said it: its sign takes the picture's place (decided 16 December
    // 2026). A domain's failed check alone is « Non confirmé », never usurped, and keeps it.
    let claims = value.pointer("/forged/claims").and_then(|c| c.as_str()).is_some_and(|c| !c.is_empty());
    let signed = matches!(value.pointer("/standing/now").and_then(|n| n.as_str()), Some("usurped" | "spam"));
    let usurped = claims || signed;
    match value.as_object_mut() {
        Some(fields) if !address.is_empty() => {
            fields.insert("face".into(), serde_json::Value::String(if usurped { String::new() } else { kept(&address) }));
            value.to_string()
        }
        _ => reading.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pictures' index takes the cards from the local index's reading
    /// when one is known, never reading every card again (perf, 16 December
    /// 2026: five jobs read every card at each minute).
    #[test]
    fn the_pictures_take_the_cards_the_local_index_read() {
        let source = std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/faces.rs")).unwrap();
        let start = source.find("pub(crate) fn faces(shared: &Shared)").unwrap();
        let body = &source[start..start + source[start..].find("\n}\n").unwrap()];
        let known = body.find("crate::work::loaded_known(shared)").expect("the local index's reading asked first");
        assert!(body.find("contacts::all()").is_some_and(|read| read > known), "read only when none is known");
    }
    use sioul_core::folders::Role;

    /// The waiting addresses are asked several at once, never two of one
    /// main domain at the same time, each exactly once; each picture that
    /// came is told; an address that stopped short rests (`REST`).
    #[test]
    fn several_sites_are_asked_at_once_never_one_twice() {
        use std::sync::atomic::AtomicUsize;
        let shared = Shared::default();
        let addresses = ["a@one.example", "b@mail.one.example", "c@two.example", "d@three.example", "e@four.example", "f@five.example", "g@six.example", "h@seven.example", "i@eight.example", "short@nine.example"];
        for address in addresses {
            shared.faces_wanted.lock().unwrap().insert(address.into(), String::new());
        }
        let (active, most, asked, came) = (AtomicUsize::new(0), AtomicUsize::new(0), Mutex::new(Vec::<String>::new()), AtomicUsize::new(0));
        let groups = Mutex::new(Vec::<String>::new());
        let twice = AtomicUsize::new(0);
        let ask = |address: &str, _file: &str| -> Asked {
            let group = group_of(address);
            {
                let mut groups = groups.lock().unwrap();
                if groups.contains(&group) {
                    twice.fetch_add(1, Ordering::SeqCst);
                }
                groups.push(group.clone());
            }
            let now = active.fetch_add(1, Ordering::SeqCst) + 1;
            most.fetch_max(now, Ordering::SeqCst);
            // Wait (ten seconds at most) until another address is asked at the same time.
            let started = Instant::now();
            while most.load(Ordering::SeqCst) < 2 && started.elapsed() < Duration::from_secs(10) {
                std::thread::sleep(Duration::from_millis(2));
            }
            std::thread::sleep(Duration::from_millis(20));
            active.fetch_sub(1, Ordering::SeqCst);
            groups.lock().unwrap().retain(|g| *g != group);
            asked.lock().unwrap().push(address.to_string());
            if address.starts_with("short") { Asked::Short } else if address.starts_with('a') { Asked::Done } else { Asked::Came }
        };
        drain(&shared, AT_ONCE, &ask, &|| {
            came.fetch_add(1, Ordering::SeqCst);
        });
        let mut asked = asked.into_inner().unwrap();
        asked.sort();
        assert_eq!(asked, addresses.iter().map(|a| a.to_string()).collect::<Vec<_>>(), "each once");
        assert!((2..=AT_ONCE).contains(&most.load(Ordering::SeqCst)), "{}", most.load(Ordering::SeqCst));
        assert_eq!(twice.load(Ordering::SeqCst), 0, "one main domain never asked twice at once");
        assert_eq!(came.load(Ordering::SeqCst), 8);
        assert!(shared.faces_wanted.lock().unwrap().is_empty());
        assert!(shared.faces_rested.lock().unwrap().contains_key("short@nine.example"));
        // Resting: not noted again for the web while its rest lasts.
        let faces = Faces { gravatar: true, ..Faces::default() };
        row_picture(&shared, &faces, "Short@Nine.example", true, "", "verified", false);
        assert!(shared.faces_wanted.lock().unwrap().is_empty(), "it rests");
        if let Some(long_ago) = Instant::now().checked_sub(REST + Duration::from_secs(1)) {
            shared.faces_rested.lock().unwrap().insert("short@nine.example".into(), long_ago);
            row_picture(&shared, &faces, "short@nine.example", true, "", "verified", false);
            assert!(shared.faces_wanted.lock().unwrap().contains_key("short@nine.example"), "its rest over");
        }
    }

    /// The mail is shown again at once for the first picture, then once for
    /// all those that came within the next second or by the end of the run;
    /// never when none came.
    #[test]
    fn the_mail_is_shown_again_as_pictures_come() {
        let shows = |sent: usize| {
            let (came, comes) = std::sync::mpsc::channel::<()>();
            for _ in 0..sent {
                came.send(()).unwrap();
            }
            drop(came);
            let shown = std::cell::Cell::new(0);
            as_they_come(&comes, || shown.set(shown.get() + 1));
            shown.get()
        };
        assert_eq!(shows(0), 0);
        assert_eq!(shows(1), 1);
        assert_eq!(shows(6), 2, "the first at once, the five others together");
    }

    /// A row usurped by a borrowed name or by its folder gets no picture,
    /// not even one kept already (decided 16 December 2026): the mailbox's,
    /// a folder's and a search's rows alike (`row_picture`), and the reader
    /// (`with_face`). A domain's DMARC failure alone keeps the picture kept,
    /// nothing asked of the web; genuine mail keeps it.
    #[test]
    fn usurped_mail_wears_no_picture() {
        let shared = Shared::default();
        let kept = "file:///pictures/web.example.png";
        let faces = Faces { photos: [("service@web.example".to_string(), kept.to_string())].into(), ..Faces::default() };
        let address = "service@web.example";
        assert_eq!(row_picture(&shared, &faces, address, false, "", "forged", true), "");
        assert_eq!(row_picture(&shared, &faces, address, true, "/mail/cur/1", "forged", true), "");
        assert!(shared.faces_wanted.lock().unwrap().is_empty(), "nothing asked of the web either");
        assert_eq!(row_picture(&shared, &faces, address, false, "", "verified", false), kept);
        // A domain's failed check alone (« Non confirmé », not usurped): the picture kept stays,
        // nothing asked of the web (a badly configured server, an old key).
        assert_eq!(row_picture(&shared, &faces, address, asks("", "forged", false, Role::Inbox), "/mail/cur/2", "forged", false), kept);
        assert!(shared.faces_wanted.lock().unwrap().is_empty());
        let face = |reading: serde_json::Value| serde_json::from_str::<serde_json::Value>(&with_face_of(&reading.to_string(), |_| kept.to_string())).unwrap()["face"].clone();
        assert_eq!(face(serde_json::json!({ "from_address": address, "standing": { "now": "usurped", "by": "sioul" }, "forged": { "claims": "PayPal" } })), "", "a borrowed name");
        assert_eq!(face(serde_json::json!({ "from_address": address, "standing": { "now": "usurped", "by": "folder" }, "forged": null })), "", "in the folder for usurped mail");
        assert_eq!(face(serde_json::json!({ "from_address": address, "standing": { "now": "usurped", "by": "you" }, "forged": null })), "", "your word");
        assert_eq!(face(serde_json::json!({ "from_address": address, "standing": { "now": "usurped", "by": "sioul" }, "forged": { "claims": "" } })), "", "a known identity's domain disowning it");
        assert_eq!(face(serde_json::json!({ "from_address": address, "standing": { "now": "spam", "by": "folder" }, "forged": null })), "", "spam: its sign");
        assert_eq!(face(serde_json::json!({ "from_address": address, "standing": { "now": "legitimate", "by": "nobody" }, "forged": null })), kept);
    }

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
            ("", "verified", false, Role::Forged, "in the forged-mail folder"),
            ("your provider: spam", "verified", false, Role::Inbox, "spam"),
            ("", "forged", false, Role::Inbox, "forged"),
            ("", "verified", true, Role::Inbox, "hostile"),
        ] {
            assert!(!asks(spam, trust, hostile, role), "{what}");
            row_picture(&shared, &faces, ana, asks(spam, trust, hostile, role), "/mail/cur/1", trust, false);
            assert!(shared.faces_wanted.lock().unwrap().is_empty(), "{what}: nothing noted for the web");
        }
        assert!(asks("", "verified", false, Role::Inbox));
        row_picture(&shared, &faces, ana, true, "/mail/cur/2", "unverified", false);
        assert_eq!(shared.faces_wanted.lock().unwrap().get(ana).map(String::as_str), Some(""), "the inbox: asked at the next tick, its message's links not read unverified");
        row_picture(&shared, &faces, ana, true, "/mail/cur/3", "verified", false);
        assert_eq!(shared.faces_wanted.lock().unwrap().get(ana).map(String::as_str), Some("/mail/cur/3"), "a verified message of theirs: its links may stand in");
    }
}
