#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
"""The website's versions: the guide of main at the root, and a frozen copy
of the guide of each published version of Sioul beside it.

    https://sioul.aurelienpierre.com/            main, the rolling version
    https://sioul.aurelienpierre.com/fr/         the same, in French
    https://sioul.aurelienpierre.com/0.1.0/      the guide as tag v0.1.0 had it
    https://sioul.aurelienpierre.com/0.1.0/fr/   the same, in French
    https://sioul.aurelienpierre.com/versions.json

The root stays main's, so that every address published before versions
existed keeps working. A frozen copy is built once, from the tag's own
website/, and kept on the branch `website-versions` (one folder per version,
`X.Y.Z/`); each publication of main copies those folders in beside its own
build. Nothing here removes or rewrites a version once frozen.

Zensical (0.0.67) has no versions of its own yet: its documentation points
to a fork of mike, which publishes through a gh-pages branch and a selector
that expects every version in a sibling folder. Sioul's site is published as
an artifact (actions/deploy-pages) and keeps main at the root, with French
inside each version, so it has its own small scheme: this script, and the
selector in overrides/main.html, which reads /versions.json.

    versions.py freeze TAG_CHECKOUT VERSION DATE OUT
        Builds the website of a checkout of tag vVERSION (DATE: YYYY-MM-DD,
        the tag's day) with --strict, as that version's frozen copy, into OUT
        (which must not exist). The tag's own pages, styles and build script
        are used; only its addresses (site_url, the language links), its
        notice and its page template (this checkout's overrides/main.html,
        which says the version and offers the others) are set for a frozen
        copy, and its pages ask search engines not to index them, so that a
        search finds the guide of main.

    versions.py assemble SITE VERSIONS
        Copies each frozen version of the folder VERSIONS (a checkout of the
        branch website-versions, or a folder that does not exist: no version
        yet) into the site built in SITE, and writes SITE/versions.json.
        A version is published as the guide it froze: its copy of the
        developers' notes (dev/, ai/dev/, their entries in search.json) is
        left out, and its links to them lead to main's notes (the notes
        describe the code, which the tags keep; with eleven versions they
        weighed 320 MB of a site that GitHub Pages caps at 1 GB). The branch
        keeps every frozen copy whole. Then website/sitesize.py shares the
        pictures and checks the size (the workflow runs both).
"""

import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

import sitesize

SITE = "https://sioul.aurelienpierre.com/"
VERSION = re.compile(r"^\d+\.\d+\.\d+$")
DAY = re.compile(r"^\d{4}-\d{2}-\d{2}$")
MONTHS = {
    "en": ["January", "February", "March", "April", "May", "June", "July",
           "August", "September", "October", "November", "December"],
    "fr": ["janvier", "février", "mars", "avril", "mai", "juin", "juillet",
           "août", "septembre", "octobre", "novembre", "décembre"],
}
HERE = Path(__file__).resolve().parent


def said(day: str, language: str) -> str:
    """2026-11-23 as the guide writes a date: 23 November 2026, 23 novembre 2026."""
    year, month, date = (int(part) for part in day.split("-"))
    return f"{date} {MONTHS[language][month - 1]} {year}"


def release_table(version: str, day: str, language: str) -> str:
    return (
        "\n# Set by website/versions.py freeze: this is the frozen guide of one version.\n"
        "[project.extra.release]\n"
        f'version = "{version}"\n'
        f'date = "{said(day, language)}"\n'
        "frozen = true\n"
    )


def frozen_config(text: str, version: str, day: str, language: str) -> str:
    """A zensical.toml of the tag, set for its frozen copy at /VERSION/."""
    prefix = f"/{version}/"
    text, found = re.subn(r'(?m)^site_url\s*=\s*"[^"]*"',
                          f'site_url = "{SITE}{version}/{"fr/" if language == "fr" else ""}"', text)
    if found != 1:
        sys.exit(f"versions.py: no single site_url in the tag's {language} configuration.")
    # The language links stay within the version.
    text = re.sub(r'(?m)^link\s*=\s*"/fr/"', f'link = "{prefix}fr/"', text)
    text = re.sub(r'(?m)^link\s*=\s*"/"', f'link = "{prefix}"', text)
    # A table the tag may already have is replaced: the version said is this one.
    text = re.sub(r"(?ms)^\[project\.extra\.release\]\n.*?(?=(?:^\[)|\Z)", "", text)
    return text.rstrip("\n") + "\n" + release_table(version, day, language)


