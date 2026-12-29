// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Two ways out without Sioul's window (docs/formats.md, "Ways out"; the
//! guide's "Your admin stays usable without Sioul"):
//!
//! - `sioul texts export --to DIR`: the texts' archive, sealed at rest
//!   (sioul-sync's `textseal`), written as SMS Backup & Restore writes its
//!   backups (`texts.xml`: `<smses>`, an `<sms>` or an `<mms>` per text, each
//!   with the columns its phone gave), the media of multimedia messages
//!   beside it in `media/` (or inside the XML with `--inline-media`, as that
//!   app restores them);
//! - `sioul share export --to DIR`: the sharing folder opened with its
//!   passphrase, written plain (sioul-sync's `share::export`); the clients'
//!   files only with `--clients`, as `sioul store export`.
//!
//! Both read through the sealed store's door, so a sealed profile is read as
//! a plain one, and write only under the folder named, which must be empty
//! and outside Sioul's folders and the sharing folder: nothing goes where a
//! sync app carries it unless that is the place you named.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::Session;
use base64::Engine;
use clap::Subcommand;
use serde_json::Value;
use sioul_core::texts::{self, Part, Text};
use std::path::{Path, PathBuf};

#[derive(Subcommand)]
pub(crate) enum TextsCommand {
    /// Every text kept from your phones written as SMS Backup & Restore's XML, in a folder of your own.
    Export {
        /// An empty folder of your own, outside Sioul's folders and the sharing folder.
        #[arg(long)]
        to: PathBuf,
        /// The pictures and other media inside the XML (base64), as SMS Backup & Restore restores them, rather than beside it.
        #[arg(long)]
        inline_media: bool,
    },
}

#[derive(Subcommand)]
pub(crate) enum ShareCommand {
    /// The sharing folder opened with its passphrase (asked) and written plain, in a folder of your own.
    Export {
        /// An empty folder of your own, outside Sioul's folders and the sharing folder.
        #[arg(long)]
        to: PathBuf,
        /// The sharing folder; by default the one this device shares through.
        #[arg(long)]
        from: Option<PathBuf>,
        /// The clients' files too (their names may be the clients').
        #[arg(long)]
        clients: bool,
    },
    /// The format this device writes each shared part in, past format 2 (`settings 3` once the
    /// settings travel topic by topic, `settings 4` once they travel rotation by rotation): a
    /// build put back here must read it, or that part stops
    /// travelling until it is updated again. One line per part: its name and its format.
    /// With `--devices`, also what each other device of the sharing says it writes, from its
    /// sealed entry (the key from the keyring): `device <kind> <id> <part> <format>`, so that an
    /// install on the phone refuses a package that cannot read what the phone writes.
    /// First, `config <n>`: the settings file's own format (`config::FORMAT`, the line `format`
    /// of `config.toml`, which travels with the settings): a build whose own is lower must not be
    /// put back (from 6, an app's area may say « Ménage », which a build of 5 refuses to read).
    Formats {
        #[arg(long)]
        devices: bool,
    },
    /// On a copy of a profile alone: adds to each log of lines a second copy of its last line, and compares.
    TryLogs {
        /// The profile this opens is a copy: it is written to.
        #[arg(long)]
        this_is_a_copy: bool,
    },
    /// Counts of what a run wrote in a copy of the sharing folder, by store: no name, no content.
    Count {
        /// The folder as it was before the run.
        #[arg(long)]
        before: PathBuf,
        /// The folder after it.
        #[arg(long)]
        after: PathBuf,
    },
}

pub(crate) fn texts(s: &Session, command: TextsCommand) -> Result<(), String> {
    match command {
        TextsCommand::Export { to, inline_media } => texts_export(s, &to, inline_media),
    }
}

