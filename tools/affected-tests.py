#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
"""The tests that can see a change, and only those (docs/building.md, "Tests
scoped to a change").

    tools/affected-tests.py [--dry-run] [--ci] [--cargo-arg ARG]… BASE [HEAD]
    tools/affected-tests.py --all [--dry-run] [--ci] …
    tools/affected-tests.py --check

From `git diff --name-only BASE HEAD` (without HEAD: BASE against the working
tree, untracked files included), it says what it runs and why, then runs it
(not with --dry-run):

- a Rust file maps to its crate and its top module (`crates/sioul-core/src/
  agenda.rs` → sioul-core's `agenda::` tests; `share_switch_tests.rs`,
  declared by `#[path]` in share.rs, → sioul-sync's `share::`), found by
  walking the crate's `mod` declarations from lib.rs and main.rs;
- each module that names a changed module adds its own tests: in the same
  crate by `crate::agenda`, `super::agenda` or `crate::{agenda, …}`, in the
  crates built on it by `sioul_core::agenda` or `sioul_core::{agenda, …}`,
  integration tests (`tests/*.rs`) included. One level: a module that
  reaches the change through another one is the nightly full run's to see;
- the crate's root (lib.rs, main.rs) runs the whole crate, and the modules of
  the crates built on it that name one of its root items;
- a crate's Cargo.toml or build.rs runs that crate and every crate built on
  it, whole; the workspace's Cargo.toml or Cargo.lock, a workflow, a
  `.cargo` configuration, the toolchain file or this script run everything;
- another file of a crate (a Fluent file, a preset, a fixture) maps to the
  Rust files that name it (`include_str!`, a fixture's folder), else to the
  whole crate that holds it;
- a QML file maps to the tests of `crates/sioul-app/tests/qml/` that name it,
  or name a file that names it; a change that mentions an icon adds the
  window's icons test;
- Fluent files and code add `tools/check-messages.py`; Rust files
  `tools/check-store-door.py` and `tools/check-modules.py`; QML files `tools/check-plain-text.py`
  and `tools/check-kept-rows.py`; word packs `tools/check-word-packs.py`;
- the website, the notes (docs/, *.md), Android's own files and the other
  tools run nothing.

Each package is tested by a command of its own (one feature set each, as
docs/building.md says), its unit tests filtered by module, its integration
tests by name. The four XDG folders are fresh stand-ins for each command
(core `config::STAND_IN_MARK`). sioul-app's commands run on a D-Bus session
of their own on Linux (below).

--ci keeps to what GitHub runs, and no QML test (fast.yml at each push, the
tests that see the change; night.yml and build.yml, every one): with
--part tests (its job "tests"), the unit tests of sioul-core, sioul-sync and
the command line and their integration tests, every command over the same
packages and its own target selection, so that they share one compile, and
the manual's (sioul-manual), a command of its own;
with --part app (its job "window tests"), the window's unit tests (`--lib`,
filtered by module) and its icons, attach and idle tests, over sioul-app
alone. --half core or sync cuts the part "tests" in two, a job each, and lib
or cli the first of them in two again; --part
window is the fast run's (fast.yml): the window's unit tests alone; --shard
1/3 runs a third of each command's tests, for machines side by side. --all
runs that whole set (or, without --ci, every test of every crate). --check
verifies that every Rust file of every crate maps to a module, and the
mapping of a few known files; CI runs it.

On Linux, sioul-app's commands run inside `dbus-run-session`, so that no test
reaches the session bus of whoever runs it; on CI its unit tests' command
alone (there the program's absence is an error: install the `dbus` package),
the icons, attach and idle tests running with no bus, as their bounds were
measured.

Exits with 1 when a command failed, 2 on a usage error.
"""

from __future__ import annotations

import argparse
import functools
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CRATES = ["sioul-manual", "sioul-core", "sioul-sync", "sioul-learn", "sioul-cli", "sioul-app"]
# Who is built on whom (each crate's [dependencies]); kept by --check against the manifests.
DEPENDS = {
    "sioul-manual": [],
    "sioul-core": [],
    "sioul-sync": ["sioul-core"],
    "sioul-learn": ["sioul-core", "sioul-sync"],
    "sioul-cli": ["sioul-core", "sioul-sync", "sioul-learn", "sioul-manual"],
    "sioul-app": ["sioul-core", "sioul-sync", "sioul-learn", "sioul-manual"],
}
# What "Build on three systems" tests (--ci): the packages of its one test
# command, and the window's two tests that need no display.
CI_PACKAGES = ["sioul-core", "sioul-sync", "sioul-manual", "sioul-cli", "sioul-app"]
CI_APP_TESTS = {"icons", "attach", "idle"}
# A change here can reach every test: everything runs.
EVERYTHING = [
    re.compile(r"^Cargo\.(toml|lock)$"),
    re.compile(r"^\.cargo/"),
    re.compile(r"^rust-toolchain(\.toml)?$"),
    re.compile(r"^\.github/workflows/fast\.yml$"),
    re.compile(r"^tools/affected-tests\.py$"),
]
# The scenarios of a life (docs/building.md, "Scenarios of a life") and the
# files both their runners share.
LIFE = ("tests/life/", "crates/sioul-core/tests/life/")
# The guide the window's manual is cut from (docs/manual.md): a section renamed
# or taken out breaks a « ? », which sioul-manual's tests see.
GUIDE = re.compile(r"^website/(docs/guide|po/[a-z-]+/guide)/")
# Nothing of the code's tests reads these.
NOTHING = [
    re.compile(r"^website/"),
    re.compile(r"^docs/"),
    re.compile(r"\.md$"),
    re.compile(r"^android/"),
    re.compile(r"^\.github/"),
    re.compile(r"^packaging/"),
    re.compile(r"^\.well-known/"),
    re.compile(r"^(LICENSE|NOTICES\.md|SECURITY\.md|sonar-project\.properties|\.gitignore|\.gitattributes)$"),
]
# The checks of tools/ that run offline in seconds, by what they read.
CHECKS = [
    (re.compile(r"\.(rs|qml|js|ftl)$|^tools/check-messages\.py$"), ["python3", "tools/check-messages.py"]),
    (re.compile(r"^crates/.*\.rs$|^tools/check-store-door\.py$"), ["python3", "tools/check-store-door.py"]),
    (re.compile(r"^crates/.*\.rs$|^tools/(check-modules\.py|modules-allowed\.txt)$"), ["python3", "tools/check-modules.py"]),
    (re.compile(r"^crates/sioul-app/qml/.*\.qml$|^tools/check-plain-text\.py$"), ["python3", "tools/check-plain-text.py"]),
    (re.compile(r"^crates/sioul-app/qml/.*\.qml$|^tools/check-kept-rows\.py$"), ["python3", "tools/check-kept-rows.py"]),
    (re.compile(r"^crates/sioul-core/data/words/|^tools/check-word-packs\.py$|^tools/word-packs-kept\.toml$"), ["python3", "tools/check-word-packs.py"]),
]

