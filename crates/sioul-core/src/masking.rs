// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Numbers never copied as they are out of a message: IBANs, payment card
//! numbers and French social security numbers (NIR), each checked by its own
//! rule (ISO 13616's mod 97, Luhn's, the NIR's key), so that an order number
//! or a phone number stays as written. What agents are handed (the command
//! line's `mcp::mask`) and what a rule copies into a title or a notice
//! (`wiring::engine`) are masked by this one function.

pub const NIR: &str = "[social security number hidden]";

/// A text with its IBANs, card numbers and social security numbers hidden;
/// the last four characters of an IBAN or a card stay, to tell them apart.
pub fn text(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let starts_word = i == 0 || !chars[i - 1].is_alphanumeric();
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

/// What parts two characters of a number or a code: any run of blanks and of
/// signs that show nothing, one of `marks` (a hyphen) in it at most, which a
/// cell of its own sets between two blanks. What the text looks like decides,
/// not how it is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Gap {
    /// Past its last character; its start when there is none.
    pub end: usize,
    /// It shows: signs that show nothing alone part nothing.
    shows: bool,
    /// One blank or one mark, as a number's groups are printed.
    single: bool,
    /// It holds a line's end.
    line: bool,
    /// It holds a mark.
    marked: bool,
    /// Its mark has a blank beside it.
    spaced: bool,
}

/// The gap that starts at `at`.
pub(crate) fn gap(chars: &[char], at: usize, marks: &[char]) -> Gap {
    let (mut end, mut blanks, mut other, mut mark, mut line) = (at, 0, false, false, false);
    while let Some(&c) = chars.get(end) {
        if c.is_whitespace() {
            blanks += 1;
            line |= matches!(c, '\n' | '\r');
            other |= !matches!(c, ' ' | '\n' | '\u{a0}' | '\u{202f}' | '\u{2009}' | '\u{2007}');
        } else if !mark && marks.contains(&c) {
            mark = true;
        } else if !crate::text::is_invisible(c) {
            break;
        }
        end += 1;
    }
    let spaced = mark && blanks > 0;
    Gap { end, shows: blanks > 0 || mark, single: blanks <= 1 && !other && !spaced, line, marked: mark, spaced }
}

/// A number's characters from a place on, whatever parts them.
struct Run {
    kept: String,
    /// Each place it could end (no letter or digit follows): where, and how many characters are kept there.
    ends: Vec<(usize, usize)>,
    /// Each gap that shows, after how many characters.
    cuts: Vec<(usize, Gap)>,
}

/// The run of `allowed` characters (ASCII) from `start`, `most` at most, any
/// gap between them (`gap`), a hyphen in it or not.
fn run(chars: &[char], start: usize, allowed: impl Fn(char) -> bool, most: usize) -> Run {
    let mut run = Run { kept: String::new(), ends: Vec::new(), cuts: Vec::new() };
    let mut i = start;
    while run.kept.len() < most {
        if chars.get(i).is_some_and(|c| allowed(*c)) {
            run.kept.push(chars[i]);
            i += 1;
            if chars.get(i).is_none_or(|c| !c.is_alphanumeric()) {
                run.ends.push((i, run.kept.len()));
            }
            continue;
        }
        let gap = gap(chars, i, &['-']);
        if run.kept.is_empty() || gap.end == i || !chars.get(gap.end).is_some_and(|c| allowed(*c)) {
            break;
        }
        if gap.shows {
            run.cuts.push((run.kept.len(), gap));
        }
        i = gap.end;
    }
    run
}

impl Run {
    /// The gaps inside its first `length` characters.
    fn cuts(&self, length: usize) -> impl Iterator<Item = &(usize, Gap)> {
        self.cuts.iter().filter(move |(at, _)| *at < length)
    }

