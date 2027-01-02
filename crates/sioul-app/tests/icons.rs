// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Every icon the window names is in Sioul's bundled icon themes, the set for
//! light colours and the set for dark, as Qt itself reads them with no theme
//! of the system's to fall back on; and every icon of the bundle draws
//! something. Windows, macOS and phones have no icon theme: a name the bundle
//! lacks shows nothing there, while a Linux desktop draws it from its own
//! theme and nobody notices. Here it fails, on each system of the CI
//! (.github/workflows/build.yml).
//!
//! The names are read from the window's sources: what the QML gives to
//! `icon.name`, `iconName` and `icon`, and to an `IconImage`'s `name`; the
//! values of the tables and functions named for icons (`kindIcons`,
//! `laneIcon`); and those the Rust code hands the window (the weather's, the
//! mail folders'). A name given any other way is not seen: give it so.
//!
//! And no icon drawn in colours of its own is given where icons are tinted
//! (`tinted_colour_icons`): tinted, it becomes one solid shape. And every
//! symbol the window writes as text (arrows, shapes, dingbats…) is in the
//! bundled font Sioul Symbols (`symbols_lacking`): a system's fonts may lack
//! it (Windows 7, 5 December 2026).
//!
//! And the window's C++ read its text as UTF-8 when it was compiled
//! (`sioul_app::source_text_kept`): the QML's strings, carets among them,
//! reach the window through C++ that qmlcachegen writes in UTF-8, and MSVC
//! read it as Windows-1252 until it was told otherwise ("▸" showed as
//! "â–¸" beside the mail folders, issue #5).
//!
//! Its own `main` (harness = false): Qt wants its application on the
//! program's first thread, and the environment is set before anything reads
//! it. Run it alone: `cargo test --release -p sioul-app --test icons`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn main() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    // No theme of the system's: no platform theme of the desktop's (KDE's
    // would draw any name from Breeze), no system icon theme named, the XDG
    // folders an empty one, Qt drawing offscreen. SIOUL_THEME chooses the
    // colours, and the other XDG folders are that empty one too, so that
    // nothing of yours is read.
    let empty = std::env::temp_dir().join(format!("sioul-icons-test-{}", std::process::id()));
    std::fs::create_dir_all(&empty).expect("an empty folder for the XDG folders");
    // Marked as made for tests: Sioul's folders are
    // read from it, and the guard of the tests' folders stops a test without the
    // mark (CI, 5 December 2026). The mark is no icon, and no theme reads it.
    std::fs::write(empty.join(sioul_core::config::STAND_IN_MARK), "A folder made for Sioul's tests.\n").expect("the stand-in's mark");
    // SAFETY: nothing else runs yet: no thread of this program reads the environment.
    unsafe {
        std::env::set_var("QT_QPA_PLATFORM", "offscreen");
        std::env::remove_var("QT_QPA_PLATFORMTHEME");
        std::env::remove_var("QT_QPA_SYSTEM_ICON_THEME");
        for folder in ["XDG_DATA_HOME", "XDG_DATA_DIRS", "XDG_CONFIG_HOME", "XDG_STATE_HOME", "XDG_CACHE_HOME"] {
            std::env::set_var(folder, &empty);
        }
        std::env::set_var("SIOUL_THEME", "light");
    }
    // Emoji in black and white, as the window starts with Settings ▸ Display's "mono" (lib.rs,
    // `run`): told to Qt before its application is made, which it reads once for the program.
    sioul_app::emoji_before_application(true);
    let application = cxx_qt_lib::QGuiApplication::new();
    assert!(!application.is_null(), "Qt's application, offscreen");
    // Sioul Symbols among the fonts asked for what a text's font lacks, as the window starts
    // (the emoji's font is checked below to come after it); early, so that the warm-up's
    // thread (the image formats) is done long before the program ends.
    sioul_app::warm_up();

    let mut wrong: Vec<String> = Vec::new();
    let used = names_used(crate_dir);
    let names: Vec<String> = used.keys().cloned().collect();
    // Light colours as Sioul starts, then dark, then light again, as the window
    // asks when its colours change: the set in use follows each time.
    for dark in [false, true, false] {
        let set = if dark { "sioul-dark" } else { "sioul" };
        let lacking = sioul_app::icons_lacking(&names, dark);
        let in_use = sioul_app::icon_theme();
        if in_use != set {
            wrong.push(format!("the window's colours {}: the icon theme in use is \"{in_use}\", not \"{set}\"", if dark { "dark" } else { "light" }));
        }
        for name in lacking {
            let at = used.get(&name).map(|places| places.iter().take(3).cloned().collect::<Vec<_>>().join(", ")).unwrap_or_default();
            wrong.push(format!("{set} lacks \"{name}\" (named at {at}): tools/bundle-icons.py copies it from Breeze, if Breeze draws it"));
        }
    }
    // Emoji follow Settings ▸ Display. In black and white the bundled Noto Emoji comes after
    // Sioul Symbols among the fonts asked for what the text's font lacks, and an emoji drawn,
    // in a subject as in any text of the window, has no pixel in colour: sequences, flags,
    // keycaps and a heart with its colour selector too. Qt's emoji fonts must be colour ones,
    // so asking for Noto Emoji as one drew the system's colour font all the same (15ca, a
    // report of 17 December 2026: « En noir et blanc » was not honoured). In colour, the
    // bundled font leaves that list.
    let symbols_first = |families: &[String]| families.first().map(String::as_str) == Some("Sioul Symbols");
    let families = sioul_app::emoji_font(true);
    if !symbols_first(&families) || families.iter().filter(|f| *f == "Noto Emoji").count() != 1 {
        wrong.push(format!("emoji in black and white: the fonts asked for what the text's font lacks are {families:?}, not Sioul Symbols then Noto Emoji (cpp/warmup.cpp, fonts/NotoEmoji-Regular.ttf)"));
    }
    // Read by Qt once, at the first text laid out (`emoji_font` lays one out): taken out of the
    // environment, as the window does so that the programs it starts do not inherit it
    // (review 5, R5-5), black and white holds all the same.
    if std::env::var_os("QT_DISABLE_EMOJI_SEGMENTER").is_none() {
        wrong.push("QT_DISABLE_EMOJI_SEGMENTER not set for black and white (lib.rs `emoji_before_application`): its removal below would test nothing".into());
    }
    sioul_app::forget_own_environment(&["QT_DISABLE_EMOJI_SEGMENTER"]);
    if std::env::var_os("QT_DISABLE_EMOJI_SEGMENTER").is_some() {
        wrong.push("QT_DISABLE_EMOJI_SEGMENTER still in the environment of the programs Sioul starts (lib.rs `forget_own_environment`)".into());
    }
    for text in ["Invitation 🎉 pour samedi", "😀 ❤️ 🇫🇷 1️⃣ 👨‍👩‍👧 👍🏽"] {
        // Something drawn at all, else a saturation of 0 says nothing (review 5, R5-7).
        let ink = sioul_app::text_ink(text);
        if ink <= 0 {
            wrong.push(format!("emoji in black and white: \"{text}\" drew nothing ({ink} pixels not white): no font drew it, and its saturation tests nothing"));
            continue;
        }
        let saturation = sioul_app::text_saturation(text);
        if saturation != 0 {
            wrong.push(format!("emoji in black and white: \"{text}\" is drawn with a pixel in colour (saturation {saturation} of 255); the system's colour emoji font still draws it (cpp/warmup.cpp, lib.rs `emoji_before_application`)"));
        }
    }
    let families = sioul_app::emoji_font(false);
    if !symbols_first(&families) || families.iter().any(|f| f == "Noto Emoji") {
        wrong.push(format!("emoji in colour: the bundled Noto Emoji is still asked for what the text's font lacks: {families:?}"));
    }
    // The two fonts Sioul carries for the whole window (Settings ▸ Display ▸ « Police »): each
    // face's files, in the window's resources, give the family the window then asks for
    // (lib.rs `FACES`); added again, nothing more (the family is known already); the
    // system's adds nothing.
    for (face, family, _) in sioul_app::FACES {
        if !sioul_app::add_face(face, true) {
            wrong.push(format!("the font {face}: its files in fonts/fonts.qrc do not give the family \"{family}\" the window asks for (lib.rs `FACES`, cpp/warmup.cpp `sioul_add_face`)"));
        }
        if !sioul_app::add_face(face, true) {
            wrong.push(format!("the font {face}: added a second time, its family is no longer known"));
        }
    }
    if sioul_app::add_face("system", true) || !sioul_app::face_family("system").is_empty() {
        wrong.push("the system's font: something added, or a family named (lib.rs `add_face`, `face_family`)".into());
    }
    wrong.extend(bundle_draws(crate_dir));
    wrong.extend(tinted_colour_icons(crate_dir));
    wrong.extend(symbols_lacking(crate_dir));
    if !sioul_app::source_text_kept() {
        wrong.push("the window's C++ was compiled with its text read in another code page than UTF-8: a caret \"▸\" written in the QML shows as \"â–¸\" (build.rs: MSVC's /utf-8)".into());
    }
    #[cfg(windows)]
    wrong.extend(redirected_error_output_marked(&empty));
    let _ = std::fs::remove_dir_all(&empty);

    if wrong.is_empty() {
        println!("icons: {} names, each in both bundled sets; every bundled icon draws", names.len());
    } else {
        eprintln!("icons: {} problems\n{}", wrong.len(), wrong.join("\n"));
        std::process::exit(1);
    }
}

