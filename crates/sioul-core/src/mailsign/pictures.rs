// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A picture chosen for an address's signature, made fit to be sent
//! (docs/client.md, "Your signature"): told by its first bytes, never by
//! its name; read by that kind's own decoder alone, in Rust, on every device
//! and for an agent alike; a photo's orientation applied, its colours turned
//! into sRGB; made small; then written anew from its pixels, so that nothing
//! else of the file leaves with it (no position, no camera, no time, no
//! comment, no colour profile).

use super::{Picture, Place};
use crate::signature::{self, Rgba};
use std::io::Cursor;

/// The largest file taken, refused before anything decodes it.
pub const LARGEST_FILE: u64 = 20 << 20;
/// The most pixels decoded (a phone's photo holds 12 to 50 million).
const MOST_PIXELS: u64 = 64_000_000;
/// A photo larger than twice this on its short side is averaged by blocks as it is read, down to
/// this at least: more than any place needs (`Place::drawn`, twice).
const SHRUNK_TO: u32 = 1280;
const FIRST_QUALITY: u8 = 88;
const LAST_QUALITY: u8 = 40;

/// Why a file is not taken as a signature's picture: the message that says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// Over `LARGEST_FILE`, or more pixels than `MOST_PIXELS`.
    TooLarge,
    /// No PNG, JPEG, WebP nor GIF: a drawing (SVG), a document, a phone's HEIC.
    OtherKind,
    /// One of those, damaged.
    Unread,
}

impl Refused {
    /// The words' name in the translations.
    pub fn message(self) -> &'static str {
        match self {
            Refused::TooLarge => "signature-picture-too-large",
            Refused::OtherKind => "signature-picture-other-kind",
            Refused::Unread => "signature-picture-unread",
        }
    }
}

/// The picture of the file at `path`, made fit for its place.
pub fn from_file(path: &std::path::Path, place: Place) -> Result<Picture, Refused> {
    let size = crate::files::metadata(path).map_err(|_| Refused::Unread)?.len();
    if size > LARGEST_FILE {
        return Err(Refused::TooLarge);
    }
    from_bytes(&crate::files::read(path).map_err(|_| Refused::Unread)?, place)
}

/// The same from the file's bytes.
pub fn from_bytes(bytes: &[u8], place: Place) -> Result<Picture, Refused> {
    if bytes.len() as u64 > LARGEST_FILE {
        return Err(Refused::TooLarge);
    }
    let kind = crate::notes::picture_type(bytes).ok_or(Refused::OtherKind)?;
    if let Some((width, height)) = crate::notes::picture_size(bytes)
        && u64::from(width) * u64::from(height) > MOST_PIXELS
    {
        return Err(Refused::TooLarge);
    }
    let read = match kind {
        "image/jpeg" => jpeg(bytes)?,
        "image/webp" => webp(bytes)?,
        "image/gif" => gif(bytes)?,
        _ => png(bytes)?,
    };
    if read.image.width == 0 || read.image.height == 0 {
        return Err(Refused::Unread);
    }
    // Kept at twice the size it is drawn at, sharp on a dense screen; its box lies as the picture is stored.
    let (widest, tallest) = place.drawn();
    let (widest, tallest) = if read.turned >= 5 { (tallest, widest) } else { (widest, tallest) };
    let mut image = upright(signature::fit(&read.image, widest * 2, tallest * 2), read.turned);
    if read.p3 {
        srgb_from_p3(&mut image);
    }
    // Erased to transparent, a pixel may keep its colour in the file: it does not leave.
    for pixel in image.pixels.chunks_exact_mut(4).filter(|p| p[3] == 0) {
        pixel.fill(0);
    }
    let photo = kind == "image/jpeg";
    let made = written(&image, photo, place).or_else(|| {
        // Too heavy still, in a text: at the size it is drawn at.
        let (widest, tallest) = place.drawn();
        written(&signature::fit(&image, widest, tallest), photo, place)
    });
    made.ok_or(Refused::Unread)
}

/// A picture as its file holds it, before it is made upright.
struct Read {
    image: Rgba,
    /// Its EXIF orientation, 1 (upright) to 8.
    turned: u8,
    /// Its colours are Display P3's (an iPhone's photos), not sRGB's.
    p3: bool,
}

fn blank_of(width: u32, height: u32) -> Result<Rgba, Refused> {
    if width == 0 || height == 0 {
        return Err(Refused::Unread);
    }
    if u64::from(width) * u64::from(height) > MOST_PIXELS {
        return Err(Refused::TooLarge);
    }
    Ok(Rgba::blank(width, height))
}

/// Pixels of one to four channels, eight bits each, as RGBA.
fn rgba_of(width: u32, height: u32, channels: usize, data: &[u8]) -> Result<Rgba, Refused> {
    // A large photo is averaged by blocks as it is read, never held twice whole (a phone's memory).
    let block = width.min(height) / SHRUNK_TO;
    if matches!(channels, 1 | 3) && block > 1 {
        return blocks_of(width, height, channels, data, block);
    }
    let mut image = blank_of(width, height)?;
    if data.len() < image.pixels.len() / 4 * channels {
        return Err(Refused::Unread);
    }
    for (out, p) in image.pixels.chunks_exact_mut(4).zip(data.chunks_exact(channels)) {
        out.copy_from_slice(&match *p {
            [grey] => [grey, grey, grey, 255],
            [grey, alpha] => [grey, grey, grey, alpha],
            [r, g, b] => [r, g, b, 255],
            [r, g, b, a] => [r, g, b, a],
            _ => return Err(Refused::Unread),
        });
    }
    Ok(image)
}

