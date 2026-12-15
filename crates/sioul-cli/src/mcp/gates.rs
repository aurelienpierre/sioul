// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The doors of mail that stay closed to agents until the person opens them,
//! each one function, so that its switch is read in one place. Step 9 of the
//! field plan (12 December 2026: Settings ▸ AI agents, each protection an
//! explained switch, `sioul_core::agents`) builds the switches; until it
//! lands here, each answers as Sioul does today. Once it lands, each body
//! becomes the line its comment names, and nothing else changes.

use crate::Session;

/// What step 9's page calls deleting mail from the trash for good: closed
/// until the person opens it there.
pub(super) const PURGE_TRASH: &str = "Settings ▸ AI agents, “Delete mail from the trash for good”";

/// A message in the trash deleted for good (`delete_message`), which no Undo
/// brings back once its server took it: closed by default.
/// Step 9: `Access::of(&s.config).opens(Protection::PurgeTrash)`.
pub(super) fn gone_for_good(_s: &Session) -> bool {
    false
}

/// An attachment that is not text (a PDF, a picture): its codes, numbers and
/// links cannot be masked, so its content waits while either is masked.
/// Step 9: `{ let access = Access::of(&s.config); access.opens(Protection::Codes) && access.opens(Protection::Numbers) }`.
pub(super) fn unmasked_files(_s: &Session) -> bool {
    false
}

/// Whether agents may change a type of things (`"mail"`: messages' marks and
/// folders, drafts): yes today, as every writing tool.
/// Step 9: `Access::of(&s.config).reach(id).writes()`.
pub(super) fn writes(_s: &Session, _id: &str) -> bool {
    true
}

/// What a write refused by `writes` says.
pub(super) fn closed_to_writes(id: &str) -> String {
    format!("Agents read {id} here and do not change it: the person opens that in Settings ▸ AI agents, if they want it.")
}
