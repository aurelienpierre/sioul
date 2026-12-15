// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A message is legitimate, usurped or spam: three exclusive states of one
//! property (docs/porch.md, "Spam, usurped or legitimate"). The window shows
//! it as one control on the message's card, and agents read and write it
//! (MCP `read_message`, `set_standing`).
//!
//! The state is read in one place, the newest source first: your word (the
//! label logs of every device, or `$NotJunk` from another mail app), then the
//! folder the message lies in (Junk, the account's folder for usurped mail),
//! then Sioul's verdict (the Porch's lane), else legitimate.
//!
//! Choosing a state goes through the acts the window already had: Spam,
//! Not spam, "It is forged" and "It is genuine" (`act`), each with its word in
//! the label log, its move and its Undo. Nothing here moves mail.

use serde::Serialize;

use crate::folders::Role;
use crate::porch::Lane;
use crate::spam::labels::Source;

/// What a message is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Standing {
    Legitimate,
    Usurped,
    Spam,
}

impl Standing {
    /// "legitimate", "usurped", "spam".
    pub fn as_str(self) -> &'static str {
        match self {
            Standing::Legitimate => "legitimate",
            Standing::Usurped => "usurped",
            Standing::Spam => "spam",
        }
    }

    /// Read from its word ("legitimate", "usurped", "spam"); none for any other.
    pub fn read(text: &str) -> Option<Standing> {
        match text.trim().to_ascii_lowercase().as_str() {
            "legitimate" => Some(Standing::Legitimate),
            "usurped" => Some(Standing::Usurped),
            "spam" => Some(Standing::Spam),
            _ => None,
        }
    }

    /// The three, in the order the window lists them.
    pub const ALL: [Standing; 3] = [Standing::Legitimate, Standing::Usurped, Standing::Spam];
}

/// Who set the state shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum By {
    /// Your word, here or on another device, or in another mail app.
    You,
    /// The folder it lies in: Junk, or the account's folder for usurped mail.
    Folder,
    /// Sioul's verdict: found forged, set aside as spam, or flagged by your filter.
    Sioul,
    /// Nothing says otherwise: legitimate.
    Nobody,
}

impl By {
    /// "you", "folder", "sioul", "nobody".
    pub fn as_str(self) -> &'static str {
        match self {
            By::You => "you",
            By::Folder => "folder",
            By::Sioul => "sioul",
            By::Nobody => "nobody",
        }
    }
}

/// What your word says the message is.
pub fn of_word(word: Source) -> Standing {
    match word {
        Source::Junk | Source::Block => Standing::Spam,
        Source::Forged => Standing::Usurped,
        Source::NotJunk | Source::NotSpam | Source::Genuine => Standing::Legitimate,
    }
}

/// The message's state, and who set it: your newest word (`word`,
/// `spam::labels::said_word`), else the folder it lies in (`role`), else the
/// Porch's lane (`lane`), else legitimate.
pub fn of(word: Option<Source>, role: Option<Role>, lane: &Lane) -> (Standing, By) {
    if let Some(word) = word {
        return (of_word(word), By::You);
    }
    match role {
        Some(Role::Junk) => return (Standing::Spam, By::Folder),
        Some(Role::Forged) => return (Standing::Usurped, By::Folder),
        _ => {}
    }
    match lane {
        Lane::Forged => (Standing::Usurped, By::Sioul),
        Lane::SetAside | Lane::Review => (Standing::Spam, By::Sioul),
        _ => (Standing::Legitimate, By::Nobody),
    }
}

/// Whether a message in a folder of `role` lies where `standing` says: spam
/// in Junk, usurped in the folder for it, legitimate anywhere else.
pub fn settled(role: Option<Role>, standing: Standing) -> bool {
    match standing {
        Standing::Spam => role == Some(Role::Junk),
        Standing::Usurped => role == Some(Role::Forged),
        Standing::Legitimate => !matches!(role, Some(Role::Junk | Role::Forged)),
    }
}

/// One of the window's acts on a message (sioul-app's `mail::act`), by its word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Spam: into Junk (kept there, marked, when it is in Junk already), the Junk word.
    Spam,
    /// Not spam: out of Junk back to the inbox (Not junk), else marked where it lies.
    NotSpam,
    /// "It is forged": into the account's folder for usurped mail, the Forged word.
    Forged,
    /// "It is genuine": out of that folder back to the inbox, else the word alone.
    Genuine,
}

