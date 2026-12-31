// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Your own window envelopes (docs/letters.md, "An envelope of your own"):
//! a sheet to print, whose numbers show through the window; what always
//! shows through it, read there and typed in Letters ▸ ⚙; and the envelope
//! that makes, beside the format's own (`[letters.envelopes.<id>]`).

use super::format::{Envelope, Format};
use super::layout::{Mark, pt};
use super::pdf::Alone;
use super::typeset::{Face, Fonts};
use crate::i18n::Translator;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// An envelope as its window was measured: what always shows of the sheet,
/// wherever it slides, in millimetres from the sheet's left and top edges.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnEnvelope {
    pub name: String,
    /// The paper it was measured with: "a4", "letter".
    pub paper: String,
    /// Into how many parts the sheet is folded: 3, 2, or 1 when it goes flat.
    pub folded: u32,
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

/// Kept clear inside what always shows.
const CLEAR: f32 = 2.0;
/// How much further the window may show once the sheet slid, beside and above: as the
/// envelopes measured by their makers' sheets (docs/letters.md, "Country formats").
const SLIDE: (f32, f32) = (15.0, 12.0);
/// The least a window may show of an address: a line of 9 pt, and a name.
const LEAST: (u32, u32) = (30, 10);
/// The ids an envelope of your own never takes.
const TAKEN: [&str; 4] = ["dl", "c5", "us10", "none"];

impl OwnEnvelope {
    /// The paper it was measured with, A4 unless it says US Letter.
    pub fn paper(&self) -> &str {
        if self.paper == "letter" { "letter" } else { "a4" }
    }

    /// The envelope it makes, as a format's own are described.
    pub fn envelope(&self, id: &str) -> Envelope {
        let (width, height) = Format::paper_size(self.paper());
        let [left, top, right, bottom] = [self.left, self.top, self.right, self.bottom].map(|v| v as f32);
        Envelope {
            id: id.to_string(),
            name: self.name.clone(),
            fold: folds(self.paper(), self.folded),
            safe: [left + CLEAR, top + CLEAR, right - CLEAR, bottom - CLEAR],
            zone: [(left - SLIDE.0).max(0.0), (top - SLIDE.1).max(0.0), (right + SLIDE.0).min(width), (bottom + SLIDE.1).min(height)],
        }
    }

    /// What does not hold in it, as a message's id.
    fn wrong(&self) -> Option<&'static str> {
        let (width, height) = Format::paper_size(self.paper());
        if self.name.trim().is_empty() {
            Some("letter-envelope-no-name")
        } else if self.right < self.left + LEAST.0 || self.bottom < self.top + LEAST.1 {
            Some("letter-envelope-too-small")
        } else if self.right as f32 > width || self.bottom as f32 > height {
            Some("letter-envelope-beyond")
        } else {
            None
        }
    }
}

/// Where a sheet of `paper` is folded, in millimetres from its top.
fn folds(paper: &str, folded: u32) -> Vec<f32> {
    let height = Format::paper_size(paper).1;
    match (folded, paper) {
        (3, "letter") => vec![98.425, 188.976],
        (3, _) => vec![99.0, 198.0],
        (2, _) => vec![height / 2.0],
        _ => Vec::new(),
    }
}

/// `format` with your envelopes of its paper after its own.
pub fn with_own(mut format: Format, own: &BTreeMap<String, OwnEnvelope>) -> Format {
    let paper = format.paper.clone();
    format.envelopes.extend(own.iter().filter(|(_, e)| e.paper() == paper && e.wrong().is_none()).map(|(id, e)| e.envelope(id)));
    format
}