    /// Its groups' lengths, as they show.
    fn groups(&self, length: usize) -> Vec<usize> {
        let mut from = 0;
        let mut groups: Vec<usize> = self.cuts(length).map(|(at, _)| at - std::mem::replace(&mut from, *at)).collect();
        groups.push(length - from);
        groups
    }

    /// Whether one blank or one mark alone parts its groups.
    fn single(&self, length: usize) -> bool {
        self.cuts(length).all(|(_, gap)| gap.single)
    }

    /// Whether it is set one character at a time, side by side or one below the other.
    fn ones(&self, length: usize) -> bool {
        self.groups(length).iter().all(|n| *n == 1) && (!self.lines(length) || self.cuts(length).all(|(_, gap)| gap.line))
    }

    /// Whether it goes on past a line's end.
    fn lines(&self, length: usize) -> bool {
        self.cuts(length).any(|(_, gap)| gap.line)
    }
}

/// The length of a country's IBANs (ISO 13616's registry, and the countries that use its form beside it).
fn iban_length(country: &str) -> Option<usize> {
    const LENGTHS: &[(usize, &str)] = &[
        (15, "NO"),
        (16, "BE"),
        (18, "DK FI FK FO GL NL SD"),
        (19, "MK SI"),
        (20, "AT BA EE KZ LT LU MN XK"),
        (21, "CH HR LI LV"),
        (22, "BG BH CR DE GB GE IE ME RS VA"),
        (23, "AE GI IL IQ OM SO TL"),
        (24, "AD CZ ES MD PK RO SA SE SK TN VG"),
        (25, "AO CV GW LY MZ PT ST"),
        (26, "DZ IR IS TR"),
        (27, "BI CF CG CM DJ FR GA GQ GR IT KM MC MG MR SM TD"),
        (28, "AL AZ BF BJ BY CI CY DO GT HN HU LB MA ML NE NI PL SN SV TG"),
        (29, "BR EG PS QA UA"),
        (30, "JO KW MU YE"),
        (31, "MT SC"),
        (32, "LC"),
        (33, "RU"),
    ];
    LENGTHS.iter().find(|(_, countries)| countries.split(' ').any(|c| c == country)).map(|(length, _)| *length)
}

/// An IBAN starting at `start`, written whole or in groups: ISO 13616, its
/// check digits by mod 97. Its country's length first, whatever parts its
/// characters: what follows it, on its line or the next, is no part of it. Else
/// (a country or a length not known) the longest form that checks out, on one
/// line, its first four characters together and one blank between its groups at
/// most, no hyphen, so that a row of a table is none by chance.
pub fn iban_at(chars: &[char], start: usize) -> Option<(usize, String)> {
    let run = account_run(chars, start)?;
    let hidden = |(end, length): (usize, usize)| (end, format!("[IBAN …{}]", &run.kept[length - 4..length]));
    if let Some(found) = account_end(&run) {
        return Some(hidden(found));
    }
    if run.cuts(4).next().is_some() {
        return None;
    }
    run.ends
        .iter()
        .rev()
        .copied()
        .filter(|(_, length)| *length >= 15 && run.cuts(*length).all(|(_, gap)| gap.single && !gap.line && !gap.marked))
        .find(|(_, length)| iban_checks(&run.kept[..*length]) && !run.cuts(*length).any(|(_, gap)| account_run(chars, gap.end).is_some_and(|next| account_end(&next).is_some())))
        .map(hidden)
}

/// The capitals and figures from `start`, when they begin as an IBAN does.
fn account_run(chars: &[char], start: usize) -> Option<Run> {
    if !chars.get(start)?.is_ascii_uppercase() {
        return None;
    }
    let run = run(chars, start, |c| c.is_ascii_uppercase() || c.is_ascii_digit(), 34);
    let head = run.kept.as_bytes().get(..4)?;
    (head[1].is_ascii_uppercase() && head[2].is_ascii_digit() && head[3].is_ascii_digit()).then_some(run)
}

