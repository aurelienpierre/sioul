// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A note, or a task's checklist, cut into the rows of a card on the phone's
//! home screen (docs/android.md, "The list card"): one row per line of the
//! text as Sioul's reader draws it (CommonMark with tables, strike-through
//! and task lists, `[-]` besides), so that each box is a row of its own, that
//! a tap can tick. Java draws the rows (HomeCardList.java): their words plain,
//! their bold and italics as ranges counted in UTF-16 units, as Java counts.
//! Which lines hold a box is `checklist::items`' word alone, the reader every
//! tick goes through (`checklist::ticked`): a card never offers a box that
//! cannot be ticked. Nothing here reads or writes a file.

use crate::checklist::{self, Mark};
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use serde::Serialize;
use std::collections::BTreeMap;

/// The rows a card holds at most: a launcher keeps them all, and a longer note is read in Sioul.
pub const MOST: usize = 400;
/// A row's words at most, in characters.
const MOST_WORDS: usize = 400;

/// What a row is, by its drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Heading,
    Text,
    /// A list's item, its box ticked or not when it has one (`Row::mark`).
    Item,
    Quote,
    Code,
    /// A table's line, its cells side by side.
    Table,
    /// A line across: no words.
    Rule,
}

/// How a run of a row's words is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    Bold,
    Italic,
    Strike,
    Code,
    Link,
}

/// A run of a row's words, from and to in UTF-16 units.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Run {
    pub from: usize,
    pub to: usize,
    pub look: Look,
}

/// One row of the card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    pub kind: Kind,
    /// How deep its list is nested, from 0; a heading's level, from 1.
    pub depth: usize,
    /// What comes before its words: "•", "2."; "" for none, and for a box with no number.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub lead: String,
    pub text: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<Run>,
    /// Its line in the text given, from 0: where a tap opens it, and what a tick names.
    pub line: usize,
    /// Its box, "open", "skipped" or "done"; none for a row without one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mark: Option<&'static str>,
}

/// The rows of a text, and whether it goes on past them (`MOST`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rows {
    pub rows: Vec<Row>,
    pub more: bool,
}

/// A row being read: its runs counted in bytes until it is done.
struct Open {
    kind: Kind,
    depth: usize,
    lead: String,
    text: String,
    runs: Vec<(usize, usize, Look)>,
    line: usize,
}

struct Reader {
    boxes: BTreeMap<usize, Mark>,
    rows: Vec<Row>,
    open: Option<Open>,
    /// The looks begun and not ended yet, each with where it began in the row being read.
    looks: Vec<(Look, usize)>,
    /// The lists open: the next number of each, None for bullets.
    lists: Vec<Option<u64>>,
    quotes: usize,
    notes: bool,
}

impl Reader {
    fn begin(&mut self, kind: Kind, depth: usize, lead: String, line: usize) {
        self.end();
        self.open = Some(Open { kind, depth, lead, text: String::new(), runs: Vec::new(), line });
        for look in &mut self.looks {
            look.1 = 0;
        }
    }

    /// The row read so far, kept; the looks not ended go on in the next one.
    fn end(&mut self) {
        let Some(mut row) = self.open.take() else { return };
        for (look, from) in &self.looks {
            row.runs.push((*from, row.text.len(), *look));
        }
        if self.notes {
            wikilinks(&mut row);
        }
        let mark = if row.kind == Kind::Code { None } else { self.boxes.get(&row.line).copied().filter(|_| unboxed(&mut row)) };
        trim(&mut row);
        if row.text.is_empty() && row.kind != Kind::Rule && row.kind != Kind::Code {
            return;
        }
        if mark.is_some() {
            row.kind = Kind::Item;
            if row.lead == "•" {
                row.lead.clear();
            }
        }
        let units = |at: usize| row.text[..at].encode_utf16().count();
        let mut runs: Vec<Run> = row.runs.iter().filter(|(from, to, _)| from < to).map(|&(from, to, look)| Run { from: units(from), to: units(to), look }).collect();
        runs.sort_by_key(|r| (r.from, r.to));
        self.rows.push(Row { kind: row.kind, depth: row.depth, lead: row.lead, text: row.text, runs, line: row.line, mark: mark.map(Mark::id) });
    }

    /// Words at `line`: in the row being read, else in one of their own.
    fn words(&mut self, words: &str, line: usize) {
        if self.open.is_none() {
            let (kind, depth) = self.plain();
            self.begin(kind, depth, String::new(), line);
        }
        if let Some(row) = &mut self.open {
            // One line each: a stray line break is a space, and no character that draws nothing or turns the row over.
            row.text.extend(words.chars().map(|c| if c == '\n' || c == '\t' { ' ' } else { c }).filter(|c| !c.is_control()));
        }
    }