impl Act {
    /// The window's word for it: "spam", "not-spam", "forged", "genuine".
    pub fn as_str(self) -> &'static str {
        match self {
            Act::Spam => "spam",
            Act::NotSpam => "not-spam",
            Act::Forged => "forged",
            Act::Genuine => "genuine",
        }
    }
}

/// What choosing `to` does to a message shown `now`, in a folder of `role`:
/// none when it is that already and lies where it says (`settled`);
/// otherwise the act. Legitimate is "It is genuine" from the folder for
/// usurped mail or for mail shown usurped, Not spam otherwise; each is a
/// word that it is wanted, which lifts both the spam and the forged reading.
pub fn act(now: Standing, role: Option<Role>, to: Standing) -> Option<Act> {
    if now == to && settled(role, to) {
        return None;
    }
    Some(match to {
        Standing::Spam => Act::Spam,
        Standing::Usurped => Act::Forged,
        Standing::Legitimate => match role {
            Some(Role::Forged) => Act::Genuine,
            Some(Role::Junk) => Act::NotSpam,
            _ if now == Standing::Usurped => Act::Genuine,
            _ => Act::NotSpam,
        },
    })
}

/// The word an agent's `set_standing` writes for `to`, on a message shown
/// `now` (its source in the label log): Junk, Forged, or for legitimate
/// "It is genuine" on usurped mail and Not spam otherwise. None when your
/// word says so already (`by` is `By::You` and `now` is `to`).
pub fn word_for(now: Standing, by: By, to: Standing) -> Option<Source> {
    if now == to && by == By::You {
        return None;
    }
    Some(match to {
        Standing::Spam => Source::Junk,
        Standing::Usurped => Source::Forged,
        Standing::Legitimate if now == Standing::Usurped => Source::Genuine,
        Standing::Legitimate => Source::NotSpam,
    })
}

