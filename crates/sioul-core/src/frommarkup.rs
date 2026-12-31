// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Formatted text made Markdown: what another application put on the
//! clipboard, pasted in a message, and a message answered, quoted in the
//! text (docs/client.md, "Formatted text pasted").
//!
//! The HTML is made safe first, as any that comes from outside, then written
//! in the dialect Sioul reads (`compose::markdown_html`): bold, italics,
//! words struck out, links, headings, lists, quotes, code and tables. What
//! Markdown has no mark for (colours, fonts, sizes) goes. Characters that
//! would read as marks are escaped where they would, and only there, since
//! the text is also the message's plain version. Nothing is fetched: a
//! picture of the network is a link to it, any other its words.

use crate::reading;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

/// The most HTML read: past it, the plain text is pasted.
pub const LONGEST: usize = 1024 * 1024;
/// The largest table written: past it, the plain text is pasted, a line a row.
const MOST_CELLS: usize = 2000;
const MOST_COLUMNS: usize = 40;
/// Lists and quotes one in another past this read as their blocks: each level
/// is written before every line in it, so that a crafted page would grow without end.
const DEEPEST: usize = 12;

/// The HTML of the clipboard as Markdown, when it says more than its plain
/// text would: a link on words, emphasis, a list, a table, a heading, a
/// quote, code. None when it does not, or past `LONGEST` and `MOST_CELLS`:
/// the plain text is then pasted as it is.
pub fn pasted(html: &str) -> Option<String> {
    if html.len() > LONGEST {
        return None;
    }
    let mut writer = Writer { any_table: true, ..Writer::default() };
    let text = writer.document(html);
    (writer.says_more && !writer.too_large && !text.trim().is_empty()).then_some(text)
}

/// A message's HTML as Markdown, to be quoted in a text. A table is one only
/// when it shows as one (`reading`): newsletters lay their pages out in tables.
pub fn of_message(html: &str) -> String {
    Writer::default().document(html)
}

/// What a style says that Markdown can (`marks_of`), one letter each, in the
/// place of the style: "b" bold, "n" not bold, "i" italic, "r" upright, "s"
/// struck out, "h" hidden, "l" a line of its own without room below, "1" to "9" a word processor's list item of that level, "m"
/// the mark such an item writes itself.
fn marks_of(style: &str) -> String {
    let mut marks = String::new();
    let mut last: HashMap<String, String> = HashMap::new();
    for declaration in style.split(';') {
        if let Some((name, value)) = declaration.split_once(':') {
            last.insert(name.trim().to_ascii_lowercase(), value.trim().trim_end_matches("!important").trim().to_ascii_lowercase());
        }
    }
    let said = |name: &str| last.get(name).map(String::as_str).unwrap_or_default();
    let nothing = |value: &str| {
        let number: String = value.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
        number.parse::<f32>().is_ok_and(|n| n < 0.01)
    };
    match said("font-weight") {
        "" => {}
        "bold" | "bolder" => marks.push('b'),
        weight => marks.push(if weight.parse::<u32>().is_ok_and(|w| w >= 600) { 'b' } else { 'n' }),
    }
    match said("font-style") {
        "italic" | "oblique" => marks.push('i'),
        "normal" => marks.push('r'),
        _ => {}
    }
    if said("text-decoration").contains("line-through") || said("text-decoration-line").contains("line-through") {
        marks.push('s');
    }
    if said("display") == "none" || said("visibility") == "hidden" || said("mso-hide") == "all" {
        marks.push('h');
    }
    let below = if last.contains_key("margin-bottom") { said("margin-bottom") } else { said("margin").split_whitespace().nth(2).or(said("margin").split_whitespace().next()).unwrap_or_default() };
    if nothing(below) {
        marks.push('l');
    }
    if said("mso-list") == "ignore" {
        marks.push('m');
    } else if let Some(level) = said("mso-list").split_whitespace().find_map(|w| w.strip_prefix("level")).and_then(|n| n.parse::<u32>().ok()) {
        marks.push(char::from_digit(level.clamp(1, 9), 10).unwrap_or('1'));
    }
    marks
}

