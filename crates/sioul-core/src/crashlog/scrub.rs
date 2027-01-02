// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What a line of the crash log keeps (docs/crash-log.md, "What it never
//! holds"): a Qt message or a panic's words, cleared of what could be the
//! person's before it reaches the disk. Folders become their place in Sioul
//! (`<data>/notes/…`), addresses `<address>`, links their scheme alone, quoted
//! words `…`, long numbers `<number>`, the account's name `<user>`. What is
//! left is the shape of the error: Sioul's own resources (`qrc:/…`), its
//! source files and lines, the words of Qt and of Rust.
//!
//! Standard library alone, so that the panic hook and Qt's handler can call
//! it at any moment.

use std::path::Path;

/// The longest line kept, in characters; longer ones end with "…".
pub const LINE_MOST: usize = 300;

/// The words of Rust's own panics kept inside backquotes: code, never data.
const RUST_WORDS: [&str; 12] = [
    "Option::unwrap()",
    "Option::expect()",
    "Result::unwrap()",
    "Result::expect()",
    "Result::unwrap_err()",
    "Result::expect_err()",
    "None",
    "Err",
    "Ok",
    "Some",
    "RefCell",
    "Mutex",
];

/// Folders of the system whose paths are kept whole: programs and libraries, never the person's.
const SYSTEM: [&str; 16] = [
    "/usr/", "/lib/", "/lib64/", "/opt/", "/app/", "/proc/", "/sys/", "/dev/", "/rustc/", "/system/", "/apex/", "/nix/", "/snap/", "/Applications/", "/System/", "/Library/",
];

/// The placeholders it writes: an account named so is never looked for.
const PLACEHOLDERS: [&str; 9] = ["config", "data", "state", "cache", "user", "address", "number", "crates", "link"];

