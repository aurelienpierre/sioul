#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre

"""Bundles the Breeze icons Sioul uses into its window, as Qt resources.

Linux desktops have an icon theme; Windows, macOS and phones have none, and
some Linux desktops lack Breeze's names. Every quoted name in the window's QML
and JavaScript and in the Rust sources (every folder of them) that is a Breeze
icon is copied, light and dark, into
crates/sioul-app/icons/{sioul,sioul-dark}/<size>/, with an index.theme each
and icons.qrc listing them. One folder per size, not Breeze's per kind and
size: Qt looks for each icon in every folder of a theme, and on a phone,
eighteen folders made a tenth of the start. Breeze draws most icons at 16, 22
and 32 pixels; one it draws at other sizes only is taken at the size nearest
22. Breeze is LGPL-3.0-or-later
(https://invent.kde.org/frameworks/breeze-icons): its licence goes along.

Sioul's own icons, drawn for it and kept in the same folders (`own`: every sioul-*.svg), are
never removed: they stay, and icons.qrc lists them. Nothing else in the folder
is touched; a Breeze icon no longer used goes, as icons.qrc listed it.

It then writes, into the window's Theme.qml (between its "own-colour
icons" marks), the bundled icons drawn in colours of their own at a
button's size: any file of 22 points or more whose drawing holds a colour
beside `currentColor`, or a gradient. Buttons draw these untinted, since
Qt's tint would make each a solid shape (docs/qt-quick.md, "Sioul's
overrides of the Basic style"); that list is not read as names in use.

Run again after using a new icon: tools/bundle-icons.py. The test of the
bundled icons (crates/sioul-app/tests/icons.rs) fails on a name it missed.
"""

import re
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
APP = ROOT / "crates" / "sioul-app"
OUT = APP / "icons"
# The window's pages (the phone's and the desktop's own too), its JavaScript,
# and the Rust of every crate, in every folder.
SOURCES = (
    list((APP / "qml").rglob("*.qml"))
    + list((APP / "qml-desktop").rglob("*.qml"))
    + list((APP / "src").rglob("*.js"))
    + list(ROOT.glob("crates/*/src/**/*.rs"))
)
THEMES = {"sioul": Path("/usr/share/icons/breeze"), "sioul-dark": Path("/usr/share/icons/breeze-dark")}
SIZES = ["16", "22", "32"]
# Sioul's own icons, not Breeze's: every file named sioul-*.svg, kept as it is,
# in each theme and size it is in (a list by name forgot sioul-too-much, which a
# run then removed: 16 December 2026).
def own(name):
    return name.startswith("sioul-") and name.endswith(".svg")

# The Breeze the bundled icons come from. A run with another Breeze adds the icons
# newly used and drops those no longer used, but never rewrites one already
# bundled: a newer Breeze redrew some 100 of them (16 December 2026). To move to
# another Breeze on purpose: --breeze VERSION, with that version installed, and
# this line changed in the same commit.
BREEZE = "6.32.0"

THEME_QML = APP / "qml" / "Theme.qml"
# The list of colour icons in Theme.qml, which this script writes: not names in use.
OWN_COLOURS = re.compile(r"(// own-colour icons: begin\n).*?(\n *// own-colour icons: end)", re.S)

names = set()
for source in SOURCES:
    text = source.read_text(encoding="utf-8")
    if source == THEME_QML:
        text = OWN_COLOURS.sub("", text)
    names.update(re.findall(r'"([a-z][a-z0-9]*(?:-[a-z0-9]+)+)"', text))
    # Names of one word ("chronometer") where an icon is named: icon.name, iconName, an object's icon.
    names.update(re.findall(r'(?:icon(?:\.name|Name)|\bicon)\s*:\s*"([a-z][a-z0-9]*)"', text))
    # And the values of a table named for icons (`property var kindIcons: ({ "meal": "food" })`), as the icons' test reads them.
    for table in re.findall(r'property var\s+\w*Icons\s*:\s*\(\{(.*?)\}\)', text, re.S):
        names.update(re.findall(r':\s*"([a-z][a-z0-9]*(?:-[a-z0-9]+)*)"', table))

# What the last run bundled, as its icons.qrc listed it: what is no longer
# bundled goes, and only that. The folder itself is never emptied.
QRC = OUT / "icons.qrc"
before = set(re.findall(r"<file>([^<]+)</file>", QRC.read_text(encoding="utf-8"))) if QRC.exists() else set()
# --breeze VERSION: the Breeze installed, said by the person running this; a version other
# than BREEZE refreshes every bundled icon from it, which is then the version to pin.
asked = sys.argv[sys.argv.index("--breeze") + 1] if "--breeze" in sys.argv[:-1] else BREEZE
refresh = asked != BREEZE
if refresh:
    print(f"bundle-icons: refreshing every bundled Breeze icon from Breeze {asked} (pinned: {BREEZE}); change BREEZE in this script in the same commit.")
for theme, base in THEMES.items():
    if not base.is_dir():
        sys.exit(f"{base}: Breeze is needed to bundle its icons (dnf install breeze-icon-theme)")
