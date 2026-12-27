#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
"""Sioul's version, as `[workspace.package]` in Cargo.toml says it.

    python3 tools/release-version.py               prints Cargo.toml's version
    python3 tools/release-version.py v0.2.5        prints 0.2.5 when Cargo.toml says 0.2.5;
                                                   else says both and exits 1
    python3 tools/release-version.py --set 0.2.5   writes 0.2.5 into [workspace.package],
                                                   then reads it back
    python3 tools/release-version.py --self-test   checks the three above on copies

`--root DIR` reads another checkout than this one. Every crate inherits the
version from `[workspace.package]`; the programs report it (`sioul --version`,
the MCP server, the User-Agent) and android.yml names the APK from it. So a
tag must name the version of the commit it points at: release.yml's job
"Version" runs this on the tag and stops when they differ (0.2.2 shipped
reporting 0.2.1), and tools/release.sh writes the version with `--set`.
Python 3.11 or newer (tomllib).
"""

import re
import sys
import tempfile
import tomllib
from pathlib import Path

VERSION = re.compile(r"[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?")


class Refused(Exception):
    """A sentence for the person, and exit status 1."""


def read(root: Path) -> str:
    manifest = root / "Cargo.toml"
    try:
        with open(manifest, "rb") as f:
            data = tomllib.load(f)
    except OSError as e:
        raise Refused(f"{manifest} cannot be read: {e}.")
    except tomllib.TOMLDecodeError as e:
        raise Refused(f"{manifest} is not valid TOML: {e}.")
    version = data.get("workspace", {}).get("package", {}).get("version")
    if not isinstance(version, str) or not VERSION.fullmatch(version):
        raise Refused(f"{manifest} has no version X.Y.Z under [workspace.package].")
    return version


def check(root: Path, tag: str) -> str:
    if not tag.startswith("v") or not VERSION.fullmatch(tag[1:]):
        raise Refused(f"Not a version tag: '{tag}' (v0.0.1, v1.2.3-rc.1).")
    said = read(root)
    if said != tag[1:]:
        raise Refused(
            f"The tag says {tag[1:]} but Cargo.toml says {said}. Nothing is built for this tag. "
            f"Run tools/release.sh {tag[1:]} on main, push that commit, and tag it instead; "
            f"a tag already pushed is never moved: use the next version."
        )
    return said


def set_version(root: Path, version: str) -> str:
    if not VERSION.fullmatch(version):
        raise Refused(f"Not a version: '{version}' (0.0.1, 1.2.3-rc.1).")
    manifest = root / "Cargo.toml"
    text = manifest.read_text(encoding="utf-8")
    # The table's body: up to the next table's line, or the end of the file.
    section = re.search(r"(?ms)^\[workspace\.package\][ \t]*\n(.*?)(?=(?:^\[)|\Z)", text)
    if not section:
        raise Refused(f"{manifest} has no [workspace.package] table.")
    body, n = re.subn(r'(?m)^(version[ \t]*=[ \t]*")[^"]*(")', lambda m: m.group(1) + version + m.group(2), section.group(1), count=1)
    if n != 1:
        raise Refused(f"{manifest} has no version line under [workspace.package].")
    manifest.write_text(text[: section.start(1)] + body + text[section.end(1) :], encoding="utf-8")
    if read(root) != version:
        raise Refused(f"{manifest} was written but does not read back as {version}.")
    return version


def self_test() -> None:
    manifest = '# a comment\nversion = "9.9.9"\n\n[workspace]\nmembers = []\n\n[workspace.package]\nedition = "2024"\nversion = "0.2.1"\n\n[profile.release]\nlto = true\n'
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        (root / "Cargo.toml").write_text(manifest, encoding="utf-8")
        assert read(root) == "0.2.1", "the version of [workspace.package], not the first version line"
        try:
            check(root, "v0.2.2")
            raise AssertionError("a tag that differs from Cargo.toml is refused")
        except Refused as e:
            assert "The tag says 0.2.2 but Cargo.toml says 0.2.1" in str(e), e
        for bad in ["0.2.1", "v0.2", "v0.2.1;echo", ""]:
            try:
                check(root, bad)
                raise AssertionError(f"'{bad}' is refused")
            except Refused:
                pass
        assert check(root, "v0.2.1") == "0.2.1"
        assert set_version(root, "0.2.5") == "0.2.5"
        written = (root / "Cargo.toml").read_text(encoding="utf-8")
        assert 'version = "9.9.9"' in written and "[profile.release]" in written, "only [workspace.package]'s line changes"
        assert check(root, "v0.2.5") == "0.2.5"
        # [workspace.package] last, with no newline at the end: its body runs to the end of the file.
        (root / "Cargo.toml").write_text('[workspace]\nmembers = []\n\n[workspace.package]\nversion = "0.3.0"\nedition = "2024"', encoding="utf-8")
        assert set_version(root, "0.3.1") == "0.3.1"
        assert (root / "Cargo.toml").read_text(encoding="utf-8").endswith('version = "0.3.1"\nedition = "2024"'), "the last table's line changes, nothing after"
        # A version line in the next table is never taken for the package's own.
        (root / "Cargo.toml").write_text('[workspace.package]\nedition = "2024"\n[workspace.dependencies]\nversion = "1.0.0"\n', encoding="utf-8")
        try:
            set_version(root, "0.3.2")
            raise AssertionError("a table with no version line of its own is refused")
        except Refused as e:
            assert "no version line" in str(e), e
        assert 'version = "1.0.0"' in (root / "Cargo.toml").read_text(encoding="utf-8"), "the next table is left alone"
    print("release-version.py: self-test passed")


def main(argv: list[str]) -> int:
    root = Path(__file__).resolve().parent.parent
    if len(argv) >= 2 and argv[0] == "--root":
        root, argv = Path(argv[1]), argv[2:]
    try:
        if argv == ["--self-test"]:
            self_test()
        elif len(argv) == 2 and argv[0] == "--set":
            print(set_version(root, argv[1]))
        elif len(argv) == 1 and argv[0]:
            print(check(root, argv[0]))
        elif not argv or argv == [""]:
            print(read(root))
        else:
            print(__doc__, file=sys.stderr)
            return 2
    except Refused as e:
        print(e, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
