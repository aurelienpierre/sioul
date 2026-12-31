// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `sioul bookmarks` (docs/bookmarks.md, "For agents and the command
//! line"): the same answers as the agents' tools (`mcp::bookmarks`), read
//! through the sealed store's door; and the export of the folder tree in
//! clear, on demand.

use crate::Session;
use serde_json::{Value, json};
use std::path::PathBuf;

#[derive(clap::Subcommand)]
pub(crate) enum BookmarksCommand {
    /// The bookmarks, with their last capture; narrowed by folder, category or words.
    List {
        #[arg(long)]
        folder: Option<String>,
        #[arg(long)]
        category: Option<String>,
        #[arg(long)]
        words: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// One bookmark; with --capture, that capture's text, tables as tables.
    Show {
        /// Its id or sioul:bookmark/ address.
        bookmark: String,
        /// "last", or a capture's id.
        #[arg(long)]
        capture: Option<String>,
        /// Pages of the capture: "3" or "1-10".
        #[arg(long)]
        pages: Option<String>,
        /// The next pages, as the answer before said.
        #[arg(long)]
        cursor: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Bookmarks whose title, address, note, file or captured text hold these words.
    Find {
        words: Vec<String>,
        #[arg(long)]
        json: bool,
    },
    /// The bookmarks of a browser, from the HTML file it exports: its folders kept, those already here left out.
    Import {
        /// The file the browser exported (bookmarks.html).
        file: PathBuf,
    },
    /// Every bookmark written in clear into a folder: the folder tree, each bookmark's file, its captures, a file for a browser.
    Export {
        /// The folder to write into (made when missing); nothing there is written over.
        to: PathBuf,
    },
}

fn print(answer: Result<(String, Value), String>, json: bool) -> Result<(), String> {
    let (text, data) = answer?;
    if json {
        println!("{}", serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?);
    } else {
        println!("{text}");
    }
    Ok(())
}

pub(crate) fn run(s: &Session, command: Option<BookmarksCommand>) -> Result<(), String> {
    use crate::mcp::bookmarks::command as tool;
    match command.unwrap_or(BookmarksCommand::List { folder: None, category: None, words: None, json: false }) {
        BookmarksCommand::List { folder, category, words, json } => print(tool(s, "bookmarks", json!({ "folder": folder, "category": category, "words": words })), json),
        BookmarksCommand::Show { bookmark, capture, pages, cursor, json } => print(tool(s, "read_bookmark", json!({ "bookmark": bookmark, "capture": capture, "pages": pages, "cursor": cursor })), json),
        BookmarksCommand::Find { words, json } => print(tool(s, "search_bookmarks", json!({ "words": words.join(" ") })), json),
        BookmarksCommand::Import { file } => {
            use sioul_core::bookmarks::{browser, opened};
            let refused = |e: sioul_core::bookmarks::Error| crate::mcp::bookmarks::refusal(s, &e);
            let text = browser::text_of(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let done = opened().and_then(|door| browser::import(door.as_ref(), &text)).map_err(refused)?;
            println!("{}", done.said(&s.tr));
            done.stopped.map_or(Ok(()), |e| Err(refused(e)))
        }
        BookmarksCommand::Export { to } => {
            let door = sioul_core::bookmarks::opened().map_err(|e| crate::mcp::bookmarks::refusal(s, &e))?;
            crate::files::create_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
            let done = sioul_core::bookmarks::export(door.as_ref(), &to).map_err(|e| crate::mcp::bookmarks::refusal(s, &e))?;
            println!("{}", s.say("bookmarks-exported", &[("n", done.bookmarks.to_string()), ("files", done.files.to_string()), ("folder", to.display().to_string())]));
            Ok(())
        }
    }
}
