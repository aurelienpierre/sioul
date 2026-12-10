#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre

"""Bundles the whole Breeze icon set, for the icons a tag may take.

A tag (a mail topic, a task's or an event's category, a note's tag) may take
any Breeze icon (docs/looks.md). Every icon Breeze draws is copied once, at
one size (22 pixels where Breeze draws it; else 16, 32, then the size nearest
22), from its light theme, into crates/sioul-app/tag-icons/<name>.svg: one
flat folder, read by its path (`qrc:/tags/<name>.svg`), never through Qt's
icon themes, so that seven thousand files cost a phone's start nothing. The
window tints a one-colour icon with its text colour, light or dark; an icon
drawn in colours of its own (Breeze's applications, documents) is shown as
drawn. It writes:

- crates/sioul-app/tag-icons/tag-icons.qrc, which lists them;
- crates/sioul-core/data/breeze-icons.tsv: each icon's name, its Breeze
  folder (actions, places, status, apps…) and whether it is drawn in colours
  of its own. sioul-core's build.rs makes the search's index from it
  (`looks::search_icons`).

Breeze is LGPL-3.0-or-later (https://invent.kde.org/frameworks/breeze-icons):
its licence goes along (crates/sioul-app/tag-icons/COPYING-ICONS).

Run again for a newer Breeze: tools/bundle-tag-icons.py [the Breeze folder,
/usr/share/icons/breeze by default]. It prints the set's weight, as files and
compressed as Qt's resources keep them.
"""

import re
import shutil
import sys
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "crates" / "sioul-app" / "tag-icons"
INDEX = ROOT / "crates" / "sioul-core" / "data" / "breeze-icons.tsv"
BASE = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("/usr/share/icons/breeze")
PREFERRED = ["22", "16", "32"]
NAME = re.compile(r"^[a-z0-9][a-z0-9._-]*$")

if not (BASE / "index.theme").is_file():
    sys.exit(f"{BASE}: Breeze is needed (dnf install breeze-icon-theme, or the folder of its light theme)")

found = {}
for path in BASE.glob("*/*/*.svg"):
    if path.parent.name.isdigit() and NAME.match(path.stem):
        found.setdefault(path.stem, []).append(path)


def chosen(paths):
    for size in PREFERRED:
        sized = sorted(p for p in paths if p.parent.name == size)
        if sized:
            return sized[0]
    return sorted(paths, key=lambda p: (abs(int(p.parent.name) - 22), str(p)))[0]


def coloured(svg):
    """Drawn in colours of its own: a gradient, or a paint beside `currentColor`
    (tools/bundle-icons.py reads the same way)."""
    body = re.sub(r"<style[^>]*>.*?</style>", "", svg, flags=re.S)
    body = re.sub(r"<sodipodi:namedview.*?(/>|</sodipodi:namedview>)", "", body, flags=re.S)
    body = re.sub(r"<metadata.*?</metadata>", "", body, flags=re.S)
    paints = {v.lower() for v in re.findall(r'(?<![\w-])(?:fill|stroke|stop-color)\s*[:=]\s*"?([^;"\s>]+)', body)}
    literal = {v for v in paints if v not in ("none", "currentcolor", "inherit") and not v.startswith("url(")}
    current = "currentcolor" in body.lower()
    return bool(re.search(r"<(linear|radial)Gradient", body)) or len(literal) > 1 or (len(literal) == 1 and current)


if OUT.is_dir():
    for old in OUT.glob("*.svg"):
        old.unlink()
OUT.mkdir(parents=True, exist_ok=True)
rows = []
raw = packed = 0
for name in sorted(found):
    path = chosen(found[name])
    target = OUT / f"{name}.svg"
    # Breeze links some icons to others: the file itself is copied.
    shutil.copyfile(path.resolve(), target)
    data = target.read_bytes()
    raw += len(data)
    packed += min(len(data), len(zlib.compress(data, 9)))
    rows.append(f"{name}\t{path.parent.parent.name}\t{1 if coloured(data.decode('utf-8', 'replace')) else 0}")

licences = sorted(Path("/usr/share/licenses").glob("*breeze-icon*/*"))
if licences:
    shutil.copyfile(licences[0], OUT / "COPYING-ICONS")
elif (ROOT / "crates" / "sioul-app" / "icons" / "COPYING-ICONS").is_file():
    shutil.copyfile(ROOT / "crates" / "sioul-app" / "icons" / "COPYING-ICONS", OUT / "COPYING-ICONS")

INDEX.parent.mkdir(parents=True, exist_ok=True)
INDEX.write_text(
    "# Breeze's icons bundled for tags (tools/bundle-tag-icons.py): name, Breeze folder, drawn in its own colours (1) or in one (0).\n"
    + "\n".join(rows)
    + "\n",
    encoding="utf-8",
)
qrc = ['<!DOCTYPE RCC><RCC version="1.0">', '<qresource prefix="/tags">']
qrc += [f"    <file>{name}.svg</file>" for name in sorted(found)]
qrc += ["</qresource>", "</RCC>", ""]
(OUT / "tag-icons.qrc").write_text("\n".join(qrc), encoding="utf-8")
print(f"{len(found)} icons from {BASE}: {raw / 1e6:.1f} MB as files, {packed / 1e6:.1f} MB compressed as Qt's resources keep them")
