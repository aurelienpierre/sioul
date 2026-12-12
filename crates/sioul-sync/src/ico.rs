// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! An icon file (ICO) cut down to a picture small enough to be shown beside
//! a row (`favicon`). Many sites' icon files hold the same picture at four
//! sizes or more, 256 pixels among them stored as a raw bitmap of 270 KB,
//! where a row needs one picture of about 64 pixels. The entry nearest
//! 64 pixels is kept alone: as a PNG when it is one, else as an icon file of
//! that one entry. A raw 32- or 24-bit entry still too large is scaled down
//! to 64 pixels. Nothing here decodes a PNG: an entry in PNG too large is
//! passed by for the next one.

/// The side of the picture a row is given, in pixels.
const ROW: u32 = 64;

/// One picture of an icon file: its side in pixels, its colour depth in
/// bits and its bytes (a PNG, or a bitmap without its file header).
struct Entry<'a> {
    side: u32,
    depth: u16,
    data: &'a [u8],
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    bytes.get(at..at.checked_add(2)?).map(|b| u16::from_le_bytes([b[0], b[1]]))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    bytes.get(at..at.checked_add(4)?).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// The pictures of an icon file, as its directory lists them; the side and
/// depth read from each picture's own header when it has one.
fn entries(bytes: &[u8]) -> Vec<Entry<'_>> {
    if u16_at(bytes, 0) != Some(0) || u16_at(bytes, 2) != Some(1) {
        return Vec::new();
    }
    let count = usize::from(u16_at(bytes, 4).unwrap_or(0));
    (0..count)
        .filter_map(|i| {
            let at = 6 + 16 * i;
            let side_of = |b: u8| if b == 0 { 256 } else { u32::from(b) };
            let listed = side_of(*bytes.get(at)?).max(side_of(*bytes.get(at + 1)?));
            let length = usize::try_from(u32_at(bytes, at + 8)?).ok()?;
            let offset = usize::try_from(u32_at(bytes, at + 12)?).ok()?;
            let data = bytes.get(offset..offset.checked_add(length)?)?;
            let (side, depth) = if data.starts_with(b"\x89PNG") {
                // The PNG's own header: its width and height, big-endian.
                let be = |at: usize| data.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
                (be(16).zip(be(20)).map_or(listed, |(w, h)| w.max(h)), 32)
            } else {
                let width = u32_at(data, 4).unwrap_or(listed);
                let height = u32_at(data, 8).map_or(listed, |h| h / 2);
                (width.max(height), u16_at(data, 14).unwrap_or_else(|| u16_at(bytes, at + 6).unwrap_or(0)))
            };
            Some(Entry { side, depth, data })
        })
        .collect()
}

/// An icon file of one entry, its bytes `data` (a bitmap or a PNG).
fn single(side: u32, depth: u16, data: &[u8]) -> Vec<u8> {
    let listed = u8::try_from(side).ok().filter(|_| side < 256).unwrap_or(0);
    let colours = if depth < 8 { 1u8 << depth } else { 0 };
    let mut out = Vec::with_capacity(22 + data.len());
    out.extend_from_slice(&[0, 0, 1, 0, 1, 0, listed, listed, colours, 0]);
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&depth.to_le_bytes());
    out.extend_from_slice(&u32::try_from(data.len()).unwrap_or(u32::MAX).to_le_bytes());
    out.extend_from_slice(&22u32.to_le_bytes());
    out.extend_from_slice(data);
    out
}

/// An entry kept alone: a PNG as itself, a bitmap as an icon file of its own.
fn alone(entry: &Entry) -> (Vec<u8>, &'static str) {
    if entry.data.starts_with(b"\x89PNG") { (entry.data.to_vec(), "png") } else { (single(entry.side, entry.depth, entry.data), "ico") }
}

/// The picture of an icon file to keep for a row, at most `largest` bytes:
/// the entry nearest 64 pixels (the larger of two as near, the deeper
/// colours of two as large), else the next nearest that fits, else a raw
/// bitmap scaled down to 64 pixels; none when nothing fits.
pub(crate) fn shown(bytes: &[u8], largest: usize) -> Option<(Vec<u8>, &'static str)> {
    let mut all = entries(bytes);
    all.sort_by_key(|e| (e.side.abs_diff(ROW), std::cmp::Reverse(e.side), std::cmp::Reverse(e.depth)));
    all.iter().map(alone).find(|(kept, _)| kept.len() <= largest).or_else(|| all.iter().filter_map(scaled).find(|(kept, _)| kept.len() <= largest))
}