MOD_DECL = re.compile(r"^[ \t]*(?:pub(?:\([^)]*\))?\s+)?mod\s+([A-Za-z_][A-Za-z0-9_]*)\s*;", re.M)
PATH_ATTR = re.compile(r'#\[path\s*=\s*"([^"]+)"\]')
IDENT = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")


@dataclass
class Crate:
    name: str
    folder: Path
    # Rust file (relative to ROOT) → (target, module path): target "lib" or "bin:NAME".
    modules: dict[str, tuple[str, tuple[str, ...]]] = field(default_factory=dict)
    # The files compiled only for tests (declared under #[cfg(test)], or inside such a module).
    test_only: set[str] = field(default_factory=set)
    tests: dict[str, str] = field(default_factory=dict)  # tests/NAME.rs → NAME
    bins: dict[str, str] = field(default_factory=dict)  # main file → bin name

    @property
    def ident(self) -> str:
        return self.name.replace("-", "_")


def read(path: Path) -> str:
    try:
        return path.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return ""


def walk_modules(crate: Crate, file: Path, target: str, path: tuple[str, ...], is_mod_rs: bool, test_only: bool = False) -> None:
    """Records `file` as module `path` of `target`, then the modules it declares."""
    rel = file.relative_to(ROOT).as_posix()
    if rel in crate.modules:
        return
    crate.modules[rel] = (target, path)
    if test_only:
        crate.test_only.add(rel)
    text = read(file)
    for match in MOD_DECL.finditer(text):
        name = match.group(1)
        # The attributes right above the declaration (#[cfg(test)], #[path = "…"]).
        head = text[max(0, match.start() - 400):match.start()]
        lines = head.rstrip().splitlines()
        given = None
        for_tests = test_only
        for line in reversed(lines):
            stripped = line.strip()
            if not stripped.startswith(("#[", "//")):
                break
            found = PATH_ATTR.search(stripped)
            if found:
                given = found.group(1)
            if re.match(r"#\[cfg\(test\)\]", stripped):
                for_tests = True
        base = file.parent if is_mod_rs else file.parent / file.stem
        if given is not None:
            child = (file.parent / given).resolve()
            child_mod_rs = child.name == "mod.rs"
        else:
            child = base / f"{name}.rs"
            child_mod_rs = False
            if not child.exists():
                child = base / name / "mod.rs"
                child_mod_rs = True
        if child.exists() and ROOT in child.parents:
            walk_modules(crate, child, target, path + (name,), child_mod_rs, for_tests)


def load_crates() -> dict[str, Crate]:
    crates = {}
    for name in CRATES:
        folder = ROOT / "crates" / name
        crate = Crate(name, folder)
        manifest = read(folder / "Cargo.toml")
        lib = folder / "src" / "lib.rs"
        if lib.exists():
            walk_modules(crate, lib, "lib", (), True)
        main = folder / "src" / "main.rs"
        if main.exists():
            bin_name = name
            found = re.search(r'\[\[bin\]\]\s*\nname\s*=\s*"([^"]+)"', manifest)
            if found:
                bin_name = found.group(1)
            crate.bins[main.relative_to(ROOT).as_posix()] = bin_name
            walk_modules(crate, main, f"bin:{bin_name}", (), True)
        tests = folder / "tests"
        if tests.is_dir():
            for test in sorted(tests.glob("*.rs")):
                crate.tests[test.relative_to(ROOT).as_posix()] = test.stem
        crates[name] = crate
    return crates


def root_test_modules(text: str) -> list[str]:
    """Filters for the tests written inline in a crate's root under
    #[cfg(test)]: `name::` for a module of a distinctive name, each test's
    `tests::its_name` for a module named `tests` (a test's name is matched by
    substring, and `tests::` alone would match nearly every test)."""
    filters = []
    for match in re.finditer(r"#\[cfg\(test\)\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\s+([A-Za-z_][A-Za-z0-9_]*)\s*\{", text):
        name = match.group(1)
        if name != "tests":
            filters.append(name)
            continue
        inside = braces(text, match.end() - 1)
        filters += [f"{name}::{test}" for test in re.findall(r"#\[test\][^{;]*?fn\s+([A-Za-z_][A-Za-z0-9_]*)", inside)]
    return filters


