// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The words of an HTML page: Sioul's one way from HTML to text, wherever a
//! text is given to an agent or looked through for a code, an account or a
//! card number (`mask`, `card::Card::full_text`, `card::Card::words_start`,
//! `reading::words_of`, `reading::attached_words`; docs/mcp.md, "HTML and
//! codes").
//!
//! A line ends at each end of a block, and a blank stands at each end of a
//! cell, whether or not the page has a line break there: a page written on
//! one line reads as the same page laid out. Tags inside a line part nothing,
//! as they show: "<b>482</b><b>913</b>" is one number; but a number or a code
//! between two of them never sticks to the word beside it. A page's own
//! instructions (`<style>`, `<script>`), its title and its comments are no
//! words.
//!
//! One pass over the page, whatever it holds: what is looked for ahead and
//! not found (a comment's end, a quote's) is not looked for again.

use std::collections::BTreeMap;

/// How the tags part the words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Parting {
    /// As the page shows: a block, a cell; a tag inside a line, nothing.
    Shown,
    /// A blank at every tag.
    Every,
    /// Nothing at a tag inside a line, nor for the blanks alone between two
    /// of them, nor for a sign that shows nothing (a zero-width space, a soft hyphen).
    Glued,
}

/// A page's words, as it shows them.
pub fn words(html: &str) -> String {
    read(html, Parting::Shown)
}

/// Every way the masks read a page, its words as shown first: with a blank at
/// every tag, and with none inside a line. A code or a number that one of
/// them says is in the page.
pub(crate) fn readings(html: &str) -> Vec<String> {
    let mut all = vec![words(html)];
    for parting in [Parting::Every, Parting::Glued] {
        let read = read(html, parting);
        if !all.contains(&read) {
            all.push(read);
        }
    }
    all
}

/// Whether a text has anything like a tag: "<" then a letter or "/", and ">" after it.
pub(crate) fn tagged(text: &str) -> bool {
    let bytes = text.as_bytes();
    let Some(last) = text.rfind('>') else { return false };
    bytes[..last].windows(2).any(|two| two[0] == b'<' && (two[1].is_ascii_alphabetic() || two[1] == b'/'))
}

/// Attributes that hold an address, `data-…` and a style's `url(` beside them.
const ADDRESSES: &[&str] = &["href", "src", "srcset", "action", "formaction", "data", "cite", "poster", "background", "longdesc", "ping", "manifest", "xlink:href", "content"];

/// Whether an attribute of a text's tags still holds an address, whatever way it is written (its
/// signs as entities, no scheme, relative to the page's base): any value but none, "#" or `hidden`
/// alone, what hides an address. What stands against a value's closing quote is a part of it.
pub(crate) fn leads_somewhere(html: &str, hidden: &str) -> bool {
    let bytes = html.as_bytes();
    let mut ahead = Ahead::default();
    let mut at = 0;
    while let Some(next) = bytes[at..].iter().position(|b| *b == b'<').map(|n| at + n) {
        let Some(end) = markup_end(html, next, &mut ahead) else {
            at = next + 1;
            continue;
        };
        at = end;
        let inside = &html[next + 1..end - 1];
        if inside.starts_with(|c: char| c.is_ascii_alphabetic()) && an_address_left(inside, hidden) {
            return true;
        }
    }
    false
}

/// `leads_somewhere`, of one tag ("a href=…").
fn an_address_left(tag: &str, hidden: &str) -> bool {
    let parts = |c: char| c.is_whitespace() || c == '/';
    let mut rest = tag.trim_start_matches(|c: char| !parts(c));
    loop {
        rest = rest.trim_start_matches(parts);
        if rest.is_empty() {
            return false;
        }
        let name_end = rest.find(|c: char| c == '=' || parts(c)).unwrap_or(rest.len()).max(rest.chars().next().map_or(1, char::len_utf8));
        let name = rest[..name_end].to_ascii_lowercase();
        rest = rest[name_end..].trim_start();
        let Some(value) = rest.strip_prefix('=').map(str::trim_start) else { continue };
        let value_end = match value.chars().next() {
            Some(quote @ ('"' | '\'')) => value[1..].find(quote).map_or(value.len(), |n| n + 2),
            _ if value.starts_with(hidden) => hidden.len(),
            _ => value.find(char::is_whitespace).unwrap_or(value.len()),
        };
        let (said, after) = value.split_at(value_end);
        rest = after;
        let said = said.trim_matches(['"', '\'']).trim();
        let holds = match name.as_str() {
            "style" => said.to_ascii_lowercase().replace(hidden, "").contains("url(") && !said.contains(&format!("url({hidden})")),
            name => (ADDRESSES.contains(&name) || name.starts_with("data-")) && (!matches!(said, "" | "#") && said != hidden || (said == hidden && after.starts_with(|c: char| !parts(c)))),
        };
        if holds {
            return true;
        }
    }
}