/// Every icon name the window uses, with where it is named.
fn names_used(crate_dir: &Path) -> BTreeMap<String, BTreeSet<String>> {
    let mut used: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut files = Vec::new();
    for (folder, extension) in [("qml", "qml"), ("qml-desktop", "qml"), ("src", "js")] {
        files_in(&crate_dir.join(folder), extension, &mut files);
    }
    files.sort();
    for file in &files {
        let text = std::fs::read_to_string(file).expect("a QML or JavaScript file of the window");
        let shown = file.strip_prefix(crate_dir).unwrap_or(file).display().to_string();
        for (line, name) in names_in(&text) {
            used.entry(name).or_default().insert(format!("{shown}:{line}"));
        }
    }
    // The weather's icons, for every code and by day and night (sioul-core, weather.rs).
    for code in 0..=u8::MAX {
        for day in [true, false] {
            used.entry(sioul_core::weather::describe(code, day).1.to_string()).or_default().insert("sioul-core weather::describe".into());
        }
    }
    // The mail folders' (sioul-core, folders.rs).
    use sioul_core::folders::Role;
    for role in [Role::Inbox, Role::Drafts, Role::Sent, Role::Archive, Role::Junk, Role::Trash, Role::All, Role::Forged, Role::Other] {
        // A role added to `Role` stops this from compiling until it is listed above.
        match role {
            Role::Inbox | Role::Drafts | Role::Sent | Role::Archive | Role::Junk | Role::Trash | Role::All | Role::Forged | Role::Other => {}
        }
        used.entry(role.icon().to_string()).or_default().insert("sioul-core Role::icon".into());
    }
    used
}

