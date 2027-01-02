// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

use super::pictures::{Refused, from_bytes};
use super::*;
use crate::compose;
use crate::config::Security;
use crate::i18n::Translator;
use crate::signature::{Rgba, png};
use mail_parser::{MessageParser, MimeHeaders, PartType};

const AT: i64 = 1_790_000_000;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sioul-mailsign-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// A picture of noise, which compresses badly, `alpha` everywhere.
fn noise(width: u32, height: u32, alpha: u8) -> Rgba {
    let mut image = Rgba::blank(width, height);
    let mut state = 0x9E37_79B9u32;
    for p in image.pixels.chunks_exact_mut(4) {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        p.copy_from_slice(&[state as u8, (state >> 8) as u8, (state >> 16) as u8, alpha]);
    }
    image
}

fn plain(width: u32, height: u32, pixel: [u8; 4]) -> Rgba {
    let mut image = Rgba::blank(width, height);
    image.pixels.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&pixel));
    image
}

/// A JPEG of these pixels with an EXIF block: its orientation, and a made-up place that must not leave.
fn camera(image: &Rgba, turned: u16) -> Vec<u8> {
    let rgb: Vec<u8> = image.pixels.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut bytes = Vec::new();
    let mut encoder = jpeg_encoder::Encoder::new(&mut bytes, 95);
    encoder.set_sampling_factor(jpeg_encoder::SamplingFactor::F_1_1);
    encoder.encode(&rgb, image.width as u16, image.height as u16, jpeg_encoder::ColorType::Rgb).unwrap();
    let mut exif = b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01".to_vec();
    exif.extend_from_slice(&turned.to_be_bytes());
    exif.extend_from_slice(b"\0\0\0\0\0\0SIOUL-SECRET 45.1N 30.2W");
    let mut out = bytes[..2].to_vec();
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&(exif.len() as u16 + 2).to_be_bytes());
    out.extend_from_slice(&exif);
    out.extend_from_slice(&bytes[2..]);
    out
}

/// A picture another reader decoded as stored (a photo of a signature, read by Qt) is set upright
/// from the orientation its file says; none said, or no picture, is upright already.
#[test]
fn a_photo_s_orientation_is_read_without_its_pixels() {
    let mut stored = plain(16, 8, [255, 255, 255, 255]);
    stored.set(0, 0, [0, 0, 0, 255]);
    for turned in 1..=8u16 {
        assert_eq!(pictures::orientation_of(&camera(&stored, turned)), turned as u8);
    }
    let up = pictures::upright(stored.clone(), pictures::orientation_of(&camera(&stored, 6)));
    assert_eq!((up.width, up.height, up.at(7, 0)), (8, 16, [0, 0, 0, 255]), "a phone held upright: its stored left top is the right top");
    assert_eq!(pictures::orientation_of(&crate::signature::png::encode(&stored)), 1);
    assert_eq!(pictures::orientation_of(b"no picture"), 1);
}

fn holds(bytes: &[u8], words: &str) -> bool {
    bytes.windows(words.len()).any(|w| w == words.as_bytes())
}

/// The picture's pixels, a JPEG's read back through a PNG's door.
fn pixels(picture: &Picture) -> Rgba {
    if picture.extension == "png" {
        return png::decode(&picture.bytes).unwrap();
    }
    let mut decoder = zune_jpeg::JpegDecoder::new(zune_jpeg::zune_core::bytestream::ZCursor::new(&picture.bytes[..]));
    let data = decoder.decode().unwrap();
    let info = decoder.info().unwrap();
    let mut image = Rgba::blank(u32::from(info.width), u32::from(info.height));
    for (out, p) in image.pixels.chunks_exact_mut(4).zip(data.chunks_exact(3)) {
        out.copy_from_slice(&[p[0], p[1], p[2], 255]);
    }
    image
}