/// Where the IBAN that `run` begins ends, at its country's length, and that
/// length, wherever its lines are cut.
fn account_end(run: &Run) -> Option<(usize, usize)> {
    let known = iban_length(&run.kept[..2])?;
    let end = run.ends.iter().find(|(_, length)| *length == known)?.0;
    iban_checks(&run.kept[..known]).then_some((end, known))
}

fn iban_checks(iban: &str) -> bool {
    let moved = iban[4..].chars().chain(iban[..4].chars());
    let mut rest: u32 = 0;
    for c in moved {
        let value = match c {
            '0'..='9' => c as u32 - '0' as u32,
            'A'..='Z' => c as u32 - 'A' as u32 + 10,
            _ => return false,
        };
        rest = if value >= 10 { (rest * 100 + value) % 97 } else { (rest * 10 + value) % 97 };
    }
    rest == 1
}

/// A payment card number, Luhn's check digit right: 16 or 19 digits from a
/// network's first digit (2 to 6), or 15 from American Express's 34 and 37.
/// Fourteen digits are left alone: a SIRET has a Luhn key too, and is no secret.
/// Nor does a number begin with a day ("2026-12-15"): a letter's id is a day
/// then eight characters, sometimes all digits, and one in ten of those has
/// Luhn's digit right, so an agent was given an address that led nowhere; two
/// days side by side are sixteen digits too. No card is written 4-2-2, and no
/// network numbers its cards from 20.
pub fn card_at(chars: &[char], start: usize) -> Option<(usize, String)> {
    if !matches!(chars.get(start), Some('2'..='6')) || day_at(chars, start) || in_an_id(chars, start) {
        return None;
    }
    let shaped = |digits: &str| match digits.len() {
        16 | 19 => true,
        15 => digits.starts_with("34") || digits.starts_with("37"),
        _ => false,
    };
    let run = run(chars, start, |c| c.is_ascii_digit(), 19);
    let mut ends: Vec<(usize, usize)> = run.ends.iter().rev().copied().filter(|(_, length)| shaped(&run.kept[..*length])).collect();
    // The longest, unless its network's numbers are shorter, or figures go on after it, on its line or
    // the next: the last of its groups may be theirs, then the shortest.
    let goes_on = |(end, length): (usize, usize)| chars.get(gap(chars, end, &['-']).end).is_some_and(char::is_ascii_digit) || run.cuts.iter().any(|(at, gap)| *at == 16 && length > 16 && gap.line);
    if run.kept.starts_with("34") || run.kept.starts_with("37") || ends.first().is_some_and(|end| goes_on(*end)) {
        ends.reverse();
    }
    ends.iter()
        .find(|(end, length)| luhn(&run.kept[..*length]) && card_groups(chars, start, *end, &run, *length))
        .map(|(end, length)| (*end, format!("[card …{}]", &run.kept[length - 4..*length])))
}

