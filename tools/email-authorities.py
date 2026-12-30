#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
"""The authorities trusted for e-mail certificates (S/MIME), from Mozilla's list.

Reads NSS's `certdata.txt` (from NSS's sources, or a system's `ca-certificates`
source package) and writes `crates/sioul-core/data/email-authorities.pem`: each
certificate Mozilla trusts to vouch for e-mail addresses (`CKA_TRUST_EMAIL_PROTECTION`
= `CKT_NSS_TRUSTED_DELEGATOR`), those it asks to distrust after a date left out.
Nothing is fetched here.

    tools/email-authorities.py path/to/certdata.txt "the list's version and where it was read"
"""

import base64
import re
import sys
import textwrap
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
OUT = HERE / "crates/sioul-core/data/email-authorities.pem"


def objects(text):
    """Each object of the file: its attributes by name."""
    lines = iter(text.split("BEGINDATA", 1)[1].splitlines())
    current = {}
    for line in lines:
        if not line.strip() or line.startswith("#"):
            continue
        name, kind, *rest = line.split(None, 2)
        if name == "CKA_CLASS" and current:
            yield current
            current = {}
        if kind == "MULTILINE_OCTAL":
            value = bytearray()
            for octal in lines:
                if octal.strip() == "END":
                    break
                value += bytes(int(o, 8) for o in re.findall(r"\\([0-7]{3})", octal))
            current[name] = bytes(value)
        else:
            current[name] = rest[0].strip() if rest else ""
    if current:
        yield current


def main():
    source, said = sys.argv[1], sys.argv[2]
    certificates, trusted = {}, set()
    for thing in objects(Path(source).read_text(encoding="utf-8")):
        key = (thing.get("CKA_ISSUER"), thing.get("CKA_SERIAL_NUMBER"))
        if thing["CKA_CLASS"] == "CKO_CERTIFICATE":
            if not isinstance(thing.get("CKA_NSS_EMAIL_DISTRUST_AFTER"), bytes):
                certificates[key] = (thing["CKA_LABEL"].strip('"'), thing["CKA_VALUE"])
        elif thing.get("CKA_TRUST_EMAIL_PROTECTION") == "CKT_NSS_TRUSTED_DELEGATOR":
            trusted.add(key)
    kept = sorted((certificates[key] for key in trusted if key in certificates), key=lambda c: (c[0].lower(), c[1]))
    if len(kept) < 40:
        sys.exit(f"only {len(kept)} authorities read: the file's shape changed")
    out = [
        "# The authorities Mozilla trusts to vouch for e-mail addresses, from NSS's certdata.txt",
        f"# ({said}), made by tools/email-authorities.py.",
        "# This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.",
        "# If a copy of the MPL was not distributed with this file, You can obtain one at",
        "# https://mozilla.org/MPL/2.0/.",
    ]
    for label, der in kept:
        out += ["", f"# {label}", "-----BEGIN CERTIFICATE-----", *textwrap.wrap(base64.b64encode(der).decode(), 64), "-----END CERTIFICATE-----"]
    OUT.write_text("\n".join(out) + "\n", encoding="utf-8")
    print(f"{len(kept)} authorities")


if __name__ == "__main__":
    main()