def braces(text: str, start: int) -> str:
    """The text inside the braces opening at `start`, nested ones included."""
    depth = 0
    for index in range(start, min(len(text), start + 4000)):
        if text[index] == "{":
            depth += 1
        elif text[index] == "}":
            depth -= 1
            if depth == 0:
                return text[start + 1:index]
    return ""


# Asked of the same files for every file changed: read once each (a branch far
# from its base took four minutes, and the step past its ten).
@functools.cache
def first_names(text: str, prefix: str) -> frozenset[str]:
    """The first names after `prefix::`, `prefix::{a, b::c}` included."""
    names = set()
    for match in re.finditer(rf"\b{prefix}::", text):
        if text.startswith("{", match.end()):
            inside = braces(text, match.end())
            depth = 0
            item = ""
            for char in inside + ",":
                if char == "{":
                    depth += 1
                elif char == "}":
                    depth -= 1
                if char == "," and depth == 0:
                    found = IDENT.match(item.strip())
                    if found:
                        names.add(found.group(0))
                    item = ""
                else:
                    item += char
        else:
            found = IDENT.match(text, match.end())
            if found:
                names.add(found.group(0))
    return frozenset(names)


@dataclass
class Plan:
    # (crate, target) → filters; None means every test of that target.
    units: dict[tuple[str, str], set[str] | None] = field(default_factory=dict)
    integration: dict[str, set[str]] = field(default_factory=dict)  # crate → test names
    whole: set[str] = field(default_factory=set)  # crates run whole
    qml: set[str] = field(default_factory=set)
    checks: list[list[str]] = field(default_factory=list)
    why: list[str] = field(default_factory=list)
    everything: bool = False

    def unit(self, crate: str, target: str, module: str | None, reason: str) -> None:
        key = (crate, target)
        if module is None:
            self.units[key] = None
        elif self.units.get(key, set()) is not None:
            self.units.setdefault(key, set()).add(module if "::" in module else f"{module}::")
        self.why.append(reason)

    def test(self, crate: str, name: str, reason: str) -> None:
        self.integration.setdefault(crate, set()).add(name)
        self.why.append(reason)

    def check(self, command: list[str]) -> None:
        if command not in self.checks:
            self.checks.append(command)


class Index:
    def __init__(self) -> None:
        self.crates = load_crates()
        # Every Rust file: (crate, its text).
        self.files: dict[str, tuple[str, str]] = {}
        for crate in self.crates.values():
            for rel in list(crate.modules) + list(crate.tests):
                self.files[rel] = (crate.name, read(ROOT / rel))
            for extra in sorted((crate.folder / "tests").rglob("*.rs")) if (crate.folder / "tests").is_dir() else []:
                rel = extra.relative_to(ROOT).as_posix()
                self.files.setdefault(rel, (crate.name, read(extra)))
        self.root_items = {name: self.top_modules(name) for name in self.crates}

    def top_modules(self, crate: str) -> set[str]:
        return {path[0] for (target, path) in self.crates[crate].modules.values() if path and target == "lib"}

    def owner(self, rel: str) -> tuple[str, str, tuple[str, ...]] | None:
        """(crate, target, module path) of a Rust file of a crate's src/."""
        for crate in self.crates.values():
            if rel in crate.modules:
                target, path = crate.modules[rel]
                return crate.name, target, path
        return None

    def dependents(self, crate: str) -> list[str]:
        return [name for name, deps in DEPENDS.items() if crate in deps]

    def users(self, crate: str, target: str, module: str | None, plan: Plan, because: str) -> None:
        """The modules and integration tests that name `module` of `crate`
        (None: one of its root items)."""
        own = self.crates[crate]
        tops = self.root_items[crate]
        for rel, (holder, text) in self.files.items():
            if holder == crate:
                where = own.modules.get(rel)
                if where is None:
                    # An integration test of the crate itself names it by the crate's name.
                    named = first_names(text, own.ident)
                    if (module in named) if module else bool(named - tops):
                        if rel in own.tests:
                            plan.test(crate, own.tests[rel], f"{rel} names {crate}'s {module or 'root'} ({because})")
                    continue
                their_target, path = where
                if their_target != target or (module and path and path[0] == module):
                    continue
                if not path:
                    named = first_names(text, "crate") | first_names(text, "self")
                    if module and (module in named or re.search(rf"\b{module}::", text)):
                        for inline in root_test_modules(text):
                            plan.unit(crate, target, inline, f"{rel} names {module} ({because})")
                    continue
                named = first_names(text, "crate")
                if len(path) == 1:
                    named |= first_names(text, "super")
                if (module in named) if module else bool(named - tops - {"self"}):
                    plan.unit(crate, target, path[0], f"{rel} names {module or 'the root'} ({because})")
            elif crate in DEPENDS.get(holder, []) and target == "lib":
                named = first_names(text, own.ident)
                if not ((module in named) if module else bool(named - tops)):
                    continue
                theirs = self.crates[holder]
                if rel in theirs.tests:
                    plan.test(holder, theirs.tests[rel], f"{rel} names {own.ident}::{module or '(root)'} ({because})")
                elif rel in theirs.modules:
                    their_target, path = theirs.modules[rel]
                    if path:
                        plan.unit(holder, their_target, path[0], f"{rel} names {own.ident}::{module or '(root)'} ({because})")
                    else:
                        # A crate's root: the test modules written in it, not the whole crate.
                        for inline in root_test_modules(text):
                            plan.unit(holder, their_target, inline, f"{rel} names {own.ident}::{module or '(root)'} ({because})")

    def whole(self, crate: str, plan: Plan, reason: str, with_dependents: bool) -> None:
        todo = [crate]
        while todo:
            name = todo.pop()
            if name in plan.whole:
                continue
            plan.whole.add(name)
            plan.why.append(f"{name}, whole: {reason}")
            if with_dependents:
                todo.extend(self.dependents(name))

    def mentions(self, rel: str) -> list[str]:
        """The Rust files that name a data file by the longest tail of its path
        (its name, else its folder), searched in its own crate when it is in one."""
        parts = Path(rel).parts
        within = None
        if len(parts) > 2 and parts[0] == "crates" and parts[1] in self.crates:
            within = parts[1]
            parts = parts[2:]
        tails = ["/".join(parts[index:]) for index in range(len(parts))]
        if Path(rel).suffix in (".cpp", ".cc", ".mm"):
            # C++: the Rust bridge that includes its header.
            tails += [tail.rsplit(".", 1)[0] + ".h" for tail in list(tails)]
        folder = "/".join(parts[:-1])
        if folder:
            tails += ["/".join(parts[index:-1]) for index in range(len(parts) - 1)]
        for tail in tails:
            if len(tail) < 4:
                continue
            found = [f for f, (holder, text) in self.files.items() if (within is None or holder == within) and tail in text]
            if found:
                return found
        return []