/// Whether the groups a number shows can be a card's. Years, and numbers that
/// count one by one (a table's head, a month's calendar), never; four, six and
/// five, always; eight and eight, when no number stands beside. On one line,
/// one blank or hyphen apart: in fours, any but in a longer row (`in_a_row`);
/// else any, but in a table (`rows_beside`) or a longer series (`in_series`); further apart: where a card is printed apart, never
/// in a table, or one digit at a time. In twos beside longer groups: a
/// telephone's, never. A hyphen with a blank beside it: between all of them or none. On
/// several lines: four fours or one digit a line, with no two numbers like them
/// in a row beside, else a list or a table; cut otherwise, on lines that hold nothing
/// else, with no number at all above nor below, and not three numbers or more
/// of one line each.
fn card_groups(chars: &[char], start: usize, end: usize, run: &Run, length: usize) -> bool {
    let groups = run.groups(length);
    let mut rest = &run.kept[..length];
    let numbers: Vec<u64> = groups
        .iter()
        .map(|n| {
            let (group, after) = rest.split_at(*n);
            rest = after;
            group.parse().unwrap_or(0)
        })
        .collect();
    let counts = groups.len() >= 4 && numbers.windows(2).all(|two| two[1] == two[0] + 1);
    let years = groups.len() == 4 && numbers.iter().zip(&groups).all(|(year, n)| *n == 4 && (1900..=2099).contains(year));
    // Four groups of one or two digits in a row beside longer ones: a telephone number and another.
    let short = groups.windows(4).any(|four| four.iter().all(|n| *n <= 2));
    if counts || years || (short && groups.iter().any(|n| *n > 4)) {
        return false;
    }
    // As one network prints its own: no figures fall so by chance.
    if groups == [4, 6, 5] {
        return true;
    }
    // Eight and eight, however far apart, with no number at all beside.
    if groups == [8, 8] && !beside(chars, start, end) {
        return true;
    }
    let places: &[usize] = if length == 15 { &[4, 10] } else { &[4, 8, 12, 16] };
    let digits = run.ones(length);
    let printed = digits || run.cuts(length).all(|(at, _)| places.contains(at));
    if run.cuts(length).any(|(_, gap)| gap.spaced) && !(printed && run.cuts(length).all(|(_, gap)| gap.marked)) {
        return false;
    }
    if !run.lines(length) {
        if run.cuts(length).any(|(_, gap)| gap.marked) || groups.len() == 1 {
            return true;
        }
        if digits {
            return !in_series(chars, start, end) && rows_beside(chars, start, end, 2, (1, 8)) < 2;
        }
        // As a card is printed, and no longer row of figures: whatever stands around it.
        if printed && run.single(length) && !in_a_row(chars, start, end) {
            return true;
        }
        // Far apart, one row of figures just above or below makes a table; one blank apart, two of the four nearest.
        let row = if printed { (4, 4) } else { (0, 3) };
        return if run.single(length) { rows_beside(chars, start, end, 2, row) < 2 } else { printed && rows_beside(chars, start, end, 1, row) == 0 };
    }
    let like = digits || (groups.len() >= 4 && groups.iter().take(4).all(|n| *n == 4));
    (like && (!listed(chars, start, end, &[groups[0], groups[groups.len() - 1]]) || (!digits && cards_beside(chars, start, end))))
        || (alone(chars, start, end) && !beside(chars, start, end) && !(groups.len() > 2 && run.cuts(length).all(|(_, gap)| gap.line)))
}

/// How far the lines around a number are looked at, in characters.
const AROUND: usize = 1200;

/// Whether the lines from `start` to `end` hold nothing else.
fn alone(chars: &[char], start: usize, end: usize) -> bool {
    let ended = |c: &char| matches!(c, '\n' | '\r');
    let blank = |c: &char| c.is_whitespace() || crate::text::is_invisible(*c);
    chars[..start].iter().rev().take(AROUND).take_while(|c| !ended(c)).all(blank) && chars[end..].iter().take(AROUND).take_while(|c| !ended(c)).all(blank)
}

