// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A filled field's appearance (ISO 32000, 12.7.4.3): what readers that do
//! not draw fields themselves show, and what flattening puts on the page.
//! Drawn in Helvetica, one of PDF's standard fonts (no file to embed), in
//! its Western European encoding (WinAnsi: French and the other Latin-1
//! languages; another letter is drawn "?", and readers that redraw fields
//! from `NeedAppearances` show it): at the size and colour the field's
//! default appearance (`/DA`) says, fitted when it says "auto" (0), in
//! boxes for a comb field, on lines for a multi-line one, aligned as its
//! `/Q` says, turned as its widget is (`/MK /R`).

use lopdf::{Dictionary, Object, ObjectId, Stream, dictionary};

/// The space kept inside a field's box, in points, as Acrobat keeps it.
const PADDING: f32 = 2.0;
/// Helvetica's ascent and descent, in thousandths of its size.
const ASCENT: f32 = 0.718;
const DESCENT: f32 = 0.207;
/// The name the drawn appearances give their font.
pub(crate) const FONT: &str = "SioulHelv";
pub(crate) const SYMBOLS: &str = "SioulZaDb";

/// How the field's default appearance (`/DA`) asks text drawn: a size (0, fitted), a colour.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Look {
    pub size: f32,
    /// The colour's operator with its numbers ("0 g", "0 0 0.5 rg").
    pub colour: String,
    pub quadding: i64,
}

/// A default appearance read: the number before `Tf`, the last colour set.
pub(crate) fn look_of(da: &str, quadding: i64) -> Look {
    let words: Vec<&str> = da.split_whitespace().collect();
    let mut size = 0.0;
    let mut colour = "0 g".to_string();
    for (i, word) in words.iter().enumerate() {
        let operands = |n: usize| -> Option<String> {
            let from = i.checked_sub(n)?;
            let numbers = &words[from..i];
            numbers.iter().all(|w| w.parse::<f32>().is_ok()).then(|| numbers.join(" "))
        };
        match *word {
            "Tf" => size = i.checked_sub(1).and_then(|j| words[j].parse::<f32>().ok()).unwrap_or(0.0),
            "g" => colour = operands(1).map_or(colour, |n| format!("{n} g")),
            "rg" => colour = operands(3).map_or(colour, |n| format!("{n} rg")),
            "k" => colour = operands(4).map_or(colour, |n| format!("{n} k")),
            _ => {}
        }
    }
    Look { size: size.max(0.0), colour, quadding }
}

/// A character in WinAnsi, Helvetica's encoding here: Latin-1 and the
/// Windows additions (€, œ, typographic quotes, dashes); a narrow space as
/// a no-break space; anything else "?".
pub(crate) fn win_ansi(c: char) -> u8 {
    match c {
        ' '..='~' => c as u8,
        '\u{a0}'..='\u{ff}' => c as u32 as u8,
        '\t' => b' ',
        '\u{202f}' | '\u{2007}' | '\u{2009}' => 0xa0,
        '€' => 0x80,
        '‚' => 0x82,
        'ƒ' => 0x83,
        '„' => 0x84,
        '…' => 0x85,
        '†' => 0x86,
        '‡' => 0x87,
        'ˆ' => 0x88,
        '‰' => 0x89,
        'Š' => 0x8a,
        '‹' => 0x8b,
        'Œ' => 0x8c,
        'Ž' => 0x8e,
        '\u{2018}' => 0x91,
        '\u{2019}' => 0x92,
        '\u{201c}' => 0x93,
        '\u{201d}' => 0x94,
        '•' => 0x95,
        '–' => 0x96,
        '—' => 0x97,
        '˜' => 0x98,
        '™' => 0x99,
        'š' => 0x9a,
        '›' => 0x9b,
        'œ' => 0x9c,
        'ž' => 0x9e,
        'Ÿ' => 0x9f,
        _ => b'?',
    }
}

/// Helvetica's width of a WinAnsi byte, in thousandths of the size
/// (Adobe's metrics of the standard fonts).
pub(crate) fn width(byte: u8) -> u16 {
    const ASCII: [u16; 95] = [
        278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, // space to /
        556, 556, 556, 556, 556, 556, 556, 556, 556, 556, // digits
        278, 278, 584, 584, 584, 556, 1015, // : to @
        667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, // A to Z
        278, 278, 278, 469, 556, 333, // [ to `
        556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, // a to z
        334, 260, 334, 584, // { to ~
    ];
    match byte {
        32..=126 => ASCII[usize::from(byte - 32)],
        0x82 | 0x91 | 0x92 => 222,
        0x84 | 0x88 | 0x8b | 0x93 | 0x94 | 0x98 | 0x9b | 0xa1 | 0xa8 | 0xad | 0xaf | 0xb2 | 0xb3 | 0xb4 | 0xb8 | 0xb9 => 333,
        0x85 | 0x89 | 0x8c | 0x97 | 0x99 | 0xc6 => 1000,
        0x8a | 0x9f | 0xc0..=0xc5 | 0xc8..=0xcb | 0xdd | 0xde => 667,
        0x8e => 611,
        0x95 => 350,
        0x9a | 0x9e | 0xe7 | 0xfd | 0xff => 500,
        0x9c => 944,
        0xa0 | 0xb7 | 0xcc..=0xcf | 0xec..=0xef => 278,
        0xa6 => 260,
        0xa9 | 0xae => 737,
        0xaa => 370,
        0xac | 0xb1 | 0xd7 | 0xf7 => 584,
        0xb0 => 400,
        0xb6 => 537,
        0xba => 365,
        0xbc..=0xbe => 834,
        0xbf | 0xdf | 0xf8 => 611,
        0xc7 | 0xd0 | 0xd1 | 0xd9..=0xdc => 722,
        0xd2..=0xd6 | 0xd8 => 778,
        0xe6 => 889,
        _ => 556,
    }
}