pub(crate) fn share(s: &Session, command: ShareCommand) -> Result<(), String> {
    match command {
        ShareCommand::Export { to, from, clients } => share_export(s, &to, from, clients),
        ShareCommand::TryLogs { this_is_a_copy } => {
            if !this_is_a_copy {
                return Err("This writes in the profile: on a copy alone, with --this-is-a-copy.".into());
            }
            let (state, data) = (sioul_core::config::state_dir(), sioul_core::config::data_dir());
            let folders = [
                ("rules' acts", state.join("rules/acts")),
                ("notices", state.join("notices")),
                ("calls", state.join("calls/log")),
                ("calls seen", state.join("calls/seen")),
                ("phone's messages", state.join("phone-messages/log")),
                ("phone's messages seen", state.join("phone-messages/seen")),
                ("texts", data.join("texts/log")),
            ];
            let (lines, good) = sioul_core::calls::try_logs(&folders);
            for line in lines {
                println!("{line}");
            }
            println!("{}", if good { "every log kept whole" } else { "STOP: a log was not kept whole" });
            Ok(())
        }
        ShareCommand::Count { before, after } => {
            let stores = sioul_sync::share::stores_of(&s.config, &sioul_sync::share::Roots::here(), &|_| true);
            for line in sioul_sync::share::count_words(&before, &after, &sharing_key(s)?, &stores) {
                println!("{line}");
            }
            Ok(())
        }
        ShareCommand::Formats { devices } => {
            let state = sioul_core::config::state_dir();
            let here = sioul_sync::share::Here::load(&state);
            if let Some(format) = sioul_core::config::format_at(&sioul_core::config::default_path()) {
                println!("config {format}");
            }
            for (part, format) in sioul_sync::share::written_part_formats(&state.join("share").join("memory.json"), &here.id) {
                println!("{part} {format}");
            }
            if devices {
                let folder = here.folder_path().ok_or_else(|| "This device shares through no folder.".to_string())?;
                let key = sharing_key(s)?;
                for line in device_format_lines(&sioul_sync::devices::all(&folder, &key).0, &here.id) {
                    println!("{line}");
                }
            }
            Ok(())
        }
    }
}

/// What each other device's sealed entry says it writes each shared part in
/// (`devices::Entry::part_formats`), one line each: `device <kind> <id>
/// <part> <format>`; a device that says none (an older Sioul) writes format 2
/// at most and has no line. This device's own are its memory's, said apart.
fn device_format_lines(entries: &[sioul_sync::devices::Entry], here: &str) -> Vec<String> {
    let word = |text: &str| -> String { let w: String = text.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect(); if w.is_empty() { "unknown".into() } else { w } };
    entries.iter().filter(|e| e.id != here).flat_map(|e| e.part_formats.iter().map(move |(part, format)| format!("device {} {} {} {format}", word(&e.kind), word(&e.id), word(part)))).collect()
}

/// The sharing folder this device shares through, if any.
fn sharing_folder() -> Option<PathBuf> {
    sioul_sync::share::Here::load(&sioul_core::config::state_dir()).folder_path()
}

/// `to` checked: outside Sioul's folders and the sharing folder (`also`),
/// and empty or not there yet; made.
fn place(s: &Session, to: &Path, also: Option<&Path>) -> Result<(), String> {
    let folders = sioul_core::sealed::Folders::of_profile();
    let absolute = std::path::absolute(to).unwrap_or_else(|_| to.to_path_buf());
    let inside = |f: &Path| absolute.starts_with(f) || f.starts_with(&absolute);
    if [&folders.config, &folders.data, &folders.state, &folders.cache].into_iter().any(|f| inside(f)) {
        return Err(s.say("store-unseal-inside", &[]));
    }
    if also.into_iter().chain(sharing_folder().as_deref()).any(inside) {
        return Err(s.say("ways-out-in-sharing", &[]));
    }
    if crate::files::read_dir(to).is_ok_and(|mut d| d.next().is_some()) {
        return Err(s.say("store-unseal-not-empty", &[("folder", to.display().to_string())]));
    }
    crate::files::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))
}

/// The sharing key from the keyring, as the texts' archive is sealed with a key made from it.
fn sharing_key(s: &Session) -> Result<[u8; 32], String> {
    let unhex = |text: &str| -> Option<[u8; 32]> {
        let bytes: Option<Vec<u8>> = (0..text.len()).step_by(2).map(|i| text.get(i..i + 2).and_then(|b| u8::from_str_radix(b, 16).ok())).collect();
        <[u8; 32]>::try_from(bytes?).ok()
    };
    sioul_sync::secret::named(sioul_sync::share::KEY_NAME).map_err(|_| s.say("texts-export-keyring", &[]))?.and_then(|key| unhex(&key)).ok_or_else(|| s.say("texts-export-no-key", &[]))
}