/// How many of the `near` lines above and below what stands from `start` to
/// `end`, on each side, are rows of figures: so many numbers or more (`least`)
/// of so many digits (`size`; 0: any), with no card's number nor account's in
/// them. A line too long to be a row is none.
fn rows_beside(chars: &[char], start: usize, end: usize, near: usize, (size, least): (usize, usize)) -> usize {
    let row = |line: &&[char]| {
        let words: Vec<&[char]> = line.split(|c| c.is_whitespace() || *c == '-').filter(|w| !w.is_empty()).collect();
        let figure = |word: &&&[char]| (size == 0 || word.len() == size) && word.iter().all(char::is_ascii_digit);
        let figures: Vec<&[char]> = words.iter().filter(figure).copied().collect();
        let account = |word: &&[char]| word.iter().any(char::is_ascii_digit) && word.iter().any(|c| c.is_alphabetic());
        // A card's number or a social security number from one of its figures on.
        let number = |from: usize| {
            let mut digits = String::new();
            figures[from..].iter().any(|figure| {
                digits.extend(*figure);
                (matches!(digits.len(), 15 | 16 | 19) && matches!(digits.as_bytes()[0], b'2'..=b'6') && luhn(&digits)) || (digits.len() == 15 && nir_checks(&digits))
            })
        };
        figures.len() >= least && !words.iter().any(account) && !(0..figures.len()).any(number)
    };
    let ended = |c: &char| matches!(c, '\n' | '\r');
    let blank = |line: &&[char]| line.iter().all(|c| c.is_whitespace());
    // What the look cuts at its far end is no whole line: left out, as the line the number is on.
    let above = &chars[start.saturating_sub(AROUND)..start];
    let whole = usize::from(start > AROUND);
    let above: Vec<&[char]> = above.split(ended).skip(whole).collect();
    let above = above.iter().rev().skip(1).copied().filter(|l| !blank(l)).take(near).filter(row).count();
    let below: Vec<&[char]> = chars[end..(end + AROUND).min(chars.len())].split(ended).collect();
    let known = if chars.len() - end > AROUND { below.len() - 1 } else { below.len() };
    above + below[..known].iter().skip(1).copied().filter(|l| !blank(l)).take(near).filter(row).count()
}

/// Whether the single digits from `start` to `end` belong to a longer series
/// of them on their line than one card's or two numbers' side by side: scores,
/// marks, a scale; never the figures of an account set so before them, nor what
/// begins the series (its key is right: a card, then its expiry).
fn in_series(chars: &[char], start: usize, end: usize) -> bool {
    const MOST: usize = 60;
    let one = |at: usize| chars.get(at).is_some_and(char::is_ascii_digit) && !chars.get(at + 1).is_some_and(|c| c.is_alphanumeric()) && (at == 0 || !chars[at - 1].is_alphanumeric());
    let on_line = |c: &&char| c.is_whitespace() && !matches!(c, '\n' | '\r');
    let first = start - chars[..start].iter().rev().take(AROUND).take_while(on_line).count();
    if first == 0 || !one(first - 1) {
        return false;
    }
    let mut length = chars[start..end].iter().filter(|c| c.is_ascii_digit()).count();
    let mut at = end;
    while length < MOST {
        at += chars[at..].iter().take(AROUND).take_while(on_line).count();
        if !one(at) {
            break;
        }
        (at, length) = (at + 1, length + 1);
    }
    let mut at = start;
    while length < MOST {
        let blanks = chars[..at].iter().rev().take(AROUND).take_while(on_line).count();
        let before = (at - blanks).checked_sub(1);
        if before.is_some_and(|before| chars[before].is_ascii_uppercase()) {
            return false;
        }
        let Some(before) = before.filter(|before| one(*before)) else { break };
        (at, length) = (before, length + 1);
    }
    length > 19 && !(30..=32).contains(&length)
}

/// Whether the line of what goes from `start` to `end` is a row of a table: its
/// label, if any, then figures of four digits alone, one more at least than a
/// card's. No row: a card then its expiry (a month and its year whatever
/// follows, a year last on its line), nor one beside another card.
fn in_a_row(chars: &[char], start: usize, end: usize) -> bool {
    let on_line = |c: &&char| !matches!(c, '\n' | '\r');
    let from = start - chars[..start].iter().rev().take(AROUND).take_while(on_line).count();
    let to = end + chars[end..].iter().take(AROUND).take_while(on_line).count();
    let words = |side: &[char]| -> Vec<String> { side.split(|c| c.is_whitespace() || crate::text::is_invisible(*c)).filter(|w| !w.is_empty()).map(|w| w.iter().collect()).collect() };
    let four = |word: &&String| word.len() == 4 && word.bytes().all(|b| b.is_ascii_digit());
    let (before, after) = (words(&chars[from..start]), words(&chars[end..to]));
    let figures = before.iter().rev().take_while(four).count();
    let (label, before) = before.split_at(before.len() - figures);
    let card = |four: Option<&[String]>| four.map(<[String]>::concat).is_some_and(|number| matches!(number.as_bytes()[0], b'2'..=b'6') && luhn(&number));
    let month = after.first().is_some_and(|word| word.split_at_checked(2).is_some_and(|(month, year)| ("01".."13").contains(&month) && ("10".."46").contains(&year)));
    let year = after.len() == 1 && ("2026".."2046").contains(&after[0].as_str());
    figures + after.len() > 0 && after.iter().all(|word| four(&word)) && !label.iter().any(|word| word.contains(|c: char| c.is_ascii_digit())) && !month && !year && !card(before.len().checked_sub(4).map(|at| &before[at..])) && !card(after.get(..4))
}

