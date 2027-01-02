// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What is never handed to an AI as it is (docs/ai.md, "Masking"): the
//! one-time code, password or sign-in link a message carries, IBANs, payment
//! card numbers and French social security numbers (NIR). Each number is
//! checked by its own rule (ISO 13616's mod 97, Luhn's, the NIR's key), so an
//! order number or a phone number stays as written. The window shows them all.
//!
//! One mask for every AI Sioul hands mail to: the agents of `sioul mcp`
//! (sioul-cli's `mcp::mask`, which uses this module) and the AI shield's
//! reading of a protected address (`shield::ai_prompt`): the shield needs a
//! message's tone, not its numbers (decided 26 November 2026).
//!
//! For the agents, each of the two parts is a protection of Settings ▸ AI
//! agents (`agents::Protection`, the owner's plan of 14 December 2026),
//! masked by default, which the person may open: one-time codes and
//! passwords (`Mask::codes`); account, card and social security numbers and
//! sign-in links (`Mask::numbers`). `message_as`, `text_as` and `json_as`
//! mask what the person keeps masked; `message`, `text` and `json` mask
//! everything, for every other AI and wherever the person's choice is not known.

use crate::codes::{self, CodeKind};
use crate::words::Words;
use serde_json::Value;

/// IBANs, card numbers and social security numbers hidden: the core's own,
/// which rules use too for what they copy from a message.
use crate::masking::{NIR, card_at, gap, iban_at, nir_at};

pub const CODE: &str = "[code hidden]";
const LINK: &str = "[link hidden]";
const PASSWORD: &str = "[This message gives a password: its words stay in Sioul's window.]";

/// The masks' own marks, as an agent may give them back: a text holding one
/// is what the agent was shown, not what the person wrote.
const MARKS: &[&str] = &[CODE, LINK, NIR, "[This message gives a password", "[IBAN …", "[card …"];

/// The first of the masks' marks a text holds, if any.
pub fn mark_in(text: &str) -> Option<&'static str> {
    MARKS.iter().copied().find(|mark| text.contains(mark))
}

/// What is masked for an AI, part by part (Settings ▸ AI agents,
/// `agents::Access::mask`): `codes`, the one-time codes and passwords a
/// message carries; `numbers`, IBANs, card and social security numbers, a
/// bank account's number in its name, and the links that sign in, reset or
/// confirm. True is masked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mask {
    pub codes: bool,
    pub numbers: bool,
}

impl Mask {
    /// Everything masked: every AI but the person's agents, and wherever their choice is not known.
    pub const ALL: Mask = Mask { codes: true, numbers: true };
    /// Nothing masked: both protections opened.
    pub const NONE: Mask = Mask { codes: false, numbers: false };
}

/// A message's subject and text as an agent gets them, when it carries a
/// short-lived secret (`codes::detect_text`): every code hidden wherever it is
/// written, spaced or not; every link hidden, as good as the code (a reset,
/// a sign-in link, an address to confirm); a password's message kept whole
/// from the agent, as where the password sits is not known. Then the numbers
/// `text` hides. `words`: what the codes detector looks for, as the
/// configuration makes it (`Words::of`), so that a code it finds in the
/// window is hidden from the agent too. The subject is the one the window
/// shows, without the tags a filter on the way wrote before it
/// (`subject::shown`): every subject an agent reads comes through here.
pub fn message(words: &Words, subject: &str, body: &str) -> (String, String) {
    message_as(words, subject, body, Mask::ALL)
}

/// `message`, masking only what `mask` keeps (Settings ▸ AI agents): with
/// the codes open, no code is looked for and a password's message is given
/// as written; with the numbers open, no number is hidden, nor a link, even
/// in a message that carries a code (the code itself is hidden there all the
/// same, inside a link too, while the codes stay masked).
pub fn message_as(words: &Words, subject: &str, body: &str, mask: Mask) -> (String, String) {
    let (shown, text) = message_plain(words, subject, body, mask);
    let text = marks_hide_nothing(words, &shown, body, text, mask);
    (shown, text)
}

/// `message_as`, its text read as it is written, whatever tags or marks it holds.
fn message_plain(words: &Words, subject: &str, body: &str, mask: Mask) -> (String, String) {
    let subject = crate::subject::shown(words, subject);
    if !mask.codes {
        return (text_as(subject, mask), text_as(body, mask));
    }
    let found = secrets(words, subject, body);
    if found.kinds.is_empty() {
        return (text_as(subject, mask), text_as(body, mask));
    }
    // An IBAN, a card or a social security number is a number, never a code (its groups of four
    // digits look like codes beside "security code"): left to the numbers' own switch.
    let hide = |text: &str| {
        outside_numbers(text, |part| {
            // Links first: a code inside one goes with it.
            let part = if mask.numbers { hide_links(part) } else { part.to_string() };
            found.codes.hide(&part)
        })
    };
    if found.kinds.contains(&CodeKind::Password) {
        let own = secrets(words, subject, "").kinds.contains(&CodeKind::Password);
        return (if own { PASSWORD.to_string() } else { text_as(&hide(subject), mask) }, PASSWORD.to_string());
    }
    (text_as(&hide(subject), mask), text_as(&hide(body), mask))
}

/// The stretches of a text that are numbers with a check of their own (an
/// IBAN by its mod 97, a social security number by its key, a card number by
/// Luhn's), as `text` finds them, each from its first character to past its
/// last: never codes, whatever a phrase near them says. A link is passed
/// over whole: what it holds goes with it.
fn number_spans(chars: &[char]) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if let Some(end) = link_end(chars, i) {
            i = end;
            continue;
        }
        let starts_word = i == 0 || !chars[i - 1].is_alphanumeric();
        if starts_word && let Some((end, _)) = iban_at(chars, i).or_else(|| nir_at(chars, i)).or_else(|| card_at(chars, i)) {
            spans.push((i, end));
            i = end;
            continue;
        }
        i += 1;
    }
    spans
}

/// `hide` applied to the stretches of a text between its numbers
/// (`number_spans`), the numbers kept as written for `text_as`.
fn outside_numbers(text: &str, hide: impl Fn(&str) -> String) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for (start, end) in number_spans(&chars) {
        out.push_str(&hide(&chars[from..start].iter().collect::<String>()));
        out.extend(&chars[start..end]);
        from = end;
    }
    out.push_str(&hide(&chars[from..].iter().collect::<String>()));
    out
}

/// The secrets one message carries, looked for once in its subject and all
/// its texts (its text, its HTML version, its headers' values, an
/// attachment's text, a draft beside the message it answers), so that each
/// of them is masked alike (`Carried::hide`): a code one of them says is
/// hidden in all, wherever it is written, even where that text alone would
/// not tell it. A text with tags has its own way (`Carried::html_as`).
pub struct Carried(Secrets, Words, String);

/// What a message's `subject` and `texts` carry, as `message` reads its text.
pub fn carried(words: &Words, subject: &str, texts: &[&str]) -> Carried {
    Carried(secrets(words, subject, &texts.join("\n")), words.clone(), subject.to_string())
}

impl Carried {
    /// One of the message's texts as an agent gets it: its links and codes
    /// hidden when the message carries a secret, all of it kept back for a
    /// password's message (where the password sits is not known), as
    /// `message` hides its text; then the numbers `text` hides.
    pub fn hide(&self, other: &str) -> String {
        self.hide_as(other, Mask::ALL)
    }

    /// `hide`, masking only what `mask` keeps (Settings ▸ AI agents), as
    /// `message_as` masks a message's text: with the codes open, no code
    /// is hidden and a password's message is given; with the numbers open,
    /// no number nor link. A number with a check of its own is never a code
    /// (`outside_numbers`).
    /// A code or a number cut by tags or by Markdown's marks ("**482****913**",
    /// a page quoted in a draft) is hidden too (`marks_hide_nothing`).
    pub fn hide_as(&self, other: &str, mask: Mask) -> String {
        let hidden = self.hide_plain(other, mask);
        marks_hide_nothing(&self.1, &message_plain(&self.1, &self.2, "", mask).0, other, hidden, mask)
    }

    /// `hide_as`, the text read as it is written, whatever tags or marks it holds.
    fn hide_plain(&self, other: &str, mask: Mask) -> String {
        if !mask.codes || self.0.kinds.is_empty() {
            return text_as(other, mask);
        }
        if self.0.kinds.contains(&CodeKind::Password) {
            return PASSWORD.to_string();
        }
        let hidden = outside_numbers(other, |part| {
            let part = if mask.numbers { hide_links(part) } else { part.to_string() };
            self.0.codes.hide(&part)
        });
        text_as(&hidden, mask)
    }
}

impl Carried {
    /// The message's HTML version, or an attachment written with tags, as an agent gets it. None
    /// while the codes are kept and the message carries any secret: tags cut a code in ways no
    /// search finds ("<td>4</td><td>8</td>…"); none either when a number is still read once the
    /// tags are out. Its words are read each way its tags may part them (`htmlwords::readings`).
    pub fn html_as(&self, html: &str, mask: Mask) -> Option<String> {
        if mask.codes && !self.0.kinds.is_empty() {
            return None;
        }
        // As they stand, and with the digits of neighbouring cells joined (« 4 », « 8 », « 2 »…):
        // a code its text does not say may be there alone.
        if mask.codes && crate::htmlwords::readings(html).iter().any(|read| any_secret(&self.1, &self.2, read) || any_secret(&self.1, &self.2, &digits_joined(read))) {
            return None;
        }
        let hidden = self.hide_plain(html, mask);
        if !mask.numbers {
            return Some(hidden);
        }
        (!crate::htmlwords::readings(&hidden).iter().any(|read| shows_a_number(read))).then_some(hidden)
    }
}

/// Whether a page's words show a number or a link the masks hide, the numbers
/// its tags cut in pieces too, but in its tables of figures, whose rows and
/// columns make a card's number by chance; its links are looked at whole, first.
fn shows_a_number(read: &str) -> bool {
    text(read) != read || {
        let plain = read.lines().map(without_links).collect::<Vec<_>>().join("\n");
        let pieces = without_tables(&plain);
        [digits_joined(&pieces), singles_joined(&pieces), pieces.split_whitespace().collect(), plain].iter().any(|text| holds_a_number(text))
    }
}

/// A text's lines, less those of its tables of figures: two lines or more of
/// three numbers of two digits or more, one below the other, or five lines or
/// more of one such number alone, unless together they are one card's.
fn without_tables(text: &str) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let figures = |line: &str| line.split_whitespace().filter(|w| w.len() >= 2 && w.bytes().all(|b| b.is_ascii_digit())).count();
    let kind = |line: &str| match figures(line) {
        3.. => 3,
        1 if line.split_whitespace().nth(1).is_none() => 1,
        _ => 0,
    };
    let mut kept = Vec::new();
    for block in lines.chunk_by(|a, b| kind(a) == kind(b)) {
        let table = match kind(block[0]) {
            3 => block.len() >= 2,
            1 => block.len() >= 5 && !(block.len() <= 9 && holds_a_number(&block.iter().map(|l| l.trim()).collect::<String>())),
            _ => false,
        };
        if !table {
            kept.extend_from_slice(block);
        }
    }
    kept.join("\n")
}