/// A photo of a camera: small, light, turned the way its EXIF says, and
/// nothing left of its EXIF.
#[test]
fn a_photo_leaves_its_place_and_its_camera_behind() {
    // 600 × 300, its left half red, its right half blue; turned a quarter to the right when shown (6).
    let mut wide = plain(600, 300, [220, 20, 20, 255]);
    for y in 0..300 {
        for x in 300..600 {
            wide.set(x, y, [20, 20, 220, 255]);
        }
    }
    let raw = camera(&wide, 6);
    assert!(holds(&raw, "SIOUL-SECRET"));
    let made = from_bytes(&raw, Place::Photo).unwrap();
    assert_eq!(made.extension, "jpg");
    assert!(made.bytes.len() <= HEAVIEST && !holds(&made.bytes, "SIOUL-SECRET") && !holds(&made.bytes, "Exif"));
    let shown = pixels(&made);
    assert_eq!((shown.width, shown.height), (96, 192));
    let (top, bottom) = (shown.at(48, 20), shown.at(48, 170));
    assert!(top[0] > 180 && top[2] < 80 && bottom[2] > 180 && bottom[0] < 80, "{top:?} {bottom:?}");
    assert_eq!(made.drawn_at(Place::Photo), Some((48, 96)));
}

/// Each picture weighs what a message may carry, whatever it was: noise,
/// opaque or transparent; and one that is transparent stays so while it can.
#[test]
fn a_picture_is_light_and_keeps_its_transparency() {
    for place in [Place::Photo, Place::Logo] {
        for alpha in [255, 120] {
            let made = from_bytes(&png::encode(&noise(900, 700, alpha)), place).unwrap();
            assert!(made.bytes.len() <= HEAVIEST, "{place:?} {alpha}: {}", made.bytes.len());
        }
    }
    let logo = from_bytes(&png::encode(&plain(800, 200, [10, 120, 60, 128])), Place::Logo).unwrap();
    assert_eq!(logo.extension, "png");
    let shown = pixels(&logo);
    assert_eq!((shown.width, shown.height), (400, 100));
    assert_eq!(shown.at(10, 10)[3], 128);
    // Twice the size it is drawn at.
    assert_eq!(logo.drawn_at(Place::Logo), Some((200, 50)));
    // A small one is never enlarged.
    let small = from_bytes(&png::encode(&plain(40, 30, [0, 0, 0, 255])), Place::Logo).unwrap();
    assert_eq!(small.drawn_at(Place::Logo), Some((40, 30)));
}

