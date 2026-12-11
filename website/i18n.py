#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
"""The website's translations, through gettext catalogs (docs/translating.md).

The English page (website/docs/…) is the only source of a page. It is cut into
a skeleton (markup, heading ids, pictures' paths, indentation) and messages
(the text people read): one message per paragraph, list item, heading text,
table cell, admonition title, figure caption, code block, and front-matter
title or description. Each language keeps one catalog per page
(website/po/LANG/guide/rules.po). The skeleton never enters a catalog, so a
translation cannot break a table, an admonition, an id or a picture; and the
page comes back byte for byte when nothing is translated.

Making the pages (Python 3.11 or newer alone; build.sh and the command line's
build.rs run it):
  i18n.py pages LANG [--into DIR]     every page of LANG, into website/LANG/docs/ (or
                                      DIR): English where a message is not translated
                                      yet, or changed since, with a notice saying so

Translating (these need polib, pip install polib==1.2.0, and gettext's msgmerge):
  i18n.py update [LANG…]              after an English edit: each catalog takes the
                                      English as it is now; changed English turns
                                      fuzzy, with its old English kept beside it
  i18n.py todo LANG.po [GLOSSARY.tsv] the work left in one catalog, as JSON lines
  i18n.py fill LANG.po ANSWERS.jsonl  takes translations back in, clearing their marks
  i18n.py check [GLOSSARY.tsv] LANG.po…  per catalog: translated, to review,
                                      untranslated; then the errors (they would break
                                      a page: exit 1), glossary notes and looks
  i18n.py glossary LANG               writes website/po/glossary-LANG.tsv from the
                                      glossary page's catalog
  i18n.py ci LANG                     the website workflow's checks (pages.yml)

The cutter's own commands:
  i18n.py list                        the English pages that are translated
  i18n.py roundtrip PAGE.md…          each page cut and put back together, byte for byte
  i18n.py pot EN.md OUT.pot           one page's messages (a template)
  i18n.py seed EN.md TRANSLATED.md OUT.po  pairs a page translated by hand with the
                                      English, block by block (website/switch-to-po.sh)
"""
from __future__ import annotations

import difflib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unicodedata
from dataclasses import dataclass, field
from pathlib import Path

WEBSITE = Path(__file__).resolve().parent
DOCS = WEBSITE / "docs"
PO = WEBSITE / "po"
SITE = "https://sioul.aurelienpierre.com/"

# A page under this share of translated messages is shown whole in English,
# with the notice: no page mixes languages sentence by sentence at the start.
THRESHOLD = 0.5

# ---------------------------------------------------------------------------
# Cutting a page into skeleton and messages
# ---------------------------------------------------------------------------


@dataclass(eq=False)
class Msg:
    text: str          # the English text, as in the page
    kind: str          # paragraph, item, heading, cell, title, caption, html, code, note, front:KEY
    line: int          # 1-based line in the page
    sig: str = ""      # what must match between English and a translation when seeding
    indent: str = ""   # the block's indentation, given back to a message's later lines
    quoted: bool = False  # a front-matter value written between double quotes
    attrs: str | None = None  # a heading's { #id .class }, None for other messages
    ctx: str | None = None    # gettext's msgctxt: a front-matter key, a table cell's column

    def key(self):
        return (self.ctx, self.text)


@dataclass
class Page:
    parts: list = field(default_factory=list)   # str (skeleton) or Msg

    def add(self, part):
        if isinstance(part, str) and self.parts and isinstance(self.parts[-1], str):
            self.parts[-1] += part
        else:
            self.parts.append(part)

    def messages(self):
        return [p for p in self.parts if isinstance(p, Msg)]


HEADING = re.compile(r"^(#{1,6}[ \t]+)(.*?)([ \t]+\{[^{}]*\})?[ \t]*$")
ITEM = re.compile(r"^([-*+]|\d+[.)]|:)([ \t]+)(.*)$")
ADMONITION = re.compile(r'^(!!!|\?\?\?\+?)([ \t]+[\w-]+(?:[ \t]+[\w-]+)*)(?:([ \t]+")(.*)("))?[ \t]*$')
FENCE = re.compile(r"^(`{3,}|~{3,})")
TAG_LINE = re.compile(r"^</?[A-Za-z][^>]*>$|^<!--.*-->$|^-{3,}$|^\*{3,}$")
LEADING_TAGS = re.compile(r"^((?:<span id=\"[^\"]*\"></span>)+)(.*)$")
INLINE_ELEMENT = re.compile(r"^(<(figcaption|a)\b[^>]*>)(.*)(</\2>)$")
FRONT_KEYS = ("title", "description")
LETTER = re.compile(r"[^\W\d_]", re.UNICODE)
# A cell of marks alone (✓, ✗, ?, a footnote's number) stays in the skeleton.
CELL_SYMBOLS = re.compile(r"^[\s—–\-✓✗?⁰¹²³⁴⁵⁶⁷⁸⁹]*$")

DEV_LINK = re.compile(r"\]\(((?:\.\./)*)dev/([^)\s#]+)\.md(#[^)\s]*)?\)")
DEV_URL = re.compile(re.escape(SITE) + r"dev/([^)\s#]+)\.html")
LINK_TARGETS = re.compile(r"\]\(([^)\s]+)")
# HTML elements a page may hold inline; a placeholder such as <topic> is not one.
HTML_TAGS = "a|abbr|b|br|code|del|details|div|em|figcaption|figure|i|img|ins|kbd|mark|p|s|small|span|strong|sub|summary|sup|u"


def neutral(target: str) -> str:
    """A link target as the English page writes it: the developers' notes and pictures by one name."""
    target = re.sub(r"^(?:\.\./)*dev/(.+)\.md", r"DEV:\1", target)
    target = DEV_URL.sub(r"DEV:\1", target)
    target = re.sub(r"^DEV:((?:.*/)?)(?:README|index)(?=$|#)", r"DEV:\1index", target)
    return re.sub(r"assets/screens/[a-z]{2}/", "assets/screens/", target)


def outside(target: str) -> bool:
    return bool(re.match(r"[a-z][a-z0-9+.-]*:", target))


def signature(text: str) -> str:
    """What a faithful translation keeps: its links inside the site, and as many links out of it
    (those may lead to a page in the reader's language)."""
    targets = LINK_TARGETS.findall(text)
    inside = sorted(neutral(t) for t in targets if not outside(t) or t.startswith(SITE + "dev/"))
    return "|".join(inside + ["out:%d" % sum(1 for t in targets if outside(t) and not t.startswith(SITE + "dev/"))])