/// A text's words on one line, its links left out.
fn without_links(text: &str) -> String {
    text.split_whitespace().filter(|w| !w.contains("://") && !w.starts_with("www.")).collect::<Vec<_>>().join(" ")
}

/// A text with HTML tags or Markdown's marks in it, masked (`hidden`), as an
/// agent gets it: as it is, unless a code or a number is still read once the
/// tags or the marks are out ("<b>482</b><b>913</b>", "**482****913**"). Its
/// words alone are given then, masked: they always hold one of the masks'
/// marks, so that they are never written back (`mark_in`). When its words say
/// a phrase alone (an address to confirm, a reset, a sign-in link), with no
/// link, it is given as it is, its tags' own links hidden: the phrase is no
/// secret. Where a tag still holds an address the masks could not hide whole
/// (`htmlwords::leads_somewhere`), a tag cutting the phrase or not, its words
/// alone are given. `subject`, masked already; `raw`, the text before any mask.
fn marks_hide_nothing(words: &Words, subject: &str, raw: &str, hidden: String, mask: Mask) -> String {
    if mask == Mask::NONE || hidden == PASSWORD {
        return hidden;
    }
    let masked = |read: &str| {
        let text = message_plain(words, subject, read, mask).1;
        if mark_in(&text).is_some() && !shows_through(words, subject, &text, &[CodeKind::Password, CodeKind::PasswordReset, CodeKind::SignInLink, CodeKind::Confirmation], mask) { text } else { CODE.to_string() }
    };
    if crate::htmlwords::tagged(&hidden) {
        // What the text says as it is written is hidden already, or open to agents.
        let known = secrets(words, subject, raw).kinds;
        const LINKED: [CodeKind; 3] = [CodeKind::PasswordReset, CodeKind::SignInLink, CodeKind::Confirmation];
        // The words alone, the link said hidden where none of them says it.
        let alone = || {
            let text = message_plain(words, subject, &crate::htmlwords::words(raw), mask).1;
            masked(&if mark_in(&text).is_some() { text } else { format!("{text} {LINK}") })
        };
        let leads = |text: &str| mask.numbers && crate::htmlwords::leads_somewhere(text, LINK);
        let shows = |text: &str, known: &[CodeKind]| crate::htmlwords::readings(text).iter().any(|read| shows_through(words, subject, read, known, mask));
        if shows(&hidden, &known) {
            // Its links as its words show them: one that a tag cuts is hidden whole, or the words alone are given.
            let shown: Vec<String> = crate::htmlwords::readings(&hidden).iter().map(|read| hide_links(read)).collect();
            let unlinked = if mask.numbers { hide_links(&hidden) } else { hidden };
            let whole = crate::htmlwords::readings(&unlinked) == shown;
            // What a phrase about a link says is hidden with the links; a password's never is.
            let linked: Vec<CodeKind> = known.into_iter().chain(LINKED).collect();
            if !shows(&unlinked, &linked) && (!mask.numbers || whole) {
                return if leads(&unlinked) { alone() } else { unlinked };
            }
            return masked(&crate::htmlwords::words(raw));
        }
        if mask.codes && known.iter().any(|kind| LINKED.contains(kind)) && leads(&hidden) {
            return alone();
        }
    }
    if hidden.contains(['*', '_', '~', '`', '\\', '|']) {
        let plain = unmarked(&hidden).lines().map(without_links).collect::<Vec<_>>().join("\n");
        if (mask.codes && !codes_in(words, &squeezed(&seen(&without_numbers(&format!("{subject}\n{plain}")))), true).is_empty()) || (mask.numbers && holds_a_number(&plain)) {
            return masked(&unmarked(raw));
        }
    }
    hidden
}

/// Whether a text's words say a code, a kind of secret not `known` already, or
/// a number (`shows_a_number`), its neighbouring digits joined too.
fn shows_through(words: &Words, subject: &str, read: &str, known: &[CodeKind], mask: Mask) -> bool {
    let secret = |read: &str| {
        let found = secrets(words, subject, read);
        !found.codes.is_empty() || found.kinds.iter().any(|k| *k != CodeKind::Code && !known.contains(k) && (*k == CodeKind::Password || mask.numbers))
    };
    (mask.codes && (secret(read) || secret(&digits_joined(read)))) || (mask.numbers && shows_a_number(read))
}

/// A text without Markdown's marks, the cells of its tables a blank apart.
fn unmarked(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '*' | '_' | '~' | '`' | '\\' => {}
            ' ' | '|' => {
                if !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            c => out.push(c),
        }
    }
    out
}