/// A GIF's first frame is taken; a drawing, a document, a damaged picture
/// and a file too large are refused, each with its own words.
#[test]
fn what_is_taken_and_what_is_refused() {
    let mut still = Vec::new();
    {
        let mut encoder = gif::Encoder::new(&mut still, 4, 4, &[255, 0, 0, 0, 0, 255]).unwrap();
        for index in [0u8, 1] {
            encoder.write_frame(&gif::Frame { width: 4, height: 4, buffer: vec![index; 16].into(), ..gif::Frame::default() }).unwrap();
        }
    }
    assert_eq!(pixels(&from_bytes(&still, Place::Logo).unwrap()).at(1, 1), [255, 0, 0, 255]);
    assert_eq!(from_bytes(b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>", Place::Logo), Err(Refused::OtherKind));
    assert_eq!(from_bytes(b"%PDF-1.7\n", Place::Logo), Err(Refused::OtherKind));
    let whole = png::encode(&noise(50, 50, 255));
    assert_eq!(from_bytes(&whole[..whole.len() / 2], Place::Logo), Err(Refused::Unread));
    assert_eq!(from_bytes(&vec![0; (20 << 20) + 1], Place::Logo), Err(Refused::TooLarge));
    // A few bytes that claim a huge picture: refused before anything is decoded.
    let mut huge = png::encode(&plain(1, 1, [0, 0, 0, 255]));
    huge[16..24].copy_from_slice(&[0, 0, 0xFF, 0xFF, 0, 0, 0xFF, 0xFF]);
    assert_eq!(from_bytes(&huge, Place::Logo), Err(Refused::TooLarge));
    let tr = Translator::new("en");
    for refused in [Refused::TooLarge, Refused::OtherKind, Refused::Unread] {
        assert_ne!(tr.text(refused.message(), None), refused.message());
    }
}

#[test]
fn a_kept_picture_is_named_by_its_content_and_goes_with_its_last_account() {
    let folder = scratch("kept");
    let picture = from_bytes(&png::encode(&plain(60, 60, [1, 2, 3, 255])), Place::Photo).unwrap();
    let name = keep(&folder, &picture).unwrap();
    assert!(is_name(&name), "{name}");
    assert_eq!(keep(&folder, &picture).unwrap(), name, "kept once");
    assert_eq!(kept(&folder, &name), Some(picture.clone()));
    assert_eq!(Picture::from_data_url(&picture.data_url()), Some(picture));
    for odd in ["../config.toml", "0123456789abcdef.svg", "0123456789ABCDEF.png", "", "/etc/passwd"] {
        assert!(!is_name(odd) && kept(&folder, odd).is_none(), "{odd}");
    }
    // A file that is not the picture its name says is none.
    std::fs::write(folder.join("0123456789abcdef.png"), b"\x89PNG\r\n\x1a\n").unwrap();
    assert_eq!(kept(&folder, "0123456789abcdef.png"), None);
    // Named by an account, it stays; by none, it goes thirty days after this device found so.
    let unnamed = folder.join("unnamed.json");
    let mut other = account();
    other.signature_logo = Some(name.clone());
    let named = [account(), other];
    let there = || folder.join(&name).exists();
    let day = 24 * 3600;
    let look = |accounts: &[Account], days: std::ops::RangeInclusive<i64>| days.for_each(|at| tidy(&folder, &unnamed, accounts, at * day).unwrap());
    look(&[account()], 100..=129);
    assert!(there(), "an Undo or another device may name it again");
    look(&named, 130..=130);
    look(&[account()], 131..=160);
    assert!(there(), "named meanwhile: counted anew");
    // Away since: its settings are old, and the picture may be named again elsewhere.
    look(&[account()], 190..=190);
    look(&[account()], 190..=219);
    assert!(there(), "a device back after days counts anew");
    look(&[account()], 220..=220);
    assert!(!there());
    let _ = std::fs::remove_dir_all(&folder);
}

/// A signature typed in a text is known with its links or by its words alone, on lines of its own.
#[test]
fn a_text_signed_already_is_known() {
    let mut own = account();
    own.signature = Some("Jane".into());
    own.signature_links = vec!["Site <https://example.org>".into()];
    for signed in ["Hello.\n\n-- \nJane\n", "Kind regards,\nJane", "Hello.\n\n-- \nJane\nSite <https://example.org>", "Jane"] {
        assert!(closes(signed, &own), "{signed:?}");
    }
    for unsigned in ["", "Hello, this is Jane", "Jane here.\nBye"] {
        assert!(!closes(unsigned, &own), "{unsigned:?}");
    }
    assert_eq!(typed_in("Hello.\n\n-- \nJane", &own), "Jane", "as the text holds it");
    assert_eq!(typed_in("Hello.", &own), "Jane\nSite <https://example.org>");
    (own.signature, own.signature_links) = (None, Vec::new());
    assert!(!closes("", &own) && typed_in("", &own).is_empty());
}

/// A message Sioul writes carries the whole signature once: below its text, without the words the
/// text closes with when they are not all of it; none when the text says it all.
#[test]
fn a_message_written_for_you_is_signed_once() {
    let mut own = account();
    (own.signature, own.signature_links) = (Some("Jane Doe".into()), Vec::new());
    let signed = |own: &Account, kind: DraftKind, body: &str| {
        let mut made = Draft { body: body.into(), signature_below: false, ..draft(kind) };
        sign_below(&mut made, Some(own));
        (made.signature_below, made.body)
    };
    let closed = "Kind regards,\nJane Doe";
    assert_eq!(signed(&own, DraftKind::New, "Hello."), (true, "Hello.".into()));
    assert_eq!(signed(&own, DraftKind::New, closed), (false, closed.into()), "the words are all of it");
    own.signature_links = vec!["Site <https://example.org>".into()];
    assert_eq!(signed(&own, DraftKind::New, closed), (true, "Kind regards,".into()), "its link goes too");
    assert_eq!(signed(&own, DraftKind::New, "Cordialement\nJane Doe"), (true, "Cordialement".into()), "without a comma");
    assert_eq!(signed(&own, DraftKind::New, "Hello.\n \nJane Doe"), (true, "Hello.".into()), "a line that looks empty");
    assert_eq!(signed(&own, DraftKind::New, "Hello.\n\n-- \nJane Doe\n"), (true, "Hello.".into()));
    let list = "Present:\nPaul Roe\nJane Doe";
    assert_eq!(signed(&own, DraftKind::New, list), (true, list.into()), "the last name of a list");
    let whole = "Hello.\n\n-- \nJane Doe\nSite <https://example.org>";
    assert_eq!(signed(&own, DraftKind::New, whole), (false, whole.into()));
    own.signature_logo = Some("0123456789abcdef.png".into());
    assert_eq!(signed(&own, DraftKind::New, whole), (true, "Hello.".into()), "its logo goes too");
    assert_eq!(signed(&own, DraftKind::Reply, whole), (false, whole.into()), "no picture goes with a reply");
    assert_eq!(signed(&own, DraftKind::New, "Jane Doe"), (true, String::new()));
}

/// Every draft the window and the command line begin says where its signature goes.
#[test]
fn every_draft_begun_says_its_signature() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let (mut waiting, mut read, mut silent) = (vec![crates.join("sioul-app/src"), crates.join("sioul-cli/src")], 0, Vec::new());
    while let Some(path) = waiting.pop() {
        if path.is_dir() {
            waiting.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()).filter(|p| !p.file_name().unwrap().to_string_lossy().trim_end_matches(".rs").ends_with("tests")));
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let code = text.split("#[cfg(test)]\nmod tests {").next().unwrap();
        for (at, _) in code.match_indices("Draft::new(") {
            let function = &code[at..at + code[at..].find("\n}\n").unwrap_or(code.len() - at)];
            // A new name alone, for a draft begun elsewhere.
            if function.lines().next().unwrap().ends_with(".id;") {
                continue;
            }
            read += 1;
            if !function.contains("sign_below(") && !function.contains(".signature_below = ") {
                silent.push(format!("{}: {}", path.display(), function.lines().next().unwrap()));
            }
        }
    }
    assert!(read >= 11, "{read} read");
    assert!(silent.is_empty(), "`mailsign::sign_below` before it is saved:\n{}", silent.join("\n"));
}