/// The clipboard's or a message's HTML with what this module reads, alone.
fn cleaned(html: &str) -> String {
    let tags: HashSet<&str> = [
        "a", "b", "strong", "i", "em", "s", "strike", "del", "p", "br", "div", "span", "ul", "ol", "li", "blockquote", "pre", "code", "tt", "kbd", "samp", "hr", "table", "thead",
        "tbody", "tfoot", "tr", "td", "th", "dl", "dt", "dd", "h1", "h2", "h3", "h4", "h5", "h6", "img", "center", "article", "section", "header", "footer", "main", "nav", "aside",
        "figure", "figcaption", "address", "caption",
    ]
    .into();
    let removed: HashSet<&str> = ["style", "script", "head", "title", "svg", "math", "iframe", "object", "template", "select", "textarea", "noembed", "noframes"].into();
    let mut own: HashMap<&str, HashSet<&str>> = HashMap::new();
    own.insert("a", ["href"].into());
    own.insert("img", ["src", "alt", "width", "height"].into());
    own.insert("ol", ["start"].into());
    own.insert("table", ["border"].into());
    for cell in ["td", "th"] {
        own.insert(cell, ["colspan", "rowspan", "align"].into());
    }
    ammonia::Builder::empty()
        .tags(tags)
        .clean_content_tags(removed)
        .tag_attributes(own)
        .generic_attributes(["style"].into())
        .url_schemes(["http", "https", "mailto", "tel"].into())
        .url_relative(ammonia::UrlRelative::Deny)
        .link_rel(None)
        .attribute_filter(|element, attribute, value| match (element, attribute) {
            ("td" | "th", "style") => {
                // Its alignment too, and whether it draws its borders: "right", "border".
                let lower = value.to_ascii_lowercase();
                let align = ["right", "center"].into_iter().find(|side| lower.split(';').any(|d| d.split_once(':').is_some_and(|(n, v)| n.trim() == "text-align" && v.trim() == *side)));
                let border = if reading::bordered(value) { "border" } else { "" };
                Some(Cow::Owned(format!("{} {} {border}", marks_of(value), align.unwrap_or_default())))
            }
            (_, "style") => Some(marks_of(value)).filter(|m| !m.is_empty()).map(Cow::Owned),
            (_, "colspan" | "rowspan") => value.trim().parse::<u32>().ok().filter(|n| (1..100).contains(n)).map(|_| Cow::Borrowed(value)),
            _ => Some(Cow::Borrowed(value)),
        })
        .clean(&reading::shallow(html))
        .to_string()
}

/// A piece of the cleaned HTML.
enum Node {
    Text(String),
    Element(Element),
}

#[derive(Default)]
struct Element {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<Node>,
}

impl Element {
    fn get(&self, name: &str) -> &str {
        self.attributes.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str()).unwrap_or_default()
    }

    /// What its style says (`marks_of`).
    fn marks(&self) -> &str {
        self.get("style").split(' ').next().unwrap_or_default()
    }

    fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|c| if let Node::Element(e) = c { Some(e) } else { None })
    }
}

/// The tree of ammonia's output, whose tags are balanced and whose attributes are quoted with `"`.
fn tree(html: &str) -> Element {
    let mut open = vec![Element::default()];
    let mut rest = html;
    while !rest.is_empty() {
        let lt = rest.find('<').unwrap_or(rest.len());
        if lt > 0 {
            let text = rest[..lt].replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", "\u{a0}").replace("&amp;", "&");
            open.last_mut().into_iter().for_each(|e| e.children.push(Node::Text(text.clone())));
            rest = &rest[lt..];
            continue;
        }
        let mut quoted = false;
        let end = rest
            .char_indices()
            .find(|&(_, c)| {
                quoted ^= c == '"';
                c == '>' && !quoted
            })
            .map_or(rest.len(), |(at, _)| at + 1);
        let tag = &rest[..end];
        rest = &rest[end..];
        let name: String = tag.trim_start_matches(['<', '/']).chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        if tag.starts_with("</") {
            if open.len() > 1
                && let Some(done) = open.pop()
            {
                open.last_mut().into_iter().for_each(|e| e.children.push(Node::Element(Element { name: done.name.clone(), attributes: done.attributes.clone(), children: Vec::new() })));
                // The children moved, never copied.
                if let Some(Node::Element(kept)) = open.last_mut().and_then(|e| e.children.last_mut()) {
                    kept.children = done.children;
                }
            }
            continue;
        }
        let element = Element { name, attributes: reading::attributes(tag), children: Vec::new() };
        if matches!(element.name.as_str(), "br" | "hr" | "img") {
            open.last_mut().into_iter().for_each(|e| e.children.push(Node::Element(Element { name: element.name.clone(), attributes: element.attributes.clone(), children: Vec::new() })));
        } else {
            open.push(element);
        }
    }
    while open.len() > 1 {
        if let (Some(done), Some(parent)) = (open.pop(), open.last_mut()) {
            parent.children.push(Node::Element(done));
        }
    }
    open.pop().unwrap_or_default()
}

/// How words are said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Look {
    bold: bool,
    italic: bool,
    struck: bool,
    code: bool,
    link: Option<String>,
}