/// Whether a number stands just before `start` or just after `end`, blanks aside.
fn beside(chars: &[char], start: usize, end: usize) -> bool {
    let before = chars[..start].iter().rev().find(|c| !c.is_whitespace() && !crate::text::is_invisible(**c));
    before.is_some_and(char::is_ascii_digit) || chars.get(gap(chars, end, &[]).end).is_some_and(char::is_ascii_digit)
}

/// Whether two numbers in a row, each of as many digits as `like` says, stand
/// just before `start` or just after `end`: a list. One alone is none (a card's
/// expiry, a year), nor is one that ends a date.
fn listed(chars: &[char], start: usize, end: usize, like: &[usize]) -> bool {
    const LONGEST: usize = 20;
    let blank = |c: &char| c.is_whitespace() || crate::text::is_invisible(*c);
    let after = {
        let mut at = end;
        (0..2).all(|_| {
            let from = gap(chars, at, &['-']).end;
            let long = chars[from..].iter().take(LONGEST).take_while(|c| c.is_ascii_digit()).count();
            at = from + long;
            like.contains(&long)
        })
    };
    let mut at = start;
    after
        || (0..2).all(|_| {
            let to = at - chars[..at].iter().rev().take_while(|c| blank(c)).count();
            let long = chars[..to].iter().rev().take(LONGEST).take_while(|c| c.is_ascii_digit()).count();
            at = to - long;
            like.contains(&long) && !(at > 0 && matches!(chars[at - 1], '/' | '-' | '.'))
        })
}

/// Whether every number of four digits beside a card's four belongs to
/// another card: cards one below the other, four digits a line.
fn cards_beside(chars: &[char], start: usize, end: usize) -> bool {
    // More of them: a column of figures.
    const MOST: usize = 16;
    let digits = |from: usize| chars[from..].iter().take(5).take_while(|c| c.is_ascii_digit()).count();
    let mut after = Vec::new();
    let mut at = gap(chars, end, &[]).end;
    while after.len() <= MOST && digits(at) == 4 {
        after.push(at);
        at = gap(chars, at + 4, &[]).end;
    }
    let mut before = Vec::new();
    let mut at = start;
    while before.len() <= MOST {
        let blanks = chars[..at].iter().rev().take_while(|c| c.is_whitespace() || crate::text::is_invisible(**c)).count();
        let Some(from) = (at - blanks).checked_sub(4).filter(|from| blanks > 0 && digits(*from) == 4 && (*from == 0 || !chars[*from - 1].is_alphanumeric())) else { break };
        before.push(from);
        at = from;
    }
    before.reverse();
    let cards = |all: &[usize]| all.len() < MOST && all.len().is_multiple_of(4) && all.chunks(4).all(|four| matches!(chars[four[0]], '2'..='6') && luhn(&four.iter().flat_map(|at| &chars[*at..at + 4]).collect::<String>()));
    cards(&before) && cards(&after)
}