/// Tags that start and end a line.
const BLOCKS: &[&str] = &[
    "address", "article", "aside", "blockquote", "body", "caption", "center", "dd", "details", "dialog", "div", "dl", "dt", "fieldset", "figcaption", "figure", "footer", "form", "h1", "h2", "h3", "h4", "h5", "h6",
    "head", "header", "hr", "html", "legend", "li", "main", "menu", "nav", "ol", "p", "pre", "section", "summary", "table", "tbody", "tfoot", "thead", "title", "tr", "ul",
];

/// Tags whose words stand apart on their line.
const CELLS: &[&str] = &["td", "th", "option", "button", "input", "select", "textarea"];

/// Elements whose content shows no words, up to their closing tag.
const SILENT: &[&str] = &["style", "script", "template", "title"];

/// The longest entity read ("&CounterClockwiseContourIntegral;").
const ENTITY: usize = 34;

fn read(html: &str, parting: Parting) -> String {
    let bytes = html.as_bytes();
    let mut out = Out { text: String::with_capacity(html.len() / 2), blank: false, tag: false, parting };
    let mut ahead = Ahead::default();
    // The elements inside a line that a style lays out as a block or a cell, still open, by name.
    let mut laid: BTreeMap<String, usize> = BTreeMap::new();
    let mut at = 0;
    while at < bytes.len() {
        let next = bytes[at..].iter().position(|b| *b == b'<').map_or(bytes.len(), |n| at + n);
        out.words(&html[at..next]);
        if next == bytes.len() {
            break;
        }
        let Some(end) = markup_end(html, next, &mut ahead) else {
            out.words("<");
            at = next + 1;
            continue;
        };
        at = end;
        let inside = &html[next + 1..end - 1];
        let closing = inside.starts_with('/');
        let inside = inside.trim_start_matches('/');
        let named = inside.bytes().take_while(|b| b.is_ascii_alphanumeric()).count();
        // A comment, a declaration: no tag, nothing parted.
        if named == 0 {
            continue;
        }
        let name = inside[..named].to_ascii_lowercase();
        if name == "br" {
            out.line();
        } else if closing && name == "p" {
            out.line();
        } else if BLOCKS.contains(&name.as_str()) {
            out.block();
        } else if CELLS.contains(&name.as_str()) {
            out.cell();
        } else if closing && let Some(open) = laid.get_mut(&name).filter(|n| **n > 0) {
            *open -= 1;
            out.cell();
        } else if !closing && laid_out(&inside[named..]) {
            *laid.entry(name.clone()).or_default() += 1;
            out.cell();
        } else {
            out.inline(matches!(name.as_str(), "sup" | "sub" | "wbr"));
        }
        // The page's title is no word of what it shows; the masks read it all the same.
        if !closing
            && let Some(silent) = SILENT.iter().position(|s| *s == name)
            && !(name == "title" && parting != Parting::Shown)
            && let Some(past) = ahead.closing(bytes, at, silent)
        {
            at = past;
        }
    }
    out.text
}

/// Whether an element's attributes lay it out as a block or a cell ("display: block").
fn laid_out(attributes: &str) -> bool {
    let lower = attributes.to_ascii_lowercase();
    lower.split("display").skip(1).any(|rest| {
        let value = rest.trim_start().strip_prefix(':').map(str::trim_start).unwrap_or("");
        ["block", "inline-block", "table", "inline-table", "flex", "inline-flex", "grid", "inline-grid", "list-item"].iter().any(|v| value.starts_with(v))
    })
}

/// The words read so far.
struct Out {
    text: String,
    /// A blank is due before the next word.
    blank: bool,
    /// The last thing read was a tag inside a line.
    tag: bool,
    parting: Parting,
}

impl Out {
    fn words(&mut self, raw: &str) {
        if raw.is_empty() {
            return;
        }
        let blank_alone = raw.bytes().all(|b| b.is_ascii_whitespace());
        if blank_alone && self.tag && self.parting == Parting::Glued {
            return;
        }
        let mut first = true;
        let mut at = 0;
        let bytes = raw.as_bytes();
        while at < bytes.len() {
            if bytes[at].is_ascii_whitespace() {
                self.blank = true;
                at += 1;
                first = false;
                continue;
            }
            // One word, its entities read.
            let end = bytes[at..].iter().position(u8::is_ascii_whitespace).map_or(bytes.len(), |n| at + n);
            let mut word = decoded(&raw[at..end]);
            if self.parting == Parting::Glued {
                word.retain(|c| !matches!(c, '\u{ad}' | '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}'));
            }
            if first && self.tag && self.parting == Parting::Shown && !self.blank && stands_apart(&self.text, &word) {
                self.blank = true;
            }
            if !word.is_empty() {
                if self.blank && !self.text.is_empty() && !self.text.ends_with('\n') {
                    self.text.push(' ');
                }
                self.blank = false;
                self.text.push_str(&word);
            }
            first = false;
            at = end;
        }
        self.tag = false;
    }

