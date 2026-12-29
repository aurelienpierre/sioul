#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre

"""Checks the window's and the core's words against the Fluent files.

- Every message the code asks for by a literal key (QML `sioul.text("…")`,
  `textWith`, `textArgs`, `textCounted`; Rust `text("…")`, `say("…")`, `attribute("…")`)
  exists in each language.
- No message is defined twice in a language (Fluent keeps the first one,
  so a second one is never shown).
- French follows its typography: a narrow no-break space (U+202F) before
  `:` `;` `?` `!` and inside « », the apostrophe ’.
- French says « courrier » for paper letters only, e-mail being « courriels »:
  « courrier » is refused in the French of a key that is not about paper
  letters (its id names a letter, or it is listed in `PAPER_KEYS`).

Keys built at run time ("area-" + kind) cannot be checked here: they are
listed as prefixes, for a reader to look at. One kind is checked: a QML key
built from a prefix and a member of a list of words in the same file (one it
declares, `property var detailLines: ["steps", …]`, on one line or over
several, named on the building line or as the model of the lines just above
it; or one written as that model, `model: ["work", "admin"]`, or on the
building line itself, `["any", "yes"].map(w => text("due-" + w))`), when most of the list's members name a
message already: every member must, unless the building line names it apart
(`modelData === "busy" ? … :`). The « + » menu of a task card showed
"task-detail-needs" raw for a month that way. Exit status 1 when something is
missing or misspelt, so that it can run in CI.

    tools/check-messages.py [--unused | --self-test]
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LOCALES = ROOT / "crates" / "sioul-core" / "locales"
SOURCES = list((ROOT / "crates" / "sioul-app" / "qml").glob("*.qml")) + list((ROOT / "crates" / "sioul-app" / "qml" / "android").glob("*.qml")) + [p for p in ROOT.glob("crates/*/src/**/*.rs")]

KEY = r'"([a-z][a-z0-9]*(?:-[a-z0-9]+)+)"'
CALLS = [
    re.compile(r'\b(?:text|textWith|textArgs|textCounted|say|attribute|text_with)\(\s*' + KEY),
]
PREFIX = re.compile(r'\b(?:text|textWith|textArgs|say)\(\s*"([a-z][a-z0-9-]*-)"\s*\+')
# A QML key built from a prefix, a word, and maybe a suffix: text("health-every-" + e + "-choice").
BUILT = re.compile(r'\b(?:text|textWith|textArgs|textCounted)\(\s*"([a-z][a-z0-9-]*-)"\s*\+\s*[A-Za-z_][A-Za-z0-9_.]*\s*(?:\+\s*"(-[a-z0-9-]+)")?')
# A list of words a QML file declares: `property var detailLines: ["steps", "notes"]`.
# Read over the whole file: a list may be written over several lines, a comma after its last member.
WORDS = re.compile(r'\bproperty\s+var\s+([A-Za-z_][A-Za-z0-9_]*)\s*:\s*\[\s*("[A-Za-z][A-Za-z0-9-]*"(?:\s*,\s*"[A-Za-z][A-Za-z0-9-]*")+)\s*,?\s*\]')
INLINE = re.compile(r'\[\s*("[A-Za-z][A-Za-z0-9-]*"(?:\s*,\s*"[A-Za-z][A-Za-z0-9-]*")+)\s*\]')
FORMAT_PREFIX = re.compile(r'format!\("([a-z][a-z0-9-]*-)\{')


def messages(language):
    """The ids of a language's messages, its values line by line (for typography), and the ids defined twice."""
    ids, values, twice = set(), [], []
    for path in sorted((LOCALES / language).glob("*.ftl")):
        for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            found = re.match(r"^([a-z][a-zA-Z0-9-]*)\s*=\s*(.*)$", line)
            if found:
                if found.group(1) in ids:
                    twice.append(f"{language}/{path.name}:{number}: {found.group(1)} is defined twice; Fluent keeps the first one")
                ids.add(found.group(1))
                values.append((path.name, number, found.group(2)))
            elif line.startswith((" ", "\t")) and not line.strip().startswith((".", "[", "*[", "}")):
                values.append((path.name, number, line.strip()))
            elif re.match(r"^\s+\.[a-z]+\s*=", line):
                values.append((path.name, number, line.split("=", 1)[1].strip()))
            elif re.match(r"^\s+\*?\[[^\]]+\]", line):
                values.append((path.name, number, re.sub(r"^\s+\*?\[[^\]]+\]\s*", "", line)))
    return ids, values, twice


def used():
    """Literal keys asked for in the sources, with where; prefixes of keys built at run time."""
    keys, prefixes = {}, {}
    for path in SOURCES:
        text = path.read_text(encoding="utf-8")
        for number, line in enumerate(text.splitlines(), 1):
            if line.lstrip().startswith(("//", "///", "//!")):
                continue
            for call in CALLS:
                for key in call.findall(line):
                    keys.setdefault(key, []).append(f"{path.relative_to(ROOT)}:{number}")
            for prefix in PREFIX.findall(line) + FORMAT_PREFIX.findall(line):
                prefixes.setdefault(prefix, []).append(f"{path.relative_to(ROOT)}:{number}")
    return keys, prefixes