fn files_in(folder: &Path, extension: &str, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_in(&path, extension, found);
        } else if path.extension().is_some_and(|e| e == extension) {
            found.push(path);
        }
    }
}

/// The icon names a QML or JavaScript file gives, with their line.
fn names_in(text: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    // Inside an `IconImage { … }`, and inside a table or function named for icons: bracket depths.
    let (mut image, mut table) = (0i32, 0i32);
    for (index, raw) in text.lines().enumerate() {
        let line = code_of(raw);
        let mut values: Vec<&str> = Vec::new();
        for key in ["icon.name", "iconName", "icon"] {
            values.extend(after_keys(line, key).into_iter().map(value_of));
        }
        if image > 0 {
            values.extend(after_keys(line, "name").into_iter().map(value_of));
        }
        if image > 0 || opens_icon_image(line) {
            image = (image + depth_change(line)).max(0);
        }
        if table > 0 || names_icons(line) {
            values.push(line);
            table = (table + depth_change(line)).max(0);
        }
        for value in values {
            found.extend(literals_in(value).into_iter().map(|name| (index + 1, name)));
        }
    }
    found
}

/// A line without its comment ("//" outside a string).
fn code_of(line: &str) -> &str {
    let mut quoted = false;
    let bytes = line.as_bytes();
    for i in 0..bytes.len() {
        match bytes[i] {
            b'"' if i == 0 || bytes[i - 1] != b'\\' => quoted = !quoted,
            b'/' if !quoted && bytes.get(i + 1) == Some(&b'/') => return &line[..i],
            _ => {}
        }
    }
    line
}