def cut(text: str) -> Page:
    """The page as skeleton and messages; rebuild(cut(text)) == text."""
    page = Page()
    lines = text.split("\n")
    if text.endswith("\n"):
        lines = lines[:-1]
    start = 0
    # Front matter: title and description are messages, the rest is skeleton.
    if lines and lines[0] == "---":
        end = next((i for i in range(1, len(lines)) if lines[i] == "---"), None)
        if end is not None:
            page.add("---\n")
            for i in range(1, end):
                m = re.match(r"^(%s)(:[ \t]*)(\"?)(.*?)(\"?)$" % "|".join(FRONT_KEYS), lines[i])
                if m and m.group(4):
                    key, colon, q1, value, q2 = m.groups()
                    if q1 and q2:
                        value = value.replace('\\"', '"')
                    else:
                        # Unquoted: a quote mark at either end is text.
                        value, q1, q2 = q1 + value + q2, "", ""
                    page.add(key + colon + q1)
                    page.add(Msg(value, "front:" + key, i + 1, "front:" + key, quoted=bool(q1), ctx="front:" + key))
                    page.add(q2 + "\n")
                else:
                    page.add(lines[i] + "\n")
            page.add("---\n")
            start = end + 1
    cut_block(page, lines[start:], start + 1, "")
    # split("\n") then "\n".join: the last line has no newline of its own.
    if page.parts and isinstance(page.parts[-1], str) and page.parts[-1].endswith("\n") and not text.endswith("\n"):
        page.parts[-1] = page.parts[-1][:-1]
    return page


def indented(line: str) -> bool:
    return line.startswith("    ") or line.startswith("\t")


def cut_block(page: Page, lines: list[str], first: int, indent: str) -> None:
    """Cut LINES (already stripped of INDENT) into PAGE; FIRST is the first line's number."""
    i = 0
    n = len(lines)
    while i < n:
        line = lines[i]
        number = first + i
        if line.strip() == "":
            page.add(indent.rstrip() + "\n" if line == "" else indent + line + "\n")
            i += 1
            continue
        # Code: the fences stay; what is between them is one message (its comments and
        # placeholders may be translated; left untranslated, it stays as in English).
        m = FENCE.match(line)
        if m:
            fence = m.group(1)
            page.add(indent + line + "\n")
            j = i + 1
            while j < n and not lines[j].startswith(fence):
                j += 1
            body = lines[i + 1 : j]
            if body and LETTER.search("\n".join(body)):
                page.add(indent)
                page.add(Msg("\n".join(body), "code", number + 1, "code", indent))
                page.add("\n")
            else:
                for b in body:
                    page.add(indent + b + "\n")
            if j < n:
                page.add(indent + lines[j] + "\n")
            i = j + 1
            continue
        # Indented content (a list item's body, an admonition's body): a block of its own.
        if indented(line):
            j = i
            block = []
            while j < n and (indented(lines[j]) or lines[j].strip() == ""):
                if lines[j].strip() == "" and (j + 1 >= n or not indented(lines[j + 1])):
                    break
                block.append(lines[j][4:] if lines[j].startswith("    ") else lines[j][1:] if lines[j].startswith("\t") else lines[j])
                j += 1
            cut_block(page, block, number, indent + ("    " if line.startswith("    ") else "\t"))
            i = j
            continue
        # Headings: the text is the message, the marks and the {#id} stay.
        m = HEADING.match(line)
        if m:
            hashes, title, attrs = m.group(1), m.group(2), m.group(3) or ""
            page.add(indent + hashes)
            page.add(Msg(title, "heading", number, "h%d" % len(hashes.strip()), attrs=attrs))
            page.add("\n")
            i += 1
            continue
        # Admonitions: the title is a message; the body follows, indented.
        m = ADMONITION.match(line)
        if m:
            marks, kind, q1, title, q2 = m.groups()
            page.add(indent + marks + kind)
            if title:
                page.add(q1)
                page.add(Msg(title, "title", number, "admonition" + kind.strip()))
                page.add(q2)
            page.add("\n")
            i += 1
            continue
        # Lines of markup alone.
        if TAG_LINE.match(line.strip()) and not INLINE_ELEMENT.match(line.strip()):
            page.add(indent + line + "\n")
            i += 1
            continue
        # Tables: one message per cell; the pipes and the |---| row stay.
        if line.lstrip().startswith("|"):
            header = [c.strip() for c in split_cells(line)]
            k = 0
            while i < n and lines[i].lstrip().startswith("|"):
                cut_row(page, lines[i], first + i, indent, header if k else None)
                i += 1
                k += 1
            continue
        # A paragraph or a list item, with its lazy continuation lines.
        j = i + 1
        while j < n and lines[j].strip() != "" and not ITEM.match(lines[j]) and not HEADING.match(lines[j]) \
                and not indented(lines[j]) and not lines[j].lstrip().startswith("|") \
                and not TAG_LINE.match(lines[j].strip()) and not FENCE.match(lines[j]):
            j += 1
        cut_paragraph(page, lines[i:j], number, indent)
        i = j


def cut_row(page: Page, line: str, number: int, indent: str, header: list[str] | None) -> None:
    """One table row: each cell that says something is a message, its context the column's heading
    (French agrees "kept" with the column's noun: gardées for tasks, gardés for events)."""
    cells = split_cells(line)
    if all(re.fullmatch(r"\s*:?-{2,}:?\s*", c) for c in cells[1:-1]):
        page.add(indent + line + "\n")
        return
    page.add(indent)
    for k, cell in enumerate(cells):
        if k > 0:
            page.add("|")
        stripped = cell.strip(" \t")   # not a no-break space: French puts one before ? and !
        if stripped and not CELL_SYMBOLS.match(stripped) and 0 < k < len(cells) - 1:
            page.add(cell[: len(cell) - len(cell.lstrip(" \t"))])
            if header:
                column = header[k] if k < len(header) and header[k] else None
                ctx = ("column: " + column) if column else None
            else:
                # A heading of a column: its table's first heading tells two tables apart.
                ctx = "table: " + cells[1].strip(" \t")
            page.add(Msg(stripped, "cell", number, "cell" + signature(stripped), ctx=ctx))
            page.add(cell[len(cell.rstrip(" \t")):])
        else:
            page.add(cell)
    page.add("\n")


