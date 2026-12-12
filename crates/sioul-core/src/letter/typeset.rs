// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Text set for print (docs/letters.md, "The engine"): Liberation Sans in
//! four faces (regular, bold, italic, bold italic; SIL Open Font License
//! 1.1, `data/fonts/LICENSE-Liberation`), shaped with rustybuzz as krilla
//! draws it, hyphenated with Liang's patterns (`hypher`, French and English
//! only), and each paragraph broken into lines all together rather than one
//! after the other: among every way to break it, the one whose lines are the
//! most even (the sum of the squares of what each line leaves empty, plus a
//! cost per hyphen), then justified or left ragged.
//!
//! Liberation Sans 2.1.5, byte for byte as released, as the invoices':
//! Italic SHA-256 e5bae5c4…6948b0, Bold Italic 698da70f…91f1ee.

use krilla::Data;
use krilla::text::{Font, GlyphId, KrillaGlyph};
use std::cell::RefCell;
use std::collections::HashMap;

const REGULAR: &[u8] = include_bytes!("../../data/fonts/LiberationSans-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../../data/fonts/LiberationSans-Bold.ttf");
const ITALIC: &[u8] = include_bytes!("../../data/fonts/LiberationSans-Italic.ttf");
const BOLD_ITALIC: &[u8] = include_bytes!("../../data/fonts/LiberationSans-BoldItalic.ttf");

/// The cost of a line ending in a hyphen, against the cost of its empty room.
const HYPHEN_COST: f32 = 0.35;
/// Fewest characters a hyphen leaves before it and after it.
const BEFORE_HYPHEN: usize = 2;
const AFTER_HYPHEN: usize = 3;
/// The shortest word worth hyphenating.
const SHORTEST: usize = 6;

/// A face of the family.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Face {
    pub bold: bool,
    pub italic: bool,
}

impl Face {
    pub const REGULAR: Face = Face { bold: false, italic: false };
    pub const BOLD: Face = Face { bold: true, italic: false };

    fn index(self) -> usize {
        usize::from(self.bold) + 2 * usize::from(self.italic)
    }
}

/// Some text in one face.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub text: String,
    pub face: Face,
}

impl Run {
    pub fn new(text: impl Into<String>, face: Face) -> Run {
        Run { text: text.into(), face }
    }
}

/// The language whose rules break words, or none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hyphenation {
    None,
    French,
    English,
}

impl Hyphenation {
    pub fn of(language: &str, on: bool) -> Hyphenation {
        match (on, language) {
            (false, _) => Hyphenation::None,
            (true, "fr") => Hyphenation::French,
            (true, "en") => Hyphenation::English,
            _ => Hyphenation::None,
        }
    }
}

/// The four faces, for shaping and for the PDF, and the widths measured
/// during one render (kept by the caller, never between renders).
pub struct Fonts {
    pub(super) fonts: [Font; 4],
    faces: [rustybuzz::Face<'static>; 4],
    widths: RefCell<HashMap<(String, usize), f32>>,
}

impl Fonts {
    pub fn load() -> Result<Fonts, String> {
        let font = |data: &'static [u8]| Font::new(Data::from(data), 0).ok_or_else(|| "Liberation Sans does not read".to_string());
        let face = |data: &'static [u8]| rustybuzz::Face::from_slice(data, 0).ok_or_else(|| "Liberation Sans does not read".to_string());
        Ok(Fonts { fonts: [font(REGULAR)?, font(BOLD)?, font(ITALIC)?, font(BOLD_ITALIC)?], faces: [face(REGULAR)?, face(BOLD)?, face(ITALIC)?, face(BOLD_ITALIC)?], widths: RefCell::new(HashMap::new()) })
    }

    pub(super) fn font(&self, face: Face) -> Font {
        self.fonts[face.index()].clone()
    }

    fn face(&self, face: Face) -> &rustybuzz::Face<'static> {
        &self.faces[face.index()]
    }

    /// `text` as the font prints it: a character it lacks replaced by its
    /// nearest (a non-breaking hyphen by a hyphen, a narrow space by a
    /// non-breaking space), invisible ones and controls taken out.
    pub fn printable(&self, text: &str, face: Face) -> String {
        let shaper = self.face(face);
        text.chars()
            .filter_map(|c| match c {
                '\t' => Some(' '),
                '\u{00AD}' | '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{2060}' | '\u{FEFF}' | '\u{2066}'..='\u{2069}' | '\u{200E}' | '\u{200F}' => None,
                c if c.is_control() => None,
                c if shaper.glyph_index(c).is_some() => Some(c),
                '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2212}' => Some('-'),
                '\u{202F}' | '\u{2007}' => Some('\u{00A0}'),
                '\u{2000}'..='\u{200A}' | '\u{205F}' | '\u{3000}' => Some(' '),
                c => Some(c),
            })
            .collect()
    }

