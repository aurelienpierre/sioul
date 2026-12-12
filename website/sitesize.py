#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
"""The website's weight, kept within what GitHub Pages publishes.

GitHub Pages refuses a site over 1 GB and gives a publication ten minutes to
reach its servers. In December 2026 the site had grown to 1.34 GB in 27 000
files (a 517 MB artifact), and "Publish it" timed out: each frozen version
carried its own copy of every picture, twice (English and French), and the
Rust reference's pages each listed some fifty foreign traits' methods. The
three commands below keep it light, in the Pages workflow and on your own
computer alike.

    sitesize.py share SITE
        Keeps one copy of each picture: a picture found byte for byte in
        several places (the French site's copy of the English pictures, every
        frozen version's copy) stays once, at main's English address when it
        has one, and every page, Markdown copy, style or index that named
        another copy names the one kept, relative as it was. Run it on the
        assembled site (versions.py assemble), before the check.

    sitesize.py trim-rustdoc FOLDER [--sources URL --repository DIR --crate NAME=PATH…]
        Lightens the Rust reference copied into the site (site/api/rust):
        each page's "Blanket Implementations" (Any, From, Into, and those of
        every crate the code depends on, with their methods: about three
        quarters of a struct's page) are left out, a line saying so in their
        place, and the implementors' lists of traits that the reference does
        not document (core's Send, Sync…: their pages are not published) go.
        With --sources, rustdoc's copy of the code (src/, 71 MB in December
        2026) goes too, and each "Source" link leads to the same lines at
        URL (GitHub's address of the commit: https://github.com/…/blob/SHA/),
        the file found as DIR/PATH/<its path in the crate> for the crate
        NAME; a file the repository does not hold (a build script's output)
        loses its link. `cargo doc` keeps showing everything.

    sitesize.py check SITE [--max-mb MB]
        Says the site's size, its files, its largest folders and files (also
        on the run's summary page when GITHUB_STEP_SUMMARY names one), and
        exits with 1 when the site is over MB megabytes (1000 * 1000 bytes;
        700 by default, well under GitHub's 1 GB, so that the publication
        keeps within its ten minutes).

Python 3.11 or newer, standard library only. Tests: website/test_sitesize.py.
"""
from __future__ import annotations

import argparse
import hashlib
import os
import posixpath
import re
import shutil
import sys
from collections import defaultdict
from pathlib import Path
from urllib.parse import quote, unquote

SITE_URL = "https://sioul.aurelienpierre.com/"
VERSION = re.compile(r"^\d+\.\d+\.\d+$")
PICTURES = (".png", ".jpg", ".jpeg", ".gif", ".webp", ".avif", ".svg", ".ico")
# The files that may name a picture or a page by its address.
TEXTS = (".html", ".htm", ".md", ".txt", ".xml", ".json", ".css", ".js", ".webmanifest")
# What ends an address in HTML, Markdown, CSS or JSON.
DELIMITERS = frozenset(" \t\r\n\"'()<>[]{},|\\^`=")
_END = r"(?=[?#\s\"'()<>\[\]{},|\\^`=]|$)"
PICTURE_END = re.compile(r"\.(?:png|jpe?g|gif|webp|avif|svg|ico)" + _END, re.IGNORECASE)
DEFAULT_MAX_MB = 700


# --- Addresses -------------------------------------------------------------

def resolve(token: str, folder: str) -> tuple[str, str] | None:
    """The site's path an address names from a file in `folder` (a path
    within the site, "" for its root), and how it was written: "relative",
    "root" (/assets/…) or "url" (the site's own https://…). None for an
    address outside the site (another site, data:, mailto:, above the root)."""
    if token.startswith(SITE_URL):
        path, kind = token[len(SITE_URL):], "url"
    elif token.startswith("//") or re.match(r"^[A-Za-z][A-Za-z0-9+.-]*:", token):
        return None
    elif token.startswith("/"):
        path, kind = token[1:], "root"
    else:
        path, kind = posixpath.join(folder, token), "relative"
    if not path:
        return None
    path = posixpath.normpath(unquote(path))
    if path == "." or path == ".." or path.startswith("../"):
        return None
    return path, kind


