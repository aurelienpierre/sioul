// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

use super::png::{self, Rgba};
use super::*;
use base64::Engine as _;
use std::io::Write;

/// A PNG made by hand: its header (colour type, bits a channel), its rows
/// each after its filter byte, and chunks before the data (a palette, transparency).
fn hand_made(width: u32, height: u32, depth: u8, colour: u8, before: &[(&[u8; 4], Vec<u8>)], rows: &[Vec<u8>]) -> Vec<u8> {
    let mut header = Vec::new();
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[depth, colour, 0, 0, 0]);
    let mut out = png::MAGIC.to_vec();
    png::chunk(&mut out, b"IHDR", &header);
    for (kind, body) in before {
        png::chunk(&mut out, kind, body);
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(&rows.concat()).unwrap();
    png::chunk(&mut out, b"IDAT", &z.finish().unwrap());
    png::chunk(&mut out, b"IEND", &[]);
    out
}

/// A picture written and read back is the same, each pixel and its alpha.
#[test]
fn a_png_written_reads_back_the_same() {
    let mut image = Rgba::blank(7, 3);
    for y in 0..3 {
        for x in 0..7 {
            image.set(x, y, [(x * 30) as u8, (y * 80) as u8, 200, ((x + y) * 20) as u8]);
        }
    }
    let bytes = png::encode(&image);
    assert_eq!(png::decode(&bytes).unwrap(), image);
}

/// The PNGs others write: grey with a transparent key, every filter (None,
/// Sub, Up, Average, Paeth), a palette of two bits with its transparency,
/// sixteen bits a channel; a damaged one, an interlaced one and a huge one
/// refused before anything is inflated.
#[test]
fn others_pngs_are_read() {
    // Grey, 8 bits, 3 × 5: one row per filter, the value 10 transparent.
    let rows: Vec<Vec<u8>> = vec![vec![0, 10, 20, 30], vec![1, 10, 10, 10], vec![2, 5, 5, 5], vec![3, 0, 0, 0], vec![4, 1, 1, 1]];
    let grey = png::decode(&hand_made(3, 5, 8, 0, &[(b"tRNS", vec![0, 10])], &rows)).unwrap();
    assert_eq!((grey.at(0, 0), grey.at(1, 0), grey.at(2, 0)), ([10, 10, 10, 0], [20, 20, 20, 255], [30, 30, 30, 255]));
    // Sub: 10, 20, 30.
    assert_eq!((grey.at(0, 1)[0], grey.at(1, 1)[0], grey.at(2, 1)[0]), (10, 20, 30));
    // Up: 15, 25, 35.
    assert_eq!((grey.at(0, 2)[0], grey.at(1, 2)[0], grey.at(2, 2)[0]), (15, 25, 35));
    // Average with nothing added: (left + up) / 2 → 7, 16, 25.
    assert_eq!((grey.at(0, 3)[0], grey.at(1, 3)[0], grey.at(2, 3)[0]), (7, 16, 25));
    // Paeth: the first takes up (7) + 1, the next the nearest of left, up, corner, + 1.
    assert_eq!(grey.at(0, 4)[0], 8);
    // A palette of two bits: indices 0, 1, 2, 3 in one byte; index 1 half transparent.
    let palette = vec![255, 0, 0, 0, 255, 0, 0, 0, 255, 9, 9, 9];
    let indexed = png::decode(&hand_made(4, 1, 2, 3, &[(b"PLTE", palette), (b"tRNS", vec![255, 128])], &[vec![0, 0b0001_1011]])).unwrap();
    assert_eq!((indexed.at(0, 0), indexed.at(1, 0), indexed.at(2, 0), indexed.at(3, 0)), ([255, 0, 0, 255], [0, 255, 0, 128], [0, 0, 255, 255], [9, 9, 9, 255]));
    // Sixteen bits of RGBA: the high byte kept.
    let deep = png::decode(&hand_made(1, 1, 16, 6, &[], &[vec![0, 0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xff, 0xff]])).unwrap();
    assert_eq!(deep.at(0, 0), [0x12, 0x56, 0x9a, 0xff]);
    // Damaged: a check that does not match.
    let mut damaged = png::encode(&Rgba::blank(2, 2));
    let last = damaged.len() - 20;
    damaged[last] ^= 0xff;
    assert!(png::decode(&damaged).is_err());
    let mut interlaced = hand_made(1, 1, 8, 0, &[], &[vec![0, 1]]);
    // The header's last byte, then its check made again.
    interlaced[8 + 8 + 12] = 1;
    let check = png::crc32(&[b"IHDR".as_slice(), &interlaced[16..29]]);
    interlaced[29..33].copy_from_slice(&check.to_be_bytes());
    assert!(png::decode(&interlaced).unwrap_err().contains("interlaced"));
    assert!(png::decode(&hand_made(100_000, 100_000, 8, 0, &[], &[vec![0]])).unwrap_err().contains("too large"));
    assert!(png::decode(b"GIF89a").is_err());
}

