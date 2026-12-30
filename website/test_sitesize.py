#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
"""Tests of website/sitesize.py (the site's weight) and of what
website/versions.py publishes of a frozen version.

    python3 website/test_sitesize.py

Python 3.11 or newer, standard library only.
"""
from __future__ import annotations

import contextlib
import io
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sitesize  # noqa: E402
import versions  # noqa: E402

PICTURE = b"\x89PNG\r\n\x1a\n" + bytes(range(256)) * 40
FRENCH_PICTURE = b"\x89PNG\r\n\x1a\n" + bytes(reversed(range(256))) * 40
OWN_PICTURE = b"\x89PNG\r\n\x1a\n" + b"only in 0.1.0" * 300


def write(root: Path, relative: str, content: str | bytes) -> None:
    path = root / relative
    path.parent.mkdir(parents=True, exist_ok=True)
    if isinstance(content, bytes):
        path.write_bytes(content)
    else:
        path.write_text(content, encoding="utf-8")


def page(pictures: str) -> str:
    return f"<!doctype html><html><body>{pictures}</body></html>"


def every_picture_address(site: Path) -> list[tuple[str, str]]:
    """(file, path named) for every picture address of the site's text files."""
    found = []
    for path in sorted(site.rglob("*")):
        if path.is_file() and path.suffix in sitesize.TEXTS:
            folder = path.parent.relative_to(site).as_posix()
            text = path.read_text(encoding="utf-8")

            def note(named: str, path: Path = path) -> None:
                found.append((path.relative_to(site).as_posix(), named))

            sitesize.rewrite(text, "" if folder == "." else folder, sitesize.PICTURE_END, note)
    return found