    /// A row of words that begins neither an item nor a heading: a quote's, an item's next lines, or text.
    fn plain(&self) -> (Kind, usize) {
        if self.quotes > 0 { (Kind::Quote, self.quotes - 1) } else { (Kind::Text, self.lists.len()) }
    }

    fn look(&mut self, look: Look) {
        let at = self.open.as_ref().map_or(0, |r| r.text.len());
        self.looks.push((look, at));
    }

    fn unlook(&mut self, look: Look) {
        let Some(at) = self.looks.iter().rposition(|(l, _)| *l == look) else { return };
        let (_, from) = self.looks.remove(at);
        if let Some(row) = &mut self.open {
            row.runs.push((from, row.text.len(), look));
        }
    }
}

/// `from..to` of a row's words replaced by `with`, its runs following.
fn replace(row: &mut Open, from: usize, to: usize, with: &str) {
    row.text.replace_range(from..to, with);
    let moved = |at: usize| if at <= from { at } else if at >= to { at - (to - from) + with.len() } else { from + with.len() };
    for (start, end, _) in &mut row.runs {
        (*start, *end) = (moved(*start), moved(*end));
    }
}

/// The spaces around a row's words left out, and its words cut when they are too long for a card.
fn trim(row: &mut Open) {
    if let Some((cut, _)) = row.text.char_indices().nth(MOST_WORDS) {
        let end = row.text.len();
        replace(row, cut, end, "…");
    }
    if row.kind == Kind::Code {
        return;
    }
    let end = row.text.trim_end().len();
    let len = row.text.len();
    replace(row, end, len, "");
    let start = row.text.len() - row.text.trim_start().len();
    replace(row, 0, start, "");
}

/// The box a row begins with taken out of its words, when the parser left it
/// there (`[-]`, no box of its dialect; an item in the middle of a paragraph):
/// its number kept. Whether the row is that item: always, but for a line whose
/// words are not the item's.
fn unboxed(row: &mut Open) -> bool {
    let words = row.text.trim_start();
    let start = row.text.len() - words.len();
    // Already taken by the parser: nothing of the box is left.
    let numbered: usize = words.bytes().take_while(u8::is_ascii_digit).count();
    let lead = match words[numbered..].chars().next() {
        Some('.' | ')') if numbered > 0 => numbered + 1,
        Some('-' | '*' | '+') if numbered == 0 => 1,
        _ => 0,
    };
    let inner = words[lead..].trim_start();
    let at = words.len() - inner.len();
    let bytes = inner.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'[' && bytes[2] == b']' && matches!(bytes[1], b' ' | b'x' | b'X' | b'-') {
        if lead > 1 {
            row.lead = words[..lead].to_string();
        }
        replace(row, 0, start + at + 3, "");
    }
    true
}

/// `[[Page]]` and `[[Page|its words]]` (a note's links to another): their words alone, as a link's.
fn wikilinks(row: &mut Open) {
    let mut from = 0;
    while let Some(at) = row.text[from..].find("[[").map(|at| at + from) {
        let Some(end) = row.text[at..].find("]]").map(|end| end + at) else { return };
        let inner = row.text[at + 2..end].to_string();
        let words = inner.split_once('|').map_or(inner.as_str(), |(_, words)| words).trim().to_string();
        let start = if row.text[..at].ends_with('!') { at - 1 } else { at };
        replace(row, start, end + 2, &words);
        row.runs.push((start, start + words.len(), Look::Link));
        from = start + words.len();
    }
}

