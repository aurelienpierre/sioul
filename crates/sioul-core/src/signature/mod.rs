// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A person's signature as a picture (docs/pdf-forms.md, "Your signature"):
//! drawn on the screen, or taken from a scan or a photo whose paper is made
//! transparent, cropped to the ink and kept as a PNG of at most
//! `WIDEST` × `TALLEST` pixels, in the person's record (`persons::Person`,
//! `signature`, format 4). Forms and letters place it on a page
//! (`pdfform::Fill::signature`). A picture of a signature is no electronic
//! signature in the legal sense, and Sioul's words never say it is.

pub mod png;

use base64::Engine as _;
pub use png::Rgba;

/// The widest and tallest a kept signature is, in pixels: enough for 13 cm at 300 dots an inch.
pub const WIDEST: u32 = 1600;
pub const TALLEST: u32 = 800;
/// The largest PNG taken as a signature, before it is read: 8 MB.
pub const LARGEST_FILE: usize = 8 << 20;
/// What a picture with no ink says (`from_rgba`): the window says it in the person's words.
pub const NO_INK: &str = "No ink was found in this picture: draw the signature again, or choose another scan.";

/// A kept signature: its PNG, and its size in pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

impl Signature {
    /// A signature as a person's record keeps it: its PNG in base64. Read
    /// whole, so that a damaged one is said rather than drawn.
    pub fn from_base64(text: &str) -> Result<Signature, String> {
        let bytes = base64::engine::general_purpose::STANDARD.decode(text.trim()).map_err(|_| "This signature is not a picture.".to_string())?;
        let image = png::decode(&bytes)?;
        Ok(Signature { png: bytes, width: image.width, height: image.height })
    }

    /// A signature from a PNG given (an agent's, a file's): read, made
    /// transparent where it is opaque (a scan), cropped and made small enough.
    pub fn from_png(bytes: &[u8]) -> Result<Signature, String> {
        if bytes.len() > LARGEST_FILE {
            return Err("This picture is too large for a signature.".into());
        }
        Signature::from_rgba(png::decode(bytes)?)
    }

    /// A data URL ("data:image/png;base64,…"), or the bare base64, as the
    /// window's drawing gives it: read as `from_png`.
    pub fn from_data_url(text: &str) -> Result<Signature, String> {
        let text = text.trim();
        let bare = text.split_once("base64,").map_or(text, |(_, rest)| rest);
        let bytes = base64::engine::general_purpose::STANDARD.decode(bare.trim()).map_err(|_| "This signature is not a picture.".to_string())?;
        Signature::from_png(&bytes)
    }

    /// A signature from pixels: those of a scan or a photo (every pixel
    /// opaque) have their paper made transparent (`ink_of_scan`); those
    /// already transparent somewhere (a drawing) are kept as they are. Then
    /// cropped to the ink with a small margin, and made at most
    /// `WIDEST` × `TALLEST` pixels.
    pub fn from_rgba(image: Rgba) -> Result<Signature, String> {
        let opaque = image.pixels.chunks_exact(4).all(|p| p[3] == 255);
        let inked = if opaque { ink_of_scan(&image) } else { image };
        let cropped = crop(&inked).ok_or(NO_INK)?;
        let small = fit(&cropped, WIDEST, TALLEST);
        Ok(Signature { png: png::encode(&small), width: small.width, height: small.height })
    }

    /// Its PNG in base64, as the person's record keeps it.
    pub fn to_base64(&self) -> String {
        base64::engine::general_purpose::STANDARD.encode(&self.png)
    }

    /// As the window shows it: "data:image/png;base64,…".
    pub fn data_url(&self) -> String {
        format!("data:image/png;base64,{}", self.to_base64())
    }

    /// Its pixels.
    pub fn rgba(&self) -> Result<Rgba, String> {
        png::decode(&self.png)
    }
}

/// How dark a pixel is, 0 (white) to 255 (black), by its luma (Rec. 601).
fn luma(p: [u8; 4]) -> u8 {
    ((299 * u32::from(p[0]) + 587 * u32::from(p[1]) + 114 * u32::from(p[2])) / 1000) as u8
}