files = []
written = set()
for theme, base in THEMES.items():
    sizes = set()
    # Sioul's own first: listed, never written over.
    for mine in sorted((OUT / theme).glob("*/*.svg")) if (OUT / theme).is_dir() else []:
        if own(mine.name):
            written.add(mine)
            files.append(mine.relative_to(OUT))
            sizes.add(mine.parent.name)
    for name in sorted(names):
        found = [p for size in SIZES for p in sorted(base.glob(f"*/{size}/{name}.svg"))]
        # Breeze draws some icons at 48 pixels only: the weather's, some applications' (the browser).
        found = found or sorted(base.glob(f"applets/48/{name}.svg")) or sorted(base.glob(f"apps/48/{name}.svg"))
        # And a few at one other size only (24, 64): the one nearest 22.
        if not found:
            sized = [p for p in base.glob(f"*/*/{name}.svg") if p.parent.name.isdigit()]
            found = sorted(sized, key=lambda p: (abs(int(p.parent.name) - 22), str(p)))[:1]
        for path in found:
            size = path.parent.name
            target = OUT / theme / size / path.name
            # A name Breeze draws for two kinds (an action and a place): the first kind's.
            if target in written:
                continue
            written.add(target)
            target.parent.mkdir(parents=True, exist_ok=True)
            # Breeze links some icons to others: the file itself is copied. One already
            # bundled stays as it is, unless the run moves to another Breeze on purpose.
            if refresh or not target.exists():
                shutil.copyfile(path.resolve(), target)
            files.append(target.relative_to(OUT))
            sizes.add(size)
    directories = sorted(sizes, key=int)
    index = [f"[Icon Theme]\nName={theme}\nComment=The Breeze icons Sioul uses (LGPL-3.0-or-later)\nDirectories={','.join(directories)}\n"]
    for size in directories:
        index.append(f"[{size}]\nSize={size}\nType=Fixed\n")
    (OUT / theme / "index.theme").write_text("\n".join(index), encoding="utf-8")
    files.append(Path(theme) / "index.theme")

# Breeze's licence goes along with its icons.
licences = sorted(Path("/usr/share/licenses").glob("*breeze-icon*/*"))
if licences:
    shutil.copyfile(licences[0], OUT / "COPYING-ICONS")
else:
    (OUT / "COPYING-ICONS").write_text("Breeze icons: LGPL-3.0-or-later, https://invent.kde.org/frameworks/breeze-icons\n")
# A Breeze icon bundled before and no longer used: taken out, its folder too when empty.
now = {f.as_posix() for f in files}
for old in sorted(before - now):
    path = OUT / old
    if own(Path(old).name) or Path(old).name == "index.theme" or not path.is_file() or path.parent.parent.parent != OUT:
        continue
    path.unlink()
    if not any(path.parent.iterdir()):
        path.parent.rmdir()


def coloured(svg):
    """Whether a drawing holds colours of its own: a gradient, or a paint beside
    `currentColor` (a symbolic icon is drawn in `currentColor`, or in one colour)."""
    body = re.sub(r"<style[^>]*>.*?</style>", "", svg, flags=re.S)
    body = re.sub(r"<sodipodi:namedview.*?(/>|</sodipodi:namedview>)", "", body, flags=re.S)
    body = re.sub(r"<metadata.*?</metadata>", "", body, flags=re.S)
    paints = {v.lower() for v in re.findall(r'(?<![\w-])(?:fill|stroke|stop-color)\s*[:=]\s*"?([^;"\s>]+)', body)}
    literal = {v for v in paints if v not in ("none", "currentcolor", "inherit") and not v.startswith("url(")}
    current = "currentcolor" in body.lower()
    return bool(re.search(r"<(linear|radial)Gradient", body)) or len(literal) > 1 or (len(literal) == 1 and current)


# The icons a button draws in their own colours, in Theme.qml.
own_colours = sorted({f.stem for f in files if f.suffix == ".svg" and f.parent.name.isdigit() and int(f.parent.name) >= 22 and coloured((OUT / f).read_text(encoding="utf-8"))})
theme_text = THEME_QML.read_text(encoding="utf-8")
listed = "    readonly property var ownColourIcons: [" + ", ".join(f'"{n}"' for n in own_colours) + "]"
theme_new, count = OWN_COLOURS.subn(lambda m: m.group(1) + listed + m.group(2), theme_text)
if count != 1:
    sys.exit(f"{THEME_QML}: its own-colour icons' marks not found")
if theme_new != theme_text:
    THEME_QML.write_text(theme_new, encoding="utf-8")

qrc = ['<!DOCTYPE RCC><RCC version="1.0">', '<qresource prefix="/icons">']
qrc += [f"    <file>{f.as_posix()}</file>" for f in sorted(set(files))]
qrc += ["</qresource>", "</RCC>", ""]
QRC.write_text("\n".join(qrc), encoding="utf-8")
print(f"{len(names)} names looked at, {len(set(files))} files bundled in {OUT.relative_to(ROOT)}, {len(own_colours)} in their own colours")