    /// The characters of `text` the face has no glyph for, once made printable.
    pub fn missing(&self, text: &str, face: Face) -> Vec<char> {
        let shaper = self.face(face);
        self.printable(text, face).chars().filter(|c| shaper.glyph_index(*c).is_none()).collect()
    }

    /// The glyphs of a printable text, shaped as krilla draws them.
    pub(super) fn glyphs(&self, text: &str, face: Face) -> Vec<KrillaGlyph> {
        let shaper = self.face(face);
        let units = shaper.units_per_em() as f32;
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(text);
        buffer.guess_segment_properties();
        let forward = matches!(buffer.direction(), rustybuzz::Direction::LeftToRight | rustybuzz::Direction::TopToBottom | rustybuzz::Direction::Invalid);
        let output = rustybuzz::shape(shaper, &[], buffer);
        let (infos, positions) = (output.glyph_infos(), output.glyph_positions());
        (0..output.len())
            .map(|i| {
                let start = infos[i].cluster as usize;
                let end = if forward { infos[i + 1..].iter().map(|g| g.cluster as usize).find(|c| *c > start) } else { infos[..i].iter().rev().map(|g| g.cluster as usize).find(|c| *c > start) }.unwrap_or(text.len());
                let p = positions[i];
                KrillaGlyph::new(GlyphId::new(infos[i].glyph_id), p.x_advance as f32 / units, p.x_offset as f32 / units, p.y_offset as f32 / units, p.y_advance as f32 / units, start..end.max(start), None)
            })
            .collect()
    }

    /// The width of `text` at one point, in points.
    fn em(&self, text: &str, face: Face) -> f32 {
        let key = (text.to_string(), face.index());
        if let Some(w) = self.widths.borrow().get(&key) {
            return *w;
        }
        let shaper = self.face(face);
        let units = shaper.units_per_em() as f32;
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(&self.printable(text, face));
        buffer.guess_segment_properties();
        let output = rustybuzz::shape(shaper, &[], buffer);
        let w = output.glyph_positions().iter().map(|p| p.x_advance as f32).sum::<f32>() / units;
        self.widths.borrow_mut().insert(key, w);
        w
    }

    /// The width of `text` in `face` at `size` points, in points.
    pub fn width(&self, text: &str, face: Face, size: f32) -> f32 {
        self.em(text, face) * size
    }

    fn runs_width(&self, runs: &[Run], size: f32) -> f32 {
        runs.iter().map(|r| self.width(&r.text, r.face, size)).sum()
    }
}

/// Where a word may be broken, by byte offsets in it: after a syllable
/// (a hyphen is added) or after a hyphen it has (none added). A word with a
/// digit, an @, a slash or a dot inside (a postcode, a reference, a web or
/// mail address) is never broken; nor is a short one, nor one in capitals.
pub fn break_points(word: &str, hyphenation: Hyphenation) -> Vec<(usize, bool)> {
    let inner = word.trim_end_matches(|c: char| !c.is_alphanumeric());
    if inner.chars().any(|c| c.is_ascii_digit() || matches!(c, '@' | '/' | '\\' | '_' | ':' | '=' | '.' | '#')) {
        return Vec::new();
    }
    let mut out = Vec::new();
    // After a hyphen the word has, between letters: "peut-être".
    let chars: Vec<(usize, char)> = word.char_indices().collect();
    for w in chars.windows(3) {
        if w[1].1 == '-' && w[0].1.is_alphabetic() && w[2].1.is_alphabetic() {
            out.push((w[2].0, false));
        }
    }
    let lang = match hyphenation {
        Hyphenation::None => return out,
        Hyphenation::French => hypher::Lang::French,
        Hyphenation::English => hypher::Lang::English,
    };
    // Each run of letters long enough, on its own ("l'administration": "administration").
    let mut start: Option<usize> = None;
    let mut segments = Vec::new();
    for (i, c) in word.char_indices().chain(std::iter::once((word.len(), ' '))) {
        match (c.is_alphabetic(), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                segments.push((s, i));
                start = None;
            }
            _ => {}
        }
    }
    for (s, e) in segments {
        let segment = &word[s..e];
        if segment.chars().count() < SHORTEST || segment.chars().all(|c| !c.is_lowercase()) {
            continue;
        }
        let mut at = s;
        let syllables: Vec<&str> = hypher::hyphenate_bounded(segment, lang, BEFORE_HYPHEN, AFTER_HYPHEN).collect();
        for syllable in syllables.iter().take(syllables.len().saturating_sub(1)) {
            at += syllable.len();
            out.push((at, true));
        }
    }
    out.sort_unstable();
    out.dedup_by_key(|p| p.0);
    out
}

