#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
"""Two modules speak through their doors alone (docs/clients.md, "The door
with invoices").

Some modules of the core are kept apart, each behind one door for the other:
invoices ask clients only through `clients::for_invoices`, clients ask
invoices only through `invoice::for_clients`. What both write the same way is
in a module of neither (`party`). `PAIRS` below is the table: each pair's two
sides, a side's module, its files and its door; another pair is one more
entry.

In `crates/sioul-core/src`, a file of one side names the other side's module
only by the door meant for it: in the program's own code, no exception. Tests
(a test file, an inline `#[cfg(test)]` module) follow the rule too; what one
must build or read of the other side is counted in
`tools/modules-allowed.txt`.

The window and the command line (`crates/sioul-app/src`,
`crates/sioul-cli/src`) have files of their own for each side, listed in the
table. What those name today of the other side, its module in the core or its
files beside them, is counted in the same list, by file, and only goes down.

Names are read as Rust reads them: `use` in one line or in many, grouped
(`use crate::{clients, invoice}`), renamed (`as`), `crate::`, `super::`,
`self::`, `sioul_core::`, and a name taken in by `use` and then written short.
Comments, documentation comments and texts between quotes name nothing.

One line of the list: a file, the module it names and how many times, by
tabs; `#` lines are comments. The check fails on a name that the list does
not allow, on more than its count, and on fewer (lower its count).

    tools/check-modules.py              the check
    tools/check-modules.py --self-test  that the check refuses and allows what it must
    tools/check-modules.py --lower      write the lower counts a branch reached (never a higher one, never a new file)
    tools/check-modules.py --init       the first list, from the sources as they are (refused once the list exists)
"""

import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LIST = os.path.join(ROOT, "tools", "modules-allowed.txt")

# The crates read, by their folder: the name Rust gives each.
CRATES = {"sioul-core": "sioul_core", "sioul-app": "sioul_app", "sioul-cli": "sioul"}
CORE = "sioul-core"

# The modules kept apart, two by two. Of each side:
#   module  what the other side must not name, in the core (a path under `sioul_core`)
#   door    the one child of `module` the other side may name
#   core    its files in crates/sioul-core/src: a file, or a folder ending with "/"
#   files   its files in the window and the command line, as paths under crates/
PAIRS = [
    (
        {
            "module": "clients",
            "door": "for_invoices",
            "core": ["clients.rs", "clients/"],
            "files": [
                "sioul-app/src/clientcard.rs",
                "sioul-app/src/clientfiles.rs",
                "sioul-app/src/clientsview.rs",
                "sioul-cli/src/clientsdb.rs",
                "sioul-cli/src/mcp/clients.rs",
            ],
        },
        {
            "module": "invoice",
            "door": "for_clients",
            "core": ["invoice/", "einvoice.rs"],
            "files": [
                "sioul-app/src/invoices.rs",
                "sioul-cli/src/invoices.rs",
                "sioul-cli/src/mcp/external.rs",
                "sioul-cli/src/mcp/invoices.rs",
            ],
        },
    ),
]

TOKEN = re.compile(
    r"""(?P<skip>\s+|//[^\n]*)
      |(?P<block>/\*)
      |(?P<raw>\b(?:b|c)?r(?P<hashes>\#*)")
      |(?P<text>\b(?:b|c)?"|")
      |(?P<char>\bb?'(?:\\(?:u\{[^}]*\}|x[0-9A-Fa-f]{2}|.)|[^\\'])'|'(?:\\(?:u\{[^}]*\}|x[0-9A-Fa-f]{2}|.)|[^\\'])')
      |(?P<life>'[A-Za-z_]\w*)
      |(?P<name>(?:r\#)?[A-Za-z_]\w*)
      |(?P<sep>::)
      |(?P<other>.)""",
    re.X | re.S,
)