/// Words said one way; a line's end is "\n".
#[derive(Debug, Clone)]
struct Run {
    text: String,
    look: Look,
}

/// A block written: its Markdown, and how it stands with the next.
struct Written {
    text: String,
    /// A line: the next line follows it with no room between.
    line: bool,
}

#[derive(Default)]
struct Writer {
    /// Something was written that plain text does not say.
    says_more: bool,
    /// A table past its bounds was met.
    too_large: bool,
    /// Any table of two columns is one (a spreadsheet's), not only one that shows its lines.
    any_table: bool,
    /// The lists and quotes around here.
    depth: usize,
}

impl Writer {
    fn document(&mut self, html: &str) -> String {
        let root = tree(&cleaned(html));
        let blocks = self.blocks(&root.children, &Look::default());
        joined(&blocks)
    }

    /// What these nodes say, block by block.
    fn blocks(&mut self, nodes: &[Node], look: &Look) -> Vec<Written> {
        let mut out: Vec<Written> = Vec::new();
        let mut line: Vec<Run> = Vec::new();
        self.gather(nodes, look, true, &mut line, &mut out);
        self.flush(&mut line, true, &mut out);
        out
    }

    /// The nodes in order: words gather in `line`, a block ends it.
    fn gather(&mut self, nodes: &[Node], look: &Look, tight: bool, line: &mut Vec<Run>, out: &mut Vec<Written>) {
        // Word's list items are paragraphs: those that follow one another make a list.
        let mut at = 0;
        while at < nodes.len() {
            let element = match &nodes[at] {
                Node::Text(text) => {
                    // A line of the source ends nothing: only a `br` does.
                    line.push(Run { text: text.replace('\n', " "), look: look.clone() });
                    at += 1;
                    continue;
                }
                Node::Element(element) => element,
            };
            at += 1;
            let marks = element.marks();
            if marks.contains(['h', 'm']) {
                continue;
            }
            let mut inner = look.clone();
            match element.name.as_str() {
                "b" | "strong" => inner.bold = true,
                "i" | "em" => inner.italic = true,
                "s" | "strike" | "del" => inner.struck = true,
                "code" | "tt" | "kbd" | "samp" => inner.code = true,
                "a" if !element.get("href").is_empty() => inner.link = Some(element.get("href").to_string()),
                _ => {}
            }
            for mark in marks.chars() {
                match mark {
                    'b' => inner.bold = true,
                    'n' => inner.bold = false,
                    'i' => inner.italic = true,
                    'r' => inner.italic = false,
                    's' => inner.struck = true,
                    _ => {}
                }
            }
            match element.name.as_str() {
                "br" => line.push(Run { text: "\n".into(), look: Look::default() }),
                "img" => self.picture(element, look, line),
                "hr" => {
                    self.flush(line, tight, out);
                    out.push(Written { text: "---".into(), line: false });
                }
                "ul" | "ol" | "blockquote" if self.depth >= DEEPEST => {
                    self.flush(line, tight, out);
                    self.gather(&element.children, &inner, true, line, out);
                    self.flush(line, true, out);
                }
                "ul" | "ol" => {
                    self.flush(line, tight, out);
                    let text = self.list(element, &inner);
                    push(out, text, false);
                }
                "blockquote" => {
                    self.flush(line, tight, out);
                    self.depth += 1;
                    let text = joined(&self.blocks(&element.children, &inner));
                    self.depth -= 1;
                    self.says_more |= !text.is_empty();
                    push(out, quoted(&text), false);
                }
                "pre" => {
                    self.flush(line, tight, out);
                    let mut text = String::new();
                    words(&element.children, &mut text);
                    let text = text.trim_matches('\n');
                    if !text.trim().is_empty() {
                        self.says_more = true;
                        let fence = "`".repeat((longest_run(text, '`') + 1).max(3));
                        push(out, format!("{fence}\n{text}\n{fence}"), false);
                    }
                }
                "table" => {
                    self.flush(line, tight, out);
                    match self.table(element, &inner) {
                        Some(text) => push(out, text, false),
                        None => out.extend(self.blocks(&element.children, &inner)),
                    }
                }
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    self.flush(line, tight, out);
                    let level = usize::from(element.name.as_bytes()[1] - b'0');
                    // Its weight is the heading's own.
                    inner.bold = false;
                    let mut said = Vec::new();
                    self.inline(&element.children, &inner, &mut said);
                    said.iter_mut().for_each(|run| run.look.bold = false);
                    let text = self.said(&said, false).replace('\n', " ");
                    if !text.trim().is_empty() {
                        self.says_more = true;
                        push(out, format!("{} {}", "#".repeat(level), text.trim()), false);
                    }
                }
                "p" if marks.contains(|c: char| c.is_ascii_digit()) => {
                    self.flush(line, tight, out);
                    // This item, and those that follow it.
                    let mut items = vec![element];
                    while let Some(node) = nodes.get(at) {
                        match node {
                            Node::Text(text) if text.trim().is_empty() => {}
                            Node::Element(next) if next.name == "p" && next.marks().contains(|c: char| c.is_ascii_digit()) => items.push(next),
                            _ => break,
                        }
                        at += 1;
                    }
                    let text = self.word_list(&items, &inner);
                    push(out, text, false);
                }
                "p" => {
                    self.flush(line, tight, out);
                    // Its lines, then the room below it.
                    let mut within = Vec::new();
                    self.gather(&element.children, &inner, true, line, &mut within);
                    self.flush(line, marks.contains('l'), &mut within);
                    if within.is_empty() {
                        room(out);
                    }
                    out.append(&mut within);
                }
                "div" | "center" | "article" | "section" | "header" | "footer" | "main" | "nav" | "aside" | "figure" | "figcaption" | "address" | "caption" | "tr" | "td" | "th" | "thead" | "tbody"
                | "tfoot" | "dl" | "dt" | "dd" | "li" => {
                    self.flush(line, tight, out);
                    self.gather(&element.children, &inner, true, line, out);
                    self.flush(line, true, out);
                }
                _ => self.gather(&element.children, &inner, tight, line, out),
            }
        }
    }

    /// The words gathered, written as a block; line breaks alone leave room.
    fn flush(&mut self, line: &mut Vec<Run>, tight: bool, out: &mut Vec<Written>) {
        if line.is_empty() {
            return;
        }
        let runs = std::mem::take(line);
        let blank = runs.iter().all(|r| r.text.trim().is_empty());
        if blank {
            if runs.iter().any(|r| r.text == "\n") {
                room(out);
            }
            return;
        }
        let text = self.said(&runs, true);
        push(out, text, tight);
    }

    /// Words only, whatever the elements: a heading's, a cell's.
    fn inline(&mut self, nodes: &[Node], look: &Look, runs: &mut Vec<Run>) {
        let mut out = Vec::new();
        for node in nodes {
            match node {
                Node::Text(text) => runs.push(Run { text: text.replace('\n', " "), look: look.clone() }),
                Node::Element(element) if element.marks().contains(['h', 'm']) => {}
                Node::Element(element) if element.name == "br" => runs.push(Run { text: "\n".into(), look: Look::default() }),
                Node::Element(element) if matches!(element.name.as_str(), "p" | "div" | "li" | "ul" | "ol" | "pre" | "blockquote" | "tr" | "table") => {
                    if runs.iter().any(|r| !r.text.trim().is_empty()) {
                        runs.push(Run { text: "\n".into(), look: Look::default() });
                    }
                    self.inline(&element.children, look, runs);
                }
                Node::Element(_) => self.gather(std::slice::from_ref(node), look, true, runs, &mut out),
            }
        }
    }

    /// A picture: a link to it when it is of the network, else its words.
    fn picture(&mut self, element: &Element, look: &Look, line: &mut Vec<Run>) {
        let (src, alt) = (element.get("src"), element.get("alt").trim());
        let tiny = ["width", "height"].iter().any(|side| element.get(side).trim_end_matches("px").parse::<u32>().is_ok_and(|n| n <= 2));
        if tiny || alt.is_empty() {
            return;
        }
        let far = src.get(..4).is_some_and(|s| s.eq_ignore_ascii_case("http")) && look.link.is_none();
        line.push(Run { text: alt.to_string(), look: Look { link: if far { Some(src.to_string()) } else { look.link.clone() }, ..look.clone() } });
    }

    fn list(&mut self, list: &Element, look: &Look) -> String {
        self.depth += 1;
        let text = self.items(list, look);
        self.depth -= 1;
        text
    }

    fn items(&mut self, list: &Element, look: &Look) -> String {
        let ordered = list.name == "ol";
        let mut number = list.get("start").trim().parse::<u32>().unwrap_or(1).min(999_999_999);
        let mut items: Vec<(String, String)> = Vec::new();
        for element in list.elements() {
            let nested = matches!(element.name.as_str(), "ul" | "ol") && self.depth < DEEPEST;
            // A list right in a list, as some editors write one: the item's above.
            if nested && let Some((marker, text)) = items.last_mut() {
                let inner = self.list(element, look);
                text.push('\n');
                text.push_str(&indented(&inner, marker.len()));
                continue;
            }
            let blocks = if nested { vec![Written { text: self.list(element, look), line: false }] } else { self.item(element, look) };
            let text = item_text(&blocks);
            if text.is_empty() {
                continue;
            }
            let marker = if ordered { format!("{number}. ") } else { "- ".to_string() };
            number = number.saturating_add(1);
            let text = indented(&text, marker.len());
            items.push((marker, text));
        }
        self.says_more |= !items.is_empty();
        items.into_iter().map(|(marker, text)| format!("{marker}{}", text.trim_start())).collect::<Vec<_>>().join("\n")
    }

    /// A list item's blocks, a box to tick at its start as Markdown says one.
    fn item(&mut self, element: &Element, look: &Look) -> Vec<Written> {
        let mut inner = look.clone();
        for mark in element.marks().chars() {
            match mark {
                'b' => inner.bold = true,
                'i' => inner.italic = true,
                _ => {}
            }
        }
        let mut blocks = self.blocks(&element.children, &inner);
        if let Some(first) = blocks.first_mut() {
            for (sign, boxed) in [("☐ ", "[ ] "), ("☑ ", "[x] "), ("☒ ", "[x] ")] {
                if let Some(rest) = first.text.strip_prefix(sign) {
                    first.text = format!("{boxed}{rest}");
                }
            }
        }
        blocks
    }

    /// Word's list, a paragraph an item, each saying its level; numbered when its own mark is a number.
    fn word_list(&mut self, items: &[&Element], look: &Look) -> String {
        let mut out: Vec<String> = Vec::new();
        // Each level open: its marker's width and its next number.
        let mut levels: Vec<(usize, u32)> = Vec::new();
        for element in items {
            let level = element.marks().chars().find_map(|c| c.to_digit(10)).unwrap_or(1) as usize;
            let mut mark = String::new();
            own_mark(&element.children, &mut mark);
            let mark: String = mark.chars().filter(|c| !c.is_whitespace() && *c != '\u{a0}').collect();
            let ordered = mark.len() > 1 && mark.ends_with(['.', ')']) && mark.starts_with(|c: char| c.is_ascii_alphanumeric());
            levels.truncate(level);
            while levels.len() < level {
                levels.push((0, 1));
            }
            let before: usize = levels[..level - 1].iter().map(|(width, _)| (*width).max(2)).sum();
            let (width, number) = &mut levels[level - 1];
            let marker = if ordered { format!("{number}. ") } else { "- ".to_string() };
            (*width, *number) = (marker.len(), number.saturating_add(1));
            let text = item_text(&self.blocks(&element.children, look));
            if !text.is_empty() {
                out.push(format!("{}{marker}{}", " ".repeat(before), indented(&text, before + marker.len()).trim_start()));
            }
        }
        self.says_more |= !out.is_empty();
        out.join("\n")
    }

    /// A table as a pipe table: its first row its head. None for one that
    /// lays out a page (it holds another table, has one column, or shows no
    /// line where that is asked), whose cells are then blocks.
    fn table(&mut self, table: &Element, look: &Look) -> Option<String> {
        fn holds(element: &Element, name: &str) -> bool {
            element.elements().any(|e| e.name == name || holds(e, name))
        }
        fn rows<'e>(element: &'e Element, out: &mut Vec<&'e Element>) {
            for child in element.elements() {
                if child.name == "tr" {
                    out.push(child);
                } else {
                    rows(child, out);
                }
            }
        }
        if holds(table, "table") {
            return None;
        }
        let mut found = Vec::new();
        rows(table, &mut found);
        let cells = |row: &&Element| row.elements().filter(|c| matches!(c.name.as_str(), "td" | "th")).count();
        let all: usize = found.iter().map(cells).sum();
        if all > MOST_CELLS {
            self.too_large = true;
            return None;
        }
        if !self.any_table {
            let ruled = found.iter().flat_map(|row| row.elements()).filter(|c| c.get("style").ends_with(" border")).count() * 2 > all;
            let shown = holds(table, "th") || table.get("border").trim().parse::<u32>().is_ok_and(|b| b > 0) || (ruled && found.len() > 1);
            if !shown {
                return None;
            }
        }
        // Each row's cells in their columns, a span's other places empty.
        let mut grid: Vec<Vec<Option<(String, &str)>>> = Vec::new();
        for (at, row) in found.iter().enumerate() {
            while grid.len() <= at {
                grid.push(Vec::new());
            }
            let mut column = 0;
            for cell in row.elements().filter(|c| matches!(c.name.as_str(), "td" | "th")) {
                while grid[at].get(column).is_some_and(Option::is_some) {
                    column += 1;
                }
                let span = |name: &str| cell.get(name).trim().parse::<usize>().unwrap_or(1).max(1);
                let (wide, tall) = (span("colspan"), span("rowspan").min(found.len() - at));
                if column + wide > MOST_COLUMNS {
                    self.too_large = true;
                    return None;
                }
                let mut runs = Vec::new();
                let mut inner = look.clone();
                // A head's cells are bold already.
                inner.bold = cell.marks().contains('b') && at > 0;
                self.inline(&cell.children, &inner, &mut runs);
                if at == 0 {
                    runs.iter_mut().for_each(|run| run.look.bold = false);
                }
                let text = self.said(&runs, false).split_whitespace().collect::<Vec<_>>().join(" ").replace('|', "\\|");
                let align = if cell.get("align").is_empty() { cell.get("style").split(' ').nth(1).unwrap_or_default() } else { cell.get("align") };
                for down in 0..tall {
                    while grid.len() <= at + down {
                        grid.push(Vec::new());
                    }
                    let row = &mut grid[at + down];
                    if row.len() < column + wide {
                        row.resize(column + wide, None);
                    }
                    for across in 0..wide {
                        row[column + across] = Some(if down == 0 && across == 0 { (text.clone(), align) } else { (String::new(), "") });
                    }
                }
                column += wide;
            }
        }
        // Rows and columns with nothing in them, at the end, go.
        let said = |cell: &Option<(String, &str)>| cell.as_ref().is_some_and(|(text, _)| !text.is_empty());
        while grid.last().is_some_and(|row| !row.iter().any(said)) {
            grid.pop();
        }
        let columns = grid.iter().map(|row| row.iter().rposition(said).map_or(0, |at| at + 1)).max().unwrap_or(0);
        if columns < 2 {
            return None;
        }
        let written = |row: &Vec<Option<(String, &str)>>| {
            let cells: Vec<String> = (0..columns).map(|c| row.get(c).and_then(Option::as_ref).map(|(text, _)| text.clone()).unwrap_or_default()).collect();
            format!("| {} |", cells.join(" | "))
        };
        let rule: Vec<&str> = (0..columns)
            .map(|c| {
                let mut sides = grid.iter().skip(1).filter_map(|row| row.get(c)).filter(|cell| said(cell)).filter_map(|cell| cell.as_ref().map(|(_, align)| *align));
                let first = sides.next().unwrap_or_default();
                match first {
                    "right" if sides.all(|s| s == first) => "---:",
                    "center" if sides.all(|s| s == first) => ":---:",
                    _ => "---",
                }
            })
            .collect();
        self.says_more = true;
        let mut lines = vec![written(&grid[0]), format!("|{}|", rule.join("|"))];
        lines.extend(grid[1..].iter().map(written));
        Some(lines.join("\n"))
    }

    /// Words as Markdown: spaces gathered as a page shows them, marks around
    /// what they mark, never around the spaces beside it. In a `block`, the
    /// start of each line is escaped too.
    fn said(&mut self, runs: &[Run], block: bool) -> String {
        // The spaces of the whole line first, whatever the runs.
        let mut clean: Vec<Run> = Vec::new();
        let mut spaced = true;
        for run in runs {
            if run.text == "\n" {
                if let Some(last) = clean.last_mut() {
                    last.text.truncate(last.text.trim_end_matches(' ').len());
                }
                clean.push(run.clone());
                spaced = true;
                continue;
            }
            let mut text = String::with_capacity(run.text.len());
            for c in run.text.chars() {
                if matches!(c, ' ' | '\t' | '\r' | '\n') {
                    if !spaced {
                        text.push(' ');
                    }
                    spaced = true;
                } else if !matches!(c, '\u{200b}' | '\u{feff}' | '\u{ad}') {
                    text.push(c);
                    spaced = false;
                }
            }
            match clean.last_mut() {
                Some(last) if last.look == run.look && last.text != "\n" => last.text.push_str(&text),
                _ if text.is_empty() => {}
                _ => clean.push(Run { text, look: run.look.clone() }),
            }
        }
        let mut out = String::new();
        let mut at = 0;
        while at < clean.len() {
            let link = clean[at].look.link.clone();
            let end = clean[at..].iter().position(|r| r.look.link != link).map_or(clean.len(), |n| at + n);
            let words: String = clean[at..end].iter().map(|r| r.text.as_str()).collect();
            let next = clean.get(end).and_then(|r| r.text.chars().next());
            let inner = self.marked(&clean[at..end], out.chars().last(), next);
            at = end;
            let Some(address) = link.filter(|_| !words.trim().is_empty()) else {
                out.push_str(&inner);
                continue;
            };
            let (lead, tail) = (&inner[..inner.len() - inner.trim_start().len()], &inner[inner.trim_end().len()..]);
            let bare = address.strip_prefix("mailto:").or(address.strip_prefix("tel:")).unwrap_or(&address);
            // An "!" just before a link would make a picture of it.
            if lead.is_empty() && out.ends_with('!') && out[..out.len() - 1].chars().rev().take_while(|c| *c == '\\').count() % 2 == 0 {
                out.insert(out.len() - 1, '\\');
            }
            out.push_str(lead);
            if words.trim() == address || (address.starts_with("mailto:") && words.trim() == bare) {
                // The address itself: plain text says it as well.
                out.push_str(&format!("<{}>", words.trim()));
            } else {
                self.says_more = true;
                let safe = address.replace(['\n', ' '], "%20").replace('<', "%3C").replace('>', "%3E");
                let safe = if safe.contains(['(', ')']) { format!("<{safe}>") } else { safe };
                out.push_str(&format!("[{}]({safe})", inner.trim().replace('\n', " ")));
            }
            out.push_str(tail);
        }
        // Lines: at most one left empty, none at either end, their starts no mark.
        let mut lines: Vec<String> = Vec::new();
        for line in out.trim().lines() {
            let line = line.trim_matches(' ');
            if line.is_empty() && lines.last().is_none_or(String::is_empty) {
                continue;
            }
            lines.push(if block { line_start(line) } else { line.to_string() });
        }
        lines.join("\n")
    }

    /// Runs of one link (or none) with their marks. A mark that would not
    /// read as one where it stands (between a sign and a letter, against
    /// another mark) is left out: better plain words than stars.
    fn marked(&mut self, runs: &[Run], before: Option<char>, after: Option<char>) -> String {
        let mut out = String::new();
        for (i, run) in runs.iter().enumerate() {
            let core = run.text.trim_matches([' ', '\u{a0}']);
            let look = &run.look;
            if core.is_empty() || run.text == "\n" {
                out.push_str(&run.text);
                continue;
            }
            let start = run.text.len() - run.text.trim_start_matches([' ', '\u{a0}']).len();
            let (lead, tail) = (&run.text[..start], &run.text[start + core.len()..]);
            let previous = out.chars().last().or(before).filter(|_| lead.is_empty());
            let next = runs.get(i + 1).map_or(after, |r| r.text.chars().next()).filter(|_| tail.is_empty());
            out.push_str(lead);
            if look.code {
                self.says_more = true;
                let fence = "`".repeat(longest_run(core, '`') + 1);
                let pad = if core.starts_with('`') || core.ends_with('`') { " " } else { "" };
                out.push_str(&format!("{fence}{pad}{core}{pad}{fence}"));
            } else {
                let words = escaped(core, previous, next);
                let mark = format!("{}{}{}", if look.struck { "~~" } else { "" }, if look.bold { "**" } else { "" }, if look.italic { "*" } else { "" });
                let letter = |c: Option<char>| c.is_some_and(|c| !c.is_whitespace() && !c.is_ascii_punctuation());
                let glued = previous.is_some_and(|c| matches!(c, '*' | '~'));
                let opens = !(letter(previous) && core.starts_with(|c: char| !c.is_alphanumeric()));
                let closes = !(letter(next) && core.ends_with(|c: char| !c.is_alphanumeric()));
                if mark.is_empty() || glued || !opens || !closes {
                    out.push_str(&words);
                } else {
                    self.says_more = true;
                    let close: String = mark.chars().rev().collect();
                    out.push_str(&format!("{mark}{words}{close}"));
                }
            }
            out.push_str(tail);
        }
        out
    }
}