class Sharing(unittest.TestCase):
    """Pictures copied for French and for each frozen version stay once."""

    def make_site(self, site: Path) -> None:
        write(site, "index.html", page('<img src="assets/screens/porch.png">'))
        write(site, "assets/screens/porch.png", PICTURE)
        write(site, "assets/screens/fr/porch.png", FRENCH_PICTURE)
        write(site, "guide/porch.html", page(
            '<a href="../assets/screens/porch.png"><img src="../assets/screens/porch.png" alt=""></a>'))
        # main's French site, with its own copy of both pictures.
        write(site, "fr/index.html", page('<img src="assets/screens/fr/porch.png">'))
        write(site, "fr/assets/screens/porch.png", PICTURE)
        write(site, "fr/assets/screens/fr/porch.png", FRENCH_PICTURE)
        write(site, "fr/guide/porch.html", page(
            '<img src="../assets/screens/fr/porch.png" srcset="../assets/screens/fr/porch.png 1x,'
            '../assets/screens/porch.png 2x">'))
        # Two frozen versions, each with its copies, named every way a page may.
        for version in ("0.2.0", "0.10.0"):
            write(site, f"{version}/index.html", page('<img src="./assets/screens/porch.png">'))
            write(site, f"{version}/assets/screens/porch.png", PICTURE)
            write(site, f"{version}/assets/screens/fr/porch.png", FRENCH_PICTURE)
            write(site, f"{version}/guide/porch.html", page(
                f'<img src="../assets/screens/porch.png#zoom">'
                f'<meta property="og:image" content="https://sioul.aurelienpierre.com/{version}/assets/screens/porch.png">'
                f'<img src="/{version}/assets/screens/porch.png?v=1">'))
            write(site, f"{version}/ai/guide/porch.md",
                  "![The Porch](../../assets/screens/porch.png)\n"
                  "Pictures are named <page>.png, as porch.png.\n")
            write(site, f"{version}/search.json",
                  json.dumps({"items": [{"location": "guide/porch.html", "text": "porch.png"}]}))
            write(site, f"{version}/fr/guide/porch.html", page('<img src="../assets/screens/fr/porch.png">'))
            write(site, f"{version}/fr/assets/screens/porch.png", PICTURE)
            write(site, f"{version}/fr/assets/screens/fr/porch.png", FRENCH_PICTURE)
        # A picture found once is left where it is.
        write(site, "0.2.0/assets/screens/old.png", OWN_PICTURE)
        write(site, "0.2.0/guide/old.html", page('<img src="../assets/screens/old.png">'))
        # A style naming a picture.
        write(site, "0.2.0/assets/style.css", ".x { background: url('screens/porch.png'); }")

    def test_one_copy_kept_at_mains_english_address(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            site = Path(folder)
            self.make_site(site)
            before = every_picture_address(site)
            contents = {path.relative_to(site).as_posix(): path.read_bytes() for path in site.rglob("*.png")}
            done = sitesize.share(site)
            pictures = sorted(path.relative_to(site).as_posix() for path in site.rglob("*.png"))
            self.assertEqual(pictures, [
                "0.2.0/assets/screens/old.png",
                "assets/screens/fr/porch.png",
                "assets/screens/porch.png",
            ])
            self.assertEqual(done["removed"], 10)
            self.assertEqual(done["bytes"], 5 * len(PICTURE) + 5 * len(FRENCH_PICTURE))
            # Every address that named a picture names the same picture still;
            # words that only mention a name (search.json, <page>.png) name nothing, as before.
            after = every_picture_address(site)
            self.assertEqual(len(after), len(before))
            for (file, was), (_, now) in zip(before, after):
                if was in contents:
                    self.assertEqual((site / now).read_bytes(), contents[was], f"{file} named {was}, now {now}")
                else:
                    self.assertFalse((site / now).exists(), f"{file}: {now}")

    def test_addresses_keep_their_form(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            site = Path(folder)
            self.make_site(site)
            sitesize.share(site)
            frozen = (site / "0.10.0/guide/porch.html").read_text(encoding="utf-8")
            self.assertIn('src="../../assets/screens/porch.png#zoom"', frozen)
            self.assertIn('content="https://sioul.aurelienpierre.com/assets/screens/porch.png"', frozen)
            self.assertIn('src="/assets/screens/porch.png?v=1"', frozen)
            self.assertEqual((site / "fr/guide/porch.html").read_text(encoding="utf-8"), page(
                '<img src="../../assets/screens/fr/porch.png" srcset="../../assets/screens/fr/porch.png 1x,'
                '../../assets/screens/porch.png 2x">'))
            self.assertEqual((site / "0.2.0/ai/guide/porch.md").read_text(encoding="utf-8"),
                             "![The Porch](../../../assets/screens/porch.png)\n"
                             "Pictures are named <page>.png, as porch.png.\n")
            self.assertEqual((site / "0.2.0/assets/style.css").read_text(encoding="utf-8"),
                             ".x { background: url('../../assets/screens/porch.png'); }")
            # main's own pages already named the copy kept: untouched.
            self.assertEqual((site / "guide/porch.html").read_text(encoding="utf-8"), page(
                '<a href="../assets/screens/porch.png"><img src="../assets/screens/porch.png" alt=""></a>'))
            # A picture found once, and words that only mention a picture's name, stay.
            self.assertIn('src="../assets/screens/old.png"', (site / "0.2.0/guide/old.html").read_text(encoding="utf-8"))
            self.assertEqual(json.loads((site / "0.2.0/search.json").read_text(encoding="utf-8"))["items"][0]["text"],
                             "porch.png")
            # The folders left empty go.
            self.assertFalse((site / "fr/assets").exists())
            self.assertFalse((site / "0.10.0/assets").exists())

    def test_a_site_twice_shared_is_unchanged(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            site = Path(folder)
            self.make_site(site)
            sitesize.share(site)
            snapshot = {path: path.read_bytes() for path in site.rglob("*") if path.is_file()}
            self.assertEqual(sitesize.share(site), {"removed": 0, "bytes": 0, "rewritten": 0})
            self.assertEqual({path: path.read_bytes() for path in site.rglob("*") if path.is_file()}, snapshot)

    def test_the_kept_copy_is_mains_then_the_newest_version(self) -> None:
        self.assertLess(sitesize.rank("assets/a.png"), sitesize.rank("fr/assets/a.png"))
        self.assertLess(sitesize.rank("fr/assets/a.png"), sitesize.rank("0.10.0/assets/a.png"))
        self.assertLess(sitesize.rank("0.10.0/assets/a.png"), sitesize.rank("0.9.0/assets/a.png"))
        self.assertLess(sitesize.rank("0.9.0/assets/a.png"), sitesize.rank("0.9.0/fr/assets/a.png"))

    def test_addresses_outside_the_site_are_left_alone(self) -> None:
        moved = {"assets/a.png": "kept/a.png"}.get
        for text in ('<img src="https://example.org/assets/a.png">', '<img src="data:image/png,a.png">',
                     '<img src="../../assets/a.png">', '"..\\/assets\\/a.png"', "<img src=//cdn/assets/a.png>"):
            self.assertEqual(sitesize.rewrite(text, "guide", sitesize.PICTURE_END, moved), text)
        self.assertEqual(sitesize.rewrite('<img src="../assets/a.png">', "guide", sitesize.PICTURE_END, moved),
                         '<img src="../kept/a.png">')
        self.assertEqual(sitesize.rewrite('<img src="../assets/%61.png">', "guide", sitesize.PICTURE_END, moved),
                         '<img src="../kept/a.png">')


BLANKETS = (
    '<h2 id="blanket-implementations" class="section-header">Blanket Implementations'
    '<a href="#blanket-implementations" class="anchor">§</a></h2><div id="blanket-implementations-list">'
    '<details class="toggle implementors-toggle"><summary><section id="impl-Any-for-T" class="impl">'
    '<h3 class="code-header">impl&lt;T&gt; Any for T<div class="where">where T: \'static</div></h3>'
    '</section></summary><div class="impl-items"><details class="toggle method-toggle"><summary>'
    '<section id="method.type_id" class="method trait-impl"><h4 class="code-header">fn type_id(&amp;self)</h4>'
    '</section></summary><div class="docblock"><p>Gets the <code>TypeId</code> of <code>self</code>.</p></div>'
    '</details></div></details></div>')
RUSTDOC_PAGE = (
    '<!DOCTYPE html><html><body><nav class="sidebar"><h3><a href="#trait-implementations">Trait Implementations</a></h3>'
    '<ul class="block trait-implementation"><li><a href="#impl-Clone-for-Row">Clone</a></li></ul>'
    '<h3><a href="#blanket-implementations">Blanket Implementations</a></h3><ul class="block blanket-implementation">'
    '<li><a href="#impl-Any-for-T" title="Any">Any</a></li></ul></nav><main><div class="width-limiter">'
    '<section id="main-content" class="content"><div class="docblock"><p>A row.</p></div>'
    '<h2 id="trait-implementations" class="section-header">Trait Implementations</h2>'
    '<div id="trait-implementations-list"><section id="impl-Clone-for-Row" class="impl"></section></div>'
    + BLANKETS + '</section></div></main></body></html>')


class TrimmingRustdoc(unittest.TestCase):
    """The Rust reference without the blanket implementations."""

    def test_a_page_loses_its_blanket_implementations_alone(self) -> None:
        trimmed = sitesize.without_blankets(RUSTDOC_PAGE)
        self.assertIsNotNone(trimmed)
        self.assertNotIn("type_id", trimmed)
        self.assertNotIn('href="#impl-Any-for-T"', trimmed)
        self.assertIn('<li><a href="#impl-Clone-for-Row">Clone</a></li>', trimmed)
        self.assertIn('<section id="impl-Clone-for-Row" class="impl"></section></div><h2 id="blanket-implementations"', trimmed)
        self.assertIn("<code>cargo doc</code> lists them.</p></section></div></main></body></html>", trimmed)
        self.assertEqual(trimmed.count("<div"), trimmed.count("</div>"))

    def test_a_page_without_them_or_of_another_shape_is_left(self) -> None:
        self.assertIsNone(sitesize.without_blankets("<html><body><p>No impls.</p></body></html>"))
        unclosed = RUSTDOC_PAGE.replace("</details></div></details></div></section>", "</details></section>")
        self.assertIsNone(sitesize.without_blankets(unclosed))
        moved = RUSTDOC_PAGE.replace('</h2><div id="blanket-implementations-list">',
                                     '</h2><p>a</p><p>b</p><div id="blanket-implementations-list">')
        self.assertIsNone(sitesize.without_blankets(moved))

    def test_the_reference_is_trimmed_and_other_crates_implementors_go(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            rust = Path(folder)
            write(rust, "static.files/main.js", "")
            write(rust, "sioul_core/all.html", "<html></html>")
            write(rust, "sioul_core/struct.Row.html", RUSTDOC_PAGE)
            write(rust, "src/sioul_core/lib.rs.html", RUSTDOC_PAGE)
            write(rust, "trait.impl/core/marker/trait.Send.js", "x" * 1000)
            write(rust, "trait.impl/sioul_core/view/trait.Shown.js", "kept")
            write(rust, "type.impl/alloc/vec/struct.Vec.js", "kept")
            done = sitesize.trim_rustdoc(rust)
            self.assertEqual(done["pages"], 1)
            self.assertEqual(done["implementors_removed"], ["core"])
            self.assertGreater(done["bytes"], 1000)
            self.assertNotIn("type_id", (rust / "sioul_core/struct.Row.html").read_text(encoding="utf-8"))
            # The sources' pages, our crates' implementors and the types' impls stay.
            self.assertEqual((rust / "src/sioul_core/lib.rs.html").read_text(encoding="utf-8"), RUSTDOC_PAGE)
            self.assertTrue((rust / "trait.impl/sioul_core/view/trait.Shown.js").is_file())
            self.assertTrue((rust / "type.impl/alloc/vec/struct.Vec.js").is_file())
            self.assertFalse((rust / "trait.impl/core").exists())

    def test_the_code_pages_give_way_to_links_on_github(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            rust = Path(folder) / "rust"
            repository = Path(folder) / "repository"
            write(repository, "crates/sioul-core/src/view.rs", "pub struct Row;")
            write(repository, "crates/sioul-cli/src/mcp/tools.rs", "fn tools() {}")
            write(rust, "static.files/main.js", "")
            write(rust, "src-files.js", "")
            write(rust, "src/sioul_core/view.rs.html", "<html>the code</html>")
            write(rust, "sioul_core/all.html", "<html></html>")
            write(rust, "sioul_core/view/struct.Row.html",
                  '<a class="src" href="../../src/sioul_core/view.rs.html#12-40">Source</a>'
                  '<a class="src rightside" href="../../src/sioul_core/view.rs.html#7">Source</a>'
                  '<a class="src rightside" href="https://doc.rust-lang.org/1.100.1/src/core/any.rs.html#141">Source</a>'
                  '<a class="src" href="../../src/sioul_core/home/runner/target/out/icon-index.rs.html#1-9">Source</a>'
                  '<a class="src" href="../../src/sioul/mcp/tools.rs.html">Source</a>')
            done = sitesize.trim_rustdoc(rust, "https://github.com/o/r/blob/abc/", repository, {
                "sioul_core": "crates/sioul-core/src", "sioul": "crates/sioul-cli/src"})
            self.assertEqual((rust / "sioul_core/view/struct.Row.html").read_text(encoding="utf-8"),
                             '<a class="src" href="https://github.com/o/r/blob/abc/crates/sioul-core/src/view.rs#L12-L40">Source</a>'
                             '<a class="src rightside" href="https://github.com/o/r/blob/abc/crates/sioul-core/src/view.rs#L7">Source</a>'
                             '<a class="src rightside" href="https://doc.rust-lang.org/1.100.1/src/core/any.rs.html#141">Source</a>'
                             '<a class="src" href="https://github.com/o/r/blob/abc/crates/sioul-cli/src/mcp/tools.rs">Source</a>')
            self.assertFalse((rust / "src").exists())
            self.assertFalse((rust / "src-files.js").exists())
            self.assertEqual(done["pages"], 0)
            self.assertGreater(done["bytes"], 0)

    def test_without_sources_the_code_pages_stay(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            rust = Path(folder)
            write(rust, "static.files/main.js", "")
            write(rust, "src/sioul_core/view.rs.html", "<html>the code</html>")
            link = '<a class="src" href="../../src/sioul_core/view.rs.html#12-40">Source</a>'
            write(rust, "sioul_core/view/struct.Row.html", link)
            sitesize.trim_rustdoc(rust)
            self.assertTrue((rust / "src/sioul_core/view.rs.html").is_file())
            self.assertEqual((rust / "sioul_core/view/struct.Row.html").read_text(encoding="utf-8"), link)
            with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                sitesize.main(["trim-rustdoc", str(rust), "--sources", "https://x/", "--crate", "nothing"])


class Checking(unittest.TestCase):
    """The size check fails over its bound and says what weighs."""

    def make_site(self, site: Path) -> None:
        write(site, "index.html", "x" * 1000)
        write(site, "0.1.0/guide/a.html", "x" * 400_000)
        write(site, "api/rust/b.html", "x" * 600_000)

    def run_check(self, site: Path, bound: int) -> tuple[bool, str, str]:
        out = io.StringIO()
        with tempfile.NamedTemporaryFile("r", suffix=".md") as summary:
            saved = os.environ.get("GITHUB_STEP_SUMMARY")
            os.environ["GITHUB_STEP_SUMMARY"] = summary.name
            try:
                with contextlib.redirect_stdout(out):
                    passed = sitesize.check(site, bound)
            finally:
                if saved is None:
                    del os.environ["GITHUB_STEP_SUMMARY"]
                else:
                    os.environ["GITHUB_STEP_SUMMARY"] = saved
            return passed, out.getvalue(), Path(summary.name).read_text(encoding="utf-8")

    def test_under_the_bound_it_passes_and_lists_the_largest(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            site = Path(folder)
            self.make_site(site)
            passed, said, summary = self.run_check(site, 2)
            self.assertTrue(passed)
            self.assertIn("The site weighs 1.0 MB in 3 files", said)
            lines = said.splitlines()
            folders = lines[lines.index("Largest folders:") + 1:]
            self.assertEqual([line.split()[-1] for line in folders[:4]], ["api/", "api/rust/", "0.1.0/", "0.1.0/guide/"])
            self.assertIn("api/rust/b.html", said)
            self.assertNotIn("::error", said)
            self.assertIn("## The site's size", summary)

    def test_over_the_bound_it_fails_and_says_why(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            site = Path(folder)
            self.make_site(site)
            passed, said, _ = self.run_check(site, 0)
            self.assertFalse(passed)
            self.assertIn("::error title=The site is too heavy::1.0 MB, over the bound of 0 MB", said)

    def test_the_command_exits_with_1_over_the_bound(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            site = Path(folder)
            self.make_site(site)
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(sitesize.main(["check", str(site), "--max-mb", "0"]), 1)
                self.assertEqual(sitesize.main(["check", str(site), "--max-mb", "5"]), 0)


class FrozenGuideOnly(unittest.TestCase):
    """A frozen version is published as its guide; its links to the
    developers' notes lead to main's."""

    def test_assemble_leaves_the_notes_out_and_links_mains(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            site = Path(folder) / "site"
            kept = Path(folder) / "versions"
            write(site, "index.html", "<html></html>")
            write(site, "dev/sharing.html", "<html>main's note</html>")
            write(site, "dev/index.html", "<html>main's notes</html>")
            write(site, "ai/dev/sharing.md", "main's note")
            write(site, "ai/llms.txt", "main's index")
            version = kept / "0.3.0"
            write(version, "version.json", json.dumps({"version": "0.3.0", "date": "2026-12-01"}))
            write(version, "index.html", '<a href="./dev/sharing.html#keys">notes</a> <a href="dev/gone.html">old</a>')
            write(version, "guide/porch.html", '<a href="../dev/sharing.html">the notes</a> <a href="../guide/tasks.html">tasks</a>')
            write(version, "dev/sharing.html", "<html>0.3.0's note</html>")
            write(version, "dev/gone.html", "<html>a note main no longer has</html>")
            write(version, "ai/dev/sharing.md", "0.3.0's note")
            write(version, "ai/llms.txt", "- [Sharing](https://sioul.aurelienpierre.com/0.3.0/ai/dev/sharing.md)\n"
                                          "- [Porch](https://sioul.aurelienpierre.com/0.3.0/ai/guide/porch.md)\n")
            write(version, "ai/guide/porch.md", "The Porch.")
            write(version, "search.json", json.dumps({"config": {"lang": ["en"]}, "items": [
                {"location": "guide/porch.html", "title": "The Porch"},
                {"location": "dev/sharing.html", "title": "Sharing"},
                {"location": "dev/sharing.html#keys", "title": "Keys"}]}))
            write(version, "fr/guide/porch.html", '<a href="../../dev/sharing.html">notes</a>')
            write(version, "fr/search.json", json.dumps({"items": [{"location": "guide/porch.html"}]}))
            with contextlib.redirect_stdout(io.StringIO()):
                versions.assemble(site, kept)
            frozen = site / "0.3.0"
            self.assertFalse((frozen / "dev").exists())
            self.assertFalse((frozen / "ai/dev").exists())
            self.assertTrue((frozen / "ai/guide/porch.md").is_file())
            self.assertEqual((frozen / "index.html").read_text(encoding="utf-8"),
                             '<a href="../dev/sharing.html#keys">notes</a> <a href="../dev/index.html">old</a>')
            self.assertEqual((frozen / "guide/porch.html").read_text(encoding="utf-8"),
                             '<a href="../../dev/sharing.html">the notes</a> <a href="../guide/tasks.html">tasks</a>')
            self.assertEqual((frozen / "fr/guide/porch.html").read_text(encoding="utf-8"),
                             '<a href="../../../dev/sharing.html">notes</a>')
            self.assertEqual((frozen / "ai/llms.txt").read_text(encoding="utf-8"),
                             "- [Sharing](https://sioul.aurelienpierre.com/ai/dev/sharing.md)\n"
                             "- [Porch](https://sioul.aurelienpierre.com/0.3.0/ai/guide/porch.md)\n")
            index = json.loads((frozen / "search.json").read_text(encoding="utf-8"))
            self.assertEqual(index["config"], {"lang": ["en"]})
            self.assertEqual([item["location"] for item in index["items"]], ["guide/porch.html"])
            # The branch's copy is untouched.
            self.assertTrue((version / "dev/sharing.html").is_file())
            self.assertEqual([entry["version"] for entry in json.loads((site / "versions.json").read_text())],
                             ["main", "0.3.0"])

    def test_only_the_newest_patch_of_a_version_is_published(self) -> None:
        """Every X.Y once, its newest; the addresses of the others open the
        same page of it, or its first page; the branch keeps them all."""
        self.assertEqual(versions.newest_patches(["0.2.9", "0.2.10", "0.1.0", "1.2.0"]),
                         {"0.2.9": "0.2.10", "0.2.10": "0.2.10", "0.1.0": "0.1.0", "1.2.0": "1.2.0"})
        with tempfile.TemporaryDirectory() as folder:
            site, kept = Path(folder) / "site", Path(folder) / "versions"
            write(site, "index.html", "<html></html>")
            write(site, "dev/index.html", "<html>main's notes</html>")
            for name in ["0.2.9", "0.2.10", "0.3.0"]:
                write(kept / name, "version.json", json.dumps({"version": name, "date": "2026-12-01"}))
                write(kept / name, "index.html", f"<html>{name}</html>")
                write(kept / name, "guide/tasks.html", f"<html>{name}'s tasks</html>")
            write(kept / "0.2.9", "fr/guide/gone.html", "<html>a page 0.2.10 no longer has</html>")
            write(kept / "0.2.9", "dev/sharing.html", "<html>a note</html>")
            write(kept / "0.2.9", "assets/big.png", "a picture")
            with contextlib.redirect_stdout(io.StringIO()):
                versions.assemble(site, kept)
            self.assertEqual([entry["version"] for entry in json.loads((site / "versions.json").read_text())],
                             ["main", "0.3.0", "0.2.10"])
            here = "https://sioul.aurelienpierre.com/"
            for page, to in {"index.html": "0.2.10/index.html", "guide/tasks.html": "0.2.10/guide/tasks.html",
                             "fr/guide/gone.html": "0.2.10/fr/", "dev/sharing.html": "dev/index.html"}.items():
                self.assertIn(f"url={here}{to}\"", (site / "0.2.9" / page).read_text(encoding="utf-8"))
            self.assertFalse((site / "0.2.9/assets").exists())
            self.assertEqual((kept / "0.2.9/guide/tasks.html").read_text(encoding="utf-8"), "<html>0.2.9's tasks</html>")


if __name__ == "__main__":
    unittest.main(verbosity=1)