/// The rows of `text`: a note's file (`notes`: its front matter left out, its
/// `[[links]]` read), or a task's notes. The lines are the whole text's.
pub fn rows(text: &str, notes: bool) -> Rows {
    let skipped = if notes { crate::notes::body_start(text) } else { 0 };
    // A byte-order mark is no word of the first line.
    let skipped = if text[skipped..].starts_with('\u{feff}') { skipped + '\u{feff}'.len_utf8() } else { skipped };
    let starts: Vec<usize> = std::iter::once(0).chain(text.match_indices('\n').map(|(at, _)| at + 1)).collect();
    let line_of = |offset: usize| starts.partition_point(|&s| s <= offset + skipped).saturating_sub(1);
    let boxes = checklist::items(text).into_iter().map(|i| (i.line, i.mark)).collect();
    let mut reader = Reader { boxes, rows: Vec::new(), open: None, looks: Vec::new(), lists: Vec::new(), quotes: 0, notes };
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    // A block of code being read; whether a table's line waits for its next cell.
    let mut code = false;
    let mut cells = 0usize;
    for (event, range) in Parser::new_ext(&text[skipped..], options).into_offset_iter() {
        if reader.rows.len() > MOST {
            break;
        }
        let line = line_of(range.start);
        match event {
            Event::Start(tag) => match tag {
                Tag::Heading { level, .. } => reader.begin(Kind::Heading, level as usize, String::new(), line),
                Tag::Paragraph => {
                    // An item's first paragraph goes on the item's own row.
                    let fresh = reader.open.as_ref().is_some_and(|r| r.kind == Kind::Item && r.text.is_empty());
                    if !fresh {
                        let (kind, depth) = reader.plain();
                        reader.begin(kind, depth, String::new(), line);
                    }
                }
                Tag::List(first) => {
                    reader.end();
                    reader.lists.push(first);
                }
                Tag::Item => {
                    let depth = reader.lists.len().saturating_sub(1);
                    let lead = match reader.lists.last_mut() {
                        Some(Some(n)) => {
                            let lead = format!("{n}.");
                            *n += 1;
                            lead
                        }
                        _ => "•".to_string(),
                    };
                    reader.begin(Kind::Item, depth, lead, line);
                }
                Tag::BlockQuote(_) => {
                    reader.end();
                    reader.quotes += 1;
                }
                Tag::CodeBlock(kind) => {
                    reader.end();
                    code = true;
                    // An indented block's words start on its own line, a fenced one's on the next.
                    let _: CodeBlockKind = kind;
                }
                Tag::TableHead | Tag::TableRow => {
                    let depth = reader.lists.len();
                    reader.begin(Kind::Table, depth, String::new(), line);
                    cells = 0;
                    if matches!(tag, Tag::TableHead) {
                        reader.look(Look::Bold);
                    }
                }
                Tag::TableCell => {
                    if cells > 0 {
                        reader.words(" · ", line);
                    }
                    cells += 1;
                }
                Tag::Strong => reader.look(Look::Bold),
                Tag::Emphasis => reader.look(Look::Italic),
                Tag::Strikethrough => reader.look(Look::Strike),
                Tag::Link { .. } => reader.look(Look::Link),
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Heading(_) | TagEnd::Paragraph | TagEnd::Item | TagEnd::TableRow => reader.end(),
                TagEnd::TableHead => {
                    reader.unlook(Look::Bold);
                    reader.end();
                }
                TagEnd::List(_) => {
                    reader.end();
                    reader.lists.pop();
                }
                TagEnd::BlockQuote(_) => {
                    reader.end();
                    reader.quotes = reader.quotes.saturating_sub(1);
                }
                TagEnd::CodeBlock => {
                    reader.end();
                    code = false;
                }
                TagEnd::Strong => reader.unlook(Look::Bold),
                TagEnd::Emphasis => reader.unlook(Look::Italic),
                TagEnd::Strikethrough => reader.unlook(Look::Strike),
                TagEnd::Link => reader.unlook(Look::Link),
                _ => {}
            },
            Event::Text(words) if code => {
                for (n, words) in words.trim_end_matches('\n').split('\n').enumerate() {
                    let depth = reader.lists.len();
                    reader.begin(Kind::Code, depth, String::new(), line + n);
                    reader.words(words, line + n);
                }
                reader.end();
            }
            Event::Text(words) => reader.words(&words, line),
            Event::Code(words) => {
                reader.look(Look::Code);
                reader.words(&words, line);
                reader.unlook(Look::Code);
            }
            Event::Html(words) => {
                for words in words.lines().filter(|w| !w.trim().is_empty()) {
                    reader.end();
                    reader.words(words.trim(), line);
                }
                reader.end();
            }
            Event::InlineHtml(words) => reader.words(&words, line),
            Event::SoftBreak | Event::HardBreak => {
                // One row per line, as Sioul's reader keeps a line break.
                let (kind, depth) = reader.plain();
                reader.begin(kind, depth, String::new(), line + 1);
            }
            Event::Rule => {
                let depth = reader.lists.len();
                reader.begin(Kind::Rule, depth, String::new(), line);
                reader.end();
            }
            // The box itself is `checklist::items`' word.
            Event::TaskListMarker(_) => {}
            _ => {}
        }
    }
    reader.end();
    let more = reader.rows.len() > MOST;
    reader.rows.truncate(MOST);
    Rows { rows: reader.rows, more }
}