/// A scan's or a photo's ink on a transparent ground: the paper's
/// lightness is what most pixels have (their 80th percentile), the ink's
/// the darkest (their 2nd percentile); a pixel is transparent within a
/// fifth of the way from the paper to the ink, opaque past half of it, and
/// in between partly so; its colour stays the ink's own (blue ink stays blue).
pub fn ink_of_scan(image: &Rgba) -> Rgba {
    let mut counts = [0u64; 256];
    for p in image.pixels.chunks_exact(4) {
        counts[usize::from(luma([p[0], p[1], p[2], 255]))] += 1;
    }
    let total: u64 = counts.iter().sum();
    let percentile = |share: f32| -> f32 {
        let wanted = (total as f32 * share) as u64;
        let mut seen = 0;
        for (level, n) in counts.iter().enumerate() {
            seen += n;
            if seen > wanted {
                return level as f32;
            }
        }
        255.0
    };
    let paper = percentile(0.8);
    let ink = percentile(0.02).min(paper - 1.0);
    let span = (paper - ink).max(40.0);
    let mut out = image.clone();
    for p in out.pixels.chunks_exact_mut(4) {
        let t = (paper - f32::from(luma([p[0], p[1], p[2], 255]))) / span;
        let alpha = ((t - 0.2) / 0.3).clamp(0.0, 1.0);
        p[3] = (alpha * 255.0).round() as u8;
    }
    out
}

/// The picture cropped to its ink (pixels at least a little opaque) with a
/// margin of four pixels; None when it holds no ink.
pub fn crop(image: &Rgba) -> Option<Rgba> {
    let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0u32, 0u32);
    for y in 0..image.height {
        for x in 0..image.width {
            if image.at(x, y)[3] > 16 {
                left = left.min(x);
                right = right.max(x);
                top = top.min(y);
                bottom = bottom.max(y);
            }
        }
    }
    if left > right {
        return None;
    }
    let (left, top) = (left.saturating_sub(4), top.saturating_sub(4));
    let (right, bottom) = ((right + 4).min(image.width - 1), (bottom + 4).min(image.height - 1));
    let mut out = Rgba::blank(right - left + 1, bottom - top + 1);
    for y in top..=bottom {
        for x in left..=right {
            out.set(x - left, y - top, image.at(x, y));
        }
    }
    Some(out)
}

/// The picture made at most `widest` × `tallest`, its proportions kept,
/// each new pixel the average of those it covers (their colour weighted by
/// their opacity, so that a transparent ground does not grey the ink's edge).
pub fn fit(image: &Rgba, widest: u32, tallest: u32) -> Rgba {
    let scale = (f64::from(image.width) / f64::from(widest)).max(f64::from(image.height) / f64::from(tallest));
    if scale <= 1.0 {
        return image.clone();
    }
    let width = ((f64::from(image.width) / scale).round() as u32).max(1);
    let height = ((f64::from(image.height) / scale).round() as u32).max(1);
    let mut out = Rgba::blank(width, height);
    for y in 0..height {
        let (y0, y1) = ((f64::from(y) * scale) as u32, (((f64::from(y) + 1.0) * scale) as u32).clamp((f64::from(y) * scale) as u32 + 1, image.height));
        for x in 0..width {
            let (x0, x1) = ((f64::from(x) * scale) as u32, (((f64::from(x) + 1.0) * scale) as u32).clamp((f64::from(x) * scale) as u32 + 1, image.width));
            let (mut r, mut g, mut b, mut a, mut n) = (0u64, 0u64, 0u64, 0u64, 0u64);
            for sy in y0..y1.min(image.height) {
                for sx in x0..x1.min(image.width) {
                    let p = image.at(sx, sy);
                    let alpha = u64::from(p[3]);
                    r += u64::from(p[0]) * alpha;
                    g += u64::from(p[1]) * alpha;
                    b += u64::from(p[2]) * alpha;
                    a += alpha;
                    n += 1;
                }
            }
            let pixel = if a == 0 || n == 0 { [0, 0, 0, 0] } else { [(r / a) as u8, (g / a) as u8, (b / a) as u8, (a / n) as u8] };
            out.set(x, y, pixel);
        }
    }
    out
}

#[cfg(test)]
mod tests;
