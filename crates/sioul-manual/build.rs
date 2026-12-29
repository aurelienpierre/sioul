// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Bundle the website's Markdown pages into the offline documentation (read
//! by the window's manual, `sioul docs` and the MCP server): one entry per
//! page, its route, language, title, one-line description and section
//! headings computed here, its text included from the source file. The developers' research notes (`docs/research/`) are
//! left out: they are sources, not instructions, and alone weighed about
//! 2 MB (review of 8 December 2026, S5). The website publishes the same
//! pages one Markdown file each, beneath `/ai/` and `/fr/ai/`, with an index
//! per language (`website/build.sh`).
//!
//! The French pages are made here from the English pages and their gettext
//! catalogs (`website/po/fr/`), by `website/i18n.py pages fr` into `OUT_DIR`,
//! as the website's build makes them (docs/translating.md). It needs Python 3
//! alone. Without Python, or if it fails, the build says so and bundles the
//! French pages a website build left in `website/fr/docs/`, or none.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Page {
    language: &'static str,
    route: String,
    source: String,
    /// The source file, absolute, for `include_str!`.
    path: PathBuf,
    content: String,
}

/// The Markdown files under `root`, sorted; each watched by Cargo when `watch`
/// (never pages made in `OUT_DIR` at each run: they would make every build
/// run this script again).
fn markdown_files(root: &Path, watch: bool) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        if watch {
            println!("cargo:rerun-if-changed={}", directory.display());
        }
        let Ok(entries) = fs::read_dir(&directory) else { continue };
        let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries.into_iter().rev() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "md") {
                if watch {
                    println!("cargo:rerun-if-changed={}", path.display());
                }
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

fn route_for(prefix: &str, relative: &Path) -> String {
    let path = relative.with_extension("html").to_string_lossy().replace('\\', "/");
    let mut route = format!("{prefix}/{path}");
    if route.ends_with("/index.html") {
        route.truncate(route.len() - "index.html".len());
    }
    route
}

fn content_without_front_matter(text: String) -> String {
    let Some(rest) = text.strip_prefix("---\n") else { return text };
    let Some(end) = rest.find("\n---\n") else { return text };
    rest[end + "\n---\n".len()..].to_string()
}

fn add_tree(pages: &mut Vec<Page>, root: &Path, language: &'static str, prefix: &str, source_root: &str, skip: &str) {
    let made = env::var_os("OUT_DIR").is_some_and(|out| root.starts_with(out));
    for path in markdown_files(root, !made) {
        let relative = path.strip_prefix(root).expect("collected under root");
        if !skip.is_empty() && relative.components().next().is_some_and(|part| part.as_os_str() == skip) {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else { continue };
        pages.push(Page {
            language,
            route: route_for(prefix, relative),
            source: format!("{source_root}/{}", relative.to_string_lossy().replace('\\', "/")),
            path: path.clone(),
            content: text,
        });
    }
}

/// A front matter's value of `key`, unquoted.
fn front(text: &str, key: &str) -> Option<String> {
    let rest = text.strip_prefix("---\n")?;
    let end = rest.find("\n---\n")?;
    rest[..end].lines().find_map(|line| line.strip_prefix(&format!("{key}:")).map(|v| v.trim().trim_matches('"').to_string())).filter(|v| !v.is_empty())
}

/// A heading's words, without its `{#anchor}`.
fn heading(line: &str, marks: &str) -> Option<String> {
    let words = line.strip_prefix(marks)?;
    let words = words.split(" {#").next().unwrap_or(words).trim();
    (!words.is_empty()).then(|| words.to_string())
}

/// The first sentence of the first paragraph, at most 140 characters.
fn first_sentence(body: &str) -> String {
    let paragraph = body.split("\n\n").map(str::trim).find(|p| !p.is_empty() && !p.starts_with('#') && !p.starts_with('<') && !p.starts_with('!') && !p.starts_with('|') && !p.starts_with("```")).unwrap_or_default();
    let flat = paragraph.split_whitespace().collect::<Vec<_>>().join(" ");
    let sentence = flat.split_inclusive(". ").next().unwrap_or(&flat).trim().to_string();
    if sentence.chars().count() > 140 { format!("{}…", sentence.chars().take(139).collect::<String>()) } else { sentence }
}

/// The French pages, made from the English and the catalogs into `OUT_DIR`;
/// else `website/fr/docs/`, as a website build left it.
fn french_pages(website: &Path) -> PathBuf {
    println!("cargo:rerun-if-changed={}", website.join("i18n.py").display());
    for file in po_files(&website.join("po/fr")) {
        println!("cargo:rerun-if-changed={}", file.display());
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR")).join("fr-docs");
    let _ = fs::remove_dir_all(&out);
    let script = website.join("i18n.py");
    let mut tried = Vec::new();
    for python in ["python3", "python"] {
        match Command::new(python).arg(&script).args(["pages", "fr", "--into"]).arg(&out).output() {
            Ok(done) if done.status.success() => return out,
            Ok(done) => tried.push(format!("{python}: {}", String::from_utf8_lossy(&done.stderr).trim())),
            Err(error) => tried.push(format!("{python}: {error}")),
        }
    }
    println!(
        "cargo:warning=the French documentation could not be made from website/po/fr/ ({}); `sioul docs` bundles {}",
        tried.join("; "),
        if website.join("fr/docs/index.md").is_file() { "the pages of the last website build, website/fr/docs/" } else { "no French page" }
    );
    website.join("fr/docs")
}

/// The catalogs under `root`, their folders watched by Cargo (a new catalog).
fn po_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        println!("cargo:rerun-if-changed={}", directory.display());
        let Ok(entries) = fs::read_dir(&directory) else { continue };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "po") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

fn main() {
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("Cargo sets the manifest directory"));
    let project = manifest.parent().and_then(Path::parent).expect("sioul-manual is in crates/");
    let website = project.join("website");
    let mut pages = Vec::new();

    // The website's English pages, except its generated copy of docs/. Use
    // docs/ itself below, so they are present in clean package builds too.
    add_tree(&mut pages, &website.join("docs"), "English", "", "website/docs", "dev");
    add_tree(&mut pages, &project.join("docs"), "English", "/dev", "docs", "research");

    // These are Markdown pages authored for the developer section, not copies
    // of docs/. The QML page is generated by website/build.sh when available.
    for name in ["index.md", "api.md", "qml.md"] {
        let path = website.join("docs/dev").join(name);
        if let Ok(text) = fs::read_to_string(&path) {
            println!("cargo:rerun-if-changed={}", path.display());
            pages.push(Page {
                language: "English",
                route: route_for("/dev", Path::new(name)),
                source: format!("website/docs/dev/{name}"),
                path: path.clone(),
                content: text,
            });
        }
    }

    add_tree(&mut pages, &french_pages(&website), "Français", "/fr", "website/fr/docs", "");
    pages.sort_by(|a, b| a.language.cmp(b.language).then_with(|| a.route.cmp(&b.route)));

    // Two lists, so that the window carries the guide alone: the developers' notes are the command line's.
    let (notes, guide): (Vec<Page>, Vec<Page>) = pages.into_iter().partition(|page| page.route.starts_with("/dev/"));
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    fs::write(out.join("guide-pages.rs"), listed(&guide)).expect("write the bundled guide's pages");
    fs::write(out.join("notes-pages.rs"), listed(&notes)).expect("write the bundled notes' pages");
}

/// One entry per page (`Page`), its text included from its file.
fn listed(pages: &[Page]) -> String {
    let mut code = String::from("&[\n");
    for page in pages {
        let body = content_without_front_matter(page.content.clone());
        let title = front(&page.content, "title").or_else(|| body.lines().find_map(|l| heading(l, "# "))).unwrap_or_else(|| page.route.clone());
        let description = front(&page.content, "description").map(|d| if d.chars().count() > 140 { format!("{}…", d.chars().take(139).collect::<String>()) } else { d }).unwrap_or_else(|| first_sentence(&body));
        let mut fence = false;
        let sections: Vec<String> = body.lines().filter(|l| { if l.starts_with("```") { fence = !fence; } !fence }).filter_map(|l| heading(l, "## ")).collect();
        code.push_str(&format!(
            "    Page {{ route: {:?}, language: {:?}, source: {:?}, title: {:?}, description: {:?}, sections: &{:?}, text: include_str!({:?}) }},\n",
            page.route, page.language, page.source, title, description, sections, page.path.to_string_lossy()
        ));
    }
    code.push_str("]\n");
    code
}
