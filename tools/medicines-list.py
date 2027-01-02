#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
"""The names of France's medicines by their boxes' codes, from the official list.

Reads two files of the « Base de données publique des médicaments » (Licence
Ouverte), as the site gives them or gzipped, and writes
`crates/sioul-core/data/medicines-FR.tsv.gz`, in the format
`crates/sioul-core/src/medicine_list.rs` says: the device makes the same table
when it renews the list. Nothing is fetched here; the files' address is
`ADDRESS` there.

    tools/medicines-list.py CIS_bdpm.txt CIS_CIP_bdpm.txt 2027-01-02 [the file to write]

The day is the one the files were read from the site. After it, put the day and
the files' own dates right in NOTICES.md.
"""

import datetime
import gzip
import sys
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "crates/sioul-core/data/medicines-FR.tsv.gz"


def rows(path, columns):
    """A file's rows, each its columns; the program ends when it is not that file."""
    data = Path(path).read_bytes()
    if data[:2] == b"\x1f\x8b":
        data = gzip.decompress(data)
    try:
        text = data.decode("utf-8-sig")
    except UnicodeDecodeError:
        text = data.decode("cp1252")
    lines = [line.removesuffix("\r").split("\t") for line in text.split("\n") if line.strip()]
    good = [line for line in lines if len(line) == columns]
    if not good or (len(lines) - len(good)) * 100 > len(lines):
        sys.exit(f"{path}: {len(lines) - len(good)} of {len(lines)} lines do not have {columns} columns")
    return good


def words(text):
    return " ".join(text.split())


def main():
    medicines, boxes, day = sys.argv[1:4]
    out = Path(sys.argv[4]) if len(sys.argv) > 4 else OUT
    datetime.date.fromisoformat(day)
    named = {c[0].strip(): (words(c[1]), words(c[2])) for c in rows(medicines, 12) if words(c[1])}
    of, seen, wrong = {}, set(), 0
    all_boxes = rows(boxes, 13)
    for c in all_boxes:
        medicine, code = c[0].strip(), c[6].strip()
        if not (len(code) == 13 and code.isascii() and code.isdigit() and code.startswith("3400")):
            wrong += 1
        elif medicine in named and code not in seen:
            seen.add(code)
            of.setdefault(medicine, {})[code[4:]] = words(c[2])
    if wrong * 100 > len(all_boxes) or not seen:
        sys.exit(f"{boxes}: {wrong} boxes without a code of 13 digits starting with 3400")
    lines = [f"sioul-medicines-1\t{day}\t{len(seen)}"]
    for medicine in sorted(of, key=lambda m: (named[m], m)):
        name, form = named[medicine]
        lines.append("=" + name + ("\t" + form if form and form.lower() not in name.lower() else ""))
        lines += [f"{code}\t{label}" for code, label in sorted(of[medicine].items())]
    packed = gzip.compress(("\n".join(lines) + "\n").encode(), 9, mtime=0)
    out.write_bytes(packed)
    print(f"{out}: {len(seen)} boxes of {len(of)} medicines, {len(packed) / 1024:.0f} KB")


if __name__ == "__main__":
    main()