def tokens(text):
    """A source's names and signs, its comments and its texts left out."""
    out, at = [], 0
    while at < len(text):
        m = TOKEN.match(text, at)
        at = m.end()
        kind = m.lastgroup if m.lastgroup != "hashes" else "raw"
        if kind == "block":
            depth = 1
            while depth and at < len(text):
                if text.startswith("/*", at):
                    depth, at = depth + 1, at + 2
                elif text.startswith("*/", at):
                    depth, at = depth - 1, at + 2
                else:
                    at += 1
        elif kind == "raw":
            end = text.find('"' + m.group("hashes"), at)
            at = len(text) if end < 0 else end + 1 + len(m.group("hashes"))
            out.append('""')
        elif kind == "text":
            while at < len(text) and text[at] != '"':
                at += 2 if text[at] == "\\" else 1
            at += 1
            out.append('""')
        elif kind in ("name", "sep", "other"):
            out.append(m.group(kind).removeprefix("r#"))
    return out


def is_name(token):
    return token[0].isalpha() or token[0] == "_"


def leaves(toks, at, prefix=()):
    """A `use` tree from `at`: its paths, each with the name it gives here, and where it ends."""
    path, found = list(prefix), []
    while at < len(toks):
        t = toks[at]
        if t == "::":
            at += 1
        elif t == "{":
            at += 1
            while at < len(toks) and toks[at] != "}":
                inner, at = leaves(toks, at, tuple(path))
                found += inner
                if at < len(toks) and toks[at] == ",":
                    at += 1
            return found, at + 1
        elif t == "*":
            return [(tuple(path) + ("*",), None)], at + 1
        elif t == "as":
            return [(tuple(path), toks[at + 1])], at + 2
        elif is_name(t):
            if t == "self" and path:
                at += 1  # `{self, …}`: the module itself
            else:
                path.append(t)
                at += 1
        else:
            break
    return ([(tuple(path), path[-1] if path else None)] if len(path) > len(prefix) or path else []), at


def module_of(path):
    """A file's module, from its path under a crate's src: ("clients", "moving"); the root's is ()."""
    parts = path[: -len(".rs")].split("/")
    if parts[-1] in ("mod", "lib", "main"):
        parts.pop()
    return tuple(parts)


def is_test_file(path):
    name = os.path.basename(path)
    return name == "tests.rs" or name.endswith("_tests.rs") or "/tests/" in path


def names(text, crate, module, tests=False):
    """Every path a source names, from its crate's root (`("sioul_core", "invoice", "all_in")`), each with whether a test names it."""
    toks = tokens(text)
    alias, paths = {}, []  # the names `use` gives; (path, module here, in tests, by use)
    stack, here, test, pending = [], tuple(module), tests, None
    at, marked = 0, False
    while at < len(toks):
        t = toks[at]
        if t == "#" and toks[at + 1 : at + 2] == ["["]:
            depth, end = 0, at + 1
            while end < len(toks):
                depth += {"[": 1, "]": -1}.get(toks[end], 0)
                end += 1
                if not depth:
                    break
            marked = marked or "".join(toks[at:end]).startswith(("#[cfg(test)", "#[cfg(all(test,"))
            at = end
            continue
        if t == "mod" and at + 2 < len(toks) and is_name(toks[at + 1]) and toks[at + 2] == "{":
            pending = (toks[at + 1], marked)
            at += 2
            continue
        if t == "{":
            stack.append((here, test))
            if pending:
                here, test = here + (pending[0],), test or pending[1]
                pending = None
            elif marked:
                test = True
            marked = False
        elif t == "}":
            if stack:
                here, test = stack.pop()
        elif t == ";":
            marked = False
        elif t == "use" and (at == 0 or toks[at - 1] != "::"):
            begin = at + 1
            at = begin
            if toks[at : at + 1] == ["<"]:  # `impl Trait + use<'a>`
                continue
            found, at = leaves(toks, begin + (toks[begin : begin + 1] == ["::"]))
            for path, name in found:
                paths.append((path, here, test or marked, True))
                if name and name != "_":
                    alias.setdefault(name, set()).add(absolute(path, crate, here))
            marked = False
            continue
        elif is_name(t):
            path = [t]
            while at + 2 < len(toks) and toks[at + 1] == "::" and is_name(toks[at + 2]):
                path.append(toks[at + 2])
                at += 2
            if len(path) > 1:
                paths.append((tuple(path), here, test or marked, False))
        at += 1
    out = []
    for path, here, test, by_use in paths:
        whole = {absolute(path, crate, here)}
        # A module taken in by `use`, then written short: what it stands for. A type's own names are not.
        if path[0] in alias and not (by_use and len(path) == 1) and path[0] not in ("crate", "self", "super"):
            whole = {a + path[1:] for a in alias[path[0]] if a[-1][0].islower()} or {()}
        out += [(w, test) for w in whole]
    return out