def families(ids):
    """Keys a QML file builds from a list of words it declares (see the module's
    note), missing from `ids`: (key, where) pairs."""
    missing = []
    for path in SOURCES:
        if path.suffix != ".qml":
            continue
        text = path.read_text(encoding="utf-8")
        lines = text.splitlines()
        declared = {}
        for name, words in WORDS.findall(text):
            declared[name] = re.findall(r'"([^"]+)"', words)
        for number, line in enumerate(lines, 1):
            if line.lstrip().startswith("//"):
                continue
            # A member the line names apart (`modelData === "busy" ? … :`), outside the lists it writes:
            # a list on the building line quotes every member, which names none apart (review 37 R37-3).
            apart = INLINE.sub("", line)
            for prefix, suffix in BUILT.findall(line):
                lists = [re.findall(r'"([^"]+)"', words) for words in INLINE.findall(line)]
                above = "\n".join(l for l in lines[max(0, number - 30):number - 1] if l.strip().startswith("model:"))
                lists += [re.findall(r'"([^"]+)"', words) for words in INLINE.findall(above)]
                lists += [words for name, words in declared.items() if re.search(r"\b" + name + r"\b", line) or re.search(r"\b" + name + r"\b", above)]
                for words in lists:
                    known = [w for w in words if prefix + w + suffix in ids]
                    if len(known) < 2 or 2 * len(known) < len(words):
                        continue
                    for word in words:
                        if prefix + word + suffix not in ids and f'"{word}"' not in apart:
                            missing.append((prefix + word + suffix, f"{path.relative_to(ROOT)}:{number}"))
    return sorted(set(missing))


def french_typography(values):
    """Spaces where French wants a narrow no-break one, and straight apostrophes."""
    problems = []
    for name, number, value in values:
        # Placeables ({ $x }) and markup are not prose.
        prose = re.sub(r"\{[^}]*\}", "", value)
        prose = re.sub(r"<[^>]+>", "", prose)
        prose = re.sub(r"https?://\S*", "", prose)
        # Mail headers keep their own colon: "Precedence: bulk".
        prose = re.sub(r"\b(?:Precedence|List-Id|List-Unsubscribe|Authentication-Results|Received|Message-ID|Reply-To|From|To|Subject|Date|X-[A-Za-z-]+):", "", prose)
        for mark in ":;?!":
            for found in re.finditer(r"(\S)?([  ]?)" + re.escape(mark), prose):
                before, space = found.group(1), found.group(2)
                # "Ctrl+N:"-like and times ("9:00") are not prose punctuation.
                if mark == ":" and before is not None and before.isdigit():
                    continue
                if space != " " and before is not None:
                    problems.append(f"fr/{name}:{number}: '{mark}' wants a narrow no-break space before it: {value.strip()[:90]}")
                    break
        # After a placeable (« { $when } : »): the placeable taken out above hid a plain space.
        if re.search(r"\}[ \u00a0]?[ ][:;?!]|\} [:;?!]", value):
            problems.append(f"fr/{name}:{number}: a placeable and a plain space before ':' ';' '?' '!', French wants a narrow no-break space: {value.strip()[:90]}")
        if "'" in prose:
            problems.append(f"fr/{name}:{number}: straight apostrophe, French takes ’: {value.strip()[:90]}")
        if re.search(r"«[  ]|[  ]»", prose) or re.search(r"«[^ ]|[^ ]»", prose):
            problems.append(f"fr/{name}:{number}: « » want narrow no-break spaces inside: {value.strip()[:90]}")
    return problems


# « courrier » is paper letters only, e-mail is « courriels » (the owner's word of 28 December
# 2026: « Le courrier chaque minute » read as paper mail). Allowed in the French of a key whose id
# names a letter (letters-, set-letters-, download-…-letters, words-line-letters…), or of one of
# these, which speak of paper letters beside other things, or quote another program's own menu.
PAPER_KEYS = (
    "storage-", "set-plain-", "share-part-papers-carries", "share-part-projects-carries", "payment-unread",
    "movement-refused-told", "movement-form-told", "mode-admin", "set-windows-admin-help", "store-first-",
    "bookmarks-help", "cli-move-lists",
    # Outlook.com's own French menu, quoted: « Courrier ▸ Transfert et IMAP ».
    "sync-said-microsoft-not-connected-personal", "microsoft-mailbox-refused", "ui-microsoft-imap-switch",
)


def courrier_for_mail(language="fr"):
    """« courrier » in the French of a key not about paper letters: e-mail said with paper's word."""
    problems = []
    for path in sorted((LOCALES / language).glob("*.ftl")):
        key = None
        for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            found = re.match(r"^([a-z][a-zA-Z0-9-]*)\s*=", line)
            if found:
                key = found.group(1)
            if line.startswith("#") or key is None:
                continue
            if re.search(r"\bcourriers?\b", line, re.IGNORECASE) and "letter" not in key and not key.startswith(PAPER_KEYS):
                problems.append(f"{language}/{path.name}:{number}: {key}: « courrier » is for paper letters only, e-mail is « courriels »: {line.strip()[:90]}")
    return problems


