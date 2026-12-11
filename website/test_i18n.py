#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
"""Tests of website/i18n.py, the website's translations through gettext catalogs.

    python3 website/test_i18n.py

Python 3.11 or newer; the catalog tests also need polib and gettext's msgmerge
and msgcat, and are skipped without them (the website workflow has both).
"""
from __future__ import annotations

import importlib.util
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import i18n  # noqa: E402

HAS_POLIB = importlib.util.find_spec("polib") is not None
HAS_GETTEXT = all(shutil.which(tool) for tool in ("msgmerge", "msgcat", "msgfmt"))

# A page with each construct the guide uses.
SAMPLE = '''---
title: "A page: with a colon"
description: What this page says, in one line.
---

# The sample page {#sample}

A paragraph with a [link](other.md#anchor), **bold** words and `code`,
going on lazily on a second line.

## A heading without an id

- An item.
- An item with a list under it:
    - a nested item;
    - another one.

    A paragraph inside the item.

1. A numbered item.

!!! note "A note's title"
    The note's body, with a [note on the developers' side](../dev/research/README.md).

    - an item inside the note.

| What | Kept | Note |
|---|---|---|
| Tasks | 20 days | — |
| Events | ✓ | ?¹ |

<figure markdown>
  ![A picture](../assets/screens/porch.png){ loading=lazy }
  <figcaption>What the picture shows.</figcaption>
</figure>

<figcaption>Alone on its line.</figcaption>

<span id="old-anchor"></span>A paragraph after an anchor of its own.

```
sioul docs --search words
```

## A heading without an id
'''


class Cutting(unittest.TestCase):
    def test_every_page_comes_back_byte_for_byte(self):
        pages = [i18n.DOCS / p for p in i18n.english_pages()]
        translated = sorted((i18n.WEBSITE / "fr" / "docs").rglob("*.md"))
        self.assertGreater(len(pages), 10)
        for path in pages + [p for p in translated if "assets" not in p.parts]:
            text = path.read_text(encoding="utf-8")
            with self.subTest(page=str(path.relative_to(i18n.WEBSITE))):
                self.assertEqual(i18n.rebuild(i18n.cut(text)), text)

    def test_the_sample_comes_back_and_without_a_last_newline_too(self):
        self.assertEqual(i18n.rebuild(i18n.cut(SAMPLE)), SAMPLE)
        self.assertEqual(i18n.rebuild(i18n.cut(SAMPLE.rstrip("\n"))), SAMPLE.rstrip("\n"))

    def test_each_construct_is_cut_as_it_should(self):
        messages = i18n.cut(SAMPLE).messages()
        by_text = {m.text: m for m in messages}
        self.assertEqual(by_text["A page: with a colon"].ctx, "front:title")
        self.assertTrue(by_text["A page: with a colon"].quoted)
        self.assertEqual(by_text["What this page says, in one line."].ctx, "front:description")
        heading = by_text["The sample page"]
        self.assertEqual((heading.kind, heading.attrs), ("heading", " {#sample}"))
        self.assertIn("A paragraph with a [link](other.md#anchor), **bold** words and `code`,\ngoing on lazily on a second line.", by_text)
        self.assertEqual(by_text["a nested item;"].kind, "item")
        self.assertEqual(by_text["a nested item;"].indent, "    ")
        self.assertEqual(by_text["A paragraph inside the item."].indent, "    ")
        self.assertEqual(by_text["A note's title"].kind, "title")
        self.assertEqual(by_text["an item inside the note."].indent, "    ")
        self.assertEqual(by_text["20 days"].ctx, "column: Kept")
        self.assertEqual(by_text["Kept"].ctx, "table: What")
        # A picture and its caption, on two lines, are one message (the picture's words are read too).
        picture = next(m for m in messages if "What the picture shows." in m.text)
        self.assertTrue(picture.text.strip().startswith("![A picture](../assets/screens/porch.png)"))
        self.assertEqual(by_text["Alone on its line."].kind, "caption")
        self.assertEqual(by_text["A paragraph after an anchor of its own."].kind, "paragraph")
        self.assertEqual(by_text["sioul docs --search words"].kind, "code")
        # Marks alone, markup and pictures' paths stay in the skeleton.
        for text in ("—", "✓", "?¹", "<figure markdown>"):
            self.assertNotIn(text, by_text)
        self.assertFalse(any("{#" in m.text for m in messages))


def table_of(pairs: dict) -> dict:
    return {(None, en): (tr, False) for en, tr in pairs.items()}