/// Keeps an envelope in the settings at `path`, under `id` when it has one already; its id,
/// or the message that says what does not hold.
pub fn keep(path: &Path, id: &str, envelope: &OwnEnvelope) -> Result<String, String> {
    let envelope = OwnEnvelope { name: envelope.name.trim().to_string(), paper: envelope.paper().to_string(), ..envelope.clone() };
    if let Some(wrong) = envelope.wrong() {
        return Err(wrong.to_string());
    }
    crate::filelock::with_lock(path, || {
        let mut doc = crate::config::read_document(path)?;
        let all = table(&mut doc).ok_or_else(|| format!("{}: letters.envelopes is not a table", path.display()))?;
        let id = if id.is_empty() {
            let taken: Vec<String> = TAKEN.iter().map(|t| t.to_string()).chain(all.iter().map(|(k, _)| k.to_string())).collect();
            crate::topics::slug(&envelope.name, &taken)
        } else {
            id.to_string()
        };
        let mut kept = toml_edit::Table::new();
        for (key, text) in [("name", &envelope.name), ("paper", &envelope.paper)] {
            kept[key] = toml_edit::value(text.as_str());
        }
        for (key, number) in [("folded", envelope.folded), ("left", envelope.left), ("top", envelope.top), ("right", envelope.right), ("bottom", envelope.bottom)] {
            kept[key] = toml_edit::value(i64::from(number));
        }
        all.insert(&id, toml_edit::Item::Table(kept));
        crate::config::write_document(path, &doc)?;
        Ok(id)
    })
}

/// Takes an envelope out of the settings; a letter that names it uses its format's own again.
pub fn remove(path: &Path, id: &str) -> Result<(), String> {
    crate::filelock::with_lock(path, || {
        let mut doc = crate::config::read_document(path)?;
        let gone = table(&mut doc).and_then(|all| all.remove(id)).is_some();
        if let Some(letters) = doc.get_mut("letters").and_then(toml_edit::Item::as_table_like_mut) {
            if letters.get("envelopes").and_then(toml_edit::Item::as_table_like).is_some_and(|t| t.is_empty()) {
                letters.remove("envelopes");
            }
            // The usual envelope of your letters no more.
            if letters.get("envelope").and_then(toml_edit::Item::as_str) == Some(id) {
                letters.remove("envelope");
            }
        }
        if gone { crate::config::write_document(path, &doc) } else { Ok(()) }
    })
}

/// `[letters.envelopes]`, made when it is not there.
fn table(doc: &mut toml_edit::DocumentMut) -> Option<&mut dyn toml_edit::TableLike> {
    let implicit = || {
        let mut table = toml_edit::Table::new();
        table.set_implicit(true);
        toml_edit::Item::Table(table)
    };
    let letters = doc.entry("letters").or_insert_with(implicit).as_table_like_mut()?;
    letters.entry("envelopes").or_insert_with(implicit).as_table_like_mut()
}

