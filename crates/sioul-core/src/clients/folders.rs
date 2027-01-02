// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What the clients' files still hold in a folder, and all of it moved at
//! once (docs/clients.md, "Two templates"): a folder taken out of the
//! template stays in the files that hold something there.
//!
//! Each thing moved is one write of its own file, so a stop midway leaves it
//! whole in one folder or the other, and moving again takes the rest. One
//! that can't be moved stays and is counted; the others go on.

use super::door::Door;
use super::template::Settings;
use super::{Error, file, record};
use std::collections::BTreeMap;

/// What one folder holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Held {
    /// Notes and attachments.
    pub things: usize,
    /// The clients whose files hold them.
    pub clients: usize,
}

/// What the clients' files hold in each folder of the template, by its id. A
/// client's own folders are left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Holding {
    pub folders: BTreeMap<String, Held>,
    /// Notes and attachments that do not open: their folder can't be told.
    pub unread: usize,
}

/// What each folder holds, read now.
pub fn holding(door: &dyn Door) -> Result<Holding, Error> {
    let mut out = Holding::default();
    for id in record::ids(door)? {
        let own = match file::own_folders(door, &id) {
            Err(Error::Damaged(_)) => BTreeMap::new(),
            own => own?,
        };
        let (notes, files) = (file::notes(door, &id)?, file::attachments(door, &id)?);
        out.unread += notes.damaged + files.damaged;
        let mut here: BTreeMap<String, usize> = BTreeMap::new();
        for folder in notes.items.into_iter().map(|n| n.folder).chain(files.items.into_iter().map(|a| a.folder)).filter(|f| !f.is_empty() && !own.contains_key(f)) {
            *here.entry(folder).or_default() += 1;
        }
        for (folder, things) in here {
            let held = out.folders.entry(folder).or_default();
            held.things += things;
            held.clients += 1;
        }
    }
    Ok(out)
}

/// A note or an attachment moved, as its Undo needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    pub client: String,
    pub id: String,
    pub note: bool,
    /// Its own health mark before it left: it may have taken its folder's.
    pub health: bool,
    /// As the move left it: changed since, an Undo leaves it where it is.
    pub generation: u64,
}

/// A move of a folder's contents, done.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Moving {
    pub from: String,
    pub moved: Vec<Moved>,
    /// What is still there: changed meanwhile, refused, or in the file of a client that does not open.
    pub stayed: usize,
    /// Notes and attachments that do not open (`Holding::unread`): any of them may be there too.
    pub unread: usize,
}

/// Everything the clients' files hold in the folder `from`, no longer in the
/// template, put in `to` ("" in no folder). What was health by its folder
/// keeps the mark as its own (`file::move_keeps_health`).
pub fn move_all(door: &dyn Door, from: &str, to: &str, settings: &Settings) -> Result<Moving, Error> {
    // Brought back, or `to` taken out, on another device meanwhile.
    if settings.folder.get(from).is_none_or(|f| f.removed == 0) || !to.is_empty() && settings.folder.get(to).is_none_or(|f| f.removed > 0) {
        return Err(Error::NotFound);
    }
    let mut out = Moving { from: from.to_string(), ..Moving::default() };
    for id in record::ids(door)? {
        if let Err(e) = file::move_folder_contents(door, &id, from, to, settings, &mut out) {
            eprintln!("sioul: clients: a folder's contents of one client not moved: {e}");
            out.stayed += 1;
        }
    }
    // Counted again where it can be: what arrived meanwhile, and all that a client that refused holds.
    if let Ok(left) = holding(door) {
        out.stayed = left.folders.get(from).map_or(0, |h| h.things);
        out.unread = left.unread;
    }
    if !out.moved.is_empty() {
        crate::changes::said(crate::changes::Kind::Clients);
    }
    Ok(out)
}