class Making(unittest.TestCase):
    def setUp(self):
        self.messages = i18n.cut(SAMPLE).messages()
        self.all_translated = {m.key(): ("FR " + m.text, False) for m in self.messages}

    def test_a_translated_page_keeps_ids_and_adds_the_english_ones(self):
        out, stats = i18n.make(SAMPLE, self.all_translated, "fr", "guide/sample.md")
        self.assertEqual(stats["english"], 0)
        self.assertIn("# FR The sample page {#sample}", out)
        # Two headings alike get the toc's anchors: the second one _1.
        self.assertIn("## FR A heading without an id {#a-heading-without-an-id}", out)
        self.assertIn("## FR A heading without an id {#a-heading-without-an-id_1}", out)
        self.assertNotIn("Traduction en cours", out)
        self.assertIn('title: "FR A page: with a colon"', out)

    def test_links_to_the_developers_notes_go_to_the_english_site(self):
        out, _ = i18n.make(SAMPLE, self.all_translated, "fr", "guide/sample.md")
        self.assertIn("](https://sioul.aurelienpierre.com/dev/research/index.html)", out)
        self.assertIn("](other.md#anchor)", out)

    def test_a_fuzzy_or_missing_message_shows_in_english_with_the_notice(self):
        table = dict(self.all_translated)
        first = next(m for m in self.messages if m.text == "An item.")
        table[first.key()] = ("FR stale", True)
        del table[(None, "A numbered item.")]
        out, stats = i18n.make(SAMPLE, table, "fr", "guide/sample.md")
        self.assertEqual(stats["english"], 2)
        self.assertNotIn("FR stale", out)
        self.assertIn(first.text, out)
        self.assertIn('!!! info "Traduction en cours"', out)
        self.assertLess(out.index("{#sample}"), out.index("Traduction en cours"))

    def test_a_page_under_the_threshold_is_whole_in_english(self):
        table = {m.key(): ("FR " + m.text, False) for m in self.messages[:3]}
        out, stats = i18n.make(SAMPLE, table, "fr", "guide/sample.md")
        self.assertTrue(stats["whole"])
        self.assertNotIn("FR ", out.replace("Traduction en cours", ""))
        self.assertIn("elle est affichée en anglais", out)

    def test_legal_pages_carry_their_note_after_the_title(self):
        text = "# Privacy policy\n\n*Last updated.*\n"
        page = i18n.for_translation(text, "privacy.md")
        note = page.messages()[1]
        self.assertEqual((note.kind, note.ctx), ("note", i18n.NOTE_CONTEXT))
        table = {m.key(): ("FR " + m.text, False) for m in page.messages()}
        out, _ = i18n.make(text, table, "fr", "privacy.md")
        self.assertEqual(out, "# FR Privacy policy {#privacy-policy}\n\nFR " + i18n.NOTES["privacy.md"] + "\n\nFR *Last updated.*\n")
        # The English page itself never shows it.
        self.assertEqual(i18n.rebuild(i18n.cut(text)), text)

    def test_slugify_is_python_markdown_s(self):
        try:
            from markdown.extensions.toc import slugify
        except ImportError:
            self.skipTest("Python-Markdown is not installed (Zensical brings it)")
        for page in i18n.english_pages():
            for m in i18n.cut((i18n.DOCS / page).read_text(encoding="utf-8")).messages():
                if m.kind == "heading":
                    text = i18n.heading_text(m.text)
                    self.assertEqual(i18n.slugify(text), slugify(text, "-"), text)


