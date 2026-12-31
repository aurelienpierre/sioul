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
/// signs that show nothing, or one of `marks` (a hyphen) with no blank beside
/// it. What the text looks like decides, not how it is written.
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
}

/// The gap that starts at `at`.
pub(crate) fn gap(chars: &[char], at: usize, marks: &[char]) -> Gap {
    let (mut end, mut blanks, mut other, mut mark, mut line) = (at, 0, false, false, false);
    while let Some(&c) = chars.get(end) {
        if c.is_whitespace() && !mark {
            blanks += 1;
            line |= matches!(c, '\n' | '\r');
            other |= !matches!(c, ' ' | '\n' | '\u{a0}' | '\u{202f}' | '\u{2009}' | '\u{2007}');
        } else if blanks == 0 && !mark && marks.contains(&c) {
            mark = true;
        } else if !crate::text::is_invisible(c) {
            break;
        }
        end += 1;
    }
    Gap { end, shows: blanks > 0 || mark, single: blanks <= 1 && !other, line }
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
/// gap between them (`gap`; a hyphen too, when `hyphens`).
fn run(chars: &[char], start: usize, allowed: impl Fn(char) -> bool, hyphens: bool, most: usize) -> Run {
    let mut run = Run { kept: String::new(), ends: Vec::new(), cuts: Vec::new() };
    let marks: &[char] = if hyphens { &['-'] } else { &[] };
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
        let gap = gap(chars, i, marks);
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
/// check digits by mod 97. The longest form that checks out is taken. Its
/// first four characters parted, or its groups further apart than one blank:
/// only at its country's length, so that a row of a table is none by chance.
pub fn iban_at(chars: &[char], start: usize) -> Option<(usize, String)> {
    if !chars.get(start)?.is_ascii_uppercase() {
        return None;
    }
    let run = run(chars, start, |c| c.is_ascii_uppercase() || c.is_ascii_digit(), false, 34);
    let head = run.kept.as_bytes().get(..4)?;
    if !(head[1].is_ascii_uppercase() && head[2].is_ascii_digit() && head[3].is_ascii_digit()) {
        return None;
    }
    let whole = run.cuts(4).next().is_none();
    let known = iban_length(&run.kept[..2]);
    // On several lines, those only where an IBAN is printed apart, or one character a line.
    let printed = |length: usize| run.groups(length).iter().all(|n| *n == 1) || run.cuts(length).all(|(at, gap)| !gap.line || *at == 2 || at % 4 == 0);
    run.ends
        .iter()
        .rev()
        .filter(|(_, length)| *length >= 15 && ((whole && run.single(*length)) || (known == Some(*length) && printed(*length))))
        .map(|(end, length)| (*end, &run.kept[..*length]))
        .find(|(_, kept)| iban_checks(kept))
        .map(|(end, kept)| (end, format!("[IBAN …{}]", &kept[kept.len() - 4..])))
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
    if !matches!(chars.get(start), Some('2'..='6')) || day_at(chars, start) {
        return None;
    }
    let shaped = |digits: &str| match digits.len() {
        16 | 19 => true,
        15 => digits.starts_with("34") || digits.starts_with("37"),
        _ => false,
    };
    let run = run(chars, start, |c| c.is_ascii_digit(), true, 19);
    run.ends
        .iter()
        .rev()
        .filter(|(_, length)| shaped(&run.kept[..*length]))
        .find(|(end, length)| luhn(&run.kept[..*length]) && card_groups(chars, start, *end, &run, *length))
        .map(|(end, length)| (*end, format!("[card …{}]", &run.kept[length - 4..*length])))
}

/// Whether the groups a number shows can be a card's. One blank or hyphen
/// apart on one line: any, but years or numbers that count one by one (a
/// table's head, a month's calendar). Further apart: where a card is printed
/// apart, never in a table of such numbers (`in_table`), or one digit at a
/// time. On several lines: four fours, or one digit a line, with no number
/// like them beside: else a list or a table.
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
    if counts || years {
        return false;
    }
    let lines = run.cuts(length).filter(|(_, gap)| gap.line).count();
    let fours = groups.len() >= 4 && groups.iter().take(4).all(|n| *n == 4);
    let digits = groups.iter().all(|n| *n == 1);
    if lines == 0 {
        let printed: &[usize] = if length == 15 { &[4, 10] } else { &[4, 8, 12, 16] };
        return run.single(length) || digits || (run.cuts(length).all(|(at, _)| printed.contains(at)) && !in_table(chars, start, end));
    }
    (fours && length == 16 && lines == 3 && run.single(length)) || ((fours || digits) && !beside(chars, start, end, groups[0]))
}

/// Whether the line above or below what stands from `start` to `end` is a row
/// of four numbers of four digits, or more of them, with no card's number nor account's in it.
fn in_table(chars: &[char], start: usize, end: usize) -> bool {
    // Of a longer line, its start alone.
    const LOOKED: usize = 400;
    let row = |line: String| {
        let words: Vec<&str> = line.split_whitespace().collect();
        let four = |word: &&str| word.len() == 4 && word.bytes().all(|b| b.is_ascii_digit());
        let account = |word: &&str| word.contains(|c: char| c.is_ascii_digit()) && word.contains(char::is_alphabetic);
        let card = |four_words: &[&str]| four_words.iter().all(four) && matches!(four_words[0].as_bytes()[0], b'2'..=b'6') && luhn(&four_words.concat());
        words.iter().filter(|w| four(w)).count() >= 4 && !words.iter().any(|w| account(w)) && !words.windows(4).any(card)
    };
    let ended = |c: &&char| !matches!(c, '\n' | '\r');
    let mut above: Vec<char> = chars[..start].iter().rev().skip_while(ended).skip_while(|c| c.is_whitespace()).take_while(ended).take(LOOKED).copied().collect();
    above.reverse();
    row(above.into_iter().collect()) || row(chars[end..].iter().skip_while(ended).skip_while(|c| c.is_whitespace()).take_while(ended).take(LOOKED).collect())
}

/// Whether a number of `digits` digits stands just before `start` or just after `end`, blanks aside.
fn beside(chars: &[char], start: usize, end: usize, digits: usize) -> bool {
    let after = &chars[gap(chars, end, &[]).end..];
    let before = chars[..start].iter().rev().skip_while(|c| c.is_whitespace() || crate::text::is_invisible(**c));
    before.take_while(|c| c.is_ascii_digit()).take(digits + 1).count() == digits || after.iter().take_while(|c| c.is_ascii_digit()).take(digits + 1).count() == digits
}

/// Whether a day of this century starts at `start`, year-month-day with its hyphens.
fn day_at(chars: &[char], start: usize) -> bool {
    let Some(written) = chars.get(start..start + 10) else { return false };
    let day: String = written.iter().collect();
    day.starts_with("20") && written[4] == '-' && written[7] == '-' && !chars.get(start + 10).is_some_and(char::is_ascii_digit) && day.parse::<jiff::civil::Date>().is_ok()
}

fn luhn(digits: &str) -> bool {
    let sum: u32 = digits
        .chars()
        .rev()
        .filter_map(|c| c.to_digit(10))
        .enumerate()
        .map(|(i, d)| if i % 2 == 1 { if d * 2 > 9 { d * 2 - 9 } else { d * 2 } } else { d })
        .sum();
    sum % 10 == 0
}

/// A French social security number (NIR): 15 characters, the first 1, 2, 7
/// or 8, the last two its key, 97 less the first thirteen modulo 97; Corsica's
/// departments, 2A and 2B, count as 19 and 18 in the key.
pub fn nir_at(chars: &[char], start: usize) -> Option<(usize, String)> {
    if !matches!(chars.get(start), Some('1' | '2' | '7' | '8')) {
        return None;
    }
    let run = run(chars, start, |c| c.is_ascii_digit() || c == 'A' || c == 'B', false, 15);
    let end = run.ends.iter().find(|(_, length)| *length == 15)?.0;
    // Further apart than one blank: where it is printed apart, or one character at a time.
    if !run.single(15) && !run.groups(15).iter().all(|n| *n == 1) && !run.cuts(15).all(|(at, _)| [1, 3, 5, 7, 10, 13].contains(at)) {
        return None;
    }
    let kept = run.kept;
    let digits = match &kept[5..7] {
        "2A" => format!("{}19{}", &kept[..5], &kept[7..]),
        "2B" => format!("{}18{}", &kept[..5], &kept[7..]),
        _ => kept,
    };
    let number: u64 = digits[..13].parse().ok()?;
    let key: u64 = digits[13..].parse().ok()?;
    (97 - number % 97 == key).then(|| (end, NIR.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(text: &str) -> Option<String> {
        card_at(&text.chars().collect::<Vec<char>>(), 0).map(|(_, hidden)| hidden)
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