def spell(path: str, kind: str, folder: str, encoded: bool) -> str:
    """An address of `path` as `resolve` read it: relative to `folder`,
    from the root, or the site's whole address."""
    if kind == "relative":
        written = posixpath.relpath(path, folder or ".")
    elif kind == "root":
        written = "/" + path
    else:
        written = SITE_URL + path
    return quote(written, safe="/:.-_~") if encoded else written


def rewrite(text: str, folder: str, ends: re.Pattern[str], new_path) -> str:
    """`text` with each address that `ends` finds the end of, and that
    `new_path(path)` maps to another path of the site, written for that path
    instead (relative stays relative). A fragment or a query after it stays."""
    pieces: list[str] = []
    last = 0
    for found in ends.finditer(text):
        end = found.end()
        start = found.start()
        while start > 0 and text[start - 1] not in DELIMITERS:
            start -= 1
        # An escaped slash in JSON ("..\/assets\/a.png") is not an address of its own.
        if start > 0 and text[start - 1] == "\\":
            continue
        token = text[start:end]
        resolved = resolve(token, folder)
        if resolved is None:
            continue
        target = new_path(resolved[0])
        if target is None or target == resolved[0]:
            continue
        pieces.append(text[last:start])
        pieces.append(spell(target, resolved[1], folder, "%" in token))
        last = end
    if not pieces:
        return text
    pieces.append(text[last:])
    return "".join(pieces)


def rewrite_files(root: Path, site: Path, ends: re.Pattern[str], new_path) -> int:
    """`rewrite` over every text file under `root` (a folder of `site`);
    returns how many files changed."""
    changed = 0
    for path in sorted(root.rglob("*")):
        if not path.is_file() or path.suffix.lower() not in TEXTS:
            continue
        raw = path.read_bytes()
        try:
            text = raw.decode("utf-8")
        except UnicodeDecodeError:
            continue
        if not ends.search(text):
            continue
        folder = path.parent.relative_to(site).as_posix()
        new = rewrite(text, "" if folder == "." else folder, ends, new_path)
        if new != text:
            path.write_bytes(new.encode("utf-8"))
            changed += 1
    return changed


# --- share -----------------------------------------------------------------

def rank(path: str) -> tuple:
    """Which copy of a picture is kept: main's before a frozen version's,
    the newest version first, English before French, then the shortest path."""
    parts = path.split("/")
    if len(parts) > 1 and VERSION.match(parts[0]):
        version = (1, tuple(-int(n) for n in parts[0].split(".")))
        rest = parts[1:]
    else:
        version = (0, ())
        rest = parts
    french = 1 if len(rest) > 1 and rest[0] == "fr" else 0
    return (version, french, len(parts), path)


def digest(path: Path) -> str:
    sha = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1 << 20), b""):
            sha.update(block)
    return sha.hexdigest()


def share(site: Path) -> dict:
    """Keeps one copy of each picture of `site`; see the module's comment."""
    if not (site / "index.html").is_file():
        sys.exit(f"sitesize.py: {site} holds no built site (no index.html).")
    by_size: dict[int, list[Path]] = defaultdict(list)
    for path in site.rglob("*"):
        if path.is_file() and not path.is_symlink() and path.suffix.lower() in PICTURES:
            by_size[path.stat().st_size].append(path)
    copies: dict[str, list[str]] = defaultdict(list)
    for size, paths in by_size.items():
        if len(paths) < 2:
            continue
        for path in paths:
            copies[f"{size}:{digest(path)}"].append(path.relative_to(site).as_posix())
    moved: dict[str, str] = {}
    for paths in copies.values():
        if len(paths) > 1:
            kept, *others = sorted(paths, key=rank)
            for other in others:
                moved[other] = kept
    rewritten = rewrite_files(site, site, PICTURE_END, moved.get) if moved else 0
    saved = 0
    for other in moved:
        path = site / other
        saved += path.stat().st_size
        path.unlink()
    remove_empty_folders(site)
    return {"removed": len(moved), "bytes": saved, "rewritten": rewritten}


def remove_empty_folders(root: Path) -> None:
    for folder, _, _ in sorted(os.walk(root), key=lambda entry: -len(entry[0])):
        if Path(folder) != root and not any(Path(folder).iterdir()):
            Path(folder).rmdir()


# --- trim-rustdoc ----------------------------------------------------------