QML_DIR = "crates/sioul-app/qml/"
QML_TESTS = ROOT / "crates/sioul-app/tests/qml"


@functools.cache
def words_of(path: Path) -> frozenset[str]:
    """The whole words of a QML file, read once however many files changed."""
    return frozenset(re.findall(r"\w+", read(path)))


def qml_tests_for(rel: str, plan: Plan) -> None:
    name = Path(rel).stem
    if rel.startswith("crates/sioul-app/tests/qml/"):
        if Path(rel).name.startswith("tst_") and rel.endswith(".qml"):
            # A test the change removed has nothing left to run (a branch that replaced
            # tst_mealnow.qml by tst_nowcard.qml failed on "no tst_mealnow.qml", 15 December 2026).
            if (ROOT / rel).exists():
                plan.qml.add(Path(rel).name)
                plan.why.append(f"{rel}: itself")
            else:
                plan.why.append(f"{rel}: removed, nothing to run")
        else:
            for test in QML_TESTS.glob("tst_*.qml"):
                if Path(rel).stem in read(test) or Path(rel).name in read(test):
                    plan.qml.add(test.name)
            plan.why.append(f"{rel}: the QML tests that name it")
        return
    if not name[:1].isupper():
        # Not a type (main.qml, a script): the tests that name its file.
        for test in QML_TESTS.glob("tst_*.qml"):
            if Path(rel).name in read(test):
                plan.qml.add(test.name)
        plan.why.append(f"{rel}: the QML tests that name {Path(rel).name}")
        return
    names = {name}
    # One level: the types that use it.
    for other in (ROOT / QML_DIR).rglob("*.qml"):
        if other.stem != name and other.stem[:1].isupper() and name in words_of(other):
            names.add(other.stem)
    for test in QML_TESTS.glob("tst_*.qml"):
        if not names.isdisjoint(words_of(test)):
            plan.qml.add(test.name)
    plan.why.append(f"{rel}: the QML tests that name {name} or a file using it")


def changed_files(base: str, head: str | None) -> list[str]:
    def git(*args: str) -> list[str]:
        out = subprocess.run(["git", "-C", str(ROOT), *args], capture_output=True, text=True)
        if out.returncode != 0:
            raise SystemExit(f"affected-tests: git {' '.join(args)} failed: {out.stderr.strip()}")
        return [line for line in out.stdout.splitlines() if line]
    if head:
        return git("diff", "--name-only", base, head)
    return sorted(set(git("diff", "--name-only", base)) | set(git("ls-files", "--others", "--exclude-standard")))


def diff_mentions_icon(base: str, head: str | None, rel: str) -> bool:
    args = ["git", "-C", str(ROOT), "diff", "-U0", base] + ([head] if head else []) + ["--", rel]
    out = subprocess.run(args, capture_output=True, text=True).stdout
    return any(line[:1] in "+-" and "icon" in line.lower() for line in out.splitlines() if not line.startswith(("+++", "---")))