def absolute(path, crate, here):
    """A path as written in module `here`, from the crate's root; one that starts at neither stays as it is."""
    if path[0] in ("crate", "$crate"):
        return (crate,) + path[1:]
    if path[0] in ("self", "super"):
        base = list(here)
        rest = list(path)
        while rest and rest[0] in ("self", "super"):
            if rest.pop(0) == "super" and base:
                base.pop()
        return (crate, *base, *rest)
    return tuple(path)


def side_of(side, path):
    """Whether `path` (under crates/) is a file of `side`: "core", "own" (the window's, the command line's), None."""
    core = f"{CORE}/src/"
    if path.startswith(core):
        inside = path[len(core) :]
        return "core" if any(inside == c or (c.endswith("/") and inside.startswith(c)) for c in side["core"]) else None
    return "own" if path in side["files"] else None


def crossings(path, text):
    """What a file under crates/ names of the other side of its pair, the door aside: {(module, in program code of the core): how many}."""
    folder = path.split("/", 1)[0]
    crate, under = CRATES[folder], path.split("/src/", 1)[1]
    count = {}
    for a, b in PAIRS:
        for mine, other in ((a, b), (b, a)):
            where = side_of(mine, path)
            if not where:
                continue
            targets = [("sioul_core", *other["module"].split("::"))]
            for file in other["files"] if where == "own" else []:
                if file.startswith(folder + "/"):
                    targets.append((crate, *module_of(file.split("/src/", 1)[1])))
            for named, test in names(text, crate, module_of(under), is_test_file(under)):
                for n, target in enumerate(targets):
                    short = where == "core" and named[: len(target) - 1] == target[1:]  # through a glob
                    if named[: len(target)] != target and not short:
                        continue
                    rest = named[len(target) - (1 if short else 0) :]
                    if n == 0 and rest[:1] == (other["door"],):
                        continue
                    key = ("::".join(target), where == "core" and not test)
                    count[key] = count.get(key, 0) + 1
    return count


def sources():
    """The files of every side, as paths under crates/."""
    found = []
    for folder in CRATES:
        for dirpath, dirnames, filenames in os.walk(os.path.join(ROOT, "crates", folder, "src")):
            dirnames.sort()
            for name in sorted(filenames):
                path = os.path.relpath(os.path.join(dirpath, name), os.path.join(ROOT, "crates")).replace(os.sep, "/")
                if name.endswith(".rs") and any(side_of(side, path) for pair in PAIRS for side in pair):
                    found.append(path)
    return found


def missing():
    """The table's files that are not there: a file renamed would leave the check without a word."""
    out = []
    for pair in PAIRS:
        for side in pair:
            door = f"{CORE}/src/{side['module'].replace('::', '/')}/{side['door']}.rs"
            for file in [f"{CORE}/src/{c}" for c in side["core"]] + side["files"] + [door]:
                if not os.path.exists(os.path.join(ROOT, "crates", file)):
                    out.append(f"crates/{file}: named in the table of tools/check-modules.py, and not there")
    return out


def read_list():
    allowed = {}
    with open(LIST, encoding="utf-8") as f:
        for number, line in enumerate(f, 1):
            line = line.rstrip("\n")
            if not line.strip() or line.startswith("#"):
                continue
            parts = line.split("\t")
            if len(parts) != 3 or not parts[2].isdigit():
                sys.exit(f"{LIST}:{number}: a file, a module and a count, by tabs: {line!r}")
            allowed[(parts[0], parts[1])] = int(parts[2])
    return allowed