@unittest.skipUnless(HAS_POLIB and HAS_GETTEXT, "needs polib and gettext's tools")
class Catalogs(unittest.TestCase):
    def setUp(self):
        self.folder = Path(tempfile.mkdtemp())

    def tearDown(self):
        shutil.rmtree(self.folder)

    def test_our_reader_reads_what_polib_writes(self):
        import polib
        page = i18n.cut(SAMPLE)
        po = i18n.catalog(page, "docs/sample.md", "fr")
        for k, entry in enumerate(po):
            entry.msgstr = 'FR "quoted" \\ back\tslash ' + entry.msgid if k % 3 else ""
            if k % 5 == 1:
                entry.flags.append("fuzzy")
        path = self.folder / "sample.po"
        i18n.save(po, path)
        ours = i18n.read_catalog(path)
        theirs = {(e.msgctxt, e.msgid): (e.msgstr, "fuzzy" in e.flags) for e in polib.pofile(str(path)) if not e.obsolete}
        self.assertEqual(ours, theirs)

    def test_a_seed_pairs_a_page_translated_by_hand_and_keeps_a_review(self):
        english = i18n.cut(SAMPLE)
        translated_text = SAMPLE.replace("A paragraph after an anchor of its own.", "Un paragraphe après son ancre.")
        before = None
        po, stats = i18n.seed(english, i18n.cut(translated_text), "docs/sample.md", "fr", before, translated_text)
        self.assertEqual(stats["unpaired"], 0)
        entry = next(e for e in po if e.msgid == "A paragraph after an anchor of its own.")
        self.assertEqual(entry.msgstr, "Un paragraphe après son ancre.")
        # A reviewer's translation of two blocks, still word for word in the page, is kept on a new seed.
        path = self.folder / "sample.po"
        entry.msgstr = "Un paragraphe après son ancre.\n\nEt un autre."
        entry.tcomment = "review: two blocks"
        i18n.save(po, path)
        translated_text = translated_text.replace("Un paragraphe après son ancre.", "Un paragraphe après son ancre.\n\nEt un autre.")
        before = {(e["msgctxt"], e["msgid"]): e for e in i18n.parse_catalog(path)}
        po, stats = i18n.seed(english, i18n.cut(translated_text), "docs/sample.md", "fr", before, translated_text)
        entry = next(e for e in po if e.msgid == "A paragraph after an anchor of its own.")
        self.assertEqual(entry.msgstr, "Un paragraphe après son ancre.\n\nEt un autre.")
        self.assertEqual(entry.tcomment, "review: two blocks")
        self.assertEqual(stats["left out"], [])

    def test_an_english_edit_turns_its_translation_fuzzy_and_fill_clears_it(self):
        import json
        import subprocess
        english = self.folder / "en.md"
        english.write_text(SAMPLE, encoding="utf-8")
        po = i18n.catalog(i18n.cut(SAMPLE), "docs/sample.md", "fr")
        for entry in po:
            entry.msgstr = "FR " + entry.msgid
        catalog = self.folder / "fr.po"
        i18n.save(po, catalog)
        edited = SAMPLE.replace("going on lazily on a second line.", "going on lazily on a second line, edited.")
        pot = self.folder / "en.pot"
        i18n.catalog(i18n.cut(edited), "docs/sample.md").save(str(pot))
        subprocess.run(["msgmerge", "--quiet", "--previous", "--no-wrap", "--update", "--backup=none", str(catalog), str(pot)], check=True)
        table = i18n.read_catalog(catalog)
        self.assertEqual(sum(1 for _, fuzzy in table.values() if fuzzy), 1)
        out, stats = i18n.make(edited, table, "fr", "guide/sample.md")
        self.assertEqual(stats["english"], 1)
        self.assertIn("going on lazily on a second line, edited.", out)
        work = i18n.todo(str(catalog), [])
        self.assertEqual(len(work), 1)
        self.assertIn("second line.", work[0]["english_before"])
        self.assertTrue(work[0]["translation_before"].startswith("FR "))
        answers = self.folder / "answers.jsonl"
        answers.write_text(json.dumps({"context": None, "english": work[0]["english"], "translation": "FR nouveau"}) + "\n", encoding="utf-8")
        i18n.fill(str(catalog), str(answers))
        table = i18n.read_catalog(catalog)
        self.assertFalse(any(fuzzy for _, fuzzy in table.values()))
        self.assertEqual(i18n.make(edited, table, "fr", "guide/sample.md")[1]["english"], 0)

    def test_check_finds_what_would_break_a_page(self):
        cases = [
            ("See [Rules](rules.md).", "Voir [Règles](regles.md).", "links inside the site"),
            ("Run `sioul docs`.", "Lancez sioul docs.", "` marks"),
            ("A heading", "Un titre {#un-titre}", "heading id"),
            ("A <kbd>key</kbd>.", "Une touche.", "HTML tags"),
        ]
        for en, tr, said in cases:
            errors, _, _ = i18n.problems(en, tr, "paragraph", [])
            self.assertTrue(any(said in e for e in errors), (en, errors))
        errors, words, _ = i18n.problems("Always <topic> here, of this type.", "Toujours <thème> ici, de ce genre.", "paragraph",
                                         [("type", "type", ["genre"])])
        self.assertEqual(errors, [])
        self.assertTrue(any("genre" in w for w in words))


if __name__ == "__main__":
    unittest.main(verbosity=1)
