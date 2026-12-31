// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A laid-out letter written as a PDF with krilla (docs/letters.md, "The
//! engine"): its fonts embedded and subset, its text in black, its dates the
//! letter's own (no clock is read, so that one source gives one file); then
//! its attachments' pages (attach.rs): another PDF's pages drawn as they
//! are, pictures placed, turned and mirrored as their plan says.
//!
//! A PDF/A-2b (a letter embeds no file, so not the invoices' A-3b), unless
//! another PDF's pages are attached: krilla cannot vouch for what another
//! file holds (`ValidationError::EmbeddedPDF`), and the letter is then a
//! plain PDF 1.7. A letter krilla's validator still refuses (a CMYK picture
//! without its profile) is written plain too rather than not at all.

use super::attach::{Kind, Placement, Plan, Sheet};
use super::layout::{Laid, Mark};
use super::typeset::Fonts;
use krilla::color::rgb;
use krilla::configure::{Archival, ConfigurationBuilder};
use krilla::geom::{PathBuilder, Point, Size, Transform};
use krilla::image::Image;
use krilla::metadata::{DateTime, Metadata};
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill, FillRule, Stroke};
use krilla::pdf::PdfDocument;
use krilla::surface::Surface;
use krilla::{Data, Document, SerializeSettings};
use std::sync::Arc;

fn black() -> rgb::Color {
    rgb::Color::new(0, 0, 0)
}

/// The PDF's bytes: archival when it can be, else plain.
pub fn write(laid: &Laid, fonts: &Fonts, plan: &Plan) -> Result<Vec<u8>, String> {
    if !plan.has_pdf()
        && let Ok(bytes) = build(laid, fonts, plan, true)
    {
        return Ok(bytes);
    }
    build(laid, fonts, plan, false)
}

fn build(laid: &Laid, fonts: &Fonts, plan: &Plan, archival: bool) -> Result<Vec<u8>, String> {
    let configuration = if archival { ConfigurationBuilder::new().with_archival_validator(Archival::A2_B).finish() } else { ConfigurationBuilder::new().finish() }.map_err(|e| format!("{e:?}"))?;
    let settings = SerializeSettings { configuration, compress_content_streams: true, enable_tagging: false, ..SerializeSettings::default() };
    let mut document = Document::new_with(settings);
    let size = Size::from_wh(laid.paper.0, laid.paper.1).ok_or("paper")?;
    let signature = laid.signature.as_ref().and_then(|png| Image::from_png(Data::from(png.clone()), false).ok());
    // Each recipient's copy, its attachments after it.
    let ends: Vec<usize> = laid.copies.iter().scan(0, |pages, copy| {
        *pages += copy;
        Some(*pages)
    }).collect();
    let files = Files::read(plan);
    for (n, marks) in laid.pages.iter().enumerate() {
        let mut page = document.start_page_with(PageSettings::new(size));
        let mut surface = page.surface();
        draw(&mut surface, marks, fonts, signature.as_ref());
        surface.finish();
        page.finish();
        if ends.contains(&(n + 1)) {
            attachments(&mut document, plan, &files);
        }
    }
    let mut metadata = Metadata::new().title(if laid.title.trim().is_empty() { "Letter".to_string() } else { laid.title.clone() }).language(laid.language.clone()).creator("Sioul".into()).producer("Sioul".into()).creation_date(written_on(laid.date));
    if !laid.author.trim().is_empty() {
        metadata = metadata.authors(vec![laid.author.clone()]);
    }
    document.set_metadata(metadata);
    document.finish().map_err(|e| format!("the letter's PDF: {e:?}"))
}

/// A page's marks drawn.
fn draw(surface: &mut Surface<'_>, marks: &[Mark], fonts: &Fonts, signature: Option<&Image>) {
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
            Mark::Signature { x, y, width, height } => {
                if let (Some(image), Some(drawn)) = (signature, Size::from_wh(*width, *height)) {
                    surface.push_transform(&Transform::from_translate(*x, *y));
                    surface.draw_image(image.clone(), drawn);
                    surface.pop();
                }
            }
        }
    }
}

/// A single page of marks that is no letter: the sheet that measures a window.
pub(super) struct Alone {
    /// Its width and height in points.
    pub paper: (f32, f32),
    pub marks: Vec<Mark>,
    pub title: String,
    pub language: String,
    pub date: jiff::civil::Date,
}