HEADER = """# What a file names of a module kept apart from its own, around the door meant
# for it (tools/check-modules.py, docs/clients.md, "The door with invoices").
# In sioul-core, tests alone: what one must build or read of the other side.
# In the window and the command line, what is left of before the doors.
# This list only shrinks.
"""


def write_list(counts):
    with open(LIST, "w", encoding="utf-8") as f:
        f.write(HEADER)
        for path, module in sorted(counts):
            if counts[(path, module)] > 0:
                f.write(f"{path}\t{module}\t{counts[(path, module)]}\n")


def door_for(path, module):
    """The door to name instead, for a refusal's line."""
    for a, b in PAIRS:
        for mine, other in ((a, b), (b, a)):
            if side_of(mine, path.removeprefix("crates/")):
                return f"sioul_core::{other['module']}::{other['door']}"
    return "the door"


def judge(found, allowed):
    """What is wrong, a line each. `found`: {(file, module, in the core's program code): how many}."""
    problems, counted = [], {}
    for (path, module, program), count in sorted(found.items()):
        if program:
            problems.append(f"{path}: {count} × {module}: ask {door_for(path, module)}")
        else:
            counted[(path, module)] = count
    for (path, module), count in sorted(counted.items()):
        most = allowed.get((path, module), 0)
        if count > most:
            problems.append(f"{path}: {count} × {module}, {most or 'none'} allowed: ask {door_for(path, module)}")
    for (path, module), count in sorted(allowed.items()):
        now = counted.get((path, module), 0)
        if now < count:
            problems.append(f"{path}: {now} × {module}, {count} listed: lower its count (tools/check-modules.py --lower)")
    return problems


