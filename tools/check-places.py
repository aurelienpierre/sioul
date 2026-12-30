#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
"""The sections of the guide that the window's « ? » open, against the guide's own list
(`PLACES`, crates/sioul-manual/src/sections.rs): the same comparison as the window's test
`every_address_of_the_window_is_a_section_of_the_guide`, in a second and without building the
window. Silent when they agree."""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
ADDRESS = re.compile(r"[a-z0-9-]{3,}#[a-z0-9-]{3,}")


def main():
    named = {}
    for path in sorted((ROOT / "crates/sioul-app/qml").rglob("*.qml")):
        for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            if line.lstrip().startswith("//"):
                continue
            for word in line.split('"')[1::2]:
                if ADDRESS.fullmatch(word):
                    named.setdefault(word, f"{path.relative_to(ROOT)}:{number}")
    source = (ROOT / "crates/sioul-manual/src/sections.rs").read_text(encoding="utf-8")
    block = re.search(r"pub static PLACES[^=]*=\s*&?\[(.*?)\];", source, re.S)
    if block is None:
        print("check-places: PLACES not found in crates/sioul-manual/src/sections.rs")
        return 1
    listed = set(re.findall(r'"([^"]+)"', block.group(1)))
    for address in sorted(set(named) - listed):
        print(f"check-places: {named[address]} opens {address}, missing from PLACES")
    for address in sorted(listed - set(named)):
        print(f"check-places: {address} is in PLACES, and no page of the window opens it")
    return 1 if set(named) != listed else 0


if __name__ == "__main__":
    sys.exit(main())
