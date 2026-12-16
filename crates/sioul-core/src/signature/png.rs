// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! PNG read and written as far as a signature needs (docs/pdf-forms.md,
//! "Your signature"): read, every colour type of 1 to 16 bits a channel
//! that a scanner, a phone or a drawing program writes, transparency
//! included, not interlaced; written, eight bits a channel with its alpha.
//! The pixels come out as RGBA, eight bits a channel. A picture larger
//! than `LARGEST` pixels is refused before anything is inflated, and the
//! inflated data is read no further than the picture needs.

use std::io::{Read, Write};

/// The most pixels a picture read here may hold: 40 million (a phone's photo is 12 to 50).
pub const LARGEST: u64 = 40_000_000;

/// The eight bytes every PNG file starts with.
pub(super) const MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// A picture's pixels, each four bytes: red, green, blue, alpha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgba {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Rgba {
    /// A picture of this size, every pixel transparent.
    pub fn blank(width: u32, height: u32) -> Rgba {
        Rgba { width, height, pixels: vec![0; width as usize * height as usize * 4] }
    }

    /// The pixel at (x, y), from the top-left corner.
    pub fn at(&self, x: u32, y: u32) -> [u8; 4] {
        let i = (y as usize * self.width as usize + x as usize) * 4;
        [self.pixels[i], self.pixels[i + 1], self.pixels[i + 2], self.pixels[i + 3]]
    }

    pub fn set(&mut self, x: u32, y: u32, pixel: [u8; 4]) {
        let i = (y as usize * self.width as usize + x as usize) * 4;
        self.pixels[i..i + 4].copy_from_slice(&pixel);
    }
}

/// CRC-32 as PNG checks each chunk (ISO 3309, the polynomial reversed).
pub(super) fn crc32(parts: &[&[u8]]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for part in parts {
        for &byte in *part {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
            }
        }
    }
    !crc
}

