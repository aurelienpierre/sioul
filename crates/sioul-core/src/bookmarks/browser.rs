// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The bookmarks file every browser exports and imports (the "Netscape
//! bookmark file", an HTML page of nested lists, described by Microsoft:
//! <https://learn.microsoft.com/en-us/previous-versions/windows/internet-explorer/ie-developer/platform-apis/aa753582(v=vs.85)>):
//! a folder is an `<H3>` followed by its `<DL>`, a bookmark an `<A>` with its
//! address and the time it was made, its note a `<DD>`. Read into Sioul's
//! folders (`import`), written from them (`page`).

use super::capture;
use super::dom::{Data, Dom};
use super::{Bookmark, Error, FORMAT, Listed, New, Removal, add_folders, add_made, change_folders, clean_folder, get, list, web_address};

use crate::clients::door::Door;
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// The largest file read: far above a lifetime of bookmarks with their icons.
pub const MOST_BYTES: u64 = 64 << 20;

/// What an import did, for its line and its Undo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Imported {
    /// The bookmarks made, as they were made.
    pub added: Vec<Bookmark>,
    /// Those already here: the same address in the same folder.
    pub known: usize,
    /// Those that are not the web's: a browser's own pages, a script, a file.
    pub left: usize,
    /// The folders it made.
    pub folders: Vec<String>,
    /// What stopped it before the end: what is above was done, and stays.
    pub stopped: Option<Error>,
}

impl Imported {
    /// What it did, in words: the line of the window and of the command line.
    pub fn said(&self, tr: &crate::i18n::Translator) -> String {
        let count = |id: &str, n: usize| {
            let mut args = crate::i18n::args();
            args.set("n", n as i64);
            tr.text(id, Some(&args))
        };
        if self.added.is_empty() && self.known == 0 && self.left == 0 && self.stopped.is_none() {
            return tr.text("bookmarks-import-none", None);
        }
        let mut said = vec![count("bookmarks-imported", self.added.len())];
        said.extend((self.known > 0).then(|| count("bookmarks-import-known", self.known)));
        said.extend((self.left > 0).then(|| count("bookmarks-import-left", self.left)));
        if let Some(why) = &self.stopped {
            let mut args = crate::i18n::args();
            args.set("why", why.to_string());
            said.push(tr.text("bookmarks-import-stopped", Some(&args)));
        }
        said.join(" ")
    }
}

/// The text of a bookmarks file at `path`, chosen by the person.
pub fn text_of(path: &std::path::Path) -> Result<String, Error> {
    let io = |e: std::io::Error| Error::Io(e.to_string());
    if crate::files::metadata(path).map_err(io)?.len() > MOST_BYTES {
        return Err(Error::Refused("a file this large"));
    }
    Ok(String::from_utf8_lossy(&crate::files::read(path).map_err(io)?).into_owned())
}

/// One bookmark of the file.
#[derive(Debug, Default, PartialEq)]
struct Link {
    title: String,
    address: String,
    folder: String,
    note: String,
    tags: Vec<String>,
    /// When it was made, Unix seconds.
    made: Option<i64>,
}