BLANKET_HEADING = '<h2 id="blanket-implementations" class="section-header">'
BLANKET_LIST = '<div id="blanket-implementations-list">'
BLANKET_SIDEBAR = re.compile(
    r'<h3><a href="#blanket-implementations">Blanket Implementations</a></h3>'
    r'<ul class="block blanket-implementation">.*?</ul>', re.DOTALL)
BLANKET_NOTE = (
    '<h2 id="blanket-implementations" class="section-header">Blanket Implementations'
    '<a href="#blanket-implementations" class="anchor">§</a></h2>'
    '<p>Left out of the website, to keep it light enough to publish: the traits '
    'implemented for every type (<code>Any</code>, <code>From</code>, <code>Into</code>…, '
    'and those of the crates the code depends on). <code>cargo doc</code> lists them.</p>')
DIV = re.compile(r"<div\b|</div>")


def without_blankets(page: str) -> str | None:
    """A rustdoc page without its blanket implementations, or None when it
    has none, or when its markup is not the one this was written for."""
    heading = page.find(BLANKET_HEADING)
    if heading < 0:
        return None
    start = page.find(BLANKET_LIST, heading)
    if start < 0 or page[heading:start].count("<") > 4:
        return None
    depth = 0
    end = -1
    for tag in DIV.finditer(page, start):
        depth += 1 if tag.group(0) == "<div" else -1
        if depth == 0:
            end = tag.end()
            break
    if end < 0:
        return None
    trimmed = page[:heading] + BLANKET_NOTE + page[end:]
    return BLANKET_SIDEBAR.sub("", trimmed, count=1)


SOURCE_LINK = re.compile(r'<a class="src[^"]*" href="([^"]*\.rs\.html)(?:#(\d+)(?:-(\d+))?)?">[^<]*</a>')


def sources_elsewhere(page: str, folder: str, sources: str, repository: Path,
                      crates: dict[str, str]) -> str:
    """`page` (in `folder` of the reference) with its "Source" links into
    rustdoc's src/ leading to `sources` instead, or gone; see the module's comment."""
    def elsewhere(link: re.Match[str]) -> str:
        resolved = resolve(link.group(1), folder)
        if resolved is None or resolved[1] != "relative" or not resolved[0].startswith("src/"):
            return link.group(0)
        crate, _, inside = resolved[0][len("src/"):].partition("/")
        file = f"{crates[crate]}/{inside[:-len('.html')]}" if crate in crates else None
        if file is None or not (repository / file).is_file():
            return ""
        address = sources + quote(file)
        if link.group(2):
            address += f"#L{link.group(2)}" + (f"-L{link.group(3)}" if link.group(3) else "")
        whole = link.group(0)
        start = whole.index('href="') + len('href="')
        return whole[:start] + address + whole[whole.index('"', start):]

    return SOURCE_LINK.sub(elsewhere, page)


def trim_rustdoc(folder: Path, sources: str | None = None, repository: Path | None = None,
                 crates: dict[str, str] | None = None) -> dict:
    """Lightens the Rust reference in `folder`; see the module's comment."""
    if not (folder / "static.files").is_dir():
        sys.exit(f"sitesize.py: {folder} holds no rustdoc output (no static.files/).")
    if sources is not None and (repository is None or not crates):
        sys.exit("sitesize.py: --sources needs --repository and a --crate NAME=PATH for each crate.")
    documented = {entry.name for entry in folder.iterdir() if (entry / "all.html").is_file()}
    before = folder_size(folder)
    pages = 0
    for path in sorted(folder.rglob("*.html")):
        if path.relative_to(folder).parts[0] == "src":
            continue
        page = path.read_text(encoding="utf-8")
        trimmed = without_blankets(page)
        if trimmed is not None:
            pages += 1
        new = trimmed if trimmed is not None else page
        if sources is not None:
            where = path.parent.relative_to(folder).as_posix()
            new = sources_elsewhere(new, "" if where == "." else where, sources, repository, crates)
        if new != page:
            path.write_text(new, encoding="utf-8")
    if sources is not None:
        shutil.rmtree(folder / "src", ignore_errors=True)
        (folder / "src-files.js").unlink(missing_ok=True)
    # trait.impl/<crate>/ feeds the page of a trait of <crate> with its
    # implementors: only the documented crates' trait pages are published.
    implementors = folder / "trait.impl"
    gone = []
    if implementors.is_dir():
        for entry in sorted(implementors.iterdir()):
            if entry.is_dir() and entry.name not in documented:
                shutil.rmtree(entry)
                gone.append(entry.name)
    return {"pages": pages, "bytes": before - folder_size(folder), "implementors_removed": gone}


