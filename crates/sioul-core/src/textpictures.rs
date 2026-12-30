// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The pictures of a message's text (docs/client.md, "Pictures in the
//! text"): pasted or dropped there, made fit as a signature's are
//! (`mailsign::pictures`: cleaned, scaled, written anew from their pixels),
//! kept beside the draft under its name, and written in its text as
//! `![words](name)`. They leave as parts of the message that its HTML names
//! (`cid:`); the plain version says their words. A draft's text names only its
//! own: a name from elsewhere, or a path, is words, as in any message.

use crate::compose::mail_html_of;
use crate::mailsign::pictures::{self, Refused};
use crate::mailsign::{self, HEAVIEST_IN_TEXT, Picture, Place};
use base64::Engine as _;
use std::path::Path;

/// Whether `name` has the shape of a kept picture's: a draft's id, "-", then `mailsign::is_name`.
pub fn shaped(name: &str) -> bool {
    name.split_once('-').is_some_and(|(id, rest)| !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric()) && mailsign::is_name(rest))
}

/// Whether `name` is a picture of the draft `id`: never a path, never another draft's.
pub fn is_name(id: &str, name: &str) -> bool {
    !id.is_empty() && shaped(name) && name.split_once('-').is_some_and(|(of, _)| of == id)
}

/// Keeps a picture, from its file's bytes, for the draft `id` in `folder`
/// (`Draft::folder`); the name its text gives it.
pub fn keep(folder: &Path, id: &str, bytes: &[u8]) -> Result<String, Refused> {
    let picture = pictures::from_bytes(bytes, Place::Text)?;
    let name = format!("{id}-{}", picture.name());
    if !shaped(&name) {
        return Err(Refused::Unread);
    }
    let path = folder.join(&name);
    crate::files::create_dir_all(folder).map_err(|_| Refused::Unread)?;
    crate::filelock::replace(&path, &picture.bytes).map_err(|_| Refused::Unread)?;
    Ok(name)
}

/// The kept picture of this name of the draft `id`; none when it has not
/// reached this device, or is not the one its name says.
pub fn kept(folder: &Path, id: &str, name: &str) -> Option<Picture> {
    if !is_name(id, name) {
        return None;
    }
    Picture::made_here(crate::files::read(folder.join(name)).ok()?, HEAVIEST_IN_TEXT).filter(|picture| name.strip_prefix(id).and_then(|n| n.strip_prefix('-')) == Some(picture.name().as_str()))
}

/// The pictures of the draft `id` removed with it.
pub fn remove_all(folder: &Path, id: &str) {
    for entry in crate::files::read_dir(folder).into_iter().flatten().filter_map(Result::ok) {
        if entry.file_name().to_str().is_some_and(|name| is_name(id, name)) {
            let _ = crate::files::remove_file(entry.path());
        }
    }
}

/// The HTML of the draft `id`'s text as it leaves, and the pictures it names
/// (`cid:`), each once, under a Content-ID made from `seed`.
pub fn carried(id: &str, markdown: &str, seed: &str) -> (String, Vec<(String, Picture)>) {
    carried_from(&crate::compose::Draft::folder(), id, markdown, seed)
}

fn carried_from(folder: &Path, id: &str, markdown: &str, seed: &str) -> (String, Vec<(String, Picture)>) {
    let mut parts: Vec<(String, Picture)> = Vec::new();
    let html = placed(folder, id, &mail_html_of(id, markdown), |picture| {
        if let Some((cid, _)) = parts.iter().find(|(_, held)| *held == picture) {
            return format!("cid:{cid}");
        }
        let cid = format!("text{}.{seed}", parts.len() + 1);
        parts.push((cid.clone(), picture));
        format!("cid:{cid}")
    });
    (html, parts)
}

/// The same as the writing window's Preview draws it: its pictures written in.
pub fn preview(id: &str, markdown: &str) -> String {
    placed(&crate::compose::Draft::folder(), id, &mail_html_of(id, markdown), |picture| picture.data_url())
}