/// The mark Word writes for a list item ("·", "1.", "a)").
fn own_mark(nodes: &[Node], out: &mut String) {
    for node in nodes {
        if let Node::Element(element) = node {
            if element.marks().contains('m') {
                words(&element.children, out);
            } else {
                own_mark(&element.children, out);
            }
        }
    }
}

/// All the words of these nodes, as they are.
fn words(nodes: &[Node], out: &mut String) {
    for node in nodes {
        match node {
            Node::Text(text) => out.push_str(text),
            Node::Element(element) if element.name == "br" => out.push('\n'),
            Node::Element(element) => {
                if matches!(element.name.as_str(), "div" | "p") && !out.is_empty() && !out.ends_with('\n') {
                    out.push('\n');
                }
                words(&element.children, out);
            }
        }
    }
}

fn push(out: &mut Vec<Written>, text: String, line: bool) {
    if !text.trim().is_empty() {
        out.push(Written { text, line });
    }
}

/// An empty line was there: what comes next stands apart.
fn room(out: &mut [Written]) {
    if let Some(last) = out.last_mut() {
        last.line = false;
    }
}

/// Blocks one under the other: lines follow one another, all else stands apart.
fn joined(blocks: &[Written]) -> String {
    let mut out = String::new();
    for (i, block) in blocks.iter().enumerate() {
        if i > 0 {
            out.push_str(if blocks[i - 1].line && block.line { "\n" } else { "\n\n" });
        }
        out.push_str(&block.text);
    }
    out
}