# --- check -----------------------------------------------------------------

def folder_size(folder: Path) -> int:
    return sum(path.stat().st_size for path in folder.rglob("*") if path.is_file())


def measure(site: Path) -> dict:
    files = [(path.stat().st_size, path.relative_to(site).as_posix())
             for path in site.rglob("*") if path.is_file()]
    folders: dict[str, int] = defaultdict(int)
    for size, path in files:
        parts = path.split("/")[:-1]
        for depth in (1, 2):
            if len(parts) >= depth:
                folders["/".join(parts[:depth]) + "/"] += size
    return {
        "bytes": sum(size for size, _ in files),
        "files": len(files),
        "folders": sorted(folders.items(), key=lambda item: (-item[1], item[0])),
        "largest": sorted(files, reverse=True),
    }


def megabytes(size: int) -> str:
    return f"{size / 1e6:.1f} MB"


def report(measured: dict, bound: int) -> str:
    lines = [
        f"The site weighs {megabytes(measured['bytes'])} in {measured['files']} files "
        f"(bound {bound} MB; GitHub Pages refuses a site over 1 GB).",
        "",
        "Largest folders:",
    ]
    lines += [f"  {megabytes(size):>10}  {name}" for name, size in measured["folders"][:20]]
    lines += ["", "Largest files:"]
    lines += [f"  {megabytes(size):>10}  {name}" for size, name in measured["largest"][:10]]
    return "\n".join(lines)


def check(site: Path, bound: int) -> bool:
    if not (site / "index.html").is_file():
        sys.exit(f"sitesize.py: {site} holds no built site (no index.html).")
    measured = measure(site)
    text = report(measured, bound)
    print(text)
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as out:
            out.write("## The site's size\n\n```\n" + text + "\n```\n")
    if measured["bytes"] > bound * 1_000_000:
        print(f"::error title=The site is too heavy::{megabytes(measured['bytes'])}, over the bound of "
              f"{bound} MB: GitHub Pages may time out or refuse it. The largest folders are listed above; "
              "website/sitesize.py says what is shared and trimmed already.")
        return False
    if measured["bytes"] > bound * 800_000:
        print(f"::warning title=The site nears its bound::{megabytes(measured['bytes'])} of {bound} MB.")
    return True


def main(arguments: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0],
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    one = commands.add_parser("share", help="one copy of each picture")
    one.add_argument("site", type=Path)
    two = commands.add_parser("trim-rustdoc", help="lighten the Rust reference")
    two.add_argument("folder", type=Path)
    two.add_argument("--sources", help="the commit's address on GitHub, ending in /blob/SHA/")
    two.add_argument("--repository", type=Path, help="the repository's folder, to find each file")
    two.add_argument("--crate", action="append", default=[], metavar="NAME=PATH",
                     help="a crate's name in rustdoc and its sources' folder in the repository")
    three = commands.add_parser("check", help="say the size, fail over the bound")
    three.add_argument("site", type=Path)
    three.add_argument("--max-mb", type=int, default=DEFAULT_MAX_MB)
    options = parser.parse_args(arguments)
    if options.command == "share":
        done = share(options.site.resolve())
        print(f"sitesize.py: {done['removed']} copies of pictures removed ({megabytes(done['bytes'])}), "
              f"{done['rewritten']} files now naming the copy kept.")
    elif options.command == "trim-rustdoc":
        crates = dict(pair.split("=", 1) for pair in options.crate if "=" in pair)
        if len(crates) != len(options.crate):
            sys.exit("sitesize.py: --crate takes NAME=PATH, as sioul_core=crates/sioul-core/src.")
        done = trim_rustdoc(options.folder.resolve(), options.sources,
                            options.repository.resolve() if options.repository else None, crates)
        print(f"sitesize.py: the Rust reference is {megabytes(done['bytes'])} lighter: "
              f"{done['pages']} pages without their blanket implementations, "
              f"implementors of {', '.join(done['implementors_removed']) or 'no other crate'}'s traits left out"
              + (f", the code's pages replaced by links to {options.sources}." if options.sources else "."))
    else:
        return 0 if check(options.site.resolve(), options.max_mb) else 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