    fn line(&mut self) {
        // Nothing before the first word.
        if self.text.is_empty() {
            return;
        }
        self.text.push('\n');
        (self.blank, self.tag) = (false, false);
    }

    fn block(&mut self) {
        if !self.text.is_empty() && !self.text.ends_with('\n') {
            self.text.push('\n');
        }
        (self.blank, self.tag) = (false, false);
    }

    fn cell(&mut self) {
        (self.blank, self.tag) = (true, false);
    }

    /// A tag inside a line. `joined`: one that always joins what it stands between (`<sup>`).
    fn inline(&mut self, joined: bool) {
        self.blank |= self.parting == Parting::Every;
        self.tag = !joined;
    }
}

/// Whether what follows a tag inside a line stands apart from what is before
/// it: a number after a word ("is", "482913"), a code after a word or a word
/// after a code, which no page shows stuck together. Two pieces of a number
/// or of a code stay together.
fn stands_apart(before: &str, after: &str) -> bool {
    let Some(last) = before.chars().next_back() else { return false };
    let run: String = after.chars().take_while(|c| c.is_alphanumeric()).take(24).collect();
    let small = run.chars().any(char::is_lowercase);
    let coded = |run: &str| (3..=10).contains(&run.len()) && run.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()) && run.bytes().any(|b| b.is_ascii_digit());
    if last.is_lowercase() {
        return run.starts_with(|c: char| c.is_ascii_digit()) || coded(&run);
    }
    let code: String = before.chars().rev().take(11).take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit()).collect();
    small && coded(&code)
}

/// A word with its entities read ("&eacute;", "&#52;").
fn decoded(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    let mut rest = word;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.bytes().take(ENTITY).position(|b| b == b';');
        let Some(end) = end else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let known = out.len();
        mail_parser::decoders::html::add_html_token(&mut out, &rest.as_bytes()[..=end], false);
        if out[known..] == rest[..=end] {
            // No entity: its "&" as written, what follows read on.
            out.truncate(known);
            out.push('&');
            rest = &rest[1..];
        } else {
            rest = &rest[end + 1..];
        }
    }
    out.push_str(rest);
    out
}

/// What was looked for ahead and is nowhere further on.
#[derive(Default)]
struct Ahead {
    no_end: bool,
    no_comment_end: bool,
    no_double: bool,
    no_single: bool,
    no_closing: [bool; 4],
}

impl Ahead {
    /// Where the closing tag of a silent element starts, from `at`; none when it never closes.
    fn closing(&mut self, bytes: &[u8], at: usize, silent: usize) -> Option<usize> {
        if self.no_closing[silent] {
            return None;
        }
        let name = SILENT[silent].as_bytes();
        let mut from = at;
        while let Some(n) = bytes[from..].iter().position(|b| *b == b'<') {
            let tag = from + n;
            if bytes.get(tag + 1) == Some(&b'/')
                && bytes.get(tag + 2..tag + 2 + name.len()).is_some_and(|b| b.eq_ignore_ascii_case(name))
                && bytes.get(tag + 2 + name.len()).is_none_or(|b| !b.is_ascii_alphanumeric())
            {
                return Some(tag);
            }
            from = tag + 1;
        }
        self.no_closing[silent] = true;
        None
    }
}