/// The sheet that measures a window: squares of a centimetre where an address may
/// show, their millimetres marked, each one's distance from the sheet's left edge and from its top written
/// all over so that some always show, the fold, and what to do with it.
pub fn sheet(paper: &str, folded: u32, tr: &Translator) -> Result<Vec<u8>, String> {
    let fonts = Fonts::load()?;
    let paper = if paper == "letter" { "letter" } else { "a4" };
    let (width, height) = Format::paper_size(paper);
    let folds = folds(paper, folded);
    // The part of the sheet that faces the window, to a centimetre from its fold.
    let (right, bottom) = (((width - 5.0) / 10.0).floor() * 10.0, ((folds.first().copied().unwrap_or(height / 2.0) - 1.0) / 10.0).floor() * 10.0);
    let (left, top) = (10.0, 10.0);
    let mut marks = Vec::new();
    // Each line of a centimetre whole; the millimetres as ticks along them, those of 5 longer:
    // the numbers stay legible.
    let across = |mm: u32| if mm.is_multiple_of(5) { 2.0 } else { 1.0 };
    let mut rule = |x1: f32, y1: f32, x2: f32, y2: f32, width: f32| marks.push(Mark::Rule { x1: pt(x1), y1: pt(y1), x2: pt(x2), y2: pt(y2), width });
    for x in (left as u32..=right as u32).step_by(10) {
        rule(x as f32, top, x as f32, bottom, 0.5);
        for y in (top as u32..=bottom as u32).filter(|y| !y.is_multiple_of(10)) {
            rule(x as f32 - across(y) / 2.0, y as f32, x as f32 + across(y) / 2.0, y as f32, 0.2);
        }
    }
    for y in (top as u32..=bottom as u32).step_by(10) {
        rule(left, y as f32, right, y as f32, 0.5);
        for x in (left as u32..=right as u32).filter(|x| !x.is_multiple_of(10)) {
            rule(x as f32, y as f32 - across(x) / 2.0, x as f32, y as f32 + across(x) / 2.0, 0.2);
        }
    }
    // Two numbers in each square of a centimetre: from the left on its first line, from the top on its second.
    let mut text = |x: f32, baseline: f32, size: f32, face: Face, text: String| marks.push(Mark::Text { x: pt(x), baseline: pt(baseline), size, face, text });
    let (from_left, from_top) = (tr.text("letter-sheet-left", None), tr.text("letter-sheet-top", None));
    for x in (left as u32..right as u32).step_by(10) {
        for y in (top as u32..bottom as u32).step_by(10) {
            text(x as f32 + 1.5, y as f32 + 4.4, 7.0, Face::BOLD, format!("{from_left} {x}"));
            text(x as f32 + 1.5, y as f32 + 7.8, 7.0, Face::REGULAR, format!("{from_top} {y}"));
        }
    }
    // What to do, under the fold.
    let mut line = bottom + 22.0;
    for (n, id) in ["letter-sheet-title", "letter-sheet-fold", "letter-sheet-push", "letter-sheet-read", "letter-sheet-type"].into_iter().enumerate() {
        let (size, face) = if n == 0 { (13.0, Face::BOLD) } else { (11.0, Face::REGULAR) };
        let mut row = String::new();
        let mut rows = Vec::new();
        for word in tr.text(id, None).split(' ') {
            let longer = if row.is_empty() { word.to_string() } else { format!("{row} {word}") };
            if fonts.width(&longer, face, size) > pt(width - 50.0) && !row.is_empty() {
                rows.push(std::mem::replace(&mut row, word.to_string()));
            } else {
                row = longer;
            }
        }
        rows.push(row);
        for row in rows {
            text(25.0, line, size, face, row);
            line += 6.0;
        }
        line += 3.0;
    }
    for fold in folds {
        marks.push(Mark::Rule { x1: pt(3.5), y1: pt(fold), x2: pt(9.0), y2: pt(fold), width: 0.4 });
        marks.push(Mark::Rule { x1: pt(width - 9.0), y1: pt(fold), x2: pt(width - 3.5), y2: pt(fold), width: 0.4 });
    }
    super::pdf::write_sheet(&Alone { paper: (pt(width), pt(height)), marks, title: tr.text("letter-sheet-title", None), language: tr.language().to_string(), date: crate::zone::now().date() }, &fonts)
}

#[cfg(test)]
mod tests {
    use super::super::{Context, NoProfile, Remark, layout};
    use super::*;

    fn kraft() -> OwnEnvelope {
        OwnEnvelope { name: " Kraft ".into(), paper: "a4".into(), folded: 2, left: 20, top: 48, right: 110, bottom: 90 }
    }