/// A text's width in Helvetica at size 1, in points.
pub(crate) fn text_width(text: &[u8]) -> f32 {
    text.iter().map(|b| f32::from(width(*b))).sum::<f32>() / 1000.0
}

/// A text in WinAnsi, as a PDF literal string's inside.
fn literal(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + 2);
    out.push(b'(');
    for &b in bytes {
        if matches!(b, b'(' | b')' | b'\\') {
            out.push(b'\\');
        }
        out.push(b);
    }
    out.push(b')');
    out
}

fn n(v: f32) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() { "0".to_string() } else { s.to_string() }
}

/// A form XObject of the widget's size, turned as the widget is: its box
/// is the rectangle's size turned (the reader fits it to the rectangle,
/// ISO 32000, 12.5.5), its matrix the turn.
pub(crate) fn form(width: f32, height: f32, rotation: i64, content: Vec<u8>, resources: Dictionary) -> Stream {
    let (bw, bh) = if rotation % 180 == 90 { (height, width) } else { (width, height) };
    let matrix: [i64; 4] = match rotation {
        90 => [0, 1, -1, 0],
        180 => [-1, 0, 0, -1],
        270 => [0, -1, 1, 0],
        _ => [1, 0, 0, 1],
    };
    let mut stream = Stream::new(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Form",
            "FormType" => 1,
            "BBox" => vec![Object::Real(0.0), Object::Real(0.0), Object::Real(bw), Object::Real(bh)],
            "Matrix" => matrix.iter().map(|v| Object::Integer(*v)).chain([Object::Integer(0), Object::Integer(0)]).collect::<Vec<_>>(),
            "Resources" => resources,
        },
        content,
    );
    let _ = stream.compress();
    stream
}

/// The resources of an appearance drawn with Sioul's Helvetica.
pub(crate) fn font_resources(font: ObjectId) -> Dictionary {
    dictionary! { "Font" => dictionary! { FONT => font } }
}

/// Helvetica in WinAnsi, the font Sioul draws fields in (one per copy).
pub(crate) fn helvetica() -> Dictionary {
    dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding" }
}

/// ZapfDingbats, for a box's tick when the form drew none.
pub(crate) fn symbols() -> Dictionary {
    dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "ZapfDingbats" }
}