/// The sheet's PDF.
pub(super) fn write_sheet(sheet: &Alone, fonts: &Fonts) -> Result<Vec<u8>, String> {
    let mut document = Document::new_with(SerializeSettings::default());
    let mut page = document.start_page_with(PageSettings::new(Size::from_wh(sheet.paper.0, sheet.paper.1).ok_or("paper")?));
    let mut surface = page.surface();
    draw(&mut surface, &sheet.marks, fonts, None);
    surface.finish();
    page.finish();
    document.set_metadata(Metadata::new().title(sheet.title.clone()).language(sheet.language.clone()).creator("Sioul".into()).producer("Sioul".into()).creation_date(written_on(sheet.date)));
    document.finish().map_err(|e| format!("the sheet's PDF: {e:?}"))
}

/// A day as a PDF's date: midnight, no clock read.
fn written_on(day: jiff::civil::Date) -> DateTime {
    DateTime::new(day.year().unsigned_abs()).month(day.month().unsigned_abs()).day(day.day().unsigned_abs()).hour(0).minute(0).second(0).utc_offset_hour(0).utc_offset_minute(0)
}

/// The attached files, read once for every copy.
struct Files {
    pdfs: Vec<Option<PdfDocument>>,
    pictures: Vec<Option<Image>>,
}

impl Files {
    fn read(plan: &Plan) -> Files {
        let pdfs = plan.pdfs.iter().map(|bytes| hayro_syntax::Pdf::new(bytes.clone()).ok().map(|pdf| PdfDocument::new(Arc::new(pdf)))).collect();
        let pictures = plan
            .pictures
            .iter()
            .map(|(kind, bytes)| {
                let data = Data::from(bytes.clone());
                match kind {
                    Kind::Jpeg => Image::from_jpeg(data, false).ok(),
                    Kind::Png => Image::from_png(data, false).ok(),
                    Kind::Gif => Image::from_gif(data, false).ok(),
                    Kind::Webp => Image::from_webp(data, false).ok(),
                    _ => None,
                }
            })
            .collect();
        Files { pdfs, pictures }
    }
}

/// The attachments' pages after a copy's own, in the plan's order.
fn attachments(document: &mut Document, plan: &Plan, files: &Files) {
    for sheet in &plan.sheets {
        match sheet {
            Sheet::Pdf { doc, page: index, size, at } => {
                let (Some(Some(pdf)), Some(size), Some(drawn)) = (files.pdfs.get(*doc), Size::from_wh(size.0, size.1), Size::from_wh(at[2], at[3])) else { continue };
                let mut page = document.start_page_with(PageSettings::new(size));
                let mut surface = page.surface();
                surface.push_transform(&Transform::from_translate(at[0], at[1]));
                surface.draw_pdf_page(pdf, drawn, *index);
                surface.pop();
                surface.finish();
                page.finish();
            }
            Sheet::Pictures { size, items } => {
                let Some(size) = Size::from_wh(size.0, size.1) else { continue };
                let mut page = document.start_page_with(PageSettings::new(size));
                let mut surface = page.surface();
                for item in items {
                    if let Some(Some(image)) = files.pictures.get(item.picture) {
                        picture(&mut surface, image.clone(), item);
                    }
                }
                surface.finish();
                page.finish();
            }
        }
    }
}

/// A picture drawn in its box (`at`, as it shows), turned clockwise and mirrored first as its placement says.
fn picture(surface: &mut Surface<'_>, image: Image, p: &Placement) {
    let [x, y, w, h] = p.at;
    // Its size as stored: a quarter turn swaps the box's sides.
    let (dw, dh) = if p.rotate % 180 == 90 { (h, w) } else { (w, h) };
    let Some(drawn) = Size::from_wh(dw, dh) else { return };
    // Where its stored top-left corner lands once turned.
    let (tx, ty) = match p.rotate {
        90 => (x + w, y),
        180 => (x + w, y + h),
        270 => (x, y + h),
        _ => (x, y),
    };
    surface.push_transform(&Transform::from_translate(tx, ty));
    surface.push_transform(&Transform::from_rotate(f32::from(p.rotate)));
    if p.mirror {
        surface.push_transform(&Transform::from_row(-1.0, 0.0, 0.0, 1.0, dw, 0.0));
    }
    surface.draw_image(image, drawn);
    if p.mirror {
        surface.pop();
    }
    surface.pop();
    surface.pop();
}