def self_test():
    """The checks' own test (review 23 R23-13): a message defined twice is found, once is not;
    keys built from lists of words (review 37 R37-3)."""
    import tempfile
    with tempfile.TemporaryDirectory() as folder:
        global LOCALES
        kept, LOCALES = LOCALES, Path(folder)
        try:
            (LOCALES / "xx").mkdir()
            (LOCALES / "xx" / "t.ftl").write_text("one = One\ntwo = Two\n    more\none = Again\n", encoding="utf-8")
            ids, _, twice = messages("xx")
            assert ids == {"one", "two"}, ids
            assert len(twice) == 1 and "one is defined twice" in twice[0], twice
            # A plain space between a placeable and its colon (the real profile's review of 24
            # December 2026: fourteen such lines); a narrow no-break one is right.
            said = french_typography([("t.ftl", 1, "Téléchargé { $when } : la suite."), ("t.ftl", 2, "Téléchargé { $when }\u202f: la suite.")])
            assert len(said) == 1 and "t.ftl:1" in said[0], said
            # « courrier » for e-mail is found, on a key's line and on its next lines; paper's keys,
            # the listed ones and comments are not.
            (LOCALES / "yy").mkdir()
            (LOCALES / "yy" / "c.ftl").write_text(
                "# Le courrier, dans un commentaire.\nreach-card-mail = Le courrier chaque minute\nletters-inbox = Le courrier papier\n"
                "storage-move = Vos courriers partent.\ntopics-day = Rangé\n    [one] votre courrier\n    *[other] vos courriels\nmail-ok = Vos courriels\n", encoding="utf-8")
            said = courrier_for_mail("yy")
            assert [line.split(": ")[0] for line in said] == ["yy/c.ftl:2", "yy/c.ftl:6"], said
        finally:
            LOCALES = kept
        # A key built from a declared list of words: the member with no message is found, the
        # one the building line names apart is not, nor a list the line does not use.
        global SOURCES, ROOT
        kept_sources, kept_root = SOURCES, ROOT
        try:
            ROOT = Path(folder)
            card = ROOT / "Card.qml"
            card.write_text('Item {\n    readonly property var lines: ["steps", "notes", "busy", "needs"]\n    readonly property var fields: ["due", "start"]\n'
                            '    Repeater {\n        model: card.lines\n        delegate: MenuItem {\n'
                            '            text: modelData === "busy" ? sioul.text("busy-task") : sioul.text("task-detail-" + modelData)\n'
                            '        }\n    }\n}\n', encoding="utf-8")
            SOURCES = [card]
            found = families({"task-detail-steps", "task-detail-notes", "task-detail-start"})
            assert [key for key, _ in found] == ["task-detail-needs"], found
            # Review 37 R37-3: a list written on the building line itself names none of its members
            # apart; a list declared over several lines is read whole, its last comma too.
            page = ROOT / "Page.qml"
            page.write_text('Item {\n    id: page\n    readonly property var kinds: [\n        "work",\n        "admin",\n        "leisure",\n        "household",\n    ]\n'
                            '    ComboBox {\n        model: ["any", "yes", "no", "maybe"].map(w => page.sioul.text("things-due-" + w))\n    }\n'
                            '    Repeater {\n        model: page.kinds\n        delegate: Label { text: page.sioul.text("agenda-area-short-" + modelData) }\n    }\n}\n', encoding="utf-8")
            SOURCES = [page]
            found = families({"things-due-any", "things-due-yes", "things-due-no", "agenda-area-short-work", "agenda-area-short-admin", "agenda-area-short-leisure"})
            assert [key for key, _ in found] == ["agenda-area-short-household", "things-due-maybe"], found
        finally:
            SOURCES, ROOT = kept_sources, kept_root
    print("check-messages: self-test passed")
    return 0


def main():
    if "--self-test" in sys.argv:
        return self_test()
    show_unused = "--unused" in sys.argv
    languages = sorted(p.name for p in LOCALES.iterdir() if p.is_dir())
    known = {language: messages(language) for language in languages}
    keys, prefixes = used()
    failed = False
    for language in languages:
        ids = known[language][0]
        for problem in known[language][2]:
            failed = True
            print(problem)
        missing = sorted(k for k in keys if k not in ids)
        for key in missing:
            failed = True
            print(f"missing in {language}: {key}  ({', '.join(keys[key][:3])})")
        for key, where in families(ids):
            failed = True
            print(f"missing in {language}: {key}  (built from a list of words, {where})")
    if "fr" in known:
        for problem in french_typography(known["fr"][1]) + courrier_for_mail("fr"):
            failed = True
            print(problem)
    if show_unused:
        ids = known.get("en", (set(), [], []))[0]
        for key in sorted(ids):
            if key not in keys and not any(key.startswith(p) for p in prefixes):
                print(f"never asked for by a literal key (maybe built at run time): {key}")
        for prefix, where in sorted(prefixes.items()):
            print(f"keys built at run time: {prefix}…  ({', '.join(where[:2])})")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