/// A text with its single capitals and figures joined where four or more
/// stand a blank apart ("F R 7 6 3 0…"): a number set one character a cell.
fn singles_joined(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if let Some((end, run)) = singles_at(&chars, i, 34) {
            out.extend(run);
            i = end;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// Four or more single capitals and figures from `start`, one sign apart
/// (`apart`), a figure among them, words of their own: where they end, and
/// they alone ("F 7 G 2 K"). More than `most` of them: none.
fn singles_at(chars: &[char], start: usize, most: usize) -> Option<(usize, Vec<char>)> {
    let single = |at: usize| chars.get(at).is_some_and(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) && !chars.get(at + 1).is_some_and(|c| c.is_alphanumeric());
    if !single(start) || (start > 0 && chars[start - 1].is_alphanumeric()) {
        return None;
    }
    let (mut at, mut run) = (start, vec![chars[start]]);
    while chars.get(at + 1).is_some_and(|c| apart(*c)) && single(at + 2) {
        if run.len() == most {
            return None;
        }
        at += 2;
        run.push(chars[at]);
    }
    (run.len() >= 4 && run.iter().any(char::is_ascii_digit)).then_some((at + 1, run))
}

/// A text whose digits stand side by side, whatever blank was between them.
fn digits_joined(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut blank = String::new();
    for c in text.chars() {
        if c.is_whitespace() {
            blank.push(c);
            continue;
        }
        if !(c.is_ascii_digit() && out.ends_with(|b: char| b.is_ascii_digit())) {
            out.push_str(&blank);
        }
        blank.clear();
        out.push(c);
    }
    out
}

/// Whether a text says an IBAN, a card's or a social security's number.
fn holds_a_number(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    (0..chars.len()).any(|i| (i == 0 || !chars[i - 1].is_alphanumeric()) && (iban_at(&chars, i).is_some() || nir_at(&chars, i).is_some() || card_at(&chars, i).is_some()))
}

/// Another text of a message as an agent gets it (its HTML version, a
/// header's value, an attachment's text), masked with what its subject,
/// its text and this one carry (`Carried::hide`).
pub fn alongside(words: &Words, subject: &str, body: &str, other: &str) -> String {
    carried(words, subject, &[body, other]).hide(other)
}

/// `alongside`, masking only what `mask` keeps (Settings ▸ AI agents).
pub fn alongside_as(words: &Words, subject: &str, body: &str, other: &str, mask: Mask) -> String {
    carried(words, subject, &[body, other]).hide_as(other, mask)
}

/// What a message carries: the kinds of secret, and the codes themselves.
#[derive(Default)]
struct Secrets {
    kinds: Vec<CodeKind>,
    codes: Codes,
}

/// Codes to hide, looked for together: one pass over a text, however many they are.
#[derive(Default)]
struct Codes {
    /// Each by its letters and figures alone.
    known: std::collections::HashSet<String>,
    longest: usize,
}

impl Codes {
    fn is_empty(&self) -> bool {
        self.known.is_empty()
    }

    fn holds(&self, code: &str) -> bool {
        self.known.contains(&bare(code))
    }

    /// `code`, and for one printed with letters before it ("G-482913") its digits alone too.
    fn add(&mut self, code: &str) {
        let digits = code.split_once('-').map(|(_, d)| d).filter(|d| d.len() >= 4 && d.chars().all(|c| c.is_ascii_digit()));
        for one in [Some(code), digits].into_iter().flatten() {
            let one = bare(one);
            if !one.is_empty() {
                self.longest = self.longest.max(one.chars().count());
                self.known.insert(one);
            }
        }
    }

    /// Every place one of them is written, its characters next to each other or
    /// apart ("482 913", "482-913", "4 8 2 9 1 3"; any run of blanks and of
    /// signs that show nothing: `masking::gap`), as a word of its own, hidden.
    fn hide(&self, text: &str) -> String {
        if self.is_empty() {
            return text.to_string();
        }
        let chars: Vec<char> = text.chars().collect();
        // Where the longest of them written from `start` ends, if one is.
        let ends_at = |start: usize| -> Option<usize> {
            let (mut at, mut read, mut end) = (start, String::new(), None);
            for _ in 0..self.longest {
                if !read.is_empty() {
                    at = gap(&chars, at, &['-', '.']).end;
                }
                let Some(c) = chars.get(at).filter(|c| c.is_alphanumeric()) else { break };
                read.push(*c);
                at += 1;
                let whole = chars.get(at).is_none_or(|c| !c.is_alphanumeric());
                if whole && self.known.contains(&read) {
                    end = Some(at);
                }
            }
            end
        };
        let mut out = String::with_capacity(text.len());
        let mut i = 0;
        while i < chars.len() {
            if (i == 0 || !chars[i - 1].is_alphanumeric()) && let Some(end) = ends_at(i) {
                out.push_str(CODE);
                i = end;
                continue;
            }
            out.push(chars[i]);
            i += 1;
        }
        out
    }
}

/// A code's letters and figures alone.
fn bare(code: &str) -> String {
    code.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Characters `codes::detect` is given at once to find a secret that is not
/// a code (it reads 6000), and how far two of these pieces overlap: more than
/// any of its phrases.
const PIECE: usize = 5000;
const OVERLAP: usize = 200;

/// Every secret of a message. `codes::detect_text` reads a text with its
/// line breaks (a label at a line's start counts: "Bring the cake\nCode:
/// 7319"), the first 6000 characters, the first phrase it knows and the code
/// beside it, and says one kind: so each number that could be a code is
/// asked about with the words around it, in a text where codes printed apart
/// ("4 8 2 9 1 3") are joined too; and the rest is read piece by piece with
/// every digit blanked, so that a password or a link further on is not
/// hidden behind a code. A piece cut inside a line never starts one (`piece_of`).
fn secrets(words: &Words, subject: &str, body: &str) -> Secrets {
    secrets_in(words, subject, body, false)
}

/// Whether a message carries any secret (`secrets`), the look ended at the first one.
fn any_secret(words: &Words, subject: &str, body: &str) -> bool {
    !secrets_in(words, subject, body, true).kinds.is_empty()
}

/// A text's characters, the digits of its numbers with a check of their own blanked: they are no codes.
fn without_numbers(text: &str) -> Vec<char> {
    let mut chars: Vec<char> = text.chars().collect();
    for (start, end) in number_spans(&chars) {
        chars[start..end].iter_mut().filter(|c| c.is_ascii_digit()).for_each(|c| *c = '_');
    }
    chars
}

fn secrets_in(words: &Words, subject: &str, body: &str, first: bool) -> Secrets {
    let chars = without_numbers(&format!("{subject}\n{body}"));
    let mut found = Secrets::default();
    let joined = squeezed(&chars);
    // As it shows, when it is written otherwise.
    let shown = Some(seen(&chars)).filter(|seen| *seen != chars).map(|seen| squeezed(&seen)).filter(|seen| *seen != joined);
    for text in [Some(&chars), Some(&joined), shown.as_ref()].into_iter().flatten() {
        for code in codes_in(words, text, first) {
            found.codes.add(&code);
        }
        if first && !found.codes.is_empty() {
            break;
        }
    }
    if !found.codes.is_empty() {
        found.kinds.push(CodeKind::Code);
        if first {
            return found;
        }
    }
    let blank: Vec<char> = chars.iter().map(|c| if c.is_ascii_digit() { '_' } else { *c }).collect();
    let mut start = 0;
    loop {
        let end = (start + PIECE).min(blank.len());
        if let Some(kind) = codes::detect_text(&words.codes, &piece_of(&blank, start, end)).map(|s| s.kind)
            && !found.kinds.contains(&kind)
        {
            found.kinds.push(kind);
        }
        if end == blank.len() || (first && !found.kinds.is_empty()) {
            break;
        }
        start = end - OVERLAP;
    }
    found
}

/// How far around a number `codes::detect` is asked about it: its phrases sit
/// up to 160 characters before a code, or 100 after it (codes.rs). A piece
/// that starts nearer is tried too, as `detect` reads only the first phrase
/// of a piece ("never share your code… your code: 482913").
const BEFORE: [usize; 4] = [250, 170, 90, 30];
const AFTER: usize = 170;
/// The places asked about together whether a phrase stands near them (`codes::names_a_code`).
const STRETCH: usize = 400;

/// A stretch of a text as `codes::detect_text` is given it: cut inside a
/// line, it starts after "… ", so that a label the cut left at its start is
/// not taken for one at a line's start ("…at 10:30, bring your Password:
/// open Settings" is none, wherever the cut falls).
fn piece_of(chars: &[char], start: usize, end: usize) -> String {
    let text: String = chars[start..end].iter().collect();
    if start > 0 && !matches!(chars[start - 1], '\n' | '\r') { format!("… {text}") } else { text }
}

/// The codes a text holds, as `codes::detect_text` reads them; the `first` alone when asked.
fn codes_in(words: &Words, chars: &[char], first: bool) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut known = Codes::default();
    // Whether a stretch of the text, with what is read around each of its places, holds a phrase
    // that hands a code over: asked once for all its numbers.
    let mut stretch = (usize::MAX, false);
    for at in (0..chars.len()).filter(|&i| could_be_code(chars, i)) {
        if stretch.0 != at / STRETCH {
            let from = at - at % STRETCH;
            let around: String = chars[from.saturating_sub(BEFORE[0])..(from + STRETCH + AFTER).min(chars.len())].iter().collect();
            stretch = (at / STRETCH, codes::names_a_code(&words.codes, &around));
        }
        if !stretch.1 {
            continue;
        }
        let end = (at + AFTER).min(chars.len());
        // No word near it (a page of figures): no phrase that makes it a code.
        if !chars[at.saturating_sub(BEFORE[0])..end].iter().any(|c| c.is_alphabetic()) {
            continue;
        }
        for before in BEFORE {
            let piece = piece_of(chars, at.saturating_sub(before), end);
            // The codes found already, hidden: the next one comes out.
            let mut piece = known.hide(&piece);
            let mut new = false;
            for _ in 0..4 {
                let Some(code) = codes::detect_text(&words.codes, &piece).and_then(|s| s.code) else { break };
                let mut one = Codes::default();
                one.add(&code);
                piece = one.hide(&piece);
                if !known.holds(&code) {
                    known.add(&code);
                    found.push(code);
                }
                if first {
                    return found;
                }
                new = true;
            }
            if new {
                break;
            }
        }
    }
    found
}

/// Whether a code could start here, as `codes::detect` takes one: four to
/// eight digits that are not a year, or three and three ("482 913"); or
/// capitals and digits as a code of letters and digits is printed ("F7G2K",
/// "AB12CD", "K7Q-2M9"), which the detector reads right after its phrase.
fn could_be_code(chars: &[char], at: usize) -> bool {
    if at > 0 && (chars[at - 1].is_alphanumeric() || chars[at - 1] == '+') {
        return false;
    }
    if mixed_at(chars, at) {
        return true;
    }
    if !chars[at].is_ascii_digit() {
        return false;
    }
    let run = chars[at..].iter().take_while(|c| c.is_ascii_digit()).count();
    let digits: String = chars[at..at + run].iter().collect();
    match run {
        3 => chars.get(at + 3).is_some_and(|c| apart(*c)) && chars.get(at + 4..at + 7).is_some_and(|w| w.iter().all(char::is_ascii_digit)),
        4 => !digits.parse::<u32>().is_ok_and(|year| (1900..=2099).contains(&year)),
        5..=8 => true,
        _ => false,
    }
}

/// A token of a letters-and-digits code's shape starts here, as the detector
/// takes one (`codes`' mixed codes): five to ten capitals, digits and single
/// hyphens, two capitals and two digits at least, a word of its own.
fn mixed_at(chars: &[char], at: usize) -> bool {
    // Longer than any such code: none, however long it goes on.
    let run = chars[at..].iter().take(24).take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || **c == '-').count();
    if chars.get(at + run).is_some_and(|c| c.is_alphanumeric()) {
        return false;
    }
    let token: String = chars[at..at + run].iter().collect::<String>().trim_end_matches('-').to_string();
    let letters = token.chars().filter(char::is_ascii_uppercase).count();
    let digits = token.chars().filter(char::is_ascii_digit).count();
    (5..=10).contains(&token.chars().count()) && letters >= 2 && digits >= 2 && !token.contains("--") && !token.starts_with('-')
}

/// What may stand between the characters of a code as it is printed: a
/// space of any width, a hyphen, a dot, or the line break or tab of a table
/// made text.
fn apart(c: char) -> bool {
    matches!(c, ' ' | '\u{a0}' | '\u{202f}' | '\u{2009}' | '\u{2007}' | '-' | '.' | '\n' | '\r' | '\t')
}

/// A text as it shows: without the signs that show nothing, each run of
/// blanks as one, a line's end when it holds one; a hyphen in a cell of its
/// own joined to the short groups it stands between ("482 - 913").
fn seen(chars: &[char]) -> Vec<char> {
    let mut out: Vec<char> = Vec::with_capacity(chars.len());
    let mut run = 0;
    for &c in chars.iter().filter(|c| !crate::text::is_invisible(**c)) {
        run = if c.is_whitespace() { run + 1 } else { 0 };
        match (run, out.last_mut()) {
            (2.., Some(last)) => *last = if matches!(*last, '\n' | '\r') || matches!(c, '\n' | '\r') { '\n' } else { ' ' },
            _ => out.push(if c.is_whitespace() && !apart(c) { ' ' } else { c }),
        }
    }
    hyphens_joined(&out)
}

/// A text whose hyphens lose the blank on each side of them, where they stand
/// between two groups of one to four capitals and figures.
fn hyphens_joined(chars: &[char]) -> Vec<char> {
    let coded = |c: &&char| c.is_ascii_uppercase() || c.is_ascii_digit();
    let group = |run: usize, next: Option<&char>| (1..=4).contains(&run) && next.is_none_or(|c| !c.is_alphanumeric());
    let mut out: Vec<char> = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        let hyphen = if chars[i] == '-' { i } else { i + 1 };
        let after = if chars.get(hyphen + 1).is_some_and(|c| c.is_whitespace()) { hyphen + 2 } else { hyphen + 1 };
        // A hyphen from here, a blank before it or not, one beside it at least.
        let spaced = chars.get(hyphen) == Some(&'-') && (hyphen == i || chars[i].is_whitespace()) && after - i > 1;
        if spaced {
            let before = out.iter().rev().take(5).take_while(coded).count();
            let next = chars[after.min(chars.len())..].iter().take(5).take_while(coded).count();
            if group(before, out.len().checked_sub(before + 1).map(|at| &out[at])) && group(next, chars.get(after + next)) {
                out.push('-');
                i = after;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// The text with short groups of digits joined when together they make four
/// to eight ("4 8 2 9 1 3", "48 29 13", "482 913"): a code printed in boxes,
/// or by a table turned into text, read as one. A longer series (a phone
/// number) stays as it is. So is a code of letters and digits printed one
/// character a cell ("F 7 G 2 K") or in groups that each hold both ("K7Q 2M9").
fn squeezed(chars: &[char]) -> Vec<char> {
    let mut out = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        if let Some((end, run)) = singles_at(chars, i, 10).filter(|(_, run)| run.iter().any(char::is_ascii_uppercase)) {
            out.extend(run);
            i = end;
            continue;
        }
        if let Some(end) = mixed_groups_at(chars, i) {
            out.extend(chars[i..end].iter().filter(|c| c.is_ascii_alphanumeric()));
            i = end;
            continue;
        }
        if !chars[i].is_ascii_digit() || (i > 0 && chars[i - 1].is_alphanumeric()) {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        // The groups from here, one separator between two.
        let (mut end, mut digits, mut groups, mut short) = (i, Vec::new(), 0, true);
        loop {
            let length = chars[end..].iter().take_while(|c| c.is_ascii_digit()).count();
            digits.extend_from_slice(&chars[end..end + length]);
            short &= length <= 3;
            groups += 1;
            end += length;
            if end + 1 < chars.len() && apart(chars[end]) && chars[end + 1].is_ascii_digit() {
                end += 1;
            } else {
                break;
            }
        }
        let alone = end == chars.len() || !chars[end].is_alphanumeric();
        if groups > 1 && short && alone && (4..=8).contains(&digits.len()) {
            out.extend(digits);
        } else {
            out.extend_from_slice(&chars[i..end]);
        }
        i = end;
    }
    out
}

/// Where two or three groups of two to four capitals and figures end, both in
/// each, one sign apart (`apart`), that together make a code's length.
fn mixed_groups_at(chars: &[char], start: usize) -> Option<usize> {
    let group = |at: usize| {
        let run = chars[at.min(chars.len())..].iter().take(5).take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit()).count();
        let both = |run: &[char]| run.iter().any(char::is_ascii_digit) && run.iter().any(char::is_ascii_uppercase);
        ((2..=4).contains(&run) && both(&chars[at..at + run]) && chars.get(at + run).is_none_or(|c| !c.is_alphanumeric())).then_some(at + run)
    };
    if start > 0 && (chars[start - 1].is_alphanumeric() || chars[start - 1] == '-') {
        return None;
    }
    let (mut end, mut groups) = (group(start)?, 1);
    while groups < 3 && chars.get(end).is_some_and(|c| apart(*c)) && let Some(next) = group(end + 1) {
        (end, groups) = (next, groups + 1);
    }
    (groups > 1 && end - start - (groups - 1) <= 10).then_some(end)
}

/// `text`, while `mask` keeps the numbers masked; as written once the
/// person opened them (Settings ▸ AI agents).
pub fn text_as(text: &str, mask: Mask) -> String {
    if mask.numbers { self::text(text) } else { text.to_string() }
}

/// `json`, while `mask` keeps the numbers masked; as it is once the person opened them.
pub fn json_as(value: Value, mask: Mask) -> Value {
    if mask.numbers { json(value) } else { value }
}

/// A text with its IBANs, card numbers and social security numbers hidden;
/// the last four characters of an IBAN or a card stay, to tell them apart.
pub fn text(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    // The last link looked at whole: where it ends, and how many written inside it were looked at too.
    let (mut outer, mut inside) = (0, 0);
    while i < chars.len() {
        let starts_word = i == 0 || !chars[i - 1].is_alphanumeric();
        if starts_word && let Some((end, hidden)) = bank_key_at(&chars, i) {
            out.push_str(&hidden);
            i = end;
            continue;
        }
        if let Some(end) = link_end(&chars, i) {
            (outer, inside) = if i < outer { (outer.max(end), inside + 1) } else { (end, 0) };
            // A link that holds link after link: no page's, the rest of it hidden unread.
            if inside > LINKS_INSIDE || carries_secret(&chars[i..end].iter().collect::<String>()) {
                out.push_str(LINK);
                i = end;
                continue;
            }
        }
        if starts_word && let Some((end, hidden)) = iban_at(&chars, i).or_else(|| nir_at(&chars, i)).or_else(|| card_at(&chars, i)) {
            out.push_str(&hidden);
            i = end;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// A bank line's or a hold's key (`bank:<account>/<id>`, `hold:<account>/<id>`,
/// alone or in a movement's address) whose account is an export's own name
/// for it: its whole number said by its last four (`bank::masked_name`), as
/// a card's name is. A declared account's key names its card instead, and
/// stays whole. Returns where the account's name ends (its `/`) and what replaces it.
fn bank_key_at(chars: &[char], start: usize) -> Option<(usize, String)> {
    let head: String = chars.get(start..start + 5)?.iter().collect();
    if head != "bank:" && head != "hold:" {
        return None;
    }
    let from = start + 5;
    let slash = chars[from..].iter().take(60).position(|c| *c == '/')? + from;
    if slash == from || chars[from..slash].iter().any(|c| matches!(c, '\n' | '\r' | '"' | '<' | '>')) {
        return None;
    }
    let account: String = chars[from..slash].iter().collect();
    let masked = crate::bank::masked_name(&account);
    (masked != account).then(|| (slash, format!("{head}{masked}")))
}

/// Every text of an answer's data masked as `text` masks it: the data says
/// no more than the lines do.
pub fn json(value: Value) -> Value {
    match value {
        Value::String(s) => Value::String(text(&s)),
        Value::Array(items) => Value::Array(items.into_iter().map(json).collect()),
        Value::Object(map) => Value::Object(map.into_iter().map(|(key, value)| (key, json(value))).collect()),
        other => other,
    }
}

/// Every web address replaced: one with a scheme ("https://", "HTTPS://",
/// an app's own "name://"), one that starts with "www.", or a host and a path
/// ("bank.example/reset/…"), as a mail turned into text writes them.
fn hide_links(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if let Some(end) = link_end(&chars, i) {
            out.push_str(LINK);
            i = end;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Where the link that starts at `i` ends, if one does: its characters up to
/// a space or a bracket, a sentence's own stop left after it.
fn link_end(chars: &[char], i: usize) -> Option<usize> {
    // With its scheme written, it starts after any sign ("link=https://…"); a bare host only after
    // one that is no part of a name.
    let starts = i == 0 || !(chars[i - 1].is_alphanumeric() || (!schemed(&chars[i..]) && matches!(chars[i - 1], '+' | '-' | '.' | '_' | '/' | '@' | '%' | '=')));
    if !starts || !link_at(&chars[i..]) {
        return None;
    }
    // A bracket ends it, unless it closes inside it ("…/(S(4f…))/login?token=…").
    let stops = |c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | '[' | ']' | '{' | '}');
    let mut end = i;
    let mut open = 0;
    while end < chars.len() && !stops(chars[end]) {
        match chars[end] {
            '(' if open == 0 && !closes(&chars[end..], stops) => break,
            '(' => open += 1,
            ')' if open == 0 => break,
            ')' => open -= 1,
            _ => {}
        }
        end += 1;
    }
    while end > i + 1 && matches!(chars[end - 1], '.' | ',' | ';' | ':' | '!' | '?') {
        end -= 1;
    }
    Some(end)
}

/// The longest link whose brackets are matched, in characters.
const MATCHED: usize = 2048;

/// Whether the "(" that starts `rest` closes before the link does, no further than `MATCHED`.
fn closes(rest: &[char], stops: impl Fn(char) -> bool) -> bool {
    let mut open = 0;
    for &c in rest.iter().take(MATCHED).take_while(|c| !stops(**c)) {
        match c {
            '(' => open += 1,
            ')' if open == 1 => return true,
            ')' => open -= 1,
            _ => {}
        }
    }
    false
}

/// How many links written inside one are looked at, one by one.
const LINKS_INSIDE: usize = 16;

/// The names of a link's parameters that hand a secret over, whatever their
/// value of eight characters or more: the key, the token, the signature, the
/// password. Compared lowercase, "_", "-" and "." aside; a name ending in
/// "token" or "key" ("access_token", "apikey") or naming an authorisation
/// ("auth", "authcode", "authorization"; never "author") counts too.
const SECRET_NAMES: &[&str] = &["key", "token", "otp", "sig", "signature", "jwt", "pwd", "pass", "password", "passwd", "secret", "oobcode"];

/// Names of a code or a password that is short by nature: any value of four characters or more ("?pin=4821").
const SHORT_NAMES: &[&str] = &["otp", "pin", "pwd", "pass", "password", "passwd", "passcode", "onetimecode"];

/// Names that end in "code" and say a place, a thing or a price, never a one-time code.
const PLAIN_CODES: &[&str] = &["postcode", "postalcode", "zipcode", "countrycode", "areacode", "langcode", "productcode", "barcode", "qrcode", "promocode", "couponcode", "discountcode", "errorcode", "statuscode"];

/// Names that hand a secret over only with an opaque value (`opaque`): "?login=jdupont" is a name, "?login=9fK2…" signs in.
const OPAQUE_NAMES: &[&str] = &["login", "signin", "session", "sessionid", "sid", "ticket", "magic", "code", "state", "nonce", "hash"];

/// Words of a path that say a link signs in, resets or confirms: with an
/// opaque value beside them (`opaque`), the link carries what signs in.
const SIGNING_PATHS: &[&str] = &[
    "authenticate", "authentication", "auth", "login", "log-in", "signin", "sign-in", "sign_in", "magic", "magic-link", "magiclink", "sso", "verify", "verification", "confirm",
    "confirmation", "activate", "activation", "reset", "reset-password", "password", "passwordless", "token", "otp", "unlock",
];

/// Whether a link carries what signs in whoever opens it, without the
/// message saying so: a password before its host ("ftp://user:pass@host");
/// a parameter named for a key, a token, a signature or a password whose
/// value is eight characters or more ("…/authenticate?key=…", "…/j/123?pwd=…"),
/// or for a session or a login whose value is opaque, in its query, after its
/// "#", or in a link it wraps ("?url=https%3A…%3Ftoken%3D…"); a path word that
/// signs in, resets or confirms beside an opaque value ("…/login/magic/9fK2…");
/// or a token in its path alone (a JWT, or an opaque value of 32 characters
/// or more). A plain page ("…/login", "…/orders/1234", "?author=jean-dupont",
/// a campaign's "?utm_campaign=2026-11-weekly-digest", a tracking link's
/// "?upn=…") is none.
fn carries_secret(link: &str) -> bool {
    let lower = link.to_ascii_lowercase();
    // A link wrapped in another, itself wrapped: read down to the innermost.
    let mut decoded = percent_decoded(&lower);
    for _ in 0..3 {
        let once_more = percent_decoded(&decoded);
        if once_more == decoded {
            break;
        }
        decoded = once_more;
    }
    // A password before the host.
    let after_scheme = |text: &str| text.split_once("://").map(|(_, rest)| rest.split(['/', '?', '#']).next().unwrap_or("").to_string());
    if after_scheme(&lower).is_some_and(|authority| authority.split_once('@').is_some_and(|(user, _)| user.contains(':'))) {
        return true;
    }
    // Every parameter, of the link and of any link it wraps.
    let mut values = Vec::new();
    for param in decoded.split(['?', '&', '#']).skip(1).map(|p| p.trim_start_matches("amp;")) {
        let Some((name, value)) = param.split_once('=') else { continue };
        let name: String = name.chars().filter(|c| !matches!(c, '_' | '-' | '.')).collect();
        let authorises = (name.starts_with("auth") && !name.starts_with("author")) || name == "authorization";
        let strong = SECRET_NAMES.contains(&name.as_str()) || name.ends_with("token") || name.ends_with("key") || authorises || name.contains("signature");
        let length = value.chars().count();
        // "?code=482913", "?verification_code=…" is what a message's one-time code is; "?code=summer" or a parcel's long number is none.
        let one_time = name.ends_with("code") && !PLAIN_CODES.contains(&name.as_str()) && (4..=8).contains(&length) && value.chars().all(|c| c.is_ascii_digit());
        if (strong && length >= 8) || (SHORT_NAMES.contains(&name.as_str()) && length >= 4) || one_time || (OPAQUE_NAMES.contains(&name.as_str()) && opaque(value)) {
            return true;
        }
        // A campaign's or a tracking link's own words are no token.
        if !name.starts_with("utm") {
            values.push(value.to_string());
        }
    }
    // The path after its host.
    let path = decoded.split(['?', '#']).next().unwrap_or("");
    let path = path.split_once("://").map_or(path, |(_, rest)| rest);
    let segments: Vec<&str> = path.split('/').skip(1).filter(|s| !s.is_empty()).collect();
    if segments.iter().any(|s| jwt(s) || (opaque(s) && s.chars().count() >= 32)) {
        return true;
    }
    let signing = segments.iter().any(|s| SIGNING_PATHS.contains(s));
    signing && segments.iter().map(|s| s.to_string()).chain(values).any(|v| opaque(&v))
}

/// A link's "%XX" read once ("%3D" is "="), so that a link it wraps is read too.
fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(byte) = text.get(i + 1..i + 3).and_then(|hex| u8::from_str_radix(hex, 16).ok())
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A value no person types: twenty characters or more of letters, digits,
/// "-", "_", "." and "%", with a run of eight or more that mixes letters and
/// digits ("9fK2a8Lm", never "2026-11-weekly-digest", whose parts are words and a date);
/// or twenty digits or more, longer than any order's or parcel's number.
fn opaque(value: &str) -> bool {
    if value.len() >= 20 && value.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    let mixed = value.split(['-', '_', '.', '%']).any(|run| run.chars().count() >= 8 && run.chars().all(|c| c.is_ascii_alphanumeric()) && run.chars().any(|c| c.is_ascii_digit()) && run.chars().any(|c| c.is_ascii_alphabetic()));
    value.chars().count() >= 20 && value.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '%' | '.')) && mixed
}

/// A JSON Web Token: three parts of base64url joined by dots, the first a JSON object's ("eyJ").
fn jwt(value: &str) -> bool {
    let parts: Vec<&str> = value.split('.').collect();
    parts.len() == 3 && parts[0].starts_with("eyj") && parts.iter().all(|p| p.len() >= 4 && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')))
}

/// The longest scheme read, in characters.
const SCHEME: usize = 64;

/// Whether a scheme starts the text: a letter, then letters, digits, "+", "-" or ".", then "://".
fn schemed(rest: &[char]) -> bool {
    let scheme = rest.iter().take(SCHEME).take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')).count();
    rest.first().is_some_and(char::is_ascii_alphabetic) && rest.get(scheme..scheme + 3) == Some(&[':', '/', '/'][..])
}

/// Whether a link starts the text.
fn link_at(rest: &[char]) -> bool {
    let lower: String = rest.iter().take(4).map(char::to_ascii_lowercase).collect();
    if lower == "www." {
        return true;
    }
    if !rest.first().is_some_and(char::is_ascii_alphanumeric) {
        return false;
    }
    if schemed(rest) {
        return true;
    }
    // A host and a path: names and dots, a top-level name of letters, then "/".
    let host: String = rest.iter().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.')).collect();
    let top = host.rsplit('.').next().unwrap_or("");
    rest.get(host.chars().count()) == Some(&'/') && host.contains('.') && top.len() >= 2 && top.chars().all(|c| c.is_ascii_alphabetic())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each protection of Settings ▸ AI agents opens its own part alone
    /// (`agents::Protection::Codes`, `agents::Protection::Numbers`): masked
    /// by default, a code, a link that signs in and an IBAN are each given
    /// once their own switch is on, and only then.
    #[test]
    fn an_iban_beside_a_code_is_a_number_never_codes() {
        // CI run 49359678508: with the numbers open and the codes masked, an IBAN's groups of four
        // digits came out as codes ("FR76 [code hidden] [code hidden] …"), beside "security code".
        let words = Words::of(&crate::config::Config::default());
        let body = "Your security code is: 482 913.\nRefunds go to FR76 3000 6000 0112 3456 7890 189.";
        let all = message(&words, "Your security code", body).1;
        assert!(all.contains("[IBAN …0189]") && all.contains(CODE) && !all.contains("482 913"), "the IBAN said by its last four, the code hidden: {all}");
        let numbers = message_as(&words, "Your security code", body, Mask { codes: true, numbers: false }).1;
        assert!(numbers.contains("FR76 3000 6000 0112 3456 7890 189") && !numbers.contains("482 913"), "the IBAN as written, the code hidden: {numbers}");
    }

    /// A short code or password in a link, a link wrapped twice, a long
    /// token of digits alone; what only looks like one stays.
    #[test]
    fn a_link_s_short_code_its_wrapped_link_and_its_long_number_are_secrets() {
        for secret in [
            "https://door.example/open?pin=4821",
            "https://shop.example/in?otp=48213",
            "https://shop.example/in?code=482913",
            "https://meet.example/j/123?pwd=abc12",
            "https://a.example/r?u=https%253A%252F%252Fb.example%252Fin%253Ftoken%253D9fK2aQ7xZ1",
            "https://shop.example/in?session=123456789012345678901234",
            "https://shop.example/confirm/12345678901234567890",
            "https://shop.example/in?verification_code=482913",
        ] {
            assert!(carries_secret(secret), "{secret}");
        }
        for plain in ["https://shop.example/sale?code=summer", "https://shop.example/near?postcode=69003", "https://post.example/track?code=6123456789012", "https://shop.example/orders/1234", "https://shop.example/p?pin=1", "https://shop.example/confirm/1234", "https://a.example/r?u=https%3A%2F%2Fb.example%2Fnews"] {
            assert!(!carries_secret(plain), "{plain}");
        }
    }

    /// A link with brackets of its own is one link, and one written after a sign starts there; the
    /// bracket around a link stays the sentence's.
    #[test]
    fn a_link_is_hidden_whole_whatever_stands_in_it_or_before_it() {
        let hidden = |text: &str| hide_links(text);
        assert_eq!(hidden("see https://portal.example/(S(lit3))/login?token=9fK2aQ7xZ1bV8cN3 now"), format!("see {LINK} now"));
        assert_eq!(hidden("(see https://a.example/x)"), format!("(see {LINK})"));
        assert_eq!(hidden("link=https://bank.example/login?token=9fK2aQ7xZ1"), format!("link={LINK}"));
        assert_eq!(hidden("https://a.example/x(open"), format!("{LINK}(open"));
        let words = Words::of(&crate::config::Config::default());
        for secret in ["https://portal.example/(S(lit3))/login?token=9fK2aQ7xZ1bV8cN3", "link=https://bank.example/login?token=9fK2aQ7xZ1"] {
            let said = message(&words, "Hello", secret).1;
            assert!(!said.contains("9fK2"), "{said}");
        }
    }

    #[test]
    fn each_protection_opens_its_own_part_alone() {
        let words = Words::of(&crate::config::Config::default());
        let body = "Your security code is: 482 913.\nIt is valid for 10 minutes, or open https://bank.example/login?token=9fK2aQ7xZ1bV8cN3 now.\nRefunds go to FR76 3000 6000 0112 3456 7890 189.";
        let all = message(&words, "Your security code", body).1;
        assert!(!all.contains("482 913") && !all.contains("482913") && !all.contains("FR76 3000") && !all.contains("token="), "{all}");
        assert_eq!(message_as(&words, "Your security code", body, Mask::ALL), message(&words, "Your security code", body), "ALL is what every other AI gets");
        let codes = message_as(&words, "Your security code", body, Mask { codes: false, numbers: true }).1;
        assert!(codes.contains("482 913") && !codes.contains("FR76 3000") && codes.contains(LINK) && !codes.contains("token="), "codes open, numbers and links masked: {codes}");
        let numbers = message_as(&words, "Your security code", body, Mask { codes: true, numbers: false }).1;
        assert!(!numbers.contains("482 913") && numbers.contains("FR76 3000") && numbers.contains("https://bank.example/login?token="), "numbers and links open, the code masked: {numbers}");
        assert_eq!(message_as(&words, "Your security code", body, Mask::NONE).1, body, "both open: as written");
        // A password's message: withheld while the codes are masked, given once they are open.
        let password = "Hello\nPassword: Lune-Rouge-58";
        assert_eq!(message(&words, "", password).1, PASSWORD);
        assert_eq!(message_as(&words, "", password, Mask { codes: false, numbers: true }).1, password);
        // Numbers alone, and data.
        assert_eq!(text_as("IBAN FR76 3000 6000 0112 3456 7890 189", Mask::ALL), "IBAN [IBAN …0189]");
        assert_eq!(text_as("IBAN FR76 3000 6000 0112 3456 7890 189", Mask { codes: true, numbers: false }), "IBAN FR76 3000 6000 0112 3456 7890 189");
        let data = serde_json::json!({ "card": "4111 1111 1111 1111" });
        assert_eq!(json_as(data.clone(), Mask::ALL)["card"], "[card …1111]");
        assert_eq!(json_as(data.clone(), Mask::NONE), data);
    }
}

// Apart from the module's other tests: a message's other texts.
#[cfg(test)]
mod carried_tests {
    use super::*;

    /// Another text of a message (its HTML, a header's value) hides the code
    /// its text says, even inside tags where it alone would not tell it, and
    /// the links beside it; a password's message is kept whole there too; an
    /// ordinary message's other text keeps its links, its numbers hidden.
    #[test]
    fn another_text_of_a_message_hides_what_its_text_says() {
        let words = Words::builtin_ref();
        let html = "<p>Your code:</p><table><tr><td><b>482913</b></td></tr></table><a href=\"https://bank.example/login?c=482913\">Sign in</a>";
        let masked = alongside(words, "Your security code", "Your security code is: 482913.", html);
        assert!(!masked.contains("482913") && masked.contains(CODE), "{masked}");
        assert!(!masked.contains("bank.example/login"), "{masked}");
        assert_eq!(alongside(words, "Your temporary password", "Your temporary password is Xy7-kd2.", "<p>Xy7-kd2</p>"), PASSWORD);
        let plain = "<a href=\"https://shop.example/order/77\">Your order</a> FR76 3000 6000 0112 3456 7890 189";
        let kept = alongside(words, "Your order", "It ships tomorrow.", plain);
        assert!(kept.contains("https://shop.example/order/77") && !kept.contains("0112 3456"), "{kept}");
    }

    /// A page is given whole or not at all: never when its tags cut a code its text does not say,
    /// nor a number; given when it only shows a link with a dated sentence after it.
    #[test]
    fn a_page_is_given_only_when_its_tags_hide_nothing() {
        let words = Words::builtin_ref();
        let long = "Open this message in a program that shows HTML to read it whole. ".repeat(5);
        let page = |subject: &str, html: &str| carried(words, subject, &[&long, html]).html_as(html, Mask::ALL);
        let cells: String = "482913".chars().map(|c| format!("<td>{c}</td>")).collect();
        assert_eq!(page("Signing in", &format!("<p>Your security code is</p><table><tr>{cells}</tr></table>")), None);
        assert_eq!(page("Signing in", "<p>Your security code is <b>482</b><b>913</b></p>"), None);
        assert_eq!(page("Your account", "<p>Pay to</p><table><tr><td>FR76</td><td>3000</td><td>6000</td><td>0112</td><td>3456</td><td>7890</td><td>189</td></tr></table>"), None);
        let news = "<p><a href=\"https://news.example/article\">https://news.example/article</a></p><p>Published 31 December 2026 by the team</p>";
        assert_eq!(page("News of the week", news).as_deref(), Some(news));
    }

    /// The same with a page on one line, its words stuck to a code's before and after it, a cell or
    /// a block for each character, a code of letters and digits, or a tag inside a line; an ordinary
    /// page on one line is given.
    #[test]
    fn a_compact_page_hides_no_code_and_no_number() {
        let words = Words::builtin_ref();
        let long = "Open this message in a program that shows HTML to read it whole. ".repeat(5);
        let page = |subject: &str, html: &str| carried(words, subject, &[&long, html]).html_as(html, Mask::ALL);
        let each = |code: &str, tag: &str, gap: &str| code.chars().map(|c| format!("<{tag}>{c}</{tag}>")).collect::<Vec<_>>().join(gap);
        let after = "<div>It expires in 10 minutes</div>";
        for html in [
            format!("<div>Your security code is</div><div><b>482</b><b>913</b></div>{after}"),
            format!("<p>Your security code is</p><table><tr>{}</tr></table>{after}", each("482913", "td", "")),
            format!("<div>Your security code is</div>{}{after}", each("482913", "div", "")),
            format!("<span>Your security code is</span>{}<span>It expires in 10 minutes</span>", each("482913", "b", "")),
            format!("<span>Your security code is</span>{}<span>It expires in 10 minutes</span>", each("482913", "b", "\n  ")),
            "<td>Your security code is</td><td>482913</td><td>It expires in 10 minutes</td>".to_string(),
            format!("<p>Your code is</p><table><tr>{}</tr></table>", each("F7G2K", "td", " ")),
            format!("<p>Your code is</p><table><tr>{}</tr></table>{after}", each("F7G2K", "td", "")),
            format!("<div>Your code is</div><div><b>F7G</b> <b>2K</b></div>{after}"),
        ] {
            assert_eq!(page("Signing in", &html), None, "{html}");
        }
        let iban = ["FR76", "3000", "6000", "0112", "3456", "7890", "189"];
        for html in [
            format!("<div>Pay to</div>{}<div>Thanks</div>", iban.map(|g| format!("<div>{g}</div>")).concat()),
            format!("<table><tr><td>Pay to</td>{}<td>Thanks</td></tr></table>", iban.map(|g| format!("<td>{g}</td>")).concat()),
            format!("<table><tr><td>Pay to</td>{}<td>Thanks</td></tr></table>", each(&iban.concat(), "td", "")),
            format!("<div>Pay to</div><div>{}</div><div>Thanks</div>", iban.map(|g| format!("<b>{g}</b>")).concat()),
        ] {
            assert_eq!(page("Your account", &html), None, "{html}");
        }
        for html in [
            "<div>Your parcel</div><div><b>3</b><b>items</b></div><div>Arrives on 12 January 2027</div>",
            "<table><tr><td>Rooms</td><td>4</td></tr><tr><td>Total</td><td>1</td><td>250</td><td>EUR</td></tr></table><p>See you on the 4<sup>th</sup></p>",
            "<h1>Section A 1 B 2</h1><ul><li>1. Bread</li><li>2. Milk</li><li>3. Tea</li><li>4. Jam</li></ul>",
            "<div>Call</div><div>+33 1 23 45 67 89</div><div>Order 123456789012</div>",
        ] {
            assert_eq!(page("Your order", html).as_deref(), Some(html), "{html}");
        }
    }

    /// A text given with its tags or Markdown's marks (an event's notes, a page quoted in a draft):
    /// a code or a number they cut is hidden, its words given with one of the masks' marks; one that
    /// cuts nothing stays to the letter.
    #[test]
    fn tags_and_marks_in_a_text_hide_no_code_and_no_number() {
        let words = Words::builtin_ref();
        for text in [
            "<div>Your security code is</div><div><b>482</b><b>913</b></div><div>It expires</div>",
            "<table><tr><td>Your security code is</td><td>4</td><td>8</td><td>2</td><td>9</td><td>1</td><td>3</td><td>It expires</td></tr></table>",
            "Your security code is **482****913**, it expires soon.",
            "Your security code is\n\n| 4 | 8 | 2 | 9 | 1 | 3 |",
            "<div>Pay to</div><div>FR76</div><div>3000</div><div>6000</div><div>0112</div><div>3456</div><div>7890</div><div>189</div><div>Thanks</div>",
            "Pay to **FR76****3000****6000****0112****3456****7890****189**",
        ] {
            for shown in [message(words, "", text).1, carried(words, "", &[text]).hide(text), carried(words, "", &[]).hide(text)] {
                let figures: String = shown.chars().filter(char::is_ascii_digit).collect();
                assert!(mark_in(&shown).is_some() && !figures.contains("482913") && !figures.contains("30006000"), "{text}: {shown}");
            }
            assert_eq!(message_as(words, "", text, Mask::NONE).1, text);
        }
        for text in ["See <b>room 4</b>, *bring* the `plan_2`", "Write to Ada <ada@example.org> or <https://example.org/a_b/c_d>", "| Rooms | 4 |\n| Total | 1250 |", "a < b and 2 > 1"] {
            assert_eq!(message(words, "Meeting", text).1, text);
            assert_eq!(carried(words, "Meeting", &[text]).hide(text), text);
        }
        // With the numbers open, a link beside a tag stays as it is.
        let numbers = Mask { codes: true, numbers: false };
        let link = "Reset your password: <a href=\"https://bank.example/reset/9fK2a8Lm\">https://bank.example/reset/9fK2a8Lm</a>";
        assert_eq!(message_as(words, "", link, numbers).1, link);
    }

    /// A tag's address the masks do not hide whole, however it is written: the words alone, whether
    /// a tag cuts the phrase or not. One hidden whole, or a tag with no address: as it is.
    #[test]
    fn an_address_left_in_a_tag_is_not_given_beside_a_phrase() {
        let words = Words::builtin_ref();
        let addresses = [
            "https:&#x2F;&#x2F;bank.example&#x2F;reset&#x2F;9fK2xQ7LmA",
            "https&#58;//bank.example/reset/9fK2xQ7LmA",
            "//bank.example/reset/9fK2xQ7LmA",
            "reset/9fK2xQ7LmA",
            "https://bank.example/reset?a[]=1&t=9fK2xQ7LmA",
            "https://bank.example/reset?a={1}&t=9fK2xQ7LmA",
            "https://bank.example/reset?a=\"b&t=9fK2xQ7LmA",
            "https://bank.example/reset?a= b&t=9fK2xQ7LmA",
            "https://bank.example/reset?a=\nb&t=9fK2xQ7LmA",
        ];
        for phrase in ["Reset <b>your password</b>", "Reset your password"] {
            for address in addresses {
                let text = format!("<p>{phrase} <a class=\"b\" href=\"{address}\">here</a></p>");
                let shown = message(words, "", &text).1;
                assert!(!shown.contains("9fK2xQ7LmA") && shown.contains("Reset") && mark_in(&shown).is_some(), "{text}: {shown}");
                assert!(!carried(words, "", &[&text]).hide(&text).contains("9fK2xQ7LmA"), "{text}");
            }
            let whole = format!("<p>{phrase} <a href=\"https://bank.example/reset/9fK2xQ7LmA\">here</a></p>");
            assert_eq!(message(words, "", &whole).1, whole.replace("https://bank.example/reset/9fK2xQ7LmA", LINK));
            let none = format!("<p class=\"note\">{phrase} in the settings</p>");
            assert_eq!(message(words, "", &none).1, none);
        }
        // No phrase about a link: a page's own pictures and links as they are.
        let plain = "<p>Lunch <a href=\"menu.html\">here</a></p>";
        assert_eq!(message(words, "", plain).1, plain);
    }

    /// A valid IBAN of a country, its account's characters `account`.
    fn iban(country: &str, account: &str) -> String {
        let value = |c: char| c.to_digit(36).unwrap().to_string();
        let digits: String = account.chars().chain(country.chars()).map(value).collect::<String>() + "00";
        let rest = digits.bytes().fold(0u32, |rest, b| (rest * 10 + u32::from(b - b'0')) % 97);
        format!("{country}{:02}{account}", 98 - rest)
    }

    /// A card's number whose key is right.
    fn card(start: &str) -> String {
        (0..10).map(|key| format!("{start}{key}")).find(|number| text(number) != *number).unwrap()
    }

    /// A number's pieces, set as pages and texts set them.
    fn laid(pieces: &[String]) -> Vec<String> {
        let each = |before: &str, after: &str, between: &str| pieces.iter().map(|p| format!("{before}{p}{after}")).collect::<Vec<_>>().join(between);
        let page = |inside: String| crate::htmlwords::words(&format!("<div>Please read this</div><table><tr>{inside}</tr></table><div>Thanks</div>"));
        let mut all = vec![
            page(each("<td>", "</td>", "")),
            page(each("<td>", "</td>", "\n  ")),
            page(each("<td>", "&nbsp;</td>", "")),
            page(each("<td>&nbsp;", "&nbsp;</td>", "")),
            page(each("<td>", "</td>", "<td>&nbsp;</td>")),
            page(each("<td>", "</td>", "<td></td>")),
            page(format!("<td>{}</td>", each("<span style=\"display:inline-block\">", "</span>", ""))),
            page(format!("<td>{}</td>", each("<b>", "</b>", "&zwnj;"))),
        ];
        for between in [" ", "  ", "\u{a0}\u{a0}", " \u{a0} ", "\t", "\u{2003}", "\u{3000}", "\u{200b}", "\u{200c}", "\u{2060}", "\u{feff}", "\u{ad}", "\u{200e}", "\u{200f}", " \u{200b}", "\u{200b} \u{200b}"] {
            all.push(format!("Please read this: {}. Thanks", each("", "", between)));
        }
        all
    }

    /// A number or a code is hidden by what it looks like, whatever parts its pieces: cells, spacer
    /// cells, blanks of any width and number, signs that show nothing; by each door a text goes through.
    #[test]
    fn what_parts_a_number_or_a_code_never_shows_it() {
        let words = Words::builtin_ref();
        let pieces = |number: &str, size: usize| number.chars().collect::<Vec<_>>().chunks(size).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>();
        let bare = |text: &str| text.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>();
        let check = |subject: &str, text: &str, number: &str| {
            for shown in [message(words, subject, text).1, carried(words, subject, &[text]).hide(text)] {
                let left = bare(&shown);
                // Its last four alone may stay.
                let part = number.as_bytes().windows(5.min(number.len())).any(|part| left.contains(std::str::from_utf8(part).unwrap()));
                assert!(mark_in(&shown).is_some() && !part, "{number}: {text:?}: {shown:?}");
            }
        };
        for n in 0..12u64 {
            let digits = |seed: u64, length: usize| (0..length as u64).map(|i| char::from(b'0' + ((seed * 7919 + i * i * 31 + i * seed * 17) / 7 % 10) as u8)).collect::<String>();
            let ibans = [iban("FR", &digits(n + 3, 23)), iban("DE", &digits(n + 5, 18)), iban("GB", &format!("ABCD{}", digits(n + 11, 14))), iban("BE", &digits(n + 2, 12)), iban("NO", &digits(n + 9, 11))];
            for number in &ibans {
                let mut parted = vec![pieces(number, 1), pieces(number, 4), vec![number[..2].to_string(), number[2..4].to_string()]];
                parted[2].extend(pieces(&number[4..], 4));
                for parts in &parted {
                    laid(parts).iter().for_each(|text| check("Your account", text, number));
                    check("Your account", &format!("Pay to\n{}\nThanks", parts.join("\n")), number);
                    check("Your account", &format!("Pay to\r\n{}\r\nThanks", parts.join("\r\n")), number);
                }
            }
            for number in [card(&format!("4{}", digits(n + 21, 14))), card(&format!("53{}", digits(n + 8, 13)))] {
                for size in [1, 4, 8] {
                    laid(&pieces(&number, size)).iter().for_each(|text| check("Your card", text, &number));
                }
                let four = pieces(&number, 4);
                for between in ["\n", "\r\n", "\n\n"] {
                    check("Your card", &format!("Card\n{}\nThanks", four.join(between)), &number);
                    check("Your card", &format!("Card\n{} {}{between}{} {}\nThanks", four[0], four[1], four[2], four[3]), &number);
                    check("Your card", &format!("Card\n{}\nThanks", pieces(&number, 1).join(between)), &number);
                }
            }
        }
        // Two cards one below the other are no table, nor a card over an account or a telephone number.
        for below in ["5500  0000  0000  0004", "FR76  3000  6000  0112  3456  7890  189", "04  78  12  34  56"] {
            check("Your card", &format!("Card\n4111  1111  1111  1111\n{below}\nThanks"), "4111111111111111");
        }
        let amex = card("37828224631000");
        laid(&[amex[..4].to_string(), amex[4..10].to_string(), amex[10..].to_string()]).iter().for_each(|text| check("Your card", text, &amex));
        let nir = "185057800608491";
        for parts in [pieces(nir, 1), ["1", "85", "05", "78", "006", "084", "91"].map(str::to_string).to_vec()] {
            laid(&parts).iter().for_each(|text| check("Your file", text, nir));
        }
        for code in ["482913", "7319", "60412857"] {
            for size in [1, 2, 3] {
                for text in laid(&pieces(code, size)) {
                    check("", &text.replace("Please read this", "Your security code is"), code);
                }
            }
        }
        laid(&pieces("F7G2K", 1)).iter().for_each(|text| check("", &text.replace("Please read this", "Your code is"), "F7G2K"));
    }

    /// What is no account, card nor code stays to the letter, its columns wide or not.
    #[test]
    fn ordinary_figures_stay_whatever_parts_them() {
        let words = Words::builtin_ref();
        let month: String = (1..=31).map(|d| format!("<td>{d}</td>{}", if d % 7 == 0 { "</tr><tr>" } else { "" })).collect();
        let page = format!("<table><tr>{month}</tr></table>");
        assert_eq!(carried(words, "January", &[]).html_as(&page, Mask::ALL).as_deref(), Some(&*page));
        for text in [
            "Year 2023 2024 2025 2026",
            "Year  2023  2024  2025  2026",
            "Year\n2023\n2024\n2025\n2026",
            "20 21 22 23 24 25 26 27",
            "Call +33 1 23 45 67 89 or 04  78  12  34  56",
            "EU  38  39  40  41  42  43  44  45  46  47",
            "Order 4021 7733 8812, 31/12/2026 at 10:30, 1 250,50 EUR",
            "4210\t3388\t12\t7\n5120\t18\t440\t9",
            "41111  11111  111111",
            "4210  3388  5120  4408\n4111  1111  1111  1111\n3015  6620  9184  2277",
            "41111\n11111\n111111",
        ] {
            assert_eq!(message(words, "Figures", text).1, text);
        }
    }

    /// Figures drawn from a seed, the same at each run.
    struct Drawn(u64);

    impl Drawn {
        fn below(&mut self, most: u64) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 11) % most
        }

        fn digits(&mut self, length: usize) -> String {
            (0..length).map(|_| char::from(b'0' + self.below(10) as u8)).collect()
        }

        fn iban(&mut self) -> String {
            let countries = [("FR", 23), ("IT", 23), ("ES", 20), ("BE", 12), ("NO", 11), ("DE", 18), ("NL", 14), ("CH", 17), ("GB", 18)];
            let (country, length) = countries[self.below(9) as usize];
            iban(country, &self.digits(length))
        }

        fn card(&mut self) -> String {
            let start = format!("4{}", self.digits(14));
            card(&start)
        }

        fn nir(&mut self) -> String {
            let number = format!("1{}{:02}{:02}{}", self.digits(2), 1 + self.below(12), 1 + self.below(95), self.digits(6));
            let key = 97 - number.parse::<u64>().unwrap() % 97;
            format!("{number}{key:02}")
        }
    }

    fn cut(number: &str, sizes: &[usize]) -> Vec<String> {
        let mut rest = number;
        let mut pieces = Vec::new();
        for size in sizes {
            let (piece, after) = rest.split_at((*size).min(rest.len()));
            pieces.push(piece.to_string());
            rest = after;
        }
        pieces.push(rest.to_string());
        pieces.retain(|piece| !piece.is_empty());
        pieces
    }

    /// Whether five characters of `number` in a row can be read outside the masks' marks.
    fn read_in(shown: &str, number: &str) -> bool {
        let outside: String = shown.split('[').enumerate().map(|(n, part)| if n == 0 { part } else { part.split_once(']').map_or(part, |(_, after)| after) }).collect::<Vec<_>>().join("#");
        let left: String = outside.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '#').collect();
        number.as_bytes().windows(5).any(|part| left.contains(std::str::from_utf8(part).unwrap()))
    }

    /// Of two numbers one after the other, on a line each or on one, neither is taken for a part of
    /// the other: both are hidden, an account by its country's length first.
    #[test]
    fn a_number_never_shows_for_the_one_before_it() {
        let mut drawn = Drawn(20_261_231);
        let spaced = |number: &str| cut(number, &[4; 9]).join(" ");
        for n in 0..3_000 {
            let first = drawn.iban();
            let (second, printed) = match n % 4 {
                0 => {
                    let number = drawn.card();
                    let printed = spaced(&number);
                    (number, printed)
                }
                1 => {
                    let number = drawn.nir();
                    let printed = cut(&number, &[1, 2, 2, 2, 3, 3]).join(" ");
                    (number, printed)
                }
                _ => {
                    let number = drawn.iban();
                    let printed = spaced(&number);
                    (number, printed)
                }
            };
            let line = ["\n", "\r\n", " "][n % 3];
            for text in [format!("{}{line}{printed}\nThanks", spaced(&first)), format!("Ref AB{} {}\n{}", drawn.digits(2), drawn.digits(4), spaced(&first))] {
                let shown = crate::masking::text(&text);
                assert!(!read_in(&shown, &first) && (!text.contains(&printed) || !read_in(&shown, &second)), "{text:?}: {shown:?}");
            }
            let shown = crate::masking::text(&format!("{}\n{printed}", spaced(&first)));
            assert!(shown.starts_with(&format!("[IBAN …{}]", &first[first.len() - 4..])), "its own last four: {shown}");
        }
    }

    /// A hyphen in a cell of its own, or at a cell's end, parts the pieces of a code or of a card as
    /// one between them does, in the text and in the page; between hours or years it is a range's.
    #[test]
    fn a_hyphen_set_apart_shows_no_code_and_no_card() {
        let words = Words::builtin_ref();
        let pages = |pieces: &[&str]| {
            let cells = |between: &str| format!("<table><tr>{}</tr></table>", pieces.iter().map(|p| format!("<td>{p}</td>")).collect::<Vec<_>>().join(between));
            [cells("<td>-</td>"), cells("<td> - </td>\n"), format!("<p>{}</p>", pieces.iter().map(|p| format!("<span style=\"display:inline-block\">{p}</span>")).collect::<Vec<_>>().join("-")), cells("").replace("</td><td>", "-</td><td>")]
        };
        let mut drawn = Drawn(7);
        for _ in 0..8 {
            let digits = format!("4{}", drawn.digits(5));
            let halves = format!("{} - {}", &digits[..3], &digits[3..]);
            let boxes = digits.chars().map(String::from).collect::<Vec<_>>();
            let mut said: Vec<(String, String)> = pages(&[&digits[..3], &digits[3..]]).into_iter().map(|page| (format!("<p>Your security code is</p>{page}"), digits.clone())).collect();
            said.push((format!("<p>Your security code is {halves}</p>"), digits.clone()));
            let row = |boxes: &[String]| boxes.iter().map(|b| format!("<td>{b}</td>")).collect::<String>();
            said.push((format!("<p>Your security code is</p><table><tr>{}<td>-</td>{}</tr></table>", row(&boxes[..3]), row(&boxes[3..])), digits.clone()));
            said.extend(pages(&["K7Q", "2M9"]).into_iter().map(|page| (format!("<p>Your code is</p>{page}"), "K7Q2M9".to_string())));
            let number = drawn.card();
            let four = cut(&number, &[4; 3]);
            said.extend(pages(&four.iter().map(String::as_str).collect::<Vec<_>>()).into_iter().map(|page| (format!("<p>Card</p>{page}"), number.clone())));
            for (html, secret) in said {
                let read = crate::htmlwords::words(&html);
                let shown = message(words, "", &read).1;
                assert!(!read_in(&shown, &secret) && mark_in(&shown).is_some(), "{read:?}: {shown:?}");
                assert_eq!(carried(words, "", &[&read]).html_as(&html, Mask::ALL), None, "{html}");
            }
        }
        for text in ["Open 1200 - 1400, 1500 - 1700", "2019 - 2020\n2021 - 2022", "Rooms 4 - 12, floor B - 2"] {
            assert_eq!(message(words, "Hours", text).1, text);
        }
    }

    /// A card in blocks, cut as no card is printed too, and cards one below the other in fours, are
    /// hidden; a list's or a table's figures are not, in the text nor in the page.
    #[test]
    fn a_card_in_blocks_is_hidden_and_a_list_of_figures_is_not() {
        let words = Words::builtin_ref();
        let mut drawn = Drawn(99);
        let blocks = |pieces: &[String], tag: &str| pieces.iter().map(|p| format!("<{tag}>{p}</{tag}>")).collect::<String>();
        for _ in 0..200 {
            let number = drawn.card();
            let amex = card(&format!("37{}", drawn.digits(12)));
            let account = drawn.iban();
            for (number, sizes) in [(&number, &[4, 4, 4][..]), (&number, &[8]), (&number, &[6]), (&number, &[1; 15]), (&amex, &[4, 6]), (&amex, &[7]), (&account, &[9]), (&account, &[4; 8])] {
                for tag in ["div", "li"] {
                    let read = crate::htmlwords::words(&format!("<div>Number</div>{}<div>Thanks</div>", blocks(&cut(number, sizes), tag)));
                    let shown = crate::masking::text(&read);
                    assert!(!read_in(&shown, number), "{read:?}: {shown:?}");
                }
            }
            let two = [cut(&number, &[4; 3]), cut(&card(&format!("53{}", drawn.digits(13))), &[4; 3])].concat();
            let shown = crate::masking::text(&two.join("\n"));
            assert!(shown.chars().filter(char::is_ascii_digit).count() == 8, "{shown}");
        }
        for _ in 0..40 {
            let mut figure = |least: u64| (least + drawn.below(10_000 - least)).to_string();
            let column = (0..31).map(|_| figure(1_000)).collect::<Vec<_>>();
            let short = (0..7).map(|_| figure(2_000)).collect::<Vec<_>>();
            let rows = (0..8).map(|_| (0..5).map(|_| figure(1_000)).collect::<Vec<_>>()).collect::<Vec<_>>();
            for text in [column.join("\n"), format!("Steps\n{}\nThanks", short.join("\n")), rows.iter().map(|row| row.join(" ")).collect::<Vec<_>>().join("\n")] {
                assert_eq!(crate::masking::text(&text), text);
            }
            let cells = |row: &[String]| format!("<tr>{}</tr>", row.iter().map(|c| format!("<td>{c}</td>")).collect::<String>());
            let page = format!("<table>{}</table>", rows.iter().map(|row| cells(row)).collect::<String>());
            assert_eq!(carried(words, "Figures", &[]).html_as(&page, Mask::ALL).as_deref(), Some(&*page));
        }
    }

    /// A card that its line names, or whose expiry or a date stands beside it, is hidden whatever
    /// figures are around; an account too, wherever its line is cut.
    #[test]
    fn figures_around_a_card_never_show_it() {
        let words = Words::builtin_ref();
        let mut drawn = Drawn(7);
        for _ in 0..200 {
            let number = drawn.card();
            let fours = cut(&number, &[4; 3]);
            let printed = fours.join(" ");
            let mut row = |name: &str| format!("{name} {} {} {} {}", 1000 + drawn.below(900), 1000 + drawn.below(900), 1000 + drawn.below(900), 1000 + drawn.below(900));
            let lines = fours.iter().map(|four| format!("<div>{four}</div>")).collect::<String>();
            for text in [
                format!("{}\n{}\nPaid with card {printed}\nThanks", row("2023"), row("2024")),
                format!("{}\n{}\n{}\n\nVisa {printed} 09/30", row(""), row(""), row("")),
                format!("Visa {printed}\n{}\n{}", row("Fidelity"), row("Library")),
                format!("{}\n{}\nPaid 1250 EUR with card {printed} exp 09/2030\nThanks", row("2023"), row("2024")),
                format!("{}\nVisa {printed}, 69003 Lyon\n{}", row("Fidelity"), row("Library")),
                format!("Fidelity:\n{}\nVisa:\n{printed}\nLibrary:\n{}", row(""), row("")),
                format!("{}\nVisa {printed} 2030\n{}", row("Fidelity"), row("Library")),
                format!("{}\n{printed}\n{}", row(""), row("")),
                format!("{}\nVisa {printed} 0930\n{}", row("Fidelity"), row("Library")),
                format!("{}\nVisa {printed} 2030 123\n{}", row("Fidelity"), row("Library")),
                format!("{}\nVisa {printed} 1250 EUR\n{}", row("Fidelity"), row("Library")),
                format!("{}\nVisa 48213 {printed}\n{}", row("Fidelity"), row("Library")),
                format!("<p>Paid on 31/12/2026</p>{lines}"),
                format!("<p>Card</p>{lines}<div>0930</div>"),
                format!("<p>Card</p>{lines}<div>2030</div><p>Thanks</p>"),
                format!("<p>Card</p>{}<p>Thanks</p>", cut(&number, &[2; 7]).iter().map(|two| format!("<div>{two}</div>")).collect::<String>()),
                format!("<table><tr>{}</tr></table>", format!("{number}0000000").chars().map(|c| format!("<td>{c}</td>")).collect::<String>()),
            ] {
                let shown = message(words, "Receipt", &text).1;
                // By its mark: figures of its own around it may hold five of the number's by chance.
                assert!(shown == CODE || (shown.contains("[card …") && !shown.contains(&printed) && !shown.contains(&fours[..3].join("\n"))), "{text:?}: {shown:?}");
                let page = carried(words, "Receipt", &[]).html_as(&text, Mask::ALL);
                assert!(page.as_ref().is_none_or(|page| page == CODE || page.contains("[card …")), "{text:?}: {page:?}");
            }
            let text = format!("{}\n{}", row("Sum"), fours.join("-"));
            let shown = message(words, "Receipt", &text).1;
            assert!(!shown.contains(&fours[2..].join("-")) && !shown.contains(&fours[1..3].join("-")), "{text:?}: {shown:?}");
            let account = iban("FR", &drawn.digits(23));
            let groups = cut(&account, &[4, 5, 5, 11]);
            for wrapped in 1..groups.len() {
                let text = format!("Merci de virer sur le compte IBAN : {}\n{} avant vendredi", groups[..wrapped].join(" "), groups[wrapped..].join(" "));
                let shown = message(words, "Account", &text).1;
                assert!(!read_in(&shown, &account), "{text:?}: {shown:?}");
            }
        }
    }

    /// A phrase that a tag cuts, with no link beside it, is no secret: the text stays as it is; with
    /// a link, in its words or in a tag alone, the link is hidden.
    #[test]
    fn a_phrase_cut_by_a_tag_hides_its_links_alone() {
        let words = Words::builtin_ref();
        let notes = "<p>Please confirm <b>your account</b> at the desk. Room 4, bring the forms.</p>";
        assert_eq!(message(words, "Meeting", notes).1, notes);
        assert_eq!(carried(words, "Meeting", &[notes]).hide(notes), notes);
        let linked = message(words, "Meeting", "<p>Please confirm <b>your account</b> <a href=\"https://shop.example/c/9\">here</a>, room 4.</p>").1;
        assert!(!linked.contains("shop.example") && linked.contains(LINK) && linked.contains("room 4"), "{linked}");
        let shown = message(words, "Meeting", "<p>Please confirm <b>your account</b>: shop.example/<b>c/9</b>, room 4.</p>").1;
        assert!(!shown.contains("shop.example") && !shown.contains("c/9"), "{shown}");
    }

    /// Whatever a line's length, and however many figures stand near no phrase: about the length, never its square.
    #[test]
    fn a_long_line_and_many_figures_cost_their_length() {
        let words = Words::builtin_ref();
        for text in ["4111  1111  1111  1111 ".repeat(18_000), "rent 4210 3388 ".repeat(8_000), "rent 4210 3388 5120\n".repeat(2_000)] {
            let began = std::time::Instant::now();
            let _ = message(words, "News", &text);
            assert!(began.elapsed() < std::time::Duration::from_secs(20), "{}: {:?}", &text[..20], began.elapsed());
        }
    }

    /// A very long page, ordinary or made to cost: about its length, never its square.
    #[test]
    fn a_long_page_is_looked_through_in_one_pass() {
        let words = Words::builtin_ref();
        let time = |html: &str| {
            let began = std::time::Instant::now();
            let _ = carried(words, "News", &["News"]).html_as(html, Mask::ALL);
            let _ = message(words, "News", html);
            began.elapsed()
        };
        for piece in ["<div>One more line of the news of the week</div>", "http://a.example/", "http://a(", "a-", "A-", "www.", "1 ", "<b>1</b>", "((", "A 1 ", "FR76 "] {
            let took = time(&piece.repeat(60_000 / piece.len()));
            assert!(took < std::time::Duration::from_secs(20), "{piece}: {took:?}");
        }
        // Thousands of numbers, side by side, in columns, in cells or a line each.
        for piece in ["4210 ", "4210   ", "482913  \u{200b} ", "71  ", "3388\n", "FR  76  ", "7 \u{200c}", "4210                                "] {
            let took = time(&piece.repeat(4_000));
            assert!(took < std::time::Duration::from_secs(20), "{piece}: {took:?}");
        }
        // Many codes, each its own: hidden, all of them.
        let codes: String = (0..400).map(|n| format!("Your code is {}. ", 5210 + n)).collect();
        let began = std::time::Instant::now();
        let shown = message(words, "", &codes).1;
        assert!(!shown.contains("5210") && !shown.contains("5609"), "{shown}");
        assert!(began.elapsed() < std::time::Duration::from_secs(30), "{:?}", began.elapsed());
    }

    /// Another text of a message follows the person's protections as its
    /// text does (Settings ▸ AI agents, merged 15 December 2026): the codes
    /// opened, the code in its HTML is given; the numbers opened, its IBAN
    /// and its links are, the code still hidden.
    #[test]
    fn another_text_follows_each_protection() {
        let words = Words::builtin_ref();
        let html = "<p>Your code:</p><b>482913</b> <a href=\"https://bank.example/login?c=482913\">Sign in</a> FR76 3000 6000 0112 3456 7890 189";
        let body = "Your security code is: 482913.";
        assert_eq!(alongside_as(words, "Your security code", body, html, Mask::ALL), alongside(words, "Your security code", body, html));
        let codes = alongside_as(words, "Your security code", body, html, Mask { codes: false, numbers: true });
        assert!(codes.contains("482913") && !codes.contains("0112 3456"), "{codes}");
        let numbers = alongside_as(words, "Your security code", body, html, Mask { codes: true, numbers: false });
        assert!(numbers.contains("FR76 3000 6000 0112 3456 7890 189") && numbers.contains(CODE) && !numbers.contains(">482913<"), "{numbers}");
        assert_eq!(alongside_as(words, "Your temporary password", "Your temporary password is Xy7-kd2.", "<p>Xy7-kd2</p>", Mask { codes: false, numbers: true }), "<p>Xy7-kd2</p>");
    }
}