/// Whether a day of this century starts at `start`, year-month-day with its hyphens.
fn day_at(chars: &[char], start: usize) -> bool {
    let Some(written) = chars.get(start..start + 10) else { return false };
    let day: String = written.iter().collect();
    day.starts_with("20") && written[4] == '-' && written[7] == '-' && !chars.get(start + 10).is_some_and(char::is_ascii_digit) && day.parse::<jiff::civil::Date>().is_ok()
}

/// Whether `start` stands in an id as programs make them, hexadecimal, 8-4-4-4-12
/// (a task's, an event's, a contact's): about one in ten thousand holds sixteen
/// digits with a card's key, and what it names could then not be asked for. Or in one
/// of Sioul's own, `sioul-<the seconds>-<16 hexadecimal digits>` (`vdir::new_name`).
fn in_an_id(chars: &[char], start: usize) -> bool {
    const LONG: usize = 36;
    if in_our_id(chars, start) {
        return true;
    }
    let part = |c: &char| c.is_ascii_hexdigit() || *c == '-';
    let from = start - chars[..start].iter().rev().take(LONG).take_while(|c| part(c)).count();
    let Some(id) = chars.get(from..from + LONG) else { return false };
    let shaped = id.iter().enumerate().all(|(i, c)| if matches!(i, 8 | 13 | 18 | 23) { *c == '-' } else { c.is_ascii_hexdigit() });
    let apart = |c: Option<&char>| !c.is_some_and(|c| c.is_alphanumeric() || *c == '-');
    start < from + LONG && shaped && apart(from.checked_sub(1).and_then(|before| chars.get(before))) && apart(chars.get(from + LONG))
}

/// The last part of an id Sioul made: sixteen hexadecimal digits after its name and its seconds.
fn in_our_id(chars: &[char], start: usize) -> bool {
    let back = |to: usize, take: fn(&char) -> bool| to - chars[..to].iter().rev().take(16).take_while(|c| take(c)).count();
    let Some(seconds_end) = start.checked_sub(1).filter(|&dash| chars[dash] == '-') else { return false };
    let seconds = back(seconds_end, char::is_ascii_hexdigit);
    seconds < seconds_end && chars[..seconds].ends_with(&['s', 'i', 'o', 'u', 'l', '-']) && chars.get(start..start + 16).is_some_and(|last| last.iter().all(char::is_ascii_hexdigit)) && !chars.get(start + 16).is_some_and(|c| c.is_alphanumeric() || *c == '-')
}

fn luhn(digits: &str) -> bool {
    let sum: u32 = digits
        .chars()
        .rev()
        .filter_map(|c| c.to_digit(10))
        .enumerate()
        .map(|(i, d)| if i % 2 == 1 { if d * 2 > 9 { d * 2 - 9 } else { d * 2 } } else { d })
        .sum();
    sum.is_multiple_of(10)
}

/// A French social security number (NIR): 15 characters, the first 1, 2, 7
/// or 8, the last two its key, 97 less the first thirteen modulo 97; Corsica's
/// departments, 2A and 2B, count as 19 and 18 in the key.
pub fn nir_at(chars: &[char], start: usize) -> Option<(usize, String)> {
    if !matches!(chars.get(start), Some('1' | '2' | '7' | '8')) || in_an_id(chars, start) {
        return None;
    }
    let run = run(chars, start, |c| c.is_ascii_digit() || c == 'A' || c == 'B', 15);
    let end = run.ends.iter().find(|(_, length)| *length == 15)?.0;
    // On several lines, further apart than one blank or with hyphens: where it is printed apart, or one character at a time;
    // cut otherwise, with a month of birth in it, and alone on its lines when it takes several.
    let ones = run.ones(15);
    let printed = ones || run.cuts(15).all(|(at, _)| [1, 3, 5, 7, 10, 13].contains(at));
    let blanks = run.cuts(15).all(|(_, gap)| gap.single && !gap.marked && !gap.line);
    let born = matches!(run.kept[3..5].parse(), Ok(1..=12));
    if (ones && in_series(chars, start, end)) || !printed && !blanks && !(born && (!run.lines(15) || alone(chars, start, end))) {
        return None;
    }
    nir_checks(&run.kept).then(|| (end, NIR.to_string()))
}