def plan_for(files: list[str], index: Index, base: str | None, head: str | None) -> Plan:
    plan = Plan()
    for rel in files:
        if any(rule.search(rel) for rule in EVERYTHING):
            plan.everything = True
            plan.why.append(f"{rel}: every test can see it")
            continue
        for pattern, command in CHECKS:
            if pattern.search(rel):
                plan.check(command)
        if rel.startswith(QML_DIR) or rel.startswith("crates/sioul-app/tests/qml/"):
            if rel.endswith((".qml", ".js")) or rel.startswith("crates/sioul-app/tests/qml/"):
                qml_tests_for(rel, plan)
                if rel.startswith(QML_DIR) and (base is None or diff_mentions_icon(base, head, rel)):
                    plan.test("sioul-app", "icons", f"{rel}: its change names an icon")
                continue
        if GUIDE.search(rel):
            plan.unit("sioul-manual", "lib", None, f"{rel}: the manual in the window is cut from it")
            continue
        if rel.startswith(LIFE):
            # The scenarios of a life, their reader and their writer: played by the
            # core (tests/life.rs) and through MCP (mcp::tests::life), whose #[path]
            # reaches them from the command line's sources.
            plan.test("sioul-core", "life", f"{rel}: the scenarios of a life, played by the core")
            plan.unit("sioul-cli", "bin:sioul", "mcp::tests::life", f"{rel}: the scenarios of a life, played through MCP")
            continue
        parts = Path(rel).parts
        if rel.startswith("crates/sioul-app/cpp/"):
            # The window's C++ (Qt types the QML uses, built by build.rs): the
            # window's integration tests that name it, else all of them; the
            # QML tests run on stand-ins and never see it.
            stem = Path(rel).stem.lower()
            tests = index.crates["sioul-app"].tests
            named = [name for source, name in tests.items() if stem in index.files[source][1].lower()]
            for name in named or tests.values():
                plan.test("sioul-app", name, f"{rel}: the window's C++, {'named in' if named else 'built into'} tests/{name}.rs")
            continue
        if len(parts) >= 3 and parts[0] == "crates" and parts[1] in index.crates:
            crate = parts[1]
            if parts[2] in ("Cargo.toml", "build.rs"):
                index.whole(crate, plan, f"{rel} changed", with_dependents=True)
                continue
            owner = index.owner(rel)
            if owner:
                _, target, path = owner
                if not path:
                    plan.unit(crate, target, None, f"{rel}: the crate's root, every unit test of its {target}")
                    if target == "lib":
                        for name, test in index.crates[crate].tests.items():
                            plan.test(crate, test, f"{rel}: the crate's root")
                    index.users(crate, target, None, plan, rel)
                elif rel in index.crates[crate].test_only:
                    # Compiled for tests alone: no other module sees it.
                    plan.unit(crate, target, "::".join(path), f"{rel} is {crate}'s {'::'.join(path)}, compiled for tests alone")
                else:
                    plan.unit(crate, target, path[0], f"{rel} is {crate}'s {'::'.join(path)}")
                    index.users(crate, target, path[0], plan, rel)
                continue
            if rel in index.crates[crate].tests:
                plan.test(crate, index.crates[crate].tests[rel], f"{rel}: itself")
                continue
        if not os.path.exists(ROOT / rel) and not rel.endswith(".rs"):
            # A file taken away: whatever named it, as for any data file below.
            pass
        if any(rule.search(rel) for rule in NOTHING):
            plan.why.append(f"{rel}: no test reads it")
            continue
        named = index.mentions(rel)
        if named:
            for source in named:
                owner = index.owner(source)
                crate = index.files[source][0]
                if owner:
                    _, target, path = owner
                    if path:
                        plan.unit(crate, target, path[0], f"{rel} is named in {source}")
                    else:
                        for inline in root_test_modules(index.files[source][1]):
                            plan.unit(crate, target, inline, f"{rel} is named in {source}")
                elif source in index.crates[crate].tests:
                    plan.test(crate, index.crates[crate].tests[source], f"{rel} is named in {source}")
                else:
                    index.whole(crate, plan, f"{rel} is named in {source}", with_dependents=False)
            continue
        if len(parts) >= 3 and parts[0] == "crates" and parts[1] in index.crates:
            index.whole(parts[1], plan, f"{rel}: no Rust file names it, so the whole crate", with_dependents=False)
            continue
        if rel == "tools/open-store.py":
            plan.unit("sioul-sync", "lib", "storekey", f"{rel} opens the store these tests make")
            continue
        if rel.startswith("tools/") or rel.startswith("presets/") or rel.startswith("data/") or rel.startswith("examples/"):
            plan.why.append(f"{rel}: no test reads it")
            continue
        plan.why.append(f"{rel}: unknown to the map, so everything runs")
        plan.everything = True
    return plan