fn texts_export(s: &Session, to: &Path, inline_media: bool) -> Result<(), String> {
    place(s, to, None)?;
    let seal = sioul_sync::textseal::TextSeal::new(&sharing_key(s)?);
    let root = texts::folder();
    let all = texts::one_each(texts::read_logs(&root, &seal), sioul_core::reach::region(&s.config));
    let media = |hash: &str| -> Option<Vec<u8>> {
        let name: String = hash.chars().filter(char::is_ascii_hexdigit).collect();
        if name.is_empty() {
            return None;
        }
        crate::files::read(root.join(texts::MEDIA).join(name)).ok().and_then(|sealed| seal.open_bytes(&sealed))
    };
    let written = write_xml(&all, to, inline_media, &media).map_err(|e| format!("{}: {e}", to.display()))?;
    eprintln!("{}", s.say("texts-exported", &[("count", all.len().to_string()), ("media", written.media.to_string()), ("folder", to.display().to_string())]));
    if written.media_missing > 0 {
        eprintln!("{}", s.say("texts-export-media-missing", &[("count", written.media_missing.to_string())]));
    }
    Ok(())
}

fn share_export(s: &Session, to: &Path, from: Option<PathBuf>, clients: bool) -> Result<(), String> {
    let folder = from.or_else(sharing_folder).ok_or_else(|| s.say("share-export-no-folder", &[]))?;
    place(s, to, Some(&folder))?;
    let passphrase = zeroize::Zeroizing::new(rpassword::prompt_password(s.say("share-export-passphrase", &[])).map_err(|e| e.to_string())?);
    let key = sioul_sync::share::export::key_of(&folder, &passphrase).map_err(|refused| match refused {
        sioul_sync::share::Refused::WrongPassphrase => s.say("share-export-wrong", &[]),
        sioul_sync::share::Refused::Other(why) => why,
    })?;
    let done = sioul_sync::share::export::export_plain(&folder, &key, to, clients)?;
    eprintln!("{}", s.say("share-exported", &[("devices", done.devices.to_string()), ("records", done.records.to_string()), ("files", done.files.to_string()), ("folder", to.display().to_string())]));
    if done.clients_left > 0 {
        eprintln!("{}", s.say("share-export-clients-left", &[("count", done.clients_left.to_string())]));
    }
    if done.unread + done.files_missing > 0 {
        eprintln!("{}", s.say("share-export-unread", &[("count", (done.unread + done.files_missing).to_string())]));
    }
    Ok(())
}

/// What `write_xml` wrote.
#[derive(Debug, Default, PartialEq, Eq)]
struct Written {
    media: usize,
    media_missing: usize,
}

/// `texts` as SMS Backup & Restore's XML, `to/texts.xml`; their media in
/// `to/media/` (`media` opens a part's content by its hash), or inline.
fn write_xml(all: &[Text], to: &Path, inline: bool, media: &dyn Fn(&str) -> Option<Vec<u8>>) -> std::io::Result<Written> {
    let mut written = Written::default();
    let mut xml = String::from("<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>\n");
    xml.push_str(&format!("<smses count=\"{}\">\n", all.len()));
    for text in all {
        let mms = text.id.starts_with("mms-") || !text.parts.is_empty();
        if !mms {
            xml.push_str("  <sms");
            for (name, value) in sms_attributes(text) {
                attribute(&mut xml, &name, &value);
            }
            xml.push_str(" />\n");
            continue;
        }
        xml.push_str("  <mms");
        for (name, value) in mms_attributes(text) {
            attribute(&mut xml, &name, &value);
        }
        xml.push_str(">\n    <parts>\n");
        for part in &text.parts {
            xml.push_str("      <part");
            for (name, value) in part_attributes(part) {
                attribute(&mut xml, &name, &value);
            }
            if !part.hash.is_empty() && part.text.is_empty() {
                match media(&part.hash) {
                    Some(bytes) if inline => {
                        attribute(&mut xml, "data", &base64::engine::general_purpose::STANDARD.encode(&bytes));
                        written.media += 1;
                    }
                    Some(bytes) => {
                        let file = media_name(part);
                        let dir = to.join("media");
                        crate::files::create_dir_all(&dir)?;
                        crate::files::write(dir.join(&file), &bytes)?;
                        attribute(&mut xml, "src", &format!("media/{file}"));
                        written.media += 1;
                    }
                    None => written.media_missing += 1,
                }
            }
            xml.push_str(" />\n");
        }
        xml.push_str("    </parts>\n    <addrs>\n");
        for addr in &text.addrs {
            xml.push_str("      <addr");
            for (name, value) in addr {
                attribute(&mut xml, name, &shown(value));
            }
            xml.push_str(" />\n");
        }
        xml.push_str("    </addrs>\n  </mms>\n");
    }
    xml.push_str("</smses>\n");
    crate::files::write(to.join("texts.xml"), xml)?;
    Ok(written)
}