/// A raw bitmap entry of 32 or 24 bits larger than 64 pixels, scaled down
/// to 64 pixels on its longer side: each new pixel the mean of the pixels it
/// covers, weighted by their opacity; an icon file of that one entry.
fn scaled(entry: &Entry) -> Option<(Vec<u8>, &'static str)> {
    let d = entry.data;
    let header = usize::try_from(u32_at(d, 0)?).ok()?;
    let (width, height2, depth, compression) = (u32_at(d, 4)?, u32_at(d, 8)?, u16_at(d, 14)?, u32_at(d, 16)?);
    let (w, h) = (usize::try_from(width).ok()?, usize::try_from(height2 / 2).ok()?);
    if header < 40 || compression != 0 || !matches!(depth, 24 | 32) || w == 0 || h == 0 || w > 4096 || h > 4096 || (w <= ROW as usize && h <= ROW as usize) {
        return None;
    }
    let bytes_per = usize::from(depth / 8);
    let stride = (w * bytes_per).div_ceil(4) * 4;
    let mask_stride = w.div_ceil(32) * 4;
    let pixels = d.get(header..header + stride * h)?;
    let mask = d.get(header + stride * h..header + stride * h + mask_stride * h);
    // Each pixel as red, green, blue and opacity, rows bottom up as stored.
    let mut rgba: Vec<[u32; 4]> = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let p = &pixels[y * stride + x * bytes_per..];
            rgba.push([u32::from(p[2]), u32::from(p[1]), u32::from(p[0]), if depth == 32 { u32::from(p[3]) } else { 255 }]);
        }
    }
    // No opacity in the colours (a 24-bit picture, an old 32-bit one): the mask says what is clear.
    if rgba.iter().all(|p| p[3] == 0) || depth == 24 {
        for y in 0..h {
            for x in 0..w {
                let clear = mask.is_some_and(|m| m[y * mask_stride + x / 8] & (0x80 >> (x % 8)) != 0);
                rgba[y * w + x][3] = if clear { 0 } else { 255 };
            }
        }
    }
    let side = ROW as usize;
    let (tw, th) = if w >= h { (side, (h * side / w).max(1)) } else { ((w * side / h).max(1), side) };
    let mut colours = Vec::with_capacity(tw * th * 4);
    let mut opaque = Vec::with_capacity(tw * th);
    for ty in 0..th {
        let (y0, y1) = (ty * h / th, ((ty + 1) * h / th).max(ty * h / th + 1));
        for tx in 0..tw {
            let (x0, x1) = (tx * w / tw, ((tx + 1) * w / tw).max(tx * w / tw + 1));
            let (mut sum, mut alpha, mut count) = ([0u64; 3], 0u64, 0u64);
            for y in y0..y1 {
                for p in &rgba[y * w + x0..y * w + x1] {
                    for c in 0..3 {
                        sum[c] += u64::from(p[c]) * u64::from(p[3]);
                    }
                    alpha += u64::from(p[3]);
                    count += 1;
                }
            }
            let byte = |v: u64| u8::try_from(v.min(255)).unwrap_or(255);
            let mean = |c: usize| if alpha == 0 { 0 } else { byte(sum[c] / alpha) };
            let a = byte(alpha / count.max(1));
            colours.extend_from_slice(&[mean(2), mean(1), mean(0), a]);
            opaque.push(a > 0);
        }
    }
    let new_mask_stride = tw.div_ceil(32) * 4;
    let mut new_mask = vec![0u8; new_mask_stride * th];
    for (i, seen) in opaque.iter().enumerate() {
        if !seen {
            new_mask[(i / tw) * new_mask_stride + (i % tw) / 8] |= 0x80 >> (i % tw % 8);
        }
    }
    let as_u32 = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let mut data = Vec::with_capacity(40 + colours.len() + new_mask.len());
    data.extend_from_slice(&40u32.to_le_bytes());
    data.extend_from_slice(&as_u32(tw).to_le_bytes());
    data.extend_from_slice(&as_u32(th * 2).to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&32u16.to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&as_u32(colours.len() + new_mask.len()).to_le_bytes());
    data.extend_from_slice(&[0; 16]);
    data.extend_from_slice(&colours);
    data.extend_from_slice(&new_mask);
    Some((single(as_u32(tw.max(th)), 32, &data), "ico"))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A raw 32-bit bitmap entry of `side` pixels, every pixel `bgra`.
    pub(crate) fn bitmap(side: u32, bgra: [u8; 4]) -> Vec<u8> {
        let s = side as usize;
        let mut data = Vec::new();
        data.extend_from_slice(&40u32.to_le_bytes());
        data.extend_from_slice(&side.to_le_bytes());
        data.extend_from_slice(&(side * 2).to_le_bytes());
        data.extend_from_slice(&1u16.to_le_bytes());
        data.extend_from_slice(&32u16.to_le_bytes());
        data.extend_from_slice(&[0; 24]);
        for _ in 0..s * s {
            data.extend_from_slice(&bgra);
        }
        data.extend(std::iter::repeat_n(0u8, s.div_ceil(32) * 4 * s));
        data
    }

    /// A PNG entry's first bytes, its header saying `side` pixels.
    pub(crate) fn png(side: u32, length: usize) -> Vec<u8> {
        let mut data = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        data.extend_from_slice(&side.to_be_bytes());
        data.extend_from_slice(&side.to_be_bytes());
        data.resize(length.max(data.len()), 0);
        data
    }

    /// An icon file of these entries, each a side and its bytes.
    pub(crate) fn file(parts: &[(u32, Vec<u8>)]) -> Vec<u8> {
        let mut out = vec![0, 0, 1, 0];
        out.extend_from_slice(&u16::try_from(parts.len()).unwrap().to_le_bytes());
        let mut offset = 6 + 16 * parts.len();
        for (side, data) in parts {
            let listed = if *side >= 256 { 0 } else { u8::try_from(*side).unwrap() };
            out.extend_from_slice(&[listed, listed, 0, 0, 1, 0, 32, 0]);
            out.extend_from_slice(&u32::try_from(data.len()).unwrap().to_le_bytes());
            out.extend_from_slice(&u32::try_from(offset).unwrap().to_le_bytes());
            offset += data.len();
        }
        for (_, data) in parts {
            out.extend_from_slice(data);
        }
        out
    }

    /// A generator's usual icon file (16, 32, 48 and 256 pixels, all raw
    /// 32-bit bitmaps: 285,478 bytes) gives its 48-pixel entry alone, a
    /// tenth of the limit; a PNG entry is kept as a PNG.
    #[test]
    fn the_entry_nearest_64_pixels_is_kept_alone() {
        let whole = file(&[(16, bitmap(16, [1, 2, 3, 255])), (32, bitmap(32, [1, 2, 3, 255])), (48, bitmap(48, [9, 9, 9, 255])), (256, bitmap(256, [1, 2, 3, 255]))]);
        assert_eq!(whole.len(), 285_478, "the shape of the files reported");
        let (kept, kind) = shown(&whole, 256 * 1024).unwrap();
        assert_eq!(kind, "ico");
        assert_eq!(kept, single(48, 32, &bitmap(48, [9, 9, 9, 255])));
        assert_eq!(entries(&kept).len(), 1);
        assert!(kept.len() < 10_000);

        // A PNG entry of 64 pixels beside bitmaps: kept as the PNG it is.
        let whole = file(&[(16, bitmap(16, [0, 0, 0, 255])), (64, png(64, 900)), (256, png(256, 40_000))]);
        assert_eq!(shown(&whole, 256 * 1024), Some((png(64, 900), "png")));
        // The nearest one too large: the next nearest that fits.
        let whole = file(&[(96, png(96, 300_000)), (16, bitmap(16, [0, 0, 0, 255]))]);
        assert_eq!(shown(&whole, 256 * 1024).map(|(_, kind)| kind), Some("ico"));
        // Not an icon file, or one whose directory points past its end: nothing.
        assert_eq!(shown(b"\0\0\x01\0\x01\0junk", 256 * 1024), None);
        assert_eq!(shown(b"<html>", 256 * 1024), None);
    }

    /// A lone raw 32-bit entry of 253 by 256 pixels (267 KB, a key server's
    /// icon) is scaled down to 64 pixels, its colours and its clear corner kept.
    #[test]
    fn a_lone_large_bitmap_is_scaled_down() {
        let (w, h) = (253usize, 256usize);
        let mut data = bitmap(256, [0, 0, 0, 0]);
        data[4..8].copy_from_slice(&u32::try_from(w).unwrap().to_le_bytes());
        data.truncate(40);
        for y in 0..h {
            for x in 0..w {
                // The bottom-left quarter clear, the rest opaque blue.
                data.extend_from_slice(if y < h / 2 && x < w / 2 { &[0u8, 0, 0, 0] } else { &[200u8, 0, 0, 255] });
            }
        }
        data.extend(std::iter::repeat_n(0u8, w.div_ceil(32) * 4 * h));
        let whole = file(&[(256, data)]);
        assert!(whole.len() > 256 * 1024, "{}", whole.len());
        let (kept, kind) = shown(&whole, 256 * 1024).unwrap();
        assert_eq!(kind, "ico");
        let one = entries(&kept);
        assert_eq!(one.len(), 1);
        assert_eq!((one[0].side, one[0].depth), (64, 32));
        let width = u32_at(one[0].data, 4).unwrap() as usize;
        assert_eq!((width, u32_at(one[0].data, 8).unwrap()), (63, 128), "the shape kept, 64 high");
        let pixel = |x: usize, y: usize| &one[0].data[40 + (y * width + x) * 4..40 + (y * width + x) * 4 + 4];
        assert_eq!(pixel(0, 0), [0, 0, 0, 0], "the clear corner stays clear");
        assert_eq!(pixel(width - 1, 63), [200, 0, 0, 255], "the blue stays blue");
        assert!(kept.len() < 20_000);
    }
}
