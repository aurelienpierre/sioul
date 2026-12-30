// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `sioul issues`: what does not work and needs fixing, on this device and
//! on the others of the sharing (docs/issues.md, `sioul_sync::issues`): the
//! list Settings ▸ Problems shows, and the agents' tool `issues` gives.

use crate::Session;
use sioul_core::issues::State;
use sioul_sync::issues;

/// What `sioul issues` was asked.
#[derive(Debug, Default, clap::Args)]
pub(crate) struct Asked {
    /// The list in JSON, as the agents' tool gives it
    #[arg(long)]
    json: bool,
    /// The open problems' numbers alone, one a line: the same problem keeps its number on every device
    #[arg(long, conflicts_with = "json")]
    ids: bool,
    /// For someone else: no name, no address, no server, no file
    #[arg(long)]
    scrubbed: bool,
    /// The settled ones too, kept a month
    #[arg(long)]
    all: bool,
    /// One device: `here`, its name as `sioul devices` shows it, or its id
    #[arg(long, default_value = "all")]
    device: String,
}

pub(crate) fn run(s: &Session, asked: &Asked) -> Result<(), String> {
    let now = jiff::Timestamp::now().as_second();
    let mut lists = issues::lists(&sioul_core::config::state_dir(), &s.config, &asked.device, now).map_err(|name| s.say("issues-no-device", &[("name", name)]))?;
    if asked.scrubbed {
        lists = issues::for_others(&lists);
    }
    let keep = |issue: &sioul_core::issues::Issue| asked.all || issue.state != State::Closed;
    if asked.ids {
        let mut ids: Vec<&str> = lists.iter().flat_map(|l| &l.issues).filter(|i| keep(i)).map(|i| i.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        ids.iter().for_each(|id| println!("{id}"));
    } else if asked.json {
        println!("{}", issues::json(&s.tr, &lists, keep));
    } else {
        print!("{}", issues::text(&s.tr, &lists, keep));
    }
    Ok(())
}