    /// Kept, changed under its id and taken out, the rest of the settings as they were.
    #[test]
    fn an_envelope_of_yours_is_kept_and_removed() {
        let folder = std::env::temp_dir().join(format!("sioul-own-envelope-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("config.toml");
        let before = "# mine\n[letters]\nformat = \"fr\"\n";
        std::fs::write(&path, before).unwrap();
        let read = || toml::from_str::<crate::config::Config>(&std::fs::read_to_string(&path).unwrap()).unwrap().letters;
        assert_eq!(keep(&path, "", &OwnEnvelope { name: "  ".into(), ..kraft() }), Err("letter-envelope-no-name".into()));
        assert_eq!(keep(&path, "", &OwnEnvelope { right: 40, ..kraft() }), Err("letter-envelope-too-small".into()));
        assert_eq!(keep(&path, "", &OwnEnvelope { right: 230, ..kraft() }), Err("letter-envelope-beyond".into()));
        assert_eq!(keep(&path, "", &kraft()).as_deref(), Ok("kraft"));
        assert_eq!(keep(&path, "", &OwnEnvelope { name: "DL".into(), ..kraft() }).as_deref(), Ok("dl-2"), "never a format's own id");
        assert_eq!(keep(&path, "kraft", &OwnEnvelope { bottom: 95, ..kraft() }).as_deref(), Ok("kraft"));
        crate::config::set_value(&path, "letters.envelope", &crate::config::SettingValue::Text("kraft".into())).unwrap();
        let kept = read();
        assert_eq!((kept.envelopes.len(), kept.envelopes["kraft"].name.as_str(), kept.envelopes["kraft"].bottom, kept.envelope.as_deref()), (2, "Kraft", 95, Some("kraft")));
        remove(&path, "kraft").unwrap();
        remove(&path, "dl-2").unwrap();
        remove(&path, "never-there").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A letter for it: the address inside what always shows, on its side of the sheet, the
    /// body under the window, its fold marked; and said to fit or not beside the others.
    #[test]
    fn a_letter_is_laid_out_for_your_envelope() {
        let fonts = Fonts::load().unwrap();
        let mut context = Context::new(jiff::civil::date(2026, 12, 12), &NoProfile);
        context.own_envelopes.insert("kraft".into(), OwnEnvelope { bottom: 110, ..kraft() });
        context.own_envelopes.insert("us".into(), OwnEnvelope { paper: "letter".into(), ..kraft() });
        context.envelope = "kraft".into();
        let source = "---\nletter: 1\nto:\n  - name: Caisse des eaux du Val\n    address: |\n      12 rue des Lilas\n      69000 LYON\nsubject: Test\nopening: Madame,\n---\n\nBonjour.\n";
        let laid = match super::super::header::parse(source) {
            Ok(Some((header, body))) => layout::lay_out(&header, &body, &context, &fonts),
            other => panic!("{other:?}"),
        };
        let own = laid.envelope.clone().unwrap();
        assert_eq!((own.name.as_str(), own.fold.as_slice()), (" Kraft ", &[148.5][..]));
        let at = |part: layout::Part| laid.placed.iter().find(|p| p.part == part).copied().unwrap();
        assert!(at(layout::Part::Recipient).inside(own.safe), "{:?} {own:?}", at(layout::Part::Recipient));
        assert!(at(layout::Part::Recipient).left < 30.0 && at(layout::Part::Subject).top >= own.zone[3]);
        assert!(!laid.remarks.iter().any(|r| matches!(r, Remark::UnknownEnvelope { .. })));
        assert!(laid.remarks.iter().any(|r| matches!(r, Remark::Fits { fits, .. } if fits.len() == 3)), "{:?}", laid.remarks);
    }

    /// The sheet is one page of its paper, whatever the fold.
    #[test]
    fn the_test_sheet_is_a_page() {
        for (language, paper, folded, size) in [("en", "letter", 3, (612.0, 792.0)), ("fr", "a4", 2, (595.3, 841.9)), ("fr", "a4", 1, (595.3, 841.9))] {
            let pdf = sheet(paper, folded, &Translator::new(language)).unwrap();
            if let Ok(folder) = std::env::var("SIOUL_SHEET_OUT") {
                std::fs::write(Path::new(&folder).join(format!("{language}-{paper}-{folded}.pdf")), &pdf).unwrap();
            }
            let read = hayro_syntax::Pdf::new(pdf).unwrap();
            let page = read.pages().iter().map(|p| p.render_dimensions()).collect::<Vec<_>>();
            assert!(page.len() == 1 && (page[0].0 - size.0).abs() < 0.1 && (page[0].1 - size.1).abs() < 0.1, "{page:?}");
        }
    }
}