/// What may follow a piece of a paragraph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum After {
    /// A space: a line may end here, the space then gone.
    Space,
    /// Inside a word, where a hyphen is added if the line ends here.
    Hyphen,
    /// Inside a word, after a hyphen it has, or a cut of a word too long for any line.
    Joint,
    /// The paragraph's end.
    End,
}

#[derive(Debug, Clone)]
struct Piece {
    runs: Vec<Run>,
    width: f32,
    after: After,
}

/// One line set: each run with its place from the line's left edge, in points.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Line {
    pub runs: Vec<(f32, Run)>,
    /// Its width as set (the line's width when justified).
    pub width: f32,
    /// Whether a space comes before each run (a word's start), for reading the line back.
    pub spaced: Vec<bool>,
}

impl Line {
    /// Its text, as read: its runs, a space before each word.
    pub fn text(&self) -> String {
        let mut out = String::new();
        for (i, (_, run)) in self.runs.iter().enumerate() {
            if i > 0 && self.spaced.get(i).copied().unwrap_or(false) {
                out.push(' ');
            }
            out.push_str(&run.text);
        }
        out
    }
}

/// How a paragraph is set.
#[derive(Debug, Clone, Copy)]
pub struct Setting {
    pub width: f32,
    pub size: f32,
    pub justify: bool,
    pub hyphenation: Hyphenation,
}