/// What follows each `key:` of the line (`key` a whole word, the colon after spaces at most).
fn after_keys<'a>(line: &'a str, key: &str) -> Vec<&'a str> {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut found = Vec::new();
    for (at, _) in line.match_indices(key) {
        if line[..at].chars().next_back().is_some_and(word) {
            continue;
        }
        let rest = &line[at + key.len()..];
        if rest.starts_with(|c: char| word(c) || c == '.') {
            continue;
        }
        if let Some(value) = rest.trim_start().strip_prefix(':') {
            found.push(value);
        }
    }
    found
}

/// A property's value or an object's member: up to the first comma or
/// closing bracket that is not inside brackets or a string.
fn value_of(text: &str) -> &str {
    let (mut depth, mut quoted) = (0, false);
    for (i, c) in text.char_indices() {
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => return &text[..i],
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => return &text[..i],
            _ => {}
        }
    }
    text
}

/// The brackets a line opens, less those it closes (outside strings).
fn depth_change(line: &str) -> i32 {
    let (mut change, mut quoted) = (0, false);
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            '(' | '[' | '{' => change += 1,
            ')' | ']' | '}' => change -= 1,
            _ => {}
        }
    }
    change
}

fn opens_icon_image(line: &str) -> bool {
    line.split_once("IconImage").is_some_and(|(before, after)| !before.ends_with(|c: char| c.is_ascii_alphanumeric()) && after.trim_start().starts_with('{'))
}

/// A table or a function named for icons: `property var kindIcons:`, `function laneIcon(`.
fn names_icons(line: &str) -> bool {
    let named = |rest: &str, end: char| rest.split(end).next().is_some_and(|name| {
        let name = name.trim();
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && (name.ends_with("Icon") || name.ends_with("Icons"))
    });
    line.split_once("function ").is_some_and(|(_, rest)| rest.contains('(') && named(rest, '('))
        || line.split_once("property var ").is_some_and(|(_, rest)| rest.contains(':') && named(rest, ':'))
}

/// The strings of `text` shaped as icon names ("mail-reply-sender"), but for
/// an object's keys, what is compared, and what is handed to a call (a
/// message, a prefix): `{ "verified": "security-high" }[level] || "security-medium"`.
fn literals_in(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = text;
    let mut offset = 0;
    while let Some(start) = rest.find('"') {
        let Some(length) = rest[start + 1..].find('"') else { break };
        let (open, close) = (offset + start, offset + start + 1 + length);
        let literal = &text[open + 1..close];
        let before = text[..open].trim_end();
        let after = &text[close + 1..];
        let compared = ["===", "!==", "==", "!="].iter().any(|op| before.ends_with(op) || after.trim_start().starts_with(op));
        let handed = [".startsWith(", ".endsWith(", ".includes(", ".indexOf(", ".text(", ".textWith("].iter().any(|call| before.ends_with(call));
        if shaped(literal) && !after.starts_with(':') && !compared && !handed {
            found.push(literal.to_string());
        }
        offset = close + 1;
        rest = &text[offset..];
    }
    found
}

/// Lower case words joined by hyphens, as freedesktop names icons.
fn shaped(name: &str) -> bool {
    !name.is_empty()
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.split('-').all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
}