def split_cells(line: str) -> list[str]:
    """The cells of a table row, split on pipes outside `code` and not escaped."""
    cells, current, in_code = [], "", False
    k = 0
    while k < len(line):
        c = line[k]
        if c == "\\" and k + 1 < len(line):
            current += line[k : k + 2]
            k += 2
            continue
        if c == "`":
            in_code = not in_code
        if c == "|" and not in_code:
            cells.append(current)
            current = ""
        else:
            current += c
        k += 1
    cells.append(current)
    return cells


def cut_paragraph(page: Page, chunk: list[str], number: int, indent: str) -> None:
    first = chunk[0]
    prefix = ""
    kind = "paragraph"
    m = ITEM.match(first)
    if m:
        prefix = m.group(1) + m.group(2)
        first = m.group(3)
        kind = "item"
    m = LEADING_TAGS.match(first)
    if m:
        prefix += m.group(1)
        first = m.group(2)
    suffix = ""
    if len(chunk) == 1 and not prefix:
        m = INLINE_ELEMENT.match(first.strip())
        if m:
            prefix, first, suffix = first[: len(first) - len(first.lstrip())] + m.group(1), m.group(3), m.group(4)
            kind = "caption" if m.group(2) == "figcaption" else "html"
    text = "\n".join([first] + chunk[1:])
    page.add(indent + prefix)
    if text.strip() and LETTER.search(text):
        page.add(Msg(text, kind, number, kind + signature(text), indent))
    else:
        page.add(text)
    page.add(suffix + "\n")


# ---------------------------------------------------------------------------
# Putting a page back together
# ---------------------------------------------------------------------------


def rebuild(page: Page, translate=lambda m: m.text) -> str:
    out = []
    for part in page.parts:
        if isinstance(part, str):
            out.append(part)
            continue
        text = translate(part)
        if part.quoted:
            text = text.replace('"', '\\"')
        elif part.kind.startswith("front:") and text != part.text and re.search(r': |^[\'"&*!|>%@`{\[]| #', text):
            text = '"' + text.replace('"', '\\"') + '"'   # a translation that YAML would misread
        # A message on several lines keeps the indentation of the block it sits in.
        out.append(text.replace("\n", "\n" + part.indent) if part.indent else text)
        if part.attrs:
            out.append(part.attrs)   # a heading's { #id }, kept out of its message
    return "".join(out)


# ---------------------------------------------------------------------------
# What a translated page holds beyond the English: notes for translations only
# ---------------------------------------------------------------------------

# Legal pages: a sentence after the title, in translations only, saying that
# the English text prevails. A message of the page's catalog like any other.
NOTES = {
    "privacy.md": "This page translates Sioul's privacy policy; in case of doubt, the "
                  "[English version](https://sioul.aurelienpierre.com/privacy.html) prevails.",
    "terms.md": "This page translates Sioul's terms of use; in case of doubt, the "
                "[English version](https://sioul.aurelienpierre.com/terms.html) prevails.",
}
NOTE_CONTEXT = "translations only: after the title"


def for_translation(text: str, page: str) -> Page:
    """The English page as translations cut it: the page, plus its translation note, if any."""
    cut_page = cut(text)
    note = NOTES.get(page)
    if note:
        for k, part in enumerate(cut_page.parts):
            if isinstance(part, Msg) and part.kind == "heading" and part.sig == "h1":
                after = cut_page.parts[k + 1] if k + 1 < len(cut_page.parts) else ""
                if isinstance(after, str) and after.startswith("\n\n"):
                    msg = Msg(note, "note", part.line, "paragraph" + signature(note), ctx=NOTE_CONTEXT)
                    cut_page.parts[k + 1 : k + 2] = ["\n\n", msg, "\n\n" + after[2:]]
                break
    return cut_page


def page_name(path: Path | str) -> str:
    """A page's path under its docs/ folder (guide/rules.md), for notes and links."""
    parts = Path(path).resolve().parts
    if "docs" in parts:
        k = len(parts) - 1 - parts[::-1].index("docs")
        return "/".join(parts[k + 1 :])
    return Path(path).name


def english_pages() -> list[str]:
    """Every English page that is translated: the site's pages, without the developers' notes."""
    return sorted(p.relative_to(DOCS).as_posix() for p in DOCS.rglob("*.md")
                  if p.relative_to(DOCS).parts[0] != "dev")


def catalog_path(lang: str, page: str) -> Path:
    return PO / lang / (page[:-3] + ".po")


# ---------------------------------------------------------------------------
# Anchors, links and pictures of a translated page
# ---------------------------------------------------------------------------


def slugify(value: str, separator: str = "-") -> str:
    """The anchor Python-Markdown's toc gives a heading (its slugify, unicode=False)."""
    value = unicodedata.normalize("NFKD", value).encode("ascii", "ignore").decode("ascii")
    value = re.sub(r"[^\w\s-]", "", value).strip().lower()
    return re.sub(r"[%s\s]+" % separator, separator, value)