/// The lines of a text in a width at a size: its own lines, each cut
/// between words, a word too long cut where it must.
pub(crate) fn wrap(text: &[u8], room: f32, size: f32) -> Vec<Vec<u8>> {
    let mut lines = Vec::new();
    for paragraph in text.split(|b| *b == b'\n') {
        let mut line: Vec<u8> = Vec::new();
        for word in paragraph.split(|b| *b == b' ') {
            let tried: Vec<u8> = if line.is_empty() { word.to_vec() } else { [line.as_slice(), b" ", word].concat() };
            if text_width(&tried) * size <= room || line.is_empty() && text_width(word) * size <= room {
                line = tried;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            // A word longer than the line, cut where it must.
            let mut piece: Vec<u8> = Vec::new();
            for &b in word {
                if !piece.is_empty() && text_width(&[piece.as_slice(), &[b]].concat()) * size > room {
                    lines.push(std::mem::take(&mut piece));
                }
                piece.push(b);
            }
            line = piece;
        }
        lines.push(line);
    }
    lines
}

/// The appearance of a text field filled with `text`.
pub(crate) fn text(width: f32, height: f32, value: &str, look: &Look, multiline: bool, comb: u32, rotation: i64, font: ObjectId) -> Stream {
    let (bw, bh) = if rotation % 180 == 90 { (height, width) } else { (width, height) };
    let bytes: Vec<u8> = value.chars().filter(|c| multiline || *c != '\n').map(|c| if c == '\n' || c == '\r' { b'\n' } else { win_ansi(c) }).collect();
    let room = (bw - 2.0 * PADDING).max(1.0);
    let mut body = String::new();
    let mut runs: Vec<(f32, f32, Vec<u8>)> = Vec::new();
    let size;
    if comb > 0 {
        let cell = bw / comb as f32;
        size = if look.size > 0.0 { look.size } else { ((bh - 2.0 * PADDING) / 1.15).min(cell * 1.1).clamp(4.0, 12.0) };
        let y = bh / 2.0 - (ASCENT - DESCENT) / 2.0 * size;
        for (k, &b) in bytes.iter().take(comb as usize).enumerate() {
            let w = text_width(&[b]) * size;
            runs.push((k as f32 * cell + (cell - w) / 2.0, y, vec![b]));
        }
    } else if multiline {
        let mut chosen = if look.size > 0.0 { look.size } else { 12.0 };
        let mut lines = wrap(&bytes, room, chosen);
        while look.size <= 0.0 && chosen > 4.0 && lines.len() as f32 * chosen * 1.15 > bh - 2.0 * PADDING {
            chosen -= 0.5;
            lines = wrap(&bytes, room, chosen);
        }
        size = chosen;
        let leading = size * 1.15;
        for (k, line) in lines.into_iter().enumerate() {
            let y = bh - PADDING - ASCENT * size - k as f32 * leading;
            runs.push((aligned(&line, size, bw, look.quadding), y, line));
        }
    } else {
        let mut chosen = if look.size > 0.0 { look.size } else { ((bh - 2.0 * PADDING) / 1.15).clamp(4.0, 12.0) };
        let wide = text_width(&bytes);
        if look.size <= 0.0 && wide * chosen > room {
            chosen = (room / wide).max(4.0);
        }
        size = chosen;
        let y = bh / 2.0 - (ASCENT - DESCENT) / 2.0 * size;
        runs.push((aligned(&bytes, size, bw, look.quadding), y, bytes));
    }
    body.push_str(&format!("/Tx BMC\nq\n{} {} {} {} re W n\nBT\n/{FONT} {} Tf\n{}\n", n(1.0), n(1.0), n(bw - 2.0), n(bh - 2.0), n(size), look.colour));
    let mut content = body.into_bytes();
    for (x, y, run) in runs {
        content.extend_from_slice(format!("1 0 0 1 {} {} Tm\n", n(x), n(y)).as_bytes());
        content.extend_from_slice(&literal(&run));
        content.extend_from_slice(b" Tj\n");
    }
    content.extend_from_slice(b"ET\nQ\nEMC\n");
    form(width, height, rotation, content, font_resources(font))
}

/// Where a line starts in a box of `bw` points: left, centred or right (`/Q`).
fn aligned(line: &[u8], size: f32, bw: f32, quadding: i64) -> f32 {
    let w = text_width(line) * size;
    match quadding {
        1 => (bw - w) / 2.0,
        2 => bw - PADDING - w,
        _ => PADDING,
    }
}

/// The appearance of a list shown whole: its options one under the other,
/// those chosen on the blue Acrobat marks them with.
pub(crate) fn list(width: f32, height: f32, options: &[String], chosen: &[usize], look: &Look, rotation: i64, font: ObjectId) -> Stream {
    let (bw, bh) = if rotation % 180 == 90 { (height, width) } else { (width, height) };
    let size = if look.size > 0.0 { look.size } else { 10.0 };
    let leading = size * 1.15;
    let mut content = format!("/Tx BMC\nq\n{} {} {} {} re W n\n", n(1.0), n(1.0), n(bw - 2.0), n(bh - 2.0)).into_bytes();
    for (k, _) in options.iter().enumerate().filter(|(k, _)| chosen.contains(k)) {
        let top = bh - PADDING - k as f32 * leading;
        content.extend_from_slice(format!("0.6 0.75 0.86 rg\n{} {} {} {} re f\n", n(1.0), n(top - leading), n(bw - 2.0), n(leading)).as_bytes());
    }
    content.extend_from_slice(format!("BT\n/{FONT} {} Tf\n{}\n", n(size), look.colour).as_bytes());
    for (k, option) in options.iter().enumerate() {
        let bytes: Vec<u8> = option.chars().map(win_ansi).collect();
        let y = bh - PADDING - k as f32 * leading - ASCENT * size;
        content.extend_from_slice(format!("1 0 0 1 {} {} Tm\n", n(PADDING), n(y)).as_bytes());
        content.extend_from_slice(&literal(&bytes));
        content.extend_from_slice(b" Tj\n");
    }
    content.extend_from_slice(b"ET\nQ\nEMC\n");
    form(width, height, rotation, content, font_resources(font))
}

/// A box's two appearances when the form drew none: its tick (ZapfDingbats'
/// ✔), and nothing.
pub(crate) fn check(width: f32, height: f32, rotation: i64, symbols: ObjectId) -> (Stream, Stream) {
    let (bw, bh) = if rotation % 180 == 90 { (height, width) } else { (width, height) };
    let size = bw.min(bh) * 0.8;
    let w = 0.76 * size;
    let content = format!("q\n0 g\nBT\n/{SYMBOLS} {} Tf\n1 0 0 1 {} {} Tm\n(4) Tj\nET\nQ\n", n(size), n((bw - w) / 2.0), n(bh / 2.0 - 0.35 * size)).into_bytes();
    let on = form(width, height, rotation, content, dictionary! { "Font" => dictionary! { SYMBOLS => symbols } });
    let off = form(width, height, rotation, Vec::new(), Dictionary::new());
    (on, off)
}