/// What was erased to transparent in a picture's file leaves as nothing, its colours with it.
#[test]
fn erased_pixels_keep_no_colour() {
    let mut picture = plain(8, 8, [200, 10, 10, 255]);
    picture.pixels[..32].copy_from_slice(&[200, 10, 10, 0].repeat(8));
    for place in [Place::Logo, Place::Photo, Place::Text] {
        let made = from_bytes(&png::encode(&picture), place).unwrap();
        let read = png::decode(&made.bytes).unwrap();
        assert!(read.pixels[..32].iter().all(|v| *v == 0), "{:?}", &read.pixels[..32]);
        assert_eq!(read.pixels[32..36], [200, 10, 10, 255]);
    }
}

/// A photo of many pixels, averaged by blocks as it is read, keeps its colours where they are.
#[test]
fn a_large_photo_keeps_its_colours() {
    let (width, height) = (2100u16, 1300u16);
    let mut pixels = Vec::with_capacity(usize::from(width) * usize::from(height) * 3);
    for _ in 0..height {
        for x in 0..width {
            pixels.extend(if x < width / 2 { [220, 20, 20] } else { [20, 20, 220] });
        }
    }
    let mut bytes = Vec::new();
    jpeg_encoder::Encoder::new(&mut bytes, 90).encode(&pixels, width, height, jpeg_encoder::ColorType::Rgb).unwrap();
    let made = from_bytes(&bytes, Place::Logo).unwrap();
    let (w, h) = made.drawn_at(Place::Logo).unwrap();
    assert!(h == 72 && (115..=118).contains(&w), "{w} x {h}");
    let mut decoder = zune_jpeg::JpegDecoder::new(zune_jpeg::zune_core::bytestream::ZCursor::new(&made.bytes));
    let read = decoder.decode().unwrap();
    let wide = usize::from(decoder.info().unwrap().width);
    let at = |x: usize| { let i = (20 * wide + x) * 3; [read[i], read[i + 1], read[i + 2]] };
    assert!(at(10)[0] > 180 && at(10)[2] < 70 && at(wide - 10)[2] > 180 && at(wide - 10)[0] < 70, "{:?} {:?}", at(10), at(wide - 10));
}