/// What the control says under its three choices, as a message id of the
/// words: what choosing the state shown does while the message does not lie
/// where that state says (it moves it), or that usurped mail needs its
/// folder first (`folder_chosen`). None once it lies where it says.
pub fn note(now: Standing, role: Option<Role>, folder_chosen: bool) -> Option<&'static str> {
    if settled(role, now) {
        return None;
    }
    match now {
        Standing::Usurped if folder_chosen => Some("standing-note-usurped"),
        Standing::Usurped => Some("standing-note-usurped-folder"),
        Standing::Spam => Some("standing-note-spam"),
        Standing::Legitimate => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Your word first, then the folder, then the Porch's lane, then legitimate.
    #[test]
    fn the_newest_source_decides() {
        let inbox = Some(Role::Inbox);
        assert_eq!(of(None, inbox, &Lane::People), (Standing::Legitimate, By::Nobody));
        assert_eq!(of(None, inbox, &Lane::Forged), (Standing::Usurped, By::Sioul));
        assert_eq!(of(None, inbox, &Lane::SetAside), (Standing::Spam, By::Sioul));
        assert_eq!(of(None, inbox, &Lane::Review), (Standing::Spam, By::Sioul));
        assert_eq!(of(None, Some(Role::Junk), &Lane::Forged), (Standing::Spam, By::Folder), "the folder before the verdict");
        assert_eq!(of(None, Some(Role::Forged), &Lane::Review), (Standing::Usurped, By::Folder));
        assert_eq!(of(Some(Source::NotSpam), Some(Role::Junk), &Lane::Review), (Standing::Legitimate, By::You), "your word before the folder");
        assert_eq!(of(Some(Source::Forged), Some(Role::Junk), &Lane::People), (Standing::Usurped, By::You));
        assert_eq!(of(Some(Source::Genuine), Some(Role::Forged), &Lane::Forged), (Standing::Legitimate, By::You));
        assert_eq!(of(Some(Source::Block), inbox, &Lane::People), (Standing::Spam, By::You));
        assert_eq!(of(Some(Source::NotJunk), inbox, &Lane::Forged), (Standing::Legitimate, By::You));
    }

    /// The three states are exclusive, and each choice is one of the window's acts.
    #[test]
    fn each_choice_is_one_existing_act() {
        let (inbox, junk, forged) = (Some(Role::Inbox), Some(Role::Junk), Some(Role::Forged));
        // From spam in Junk: out to the folder for usurped mail (15 December 2026: it could not be hauled out).
        assert_eq!(act(Standing::Spam, junk, Standing::Usurped), Some(Act::Forged));
        assert_eq!(act(Standing::Spam, junk, Standing::Legitimate), Some(Act::NotSpam));
        assert_eq!(act(Standing::Spam, junk, Standing::Spam), None, "there already");
        // From usurped in its folder.
        assert_eq!(act(Standing::Usurped, forged, Standing::Spam), Some(Act::Spam));
        assert_eq!(act(Standing::Usurped, forged, Standing::Legitimate), Some(Act::Genuine));
        assert_eq!(act(Standing::Usurped, forged, Standing::Usurped), None);
        // Found usurped in the inbox: choosing what is shown moves it; legitimate is "It is genuine".
        assert_eq!(act(Standing::Usurped, inbox, Standing::Usurped), Some(Act::Forged));
        assert_eq!(act(Standing::Usurped, inbox, Standing::Legitimate), Some(Act::Genuine));
        // Flagged spam in the inbox.
        assert_eq!(act(Standing::Spam, inbox, Standing::Spam), Some(Act::Spam));
        assert_eq!(act(Standing::Spam, inbox, Standing::Legitimate), Some(Act::NotSpam));
        // Legitimate.
        assert_eq!(act(Standing::Legitimate, inbox, Standing::Legitimate), None);
        assert_eq!(act(Standing::Legitimate, inbox, Standing::Spam), Some(Act::Spam));
        assert_eq!(act(Standing::Legitimate, inbox, Standing::Usurped), Some(Act::Forged));
        // Said legitimate but still in a folder: legitimate brings it out.
        assert_eq!(act(Standing::Legitimate, junk, Standing::Legitimate), Some(Act::NotSpam));
        assert_eq!(act(Standing::Legitimate, forged, Standing::Legitimate), Some(Act::Genuine));
        // Said spam while it lies in the folder for usurped mail: usurped writes the word there.
        assert_eq!(act(Standing::Spam, forged, Standing::Usurped), Some(Act::Forged));
        assert_eq!(["spam", "not-spam", "forged", "genuine"], [Act::Spam.as_str(), Act::NotSpam.as_str(), Act::Forged.as_str(), Act::Genuine.as_str()]);
    }

    /// An agent's word for each state; nothing written twice.
    #[test]
    fn an_agent_writes_the_word_alone() {
        assert_eq!(word_for(Standing::Legitimate, By::Nobody, Standing::Spam), Some(Source::Junk));
        assert_eq!(word_for(Standing::Spam, By::Folder, Standing::Usurped), Some(Source::Forged));
        assert_eq!(word_for(Standing::Usurped, By::Sioul, Standing::Legitimate), Some(Source::Genuine));
        assert_eq!(word_for(Standing::Spam, By::Sioul, Standing::Legitimate), Some(Source::NotSpam));
        assert_eq!(word_for(Standing::Spam, By::Sioul, Standing::Spam), Some(Source::Junk), "Sioul's verdict becomes your word");
        assert_eq!(word_for(Standing::Spam, By::You, Standing::Spam), None);
        for to in Standing::ALL {
            let word = word_for(Standing::Legitimate, By::Nobody, to).unwrap_or(Source::NotSpam);
            assert_eq!(of(Some(word), None, &Lane::People).0, to, "{to:?} reads back");
            assert_eq!(Standing::read(to.as_str()), Some(to));
        }
        assert_eq!(Standing::read("phishing"), None);
    }

    /// The quiet sentence: only while the message does not lie where its state says.
    #[test]
    fn the_note_says_what_choosing_does() {
        assert_eq!(note(Standing::Usurped, Some(Role::Inbox), true), Some("standing-note-usurped"));
        assert_eq!(note(Standing::Usurped, Some(Role::Inbox), false), Some("standing-note-usurped-folder"));
        assert_eq!(note(Standing::Usurped, Some(Role::Forged), true), None);
        assert_eq!(note(Standing::Spam, Some(Role::Inbox), true), Some("standing-note-spam"));
        assert_eq!(note(Standing::Spam, Some(Role::Junk), true), None);
        assert_eq!(note(Standing::Legitimate, Some(Role::Junk), true), None);
    }
}
