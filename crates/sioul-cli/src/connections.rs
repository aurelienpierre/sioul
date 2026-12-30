// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `sioul connections`: the last connections of this device, what left it and
//! how each went (docs/connections.md, `sioul_core::connections`): the lines
//! the status line's pop-up shows.

use crate::Session;
use sioul_core::connections::{self, Log, PARTS};

/// What `sioul connections` was asked.
#[derive(Debug, clap::Args)]
pub(crate) struct Asked {
    /// Every field in JSON
    #[arg(long)]
    json: bool,
    /// How many, the newest first
    #[arg(short = 'n', long, default_value_t = connections::SHOWN)]
    most: usize,
    /// The failures alone
    #[arg(long)]
    failed: bool,
    /// One part of Sioul: `mail`, `sharing`, `weather`…
    #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(PARTS), hide_possible_values = true)]
    part: Option<String>,
    /// The servers whose name holds these letters
    #[arg(long)]
    host: Option<String>,
}

pub(crate) fn run(s: &Session, asked: &Asked) -> Result<(), String> {
    let rows = Log::here().rows(&connections::Asked { most: asked.most, since: 0, part: asked.part.clone().unwrap_or_default(), host: asked.host.clone().unwrap_or_default(), failed: asked.failed });
    if asked.json {
        println!("{:#}", connections::json(&s.tr, &rows));
    } else {
        print!("{}", connections::text(&s.tr, &rows));
    }
    Ok(())
}