def freeze(checkout: Path, version: str, day: str, out: Path) -> None:
    if not VERSION.match(version) or not DAY.match(day):
        sys.exit(f"versions.py: {version} {day}: a version is X.Y.Z and a day YYYY-MM-DD.")
    if out.exists():
        sys.exit(f"versions.py: {out} exists: a frozen version is never built again.")
    website = checkout / "website"
    for name, language in (("zensical.toml", "en"), ("zensical-fr.toml", "fr")):
        path = website / name
        path.write_text(frozen_config(path.read_text(encoding="utf-8"), version, day, language), encoding="utf-8")
    # The notice and the selector: this checkout's template, which knows a frozen copy.
    shutil.copy2(HERE / "overrides" / "main.html", website / "overrides" / "main.html")
    subprocess.run(["bash", str(website / "build.sh"), "--strict"], check=True)
    shutil.copytree(website / "site", out)
    (out / "version.json").write_text(json.dumps({"version": version, "date": day}) + "\n", encoding="utf-8")


# What a frozen copy leaves out when published, in each language: the
# developers' notes and their Markdown copies.
LEFT_OUT = ("dev", "ai/dev")
# The end of a page's address (a fragment may follow).
PAGE_END = re.compile(r"\.(?:html|md)" + sitesize._END, re.IGNORECASE)


def guide_only(site: Path, version: str) -> dict:
    """The frozen copy SITE/VERSION, published as its guide: see `assemble`."""
    root = site / version
    files = 0
    for language in ("", "fr/"):
        for name in LEFT_OUT:
            folder = root / (language + name)
            if folder.is_dir():
                files += sum(1 for path in folder.rglob("*") if path.is_file())
                shutil.rmtree(folder)
        search = root / (language + "search.json")
        if search.is_file():
            index = json.loads(search.read_text(encoding="utf-8"))
            items = index.get("items") if isinstance(index, dict) else None
            if isinstance(items, list):
                index["items"] = [item for item in items
                                  if not str(item.get("location", "")).startswith("dev/")]
                search.write_text(json.dumps(index, ensure_ascii=False, separators=(",", ":")),
                                  encoding="utf-8")
    prefix = f"{version}/"

    def to_main(path: str) -> str | None:
        if not path.startswith(prefix):
            return None
        inside = path[len(prefix):]
        for language in ("", "fr/"):
            for name in LEFT_OUT:
                if inside.startswith(f"{language}{name}/"):
                    if (site / inside).is_file():
                        return inside
                    return "ai/llms.txt" if name == "ai/dev" else "dev/index.html"
        return None

    return {"files": files, "rewritten": sitesize.rewrite_files(root, site, PAGE_END, to_main)}


def key(version: str) -> tuple[int, ...]:
    return tuple(int(part) for part in version.split("."))


def assemble(site: Path, versions: Path) -> None:
    if not (site / "index.html").is_file():
        sys.exit(f"versions.py: {site} holds no built site.")
    listed = [{"version": "main", "title": "main", "aliases": ["dev"], "path": ""}]
    found = []
    if versions.is_dir():
        for folder in versions.iterdir():
            if folder.is_dir() and VERSION.match(folder.name) and (folder / "version.json").is_file():
                found.append((folder, json.loads((folder / "version.json").read_text(encoding="utf-8"))))
    for folder, meta in sorted(found, key=lambda pair: key(pair[0].name), reverse=True):
        target = site / folder.name
        if target.exists():
            sys.exit(f"versions.py: the site built already holds {folder.name}/: a page of main may not take a version's address.")
        shutil.copytree(folder, target)
        guide_only(site, folder.name)
        listed.append({"version": folder.name, "title": folder.name, "aliases": [], "path": f"{folder.name}/", "date": meta.get("date", "")})
    # The newest published version is also "latest", as mike names it.
    if len(listed) > 1:
        listed[1]["aliases"].append("latest")
    (site / "versions.json").write_text(json.dumps(listed, indent=1) + "\n", encoding="utf-8")
    print(f"versions.py: main at the root, and {', '.join(v['version'] for v in listed[1:]) or 'no frozen version yet'}.")


def main(arguments: list[str]) -> None:
    if len(arguments) == 5 and arguments[0] == "freeze":
        freeze(Path(arguments[1]).resolve(), arguments[2], arguments[3], Path(arguments[4]).resolve())
    elif len(arguments) == 3 and arguments[0] == "assemble":
        assemble(Path(arguments[1]).resolve(), Path(arguments[2]).resolve())
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