/// A column's value as SMS Backup & Restore writes it: "null" for none.
fn shown(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// A text's attributes: every column its phone gave, then what the line says
/// itself where a column is missing (a line written before the columns were kept).
fn sms_attributes(text: &Text) -> Vec<(String, String)> {
    let mut out: std::collections::BTreeMap<String, String> = text.fields.iter().map(|(k, v)| (k.clone(), shown(v))).collect();
    let mut default = |name: &str, value: String| {
        out.entry(name.to_string()).or_insert(value);
    };
    default("protocol", "0".into());
    default("address", text.with.join("~"));
    default("date", text.at.to_string());
    default("type", if text.direction == "out" { "2".into() } else { "1".into() });
    default("body", text.body.clone());
    default("read", "1".into());
    default("date_sent", text.sent.to_string());
    default("sub_id", text.sub.to_string());
    out.into_iter().collect()
}

fn mms_attributes(text: &Text) -> Vec<(String, String)> {
    let mut out: std::collections::BTreeMap<String, String> = text.fields.iter().map(|(k, v)| (k.clone(), shown(v))).collect();
    // In milliseconds, as SMS Backup & Restore writes and reads every date
    // ("the Java date representation, including millisecond"), though
    // Android's multimedia provider keeps seconds in its own column: that
    // column, given as is, would restore every picture message in January
    // 1970 (review of batch-12-04c, S2).
    out.insert("date".into(), text.at.to_string());
    let mut default = |name: &str, value: String| {
        out.entry(name.to_string()).or_insert(value);
    };
    default("msg_box", if text.direction == "out" { "2".into() } else { "1".into() });
    default("address", text.with.join("~"));
    default("read", "1".into());
    default("ct_t", "application/vnd.wap.multipart.related".into());
    default("sub_id", text.sub.to_string());
    out.into_iter().collect()
}

fn part_attributes(part: &Part) -> Vec<(String, String)> {
    let mut out: std::collections::BTreeMap<String, String> = part.fields.iter().map(|(k, v)| (k.clone(), shown(v))).collect();
    out.insert("seq".into(), part.seq.to_string());
    out.insert("ct".into(), part.ct.clone());
    out.entry("name".into()).or_insert_with(|| if part.name.is_empty() { "null".into() } else { part.name.clone() });
    if !part.text.is_empty() {
        out.insert("text".into(), part.text.clone());
    }
    out.into_iter().collect()
}

/// A media file's name beside the XML: its hash's first characters, then
/// its own name's extension or its type's.
fn media_name(part: &Part) -> String {
    let stem: String = part.hash.chars().filter(char::is_ascii_hexdigit).take(16).collect();
    let from_name = Path::new(&part.name).extension().and_then(|e| e.to_str()).filter(|e| e.chars().all(|c| c.is_ascii_alphanumeric()) && e.len() <= 5).map(str::to_string);
    let from_type = part.ct.rsplit('/').next().filter(|e| e.chars().all(|c| c.is_ascii_alphanumeric()) && e.len() <= 5).map(|e| if e == "jpeg" { "jpg".to_string() } else { e.to_string() });
    match from_name.or(from_type) {
        Some(extension) => format!("{stem}.{extension}"),
        None => stem,
    }
}

/// ` name="value"`, the value escaped for XML; characters XML cannot carry left out.
fn attribute(xml: &mut String, name: &str, value: &str) {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return;
    }
    xml.push(' ');
    xml.push_str(name);
    xml.push_str("=\"");
    for c in value.chars().filter(|c| texts::xml_char(*c)) {
        match c {
            '&' => xml.push_str("&amp;"),
            '<' => xml.push_str("&lt;"),
            '>' => xml.push_str("&gt;"),
            '"' => xml.push_str("&quot;"),
            '\n' => xml.push_str("&#10;"),
            '\r' => xml.push_str("&#13;"),
            '\t' => xml.push_str("&#9;"),
            c => xml.push(c),
        }
    }
    xml.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `sioul share formats --devices`: each other device's part formats from
    /// its sealed entry, one line each, the phone's among them; this device's
    /// own and an older device's (none said) give no line; a kind or an id is
    /// one word whatever it holds.
    #[test]
    fn each_other_device_says_its_part_formats() {
        use sioul_sync::devices::Entry;
        let phone = Entry { id: "phone-1".into(), kind: "phone".into(), part_formats: [("settings".to_string(), 3)].into(), ..Entry::default() };
        let older = Entry { id: "old".into(), kind: "computer".into(), ..Entry::default() };
        let here = Entry { id: "desk".into(), kind: "computer".into(), part_formats: [("settings".to_string(), 3)].into(), ..Entry::default() };
        let odd = Entry { id: "x y".into(), kind: "".into(), part_formats: [("settings".to_string(), 2)].into(), ..Entry::default() };
        assert_eq!(device_format_lines(&[phone, older, here, odd], "desk"), ["device phone phone-1 settings 3", "device unknown xy settings 2"]);
    }

    /// The texts' way out (TODO §5 item 7, C1): a text in and one out as
    /// `<sms>`, a multimedia message as `<mms>` with its parts and addresses,
    /// each with its phone's columns; words escaped; a picture beside the XML
    /// or inside it; a part whose content is not kept here counted.
    #[test]
    fn texts_are_written_as_sms_backup_and_restore_writes_them() {
        let base = std::env::temp_dir().join(format!("sioul-texts-export-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let fields = |pairs: &[(&str, Value)]| pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
        let into = Text { id: "sms-1@1".into(), at: 1_764_000_000_000, direction: "in".into(), with: vec!["0611".into()], body: "Fish & <chips> \"now\"\nok".into(), sub: 1, fields: fields(&[("address", Value::from("+33 6 11")), ("type", Value::from(1)), ("service_center", Value::Null)]), ..Text::default() };
        let out = Text { id: "sms-2@2".into(), at: 1_764_000_060_000, direction: "out".into(), with: vec!["0611".into()], body: "Yes".into(), sub: -1, ..Text::default() };
        let picture = Part { seq: 0, ct: "image/jpeg".into(), name: "IMG_1.jpg".into(), hash: "ab12".into(), state: "here".into(), ..Part::default() };
        let gone = Part { seq: 1, ct: "image/png".into(), hash: "cd34".into(), state: "here".into(), ..Part::default() };
        let words = Part { seq: -1, ct: "text/plain".into(), text: "Look".into(), state: "text".into(), ..Part::default() };
        // Its provider's own `date` column in seconds, as Android keeps it.
        let mms = Text { id: "mms-3@1764000120".into(), at: 1_764_000_120_000, direction: "in".into(), with: vec!["0611".into()], parts: vec![words, picture, gone], addrs: vec![fields(&[("address", Value::from("+33 6 11")), ("type", Value::from(137))])], fields: fields(&[("date", Value::from(1_764_000_120)), ("m_type", Value::from(132))]), ..Text::default() };
        let media = |hash: &str| (hash == "ab12").then(|| vec![0xff, 0xd8, 0xff]);
        let beside = base.join("beside");
        std::fs::create_dir_all(&beside).unwrap();
        let written = write_xml(&[into, out, mms.clone()], &beside, false, &media).unwrap();
        assert_eq!(written, Written { media: 1, media_missing: 1 });
        let xml = std::fs::read_to_string(beside.join("texts.xml")).unwrap();
        assert!(xml.starts_with("<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>\n<smses count=\"3\">"), "{xml}");
        assert!(xml.contains("address=\"+33 6 11\"") && xml.contains("service_center=\"null\""), "the phone's columns: {xml}");
        assert!(xml.contains("body=\"Fish &amp; &lt;chips&gt; &quot;now&quot;&#10;ok\""), "{xml}");
        assert!(xml.contains("<sms address=\"0611\"") && xml.contains("type=\"2\""), "a line without columns, from what it says: {xml}");
        assert!(xml.contains(" date=\"1764000120000\"") && xml.contains("m_type=\"132\""), "the date in milliseconds, as the app reads it: {xml}");
        assert!(xml.contains("<mms") && xml.contains("msg_box=\"1\"") && xml.contains("text=\"Look\"") && xml.contains("<addr address=\"+33 6 11\" type=\"137\" />"), "{xml}");
        assert!(xml.contains("src=\"media/ab12.jpg\""), "{xml}");
        assert_eq!(std::fs::read(beside.join("media").join("ab12.jpg")).unwrap(), vec![0xff, 0xd8, 0xff]);
        let inline = base.join("inline");
        std::fs::create_dir_all(&inline).unwrap();
        write_xml(&[mms], &inline, true, &media).unwrap();
        let xml = std::fs::read_to_string(inline.join("texts.xml")).unwrap();
        assert!(xml.contains("data=\"/9j/\""), "{xml}");
        assert!(!inline.join("media").exists());
        let _ = std::fs::remove_dir_all(&base);
    }
}
