// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! « Refresh everything », and the extensions, for agents (docs/mcp.md,
//! "Refreshing"): asked of Sioul's window, once a minute at most.

use super::tools::{Answer, Args, Tool, object};
use crate::{Session, extensions};
use serde_json::json;

pub const TOOLS: [Tool; 1] = [Tool {
    name: "refresh",
    title: "Refresh, and the extensions",
    description: "list: the extensions on this computer, each with its id, name, version, whether it is on and signed in, when it last ran and last brought something, its last problem, an update waiting for the person. everything: asks Sioul's window to refresh as its button does (mail, calendars, contacts, files, sharing, extensions, what a server refused tried again). extension: that one alone. It changes nothing by itself; what is waiting to be sent goes, and what is new comes. Once a minute at most, only while the window is open; then `issues` says what still fails. Only when the person asked.",
    writes: true,
    idempotent: true,
    open_world: true,
    schema: || {
        object(
            json!({
                "action": { "type": "string", "enum": ["list", "everything", "extension"] },
                "extension": { "type": "string", "description": "Its id or its name." },
            }),
            &["action"],
        )
    },
    run: refresh,
}];

fn refresh(s: &Session, args: &Args) -> Result<Answer, String> {
    let asked = match args.needed("action")?.as_str() {
        "list" => {
            let (text, data) = extensions::listed(s);
            return Ok(Answer { text, data: json!({ "extensions": data }) });
        }
        "everything" if args.has("extension") => return Err("With an extension, action is extension. Nothing was asked.".into()),
        "everything" => None,
        "extension" => Some(args.needed_line("extension")?),
        _ => return Err("action is list, everything or extension.".into()),
    };
    let (text, id) = extensions::ask(s, asked.as_deref(), true)?;
    Ok(Answer { text, data: json!({ "extension": id, "done_by": "window" }) })
}