/// The Undo of `move_all`: each thing back in its folder, its own health mark
/// as it was. One changed since stays where it is. How many stayed.
pub fn put_back(door: &dyn Door, moving: &Moving, settings: &Settings) -> usize {
    let mut stayed = 0;
    for m in &moving.moved {
        if let Err(e) = file::put_in_folder(door, m, &moving.from, settings) {
            eprintln!("sioul: clients: a thing moved out of a folder not put back: {e}");
            stayed += 1;
        }
    }
    crate::changes::said(crate::changes::Kind::Clients);
    stayed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clients::door::Memory;
    use crate::clients::file::{Note, attach, attachments, note, notes, write_note};
    use crate::clients::record::{Billing, make};

    fn template() -> Settings {
        Settings::of(&toml::from_str("folders_version = 2\n[folder.care]\nname = \"Care\"\nhealth = true\nremoved = 2\n[folder.plans]\nname = \"Plans\"\n[folder.old]\nname = \"Old\"\nremoved = 1\n").unwrap())
    }

    /// Two clients' notes and attachments in a folder taken out of the template: counted, moved in one
    /// act, each health by its own mark from then on, and put back by its Undo as they were; what the
    /// person changed since stays. Nothing is lost nor there twice.
    #[test]
    fn a_folder_taken_out_is_emptied_at_once() {
        let (door, s) = (Memory::new(), template());
        let ids: Vec<String> = ["Marie Exemple", "Robin Exemple", "Sam Exemple"].iter().map(|n| make(&door, n, &[], Billing::default()).unwrap().id).collect();
        let put = |id: &str, folder: &str, text: &str| write_note(&door, id, &Note { folder: folder.into(), text: text.into(), ..Note::default() }, &s).unwrap().id;
        let (first, second) = (put(&ids[0], "care", "one\n"), put(&ids[1], "care", "two\n"));
        let other = put(&ids[2], "plans", "three\n");
        let pdf = attach(&door, &ids[0], "Plan.pdf", "care", "", "application/pdf", b"%PDF", &s).unwrap().id;
        let held = holding(&door).unwrap();
        assert_eq!((held.folders["care"], held.folders["plans"], held.unread), (Held { things: 3, clients: 2 }, Held { things: 1, clients: 1 }, 0));

        let done = move_all(&door, "care", "plans", &s).unwrap();
        assert_eq!((done.moved.len(), done.stayed), (3, 0));
        assert_eq!(holding(&door).unwrap().folders, [("plans".to_string(), Held { things: 4, clients: 3 })].into());
        let of = |id: &str, n: &str| note(&door, id, n).unwrap().unwrap();
        assert!(of(&ids[0], &first).health && of(&ids[1], &second).health && attachments(&door, &ids[0]).unwrap().items[0].health, "the folder's mark goes with what leaves it");
        assert!(!of(&ids[2], &other).health);
        assert_eq!((of(&ids[0], &first).text.as_str(), notes(&door, &ids[0]).unwrap().items.len()), ("one\n", 1));

        // One changed since: it stays, the others go back without the mark they took.
        let mut changed = of(&ids[1], &second);
        changed.text = "two, more\n".into();
        write_note(&door, &ids[1], &changed, &s).unwrap();
        assert_eq!(put_back(&door, &done, &s), 1);
        assert_eq!((of(&ids[0], &first).folder.as_str(), of(&ids[0], &first).health), ("care", false));
        let back = attachments(&door, &ids[0]).unwrap().items[0].clone();
        assert_eq!((back.id, back.folder.as_str(), back.health), (pdf, "care", false));
        assert_eq!((of(&ids[1], &second).folder.as_str(), of(&ids[1], &second).text.as_str()), ("plans", "two, more\n"));
        // And out of every folder.
        assert_eq!(move_all(&door, "care", "", &s).unwrap().moved.len(), 2);
        assert_eq!(of(&ids[0], &first).folder, "");
    }

    /// What does not open is left as it is and counted, a client whose record does not open keeps
    /// everything where it is, and the others' move goes on. A folder still in the template, or one
    /// taken out, is refused before anything is written.
    #[test]
    fn what_can_t_be_moved_stays_and_is_counted() {
        let (door, s) = (Memory::new(), template());
        let ids: Vec<String> = ["Marie Exemple", "Robin Exemple", "Sam Exemple"].iter().map(|n| make(&door, n, &[], Billing::default()).unwrap().id).collect();
        for id in &ids {
            write_note(&door, id, &Note { folder: "old".into(), text: "x\n".into(), ..Note::default() }, &s).unwrap();
        }
        let lost = write_note(&door, &ids[0], &Note { folder: "old".into(), text: "y\n".into(), ..Note::default() }, &s).unwrap().id;
        door.damage(&file::note_path(&ids[0], &lost));
        door.damage(&record::record_path(&ids[1]));
        for (from, to) in [("plans", ""), ("old", "care"), ("nowhere", ""), ("old", "nowhere")] {
            assert_eq!(move_all(&door, from, to, &s), Err(Error::NotFound), "{from} {to}");
        }
        assert_eq!(holding(&door).unwrap(), Holding { folders: [("old".to_string(), Held { things: 3, clients: 3 })].into(), unread: 1 });
        let done = move_all(&door, "old", "", &s).unwrap();
        assert_eq!((done.moved.len(), done.stayed, done.unread), (2, 1, 1));
        assert_eq!(holding(&door).unwrap(), Holding { folders: [("old".to_string(), Held { things: 1, clients: 1 })].into(), unread: 1 });
    }
}