def heading_text(text: str) -> str:
    """A heading's words as the reader sees them: no emphasis or code marks, a link's words alone."""
    return re.sub(r"[*_`]", "", re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", text))


def add_heading_ids(page: Page) -> None:
    """Headings keep the English page's anchors, so that page.md#anchor works in every language:
    a heading without an id gets the one Zensical gives the English heading (with _1, _2 for a
    second and a third alike, as the toc does)."""
    used = set()
    for part in page.messages():
        if part.kind == "heading" and part.attrs:
            found = re.search(r"#([\w-]+)", part.attrs)
            if found:
                used.add(found.group(1))
    for part in page.messages():
        if part.kind == "heading" and not part.attrs:
            base = slugify(heading_text(part.text)) or "_"
            anchor, k = base, 0
            while anchor in used:
                k += 1
                anchor = f"{base}_{k}"
            used.add(anchor)
            part.attrs = " {#%s}" % anchor


def localise_links(text: str, page: str) -> str:
    """Links to the developers' notes, which exist in English only, become addresses on the English site."""
    def absolute(m):
        ups, path, anchor = m.group(1), m.group(2), m.group(3) or ""
        base = page.split("/")[:-1]
        base = base[: len(base) - len(ups) // 3]
        path = re.sub(r"(^|/)README$", r"\1index", path)
        return "](" + SITE + "/".join(base + ["dev", path]) + ".html" + anchor + ")"
    return DEV_LINK.sub(absolute, text)


def localise_pictures(text: str, page: str, lang: str) -> str:
    """A picture under assets/screens/ becomes the language's own (assets/screens/fr/…) when that file exists."""
    folder = (DOCS / page).parent

    def swap(m):
        path = m.group(0)
        local = path.replace("assets/screens/", f"assets/screens/{lang}/", 1)
        return local if (folder / local).resolve().is_file() else path
    return re.sub(r"(?:\.\./)*assets/screens/(?!%s/)[^\s)\"']+" % lang, swap, text)


# ---------------------------------------------------------------------------
# Reading a catalog (no polib needed: the pages are made with Python alone)
# ---------------------------------------------------------------------------

ESCAPES = {"n": "\n", "t": "\t", "r": "\r", '"': '"', "\\": "\\", "a": "\a", "b": "\b", "f": "\f", "v": "\v"}


def unquote(s: str) -> str:
    s = s.strip()
    if len(s) < 2 or s[0] != '"' or s[-1] != '"':
        raise ValueError(f"not a quoted string: {s[:40]!r}")
    return re.sub(r"\\(.)", lambda m: ESCAPES.get(m.group(1), m.group(0)), s[1:-1])


def parse_catalog(path: Path) -> list[dict]:
    """A catalog's live entries, each {msgctxt, msgid, msgstr, fuzzy, kind, note}, the header left out;
    ValueError, saying where, when it does not parse."""
    entries = []
    current: dict = {}
    state = {"fuzzy": False, "kind": "", "field": None, "note": ""}

    def close():
        if current.get("msgid"):
            entries.append({"msgctxt": current.get("msgctxt"), "msgid": current["msgid"],
                            "msgstr": current.get("msgstr", ""), "fuzzy": state["fuzzy"], "kind": state["kind"],
                            "note": state["note"]})
        current.clear()
        state.update(fuzzy=False, kind="", field=None, note="")

    for number, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        line = raw.strip()
        try:
            if not line:
                close()
            elif line.startswith("#~"):
                continue   # obsolete: English that is gone
            elif line.startswith("#"):
                if "msgstr" in current:
                    close()
                if line.startswith("# ") or line == "#":
                    state["note"] = (state["note"] + "\n" if state["note"] else "") + line[2:]
                elif line.startswith("#,"):
                    state["fuzzy"] = "fuzzy" in [f.strip() for f in line[2:].split(",")]
                elif line.startswith("#."):
                    state["kind"] = line[2:].strip()
            elif line.startswith('"'):
                if state["field"] is None:
                    raise ValueError("a string outside an entry")
                current[state["field"]] += unquote(line)
            else:
                keyword, _, rest = line.partition(" ")
                if keyword not in ("msgctxt", "msgid", "msgstr"):
                    raise ValueError(f"unknown keyword {keyword!r}")
                if keyword in current or (keyword == "msgctxt" and "msgid" in current):
                    if "msgstr" not in current:
                        raise ValueError(f"{keyword} twice in one entry")
                    close()
                state["field"] = keyword
                current[keyword] = unquote(rest)
        except ValueError as error:
            raise ValueError(f"{path}:{number}: {error}") from None
    close()
    return entries


def read_catalog(path: Path) -> dict:
    """{(msgctxt, msgid): (msgstr, fuzzy)} of a catalog's live entries."""
    return {(e["msgctxt"], e["msgid"]): (e["msgstr"], e["fuzzy"]) for e in parse_catalog(path)}


# ---------------------------------------------------------------------------
# Making a translated page
# ---------------------------------------------------------------------------

NOTICE = {
    "fr": ('!!! info "Traduction en cours"\n'
           "    Une partie de cette page n’est pas encore traduite, ou sa traduction ne suit pas encore "
           "la dernière version anglaise : ces passages ({n} sur {total}) sont affichés en anglais.\n\n"),
    "en": ('!!! info "Translation in progress"\n'
           "    Part of this page is not translated yet, or its translation does not follow the latest "
           "English version yet: those passages ({n} of {total}) are shown in English.\n\n"),
}
WHOLE_NOTICE = {
    "fr": ('!!! info "Traduction en cours"\n'
           "    Cette page n’est pas encore assez traduite : elle est affichée en anglais "
           "({n} passages sur {total} restent à traduire, ou à revoir).\n\n"),
    "en": ('!!! info "Translation in progress"\n'
           "    This page is not translated enough yet: it is shown in English "
           "({n} passages of {total} are still to translate, or to review).\n\n"),
}


def make(en_text: str, table: dict, lang: str, page: str) -> tuple[str, dict]:
    """The translated page: TABLE's translation of each message, English where there is none
    (or a fuzzy one), the whole page in English under THRESHOLD; a notice when English shows."""
    cut_page = for_translation(en_text, page)
    messages = cut_page.messages()
    english = {id(m) for m in messages if not table.get(m.key(), ("", True))[0] or table[m.key()][1]}
    whole = bool(messages) and (len(messages) - len(english)) / len(messages) < THRESHOLD

    def translate(m: Msg) -> str:
        return m.text if whole or id(m) in english else table[m.key()][0]

    add_heading_ids(cut_page)
    out = rebuild(cut_page, translate)
    if english:
        notices = WHOLE_NOTICE if whole else NOTICE
        notice = notices.get(lang, notices["en"]).format(n=len(english), total=len(messages))
        # After the page's first heading (else after the front matter).
        found = re.search(r"^# .*\n\n?", out, re.M) or re.match(r"---\n.*?\n---\n\n?", out, re.S)
        at = found.end() if found else 0
        out = out[:at] + notice + out[at:]
    out = localise_pictures(out, page, lang)
    out = localise_links(out, page)
    return out, {"messages": len(messages), "english": len(english), "whole": whole}


def make_pages(lang: str, into: Path) -> int:
    """Every page of LANG from its catalog, into INTO; a page there that has no English page goes."""
    pages = english_pages()
    into.mkdir(parents=True, exist_ok=True)
    for stale in sorted(into.rglob("*.md")):
        relative = stale.relative_to(into)
        if relative.as_posix() not in pages and relative.parts[0] != "assets":
            print(f"i18n.py: {stale} has no English page any more: removed.")
            stale.unlink()
    totals = [0, 0]
    partial = []
    for page in pages:
        source = catalog_path(lang, page)
        if source.is_file():
            table = read_catalog(source)
        else:
            table = {}
            print(f"i18n.py: no catalog {source.relative_to(WEBSITE.parent)} yet: {page} is shown in English "
                  f"(python3 website/i18n.py update {lang} makes it).", file=sys.stderr)
        text, stats = make((DOCS / page).read_text(encoding="utf-8"), table, lang, page)
        target = into / page
        target.parent.mkdir(parents=True, exist_ok=True)
        with open(target, "w", encoding="utf-8", newline="\n") as out:   # "\n" on Windows too, as the English
            out.write(text)
        totals[0] += stats["messages"]
        totals[1] += stats["english"]
        if stats["english"]:
            partial.append(f"{page} ({stats['english']} of {stats['messages']}" + (", the whole page" if stats["whole"] else "") + ")")
    print(f"i18n.py: {len(pages)} pages in {lang}, {totals[0] - totals[1]} of {totals[0]} messages translated"
          + (f"; shown in English still: {', '.join(partial)}" if partial else "") + ".")
    return 0


# ---------------------------------------------------------------------------
# Catalogs (polib, for the commands that write them)
# ---------------------------------------------------------------------------


def need_polib():
    try:
        import polib
    except ImportError:
        sys.exit("i18n.py: this command writes catalogs and needs polib: pip install polib==1.2.0")
    return polib


def catalog(page: Page, source: str, lang: str | None = None):
    polib = need_polib()
    po = polib.POFile(wrapwidth=0)
    po.metadata = {
        "Project-Id-Version": "Sioul website",
        "MIME-Version": "1.0",
        "Content-Type": "text/plain; charset=UTF-8",
        "Content-Transfer-Encoding": "8bit",
    }
    if lang:
        po.metadata["Language"] = lang
    seen = {}
    for m in page.messages():
        key = m.key()
        if key in seen:
            seen[key].occurrences.append((source, str(m.line)))
            continue
        entry = polib.POEntry(msgctxt=m.ctx, msgid=m.text, msgstr="", occurrences=[(source, str(m.line))], comment=m.kind)
        seen[key] = entry
        po.append(entry)
    return po


def save(po, path: Path) -> None:
    """Written as gettext writes it (msgcat --no-wrap), so that its own tools and ours make the same file."""
    path.parent.mkdir(parents=True, exist_ok=True)
    po.save(str(path))
    if shutil.which("msgcat"):
        subprocess.run(["msgcat", "--no-wrap", "-o", str(path), str(path)], check=True)


def template(page: str, lang: str | None = None):
    text = (DOCS / page).read_text(encoding="utf-8")
    return catalog(for_translation(text, page), "docs/" + page, lang)


# ---------------------------------------------------------------------------
# Seeding a catalog from a page translated by hand (the switch to catalogs)
# ---------------------------------------------------------------------------


def likeness(x: Msg, y: Msg) -> float:
    """How surely translated block Y translates English block X (they must be of one kind)."""
    if x.kind != y.kind and {x.kind, y.kind} != {"note", "paragraph"}:
        return float("-inf")
    score = 1.0
    if x.sig or y.sig:
        score += 2.0 if x.sig == y.sig else -2.0
    score += 0.5 if x.text.count("**") == y.text.count("**") else -1.0
    digits = lambda t: sorted(re.findall(r"\d+", re.sub(r"\]\([^)]*\)", "", t)))
    score += 0.5 if digits(x.text) == digits(y.text) else -0.5
    if len(x.text) > 60:
        ratio = len(y.text) / len(x.text)
        score += 0.5 if 0.8 <= ratio <= 1.6 else -1.5
    return score


def align(a: list[Msg], b: list[Msg], gap: float = -1.5) -> list[tuple[int, int, float]]:
    """Pairs (i, j, score) of an optimal alignment of A and B (Needleman-Wunsch)."""
    n, m = len(a), len(b)
    best = [[0.0] * (m + 1) for _ in range(n + 1)]
    move = [[0] * (m + 1) for _ in range(n + 1)]
    for i in range(1, n + 1):
        best[i][0], move[i][0] = best[i - 1][0] + gap, 1
    for j in range(1, m + 1):
        best[0][j], move[0][j] = best[0][j - 1] + gap, 2
    for i in range(1, n + 1):
        for j in range(1, m + 1):
            pair = best[i - 1][j - 1] + likeness(a[i - 1], b[j - 1])
            up, left = best[i - 1][j] + gap, best[i][j - 1] + gap
            best[i][j], move[i][j] = max((pair, 0), (up, 1), (left, 2))
    pairs, i, j = [], n, m
    while i > 0 or j > 0:
        if i > 0 and j > 0 and move[i][j] == 0:
            pairs.append((i - 1, j - 1, likeness(a[i - 1], b[j - 1])))
            i, j = i - 1, j - 1
        elif i > 0 and (j == 0 or move[i][j] == 1):
            i -= 1
        else:
            j -= 1
    return pairs[::-1]


def heading_id(m: Msg) -> str:
    """A heading's anchor: its { #id }, else the slug Zensical makes of its text."""
    found = re.search(r"#([\w-]+)", m.attrs or "")
    return found.group(1) if found else slugify(heading_text(m.text))


def sections(messages: list[Msg]) -> list[tuple[str, list[Msg]]]:
    """The page cut at each heading, each part named by its heading's anchor."""
    parts = [("", [])]
    for m in messages:
        if m.kind == "heading":
            parts.append((heading_id(m), []))
        parts[-1][1].append(m)
    return parts


def english_targets(translated: str, en: str) -> str:
    """Translated text with the link targets the English uses where they name the same thing."""
    by_name = {neutral(t): t for t in LINK_TARGETS.findall(en)}
    return LINK_TARGETS.sub(lambda m: "](" + by_name.get(neutral(m.group(1)), m.group(1)), translated)


SEED_DOUBT = "seed: paired with doubt (links, numbers, bold or length differ); check it against the English"


def seed(en: Page, tr: Page, source: str, lang: str, before: dict | None = None, tr_text: str = ""):
    """Pair the translated page's messages with the English ones; an uncertain pair is marked fuzzy.

    Sections are paired first by their heading's anchor (translated pages carry the English
    anchors), so that a section moved on one side still finds its translation; blocks are then
    aligned inside each pair of sections.

    BEFORE is the catalog seeded and reviewed earlier, TR_TEXT the translated page: a reviewed
    translation (no fuzzy mark) that the page still holds word for word is kept where the new
    pairing doubts, finds nothing, or finds only a part of it (a translation a reviewer made of
    two blocks, such as a quotation kept in English and its translation); otherwise the page,
    as it is now, wins, so that an edit of the translated page made since is never lost."""
    po = catalog(en, source, lang)
    a, b = en.messages(), tr.messages()
    translated = {}
    for name, part in sections(b):
        translated.setdefault(name, part)
    english = sections(a)
    matched = [(part, translated[name]) for name, part in english if name in translated]
    used = {name for name, _ in english if name in translated}
    # Sections whose anchor differs are aligned together, in their order on each page.
    matched.append(([m for name, part in english if name not in translated for m in part],
                    [m for name, part in sections(b) if name not in used for m in part]))
    pairs = {}
    for part, other in matched:
        for i, j, score in align(part, other):
            x, y = part[i], other[j]
            pairs.setdefault(x.key(), (x, y, score))
    flat = lambda t: LINK_TARGETS.sub(lambda m: "](" + neutral(m.group(1)), t)
    page_text = flat(tr_text)
    stats = {"messages": len(po), "paired": 0, "doubtful": 0, "kept as reviewed": 0, "unpaired": 0}
    for entry in po:
        pair = pairs.get((entry.msgctxt, entry.msgid))
        fresh = english_targets(pair[1].text, pair[0].text) if pair else ""
        sure = bool(pair) and pair[2] >= 1.5
        reviewed = before.get((entry.msgctxt, entry.msgid)) if before else None
        cleared = bool(reviewed and reviewed["msgstr"] and not reviewed["fuzzy"])
        if cleared and reviewed["msgstr"] != fresh and flat(reviewed["msgstr"]) in page_text \
                and (not sure or flat(fresh) in flat(reviewed["msgstr"])):
            entry.msgstr = reviewed["msgstr"]
            entry.tcomment = reviewed["note"] or "seed: kept as reviewed"
            stats["kept as reviewed"] += 1
            continue
        if not pair:
            stats["unpaired"] += 1
            continue
        entry.msgstr = fresh
        stats["paired"] += 1
        if not sure:
            if cleared and reviewed["msgstr"] == fresh:
                entry.tcomment = reviewed["note"] or "seed: kept as reviewed"
                stats["kept as reviewed"] += 1
            else:
                entry.flags.append("fuzzy")
                entry.tcomment = SEED_DOUBT
                stats["doubtful"] += 1
    used = [flat(e.msgstr) for e in po if e.msgstr]
    stats["left out"] = [(y.line, y.text) for y in b if not any(flat(y.text) in u for u in used)]
    return po, stats


# ---------------------------------------------------------------------------
# Updating catalogs after an English edit
# ---------------------------------------------------------------------------


def languages() -> list[str]:
    return sorted(p.name for p in PO.iterdir() if p.is_dir()) if PO.is_dir() else []


def merged(lang: str, page: str, folder: Path) -> Path:
    """The page's catalog merged with its English as it is now, written in FOLDER (nothing in the tree changes)."""
    pot = folder / (page[:-3] + ".pot")
    out = folder / (page[:-3] + ".po")
    pot.parent.mkdir(parents=True, exist_ok=True)
    template(page).save(str(pot))
    source = catalog_path(lang, page)
    if source.is_file():
        subprocess.run(["msgmerge", "--quiet", "--previous", "--no-wrap", "--lang", lang, "-o", str(out), str(source), str(pot)],
                       check=True)
    else:
        save(template(page, lang), out)
    return out


def update(langs: list[str]) -> int:
    if not shutil.which("msgmerge"):
        sys.exit("i18n.py: update needs gettext's msgmerge (Fedora, Debian, Ubuntu: the package gettext).")
    for lang in langs:
        pages = english_pages()
        with tempfile.TemporaryDirectory() as folder:
            for page in pages:
                fresh = merged(lang, page, Path(folder))
                target = catalog_path(lang, page)
                was = target.read_text(encoding="utf-8") if target.is_file() else None
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(fresh, target)
                if was is None:
                    print(f"i18n.py: {target.relative_to(WEBSITE.parent)}: a new catalog, nothing translated yet.")
                elif was != target.read_text(encoding="utf-8"):
                    print(f"i18n.py: {target.relative_to(WEBSITE.parent)}: updated.")
        for left in sorted((PO / lang).rglob("*.po")):
            page = left.relative_to(PO / lang).as_posix()[:-3] + ".md"
            if page not in pages:
                print(f"i18n.py: {left.relative_to(WEBSITE.parent)} has no English page any more: "
                      "git rm it if the page is gone for good.")
        check([str(catalog_path(lang, p)) for p in pages], glossary(PO / f"glossary-{lang}.tsv"), quiet=True)
    return 0


# ---------------------------------------------------------------------------
# Checks, and the work list for a translator (a person or an agent)
# ---------------------------------------------------------------------------


def glossary(path: Path | None) -> list[tuple[str, str, list[str]]]:
    """Lines of `English<TAB>translation<TAB>forbidden, forbidden…`; # starts a comment."""
    terms = []
    if path and path.exists():
        for line in path.read_text(encoding="utf-8").splitlines():
            if not line.strip() or line.startswith("#"):
                continue
            cells = line.split("\t") + ["", ""]
            terms.append((cells[0].strip(), cells[1].strip(), [w.strip() for w in cells[2].split(",") if w.strip()]))
    return terms


def term_in(term: str, text: str, exact: bool = False) -> bool:
    """TERM as a word of TEXT; EXACT keeps its capitals (Sioul's words are names: Now, Hours, Pause)."""
    return bool(re.search(r"(?<!\w)%s(?!\w)" % re.escape(term), text, 0 if exact else re.I))


def problems(en: str, tr: str, kind: str, terms) -> tuple[list[str], list[str], list[str]]:
    """(errors, glossary notes, looks) of one translation. Errors break the page; the rest asks a look."""
    errors, words, looks = [], [], []
    if re.search(r"\{\s*[#.]", tr) and not re.search(r"\{\s*[#.]", en):
        errors.append("a heading id or a class inside the translation: they belong to the English page")
    inside = lambda t: sorted(neutral(x) for x in LINK_TARGETS.findall(t) if not outside(x))
    away = lambda t: sorted(x for x in LINK_TARGETS.findall(t) if outside(x))
    if inside(en) != inside(tr):
        errors.append("links inside the site differ from the English: keep each target as the English writes it")
    if away(en) != away(tr):
        looks.append("links out of the site differ (a page in the reader's language is welcome)")
    if en.count("`") != tr.count("`"):
        errors.append("a different number of ` marks (code)")
    tags = lambda t: sorted(m.lower() for m in re.findall(r"</?(%s)(?=[\s>/])" % HTML_TAGS, re.sub(r"`[^`]*`", "", t), re.I))
    if kind != "code" and tags(en) != tags(tr):
        errors.append("different HTML tags from the English")
    if en.count("**") != tr.count("**"):
        looks.append("a different number of ** (bold) marks")
    if en.count("\n") != tr.count("\n") and kind != "code":
        looks.append("a different number of lines")
    for english, translation, forbidden in terms:
        if translation and term_in(english, en, exact=True) and not term_in(translation, tr):
            words.append(f"'{english}' is '{translation}' in the glossary")
        for word in forbidden:
            if term_in(word, tr):
                words.append(f"'{word}' is never used (say '{translation or english}')")
    return errors, words, looks


def check(paths: list[str], terms, quiet: bool = False) -> int:
    """One line per catalog, then each problem; exit 1 when a translation would break a page.
    Only translations in use are checked: a fuzzy one is shown in English until it is reviewed."""
    broken = 0
    totals = [0, 0, 0, 0, 0]
    for path in paths:
        try:
            entries = parse_catalog(Path(path))
        except (ValueError, OSError) as error:
            broken += 1
            print(f"{path}: error: the catalog does not parse: {error}")
            continue
        done = [e for e in entries if e["msgstr"] and not e["fuzzy"]]
        fuzzy = sum(1 for e in entries if e["msgstr"] and e["fuzzy"])
        empty = sum(1 for e in entries if not e["msgstr"])
        if not quiet or len(done) != len(entries):
            state = "complete" if len(done) == len(entries) else f"{fuzzy} to review, {empty} untranslated"
            print(f"{path}: {len(done)} of {len(entries)} translated; {state}")
        notes = 0
        for e in done:
            errors, words, looks = problems(e["msgid"], e["msgstr"], e["kind"], terms)
            short = e["msgid"][:70].replace("\n", " ")
            for text in errors:
                broken += 1
                print(f"  error: {text}: {short!r}")
            notes += len(words)
            if not quiet:
                for text in words:
                    print(f"  glossary: {text}: {short!r}")
                for text in looks:
                    print(f"  look: {text}: {short!r}")
        totals = [totals[0] + len(entries), totals[1] + len(done), totals[2] + fuzzy, totals[3] + empty, totals[4] + notes]
    print(f"all: {totals[1]} of {totals[0]} messages translated, {totals[2]} to review, {totals[3]} untranslated; "
          f"{totals[4]} glossary notes; {broken} errors")
    return 1 if broken else 0


def todo(path: str, terms) -> list[dict]:
    """The entries a translator has to do, as JSON lines: new English, or English that changed."""
    polib = need_polib()
    po = polib.pofile(path)
    out = []
    for e in po:
        if e.obsolete or (e.msgstr and "fuzzy" not in e.flags):
            continue
        out.append({
            "file": path, "context": e.msgctxt, "kind": e.comment, "english": e.msgid,
            "english_before": e.previous_msgid,             # what the old translation translated
            "translation_before": e.msgstr or None,         # to update rather than redo
            "glossary": [{"en": a, "translation": b or a, "never": c} for a, b, c in terms if term_in(a, e.msgid, exact=bool(b))],
        })
    for item in out:
        print(json.dumps(item, ensure_ascii=False))
    return out


def fill(path: str, answers: str) -> int:
    """Take a translator's answers (JSON lines with english, context, translation) into the catalog."""
    polib = need_polib()
    po = polib.pofile(path, wrapwidth=0)
    by_key = {(e.msgctxt, e.msgid): e for e in po if not e.obsolete}
    taken = 0
    for line in Path(answers).read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        item = json.loads(line)
        e = by_key.get((item.get("context"), item["english"]))
        if e is None:
            print(f"fill: no such message (the English changed again? run update): {item['english'][:70]!r}", file=sys.stderr)
            continue
        e.msgstr = item["translation"]
        if "fuzzy" in e.flags:
            e.flags.remove("fuzzy")
        e.previous_msgid = None
        e.previous_msgctxt = None
        if (e.tcomment or "").startswith("seed:"):
            e.tcomment = ""
        taken += 1
    save(po, Path(path))
    print(f"fill: {taken} translations taken into {path}")
    return 0


# The glossary: Sioul's own words, read from the glossary page's catalog (the
# first column of its table), and the rules no page states.
GLOSSARY_RULES = {
    # A kind of thing is « type », never « genre » (which is a gender); "type" the verb is
    # « taper » or « saisir », so nothing asks « type » in every translation of "type".
    "fr": [("type", "", ["genre"])],
}


def write_glossary(lang: str) -> int:
    source = catalog_path(lang, "guide/glossary.md")
    table = read_catalog(source)
    lines = [f"# English\t{lang}\tnever in {lang} (comma-separated)",
             f"# Written by python3 website/i18n.py glossary {lang}, from {source.relative_to(WEBSITE.parent)}",
             "# (the first column of the glossary page's table) and GLOSSARY_RULES in website/i18n.py: edit those."]
    for english, translation, never in GLOSSARY_RULES.get(lang, []):
        lines.append(f"{english}\t{translation}\t{', '.join(never)}")
    word = re.compile(r"^\[\*\*(.+?)\*\*\]\([^)]*\)$")
    english_article = re.compile(r"^The ")
    article = re.compile(r"^(?:Le |La |Les |L’|L')")
    for (ctx, msgid), (msgstr, fuzzy) in table.items():
        if ctx != "column: Sioul's word" or fuzzy or not msgstr:
            continue
        en, tr = word.match(msgid), word.match(msgstr)
        if en and tr:
            english = english_article.sub("", en.group(1)).rstrip("?").strip()
            translation = article.sub("", tr.group(1)).rstrip("?   ").strip()
            lines.append(f"{english}\t{translation}\t")
    target = PO / f"glossary-{lang}.tsv"
    target.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"i18n.py: {target.relative_to(WEBSITE.parent)}: {len(lines) - 3} terms.")
    return 0


# ---------------------------------------------------------------------------
# The website workflow's checks
# ---------------------------------------------------------------------------


def ci(lang: str) -> int:
    """What pages.yml runs. Failures: an English page the cutter does not give back byte for byte,
    a catalog that does not parse (msgfmt --check), a translation in use that would break its page
    (markup, links). Reported, never a failure: per page, what is translated, to review (the English
    changed) and untranslated, after merging each catalog with today's English in a folder of its
    own; and the glossary notes."""
    failed = 0
    lost = []
    for page in english_pages():
        text = (DOCS / page).read_text(encoding="utf-8")
        if rebuild(cut(text)) != text:
            lost.append(page)
            print(f"::error file=website/docs/{page},title=Page not kept by the cutter::the page does not come back "
                  f"byte for byte (a construct the cutter does not know yet): python3 website/i18n.py roundtrip "
                  f"website/docs/{page} shows where")
    failed |= bool(lost)
    terms = glossary(PO / f"glossary-{lang}.tsv")
    rows = []
    with tempfile.TemporaryDirectory() as folder:
        for page in english_pages():
            committed = catalog_path(lang, page)
            where = committed.relative_to(WEBSITE.parent)
            if committed.is_file():
                result = subprocess.run(["msgfmt", "--check", "-o", os.devnull, str(committed)], capture_output=True, text=True)
                problem = result.stderr.strip() if result.returncode else None
                if not problem:
                    try:
                        parse_catalog(committed)
                    except ValueError as error:
                        problem = str(error)
                if problem:
                    failed = 1
                    print(f"::error file={where},title=Catalog does not parse::{problem}")
                    continue
            entries = parse_catalog(merged(lang, page, Path(folder)))
            done = [e for e in entries if e["msgstr"] and not e["fuzzy"]]
            fuzzy = sum(1 for e in entries if e["msgstr"] and e["fuzzy"])
            empty = sum(1 for e in entries if not e["msgstr"])
            notes = 0
            for e in done:
                errors, words, _ = problems(e["msgid"], e["msgstr"], e["kind"], terms)
                short = e["msgid"][:80].replace("\n", " ")
                for text in errors:
                    failed = 1
                    print(f"::error file={where},title=Translation breaks its page::{text}: {short}")
                for text in words:
                    print(f"glossary, {where}: {text}: {short}")
                notes += len(words)
            rows.append((page, len(entries), len(done), fuzzy, empty, notes, committed.is_file()))
            if fuzzy or empty:
                print(f"::warning file={where},title=Translation behind the English::{fuzzy} to review, {empty} "
                      f"untranslated: shown in English until done (docs/translating.md)")
    total = [sum(r[k] for r in rows) for k in range(1, 6)]
    lines = [f"### The website in {lang}", "",
             f"{total[1]} of {total[0]} messages translated, {total[2]} to review (the English changed), "
             f"{total[3]} untranslated; {total[4]} glossary notes (`python3 website/i18n.py check "
             f"website/po/glossary-{lang}.tsv …` lists them). A page shows English where its translation is missing "
             f"or behind, with a notice, and is shown whole in English under {int(THRESHOLD * 100)} %.", ""]
    behind = [r for r in rows if r[3] or r[4] or not r[6]]
    if behind:
        lines += ["| Page | Translated | To review | Untranslated | Glossary notes |", "|---|---|---|---|---|"]
        lines += [f"| {r[0]}{'' if r[6] else ' (no catalog yet)'} | {r[2]} of {r[1]} | {r[3]} | {r[4]} | {r[5]} |" for r in behind]
    else:
        lines.append("Every page is translated and follows the English.")
    if lost:
        lines += ["", "Pages the cutter does not give back: " + ", ".join(lost)]
    report = "\n".join(lines) + "\n"
    print(report)
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as out:
            out.write(report)
    return failed


# ---------------------------------------------------------------------------


def catalog_language(path: Path) -> str:
    """The language of a catalog by its folder (website/po/fr/guide/rules.po: fr)."""
    parts = path.resolve().parts
    if "po" in parts:
        k = len(parts) - 1 - parts[::-1].index("po")
        if k + 1 < len(parts) - 1:
            return parts[k + 1]
    return "fr"


def main(argv: list[str]) -> int:
    if len(argv) < 2 or argv[1] in ("-h", "--help", "help"):
        print(__doc__)
        return 0 if len(argv) >= 2 else 2
    command, args = argv[1], argv[2:]
    if command == "roundtrip":
        bad = 0
        for name in args:
            text = Path(name).read_text(encoding="utf-8")
            back = rebuild(cut(text))
            if back != text:
                bad += 1
                diff = list(difflib.unified_diff(text.splitlines(), back.splitlines(), lineterm="", n=0))
                print(f"{name}: the page does not come back as it was:\n" + "\n".join(diff[:12]))
        print(f"roundtrip: {len(args) - bad} of {len(args)} pages come back byte for byte.")
        return 1 if bad else 0
    if command == "list":
        print("\n".join(english_pages()))
        return 0
    if command == "pages":
        lang = args[0]
        into = Path(args[args.index("--into") + 1]) if "--into" in args else WEBSITE / lang / "docs"
        return make_pages(lang, into)
    if command == "pot":
        en, out = Path(args[0]), Path(args[1])
        catalog(for_translation(en.read_text(encoding="utf-8"), page_name(en)), "docs/" + page_name(en)).save(str(out))
        return 0
    if command == "seed":
        en, tr, out = Path(args[0]), Path(args[1]), Path(args[2])
        page = page_name(en)
        before = {(e["msgctxt"], e["msgid"]): e for e in parse_catalog(out)} if out.is_file() else None
        po, stats = seed(for_translation(en.read_text(encoding="utf-8"), page), cut(tr.read_text(encoding="utf-8")),
                         "docs/" + page, catalog_language(out), before, tr.read_text(encoding="utf-8"))
        save(po, out)
        left_out = stats.pop("left out")
        print(f"{page}: {stats}")
        for line, text in left_out:
            print(f"  {tr}:{line}: no English counterpart, left out: {text[:120]!r}")
        return 0
    if command == "update":
        return update(args or languages())
    if command == "check":
        terms = glossary(Path(args[0])) if args and args[0].endswith(".tsv") else []
        return check(args[1:] if args and args[0].endswith(".tsv") else args, terms)
    if command == "todo":
        todo(args[0], glossary(Path(args[1])) if len(args) > 1 else [])
        return 0
    if command == "fill":
        return fill(args[0], args[1])
    if command == "glossary":
        return write_glossary(args[0])
    if command == "ci":
        return ci(args[0])
    print(f"i18n.py: unknown command {command}.\n{__doc__}", file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
