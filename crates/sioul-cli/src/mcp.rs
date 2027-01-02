// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `sioul mcp`: what Sioul keeps on this computer, served to AI agents over
//! the Model Context Protocol (<https://modelcontextprotocol.io>, revision
//! 2025-06-18), on standard input and output, as Claude Code and Claude
//! Desktop start it (docs/mcp.md).
//!
//! The pieces stay apart, so that each can be reused:
//! - `transport`: how messages travel. Standard input and output now, one
//!   JSON-RPC message per line; Streamable HTTP, for ChatGPT and remote
//!   clients, comes as another transport over the same server.
//! - `protocol`: JSON-RPC 2.0 and the parts of MCP Sioul answers: the
//!   handshake, ping, tools, resources.
//! - `tools`: the registry, as plain data (a name, a description, a JSON
//!   schema, a function), which another agent protocol can serve as it is.
//! - `read` and `write`: the tools themselves, on the core's public
//!   functions, as the command line uses them; `phone` (the phone's
//!   messages, calls) and `records` (papers, contracts, letters, time,
//!   invoices, reminders, the moment now) read the rest, read-only.
//! - `spam`: the spam filter's tools (computers only), on `sioul spam`'s
//!   own reports; the spam filter's row of Settings ▸ AI agents keeps them from agents.
//! - `settings`: the settings an agent changes beyond one value of
//!   config.toml (the hours, an agenda's own settings, the devices), each
//!   through the writer the window's own control uses, said with Undo.
//! - `access`: consent per project: every project closed to agents until
//!   the person opens it, things in no project as `[mcp] outside_projects`
//!   says (`sioul_core::consent`); every tool keeps to it.
//! - `mask`: what is never handed to an agent as it is (docs/ai.md); the
//!   command line's `sioul spam` lists masks the same way.
//! - `log`: what each agent asked, and what it was given.
//! - `follow`: the program it runs from, followed: when an install replaces
//!   it, the new one takes over the connection between two messages.
//!
//! Every tool works on this computer's files only: nothing is sent, no
//! password or key is read, nothing is deleted for good. A message's change
//! (read, flagged, moved, junk, its topic, the trash) and a draft's deletion
//! are asked of Sioul's window (`messages`, `drafts`, `sioul_core::agentmail`),
//! which does each as the person's own act, with Undo first. `edit_config` changes one
//! validated TOML setting in the default profile through the sealed-store
//! door. The other tools that write add a
//! task, an event, a note, a draft, a tie or a spam label, or mark a task
//! done; the next sync sends a task or an event to its server, as it does
//! for what you change in the window. A draft waits in Sioul's Drafts: only
//! you send it. Two spam tools start a job apart that reads your mail
//! servers (the training corpus, read-only) or trains; none moves mail.

mod access;
mod allowed;
mod refresh;
// Money's records, invoices, clients and the settings by section, every field (step 6 of the plan of 12 December 2026).
mod clients;
mod invoices;
mod ledger;
mod sections;
mod brands;
// external: the invoices an extension brought from a service, read whole, the person's own fields written.
mod external;
// filed_invoices: the invoices kept from a file, read whole, filed, their fields written, taken out.
mod filed_invoices;
// contacts: every field of a contact card, read and written, as the window writes a card.
mod contacts;
// fields: every field of a task and an event, read and written (the standing rule of 12 December 2026).
mod fields;
pub(crate) mod docs;
pub(crate) mod bookmarks;
pub(crate) mod follow;
// filed: every field of papers, letters, contracts and supplies (step 5 of the plan of 12 December 2026).
mod filed;
// days: « La journée », the page one writes on (bullet journal 15o).
mod days;
mod filing;
mod health;
mod sleep;
mod readings;
mod folders;
// gates: the doors closed to agents until the person's switch opens them (step 9 of the field plan).
mod gates;
// groups: the fields' groups at the tools' door: what a read gives, and field_groups.
mod gestures;
mod groups;
// PDF forms read and filled, a signature placed (docs/pdf-forms.md).
mod forms;
mod items;
// connections: the last ones of this device, read only (docs/connections.md); issues: what needs fixing, read only (docs/issues.md).
mod connections;
mod issues;
// kept, timenoted, routines, calendars, projects: the records Sioul keeps in its own files and
// folders, every field read and written (step 4 of the plan of 12 December 2026).
mod kept;
mod handover;
mod kit;
mod calendars;
pub(crate) use calendars::every_record as agenda_records;
mod projects;
mod routines;
mod timenoted;
mod log;
mod mailbox;
// messages, drafts: mail's every field, read; its acts asked of Sioul's window (step 7 of the field plan).
mod messages;
mod drafts;
mod money;
// nowsaid: the card « Maintenant », read in `now` and said through `say_now`, as the window says it.
mod nowsaid;
pub(crate) mod mask;
mod phone;
mod profile;
mod protocol;
// reach: what opens each tool, as Settings ▸ AI agents says it (`sioul_core::agents`).
mod reach;
pub(crate) mod read;
mod records;
mod settings;
// shared: every field of what the phones share, of notes and of sites (step 8 of the plan of 12 December 2026).
mod shared;
mod spam;
mod tools;
mod transport;
#[cfg_attr(not(test), allow(dead_code, reason = "its two tools wait for their rows in tools.rs"))]
mod travel;
mod weather;
// rotations: who holds what, turn by turn (the custody planner's first phase).
mod rotations;
// together: `find_time`, when the person and others are free at once (shared availability).
mod together;
mod write;
mod written;

#[cfg(test)]
pub(crate) mod tests;

use crate::Session;

/// Serves MCP on standard input and output until the client closes them.
/// Standard output carries the protocol alone: nothing else may print there.
/// A program that took over from the one it replaced (follow.rs) goes on with
/// the same connection, and first tells the client its tools may have changed.
pub(crate) fn run(s: &Session) -> Result<(), String> {
    let mut server = protocol::Server::new(&s.config_path, s.tr.language());
    let mut stdio = transport::Stdio::new()?;
    if let Some(from) = std::env::var(follow::HANDOVER).ok().and_then(|handover| server.take_over(&handover)) {
        let said = format!("its program was replaced: version {from} handed the connection over to version {}", env!("CARGO_PKG_VERSION"));
        log::event(server.client(), "followed", &said);
        transport::Transport::send(&mut stdio, protocol::TOOLS_CHANGED)?;
    }
    transport::serve(&mut server, &mut stdio, follow::Follow::start().as_mut())
}
