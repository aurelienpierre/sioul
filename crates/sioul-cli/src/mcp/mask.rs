// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What is handed to an agent masked (docs/ai.md, "Masking"): the core's
//! mask (`sioul_core::mask`), the same the AI shield's reading uses, so that
//! no AI Sioul hands mail to gets more than another, unless the person opened
//! a protection for their agents (Settings ▸ AI agents: one-time codes and
//! passwords; numbers and sign-in links). Every answer to an agent takes
//! what the person chose (`of`, with `message_as`, `text_as`, `json_as`);
//! `message`, `text` and `json` mask everything, for what is no agent's
//! answer (the agents' log, `sioul topics`).

pub use sioul_core::mask::{CODE, Mask, carried, json, json_as, mark_in, message, message_as, text, text_as};

/// What is masked for agents now, as Settings ▸ AI agents says it.
pub fn of(s: &crate::Session) -> Mask {
    sioul_core::agents::Access::of(&s.config).mask()
}
