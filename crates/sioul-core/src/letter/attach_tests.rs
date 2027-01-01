// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The attachments' tests (docs/letters.md, "Attachments"): the header there
//! and back, the pages chosen, the sizes named either way up, the names of
//! copies, what a picture says of itself, a PDF's pages kept or resized, its
//! annotations said, pictures one per page or packed, turned, what is missing
//! or unreadable said and nothing read outside the letter, the render, and
//! the files moving with the letter. Every file here is made by the test.

use super::attach::{self, Attachment, Kind, Sheet};
use super::header::{self, Header};
use super::layout::PT_PER_MM;
use super::*;
use jiff::civil::date;
use std::collections::BTreeMap;

const A4: (f32, f32) = (210.0, 297.0);
const A4_PT: (f32, f32) = (595.28, 841.89);
const LETTER_PT: (f32, f32) = (612.0, 792.0);

/// A PDF written by hand: one page per size (points), each with a line
/// drawn; on the first, a filled text field when `widget`, a link when `link`.
fn hand_pdf(pages: &[(f32, f32)], widget: bool, link: bool) -> Vec<u8> {
    let n = pages.len();
    let mut objects: Vec<String> = vec!["<< /Type /Catalog /Pages 2 0 R >>".into(), format!("<< /Type /Pages /Kids [{}] /Count {n} >>", (0..n).map(|i| format!("{} 0 R", 3 + 2 * i)).collect::<Vec<_>>().join(" "))];
    let annotation = 3 + 2 * n;
    for (i, (w, h)) in pages.iter().enumerate() {
        let annots = if i == 0 && (widget || link) { format!(" /Annots [{annotation} 0 R]") } else { String::new() };
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources << >> /Contents {} 0 R{annots} >>", 4 + 2 * i));
        let content = "10 10 m 100 100 l S";
        objects.push(format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()));
    }
    if widget {
        objects.push("<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Camille Exemple) /Rect [50 50 250 70] >>".into());
    } else if link {
        objects.push("<< /Type /Annot /Subtype /Link /Rect [50 50 250 70] /A << /S /URI /URI (https://example.org) >> >>".into());
    }
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
    for o in offsets {
        out.extend(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).as_bytes());
    out
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// A white PNG of `w` × `h` pixels, its density in dots per inch when given.
pub(super) fn png(w: u32, h: u32, dpi: Option<f32>) -> Vec<u8> {
    use std::io::Write as _;
    let chunk = |out: &mut Vec<u8>, kind: &[u8], data: &[u8]| {
        out.extend((data.len() as u32).to_be_bytes());
        let mut typed = kind.to_vec();
        typed.extend(data);
        out.extend(&typed);
        out.extend(crc32(&typed).to_be_bytes());
    };
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = w.to_be_bytes().to_vec();
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([8, 0, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    if let Some(dpi) = dpi {
        let ppm = (dpi / 0.0254).round() as u32;
        let mut phys = ppm.to_be_bytes().to_vec();
        phys.extend(ppm.to_be_bytes());
        phys.push(1);
        chunk(&mut out, b"pHYs", &phys);
    }
    let mut raw = Vec::with_capacity(((w + 1) * h) as usize);
    for _ in 0..h {
        raw.push(0);
        raw.extend(std::iter::repeat_n(255u8, w as usize));
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    z.write_all(&raw).unwrap();
    chunk(&mut out, b"IDAT", &z.finish().unwrap());
    chunk(&mut out, b"IEND", &[]);
    out
}

/// A JPEG's head alone (no picture data): its JFIF density, its EXIF
/// orientation tag (big-endian TIFF), its size. Enough for what it says of itself.
fn jpeg_head(w: u16, h: u16, dpi: u16, orientation: u16) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8];
    let mut jfif = b"JFIF\0".to_vec();
    jfif.extend([1, 2, 1]);
    jfif.extend(dpi.to_be_bytes());
    jfif.extend(dpi.to_be_bytes());
    jfif.extend([0, 0]);
    out.extend([0xFF, 0xE0]);
    out.extend(((jfif.len() + 2) as u16).to_be_bytes());
    out.extend(&jfif);
    let mut tiff = b"MM\0\x2a".to_vec();
    tiff.extend(8u32.to_be_bytes());
    tiff.extend(1u16.to_be_bytes());
    tiff.extend(0x0112u16.to_be_bytes());
    tiff.extend(3u16.to_be_bytes());
    tiff.extend(1u32.to_be_bytes());
    tiff.extend(orientation.to_be_bytes());
    tiff.extend([0, 0]);
    tiff.extend(0u32.to_be_bytes());
    let mut exif = b"Exif\0\0".to_vec();
    exif.extend(&tiff);
    out.extend([0xFF, 0xE1]);
    out.extend(((exif.len() + 2) as u16).to_be_bytes());
    out.extend(&exif);
    out.extend([0xFF, 0xC0, 0, 11, 8]);
    out.extend(h.to_be_bytes());
    out.extend(w.to_be_bytes());
    out.extend([1, 1, 0x11, 0]);
    out.extend([0xFF, 0xD9]);
    out
}

/// Attachments by name, as a letter's folder would give them; any name not
/// plain asked for fails the test: nothing outside the letter is ever read.
struct Files(BTreeMap<String, Vec<u8>>);

impl attach::Attached for Files {
    fn bytes(&self, file: &str) -> Option<Vec<u8>> {
        assert!(attach::plain_name(file), "asked for {file}");
        self.0.get(file).cloned()
    }
}

fn files(list: &[(&str, Vec<u8>)]) -> Files {
    Files(list.iter().map(|(n, b)| (n.to_string(), b.clone())).collect())
}

fn one(file: &str) -> Attachment {
    Attachment { file: file.into(), ..Attachment::default() }
}

#[test]
fn attachments_read_and_write_back_in_the_header() {
    let source = "---\nletter: 1\nenclosures:\n  - Formulaire\nattachments:\n  - file: formulaire.pdf\n    from: /home/camille/Téléchargements/formulaire.pdf\n    pages: 3-4\n    fit: resize\n  - file: carte.jpg\n    layout: packed\n    turn: 100\n  - verso.png\n  - file: seul.pdf\n    pages: 2\n---\n\nCorps.\n";
    let (h, body) = header::parse(source).unwrap().unwrap();
    assert_eq!(h.attachments.len(), 4);
    assert_eq!(h.attachments[0], Attachment { file: "formulaire.pdf".into(), from: "/home/camille/Téléchargements/formulaire.pdf".into(), pages: "3-4".into(), fit: "resize".into(), ..Attachment::default() });
    assert_eq!((h.attachments[1].layout.as_str(), h.attachments[1].turn), ("packed", 90), "a turn is kept to a quarter");
    assert_eq!(h.attachments[2], one("verso.png"), "a name alone is read");
    assert_eq!(h.attachments[3].pages, "2", "a page number stays text");
    let written = header::write(&h, &body);
    assert!(written.contains("attachments:\n  - file: formulaire.pdf\n    from: /home/camille/Téléchargements/formulaire.pdf\n    pages: 3-4\n    fit: resize\n  - file: carte.jpg\n    layout: packed\n    turn: 90\n"), "{written}");
    let (again, _) = header::parse(&written).unwrap().unwrap();
    assert_eq!(again.attachments, h.attachments);
    assert!(!again.extra.iter().any(|(k, _)| k == "attachments"), "a known key, not kept as unknown");
    // A header without attachments writes none.
    assert!(!header::write(&Header::default(), "").contains("attachments"));
}

#[test]
fn pages_are_kept_as_the_spec_says() {
    assert_eq!(attach::pages_kept("", 3), (vec![0, 1, 2], None));
    assert_eq!(attach::pages_kept("all", 2), (vec![0, 1], None));
    assert_eq!(attach::pages_kept("3-4", 5), (vec![2, 3], None));
    assert_eq!(attach::pages_kept("1, 3, 5-7", 6), (vec![0, 2, 4, 5], Some(7)));
    assert_eq!(attach::pages_kept("5-", 6), (vec![4, 5], None));
    assert_eq!(attach::pages_kept("-2", 6), (vec![0, 1], None));
    assert_eq!(attach::pages_kept("2–3; 2", 6), (vec![1, 2], None), "an en dash, a semicolon, a page named twice");
    assert_eq!(attach::pages_kept("x", 6), (vec![], None));
    assert_eq!(attach::pages_words(&[2, 3, 5]), "2, 3, 5");
}

#[test]
fn sizes_are_named_either_way_up_within_two_millimetres() {
    assert_eq!(attach::paper_of((210.0, 297.0)), Some("a4"));
    assert_eq!(attach::paper_of((297.0, 210.0)), Some("a4"), "an A4 page lying sideways is A4");
    assert_eq!(attach::paper_of((211.5, 296.0)), Some("a4"));
    assert_eq!(attach::paper_of((215.9, 279.4)), Some("letter"));
    assert_eq!(attach::paper_of((215.9, 355.6)), Some("legal"));
    assert_eq!(attach::paper_of((100.0, 100.0)), None);
    assert_eq!(attach::size_words((100.2, 99.6)), "100 × 100 mm");
    assert!(attach::same_size((215.9, 279.4), (279.4, 215.9)) && !attach::same_size(A4, (215.9, 279.4)));
}

#[test]
fn copies_get_plain_names() {
    assert_eq!(attach::name_for("/home/camille/Form: 2.pdf", Kind::Pdf), "Form- 2.pdf");
    assert_eq!(attach::name_for("C:\\Scans\\scan", Kind::Jpeg), "scan.jpg", "an ending given by its kind");
    assert_eq!(attach::name_for(".cachée.png", Kind::Png), "cachée.png", "never hidden");
    assert_eq!(attach::name_for("", Kind::Pdf), "attachment.pdf");
    assert_eq!(attach::numbered("form.pdf", 2), "form 2.pdf");
    assert_eq!(attach::enclosure_of("formulaire de résiliation.pdf"), "formulaire de résiliation");
    for bad in ["../x.pdf", "a/b.pdf", "a\\b.pdf", ".x", "", " x.pdf", "c:x.pdf"] {
        assert!(!attach::plain_name(bad), "{bad}");
    }
    assert!(attach::plain_name("carte recto.jpg"));
    assert_eq!(attach::file_name("2026-12-14 caisse", "carte.jpg"), "2026-12-14 caisse.attached.carte.jpg");
}

#[test]
fn a_picture_says_its_size_density_and_orientation() {
    let p = attach::picture_info(Kind::Png, &png(30, 20, Some(300.0))).unwrap();
    assert_eq!((p.width, p.height), (30, 20));
    assert!((p.dpi.unwrap() - 300.0).abs() < 0.5, "{:?}", p.dpi);
    assert_eq!(attach::picture_info(Kind::Png, &png(30, 20, None)).unwrap().dpi, None);
    let j = jpeg_head(400, 300, 300, 6);
    assert_eq!(Kind::of(&j), Kind::Jpeg);
    let info = attach::picture_info(Kind::Jpeg, &j).unwrap();
    assert_eq!((info.width, info.height, info.dpi, info.mirror, info.rotate), (400, 300, Some(300.0), false, 90));
    // Tesseract's answer is about the stored pixels: the tag's quarter is taken off.
    assert_eq!(attach::turn_from_osd(90, &j), 0);
    assert_eq!(attach::turn_from_osd(180, &j), 90);
    assert_eq!(attach::turn_from_osd(270, &png(10, 10, None)), 270);
    let all: Vec<(bool, u16)> = (1..=8).map(attach::oriented).collect();
    assert_eq!(all, vec![(false, 0), (true, 0), (false, 180), (true, 180), (true, 270), (false, 90), (true, 90), (false, 270)]);
    assert_eq!(Kind::of(b"II*\0rest"), Kind::Tiff);
    assert_eq!(Kind::of(b"hello"), Kind::Unknown);
    assert_eq!(Kind::of(&hand_pdf(&[A4_PT], false, false)), Kind::Pdf);
}

#[test]
fn a_pdf_s_pages_are_checked_then_kept_or_resized() {
    let form = hand_pdf(&[A4_PT, LETTER_PT, (A4_PT.1, A4_PT.0)], false, false);
    let lookup = files(&[("form.pdf", form)]);
    // Kept at their own size: the US Letter page is said.
    let plan = attach::plan(&[one("form.pdf")], A4, &lookup);
    assert_eq!(plan.sheets.len(), 3);
    assert_eq!(plan.listed[0].differ, vec![2], "the A4 page lying sideways is the letter's paper");
    assert_eq!(plan.listed[0].sizes, vec!["a4", "letter", "a4"]);
    assert_eq!(plan.remarks, vec![Remark::AttachmentSize { file: "form.pdf".into(), pages: vec![2], size: "letter".into(), paper: "a4".into() }]);
    let Sheet::Pdf { size, at, .. } = &plan.sheets[1] else { panic!() };
    assert_eq!((size.0.round(), size.1.round()), (612.0, 792.0));
    assert_eq!(at[2..], [size.0, size.1]);
    assert!(!plan.has_pdf() || plan.pdfs.len() == 1);
    // Resized: the page whole inside A4, in proportion, centred; nothing said.
    let resized = attach::plan(&[Attachment { fit: "resize".into(), ..one("form.pdf") }], A4, &lookup);
    assert!(resized.remarks.is_empty(), "{:?}", resized.remarks);
    let Sheet::Pdf { size, at, page, .. } = &resized.sheets[1] else { panic!() };
    assert_eq!(*page, 1);
    assert!((size.0 - 210.0 * PT_PER_MM).abs() < 0.1 && (size.1 - 297.0 * PT_PER_MM).abs() < 0.1, "{size:?}");
    let scale = (210.0f32 / 215.9).min(297.0 / 279.4);
    assert!((at[2] - 215.9 * scale * PT_PER_MM).abs() < 0.5 && (at[3] - 279.4 * scale * PT_PER_MM).abs() < 0.5, "{at:?}");
    assert!(at[0].abs() < 0.5 && (at[1] - (size.1 - at[3]) / 2.0).abs() < 0.5, "centred: {at:?}");
    // The page lying sideways keeps its own size and orientation.
    let Sheet::Pdf { size, .. } = &resized.sheets[2] else { panic!() };
    assert!(size.0 > size.1);
    // Only the pages chosen; a page beyond the last is said.
    let some = attach::plan(&[Attachment { pages: "2, 5".into(), ..one("form.pdf") }], A4, &lookup);
    assert_eq!(some.sheets.len(), 1);
    assert_eq!(some.listed[0].kept, vec![2]);
    assert!(some.remarks.contains(&Remark::AttachmentPagesBeyond { file: "form.pdf".into(), last: 3, named: 5 }), "{:?}", some.remarks);
    // On a US Letter letter, the A4 pages differ instead.
    let us = attach::plan(&[one("form.pdf")], (215.9, 279.4), &lookup);
    assert_eq!(us.listed[0].differ, vec![1, 3]);
}

#[test]
fn filled_fields_are_said_links_are_not() {
    let filled = attach::plan(&[one("f.pdf")], A4, &files(&[("f.pdf", hand_pdf(&[A4_PT], true, false))]));
    assert!(filled.listed[0].annotations);
    assert!(filled.remarks.contains(&Remark::AttachmentAnnotations { file: "f.pdf".into() }), "{:?}", filled.remarks);
    let linked = attach::plan(&[one("l.pdf")], A4, &files(&[("l.pdf", hand_pdf(&[A4_PT], false, true))]));
    assert!(!linked.listed[0].annotations && linked.remarks.is_empty(), "{:?}", linked.remarks);
}

/// The placements of a plan's picture pages, page by page.
fn placements(plan: &attach::Plan) -> Vec<Vec<attach::Placement>> {
    plan.sheets
        .iter()
        .map(|s| match s {
            Sheet::Pictures { items, .. } => items.clone(),
            other => panic!("{other:?}"),
        })
        .collect()
}

#[test]
fn pictures_go_one_per_page_or_on_the_fewest_pages() {
    // Four identity cards scanned at 300 dpi: 85.6 × 54 mm each.
    let card = png(1011, 638, Some(300.0));
    let names = ["a.png", "b.png", "c.png", "d.png"];
    let lookup = files(&names.iter().map(|n| (*n, card.clone())).collect::<Vec<_>>());
    let packed: Vec<Attachment> = names.iter().map(|n| Attachment { layout: "packed".into(), ..one(n) }).collect();
    let plan = attach::plan(&packed, A4, &lookup);
    let pages = placements(&plan);
    assert_eq!(pages.len(), 1, "four cards share one page");
    assert_eq!(pages[0].len(), 4);
    for p in &pages[0] {
        assert!((p.at[2] / PT_PER_MM - 85.6).abs() < 0.3 && (p.at[3] / PT_PER_MM - 54.0).abs() < 0.3, "true size: {:?}", p.at);
        assert!(p.at[0] >= 10.0 * PT_PER_MM - 0.1 && p.at[0] + p.at[2] <= 200.0 * PT_PER_MM + 0.1, "inside the margins: {:?}", p.at);
    }
    for (i, a) in pages[0].iter().enumerate() {
        for b in &pages[0][i + 1..] {
            let apart = a.at[0] + a.at[2] <= b.at[0] + 0.01 || b.at[0] + b.at[2] <= a.at[0] + 0.01 || a.at[1] + a.at[3] <= b.at[1] + 0.01 || b.at[1] + b.at[3] <= a.at[1] + 0.01;
            assert!(apart, "{a:?} {b:?}");
        }
    }
    // One per page: four pages, each card at its true size, centred.
    let alone: Vec<Attachment> = names.iter().map(|n| one(n)).collect();
    let pages = placements(&attach::plan(&alone, A4, &lookup));
    assert_eq!(pages.len(), 4);
    let p = pages[0][0];
    assert!((p.at[2] / PT_PER_MM - 85.6).abs() < 0.3, "never larger than its true size");
    assert!(((p.at[0] + p.at[2] / 2.0) / PT_PER_MM - 105.0).abs() < 0.1, "centred");
    // A photo without a density fills the page alone, and half of it packed.
    let photo = png(400, 300, None);
    let lookup = files(&[("p.png", photo.clone()), ("q.png", photo)]);
    let pages = placements(&attach::plan(&[one("p.png")], A4, &lookup));
    assert!((pages[0][0].at[2] / PT_PER_MM - 190.0).abs() < 0.1, "{:?}", pages[0][0].at);
    let two: Vec<Attachment> = ["p.png", "q.png"].iter().map(|n| Attachment { layout: "packed".into(), ..one(n) }).collect();
    let pages = placements(&attach::plan(&two, A4, &lookup));
    assert_eq!(pages.len(), 1, "two photos share a page");
    assert!(pages[0].iter().all(|p| p.at[3] / PT_PER_MM <= (277.0 - 5.0) / 2.0 + 0.1));
    // A picture between packed ones ends their run.
    let mixed = vec![Attachment { layout: "packed".into(), ..one("p.png") }, one("q.png"), Attachment { layout: "packed".into(), ..one("p.png") }];
    assert_eq!(attach::plan(&mixed, A4, &lookup).sheets.len(), 3);
}

#[test]
fn a_turned_picture_swaps_its_sides() {
    let lookup = files(&[("w.png", png(200, 100, Some(300.0))), ("j.jpg", jpeg_head(400, 300, 300, 6))]);
    let plan = attach::plan(&[Attachment { turn: 90, ..one("w.png") }], A4, &lookup);
    assert_eq!(plan.listed[0].pixels, Some((100, 200)));
    let p = placements(&plan)[0][0];
    assert_eq!(p.rotate, 90);
    assert!(p.at[3] > p.at[2], "it shows taller than wide: {:?}", p.at);
    // A JPEG tagged 6 shows turned a quarter already; a turn of 270 takes it back.
    let plan = attach::plan(&[Attachment { turn: 270, ..one("j.jpg") }], A4, &lookup);
    assert_eq!((plan.listed[0].pixels, placements(&plan)[0][0].rotate), (Some((400, 300)), 0));
}

#[test]
fn what_is_missing_unreadable_or_outside_is_said_and_never_read() {
    let mut tiff = b"II*\0".to_vec();
    tiff.extend([0u8; 16]);
    let lookup = files(&[("bad.pdf", b"%PDF-1.7 broken".to_vec()), ("note.txt", b"hello".to_vec()), ("scan.tif", tiff)]);
    let list = [one("../../secret.pdf"), one("gone.pdf"), one("bad.pdf"), one("note.txt"), one("scan.tif")];
    let plan = attach::plan(&list, A4, &lookup);
    assert!(plan.sheets.is_empty());
    assert_eq!(
        plan.remarks,
        vec![
            Remark::AttachmentMissing { file: "../../secret.pdf".into() },
            Remark::AttachmentMissing { file: "gone.pdf".into() },
            Remark::AttachmentUnread { file: "bad.pdf".into() },
            Remark::AttachmentUnread { file: "note.txt".into() },
            Remark::AttachmentTiff { file: "scan.tif".into() },
        ]
    );
    assert_eq!(plan.listed.iter().map(|l| l.kind).collect::<Vec<_>>(), vec!["missing", "missing", "unread", "unread", "unread"]);
    let tr = crate::i18n::Translator::new("en");
    assert_eq!(plan.remarks[0].say(&tr), "The attachment ../../secret.pdf is not beside the letter any more: attach it again.");
    assert_eq!(plan.listed[1].say(&tr, "a4"), "Not beside the letter any more");
}

#[test]
fn the_remarks_and_lines_are_said_in_both_languages() {
    let size = Remark::AttachmentSize { file: "form.pdf".into(), pages: vec![2, 3], size: "letter".into(), paper: "a4".into() };
    let en = crate::i18n::Translator::new("en");
    let fr = crate::i18n::Translator::new("fr");
    assert_eq!(size.say(&en), "In form.pdf, pages 2, 3 are US Letter, not A4: they keep their own size.");
    assert!(size.say(&fr).contains("Letter US") && size.say(&fr).contains("A4"), "{}", size.say(&fr));
    let one_page = Remark::AttachmentSize { file: "f.pdf".into(), pages: vec![1], size: "216 × 356 mm".into(), paper: "a4".into() };
    assert_eq!(one_page.say(&en), "In f.pdf, page 1 is 216 × 356 mm, not A4: it keeps its own size.");
    let lookup = files(&[("form.pdf", hand_pdf(&[A4_PT, LETTER_PT, A4_PT], false, false)), ("c.png", png(10, 10, None))]);
    let plan = attach::plan(&[Attachment { pages: "1-2".into(), fit: "resize".into(), ..one("form.pdf") }, Attachment { layout: "packed".into(), turn: 90, ..one("c.png") }], A4, &lookup);
    assert_eq!(plan.listed[0].say(&en, "a4"), "PDF, pages 1, 2 of 3, resized to A4");
    assert_eq!(plan.listed[1].say(&en, "a4"), "Picture, on the fewest pages, turned a quarter right");
    assert_eq!(plan.listed[1].say(&fr, "a4"), "Image, sur le moins de pages possible, tournée d’un quart vers la droite");
}

const LETTER: &str = "---\nletter: 1\nformat: fr\nfrom:\n  name: Camille Exemple\n  address: |-\n    8 impasse des Glycines\n    69007 Lyon\nto:\n  - name: Caisse des eaux du Val\n    address: |-\n      12 rue des Tilleuls\n      69003 Lyon\ndate: 2026-12-12\nsubject: Résiliation\n---\n\nVeuillez trouver ci-joint le formulaire.\n";

#[test]
fn a_letter_renders_with_its_attachments_after_its_own_pages() {
    let lookup = files(&[("form.pdf", hand_pdf(&[A4_PT, LETTER_PT], false, false)), ("a.png", png(1011, 638, Some(300.0))), ("b.png", png(1011, 638, Some(300.0)))]);
    let mut ctx = Context::new(date(2026, 12, 12), &NoProfile);
    ctx.attached = &lookup;
    let (mut h, body) = header::parse(LETTER).unwrap().unwrap();
    let alone = render(LETTER, &ctx).unwrap();
    assert!(alone.pdf.windows(11).any(|w| w == b"pdfaid:part"), "a letter alone is a PDF/A");
    // Pictures alone keep the PDF/A.
    h.attachments = vec![Attachment { layout: "packed".into(), ..one("a.png") }, Attachment { layout: "packed".into(), ..one("b.png") }];
    let pictures = render(&header::write(&h, &body), &ctx).unwrap();
    assert_eq!(pictures.pages, alone.pages + 1);
    assert!(pictures.pdf.windows(11).any(|w| w == b"pdfaid:part"), "pictures keep the PDF/A");
    assert_eq!(pictures.attachments.len(), 2);
    // A PDF's pages: a plain PDF, the pages counted, the remark said after the letter's own.
    h.attachments.insert(0, one("form.pdf"));
    let source = header::write(&h, &body);
    let with = render(&source, &ctx).unwrap();
    assert!(with.pdf.starts_with(b"%PDF-"));
    assert!(!with.pdf.windows(6).any(|w| w == b"pdfaid"), "another PDF inside: no PDF/A claimed");
    assert_eq!(with.pages, alone.pages + 2 + 1);
    assert_eq!(with.remarks.last(), Some(&Remark::AttachmentSize { file: "form.pdf".into(), pages: vec![2], size: "letter".into(), paper: "a4".into() }));
    assert_eq!(with.paper, "a4");
    // One source and the same files give one PDF.
    assert_eq!(render(&source, &ctx).unwrap().pdf, with.pdf);
    // Without the files beside it: the letter still renders, and says so.
    let lone = render(&source, &Context::new(date(2026, 12, 12), &NoProfile)).unwrap();
    assert_eq!(lone.pages, alone.pages);
    assert!(lone.remarks.contains(&Remark::AttachmentMissing { file: "form.pdf".into() }));
}

/// A letters' folder of its own for one test.
fn letters_in(name: &str) -> (std::path::PathBuf, crate::letters::Letters) {
    let root = std::env::temp_dir().join(format!("sioul-letter-attach-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let letters = crate::letters::Letters::load(&root).unwrap();
    (root, letters)
}

/// A draft gets its files beside its source, its enclosure line, its pages;
/// a second file of the same name is numbered; marked as sent, the
/// attachments move with it; back to draft, detached, the copy goes and the
/// line too; a copy of the letter copies them.
#[test]
fn attachments_live_beside_the_letter_and_move_with_it() {
    use crate::letters::State;
    let (root, mut letters) = letters_in("object");
    let ctx = Context::new(date(2026, 12, 12), &NoProfile);
    let (h, body) = header::parse(LETTER).unwrap().unwrap();
    let (letter, _) = written::create(&mut letters, h, &body, "Eau", &ctx).unwrap();
    let md = root.join(&letter.markdown);
    let (mut h, body) = written::read(&letters, &letter).unwrap();
    let form = hand_pdf(&[A4_PT, A4_PT], false, false);
    let name = written::attach(&md, &mut h, &form, "/home/camille/Téléchargements/formulaire.pdf", Attachment { from: "/home/camille/Téléchargements/formulaire.pdf".into(), pages: "2".into(), layout: "packed".into(), ..Attachment::default() }).unwrap();
    assert_eq!(name, "formulaire.pdf");
    assert_eq!(h.attachments[0].layout, "", "a PDF has no picture's options");
    assert_eq!(h.enclosures, vec!["formulaire".to_string()]);
    let again = written::attach(&md, &mut h, &form, "formulaire.pdf", Attachment::default()).unwrap();
    assert_eq!(again, "formulaire 2.pdf");
    assert_eq!(h.enclosures.len(), 2);
    let card = png(1011, 638, Some(300.0));
    written::attach(&md, &mut h, &card, "carte.png", Attachment { layout: "packed".into(), turn: 95, pages: "3".into(), ..Attachment::default() }).unwrap();
    assert_eq!((h.attachments[2].turn, h.attachments[2].pages.as_str()), (90, ""), "a picture has no PDF's options");
    assert!(written::attach(&md, &mut h, b"plain text", "note.txt", Attachment::default()).is_err());
    let stem = md.file_stem().unwrap().to_string_lossy().to_string();
    assert!(md.with_file_name(format!("{stem}.attached.formulaire.pdf")).is_file());
    let (saved, rendered) = written::save(&mut letters, &letter.id, &h, &body, &ctx).unwrap();
    assert_eq!(rendered.pages, 1 + 1 + 2 + 1, "the letter, page 2 of the form, the whole second copy, the card");
    assert_eq!(rendered.attachments.len(), 3);
    assert!(rendered.remarks.iter().all(|r| !r.id().starts_with("attachment")), "{:?}", rendered.remarks);
    letters.save().unwrap();
    // Sent: the attachments go to sent/ with it, and the frozen PDF holds them.
    let sent = written::mark_sent(&mut letters, &saved.id, &ctx, date(2026, 12, 14), "post", "").unwrap();
    assert_eq!(sent.state, State::Sent);
    let sent_md = root.join(&sent.markdown);
    let sent_stem = sent_md.file_stem().unwrap().to_string_lossy().to_string();
    for file in ["formulaire.pdf", "formulaire 2.pdf", "carte.png"] {
        assert!(sent_md.with_file_name(format!("{sent_stem}.attached.{file}")).is_file(), "{file} moved");
        assert!(!md.with_file_name(format!("{stem}.attached.{file}")).exists(), "{file} not left behind");
    }
    let (_, frozen) = written::rerender(&mut letters, &sent.id, &ctx).unwrap();
    assert_eq!(frozen.pages, 5);
    // Back to draft, then one taken off: its copy and its line go, the other's line stays.
    let back = written::back_to_draft(&mut letters, &sent.id).unwrap();
    let back_md = root.join(&back.markdown);
    let (mut h, body) = written::read(&letters, &back).unwrap();
    written::detach(&back_md, &mut h, "formulaire 2.pdf").unwrap();
    let back_stem = back_md.file_stem().unwrap().to_string_lossy().to_string();
    assert!(!back_md.with_file_name(format!("{back_stem}.attached.formulaire 2.pdf")).exists());
    assert_eq!(h.attachments.len(), 2);
    assert!(h.enclosures.iter().any(|e| e == "formulaire"), "{:?}", h.enclosures);
    assert!(written::detach(&back_md, &mut h, "nothing.pdf").is_err());
    // "Write again from this one": a new draft with copies of its own.
    let (copy, _) = written::create(&mut letters, Header { id: String::new(), attachments: Vec::new(), ..h.clone() }, &body, "Eau", &ctx).unwrap();
    let copy_md = root.join(&copy.markdown);
    let (mut copied, _) = written::read(&letters, &copy).unwrap();
    copied.enclosures.clear();
    written::copy_attachments(&back_md, &copy_md, &mut copied, &h.attachments).unwrap();
    assert_eq!(copied.attachments.iter().map(|a| a.file.as_str()).collect::<Vec<_>>(), vec!["formulaire.pdf", "carte.png"]);
    assert_eq!(copied.attachments[0].pages, "2", "options copied");
    let copy_stem = copy_md.file_stem().unwrap().to_string_lossy().to_string();
    assert!(copy_md.with_file_name(format!("{copy_stem}.attached.carte.png")).is_file());
    let _ = std::fs::remove_dir_all(&root);
}

/// Several recipients: a copy each in one PDF, its address, its own page numbers
/// and the attached pages after it; what an address raises names whose it is.
#[test]
fn each_recipient_has_a_copy_with_its_attachments() {
    let to = |name: &str, address: &str| Recipient { name: name.into(), address: address.into(), ..Recipient::default() };
    let mut h = Header { format: "fr".into(), date: "2026-12-12".into(), subject: "Essai".into(), attachments: vec![one("form.pdf")], ..Header::default() };
    h.from = Sender { name: "Camille Exemple".into(), address: "8 impasse des Glycines\n69007 Lyon".into(), ..Sender::default() };
    h.to = vec![to("Lucie Exemple", "3 rue B\n75001 Paris")];
    // Two pages of letter for each.
    let body = "Un paragraphe de plus pour {to.name}, qui remplit la page.\n\n".repeat(40);
    let lookup = files(&[("form.pdf", hand_pdf(&[A4_PT], false, false))]);
    let profile = NoProfile;
    let mut context = Context::new(jiff::civil::date(2026, 12, 12), &profile);
    context.attached = &lookup;
    let alone = render(&header::write(&h, &body), &context).unwrap();
    h.to.push(to("Mairie de l'Exemple", "1 place de la Mairie\n69001 Lyon"));
    let both = render(&header::write(&h, &body), &context).unwrap();
    assert!(alone.pages >= 3, "{}", alone.pages);
    assert_eq!(both.pages, 2 * alone.pages);
    let read = hayro_syntax::Pdf::new(both.pdf.clone()).unwrap();
    assert_eq!(read.pages().len(), both.pages, "the pages counted are the pages written");
    assert!(both.remarks.iter().any(|r| matches!(r, Remark::Fits { .. })) && !both.remarks.iter().any(|r| matches!(r, Remark::For { .. })), "both fit: said once, {:?}", both.remarks);
    let laid = layout::lay_out(&h, &body, &context, &typeset::Fonts::load().unwrap());
    let own = alone.pages - 1;
    assert_eq!(laid.copies, vec![own, own]);
    let words = |page: usize| laid.pages[page].iter().filter_map(|m| if let layout::Mark::Text { text, .. } = m { Some(text.as_str()) } else { None }).collect::<Vec<_>>().join(" ");
    assert!(words(0).contains("Lucie") && !words(0).contains("Mairie"), "{}", words(0));
    assert!(words(own).contains("Mairie") && !words(own).contains("Lucie"), "{}", words(own));
    let numbers: Vec<usize> = laid.placed.iter().filter(|p| p.part == layout::Part::PageNumber).map(|p| p.page).collect();
    assert_eq!(numbers.len(), 2 * own);
    // An address too long for the envelope's window is said with its name, once.
    h.to[1].address = (1..=12).map(|n| format!("Ligne {n}")).collect::<Vec<_>>().join("\n");
    let long = render(&header::write(&h, &body), &context).unwrap();
    let named: Vec<&Remark> = long.remarks.iter().filter(|r| matches!(r, Remark::For { remark, .. } if !matches!(**remark, Remark::Fits { .. }))).collect();
    assert!(!named.is_empty() && named.iter().all(|r| matches!(r, Remark::For { name, .. } if name == "Mairie de l'Exemple")), "{:?}", long.remarks);
    let tr = crate::i18n::Translator::new("en");
    assert!(named[0].say(&tr).starts_with("For Mairie de l'Exemple: "), "{}", named[0].say(&tr));
}
