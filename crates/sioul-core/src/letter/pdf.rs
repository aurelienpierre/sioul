// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A laid-out letter written as a PDF/A-2b with krilla (docs/letters.md,
//! "The engine"): its fonts embedded and subset, its text in black, its
//! dates the letter's own (no clock is read, so that one source gives one
//! file). A letter embeds no file, so PDF/A-2b rather than the invoices'
//! A-3b.

use super::layout::{Laid, Mark};
use super::typeset::Fonts;
use krilla::color::rgb;
use krilla::configure::{Archival, ConfigurationBuilder};
use krilla::geom::{PathBuilder, Point, Size};
use krilla::metadata::{DateTime, Metadata};
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill, FillRule, Stroke};
use krilla::{Document, SerializeSettings};

fn black() -> rgb::Color {
    rgb::Color::new(0, 0, 0)
}

/// The PDF's bytes.
pub fn write(laid: &Laid, fonts: &Fonts) -> Result<Vec<u8>, String> {
    let configuration = ConfigurationBuilder::new().with_archival_validator(Archival::A2_B).finish().map_err(|e| format!("{e:?}"))?;
    let settings = SerializeSettings { configuration, compress_content_streams: true, enable_tagging: false, ..SerializeSettings::default() };
    let mut document = Document::new_with(settings);
    let size = Size::from_wh(laid.paper.0, laid.paper.1).ok_or("paper")?;
    for marks in &laid.pages {
        let mut page = document.start_page_with(PageSettings::new(size));
        let mut surface = page.surface();
        for mark in marks {
            match mark {
                Mark::Text { x, baseline, size, face, text } => {
                    if text.is_empty() {
                        continue;
                    }
                    let glyphs = fonts.glyphs(text, *face);
                    surface.set_fill(Some(Fill { paint: black().into(), opacity: NormalizedF32::ONE, rule: FillRule::NonZero }));
                    surface.set_stroke(None);
                    surface.draw_glyphs(Point::from_xy(*x, *baseline), &glyphs, fonts.font(*face), text, *size, false);
                }
                Mark::Rule { x1, y1, x2, y2, width } => {
                    let mut path = PathBuilder::new();
                    path.move_to(*x1, *y1);
                    path.line_to(*x2, *y2);
                    if let Some(path) = path.finish() {
                        surface.set_fill(None);
                        surface.set_stroke(Some(Stroke { paint: black().into(), width: *width, ..Stroke::default() }));
                        surface.draw_path(&path);
                    }
                }
            }
        }
        surface.finish();
        page.finish();
    }
    let day = laid.date;
    let date = DateTime::new(day.year().unsigned_abs()).month(day.month().unsigned_abs()).day(day.day().unsigned_abs()).hour(0).minute(0).second(0).utc_offset_hour(0).utc_offset_minute(0);
    let mut metadata = Metadata::new().title(if laid.title.trim().is_empty() { "Letter".to_string() } else { laid.title.clone() }).language(laid.language.clone()).creator("Sioul".into()).producer("Sioul".into()).creation_date(date);
    if !laid.author.trim().is_empty() {
        metadata = metadata.authors(vec![laid.author.clone()]);
    }
    document.set_metadata(metadata);
    document.finish().map_err(|e| format!("the letter's PDF: {e:?}"))
}