def commands(plan: Plan, index: Index, ci: bool, part: str, cargo_args: list[str], half: str | None = None) -> list[tuple[str, list[str]]]:
    """(package, command) pairs.

    Without --ci, one package per command (each its own feature set, as
    builders run them). With --ci, part "tests": every command over the
    same packages as CI's test command (one feature set, one compile),
    each selecting its targets; part "app": the window's unit tests, then its
    icons, attach and idle tests, commands of their own over sioul-app alone
    (their package set is another compile, which CI makes in a job of its
    own, the "window tests"). With `half` too, part "tests" cut in two by
    package, a job each: "core" (sioul-core and the command line) or "sync"
    (sioul-sync, whose simulations are the longest), each compiling its own
    tests alone; "lib" (sioul-core) and "cli" (the command line) are "core"
    cut in two."""
    out: list[tuple[str, list[str]]] = []
    def state(crate: str, target: str):
        """None: every test of it; a set: those filters; False: nothing."""
        if plan.everything or crate in plan.whole:
            return None
        return plan.units.get((crate, target), False)
    def integration(crate: str) -> set[str]:
        if plan.everything or crate in plan.whole:
            return set(index.crates[crate].tests.values())
        return set(plan.integration.get(crate, set()))
    if not ci:
        for crate in CRATES:
            base = ["cargo", "test", *cargo_args, "-p", crate]
            if plan.everything or crate in plan.whole:
                out.append((crate, base))
                continue
            for (name, target), filters in sorted(plan.units.items(), key=lambda item: (item[0][0], item[0][1])):
                if name != crate:
                    continue
                selector = ["--lib"] if target == "lib" else ["--bin", target.split(":", 1)[1]]
                out.append((crate, base + selector + (["--", *sorted(filters)] if filters else [])))
            tests = integration(crate)
            if tests:
                out.append((crate, base + [arg for test in sorted(tests) for arg in ("--test", test)]))
        return out
    if part == "app":
        base = ["cargo", "test", *cargo_args, "-p", "sioul-app"]
        # The window's unit tests (the #[cfg(test)] modules of
        # crates/sioul-app/src), filtered by module as the other crates' are,
        # every one of them on a whole run. A command of their own: the
        # filters would also pick among the integration tests' names.
        lib = state("sioul-app", "lib")
        if lib is not False:
            out.append(("sioul-app", base + ["--lib"] + (["--", *sorted(lib)] if lib else [])))
        tests = integration("sioul-app") & CI_APP_TESTS
        if plan.everything or "sioul-app" in plan.whole:
            tests = set(CI_APP_TESTS)
        if tests:
            out.append(("sioul-app", base + [a for t in sorted(tests) for a in ("--test", t)]))
        return out
    if part == "window":
        # The fast run's: the unit tests alone (those that read the sources
        # have tools/source-tests.sh, which compiles no window).
        lib = state("sioul-app", "lib")
        if lib is not False:
            out.append(("sioul-app", ["cargo", "test", *cargo_args, "-p", "sioul-app", "--lib"] + (["--", *sorted(lib)] if lib else [])))
        return out
    if half == "sync":
        # The feature the command line's tests ask of it when they are in the
        # same command: no test reaches the person's keyring.
        base = ["cargo", "test", *cargo_args, "-p", "sioul-sync", "--features", "no-keyring"]
        if plan.everything or "sioul-sync" in plan.whole:
            return [("sioul-sync", base)]
        lib = state("sioul-sync", "lib")
        if lib is not False:
            out.append(("sioul-sync", base + ["--lib"] + (["--", *sorted(lib)] if lib else [])))
        tests = integration("sioul-sync")
        if tests:
            out.append(("sioul-sync", base + [arg for test in sorted(tests) for arg in ("--test", test)]))
        return out
    if half in ("core", "lib", "cli"):
        mine = {"core": ["sioul-core", "sioul-manual", "sioul-cli"], "lib": ["sioul-core", "sioul-manual"], "cli": ["sioul-cli"]}[half]
        base = ["cargo", "test", *cargo_args, *(arg for name in mine for arg in ("-p", name))]
        if plan.everything:
            return [(", ".join(mine), base)]
        if "sioul-manual" in mine and state("sioul-manual", "lib") is not False:
            out.append(("sioul-manual", ["cargo", "test", *cargo_args, "-p", "sioul-manual"]))
        for crate, target, selector in (("sioul-core", "lib", ["--lib"]), ("sioul-cli", "bin:sioul", ["--bin", "sioul"])):
            wanted = state(crate, target) if crate in mine else False
            if wanted is not False:
                out.append((crate, base + selector + (["--", *sorted(wanted)] if wanted else [])))
        crates = [crate for crate in ("sioul-core", "sioul-cli") if crate in mine]
        tests = set().union(*(integration(crate) for crate in crates))
        if tests:
            out.append((", ".join(crates), base + [arg for test in sorted(tests) for arg in ("--test", test)]))
        return out
    packages = [arg for name in ("sioul-core", "sioul-sync", "sioul-manual", "sioul-cli") for arg in ("-p", name)]
    base = ["cargo", "test", *cargo_args, *packages]
    if plan.everything:
        # The whole: CI's one test command as it always was, doc tests included.
        return [("tests", base)]
    if state("sioul-manual", "lib") is not False:
        # Seconds, and built on nothing of Sioul's: a command of its own.
        out.append(("tests", ["cargo", "test", *cargo_args, "-p", "sioul-manual"]))
    core, sync = state("sioul-core", "lib"), state("sioul-sync", "lib")
    if core is not False or sync is not False:
        # --lib runs both crates' unit tests with the same filters (a test's
        # name is matched by substring): the union of both crates' filters,
        # every test of both when sync needs all of its own (sioul-core's
        # whole run takes a minute or two), and sioul-core's top modules beside
        # sioul-sync's filters when sioul-core needs all of its own.
        if sync is None:
            filters: set[str] | None = None
        elif core is None:
            filters = set(sync or set()) | {f"{name}::" for name in index.top_modules("sioul-core")} | {"tests::"}
        else:
            filters = set(core or set()) | set(sync or set())
        out.append(("tests", base + ["--lib"] + (["--", *sorted(filters)] if filters else [])))
    cli = state("sioul-cli", "bin:sioul")
    if cli is not False:
        out.append(("tests", base + ["--bin", "sioul"] + (["--", *sorted(cli)] if cli else [])))
    tests = integration("sioul-core") | integration("sioul-sync") | integration("sioul-cli")
    if tests:
        out.append(("tests", base + [arg for test in sorted(tests) for arg in ("--test", test)]))
    return out


def part_of(shard: str) -> tuple[int, int]:
    """"2/3" → (2, 3)."""
    one, _, of = shard.partition("/")
    if not (one.isdigit() and of.isdigit() and 1 <= int(one) <= int(of)):
        raise SystemExit(f"affected-tests: --shard {shard}: written 1/3, 2/3 or 3/3")
    return int(one), int(of)