/// Each picture of `html` (`mail_html_of`'s: a kept one's name, or one written
/// in, `data:image/…`) at the address `source` gives it, at the size it is
/// drawn; one that is not here, or cannot be read, is its words.
fn placed(folder: &Path, id: &str, html: &str, mut source: impl FnMut(Picture) -> String) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find("<img ") {
        out.push_str(&rest[..at]);
        let mut quoted = false;
        let end = rest[at..]
            .char_indices()
            .find(|&(_, c)| {
                quoted ^= c == '"';
                c == '>' && !quoted
            })
            .map_or(rest.len(), |(i, _)| at + i + 1);
        let attributes = crate::reading::attributes(&rest[at..end]);
        rest = &rest[end..];
        let value = |name: &str| attributes.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str()).unwrap_or_default();
        let escaped = value("alt").replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
        let src = value("src");
        let picture = kept(folder, id, src).or_else(|| {
            let (_, coded) = src.strip_prefix("data:")?.split_once(";base64,")?;
            pictures::from_bytes(&base64::engine::general_purpose::STANDARD.decode(coded.trim()).ok()?, Place::Text).ok()
        });
        match picture.and_then(|p| Some((p.drawn_at(Place::Text)?, p))) {
            // Its width said both ways: Outlook reads the attribute, a phone's narrow screen the style.
            Some(((width, height), picture)) => out.push_str(&format!("<img src=\"{}\" alt=\"{escaped}\" width=\"{width}\" height=\"{height}\" style=\"max-width:100%;height:auto\">", source(picture))),
            None => out.push_str(&escaped),
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compose::mail_text;
    use crate::signature::Rgba;

    fn drawn(width: u32, height: u32) -> Vec<u8> {
        let mut image = Rgba::blank(width, height);
        for y in 0..height {
            for x in 0..width {
                image.set(x, y, [(x % 251) as u8, (y % 241) as u8, 90, 255]);
            }
        }
        crate::signature::png::encode(&image)
    }

    #[test]
    fn a_picture_of_the_text_leaves_as_a_part_and_as_its_words() {
        let folder = std::env::temp_dir().join(format!("sioul-textpictures-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let name = keep(&folder, "d1", &drawn(1600, 400)).unwrap();
        assert!(is_name("d1", &name) && !is_name("d2", &name) && !is_name("", &name), "{name}");
        let held = std::fs::read(folder.join(&name)).unwrap();
        assert!(held.len() <= HEAVIEST_IN_TEXT);
        assert_eq!(crate::notes::picture_size(&held), Some((1280, 320)), "twice the size it is drawn at");
        // Named twice, one part; its words in the plain version.
        let text = format!("Look:\n\n![The \"door\"]({name}) and ![again]({name})");
        let (html, parts) = carried_from(&folder, "d1", &text, "x@example.org");
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].0, "text1.x@example.org");
        assert!(html.contains("<img src=\"cid:text1.x@example.org\" alt=\"The &quot;door&quot;\" width=\"640\" height=\"160\""), "{html}");
        assert_eq!(html.matches("cid:text1.").count(), 2);
        assert_eq!(mail_text(&text), "Look:\n\nThe \"door\" and again");
        // Another draft's, a path, one not here: words, and never the name.
        for (id, text) in [("d2", text.clone()), ("d1", "![again](../d1-0123456789abcdef.png)".into()), ("d1", "![again](d1-0123456789abcdef.png)".into())] {
            let (html, parts) = carried_from(&folder, id, &text, "x");
            assert!(parts.is_empty() && !html.contains("<img") && html.contains("again") && !html.contains("d1-"), "{html}");
        }
        assert!(!mail_text(&format!("![]({name})")).contains("d1-"));
        // One written in the text goes the same way.
        let written = format!("![dot]({})", Picture::made_here(drawn(8, 8), HEAVIEST_IN_TEXT).unwrap().data_url());
        let (html, parts) = carried_from(&folder, "d1", &written, "x");
        assert!(parts.len() == 1 && html.contains("width=\"8\"") && !html.contains("data:"), "{html}");
        assert_eq!(mail_text(&written), "dot");
        // Gone with its draft, and only its own.
        let other = keep(&folder, "d12", &drawn(8, 8)).unwrap();
        remove_all(&folder, "d1");
        assert!(!folder.join(&name).exists() && folder.join(&other).exists());
        assert!(matches!(keep(&folder, "d1", b"<svg/>"), Err(Refused::OtherKind)));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