fn words(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A date of the file, Unix seconds; some programs write milliseconds or microseconds.
fn seconds(text: &str) -> Option<i64> {
    let mut at: i64 = text.trim().parse().ok().filter(|at| *at > 0)?;
    while at > 100_000_000_000 {
        at /= 1000;
    }
    Some(at)
}

/// The file's bookmarks in its order, and its folders, as the paths Sioul keeps.
fn read(html: &str) -> (Vec<Link>, Vec<String>) {
    let dom = Dom::parse(html);
    let (mut links, mut folders) = (Vec::<Link>::new(), Vec::new());
    // The name waiting for its list; whether the note that follows is the last bookmark's.
    let (mut named, mut noted): (Option<String>, bool) = (None, false);
    // Never by recursion: a file may nest as deep as it likes.
    let mut stack = vec![(dom.document.clone(), String::new())];
    while let Some((node, folder)) = stack.pop() {
        let mut inside = folder;
        match node.tag() {
            "h3" => {
                // A name holding "/" stays one folder.
                named = Some(words(&node.text()).replace('/', "-"));
                noted = false;
                continue;
            }
            "a" => {
                named = None;
                noted = true;
                links.push(Link {
                    title: words(&node.text()),
                    address: node.attr("href").unwrap_or_default().trim().to_string(),
                    folder: inside,
                    note: String::new(),
                    tags: node.attr("tags").map(|t| t.split(',').map(words).collect()).unwrap_or_default(),
                    made: node.attr("add_date").and_then(|at| seconds(&at)),
                });
                continue;
            }
            "dl" => {
                if let Some(name) = named.take() {
                    inside = clean_folder(&format!("{inside}/{name}"));
                    folders.push(inside.clone());
                }
                noted = false;
            }
            "dd" if noted => {
                noted = false;
                let own: String = node.children.borrow().iter().map(|c| if let Data::Text(text) = &c.data { text.borrow().to_string() } else { String::new() }).collect();
                if let Some(link) = links.last_mut() {
                    link.note = own.trim().to_string();
                }
            }
            _ => {}
        }
        let children = node.children.borrow();
        stack.extend(children.iter().rev().map(|child| (child.clone(), inside.clone())));
    }
    folders.retain(|f| !f.is_empty());
    (links, folders)
}

/// What a browser's file would touch here (`import`): each web address with
/// its folder, and its folders.
pub fn places(html: &str) -> (HashSet<(String, String)>, Vec<String>) {
    let (links, folders) = read(html);
    (links.into_iter().filter(|link| web_address(&link.address)).map(|link| (link.address, link.folder)).collect(), folders)
}

/// A browser's bookmarks file read into the bookmarks: its folders, each
/// address once a folder (one already here in the same folder is left as it
/// is, so that the same file twice adds nothing), its title, its note, its
/// tags as categories, and the day it was made. What stops it half-way (the
/// disk full) is said with what was done.
pub fn import(door: &dyn Door, html: &str) -> Result<Imported, Error> {
    let (links, folders) = read(html);
    let before = list(door)?;
    let mut here: HashSet<(String, String)> = before.bookmarks.iter().filter_map(|mark| Some((mark.address.clone()?, mark.folder.clone()))).collect();
    let mut done = Imported::default();
    for link in links {
        if !web_address(&link.address) {
            done.left += 1;
            continue;
        }
        if !here.insert((link.address.clone(), link.folder.clone())) {
            done.known += 1;
            continue;
        }
        let made = link.made.and_then(|at| jiff::Timestamp::from_second(at).ok()).map(|at| super::stamp(&at.to_zoned(crate::zone::now().time_zone().clone())));
        let new = New { title: link.title, address: Some(link.address), folder: link.folder, categories: link.tags, note: link.note, ..New::default() };
        match add_made(door, new, made) {
            Ok(mark) => done.added.push(mark),
            Err(e) => {
                done.stopped = Some(e);
                break;
            }
        }
    }
    // Its folders kept in the tree, the empty ones too.
    let there: BTreeSet<&String> = before.folders.iter().collect();
    let mut made: Vec<String> = folders.into_iter().filter(|f| !there.contains(f)).collect();
    made.sort();
    made.dedup();
    if done.stopped.is_none() && !made.is_empty() {
        match add_folders(door, &made) {
            Ok(()) => done.folders = made,
            Err(e) => done.stopped = Some(e),
        }
    }
    Ok(done)
}

/// An import taken back: the bookmarks it made and not changed since, and the
/// folders it made that hold nothing any more. How many bookmarks stayed, changed since.
pub fn take_back(door: &dyn Door, imported: &Imported) -> Result<usize, Error> {
    let mut stayed = 0;
    // As it was made, and no page of it captured since.
    let as_made = |mark: &Bookmark, made: &Bookmark| mark == made && capture::list(door, &made.id).is_ok_and(|found| found.is_empty());
    let goes: Vec<&str> = imported.added.iter().filter(|made| get(door, &made.id).is_ok_and(|mark| as_made(&mark, made))).map(|made| made.id.as_str()).collect();
    let removal = Removal::of(door, &goes)?;
    for made in &imported.added {
        match get(door, &made.id) {
            Ok(mark) if as_made(&mark, made) => removal.take(door, &made.id)?,
            Ok(_) => stayed += 1,
            // Removed meanwhile.
            Err(Error::NotFound) => {}
            Err(e) => return Err(e),
        }
    }
    let used: Vec<String> = list(door)?.bookmarks.into_iter().map(|mark| mark.folder).collect();
    change_folders(door, &mut |kept| {
        let holds = |folder: &String| used.iter().any(|f| super::under(f, folder)) || kept.iter().any(|f| f != folder && super::under(f, folder) && !imported.folders.contains(f));
        (kept.iter().map(|folder| (!imported.folders.contains(folder) || holds(folder)).then(|| folder.clone())).collect(), Vec::new())
    })?;
    Ok(stayed)
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The bookmarks as a browser's file, their folders in it: the web's
/// addresses alone, since a browser keeps no file.
pub fn page(listed: &Listed) -> String {
    let mut inside: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for folder in &listed.folders {
        inside.entry(folder.rsplit_once('/').map_or("", |(parent, _)| parent)).or_default().push(folder);
    }
    let mut out = String::from("<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n");
    write_folder(&mut out, listed, &inside, "", 0);
    out
}

fn write_folder(out: &mut String, listed: &Listed, inside: &BTreeMap<&str, Vec<&str>>, folder: &str, depth: usize) {
    let indent = "    ".repeat(depth);
    out.push_str(&format!("{indent}<DL><p>\n"));
    for below in inside.get(folder).into_iter().flatten() {
        out.push_str(&format!("{indent}    <DT><H3>{}</H3>\n", escape(below.rsplit('/').next().unwrap_or(below))));
        write_folder(out, listed, inside, below, depth + 1);
    }
    for mark in listed.bookmarks.iter().filter(|mark| mark.folder == folder) {
        out.push_str(&line_of(mark, &indent));
    }
    out.push_str(&format!("{indent}</DL><p>\n"));
}

fn line_of(mark: &Bookmark, indent: &str) -> String {
    debug_assert!(mark.format <= FORMAT);
    let Some(address) = &mark.address else { return String::new() };
    let made = mark.made.parse::<jiff::Timestamp>().map(|at| format!(" ADD_DATE=\"{}\"", at.as_second())).unwrap_or_default();
    // Firefox writes and reads its tags so; the others pass them over.
    let tags = if mark.categories.is_empty() { String::new() } else { format!(" TAGS=\"{}\"", escape(&mark.categories.join(","))) };
    let note = if mark.note.is_empty() { String::new() } else { format!("{indent}    <DD>{}\n", escape(&mark.note)) };
    format!("{indent}    <DT><A HREF=\"{}\"{made}{tags}>{}</A>\n{note}", escape(address), escape(&mark.title))
}

#[cfg(test)]
mod tests {
    use super::super::{Edit, change};
    use super::*;
    use crate::clients::door::Memory;

    /// As Firefox and Chrome write theirs: the toolbar's folder, one inside another, an empty one, a
    /// folder's own note, tags, an icon, a separator, and what is not the web's.
    const FILE: &str = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<!-- This is an automatically generated file. -->
<META HTTP-EQUIV="Content-Type" CONTENT="text/html; charset=UTF-8">
<TITLE>Bookmarks</TITLE>
<H1>Bookmarks Menu</H1>

<DL><p>
    <DT><A HREF="https://top.example/?a=1&amp;b=2" ADD_DATE="1700000000" ICON="data:image/png;base64,AAAA">At the   top</A>
    <HR>    <DT><H3 ADD_DATE="1600000000" LAST_MODIFIED="1600000001" PERSONAL_TOOLBAR_FOLDER="true">Toolbar</H3>
    <DD>Always in sight
    <DL><p>
        <DT><A HREF="https://a.example/" ADD_DATE="1600000000000000" TAGS="law,health">Première &lt;page&gt;</A>
        <DD>Read it twice.
        <DT><H3>Laws/Norms</H3>
        <DL><p>
            <DT><A HREF="https://b.example/">B</A>
            <DT><A HREF="javascript:alert(1)">Script</A>
        </DL><p>
        <DT><H3>Empty</H3>
        <DL><p>
        </DL><p>
        <DT><A HREF="https://c.example/">After the folders</A>
    </DL><p>
    <DT><A HREF="place:sort=8">Recent</A>
    <DT><A HREF="https://top.example/?a=1&amp;b=2">Twice</A>
</DL>"#;

    #[test]
    fn a_browser_s_file_comes_in_with_its_folders() {
        let door = Memory::new();
        let done = import(&door, FILE).unwrap();
        assert_eq!((done.added.len(), done.known, done.left, done.stopped.clone()), (4, 1, 2, None));
        assert_eq!(done.folders, ["Toolbar", "Toolbar/Empty", "Toolbar/Laws-Norms"]);
        let listed = list(&door).unwrap();
        assert_eq!(listed.folders, done.folders);
        let of = |address: &str| listed.bookmarks.iter().find(|m| m.address.as_deref() == Some(address)).unwrap();
        let top = of("https://top.example/?a=1&b=2");
        assert_eq!((top.title.as_str(), top.folder.as_str()), ("At the top", ""));
        assert_eq!(top.made.parse::<jiff::Timestamp>().unwrap().as_second(), 1_700_000_000);
        let first = of("https://a.example/");
        assert_eq!((first.title.as_str(), first.folder.as_str(), first.note.as_str()), ("Première <page>", "Toolbar", "Read it twice."));
        assert_eq!(first.categories, ["law", "health"]);
        assert_eq!(first.made.parse::<jiff::Timestamp>().unwrap().as_second(), 1_600_000_000, "microseconds");
        assert_eq!(of("https://b.example/").folder, "Toolbar/Laws-Norms");
        assert_eq!(of("https://c.example/").folder, "Toolbar");
        // The same file again adds nothing.
        let again = import(&door, FILE).unwrap();
        assert_eq!((again.added.len(), again.known, again.folders.len()), (0, 5, 0));
    }

    /// What is written for a browser reads back the same.
    #[test]
    fn the_file_written_reads_back() {
        let (door, other) = (Memory::new(), Memory::new());
        import(&door, FILE).unwrap();
        super::super::add(&door, New { title: "A norm".into(), file: Some(("norm.pdf".into(), b"%PDF".to_vec(), String::new())), ..New::default() }).unwrap();
        let page = page(&list(&door).unwrap());
        assert!(page.starts_with("<!DOCTYPE NETSCAPE-Bookmark-file-1>") && !page.contains("norm.pdf"), "{page}");
        assert_eq!(import(&other, &page).unwrap().added.len(), 4);
        let seen = |door: &Memory| {
            let mut all: Vec<_> = list(door).unwrap().bookmarks.into_iter().filter(|m| m.address.is_some()).map(|m| (m.address, m.title, m.folder, m.note, m.categories)).collect();
            all.sort();
            (all, list(door).unwrap().folders)
        };
        assert_eq!(seen(&door), seen(&other));
    }

    #[test]
    fn an_import_is_taken_back() {
        let door = Memory::new();
        let own = super::super::add(&door, New { address: Some("https://own.example/".into()), folder: "Toolbar".into(), ..New::default() }).unwrap();
        let done = import(&door, FILE).unwrap();
        assert_eq!(done.folders, ["Toolbar/Empty", "Toolbar/Laws-Norms"], "the folder that was there is not its own");
        let kept = list(&door).unwrap().bookmarks.into_iter().find(|m| m.address.as_deref() == Some("https://b.example/")).unwrap();
        change(&door, &kept.id, Edit { note: Some("Mine now.".into()), ..Edit::default() }).unwrap();
        assert_eq!(take_back(&door, &done).unwrap(), 1, "changed since: it stays");
        let listed = list(&door).unwrap();
        let mut ids: Vec<_> = listed.bookmarks.iter().map(|m| m.id.clone()).collect();
        ids.sort();
        let mut wanted = vec![own.id, kept.id];
        wanted.sort();
        assert_eq!(ids, wanted);
        assert_eq!(listed.folders, ["Toolbar", "Toolbar/Laws-Norms"]);
    }

    /// Any other page: its links are no reason to refuse it, a page without any adds nothing; one nested deep is read to its end.
    #[test]
    fn any_file_is_read_to_its_end() {
        let door = Memory::new();
        assert_eq!(import(&door, "not a bookmarks file").unwrap(), Imported::default());
        let one = import(&Memory::new(), "<A HREF=\"https://one.example/\">One</A>").unwrap().added;
        assert_eq!(one.len(), 1);
        for language in ["en", "fr"] {
            let tr = crate::i18n::Translator::new(language);
            let done = Imported { added: one.clone(), known: 2, left: 3, folders: vec![], stopped: Some(Error::Changed) };
            for said in [Imported::default().said(&tr), done.said(&tr)] {
                assert!(!said.contains("bookmarks-"), "{said}");
            }
        }
        let deep = format!("{}<A HREF=\"https://deep.example/\">Deep</A>", "<DL><DT><H3>F</H3>".repeat(200));
        assert_eq!(import(&door, &deep).unwrap().added.len(), 1);
    }
}