/// The words of a paragraph, each as runs; spaces and line breaks of the text split them.
fn words(runs: &[Run]) -> Vec<Vec<Run>> {
    let mut out: Vec<Vec<Run>> = Vec::new();
    let mut word: Vec<Run> = Vec::new();
    for run in runs {
        for c in run.text.chars() {
            if c == ' ' || c == '\n' || c == '\t' {
                if !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
                continue;
            }
            match word.last_mut() {
                Some(last) if last.face == run.face => last.text.push(c),
                _ => word.push(Run::new(c.to_string(), run.face)),
            }
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

/// The runs of a word between two byte offsets of its text.
fn slice(word: &[Run], from: usize, to: usize) -> Vec<Run> {
    let mut out = Vec::new();
    let mut at = 0;
    for run in word {
        let (start, end) = (at, at + run.text.len());
        at = end;
        let (a, b) = (from.max(start), to.min(end));
        if a < b {
            out.push(Run::new(&run.text[a - start..b - start], run.face));
        }
    }
    out
}

/// The paragraph's pieces: its words cut where they may break, a piece
/// wider than a line cut where it must.
fn pieces(fonts: &Fonts, runs: &[Run], setting: &Setting) -> Vec<Piece> {
    let mut out = Vec::new();
    for word in words(runs) {
        let text: String = word.iter().map(|r| r.text.as_str()).collect();
        let mut cuts: Vec<(usize, After)> = break_points(&text, setting.hyphenation).into_iter().map(|(at, hyphen)| (at, if hyphen { After::Hyphen } else { After::Joint })).collect();
        cuts.push((text.len(), After::Space));
        let mut from = 0;
        for (to, after) in cuts {
            if to <= from {
                continue;
            }
            let part = slice(&word, from, to);
            let width = fonts.runs_width(&part, setting.size);
            if width <= setting.width {
                out.push(Piece { runs: part, width, after });
            } else {
                // Wider than any line (a long web address): as many characters as fit, then the rest.
                let mut line: Vec<Run> = Vec::new();
                for run in &part {
                    for c in run.text.chars() {
                        let mut tried = line.clone();
                        match tried.last_mut() {
                            Some(last) if last.face == run.face => last.text.push(c),
                            _ => tried.push(Run::new(c.to_string(), run.face)),
                        }
                        if fonts.runs_width(&tried, setting.size) > setting.width && !line.is_empty() {
                            let width = fonts.runs_width(&line, setting.size);
                            out.push(Piece { runs: std::mem::take(&mut line), width, after: After::Joint });
                            line.push(Run::new(c.to_string(), run.face));
                        } else {
                            line = tried;
                        }
                    }
                }
                let width = fonts.runs_width(&line, setting.size);
                out.push(Piece { runs: line, width, after });
            }
            from = to;
        }
    }
    if let Some(last) = out.last_mut() {
        last.after = After::End;
    }
    out
}

/// A paragraph set on lines no wider than `setting.width`: broken all
/// together, the most even lines, then justified (all but its last line)
/// or ragged. An empty paragraph gives one empty line.
pub fn set(fonts: &Fonts, runs: &[Run], setting: &Setting) -> Vec<Line> {
    let pieces = pieces(fonts, runs, setting);
    if pieces.is_empty() {
        return vec![Line::default()];
    }
    let size = setting.size;
    let space = fonts.width(" ", Face::REGULAR, size);
    let hyphen_of = |p: &Piece| fonts.width("-", p.runs.last().map_or(Face::REGULAR, |r| r.face), size);
    let n = pieces.len();
    // best[j]: the least cost of the lines before piece j, and where the last of them starts.
    let mut best: Vec<(f32, usize)> = vec![(f32::INFINITY, 0); n + 1];
    best[0] = (0.0, 0);
    for j in 1..=n {
        let last = &pieces[j - 1];
        // A line can only end after a space, a hyphen point, a joint, or the end.
        let mut natural = 0.0;
        for i in (0..j).rev() {
            // The line of pieces i..j.
            natural += pieces[i].width;
            if i < j - 1 && pieces[i].after == After::Space {
                natural += space;
            }
            let ending = if last.after == After::Hyphen { hyphen_of(last) } else { 0.0 };
            let used = natural + ending;
            if used > setting.width && i < j - 1 {
                break;
            }
            if best[i].0.is_infinite() {
                continue;
            }
            let room = (setting.width - used).max(0.0) / setting.width;
            let mut cost = if last.after == After::End { 0.0 } else { room * room * 10.0 };
            if last.after == After::Hyphen {
                cost += HYPHEN_COST;
                // Two hyphens running: dearer.
                if i > 0 && pieces[i - 1].after == After::Hyphen {
                    cost += HYPHEN_COST;
                }
            }
            if used > setting.width {
                cost += 1000.0;
            }
            let total = best[i].0 + cost;
            if total < best[j].0 {
                best[j] = (total, i);
            }
        }
    }
    // The breaks, from the end.
    let mut spans = Vec::new();
    let mut j = n;
    while j > 0 {
        let i = best[j].1;
        spans.push((i, j));
        j = i;
    }
    spans.reverse();
    spans
        .into_iter()
        .map(|(i, j)| {
            let line = &pieces[i..j];
            let last = &pieces[j - 1];
            let gaps = line[..line.len() - 1].iter().filter(|p| p.after == After::Space).count();
            let ending = if last.after == After::Hyphen { hyphen_of(last) } else { 0.0 };
            let natural: f32 = line.iter().map(|p| p.width).sum::<f32>() + gaps as f32 * space + ending;
            let stretch = if setting.justify && last.after != After::End && gaps > 0 && natural < setting.width { (setting.width - natural) / gaps as f32 } else { 0.0 };
            let mut x = 0.0;
            let mut out = Line::default();
            let mut spaced = false;
            for (k, piece) in line.iter().enumerate() {
                for run in &piece.runs {
                    let w = fonts.width(&run.text, run.face, size);
                    // Runs of one face that follow without a gap join, so that they are shaped together.
                    match out.runs.last_mut() {
                        Some((at, prev)) if !spaced && prev.face == run.face && (*at + fonts.width(&prev.text, prev.face, size) - x).abs() < 0.01 => prev.text.push_str(&run.text),
                        _ => {
                            out.runs.push((x, run.clone()));
                            out.spaced.push(spaced);
                        }
                    }
                    spaced = false;
                    x += w;
                }
                if k + 1 < line.len() && piece.after == After::Space {
                    x += space + stretch;
                    spaced = true;
                }
            }
            if last.after == After::Hyphen {
                let face = last.runs.last().map_or(Face::REGULAR, |r| r.face);
                match out.runs.last_mut() {
                    Some((_, prev)) if prev.face == face => prev.text.push('-'),
                    _ => {
                        out.runs.push((x, Run::new("-", face)));
                        out.spaced.push(false);
                    }
                }
                x += ending;
            }
            out.width = x;
            out
        })
        .collect()
}