/// A list item's blocks: a list in it follows its words with no room between.
fn item_text(blocks: &[Written]) -> String {
    let mut out = String::new();
    for (i, block) in blocks.iter().enumerate() {
        if i > 0 {
            let listed = block.text.starts_with("- ") || block.text.split_once(". ").is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
            out.push_str(if listed || (blocks[i - 1].line && block.line) { "\n" } else { "\n\n" });
        }
        out.push_str(&block.text);
    }
    out
}

fn indented(text: &str, by: usize) -> String {
    let room = " ".repeat(by);
    text.lines().map(|line| if line.is_empty() { String::new() } else { format!("{room}{line}") }).collect::<Vec<_>>().join("\n")
}

/// Words typed for you in a text (a name, a date), so that they read as they
/// are; an address in `<…>` stays so, which Markdown reads as a link to it.
pub fn typed(words: &str) -> String {
    let mut out = String::with_capacity(words.len());
    let mut rest = words;
    while let Some(at) = rest.find('<') {
        let address = rest[at + 1..].split_once('>').map(|(inside, _)| inside).filter(|a| a.contains('@') && a.chars().all(|c| c.is_ascii_alphanumeric() || "@.-_+".contains(c)));
        let end = address.map_or(at + 1, |a| at + a.len() + 2);
        out.push_str(&escaped(&rest[..if address.is_some() { at } else { end }], None, Some('<')));
        if address.is_some() {
            out.push_str(&rest[at..end]);
        }
        rest = &rest[end..];
    }
    out.push_str(&escaped(rest, None, None));
    line_start(&out)
}