/// A note's rows under its title, which the card says above them: a first
/// heading that says the title again is left out.
pub fn note_rows(text: &str, title: &str) -> Rows {
    let mut found = rows(text, true);
    if found.rows.first().is_some_and(|r| r.kind == Kind::Heading && r.text == title.trim()) {
        found.rows.remove(0);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(text: &str) -> Vec<String> {
        rows(text, true)
            .rows
            .iter()
            .map(|r| {
                let sign = match r.mark {
                    Some("done") => "☑ ",
                    Some("skipped") => "⊟ ",
                    Some(_) => "☐ ",
                    None => "",
                };
                let lead = if r.lead.is_empty() { String::new() } else { format!("{} ", r.lead) };
                format!("{}:{:?}:{}{lead}{sign}{}", r.line, r.kind, "  ".repeat(if r.kind == Kind::Heading { 0 } else { r.depth }), r.text)
            })
            .collect()
    }

    #[test]
    fn a_note_is_cut_into_one_row_per_line() {
        let note = "---\ntitle: Trip\n---\n# Trip\n## Bag\n- [ ] Charger\n- [x] Bottle\n  - [ ] fill it before leaving\n- [-] Umbrella\n\n## To do\n1. [ ] Water the plants\n2. [ ] Close the **shutters**\n\nThe train leaves at *9:12*,\nsee [the times](https://example.org/times)\n";
        assert_eq!(
            drawn(note),
            [
                "3:Heading:Trip",
                "4:Heading:Bag",
                "5:Item:☐ Charger",
                "6:Item:☑ Bottle",
                "7:Item:  ☐ fill it before leaving",
                "8:Item:⊟ Umbrella",
                "10:Heading:To do",
                "11:Item:1. ☐ Water the plants",
                "12:Item:2. ☐ Close the shutters",
                "14:Text:The train leaves at 9:12,",
                "15:Text:see the times",
            ]
        );
        let below = note_rows(note, "Trip");
        assert_eq!(below.rows[0].text, "Bag", "the title is said above the rows");
        assert_eq!(rows(note, true).rows[8].runs, [Run { from: 10, to: 18, look: Look::Bold }]);
    }

    /// Every box a card offers is one a tick can change, and every item of the list is offered.
    #[test]
    fn a_card_s_boxes_are_the_checklist_s_own() {
        for text in [
            "- [ ] milk\n- [x] bread\n* [-] eggs\n+ [X] tea\n1) [ ] salt\n",
            "Bring:\n- [ ] card\n  The green one.\n- [ ] **keys** and `code`\n",
            "words\n- [ ] after words\n3. [ ] a number in a paragraph\n",
            "```\n- [ ] code\n```\n- [ ] real\n\n    - [ ] indented\n",
            "> - [ ] quoted\n\n- [ ] not quoted\n",
            "- [ ] a\r\n- [x] b\r\n",
            "\u{feff}- [ ] first\n- [ ] second\n",
            "- [ ] [-] odd\n- [ ] [[Page|words]]\n- [ ] ~~old~~\n",
            "- \n  - [ ] nested alone\n- [ ]\n- [ ]   spaced   \n",
        ] {
            let boxes: Vec<(usize, &str)> = rows(text, true).rows.iter().filter_map(|r| r.mark.map(|m| (r.line, m))).collect();
            let items: Vec<(usize, &str)> = checklist::items(text).iter().map(|i| (i.line, i.mark.id())).collect();
            assert_eq!(boxes, items, "{text:?}");
        }
    }

    #[test]
    fn runs_are_counted_as_java_counts() {
        let found = rows("- [ ] 🛒 **deux** ~~trois~~ [[Page|là]]\n", true).rows.remove(0);
        assert_eq!(found.text, "🛒 deux trois là");
        let cut = |r: &Run| String::from_utf16(&found.text.encode_utf16().collect::<Vec<_>>()[r.from..r.to]).unwrap();
        assert_eq!(found.runs.iter().map(|r| (cut(r), r.look)).collect::<Vec<_>>(), [("deux".to_string(), Look::Bold), ("trois".to_string(), Look::Strike), ("là".to_string(), Look::Link)]);
    }

    #[test]
    fn a_look_goes_on_over_a_line_break() {
        let found = rows("**one\ntwo** three", false).rows;
        assert_eq!(found.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["one", "two three"]);
        assert_eq!(found[0].runs, [Run { from: 0, to: 3, look: Look::Bold }]);
        assert_eq!(found[1].runs, [Run { from: 0, to: 3, look: Look::Bold }]);
    }

    #[test]
    fn tables_quotes_code_and_lines_across() {
        assert_eq!(
            drawn("| a | b |\n|---|---|\n| 1 | 2 |\n\n> said\n> twice\n\n```sh\nls  -l\n\ncd\n```\n\n---\n\n<div>words</div>\n"),
            ["0:Table:a · b", "2:Table:1 · 2", "4:Quote:said", "5:Quote:twice", "8:Code:ls  -l", "9:Code:", "10:Code:cd", "13:Rule:", "15:Text:<div>words</div>"]
        );
    }

    #[test]
    fn a_task_s_notes_have_no_front_matter_and_a_long_note_says_it_goes_on() {
        assert_eq!(rows("---\nwords", false).rows.len(), 2);
        let long: String = (0..MOST + 5).map(|n| format!("- [ ] {n}\n")).collect();
        let found = rows(&long, true);
        assert_eq!((found.rows.len(), found.more), (MOST, true));
        assert!(!rows("- [ ] a\n", true).more);
    }
}