def run_shard(command: list[str], shard: str, env: dict[str, str]) -> int:
    """One machine's part of a cargo test command: the test programs built, their
    tests listed, and every nth run, by name. Neighbours, often as long as each
    other, fall on different machines; every test is on exactly one."""
    one, of = part_of(shard)
    cut = command.index("--") if "--" in command else len(command)
    cargo, filters = command[:cut], command[cut + 1:]
    built = subprocess.run([*cargo, "--no-run", "--message-format=json-render-diagnostics"], cwd=ROOT, env=env, stdout=subprocess.PIPE, text=True)
    if built.returncode != 0:
        return built.returncode
    failed, ran, started = 0, 0, time.monotonic()
    for line in built.stdout.splitlines():
        message = json.loads(line) if line.startswith("{") else {}
        if message.get("reason") != "compiler-artifact" or not message.get("executable") or not message["profile"]["test"]:
            continue
        program, folder = message["executable"], Path(message["manifest_path"]).parent
        env = {**env, "CARGO_MANIFEST_DIR": str(folder)}
        listed = subprocess.run([program, "--list", "--format", "terse", *filters], cwd=folder, env=env, stdout=subprocess.PIPE, text=True, check=True).stdout
        names = sorted(name[:-len(": test")] for name in listed.splitlines() if name.endswith(": test"))
        mine = names[one - 1::of]
        print(f"affected-tests: {Path(program).name}: {len(mine)} of {len(names)} tests (part {shard})", flush=True)
        if mine:
            ran += len(mine)
            failed += subprocess.run([program, "--exact", *mine], cwd=folder, env=env).returncode != 0
    print(f"affected-tests: {ran} tests in this part, in {time.monotonic() - started:.0f} s once built", flush=True)
    return 1 if failed else 0


def stand_ins(where: Path) -> dict[str, str]:
    shutil.rmtree(where, ignore_errors=True)
    env = {}
    for folder in ("config", "data", "state", "cache"):
        path = where / folder
        path.mkdir(parents=True, exist_ok=True)
        (path / ".sioul-stand-in").write_text("A folder made for Sioul's tests.\n", encoding="utf-8")
        env[f"XDG_{folder.upper()}_HOME"] = str(path)
    return env