/// No icon drawn in colours of its own where icons are tinted: Qt's tint makes
/// such a drawing one solid shape (Supplies' box, a plain square in the menu
/// on Android, 5 December 2026). Tinted: the places' buttons (`RailButton`,
/// their names from PlaceOrder.qml's table), the status line's buttons placed
/// in a page (`LineButton`), and an `IconImage` given a `color`. The colour icons are Theme.qml's `ownColourIcons`, which
/// tools/bundle-icons.py writes.
fn tinted_colour_icons(crate_dir: &Path) -> Vec<String> {
    let qml = crate_dir.join("qml");
    let theme = std::fs::read_to_string(qml.join("Theme.qml")).expect("qml/Theme.qml");
    let colours: BTreeSet<String> = theme.split("ownColourIcons:").nth(1).and_then(|rest| rest.split_once(']')).map(|(list, _)| literals_in(list).into_iter().collect()).unwrap_or_default();
    assert!(colours.contains("package-x-generic"), "Theme.qml's ownColourIcons read: {colours:?}");
    let mut wrong = Vec::new();
    let mut flag = |file: &str, line: usize, name: &str, place: &str| {
        if colours.contains(name) {
            wrong.push(format!("{file}:{line} gives \"{name}\", drawn in its own colours, to {place}, which tints it into one solid shape: give it a line icon"));
        }
    };
    // The menu's places: drawn by RailButton, tinted.
    let order = std::fs::read_to_string(qml.join("PlaceOrder.qml")).expect("qml/PlaceOrder.qml");
    for (index, raw) in order.lines().enumerate() {
        for value in after_keys(code_of(raw), "iconName").into_iter().map(value_of) {
            for name in literals_in(value) {
                flag("qml/PlaceOrder.qml", index + 1, &name, "the menu (RailButton)");
            }
        }
    }
    // Every RailButton, and every IconImage with a colour, by the names written in it.
    let mut files = Vec::new();
    for folder in ["qml", "qml-desktop"] {
        files_in(&crate_dir.join(folder), "qml", &mut files);
    }
    files.sort();
    for file in &files {
        let text = std::fs::read_to_string(file).expect("a QML file of the window");
        let shown = file.strip_prefix(crate_dir).unwrap_or(file).display().to_string();
        let lines: Vec<&str> = text.lines().map(code_of).collect();
        let mut at = 0;
        while at < lines.len() {
            let line = lines[at];
            let rail = line.trim_start().starts_with("RailButton {") || line.contains(": RailButton {");
            // A status line's button placed in a page (LineButton.qml tints its icon with
            // `icon.color`: Supplies' box was a plain square there too, review of 6 December 2026).
            let line_button = line.starts_with(char::is_whitespace) && (line.trim_start().starts_with("LineButton {") || line.contains(": LineButton {"));
            if !(rail || line_button || opens_icon_image(line)) {
                at += 1;
                continue;
            }
            // The block, to its closing bracket.
            let mut depth = depth_change(line);
            let mut end = at + 1;
            while end < lines.len() && depth > 0 {
                depth += depth_change(lines[end]);
                end += 1;
            }
            let block = &lines[at..end];
            let tinted = rail || line_button || block.iter().any(|l| !after_keys(l, "color").is_empty());
            if tinted {
                for (offset, l) in block.iter().enumerate() {
                    for key in ["name", "iconName", "icon.name"] {
                        for value in after_keys(l, key).into_iter().map(value_of) {
                            for name in literals_in(value) {
                                flag(&shown, at + offset + 1, &name, if rail { "a RailButton" } else if line_button { "a LineButton" } else { "an IconImage with a colour" });
                            }
                        }
                    }
                }
            }
            at += 1;
        }
    }
    wrong
}

/// The blocks of symbols Sioul Symbols holds (tools/make-symbols-font.py's `BLOCKS`).
const SYMBOL_BLOCKS: [(u32, u32); 8] = [(0x2190, 0x21FF), (0x2200, 0x22FF), (0x2300, 0x23FF), (0x25A0, 0x25FF), (0x2600, 0x26FF), (0x2700, 0x27BF), (0x2800, 0x28FF), (0x2B00, 0x2BFF)];