#[test]
fn an_address_typed_is_completed_or_refused() {
    for (typed, meant) in [
        ("example.org", "https://example.org"),
        (" https://example.org/a?b=1 ", "https://example.org/a?b=1"),
        ("example.org:8443/x", "https://example.org:8443/x"),
        ("jane@example.org", "mailto:jane@example.org"),
        ("mailto:jane@example.org", "mailto:jane@example.org"),
        ("+33 1 99 00 12 34", "tel:+33199001234"),
        ("tel:+33199001234", "tel:+33199001234"),
    ] {
        assert_eq!(address_of(typed).as_deref(), Some(meant), "{typed}");
    }
    for never in ["", "javascript:alert(1)", "file:///home/jane/a.png", "C:\\photo.png", "c:/photo.png", "/home/jane", "~/photo.png", "data:text/html,x", "ftp://example.org", "https://", "two words", "https://a.example/\"onclick=", "localhost"] {
        assert_eq!(address_of(never), None, "{never}");
    }
    // The label: the one given, else the brand's, else the host.
    assert_eq!(Link::of("  My   site ", "example.org").unwrap().written(), "My site <https://example.org>");
    assert_eq!(Link::of("", "https://www.instagram.com/jane").unwrap().label, "Instagram");
    assert_eq!(Link::of("", "https://www.atelier-lumiere.example/").unwrap().label, "atelier-lumiere.example");
    assert_eq!(Link::of("", "jane@example.org").unwrap().label, "jane@example.org");
    // As the settings hold it, read back the same; a label cannot forge an address.
    let link = Link::of("a <https://evil.example> b", "example.org").unwrap();
    assert_eq!(Link::read(&link.written()), Some(link));
    assert_eq!(Link::read("https://example.org").unwrap().label, "example.org");
}

fn account() -> Account {
    let mut account = Account::imap("home", "me@example.net", "imap.example.net", 993, Security::Tls, None);
    account.signature = Some("Jeanne Martin\nPhotographe".into());
    account.signature_links = vec!["Site <https://atelier-lumiere.example>".into(), "Instagram <https://www.instagram.com/atelier.lumiere>".into(), "Bad <javascript:alert(1)>".into()];
    account
}

fn block() -> Block {
    let mut block = Block::from_folder(&account(), Path::new("/nowhere"));
    block.photo = Some(from_bytes(&camera(&plain(300, 300, [200, 180, 40, 255]), 1), Place::Photo).unwrap());
    block.logo = Some(from_bytes(&png::encode(&plain(400, 100, [10, 120, 60, 128])), Place::Logo).unwrap());
    block
}