def self_test():
    clients, invoice, window = "sioul-core/src/clients/moving.rs", "sioul-core/src/invoice/life.rs", "sioul-app/src/clientcard.rs"
    program, test, own = ("sioul_core::invoice", True), ("sioul_core::invoice", False), ("sioul_core::invoice", False)
    of_clients = ("sioul_core::clients", True)
    cases = [
        # Refused: every way of writing it.
        (clients, "fn f() { crate::invoice::all_in(&d); }", {program: 1}),
        (clients, "use crate::invoice::{Address, Invoice};", {program: 2}),
        (clients, "use crate::{\n    agenda,\n    invoice::{\n        self,\n        Line,\n    },\n};", {program: 2}),
        (clients, "use crate::{agenda, invoice};\nfn f() { invoice::folder(); }", {program: 2}),
        (clients, "use crate::invoice as bills;\nfn f() { bills::folder(); }", {program: 2}),
        (clients, "use crate::invoice::*;", {program: 1}),
        (clients, "fn f() { super::super::invoice::folder(); }", {program: 1}),
        (clients, "use sioul_core::invoice::Invoice;\nfn f(i: &[sioul_core::invoice::Invoice]) {}", {program: 2}),
        (clients, "use crate::*;\nfn f() { invoice::folder(); }", {program: 1}),
        (clients, "fn f() -> Vec<<crate::invoice::Invoice as T>::U> {}", {program: 1}),
        (clients, "const Q: char = '\"';\nfn f<'a>() { crate::invoice::folder(); } // \"", {program: 1}),
        (clients, "fn f<'a>(x: &'a str, y: &'a T) { crate::invoice::folder(); let c = 'c'; ::sioul_core::invoice::folder(); }", {program: 2}),
        (clients, "#[cfg(test)]\nfn f() {}\nfn g() { crate::invoice::folder(); }", {program: 1}),
        (invoice, "fn f() { super::super::clients::resolve(); crate::clients::door::opening(); }", {of_clients: 2}),
        (invoice, "mod inner { fn f() { super::super::super::clients::resolve(); } }", {of_clients: 1}),
        ("sioul-core/src/einvoice.rs", "use super::{clients, mail};", {of_clients: 1}),
        # Allowed: the door, a module of neither side, its own side, what is no code.
        (clients, "use crate::invoice::for_clients::{self, Named};\nfn f() { for_clients::all(); crate::invoice::for_clients::folder(); }", {}),
        (clients, "use crate::{invoice::for_clients, party::Address};\nfn f() { crate::invoices::x(); crate::einvoice::read(); }", {}),
        (clients, "fn f() { super::record::list(); super::Clients::default(); crate::clients::on(); }", {}),
        (clients, "//! `crate::invoice::Invoice`\n/// crate::invoice::all_in\n/* crate::invoice /* in */ crate::invoice::x */\nfn f() { g(\"crate::invoice::x\", r#\"crate::invoice::\"x\"#); }", {}),
        (invoice, "use crate::clients::for_invoices::{Clients, resolve};\nfn f() { super::record::read(); steps.clients.len(); }", {}),
        ("sioul-core/src/books/mod.rs", "use crate::{clients, invoice};", {}),
        # Tests: counted apart.
        (clients, "fn f() {}\n#[cfg(test)]\nmod tests {\n    use super::*;\n    use crate::invoice::Invoice;\n    fn f() { crate::invoice::save_draft(); }\n}", {test: 2}),
        ("sioul-core/src/clients/files_tests.rs", "use crate::invoice::Invoice;", {test: 1}),
        # The window: counted by file, its own file of the other side too.
        (window, "use sioul_core::invoice::{Address, Invoice};\nfn f() { crate::invoices::checked(c); sioul_core::invoice::for_clients::all(); }", {own: 2, ("sioul_app::invoices", False): 1}),
        (window, "use sioul_core::invoice;\nfn f() { invoice::folder(); }", {own: 2}),
        (window, "fn f() { crate::invoice::x(); }", {}),
        ("sioul-cli/src/mcp/invoices.rs", "use super::clients::shown;\nfn f() { sioul_core::clients::Clients::load(r); }", {("sioul::mcp::clients", False): 1, ("sioul_core::clients", False): 1}),
        ("sioul-app/src/backend.rs", "use sioul_core::{clients, invoice};", {}),
    ]
    failed = 0
    for path, text, expected in cases:
        got = crossings(path, text)
        if got != expected:
            failed += 1
            print(f"self-test: {path}: {text!r}\n  expected {expected}\n  got      {got}")
    a, m = f"crates/{window}", "sioul_core::invoice"
    for found, allowed, wrong in [
        ({(a, m, False): 2}, {(a, m): 2}, 0),
        ({(a, m, False): 3}, {(a, m): 2}, 1),
        ({(a, m, False): 1}, {(a, m): 2}, 1),
        ({(a, m, False): 1}, {}, 1),
        ({}, {(a, m): 2}, 1),
        ({(f"crates/{clients}", m, True): 1}, {(f"crates/{clients}", m): 1}, 2),
    ]:
        if len(judge(found, allowed)) != wrong:
            failed += 1
            print(f"self-test: {found} with {allowed}: {judge(found, allowed)}")
    print("check-modules --self-test:", f"{failed} wrong" if failed else "ok")
    return 1 if failed else 0


def main(args):
    if args == ["--self-test"]:
        return self_test()
    gone = missing()
    if gone:
        print("\n".join(gone))
        return 1
    found = {}
    for path in sources():
        with open(os.path.join(ROOT, "crates", path), encoding="utf-8") as f:
            for (module, program), count in crossings(path, f.read()).items():
                found[(f"crates/{path}", module, program)] = count
    counted = {(p, m): n for (p, m, program), n in found.items() if not program}
    if args == ["--init"]:
        if os.path.exists(LIST):
            sys.exit(f"{LIST} exists: the list only shrinks (--lower).")
        write_list(counted)
        print(f"{len({p for p, _ in counted})} files, {sum(counted.values())} names listed.")
        return 0
    allowed = read_list()
    if args == ["--lower"]:
        write_list({key: min(count, counted.get(key, 0)) for key, count in allowed.items()})
        allowed = read_list()
        args = []
    if args:
        sys.exit(__doc__)
    problems = judge(found, allowed)
    if problems:
        print("\n".join(problems))
        return 1
    print(f"Every module asks through its door: {sum(counted.values())} names around one in {len({p for p, _ in counted})} files, as listed.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