/// The same, each `block` × `block` square of its pixels made one; no transparency.
fn blocks_of(width: u32, height: u32, channels: usize, data: &[u8], block: u32) -> Result<Rgba, Refused> {
    let (wide, square) = (width as usize, block as usize);
    if data.len() < wide * height as usize * channels {
        return Err(Refused::Unread);
    }
    let mut image = blank_of(width / block, height / block)?;
    for y in 0..image.height {
        for x in 0..image.width {
            let mut sum = [0u32; 3];
            for sy in 0..square {
                let from = ((y as usize * square + sy) * wide + x as usize * square) * channels;
                for p in data[from..from + square * channels].chunks_exact(channels) {
                    for (total, value) in sum.iter_mut().zip([p[0], p[channels / 2], p[channels - 1]]) {
                        *total += u32::from(value);
                    }
                }
            }
            let [r, g, b] = sum.map(|total| (total / (block * block)) as u8);
            image.set(x, y, [r, g, b, 255]);
        }
    }
    Ok(image)
}

fn jpeg(bytes: &[u8]) -> Result<Read, Refused> {
    use zune_jpeg::zune_core::bytestream::ZCursor;
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    decoder.decode_headers().map_err(|_| Refused::Unread)?;
    let info = decoder.info().ok_or(Refused::Unread)?;
    if u64::from(info.width) * u64::from(info.height) > MOST_PIXELS {
        return Err(Refused::TooLarge);
    }
    let data = decoder.decode().map_err(|_| Refused::Unread)?;
    let turned = decoder.exif().map_or(1, |exif| orientation(exif));
    let p3 = decoder.icc_profile().is_some_and(|icc| says_p3(&icc));
    Ok(Read { image: rgba_of(u32::from(info.width), u32::from(info.height), 3, &data)?, turned, p3 })
}

fn webp(bytes: &[u8]) -> Result<Read, Refused> {
    let mut decoder = image_webp::WebPDecoder::new(Cursor::new(bytes)).map_err(|_| Refused::Unread)?;
    let (width, height) = decoder.dimensions();
    blank_of(width, height)?;
    let channels = if decoder.has_alpha() { 4 } else { 3 };
    let mut data = vec![0; decoder.output_buffer_size().ok_or(Refused::TooLarge)?];
    decoder.read_image(&mut data).map_err(|_| Refused::Unread)?;
    let turned = decoder.exif_metadata().ok().flatten().map_or(1, |exif| orientation(&exif));
    let p3 = decoder.icc_profile().ok().flatten().is_some_and(|icc| says_p3(&icc));
    Ok(Read { image: rgba_of(width, height, channels, &data)?, turned, p3 })
}

/// A GIF's first frame, laid where it goes on the picture.
fn gif(bytes: &[u8]) -> Result<Read, Refused> {
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options.read_info(Cursor::new(bytes)).map_err(|_| Refused::Unread)?;
    let mut image = blank_of(u32::from(decoder.width()), u32::from(decoder.height()))?;
    let frame = decoder.read_next_frame().map_err(|_| Refused::Unread)?.ok_or(Refused::Unread)?;
    let (left, top, width) = (u32::from(frame.left), u32::from(frame.top), usize::from(frame.width).max(1));
    for (y, row) in (top..image.height).zip(frame.buffer.chunks_exact(width * 4)) {
        for (x, p) in (left..image.width).zip(row.chunks_exact(4)) {
            image.set(x, y, [p[0], p[1], p[2], p[3]]);
        }
    }
    Ok(Read { image, turned: 1, p3: false })
}

fn png(bytes: &[u8]) -> Result<Read, Refused> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|_| Refused::Unread)?;
    let (width, height) = (reader.info().width, reader.info().height);
    blank_of(width, height)?;
    let turned = reader.info().exif_metadata.as_deref().map_or(1, orientation);
    let p3 = reader.info().icc_profile.as_deref().is_some_and(says_p3);
    let mut data = vec![0; reader.output_buffer_size().ok_or(Refused::TooLarge)?];
    let frame = reader.next_frame(&mut data).map_err(|_| Refused::Unread)?;
    Ok(Read { image: rgba_of(width, height, frame.color_type.samples(), &data)?, turned, p3 })
}