/// Every symbol of those blocks that the window writes (its QML, its
/// JavaScript, the Rust and the words of every crate) is drawn by the bundled
/// font (fonts/SioulSymbols.ttf): run tools/make-symbols-font.py after
/// writing a new one. Carets are drawn from icons (Caret.qml) but kept in the
/// font all the same.
fn symbols_lacking(crate_dir: &Path) -> Vec<String> {
    let font = std::fs::read(crate_dir.join("fonts").join("SioulSymbols.ttf")).expect("fonts/SioulSymbols.ttf");
    let drawn = cmap(&font);
    assert!(drawn.contains(&('▸' as u32)), "the font's characters read: {} of them", drawn.len());
    let root = crate_dir.parent().and_then(Path::parent).expect("the repository");
    let mut files = Vec::new();
    files_in(&crate_dir.join("qml"), "qml", &mut files);
    files_in(&crate_dir.join("qml-desktop"), "qml", &mut files);
    files_in(&crate_dir.join("src"), "js", &mut files);
    for krate in ["sioul-core", "sioul-sync", "sioul-app", "sioul-cli", "sioul-learn"] {
        files_in(&root.join("crates").join(krate).join("src"), "rs", &mut files);
        files_in(&root.join("crates").join(krate).join("locales"), "ftl", &mut files);
    }
    files.sort();
    let mut lacking: BTreeMap<char, String> = BTreeMap::new();
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else { continue };
        for (index, line) in text.lines().enumerate() {
            for c in line.chars() {
                let code = c as u32;
                if SYMBOL_BLOCKS.iter().any(|(a, b)| (*a..=*b).contains(&code)) && !drawn.contains(&code) {
                    lacking.entry(c).or_insert_with(|| format!("{}:{}", file.strip_prefix(root).unwrap_or(file).display(), index + 1));
                }
            }
        }
    }
    lacking.into_iter().map(|(c, at)| format!("Sioul Symbols lacks \"{c}\" (U+{:04X}, written at {at}): tools/make-symbols-font.py adds it", c as u32)).collect()
}

/// The characters a TrueType font draws, from its `cmap` (formats 4 and 12).
fn cmap(font: &[u8]) -> BTreeSet<u32> {
    let u16_at = |at: usize| font.get(at..at + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]])) as usize;
    let u32_at = |at: usize| font.get(at..at + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]])) as usize;
    let mut drawn = BTreeSet::new();
    let tables = u16_at(4);
    let Some(cmap) = (0..tables).map(|i| 12 + 16 * i).find(|at| font.get(*at..*at + 4) == Some(b"cmap")).map(|at| u32_at(at + 8)) else { return drawn };
    for i in 0..u16_at(cmap + 2) {
        let sub = cmap + u32_at(cmap + 4 + 8 * i + 4);
        match u16_at(sub) {
            4 => {
                let segments = u16_at(sub + 6) / 2;
                let (ends, starts) = (sub + 14, sub + 16 + 2 * segments);
                let (deltas, offsets) = (starts + 2 * segments, starts + 4 * segments);
                for s in 0..segments {
                    let (start, end) = (u16_at(starts + 2 * s), u16_at(ends + 2 * s));
                    for code in start..=end.min(0xFFFE) {
                        let range = u16_at(offsets + 2 * s);
                        let glyph = if range == 0 {
                            (code + u16_at(deltas + 2 * s)) & 0xFFFF
                        } else {
                            let found = u16_at(offsets + 2 * s + range + 2 * (code - start));
                            if found == 0 { 0 } else { (found + u16_at(deltas + 2 * s)) & 0xFFFF }
                        };
                        if glyph != 0 {
                            drawn.insert(code as u32);
                        }
                    }
                }
            }
            12 => {
                for g in 0..u32_at(sub + 12) {
                    let group = sub + 16 + 12 * g;
                    for code in u32_at(group)..=u32_at(group + 4) {
                        drawn.insert(code as u32);
                    }
                }
            }
            _ => {}
        }
    }
    drawn
}