def self_check(index: Index) -> int:
    problems = []
    for crate in index.crates.values():
        for source in sorted((crate.folder / "src").rglob("*.rs")):
            rel = source.relative_to(ROOT).as_posix()
            if rel not in crate.modules:
                problems.append(f"{rel}: no module declares it (a #[path] the map cannot read, or a file left behind)")
        manifest = read(crate.folder / "Cargo.toml")
        normal = manifest.split("[dev-dependencies]")[0]
        deps = sorted(set(re.findall(r'^(sioul-[a-z]+)\s*=', normal, re.M)) - {crate.name})
        if deps != sorted(DEPENDS[crate.name]):
            problems.append(f"crates/{crate.name}/Cargo.toml: built on {deps}, DEPENDS says {sorted(DEPENDS[crate.name])}")
    known = {
        "crates/sioul-core/src/agenda.rs": ("sioul-core", "lib", ("agenda",)),
        "crates/sioul-sync/src/share_switch_tests.rs": ("sioul-sync", "lib", ("share", "switch_tests")),
        "crates/sioul-core/src/lib.rs": ("sioul-core", "lib", ()),
    }
    for rel, expected in known.items():
        if (ROOT / rel).exists() and index.owner(rel) != expected:
            problems.append(f"{rel}: mapped to {index.owner(rel)}, expected {expected}")
    plan = plan_for(["crates/sioul-core/src/agenda.rs"], index, None, None)
    if not plan.units.get(("sioul-core", "lib")) or "agenda::" not in plan.units[("sioul-core", "lib")]:
        problems.append("a change of agenda.rs does not run sioul-core's agenda:: tests")
    if not any(crate != "sioul-core" for crate, _ in plan.units):
        problems.append("a change of agenda.rs reaches no crate built on sioul-core")
    plan = plan_for(["docs/building.md", "website/docs/index.md"], index, None, None)
    if plan.units or plan.integration or plan.whole or plan.everything:
        problems.append("the notes and the website run tests")
    for problem in problems:
        print(f"affected-tests --check: {problem}")
    if problems:
        return 1
    files = sum(len(crate.modules) for crate in index.crates.values())
    print(f"affected-tests --check: {files} Rust files mapped to their modules, {len(index.files) - files} test files")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0], formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("base", nargs="?", help="the commit to compare with")
    parser.add_argument("head", nargs="?", help="the commit compared (default: the working tree)")
    parser.add_argument("--dry-run", action="store_true", help="say what would run, run nothing")
    parser.add_argument("--ci", action="store_true", help="only what GitHub runs, one feature set")
    parser.add_argument("--part", choices=["tests", "app", "window"], default="tests",
                        help="with --ci: the core, sync and command line's tests, or the window's unit tests and its icons, attach and idle, "
                             "or (the fast run) the window's unit tests alone")
    parser.add_argument("--half", choices=["core", "lib", "cli", "sync"],
                        help="with --ci --part tests: sioul-core and the command line's alone (lib and cli: each of the two), or sioul-sync's alone (a job each)")
    parser.add_argument("--shard", help="1/3, 2/3…: one part of each command's tests, for machines side by side")
    parser.add_argument("--all", action="store_true", help="every test (of the CI set with --ci)")
    parser.add_argument("--check", action="store_true", help="check the map, run nothing")
    parser.add_argument("--cargo-arg", action="append", default=[], help="passed to every cargo command (--release, --locked)")
    parser.add_argument("--no-qml", action="store_true", help="no QML test")
    parser.add_argument("--no-locale-too", action="store_true",
                        help="run sioul-app's commands a second time with no locale (as CI)")
    parser.add_argument("--github-output", action="store_true",
                        help="with --ci: write tests=, lib=, cli=, sync=, app=, window= and full= (true or false) to $GITHUB_OUTPUT")
    parser.add_argument("--files", nargs="*", help="these files instead of a diff (to try the map)")
    args = parser.parse_args()

    index = Index()
    if args.check:
        return self_check(index)

    base = head = None
    if args.all:
        plan = Plan(everything=True, why=["--all: every test"])
    elif args.files is not None:
        plan = plan_for(args.files, index, None, None)
        print(f"affected-tests: {len(args.files)} file(s) given")
    else:
        if not args.base:
            parser.print_usage(sys.stderr)
            return 2
        base, head = args.base, args.head
        known = not re.fullmatch(r"0+", base) and subprocess.run(
            ["git", "-C", str(ROOT), "cat-file", "-e", f"{base}^{{commit}}"], capture_output=True).returncode == 0
        if not known:
            plan = Plan(everything=True, why=[f"{base}: not a commit here (a new branch, a forced push), so everything"])
        else:
            files = changed_files(base, head)
            print(f"affected-tests: {len(files)} file(s) changed since {base}")
            plan = plan_for(files, index, base, head)

    if args.github_output:
        tests = commands(plan, index, True, "tests", [])
        lib = commands(plan, index, True, "tests", [], "lib")
        cli = commands(plan, index, True, "tests", [], "cli")
        sync = commands(plan, index, True, "tests", [], "sync")
        window = commands(plan, index, True, "window", [])
        app = commands(plan, index, True, "app", [])
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
            out.write(f"tests={'true' if tests else 'false'}\napp={'true' if app else 'false'}\nfull={'true' if plan.everything else 'false'}\n"
                      f"lib={'true' if lib else 'false'}\ncli={'true' if cli else 'false'}\nsync={'true' if sync else 'false'}\nwindow={'true' if window else 'false'}\n")
    run = commands(plan, index, args.ci, args.part, args.cargo_arg, args.half)
    qml = [] if (args.ci or args.no_qml) else (sorted(p.name for p in QML_TESTS.glob("tst_*.qml")) if plan.everything else sorted(plan.qml))
    checks = [] if args.ci else ([command for _, command in CHECKS] if plan.everything else plan.checks)

    seen = set()
    for reason in plan.why:
        if reason not in seen:
            seen.add(reason)
            print(f"  why: {reason}")
    if not run and not qml and not checks:
        print("affected-tests: nothing to run")
        return 0
    for command in checks:
        print(f"  run: {' '.join(command)}")
    for _, command in run:
        print(f"  run: {' '.join(command)}")
    if qml:
        print(f"  run: tools/qml-test.sh {' '.join(qml)}")
    sys.stdout.flush()
    if args.dry_run:
        return 0

    failed = []
    scratch = Path(os.environ.get("CARGO_TARGET_DIR") or ROOT / "target") / "affected-tests"
    for command in checks:
        if subprocess.run(command, cwd=ROOT).returncode != 0:
            failed.append(" ".join(command))
    # The window's tests on a session bus of their own on Linux. On a computer,
    # every command of sioul-app: the desktop's bus would be reached otherwise
    # (notifications, the tray, the keyring's service). On CI, the unit tests'
    # alone: the icons, attach and idle tests ran there with no bus at all,
    # and idle's bounds were measured so (on a bus with no notification
    # server, the notices' retries alone wrote 27 times in its minute, run
    # 49267219250). A computer without the program runs them as they are; CI
    # without it stops, since a unit test that needs a bus would fail for the
    # runner's sake.
    def on_bus(crate: str, command: list[str]) -> bool:
        return sys.platform.startswith("linux") and crate == "sioul-app" and (not os.environ.get("CI") or "--lib" in command)
    dbus = shutil.which("dbus-run-session") if sys.platform.startswith("linux") else None
    if dbus is None and any(on_bus(crate, command) for crate, command in run):
        if os.environ.get("CI"):
            print("affected-tests: dbus-run-session is missing, and the window's unit tests need a session bus of their own"
                  " on Linux: install the package that has it (`dbus` on Debian and Ubuntu, `dbus-daemon` on Fedora).", flush=True)
            return 1
        print("affected-tests: no dbus-run-session here: the window's tests run on the session bus there is, if any.", flush=True)
    for crate, command in run:
        rounds = [None]
        if crate == "sioul-app" and args.no_locale_too:
            rounds.append("no-locale")
        for round_ in rounds:
            env = dict(os.environ)
            if not args.ci:
                # Fresh stand-ins for each command (CI's job makes its own, once).
                env.update(stand_ins(scratch / "xdg"))
            if round_ == "no-locale":
                for name in ("LANG", "LC_ALL", "LC_MESSAGES", "LANGUAGE", "LC_TELEPHONE"):
                    env.pop(name, None)
            full = ([dbus, "--"] if dbus and on_bus(crate, command) else []) + command
            print(f"affected-tests: {' '.join(full)}{' (no locale)' if round_ else ''}", flush=True)
            if (run_shard(full, args.shard, env) if args.shard else subprocess.run(full, cwd=ROOT, env=env).returncode) != 0:
                failed.append(" ".join(command) + (" (no locale)" if round_ else ""))
    if qml:
        env = dict(os.environ)
        env.update(stand_ins(scratch / "xdg"))
        if subprocess.run(["bash", "tools/qml-test.sh", *qml], cwd=ROOT, env=env).returncode != 0:
            failed.append("tools/qml-test.sh")
    for command in failed:
        print(f"affected-tests: FAILED {command}")
    print("affected-tests: every command passed" if not failed else f"affected-tests: {len(failed)} command(s) failed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