fn draft(kind: DraftKind) -> Draft {
    Draft { to: vec!["jane@example.org".into()], subject: "Bonjour".into(), body: "Voici les photos : à bientôt.".into(), kind, signature_below: true, ..Draft::new("home") }
}

/// The types of a message's parts, as a tree: "a(b,c)".
fn tree(message: &mail_parser::Message<'_>, part: u32) -> String {
    let part = message.part(part).unwrap();
    let kind = part.content_type().map(|c| format!("{}/{}", c.ctype(), c.subtype().unwrap_or(""))).unwrap_or_default();
    match &part.body {
        PartType::Multipart(inside) => format!("{kind}({})", inside.iter().map(|p| tree(message, *p)).collect::<Vec<_>>().join(",")),
        _ => kind,
    }
}

/// Every line of a message is plain seven-bit ASCII within 78 characters,
/// so that no server on the way writes it again under its DKIM signature.
fn travels(raw: &[u8]) {
    assert!(raw.is_ascii());
    for line in raw.split(|b| *b == b'\n') {
        assert!(line.len() <= 79, "{}", String::from_utf8_lossy(line));
    }
}

/// A new message: the words and the links in both versions, the pictures
/// parts of it named once each, under names that say nothing; and read back
/// by Sioul, two pictures drawn and no attachment listed.
#[test]
fn a_message_carries_its_signature() {
    let tr = Translator::new("fr");
    let out = compose::build(&draft(DraftKind::New), ("Jeanne", "me@example.net"), &tr, AT, Some(&block())).unwrap();
    travels(&out.raw);
    let message = MessageParser::default().parse(&out.raw).unwrap();
    assert_eq!(tree(&message, 0), "multipart/alternative(text/plain,multipart/related(text/html,image/jpeg,image/png))");
    let text = message.body_text(0).unwrap().replace("\r\n", "\n");
    assert_eq!(text.trim_end(), "Voici les photos : à bientôt.\n\n-- \nJeanne Martin\nPhotographe\nSite <https://atelier-lumiere.example>\nInstagram <https://www.instagram.com/atelier.lumiere>");
    let html = message.body_html(0).unwrap().to_string();
    assert!(html.contains("Jeanne Martin<br />") && html.contains("<a href=\"https://atelier-lumiere.example\">Site</a> · <a href=\"https://www.instagram.com/atelier.lumiere\">Instagram</a>"), "{html}");
    assert!(!html.contains("--") && !html.contains("javascript"), "{html}");
    let images: Vec<_> = message.parts.iter().filter(|p| p.content_type().is_some_and(|c| c.ctype() == "image")).collect();
    let names: Vec<_> = images.iter().map(|p| p.attachment_name().unwrap().to_string()).collect();
    assert_eq!(names, ["image-1.jpg", "image-2.png"]);
    for image in &images {
        assert_eq!(html.matches(&format!("src=\"cid:{}\"", image.content_id().unwrap())).count(), 1, "{html}");
        assert!(image.content_disposition().unwrap().is_inline());
    }
    assert_eq!(html.matches("<img ").count(), 2);
    let read = crate::reading::read_bytes_with(&out.raw, Some(std::collections::HashMap::new())).unwrap();
    assert!(read.attachments.is_empty(), "{:?}", read.attachments);
    assert_eq!(read.html.unwrap().main.matches("data:image/").count(), 2);
    // Each message's pictures have names of their own.
    let again = compose::build(&draft(DraftKind::New), ("Jeanne", "me@example.net"), &tr, AT, Some(&block())).unwrap();
    let id = |raw: &[u8]| MessageParser::default().parse(raw).unwrap().parts.iter().find_map(|p| p.content_id().map(str::to_string)).unwrap();
    assert_ne!(id(&out.raw), id(&again.raw));
}