/// The orientation a picture's file says (`orientation`), its pixels not
/// read: for a picture another reader decoded as it is stored. 1 for one that
/// says none, or that cannot be read.
pub fn orientation_of(bytes: &[u8]) -> u8 {
    let said = match crate::notes::picture_type(bytes) {
        Some("image/jpeg") => {
            let mut decoder = zune_jpeg::JpegDecoder::new(zune_jpeg::zune_core::bytestream::ZCursor::new(bytes));
            decoder.decode_headers().ok().and_then(|()| decoder.exif().map(|exif| orientation(exif)))
        }
        Some("image/webp") => image_webp::WebPDecoder::new(Cursor::new(bytes)).ok().and_then(|mut decoder| decoder.exif_metadata().ok().flatten()).map(|exif| orientation(&exif)),
        Some("image/png") => png::Decoder::new(Cursor::new(bytes)).read_info().ok().and_then(|reader| reader.info().exif_metadata.as_deref().map(orientation)),
        _ => None,
    };
    said.unwrap_or(1)
}

/// The orientation an EXIF block says (its tag 0x0112), 1 when it says none that is known.
fn orientation(exif: &[u8]) -> u8 {
    let tiff = exif.strip_prefix(b"Exif\0\0").unwrap_or(exif);
    let little = match tiff.get(..2) {
        Some(b"II") => true,
        Some(b"MM") => false,
        _ => return 1,
    };
    let two = |at: usize| tiff.get(at..at.checked_add(2)?).map(|b| if little { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) });
    let four = |at: usize| tiff.get(at..at.checked_add(4)?).map(|b| if little { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) } else { u32::from_be_bytes([b[0], b[1], b[2], b[3]]) });
    let found = || {
        let first = usize::try_from(four(4)?).ok()?;
        let count = usize::from(two(first)?);
        (0..count).map(|i| first.saturating_add(2 + i * 12)).find(|&at| two(at) == Some(0x0112)).and_then(|at| two(at + 8))
    };
    found().and_then(|v| u8::try_from(v).ok()).filter(|v| (1..=8).contains(v)).unwrap_or(1)
}

/// The picture as it is meant to be seen, from its EXIF orientation.
pub fn upright(image: Rgba, turned: u8) -> Rgba {
    if !(2..=8).contains(&turned) {
        return image;
    }
    let (w, h) = (image.width, image.height);
    let mut out = if turned >= 5 { Rgba::blank(h, w) } else { Rgba::blank(w, h) };
    for y in 0..out.height {
        for x in 0..out.width {
            let (sx, sy) = match turned {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                _ => (w - 1 - y, x),
            };
            out.set(x, y, image.at(sx, sy));
        }
    }
    out
}

/// Whether a colour profile is Display P3's: its description says so, in
/// one byte a letter or in two (ICC.1:2022 §10.15).
fn says_p3(profile: &[u8]) -> bool {
    let name = b"Display P3";
    let wide: Vec<u8> = name.iter().flat_map(|&b| [0, b]).collect();
    profile.windows(name.len()).any(|w| w == name) || profile.windows(wide.len()).any(|w| w == wide.as_slice())
}

/// Display P3's colours as sRGB's: the same curve and white, other
/// primaries; a colour sRGB cannot show is brought to its nearest edge.
fn srgb_from_p3(image: &mut Rgba) {
    let linear = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    let coded = |v: f32| {
        let v = v.clamp(0.0, 1.0);
        let v = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        (v * 255.0).round() as u8
    };
    for p in image.pixels.chunks_exact_mut(4) {
        let (r, g, b) = (linear(p[0]), linear(p[1]), linear(p[2]));
        p[0] = coded(1.224_94 * r - 0.224_94 * g);
        p[1] = coded(-0.042_06 * r + 1.042_06 * g);
        p[2] = coded(-0.019_64 * r - 0.078_64 * g + 1.098_27 * b);
    }
}

/// The picture written at most `Place::heaviest` bytes: a photo as a JPEG, its
/// quality lowered as needed; one with transparency, or a drawing, as a PNG,
/// at the size it is drawn at when it weighs too much, then as a JPEG on white.
fn written(image: &Rgba, photo: bool, place: Place) -> Option<Picture> {
    let light = |bytes: &Vec<u8>| bytes.len() <= place.heaviest();
    if !photo {
        let (widest, tallest) = place.drawn();
        let whole = signature::png::encode(image);
        let png = if light(&whole) { Some(whole) } else { Some(signature::png::encode(&signature::fit(image, widest, tallest))).filter(|_| image.pixels.chunks_exact(4).any(|p| p[3] < 255)).filter(light) };
        if let Some(bytes) = png {
            return Some(Picture::new(bytes, "png"));
        }
    }
    let laid: Vec<u8> = image.pixels.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]].map(|c| ((u32::from(c) * u32::from(p[3]) + 255 * (255 - u32::from(p[3])) + 127) / 255) as u8)).collect();
    let (width, height) = (u16::try_from(image.width).ok()?, u16::try_from(image.height).ok()?);
    let mut quality = FIRST_QUALITY;
    while quality >= LAST_QUALITY {
        let mut bytes = Vec::new();
        let mut encoder = jpeg_encoder::Encoder::new(&mut bytes, quality);
        encoder.set_sampling_factor(jpeg_encoder::SamplingFactor::F_1_1);
        encoder.encode(&laid, width, height, jpeg_encoder::ColorType::Rgb).ok()?;
        if light(&bytes) {
            return Some(Picture::new(bytes, "jpg"));
        }
        quality -= 8;
    }
    None
}