fn be32(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// The picture a PNG file holds, as RGBA.
pub fn decode(bytes: &[u8]) -> Result<Rgba, String> {
    if bytes.len() < 8 || &bytes[..8] != MAGIC {
        return Err("This is not a PNG picture.".into());
    }
    let mut at = 8;
    let mut header: Option<(u32, u32, u8, u8)> = None;
    let mut palette: Vec<[u8; 3]> = Vec::new();
    let mut alphas: Vec<u8> = Vec::new();
    let mut key: Option<Vec<u16>> = None;
    let mut data: Vec<u8> = Vec::new();
    while at + 12 <= bytes.len() {
        let length = be32(&bytes[at..]) as usize;
        let kind = &bytes[at + 4..at + 8];
        let Some(end) = (at + 8).checked_add(length).filter(|end| end + 4 <= bytes.len()) else { return Err("This PNG picture is cut short.".into()) };
        let body = &bytes[at + 8..end];
        if crc32(&[kind, body]) != be32(&bytes[end..]) {
            return Err("This PNG picture is damaged.".into());
        }
        match kind {
            b"IHDR" if body.len() == 13 => {
                let (width, height, depth, colour) = (be32(body), be32(&body[4..]), body[8], body[9]);
                if body[12] != 0 {
                    return Err("This PNG picture is interlaced: save it again without interlacing.".into());
                }
                let fits = match colour {
                    0 => matches!(depth, 1 | 2 | 4 | 8 | 16),
                    3 => matches!(depth, 1 | 2 | 4 | 8),
                    2 | 4 | 6 => matches!(depth, 8 | 16),
                    _ => false,
                };
                if !fits || body[10] != 0 || body[11] != 0 {
                    return Err("This PNG picture is of a kind Sioul does not read.".into());
                }
                if width == 0 || height == 0 || u64::from(width) * u64::from(height) > LARGEST {
                    return Err("This picture is too large.".into());
                }
                header = Some((width, height, depth, colour));
            }
            b"PLTE" => palette = body.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(),
            b"tRNS" => match header.map(|h| h.3) {
                Some(3) => alphas = body.to_vec(),
                Some(0) if body.len() >= 2 => key = Some(vec![u16::from_be_bytes([body[0], body[1]])]),
                Some(2) if body.len() >= 6 => key = Some(body.chunks_exact(2).take(3).map(|c| u16::from_be_bytes([c[0], c[1]])).collect()),
                _ => {}
            },
            b"IDAT" => data.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        at = end + 4;
    }
    let (width, height, depth, colour) = header.ok_or("This PNG picture has no header.")?;
    let channels: usize = match colour {
        0 | 3 => 1,
        2 => 3,
        4 => 2,
        _ => 4,
    };
    let bits = channels * usize::from(depth);
    let row = (width as usize * bits).div_ceil(8);
    let step = bits.div_ceil(8).max(1);
    let wanted = (row + 1) * height as usize;
    let mut raw = Vec::with_capacity(wanted);
    flate2::read::ZlibDecoder::new(&data[..]).take(wanted as u64).read_to_end(&mut raw).map_err(|_| "This PNG picture is damaged.".to_string())?;
    if raw.len() < wanted {
        return Err("This PNG picture is cut short.".into());
    }
    // Each row unfiltered against the one before (PNG's five filters).
    let mut previous = vec![0u8; row];
    let mut current = vec![0u8; row];
    let mut out = Rgba::blank(width, height);
    for y in 0..height as usize {
        let start = y * (row + 1);
        let filter = raw[start];
        current.copy_from_slice(&raw[start + 1..start + 1 + row]);
        for i in 0..row {
            let left = if i >= step { current[i - step] } else { 0 };
            let up = previous[i];
            let corner = if i >= step { previous[i - step] } else { 0 };
            let add = match filter {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                4 => {
                    let p = i16::from(left) + i16::from(up) - i16::from(corner);
                    let (pa, pb, pc) = ((p - i16::from(left)).abs(), (p - i16::from(up)).abs(), (p - i16::from(corner)).abs());
                    if pa <= pb && pa <= pc {
                        left
                    } else if pb <= pc {
                        up
                    } else {
                        corner
                    }
                }
                _ => return Err("This PNG picture is damaged.".into()),
            };
            current[i] = current[i].wrapping_add(add);
        }
        for x in 0..width as usize {
            // Each channel's sample, as written (1 to 16 bits), and scaled to eight bits.
            let sample = |c: usize| -> (u16, u8) {
                let index = x * channels + c;
                match depth {
                    16 => {
                        let v = u16::from_be_bytes([current[index * 2], current[index * 2 + 1]]);
                        (v, (v >> 8) as u8)
                    }
                    8 => (u16::from(current[index]), current[index]),
                    d => {
                        let d = usize::from(d);
                        let bit = index * d;
                        let v = (current[bit / 8] >> (8 - d - bit % 8)) & ((1u8 << d) - 1);
                        let max = (1u16 << d) - 1;
                        (u16::from(v), (u16::from(v) * 255 / max) as u8)
                    }
                }
            };
            let pixel = match colour {
                0 => {
                    let (raw, v) = sample(0);
                    let a = if key.as_ref().is_some_and(|k| k[0] == raw) { 0 } else { 255 };
                    [v, v, v, a]
                }
                2 => {
                    let ((r0, r), (g0, g), (b0, b)) = (sample(0), sample(1), sample(2));
                    let a = if key.as_ref().is_some_and(|k| k.len() == 3 && k[0] == r0 && k[1] == g0 && k[2] == b0) { 0 } else { 255 };
                    [r, g, b, a]
                }
                3 => {
                    let (index, _) = sample(0);
                    let index = usize::from(index);
                    let [r, g, b] = palette.get(index).copied().unwrap_or([0, 0, 0]);
                    [r, g, b, alphas.get(index).copied().unwrap_or(255)]
                }
                4 => {
                    let ((_, v), (_, a)) = (sample(0), sample(1));
                    [v, v, v, a]
                }
                _ => [sample(0).1, sample(1).1, sample(2).1, sample(3).1],
            };
            out.set(x as u32, y as u32, pixel);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    Ok(out)
}

/// One chunk: its length, its kind, its body, its check.
pub(super) fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    out.extend_from_slice(&crc32(&[kind.as_slice(), body]).to_be_bytes());
}

/// The picture as a PNG file: eight bits a channel with its alpha, each row
/// filtered by its left neighbour ("Sub"), which suits the flat runs of a signature.
pub fn encode(image: &Rgba) -> Vec<u8> {
    let row = image.width as usize * 4;
    let mut filtered = Vec::with_capacity((row + 1) * image.height as usize);
    for y in 0..image.height as usize {
        let line = &image.pixels[y * row..(y + 1) * row];
        filtered.push(1);
        for i in 0..row {
            let left = if i >= 4 { line[i - 4] } else { 0 };
            filtered.push(line[i].wrapping_sub(left));
        }
    }
    let mut deflated = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    // Writing into memory cannot fail.
    let _ = deflated.write_all(&filtered);
    let deflated = deflated.finish().unwrap_or_default();
    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&image.width.to_be_bytes());
    header.extend_from_slice(&image.height.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    let mut out = MAGIC.to_vec();
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"IDAT", &deflated);
    chunk(&mut out, b"IEND", &[]);
    out
}