/// Clears a line of what could be the person's.
#[derive(Clone, Debug, Default)]
pub struct Scrubber {
    /// Sioul's folders and the home, each with the name shown for it, the longest first.
    places: Vec<(String, &'static str)>,
    /// The account's name, when it is long enough to look for, in lower case.
    user: Option<String>,
}

impl Scrubber {
    /// `places`: Sioul's folders and the home, each with its name (`<data>`,
    /// `~`); `user`: the account's name. Both as this system writes them.
    pub fn new(places: &[(&Path, &'static str)], user: Option<&str>) -> Scrubber {
        let mut kept: Vec<(String, &'static str)> = Vec::new();
        for (path, name) in places {
            let text = path.to_string_lossy().trim_end_matches(['/', '\\']).to_string();
            if text.len() < 2 {
                continue;
            }
            // Windows writes a folder with either slash.
            let other = if text.contains('\\') { text.replace('\\', "/") } else { text.replace('/', "\\") };
            for variant in [text, other] {
                if !kept.iter().any(|(p, _)| *p == variant) {
                    kept.push((variant, name));
                }
            }
        }
        kept.sort_by_key(|(p, _)| std::cmp::Reverse(p.len()));
        let user = user.map(str::trim).filter(|u| u.chars().count() >= 3 && !PLACEHOLDERS.contains(&u.to_lowercase().as_str())).map(str::to_lowercase);
        Scrubber { places: kept, user }
    }

    /// `text` as the log may hold it: one line, cleared, at most `LINE_MOST` characters.
    pub fn line(&self, text: &str) -> String {
        let flat: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        let placed = addresses(&self.places(&flat));
        let named = self.user(&placed);
        let quoted = quotes(&named);
        let words: Vec<String> = quoted.split(' ').map(word).collect();
        cut(&numbers(&words.join(" ")), LINE_MOST)
    }

    /// `line`, what follows a folder's path gone too, to the next word that ends with ":": a file's
    /// name may hold spaces.
    pub fn line_unplaced(&self, text: &str) -> String {
        let flat: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        let quoted = quotes(&self.user(&addresses(&self.places(&flat))));
        cut(&numbers(&whole_paths(&quoted)), LINE_MOST)
    }

    /// `text` as the system's own log may hold it (`logline`): cleared as
    /// `line` clears it, and what follows a folder's path gone too, to the
    /// next ": " (a file's name may hold spaces). Never cut; the measures
    /// (`sioul-perf`) keep their numbers.
    pub fn log_line(&self, text: &str) -> String {
        let flat: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        let quoted = quotes(&self.user(&addresses(&self.places(&flat))));
        let words = whole_paths(&quoted);
        if text.starts_with("sioul-perf") { words } else { numbers(&words) }
    }

    /// A file's path by its place alone, whatever its name holds.
    pub fn place(&self, path: &str) -> String {
        cleared(&self.places(path)).unwrap_or_else(|| "a file".to_string())
    }

    fn places(&self, text: &str) -> String {
        let mut text = text.to_string();
        for (prefix, name) in &self.places {
            if text.contains(prefix.as_str()) {
                text = text.replace(prefix.as_str(), name);
            }
        }
        text
    }

    fn user(&self, text: &str) -> String {
        let Some(user) = &self.user else { return text.to_string() };
        if !user.is_ascii() {
            return text.replace(user.as_str(), "<user>");
        }
        // ASCII: found whatever its case, the text's bytes kept elsewhere.
        let lower = text.to_ascii_lowercase();
        let mut out = String::with_capacity(text.len());
        let mut at = 0;
        while let Some(found) = lower[at..].find(user.as_str()) {
            out.push_str(&text[at..at + found]);
            out.push_str("<user>");
            at += found + user.len();
        }
        out.push_str(&text[at..]);
        out
    }
}

/// What lies between quotes, of any kind, made "…": a message's subject, a
/// name, a file's name. Rust's own words inside backquotes are kept. A
/// single quote counts only outside a word (Sioul's, can't).
fn quotes(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let closing = match c {
            '"' => Some('"'),
            '`' => Some('`'),
            '«' => Some('»'),
            '“' => Some('”'),
            '‘' => Some('’'),
            '\'' if i == 0 || !chars[i - 1].is_alphanumeric() => Some('\''),
            _ => None,
        };
        let end = closing.and_then(|close| {
            (i + 1..chars.len()).find(|&j| chars[j] == close && (close != '\'' || j + 1 == chars.len() || !chars[j + 1].is_alphanumeric()))
        });
        match (closing, end) {
            (Some(close), Some(end)) => {
                let inside: String = chars[i + 1..end].iter().collect();
                out.push(c);
                if c == '`' && RUST_WORDS.contains(&inside.as_str()) {
                    out.push_str(&inside);
                } else if !inside.is_empty() {
                    out.push('…');
                }
                out.push(close);
                i = end + 1;
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// One word, between spaces: a link, a folder cleared.
fn word(word: &str) -> String {
    if word.is_empty() {
        return String::new();
    }
    paths(&links(word))
}

/// Each word cleared (`word`), and the words after a folder's path taken for
/// the rest of its name, to the last of its line that ends with ":" (a name
/// may hold such a word: "Divorce: convention.pdf: Permission denied"), and
/// to a file's name after it ("Divorce: convention.pdf", no message following).
/// A name without an extension (a folder's, a note's) tells no end: all that
/// follows its colon goes, but the system's own number of the error.
fn whole_paths(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let words: Vec<&str> = text.split(' ').collect();
    let mut at = 0;
    while at < words.len() {
        let w = words[at];
        at += 1;
        let kept = word(w);
        // A link holds no space, but a file's as Qt writes it.
        let hidden = kept != w && !kept.contains("crates/") && !kept.contains("<crates>") && (links(w) == w || w.contains("file:"));
        out.push(kept);
        let line = if w.contains('\n') { 0 } else { words[at..].iter().take_while(|w| !w.contains('\n')).count() };
        if !hidden {
            continue;
        }
        let rest = &words[at..at + line];
        let colon = rest.iter().rposition(|rest| rest.ends_with(':')).map_or(0, |last| last + 1);
        if colon == 0 && !w.ends_with(':') {
            at += line;
            continue;
        }
        // The colon may be the name's own, with no message after it: a file's name further on goes too.
        let after = &rest[colon..];
        let ends = if colon == 0 { w.rsplit(['/', '\\']).next().unwrap_or_default() } else { rest[colon - 1] };
        at += colon
            + match after.iter().rposition(|rest| names_a_file(rest)) {
                Some(last) => last + 1,
                None if names_a_file(ends) => 0,
                None => after.iter().rposition(|rest| *rest == "(os").unwrap_or(after.len()),
            };
        let named = out.last_mut().expect("just pushed");
        if !named.ends_with(':') {
            named.push(':');
        }
    }
    out.join(" ")
}

/// Whether a word ends as a file's name does ("Dupont.pdf"); a path that is cleared on its own, or
/// a place in Sioul's source, does not count.
fn names_a_file(word: &str) -> bool {
    let word = word.trim_end_matches(|c: char| !c.is_alphanumeric());
    if word.contains("crates/") || word.contains("<crates>") || word.contains("://") || word.starts_with(['/', '~', '<']) {
        return false;
    }
    word.rsplit_once('.').is_some_and(|(name, ending)| !name.is_empty() && (1..=8).contains(&ending.chars().count()) && ending.chars().all(char::is_alphanumeric) && ending.chars().any(char::is_alphabetic))
}

/// Each mail address made `<address>`; an `@` that begins none, `(at)`.
fn addresses(text: &str) -> String {
    let mut text = text.to_string();
    while let Some(at) = text.find('@') {
        let local = |c: char| c.is_alphanumeric() || "._%+-".contains(c);
        let domain = |c: char| c.is_alphanumeric() || ".-".contains(c);
        let start = text[..at].char_indices().rev().take_while(|(_, c)| local(*c)).last().map_or(at, |(i, _)| i);
        let end = text[at + 1..].char_indices().take_while(|(_, c)| domain(*c)).last().map_or(at + 1, |(i, c)| at + 1 + i + c.len_utf8());
        let host = text[at + 1..end].trim_end_matches('.');
        if start == at || !host.contains('.') {
            // Not an address (`@` alone, a handle): the sign hidden, so that the loop ends.
            text.replace_range(at..at + 1, "(at)");
            continue;
        }
        text.replace_range(start..end, "<address>");
    }
    text
}

/// A link made its scheme alone (`https:…`), but Sioul's own resources
/// (`qrc:/…`), which say where in the window it was.
fn links(word: &str) -> String {
    for scheme in ["mailto:", "tel:", "sms:", "data:", "geo:"] {
        if let Some(at) = word.find(scheme) {
            return format!("{}{scheme}…", &word[..at]);
        }
    }
    let Some(at) = word.find("://") else { return word.to_string() };
    let start = word[..at].char_indices().rev().take_while(|(_, c)| c.is_ascii_alphanumeric() || "+.-".contains(*c)).last().map_or(at, |(i, _)| i);
    let scheme = &word[start..at];
    if scheme.is_empty() || scheme == "qrc" {
        return word.to_string();
    }
    format!("{}{scheme}:…", &word[..start])
}

/// A folder's path cleared: Sioul's places keep their next folder
/// (`<data>/notes/…`), the system's are kept whole, a crate's source keeps
/// its name (`<crates>/tokio-1.48.0/src/lib.rs:12:5`), any other keeps its
/// first folder. The signs around it stay.
fn paths(word: &str) -> String {
    let lead = word.char_indices().find(|&(i, c)| !"([{\"'".contains(c) && !(c == '<' && !is_place(&word[i..]))).map_or(word.len(), |(i, _)| i);
    let (before, rest) = word.split_at(lead);
    let tail = rest.len() - rest.trim_end_matches(|c: char| ":,;)]}\"'>".contains(c)).len();
    let (path, after) = rest.split_at(rest.len() - tail);
    match cleared(path) {
        Some(path) => format!("{before}{path}{after}"),
        None => word.to_string(),
    }
}

/// A path as the log keeps it; None when it is no folder's path.
fn cleared(path: &str) -> Option<String> {
    let separator = |c: char| c == '/' || c == '\\';
    for marker in [".cargo/registry/src/", ".cargo\\registry\\src\\"] {
        if let Some(at) = path.find(marker) {
            // After the index's own folder (index.crates.io-…): the crate and its file.
            let rest = &path[at + marker.len()..];
            return Some(format!("<crates>/{}", rest.split_once(separator).map_or("", |(_, r)| r)));
        }
    }
    for marker in ["/crates/sioul-", "\\crates\\sioul-"] {
        if let Some(at) = path.find(marker) {
            // Sioul's own source where it was built (a backtrace's places): from its crate on.
            return Some(path[at + 1..].replace('\\', "/"));
        }
    }
    if is_place(path) {
        // `<data>/notes/…`: the place and its next folder.
        let mut parts = path.splitn(3, separator);
        let place = parts.next().unwrap_or_default();
        return Some(match (parts.next(), parts.next()) {
            (Some(next), Some(_)) => format!("{place}/{next}/…"),
            (Some(next), None) => format!("{place}/{next}"),
            _ => path.to_string(),
        });
    }
    if let Some(rest) = path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\")) {
        // A hidden folder of the home (.local, .config) is the system's; any other is said only as "~/…".
        let first = rest.split(separator).next().unwrap_or_default();
        return Some(if first.starts_with('.') && rest.len() > first.len() { format!("~/{first}/…") } else { "~/…".to_string() });
    }
    if SYSTEM.iter().any(|s| path.starts_with(s)) || path.starts_with("qrc:") {
        return None;
    }
    let bytes = path.as_bytes();
    if bytes.len() > 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && separator(char::from(bytes[2])) {
        let lower = path.to_ascii_lowercase();
        // Program Files and Windows (a space ends a word: "Program" is all a word holds).
        if lower[3..].starts_with("program") || lower[3..].starts_with("windows") {
            return None;
        }
        let rest = &path[3..];
        let first = rest.split(separator).next().unwrap_or_default();
        return Some(if rest.len() > first.len() { format!("{}{first}\\…", &path[..3]) } else { format!("{}…", &path[..3]) });
    }
    if path.starts_with("\\\\") {
        return Some("\\\\…".to_string());
    }
    let rest = path.strip_prefix('/')?;
    let first = rest.split(separator).next().unwrap_or_default();
    (rest.len() > first.len()).then(|| format!("/{first}/…"))
}

/// Whether a path begins with one of Sioul's places (`<data>`, `~` is the home's).
fn is_place(path: &str) -> bool {
    ["<config>", "<data>", "<state>", "<cache>"].iter().any(|p| path.starts_with(p) && path[p.len()..].chars().next().is_none_or(|c| c == '/' || c == '\\'))
}

/// Runs of six digits or more, spaces, dots and dashes between them allowed
/// (a phone number, an account's, a date), made `<number>`; a hexadecimal
/// address (`0x7ffd…`) is kept.
fn numbers(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let hex = i + 1 < chars.len() && chars[i] == '0' && (chars[i + 1] == 'x' || chars[i + 1] == 'X');
        if hex {
            let end = (i + 2..chars.len()).find(|&j| !chars[j].is_ascii_hexdigit()).unwrap_or(chars.len());
            out.extend(&chars[i..end]);
            i = end;
            continue;
        }
        if !chars[i].is_ascii_digit() {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        // Glued to a word (FR76, Qt6): its own digits alone; else spaces, dots and dashes between digits go on.
        let glued = i > 0 && chars[i - 1].is_alphabetic();
        let mut end = i;
        let mut digits = 0;
        while end < chars.len() {
            if chars[end].is_ascii_digit() {
                digits += 1;
                end += 1;
            } else if !glued && " .-".contains(chars[end]) && end + 1 < chars.len() && chars[end + 1].is_ascii_digit() {
                end += 1;
            } else {
                break;
            }
        }
        // A size keeps its digits: "1234567 bytes".
        let size = chars[end..].iter().take(5).collect::<String>() == " byte";
        if digits >= 6 && !size {
            // A sign before it goes with it.
            if out.ends_with('+') {
                out.pop();
            }
            out.push_str("<number>");
        } else {
            out.extend(&chars[i..end]);
        }
        i = end;
    }
    out
}

/// At most `most` characters, the cut said with "…".
pub fn cut(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scrubber() -> Scrubber {
        Scrubber::new(
            &[
                (Path::new("/home/jeanne/.local/share/sioul"), "<data>"),
                (Path::new("/home/jeanne/.local/state/sioul"), "<state>"),
                (Path::new("/home/jeanne/.config/sioul"), "<config>"),
                (Path::new("/home/jeanne/.cache/sioul"), "<cache>"),
                (Path::new("/home/jeanne"), "~"),
            ],
            Some("jeanne"),
        )
    }

    #[test]
    fn what_is_quoted_goes_and_rust_s_own_words_stay() {
        let s = scrubber();
        assert_eq!(s.line("called `Option::unwrap()` on a `None` value"), "called `Option::unwrap()` on a `None` value");
        assert_eq!(s.line("no draft for \"Lettre à Maître Dupont\""), "no draft for \"…\"");
        assert_eq!(s.line("byte index 3 is not a char boundary; it is inside 'é' (bytes 2..4) of `Rappel Dupont`"), "byte index 3 is not a char boundary; it is inside '…' (bytes 2..4) of `…`");
        assert_eq!(s.line("Sioul's page can't open « Impôts 2026 »"), "Sioul's page can't open «…»");
        assert_eq!(s.line("TypeError: Cannot read property 'subject' of undefined"), "TypeError: Cannot read property '…' of undefined");
    }

    #[test]
    fn folders_keep_their_place_in_sioul_and_nothing_below() {
        let s = scrubber();
        assert_eq!(s.line("cannot open /home/jeanne/.local/share/sioul/notes/Admin/Loyer.md: denied"), "cannot open <data>/notes/…: denied");
        assert_eq!(s.line("read /home/jeanne/Documents/Factures/edf.pdf"), "read ~/…");
        assert_eq!(s.line("lib at /home/jeanne/.local/lib/x.so"), "lib at ~/.local/…");
        assert_eq!(s.line("Qt at /usr/lib64/qt6/qml/QtQuick/Controls/Button.qml:12"), "Qt at /usr/lib64/qt6/qml/QtQuick/Controls/Button.qml:12");
        assert_eq!(s.line("qrc:/qt/qml/com/aurelienpierre/sioul/qml/MailPage.qml:120: TypeError"), "qrc:/qt/qml/com/aurelienpierre/sioul/qml/MailPage.qml:120: TypeError");
        assert_eq!(s.line("at /home/runner/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/tokio-1.48.0/src/lib.rs:12:5"), "at <crates>/tokio-1.48.0/src/lib.rs:12:5");
        assert_eq!(s.line("at crates/sioul-app/src/mail.rs:120:5"), "at crates/sioul-app/src/mail.rs:120:5");
        assert_eq!(s.line("at /home/runner/work/sioul/sioul/crates/sioul-app/src/mail.rs:120:5"), "at crates/sioul-app/src/mail.rs:120:5");
        assert_eq!(s.line("at D:\\a\\sioul\\sioul\\crates\\sioul-app\\src\\mail.rs:120:5"), "at crates/sioul-app/src/mail.rs:120:5");
        assert_eq!(s.line("opened /media/disk/Photos/a.jpg"), "opened /media/…");
        assert_eq!(s.line("opened C:\\Users\\Jeanne\\Desktop\\a.txt"), "opened C:\\Users\\…");
        assert_eq!(s.line("from C:\\Program Files\\Sioul\\Qt6Quick.dll"), "from C:\\Program Files\\Sioul\\Qt6Quick.dll");
    }

    #[test]
    fn addresses_links_numbers_and_the_account_s_name_go() {
        let s = scrubber();
        assert_eq!(s.line("refused <jeanne.dupont@example.org>, try again"), "refused <<address>>, try again");
        assert_eq!(s.line("QML Image: Cannot open: file:///home/jeanne/.cache/sioul/favicons/banque.example.png"), "QML Image: Cannot open: file:…");
        assert_eq!(s.line("GET https://mail.example.org/inbox?id=4 failed"), "GET https:… failed");
        assert_eq!(s.line("call tel:+33612345678 or 06 12 34 56 78"), "call tel:… or <number>");
        assert_eq!(s.line("IBAN FR76 3000 6000 0112 3456 7890 189"), "IBAN FR76 <number>");
        assert_eq!(s.line("at 0x00007ff6a1b2c3d4 in Qt6Quick.dll, version 6.11.2, line 1203"), "at 0x00007ff6a1b2c3d4 in Qt6Quick.dll, version 6.11.2, line 1203");
        assert_eq!(s.line("the folder of JEANNE is gone"), "the folder of <user> is gone");
        assert_eq!(s.line("@ alone and a @handle"), "(at) alone and a (at)handle");
    }

    #[test]
    fn the_system_s_log_gets_no_file_s_name_and_keeps_the_measures() {
        let s = scrubber();
        assert_eq!(s.log_line("sioul: /home/jeanne/Documents/Mes impôts 2026/avis.pdf: denied"), "sioul: ~/…: denied");
        assert_eq!(s.log_line("a memo stays (/home/jeanne/.local/share/sioul/notes/Mon amie Zoé.ogg)"), "a memo stays (<data>/notes/…");
        assert_eq!(s.log_line("kept in /home/jeanne/.local/state/sioul/hosts.toml: full"), "kept in <state>/hosts.toml: full");
        assert_eq!(s.log_line("Cannot open: file:///home/jeanne/Images/Ma fille.jpg"), "Cannot open: file:…");
        assert_eq!(s.log_line("GET https://dav.example.org/cal/ failed"), "GET https:… failed");
        assert_eq!(s.log_line("an account: Server(\"450 jeanne.dupont@example.org greylisted\")"), "an account: Server(\"…\")");
        assert_eq!(s.log_line("sioul-perf: step net: all 2513408/120345 in 3016 ms"), "sioul-perf: step net: all 2513408/120345 in 3016 ms");
        assert_eq!(s.log_line("3 fetched (2513408 bytes), call 0612345678"), "3 fetched (2513408 bytes), call <number>");
        // What is cleared once stays as it is, and nothing after it goes.
        let place = s.place("/home/jeanne/.local/share/sioul/calendars/Garde des enfants/a b.ics");
        assert_eq!(place, "<data>/calendars/…");
        assert_eq!(s.log_line(&format!("waiting for {place} for 12 s")), "waiting for <data>/calendars/… for 12 s");
        assert_eq!(s.place("/home/jeanne/Mes papiers/edf.pdf"), "~/…");
        assert_eq!(s.place("edf.pdf"), "a file");
    }

    #[test]
    fn a_name_that_holds_a_colon_is_gone_whole() {
        let s = scrubber();
        for (said, kept) in [
            ("not read: /home/a/Papers/Divorce: convention Exemple.pdf", "not read: /home/…:"),
            ("not read: /home/a/Papers/Accord: Divorce: convention Exemple.pdf", "not read: /home/…:"),
            ("not read: /home/a/Papers/Accord de Divorce: convention Exemple.pdf", "not read: /home/…:"),
            ("not read: /home/jeanne/Divorce: convention Exemple.pdf (os error 2)", "not read: ~/…: (os error 2)"),
            ("not read: /home/a/Papers/Divorce: convention Exemple.pdf: Permission denied", "not read: /home/…: Permission denied"),
            // No extension: nothing says where the name ends.
            ("not read: /home/a/Papers/Divorce: convention Exemple (os error 2)", "not read: /home/…: (os error 2)"),
            ("not read: /home/a/Papers/Accord de Divorce: convention Exemple", "not read: /home/…:"),
            ("not read: /home/a/Papers/Divorce: Permission denied (os error 13)", "not read: /home/…: (os error 13)"),
            ("not read: /home/a/Papers/a.pdf: Permission denied (os error 13)", "not read: /home/…: Permission denied (os error 13)"),
            ("not read: /home/a/a.pdf: panicked at crates/sioul-core/src/files.rs", "not read: /home/…: panicked at crates/sioul-core/src/files.rs"),
        ] {
            assert_eq!(s.log_line(said), kept, "{said}");
            assert_eq!(s.line_unplaced(said), kept, "{said}");
        }
    }

    #[test]
    fn a_line_is_one_line_and_bounded() {
        let s = scrubber();
        assert_eq!(s.line("one\ntwo\tthree"), "one two three");
        let long = "é".repeat(LINE_MOST + 10);
        let kept = s.line(&long);
        assert_eq!(kept.chars().count(), LINE_MOST + 1);
        assert!(kept.ends_with('…'));
    }

    #[test]
    fn an_account_named_like_a_placeholder_is_not_looked_for() {
        let s = Scrubber::new(&[(Path::new("/home/data"), "~")], Some("data"));
        assert_eq!(s.line("at /home/data/.local/share/sioul/notes/a.md"), "at ~/.local/…");
        assert!(s.user.is_none());
    }
}
