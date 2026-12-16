#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre

"""The confidence shield of an open message (the mail rows' design, accepted
16 December 2026, questions 30 to 33): how far its origin is proven, as a
shield that fills from its foot, in one ink, never green, without a tick.

    sioul-trust-0          an empty outline, muted: "Origin cannot be checked"
    sioul-trust-1          a third: "Server confirmed (SPF)"
    sioul-trust-2          two thirds: "Domain confirmed (DKIM)"
    sioul-trust-3          full: "Author confirmed (OpenPGP key)"
    sioul-trust-failed     the empty outline struck through, muted: "Not confirmed"

Written for 16, 22 and 32 pixels into both of the window's icon themes
(crates/sioul-app/icons/sioul for light pages, sioul-dark for dark ones), in
the theme's own inks (Theme.qml's `text` and `muted`), and listed in
icons.qrc. Run it again after changing the drawing; the results are committed.

    python3 tools/make-trust-shields.py
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ICONS = ROOT / "crates" / "sioul-app" / "icons"
SIZES = [16, 22, 32]
# Theme.qml's text and muted inks, light then dark.
INKS = {"sioul": ("#2d2a26", "#6b655c"), "sioul-dark": ("#e6e2da", "#a8a297")}
# The shield on a 16-point grid: its top, its foot.
TOP, FOOT = 1.5, 14.75
GRADES = {"sioul-trust-0": 0.0, "sioul-trust-1": 1 / 3, "sioul-trust-2": 2 / 3, "sioul-trust-3": 1.0, "sioul-trust-failed": 0.0}


def shield(k: float) -> str:
    """The shield's outline, scaled by `k` from the 16-point grid."""
    p = lambda v: f"{v * k:.3f}".rstrip("0").rstrip(".")
    return (f"M{p(8)} {p(TOP)}L{p(13.5)} {p(3.5)}V{p(7.5)}C{p(13.5)} {p(11)} {p(11)} {p(13.5)} {p(8)} {p(FOOT)}"
            f"C{p(5)} {p(13.5)} {p(2.5)} {p(11)} {p(2.5)} {p(7.5)}V{p(3.5)}Z")


def drawing(name: str, size: int, ink: str, muted: str) -> str:
    k = size / 16
    part = GRADES[name]
    colour = ink if part > 0 else muted
    out = [f'<svg version="1.1" viewBox="0 0 {size} {size}" xmlns="http://www.w3.org/2000/svg">']
    if part > 0:
        level = (FOOT - (FOOT - TOP) * part) * k
        out.append(f'    <clipPath id="fill"><rect x="0" y="{level:.3f}" width="{size}" height="{size - level:.3f}"/></clipPath>')
        out.append(f'    <path d="{shield(k)}" fill="{colour}" clip-path="url(#fill)"/>')
    out.append(f'    <path d="{shield(k)}" fill="none" stroke="{colour}" stroke-width="{k:.3f}" stroke-linejoin="round"/>')
    if name == "sioul-trust-failed":
        out.append(f'    <path d="M{13.5 * k:.3f} {2 * k:.3f}L{2.5 * k:.3f} {14.5 * k:.3f}" stroke="{colour}" stroke-width="{1.2 * k:.3f}" stroke-linecap="round"/>')
    out.append("</svg>")
    return "\n".join(out) + "\n"


def main() -> int:
    written = []
    for theme, (ink, muted) in INKS.items():
        for size in SIZES:
            folder = ICONS / theme / str(size)
            if not folder.is_dir():
                print(f"step: write the shields: no folder {folder}; run from the repository", file=sys.stderr)
                return 1
            for name in GRADES:
                (folder / f"{name}.svg").write_text(drawing(name, size, ink, muted))
                written.append(f"{theme}/{size}/{name}.svg")
    qrc = ICONS / "icons.qrc"
    text = qrc.read_text()
    missing = [f for f in written if f"<file>{f}</file>" not in text]
    if missing:
        lines = "".join(f"    <file>{f}</file>\n" for f in missing)
        text = re.sub(r"(</qresource>)", lines + r"\1", text, count=1)
        qrc.write_text(text)
    print(f"wrote {len(written)} shields; {len(missing)} added to icons.qrc")
    return 0


if __name__ == "__main__":
    sys.exit(main())