/// Every icon of the bundle (icons.qrc) is a file of icons/ and draws
/// something, read as the window reads it (Qt's SVG image format); every SVG
/// of icons/ is listed in icons.qrc.
fn bundle_draws(crate_dir: &Path) -> Vec<String> {
    let icons = crate_dir.join("icons");
    let qrc = std::fs::read_to_string(icons.join("icons.qrc")).expect("icons/icons.qrc");
    let listed: BTreeSet<String> = qrc.split("<file>").skip(1).filter_map(|part| part.split_once("</file>").map(|(file, _)| file.to_string())).collect();
    let mut wrong = Vec::new();
    let mut on_disk = Vec::new();
    files_in(&icons, "svg", &mut on_disk);
    for path in on_disk {
        let relative = path.strip_prefix(&icons).unwrap_or(&path).components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
        if !listed.contains(&relative) {
            wrong.push(format!("icons/{relative} is not listed in icons.qrc: tools/bundle-icons.py lists every icon"));
        }
    }
    for file in listed.iter().filter(|file| file.ends_with(".svg")) {
        let Ok(bytes) = std::fs::read(icons.join(file)) else {
            wrong.push(format!("icons.qrc lists icons/{file}, which is not there"));
            continue;
        };
        match cxx_qt_lib::QImage::from_data(&bytes, Some("svg")) {
            None => wrong.push(format!("icons/{file} does not read as an SVG image (is Qt's SVG image plugin there?)")),
            Some(image) => {
                let drawn = (0..image.height()).any(|y| (0..image.width()).any(|x| image.pixel_color(x, y).alpha() > 0));
                if !drawn {
                    wrong.push(format!("icons/{file} draws nothing"));
                }
            }
        }
    }
    wrong
}

/// The error output a terminal sends to a new file begins with UTF-8's mark
/// on Windows (cpp/windowslog.cpp, `sioul_begin_utf8`), so that Notepad and
/// PowerShell 5 read Qt's French "n'est pas installé" as written (issue #5):
/// a new file under "Données" named "été.txt" is marked, and lines after the
/// mark read back as UTF-8; a file that holds lines and a pipe are left as
/// they are.
#[cfg(windows)]
fn redirected_error_output_marked(scratch: &Path) -> Vec<String> {
    use std::io::{Read, Write};
    use std::os::windows::io::AsRawHandle;
    let mut wrong = Vec::new();
    let folder = scratch.join("Données");
    std::fs::create_dir_all(&folder).expect("a folder for the error output");
    let path = folder.join("été.txt");
    let line = "le module \"Qt.labs.platform\" n'est pas installé; .[Gmail].Messages envoyés\n";
    let mut out = std::fs::File::create(&path).expect("a new file");
    if !sioul_app::begin_utf8(out.as_raw_handle()) {
        wrong.push(format!("{}: a new file for the error output is not marked as UTF-8", path.display()));
    }
    out.write_all(line.as_bytes()).expect("a line written");
    drop(out);
    let bytes = std::fs::read(&path).expect("the file read back");
    if bytes != [&[0xEF, 0xBB, 0xBF][..], line.as_bytes()].concat() {
        wrong.push(format!("{}: {:?}, not UTF-8's mark then the line", path.display(), String::from_utf8_lossy(&bytes)));
    }
    let again = std::fs::OpenOptions::new().append(true).open(&path).expect("the file opened again");
    if sioul_app::begin_utf8(again.as_raw_handle()) {
        wrong.push("a file that holds lines (2>>) was marked again".into());
    }
    drop(again);
    if std::fs::read(&path).ok() != Some(bytes) {
        wrong.push("a file that holds lines (2>>) was changed".into());
    }
    let (mut reader, writer) = std::io::pipe().expect("a pipe");
    if sioul_app::begin_utf8(writer.as_raw_handle()) {
        wrong.push("a pipe was marked as UTF-8".into());
    }
    drop(writer);
    let mut read = Vec::new();
    let _ = reader.read_to_end(&mut read);
    if !read.is_empty() {
        wrong.push(format!("a pipe got {read:?}"));
    }
    wrong
}
