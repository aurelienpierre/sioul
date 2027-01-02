#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
"""The libraries of Cargo.lock: known flaws, licences, where they come from
(docs/building.md, "The libraries' known flaws"). cargo-deny reads them, with
the exceptions of deny.toml.

A licence, a source or a banned library fails: only a change here brings one.
A flaw is published whenever its finder wishes, so with `--since COMMIT` one
fails only on a library whose version that commit's Cargo.lock does not hold,
which the change brought; on any other it warns. Without `--since` every flaw
fails, as it does each night (night.yml).

    tools/check-libraries.py                  every flaw fails
    tools/check-libraries.py --since main     a flaw fails on what changed since main
    tools/check-libraries.py --self-test      its own rule, no cargo-deny needed

cargo-deny is the program CARGO_DENY names, or the one on the PATH. On GitHub
the result is in the run's summary too. A list of flaws that could not be read
warns with `--since` and fails without.
"""

import argparse
import json
import os
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# What only a change of code or of deny.toml brings.
FIXED_CHECKS = ("bans", "licenses", "sources")


def locked(text):
    """The (name, version) pairs a Cargo.lock holds."""
    return {(one["name"], one["version"]) for one in tomllib.loads(text).get("package", [])}


def flaws(lines):
    """cargo-deny's JSON lines: (the flaws that fail, what it only says, whether it finished)."""
    found, said, finished = [], [], False
    for line in lines:
        try:
            entry = json.loads(line)
        except ValueError:
            continue
        if entry.get("type") == "summary":
            finished = True
        if entry.get("type") != "diagnostic":
            continue
        fields = entry["fields"]
        crates = [graph["Krate"] for graph in fields.get("graphs", []) if "Krate" in graph]
        names = [(crate["name"], crate["version"]) for crate in crates]
        advisory = fields.get("advisory") or {}
        item = {"id": advisory.get("id", ""), "what": fields.get("message", ""), "crates": names, "kind": fields.get("code", "")}
        (found if fields.get("severity") == "error" else said).append(item)
    return found, said, finished


def judged(found, before):
    """The flaws that fail and those that warn. `before` is the lock file's pairs at the commit compared with, None for none."""
    failing, warning = [], []
    for item in found:
        # A flaw with no library named is not one to let pass.
        brought = before is None or not item["crates"] or any(crate not in before for crate in item["crates"])
        (failing if brought else warning).append(item)
    return failing, warning


def told(item):
    crates = ", ".join(f"{name} {version}" for name, version in item["crates"])
    link = f" (https://rustsec.org/advisories/{item['id']})" if item["id"] else ""
    return f"{crates or 'a library'}: {item['what']}{link}"


def report(failing, warning, said):
    """In the run's log, as GitHub's marks, and in its summary."""
    github = os.environ.get("GITHUB_ACTIONS") == "true"
    for item in failing:
        print(("::error title=A library with a known flaw::" if github else "FAILS  ") + told(item))
    for item in warning:
        print(("::warning title=A library with a known flaw::" if github else "warns  ") + told(item))
    for item in said:
        print("       " + told(item))
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if not summary or not (failing or warning):
        return
    with open(summary, "a", encoding="utf-8") as out:
        out.write("## Libraries with a known flaw\n\n")
        for title, items in (("This change brings them: the run fails", failing), ("Published since: the run goes on, the night's fails", warning)):
            if items:
                out.write(f"**{title}**\n\n" + "".join(f"- {told(item)}\n" for item in items) + "\n")
        out.write('What to do: docs/building.md, "The libraries\' known flaws".\n')


def self_test():
    def line(severity, name, version, code="vulnerability"):
        fields = {"severity": severity, "code": code, "message": "a flaw", "graphs": [{"Krate": {"name": name, "version": version}}], "advisory": {"id": "RUSTSEC-0000-0000"}}
        return json.dumps({"type": "diagnostic", "fields": fields})

    output = [line("error", "kept", "1.0.0"), line("error", "moved", "1.0.1"), line("warning", "kept", "1.0.0", "yanked"), "not JSON"]
    found, said, finished = flaws(output)
    assert len(found) == 2 and len(said) == 1 and not finished
    assert flaws([*output, '{"type":"summary","fields":{}}'])[2]
    before = locked('[[package]]\nname = "kept"\nversion = "1.0.0"\n[[package]]\nname = "moved"\nversion = "1.0.0"\n')
    failing, warning = judged(found, before)
    assert [item["crates"] for item in failing] == [[("moved", "1.0.1")]], failing
    assert [item["crates"] for item in warning] == [[("kept", "1.0.0")]], warning
    assert len(judged(found, None)[0]) == 2
    assert len(judged([{"crates": []}], before)[0]) == 1
    print("check-libraries.py: its own rule holds.")


def main():
    arguments = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    arguments.add_argument("--since", metavar="COMMIT")
    arguments.add_argument("--self-test", action="store_true")
    asked = arguments.parse_args()
    if asked.self_test:
        return self_test()

    before = None
    if asked.since:
        before = locked(subprocess.run(["git", "show", f"{asked.since}:Cargo.lock"], cwd=ROOT, check=True, capture_output=True, text=True).stdout)
    deny = [os.environ.get("CARGO_DENY", "cargo-deny"), "--locked"]

    fixed = subprocess.run([*deny, "check", *FIXED_CHECKS], cwd=ROOT, check=False).returncode
    read = subprocess.run([*deny, "--format", "json", "check", "advisories"], cwd=ROOT, check=False, capture_output=True, text=True)
    found, said, finished = flaws((read.stdout + read.stderr).splitlines())
    if not finished or (read.returncode and not found):
        print(read.stderr[-2000:], file=sys.stderr)
        mark = "warning" if asked.since else "error"
        print(f"::{mark} title=The libraries' known flaws::cargo-deny could not read them.")
        return 1 if fixed or not asked.since else 0
    failing, warning = judged(found, before)
    report(failing, warning, said)
    print(f"Known flaws: {len(failing)} that fail, {len(warning)} that warn.")
    return 1 if fixed or failing else 0


if __name__ == "__main__":
    sys.exit(main())