/// With an attachment, an invitation, and in the copy on the server.
#[test]
fn the_parts_stand_in_their_order() {
    let tr = Translator::new("en");
    let folder = scratch("attached");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("plan.txt"), "the plan").unwrap();
    let carrying = Draft { attachments: vec![folder.join("plan.txt")], ..draft(DraftKind::New) };
    let shape = |raw: &[u8]| tree(&MessageParser::default().parse(raw).unwrap(), 0);
    let from = ("Jeanne", "me@example.net");
    let out = compose::build(&carrying, from, &tr, AT, Some(&block())).unwrap();
    assert_eq!(shape(&out.raw), "multipart/mixed(multipart/alternative(text/plain,multipart/related(text/html,image/jpeg,image/png)),text/plain)");
    let copy = compose::server_copy(&carrying, from, AT, "1", "copy@example.net", false, true, &[], Some(&block())).unwrap().unwrap();
    assert_eq!(shape(&copy), shape(&out.raw), "the server's copy, as it would leave");
    // An invitation says the words and the links, never the pictures.
    let invitation = Draft { calendar: Some("BEGIN:VCALENDAR\nMETHOD:REQUEST\nEND:VCALENDAR\n".into()), ..draft(DraftKind::New) };
    let out = compose::build(&invitation, from, &tr, AT, Some(&block())).unwrap();
    let message = MessageParser::default().parse(&out.raw).unwrap();
    assert!(!tree(&message, 0).contains("image") && message.body_text(0).unwrap().contains("Instagram <"), "{}", tree(&message, 0));
    let sent_by_itself = Draft { outbox: true, ..draft(DraftKind::New) };
    assert!(!block().pictured(&sent_by_itself));
    let _ = std::fs::remove_dir_all(&folder);
}

/// A reply says the words and the links, its pictures only when the account
/// says so, above the message it answers; a draft without the key, or whose
/// address has no signature, says nothing more than its text.
#[test]
fn a_reply_keeps_the_pictures_out() {
    let tr = Translator::new("en");
    let from = ("Jeanne", "me@example.net");
    let original = b"From: Jane <jane@example.org>\r\nSubject: Hi\r\nMessage-ID: <a@example.org>\r\nContent-Type: text/plain\r\n\r\nThe question.\r\n";
    let built = |draft: &Draft, block: &Block| compose::build_with(draft, from, &tr, AT, None, None, Some(original), Some(block)).unwrap().raw;
    let raw = built(&draft(DraftKind::Reply), &block());
    let message = MessageParser::default().parse(&raw).unwrap();
    assert_eq!(tree(&message, 0), "multipart/alternative(text/plain,text/html)");
    for version in [message.body_text(0).unwrap(), message.body_html(0).unwrap()] {
        let place = |words: &str| version.find(words).unwrap_or_else(|| panic!("{words}: {version}"));
        assert!(place("Voici") < place("Jeanne Martin") && place("Jeanne Martin") < place("The question."), "{version}");
    }
    assert!(!message.body_html(0).unwrap().contains("<img"));
    let with = Block { in_replies: true, ..block() };
    assert!(tree(&MessageParser::default().parse(&built(&draft(DraftKind::ReplyAll), &with)).unwrap(), 0).contains("image/png"));
    let without = Draft { signature_below: false, ..draft(DraftKind::New) };
    for (draft, block) in [(&without, block()), (&draft(DraftKind::New), Block::default())] {
        let raw = compose::build(draft, from, &tr, AT, Some(&block)).unwrap().raw;
        let message = MessageParser::default().parse(&raw).unwrap();
        assert_eq!(message.body_text(0).unwrap().trim_end(), "Voici les photos : à bientôt.");
        assert!(!message.body_html(0).unwrap().contains("Jeanne"));
    }
}