/// Whether fifteen characters are a social security number, its key right.
fn nir_checks(kept: &str) -> bool {
    if !kept.starts_with(['1', '2', '7', '8']) {
        return false;
    }
    let digits = match &kept[5..7] {
        "2A" => format!("{}19{}", &kept[..5], &kept[7..]),
        "2B" => format!("{}18{}", &kept[..5], &kept[7..]),
        _ => kept.to_string(),
    };
    let (Ok(number), Ok(key)) = (digits[..13].parse::<u64>(), digits[13..].parse::<u64>()) else { return false };
    97 - number % 97 == key
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(text: &str) -> Option<String> {
        card_at(&text.chars().collect::<Vec<char>>(), 0).map(|(_, hidden)| hidden)
    }

    /// A task's own id is never a card's number, whatever its digits: hidden,
    /// an agent could neither read nor change that task. The number alone is.
    #[test]
    fn an_id_is_no_card() {
        let id = "a3f04111-1111-1111-1111-0c9d5e7f1a2b";
        assert!(luhn("4111111111111111"));
        let at = |text: &str, from: usize| card_at(&text.chars().collect::<Vec<char>>(), from).map(|(_, mask)| mask);
        for text in [id.to_string(), format!("task/{id}, then"), format!("({id})")] {
            let from = text.find("4111").unwrap();
            assert_eq!(at(&text, from), None, "{text}");
        }
        assert!(at("4111-1111-1111-1111", 0).is_some());
        // Sioul's own ids, whose last sixteen digits are now and then all decimal.
        let ours = "sioul:task/sioul-69581c3f-4111111111111111";
        assert_eq!(at(ours, ours.find("4111").unwrap()), None);
        for other in ["sioul-4111111111111111", "other-69581c3f-4111111111111111", "sioul-69581c3f 4111111111111111", "sioul-69581c3f-4111111111111111-2"] {
            assert!(at(other, other.find("4111").unwrap()).is_some(), "{other}");
        }
        assert!(at("a3f0 4111-1111-1111-1111 0c9d5e7f1a2b", 5).is_some(), "no id: a card between two words");
    }

    /// A letter's id, a day then eight digits that make Luhn's key right, is
    /// no card's number (an agent's address for it was masked, seen on CI on
    /// 15 December 2026), nor are two days side by side; a card's number is
    /// hidden however it is grouped, from Mastercard's 2221 too.
    #[test]
    fn a_day_begins_no_card_s_number() {
        assert!(luhn("2026121512345679") && luhn("2026121520261223"), "both would pass for a card");
        assert_eq!(card("2026-12-15-12345679"), None);
        assert_eq!(card("2026-12-15 2026-12-23"), None);
        for number in ["4111 1111 1111 1111", "4111-1111-1111-1111", "4111111111111111"] {
            assert_eq!(card(number).as_deref(), Some("[card …1111]"), "{number}");
        }
        assert_eq!(card("2221 0000 0000 0009").as_deref(), Some("[card …0009]"));
        // Set in four blocks, a line each: hidden; numbers one below another: a list.
        assert_eq!(card("4111\n1111\n1111\n1111\nThanks").as_deref(), Some("[card …1111]"));
        assert_eq!(card("41111\n11111\n111111"), None);
        assert_eq!(iban_at(&"FR76\n3000\n6000\n0112\n3456\n7890\n189\nThanks".chars().collect::<Vec<char>>(), 0), Some((33, "[IBAN …0189]".to_string())));
        // Not a day: no exception.
        assert_eq!(card("2026-1215-1234-5679").as_deref(), Some("[card …5679]"));
    }
}