/// A scan: white paper, a dark stroke, a lighter speck of dust. The paper
/// and the dust become transparent, the stroke stays opaque in its own
/// colour; then the picture is cropped to the stroke with its margin.
#[test]
fn a_scan_loses_its_paper_and_is_cropped_to_the_ink() {
    let mut scan = Rgba::blank(200, 100);
    for p in scan.pixels.chunks_exact_mut(4) {
        p.copy_from_slice(&[250, 248, 245, 255]);
    }
    for y in 40..50 {
        for x in 30..170 {
            scan.set(x, y, [20, 30, 120, 255]);
        }
    }
    scan.set(5, 5, [230, 230, 230, 255]);
    let ink = ink_of_scan(&scan);
    assert_eq!(ink.at(0, 0)[3], 0, "the paper");
    assert_eq!(ink.at(5, 5)[3], 0, "the dust");
    assert_eq!(ink.at(100, 45), [20, 30, 120, 255], "the ink, its colour kept");
    let signature = Signature::from_rgba(scan).unwrap();
    assert_eq!((signature.width, signature.height), (140 + 8, 10 + 8));
    let back = signature.rgba().unwrap();
    assert_eq!(back.at(0, 0)[3], 0);
    assert_eq!(back.at(10, 8), [20, 30, 120, 255]);
}

/// A drawing (transparent already) is kept as drawn, cropped; one too wide
/// is made 1,600 pixels wide, its proportions kept; a blank one is refused.
#[test]
fn a_drawing_is_kept_cropped_and_made_small_enough() {
    let mut drawing = Rgba::blank(4000, 600);
    for x in 0..4000 {
        for y in 290..310 {
            drawing.set(x, y, [0, 0, 0, 255]);
        }
    }
    let signature = Signature::from_rgba(drawing).unwrap();
    assert_eq!(signature.width, WIDEST);
    assert!(signature.height <= 12 && signature.height >= 9, "{}", signature.height);
    assert_eq!(signature.rgba().unwrap().at(800, signature.height / 2), [0, 0, 0, 255]);
    assert!(Signature::from_rgba(Rgba::blank(50, 50)).unwrap_err().contains("No ink"));
    // A transparent ground does not grey the ink's edge as it is made smaller.
    let mut edge = Rgba::blank(4, 1);
    edge.set(0, 0, [200, 0, 0, 255]);
    let half = fit(&edge, 2, 1);
    assert_eq!(half.at(0, 0), [200, 0, 0, 127]);
}

/// Kept as the record keeps it (base64) and read back; a data URL from the
/// window's drawing reads as its PNG; what is not a picture is refused.
#[test]
fn a_signature_is_kept_in_base64_and_read_from_a_data_url() {
    let mut drawing = Rgba::blank(30, 10);
    drawing.set(12, 5, [0, 0, 0, 255]);
    let png_bytes = png::encode(&drawing);
    let url = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&png_bytes));
    let signature = Signature::from_data_url(&url).unwrap();
    assert_eq!((signature.width, signature.height), (9, 9), "cropped to the dot and its margin");
    let again = Signature::from_base64(&signature.to_base64()).unwrap();
    assert_eq!(again, signature);
    assert!(signature.data_url().starts_with("data:image/png;base64,iVBOR"));
    assert!(Signature::from_base64("not a picture").is_err());
    assert!(Signature::from_data_url("data:image/png;base64,AAAA").is_err());
}