/// A forward carries the signature's pictures beside the original's own.
#[test]
fn a_forward_carries_both_messages_pictures() {
    let tr = Translator::new("en");
    let from = ("Jeanne", "me@example.net");
    let first = compose::build(&draft(DraftKind::New), from, &tr, AT, Some(&block())).unwrap().raw;
    let out = compose::build_with(&draft(DraftKind::Forward), from, &tr, AT, None, None, Some(&first), Some(&block())).unwrap().raw;
    let message = MessageParser::default().parse(&out).unwrap();
    assert_eq!(tree(&message, 0), "multipart/alternative(text/plain,multipart/related(text/html,image/jpeg,image/png,image/jpeg,image/png))");
    let ids: std::collections::BTreeSet<_> = message.parts.iter().filter_map(|p| p.content_id()).collect();
    assert_eq!(ids.len(), 4);
}

/// Signed or encrypted, the pictures are inside what is protected.
#[test]
fn a_protected_message_protects_its_pictures() {
    use sequoia_openpgp::cert::prelude::*;
    let tr = Translator::new("en");
    let me = CertBuilder::general_purpose(Some("Me <me@example.net>")).set_cipher_suite(CipherSuite::Cv25519).generate().unwrap().0;
    let mut signer = crate::pgp::here_signer(&me, "").unwrap();
    let from = ("Me", "me@example.net");
    let signed = compose::build_with(&draft(DraftKind::New), from, &tr, AT, Some(&mut compose::Protection { sign: Some(&mut signer), encrypt_to: vec![], bcc: vec![], smime: None }), None, None, Some(&block())).unwrap().raw;
    travels(&signed);
    assert!(tree(&MessageParser::default().parse(&signed).unwrap(), 0).starts_with("multipart/signed(multipart/alternative(text/plain,multipart/related("));
    let sealed = compose::build_with(&draft(DraftKind::New), from, &tr, AT, Some(&mut compose::Protection { sign: Some(&mut signer), encrypt_to: vec![&me], bcc: vec![], smime: None }), None, None, Some(&block())).unwrap().raw;
    let outside = String::from_utf8_lossy(&sealed).to_string();
    assert!(outside.contains("multipart/encrypted") && !outside.contains("image/") && !outside.contains("instagram"), "{outside}");
    let keys = crate::pgp::Keys { own: vec![me.clone()], ..crate::pgp::Keys::default() };
    let sessions = crate::pgp::SessionKeys::new();
    let (opened, _) = crate::pgp::open(&sealed, &keys, &crate::pgp::Unlock::new(&|_| None, &sessions)).unwrap();
    assert!(String::from_utf8_lossy(&opened.unwrap()).contains("image-2.png"));
}

/// A picture the settings name and this device has not: the message is
/// built without it, and the block says so for the writing window.
#[test]
fn a_picture_not_arrived_is_left_out_and_said() {
    let mut named = account();
    named.signature_photo = Some("0123456789abcdef.jpg".into());
    let waiting = Block::from_folder(&named, &scratch("missing"));
    assert!(waiting.missing && waiting.photo.is_none() && !waiting.is_empty());
    let out = compose::build(&draft(DraftKind::New), ("Me", "me@example.net"), &Translator::new("en"), AT, Some(&waiting)).unwrap();
    assert!(!String::from_utf8_lossy(&out.raw).contains("image"));
    assert!(!Block::from_folder(&account(), &scratch("missing")).missing);
}

/// The preview draws the same block, its pictures written in; typed in the
/// text, the block is its words and its links.
#[test]
fn the_preview_and_the_text_say_the_same() {
    let block = block();
    let shown = block.preview(true);
    assert_eq!(shown.matches("src=\"data:image/").count(), 2);
    assert!(shown.contains("Photographe") && shown.contains(">Instagram</a>"));
    assert!(!block.preview(false).contains("<img"));
    assert_eq!(block.typed(), "Jeanne Martin\nPhotographe\nSite <https://atelier-lumiere.example>\nInstagram <https://www.instagram.com/atelier.lumiere>");
    assert_eq!(Block::default().preview(true), "");
}