/// Each line behind "> ".
pub fn quoted(text: &str) -> String {
    text.lines().map(|line| if line.trim().is_empty() { ">".to_string() } else { format!("> {line}") }).collect::<Vec<_>>().join("\n")
}

fn longest_run(text: &str, of: char) -> usize {
    let (mut longest, mut run) = (0, 0);
    for c in text.chars() {
        run = if c == of { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    longest
}

/// Words whose signs would read as marks, each such sign escaped.
fn escaped(text: &str, before: Option<char>, after: Option<char>) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() + 8);
    for (i, &c) in chars.iter().enumerate() {
        let previous = if i > 0 { Some(chars[i - 1]) } else { before };
        let next = chars.get(i + 1).copied().or(if i + 1 == chars.len() { after } else { None });
        let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
        let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        let reads = match c {
            '*' | '~' => !(space(previous) && space(next)),
            '_' => !(letter(previous) && letter(next)) && !(space(previous) && space(next)),
            '`' => true,
            '\\' => next.is_some_and(|n| n.is_ascii_punctuation()),
            ']' => matches!(next, Some('(' | '[' | ':')),
            '<' => next.is_some_and(|n| n.is_ascii_alphabetic() || matches!(n, '/' | '!' | '?')),
            '&' => {
                let name: String = chars[i + 1..].iter().take(32).take_while(|c| c.is_ascii_alphanumeric() || **c == '#').collect();
                !name.is_empty() && chars.get(i + 1 + name.len()) == Some(&';')
            }
            _ => false,
        };
        if reads {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A line whose start would read as a heading, a list, a quote or a rule, escaped.
fn line_start(line: &str) -> String {
    let after = |n: usize| line[n..].is_empty() || line[n..].starts_with(' ');
    let hashes = line.len() - line.trim_start_matches('#').len();
    let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let rule = line.len() >= 2 && line.chars().all(|c| matches!(c, '-' | '=' | '|' | ':' | ' ')) && line.contains(['-', '=']);
    if ((1..=6).contains(&hashes) && after(hashes)) || line.starts_with('>') || (line.starts_with(['-', '+']) && after(1)) || rule {
        return format!("\\{line}");
    }
    if (1..=9).contains(&digits) && line[digits..].starts_with(['.', ')']) && after(digits + 1) {
        return format!("{}\\{}", &line[..digits], &line[digits..]);
    }
    line.to_string()
}

#[cfg(test)]
mod tests;