/// Past the ">" of the markup that starts at `at` (a "<"): a tag, a comment, a
/// declaration; none when it is a sign of the text ("a < b", "<3").
fn markup_end(html: &str, at: usize, ahead: &mut Ahead) -> Option<usize> {
    let bytes = html.as_bytes();
    let next = *bytes.get(at + 1)?;
    if ahead.no_end || !(next.is_ascii_alphabetic() || matches!(next, b'/' | b'!' | b'?')) {
        return None;
    }
    if bytes[at..].starts_with(b"<!--") {
        if ahead.no_comment_end {
            return None;
        }
        // "<!-->" is a comment too.
        let mut from = at + 2;
        while let Some(n) = bytes[from..].windows(2).position(|two| two == b"--") {
            let dashes = from + n;
            if bytes.get(dashes + 2) == Some(&b'>') {
                return Some(dashes + 3);
            }
            if bytes[dashes..].starts_with(b"--!>") {
                return Some(dashes + 4);
            }
            from = dashes + 1;
        }
        ahead.no_comment_end = true;
        return None;
    }
    let mut end = at + 1;
    let mut value = false;
    while end < bytes.len() {
        match bytes[end] {
            b'>' => return Some(end + 1),
            quote @ (b'"' | b'\'') if value => {
                let none = if quote == b'"' { &mut ahead.no_double } else { &mut ahead.no_single };
                if !*none {
                    match bytes[end + 1..].iter().position(|b| *b == quote) {
                        Some(n) => end += n + 1,
                        None => *none = true,
                    }
                }
                value = false;
            }
            b'=' => value = true,
            b if !b.is_ascii_whitespace() => value = false,
            _ => {}
        }
        end += 1;
    }
    // A quote that swallowed the last ">": the tag ends at its first ">", and no quote is trusted after it.
    (ahead.no_double, ahead.no_single) = (true, true);
    let first = bytes[at..].iter().position(|b| *b == b'>').map(|n| at + n + 1);
    ahead.no_end = first.is_none();
    first
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page on one line reads as the same page laid out: a line at each block, a blank at each
    /// cell, whatever is before and after; tags inside a line part nothing they show together.
    #[test]
    fn a_block_ends_a_line_and_a_cell_stands_apart() {
        for (html, read) in [
            ("<div>Your code is</div><div><b>482</b><b>913</b></div><div>It expires</div>", "Your code is\n482913\nIt expires\n"),
            ("<table><tr><td>Your code is</td><td>482913</td><td>It expires</td></tr></table>", "Your code is 482913 It expires\n"),
            ("<ul><li>One</li><li>Two</li></ul>", "One\nTwo\n"),
            ("<p>One</p>\n<p>Two <i>t</i>hree</p>", "One\nTwo three\n"),
            ("One<br>Two<br/>Three", "One\nTwo\nThree"),
            ("is<b>482913</b><i>It</i> expires", "is 482913 It expires"),
            ("is<b>F7G2K</b>It", "is F7G2K It"),
            ("The 1<sup>st</sup>, 2<b>nd</b>, H<sub>2</sub>O, x<sup>2</sup>", "The 1st, 2nd, H2O, x2"),
            ("Sio<b>ul</b>, FR<b>76</b>", "Sioul, FR76"),
            ("is<span style=\"color:red; display : block\">482</span>913", "is 482 913"),
            ("caf&eacute;&nbsp;&#52;&#x38; &amp; R&D &unknown; a&b;", "café\u{a0}48 & R&D &unknown; a&b;"),
            ("<!DOCTYPE html><html><head><title>T</title><style>b > i {}</style></head><body>One<script>if (a<b) {}</script></body></html>", "One\n"),
            ("48<!-- a <b> -->29<!--><i>1</i>", "48291"),
            ("a < b, 1<2 and <3 > 2", "a < b, 1<2 and <3 > 2"),
            ("<a title='a > b' href=\"x>y\">One</a>", "One"),
            ("One <b title=\"never closed>two</b> three", "One two three"),
            ("One <!-- never closed <b>two</b>", "One <!-- never closed two"),
            ("<style>never closed <b>two</b>", "never closed two"),
            ("One <b", "One <b"),
            ("", ""),
        ] {
            assert_eq!(words(html), read, "{html}");
        }
        assert_eq!(read("<b>F7G</b> <b>2K</b>\u{200b}<i>Q</i>", Parting::Glued), "F7G2KQ");
        assert_eq!(read("is<b>48</b><b>29</b>", Parting::Every), "is 48 29");
        assert!(tagged("a <b>c") && tagged("a</b>") && !tagged("a < b > c") && !tagged("a <b"));
    }

    /// One pass, whatever the page: ten times the page, about ten times the time, never a
    /// hundred, for each thing looked for ahead that never comes.
    #[test]
    fn a_hostile_page_costs_no_more_than_its_length() {
        for piece in ["<!--", "<b title=\"", "<b title='", "<", "<b ", "<style>", "<script><!--", "&", "&#", "<title><b c=\"'", "</", "<span style=display:block>", "--", "<!-- --", "<b =\">\"", "<b ='>'"] {
            let page = piece.repeat(500_000 / piece.len());
            let began = std::time::Instant::now();
            assert!(!readings(&page).is_empty());
            assert!(began.elapsed() < std::time::Duration::from_secs(20), "{piece}: {:?}", began.elapsed());
        }
    }
}
