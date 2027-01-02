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
`crates/sioul-cli/src`) have files and folders of their own for each side,
listed in the table. What those name today of the other side, its module in
the core or its files beside them, is counted in the same list, by file, and
only goes down. A file whose name says that it is of a side, and that the
table does not name, is refused.

Never, and no list allows it: a `*` of the other side (it would hide what is
named), and a `pub use` of either side by a file of neither in the core (it
would be a second door).

What each door gives is listed too, name by name, its types' fields and
functions included: a new one is refused until the list names it, so that a
door is never widened unseen.

Names are read as Rust reads them: `use` in one line or in many, grouped
(`use crate::{clients, invoice}`), renamed (`as`), `crate::`, `super::`,
`self::`, `sioul_core::`, a name taken in by `use` and then written short, one
that a `*` brings, a path that serde is given between quotes. Comments,
documentation comments and other texts between quotes name nothing. Not seen:
the fields of a value that another module hands over, a name that a macro
makes, a module read by `#[path]` or `include!`, a crate renamed.

Two kinds of lines in the list, by tabs, `#` lines being comments: a file, the
module it names and how many times; a door's file, `gives` and a name. More
than a count, or a name not listed, is refused. Fewer passes, and is said, so
that two branches that each lowered one line can meet: `--lower` writes it.

    tools/check-modules.py              the check
    tools/check-modules.py --self-test  that the check refuses and allows what it must
    tools/check-modules.py --lower      write the lower counts a branch reached, and take out what a door no longer gives (never a higher count, never a new line)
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
#   word    what the name of a file of its own holds
#   files   its files in the window and the command line, and the folders of
#           their submodules (ending with "/", there or not), under crates/
PAIRS = [
    (
        {
            "module": "clients",
            "door": "for_invoices",
            "core": ["clients.rs", "clients/"],
            "word": "client",
            "files": [
                "sioul-app/src/clientcard.rs",
                "sioul-app/src/clientcard/",
                "sioul-app/src/clientfiles.rs",
                "sioul-app/src/clientfiles/",
                "sioul-app/src/clientsview.rs",
                "sioul-app/src/clientsview/",
                "sioul-cli/src/clientsdb.rs",
                "sioul-cli/src/clientsdb/",
                "sioul-cli/src/mcp/clients.rs",
                "sioul-cli/src/mcp/clients/",
            ],
        },
        {
            "module": "invoice",
            "door": "for_clients",
            "core": ["invoice/", "einvoice.rs", "einvoice_tests.rs"],
            "word": "invoice",
            "files": [
                "sioul-app/src/invoices.rs",
                "sioul-app/src/invoices/",
                "sioul-cli/src/invoices.rs",
                "sioul-cli/src/invoices/",
                "sioul-cli/src/mcp/external.rs",
                "sioul-cli/src/mcp/filed_invoices.rs",
                "sioul-cli/src/mcp/external/",
                "sioul-cli/src/mcp/invoices.rs",
                "sioul-cli/src/mcp/invoices/",
            ],
        },
    ),
]

# Files whose name holds a side's word and that are of neither, as paths under crates/.
NEITHER = []

# What serde is given between quotes that names a function or a type.
SERDE = {"default", "with", "serialize_with", "deserialize_with", "skip_serializing_if", "from", "try_from", "into", "remote", "getter"}
# What starts an item, and not a field, after its attributes.
ITEM = {"fn", "struct", "enum", "union", "trait", "impl", "mod", "use", "const", "static", "type", "unsafe", "async", "extern", "macro_rules"}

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
    """A source's names and signs, its comments left out; a text is one token, a quote then what it holds."""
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
            out.append('"' + text[at : len(text) if end < 0 else end])
            at = len(text) if end < 0 else end + 1 + len(m.group("hashes"))
        elif kind == "text":
            begin = at
            while at < len(text) and text[at] != '"':
                at += 2 if text[at] == "\\" else 1
            out.append('"' + text[begin:at])
            at += 1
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
                inner, end = leaves(toks, at, tuple(path))
                found += inner
                at = end if end > at else at + 1  # a macro's own sign: nothing was read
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


def tests_only(attribute):
    """Whether an attribute's item is compiled for tests alone."""
    text = "".join(attribute)
    return text == "#[test]" or (text.startswith(("#[cfg(", "#![cfg(")) and "test" in attribute and "not" not in attribute and "any" not in attribute)


def chains(toks):
    """The paths of two names or more among tokens."""
    at = 0
    while at < len(toks):
        if is_name(toks[at]):
            path = [toks[at]]
            while at + 2 < len(toks) and toks[at + 1] == "::" and is_name(toks[at + 2]):
                path.append(toks[at + 2])
                at += 2
            if len(path) > 1:
                yield tuple(path)
        at += 1


def names(text, crate, module, tests=False):
    """Every path a source names, from its crate's root (`("sioul_core", "invoice", "all_in")`), with whether a test names it and how: "", "use", "pub use"."""
    toks = tokens(text)
    alias, globs, paths = {}, set(), []  # the names `use` and `mod` give; the modules a `*` opens; (path, module here, in tests, how)
    stack, here, test, pending = [], tuple(module), tests, None
    at, marked, item, public = 0, False, False, False
    while at < len(toks):
        t = toks[at]
        if t == "#" and (toks[at + 1 : at + 2] == ["["] or toks[at + 1 : at + 3] == ["!", "["]):
            depth, end = 0, at + 1
            while end < len(toks):
                depth += {"[": 1, "]": -1}.get(toks[end], 0)
                end += 1
                if not depth and toks[end - 1] == "]":
                    break
            attribute = toks[at:end]
            if tests_only(attribute):
                if attribute[1] == "!":
                    test = True
                else:
                    marked = True
            if "serde" in attribute:
                for key, sign, value in zip(attribute, attribute[1:], attribute[2:]):
                    if key in SERDE and sign == "=" and value[0] == '"':
                        paths += [(path, here, test or marked, "") for path in chains(tokens(value[1:]))]
            at = end
            item = False
            continue
        if t in ITEM:
            item = True
        if t == "mod" and at + 2 < len(toks) and is_name(toks[at + 1]) and toks[at + 2] in "{;":
            alias.setdefault(toks[at + 1], set()).add((crate, *here, toks[at + 1]))
            if toks[at + 2] == "{":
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
            marked = False
            if stack:
                here, test = stack.pop()
        elif t == ";" or (t == "," and not item):
            marked = False
        elif t == "use":
            before = toks[:at][-5:]
            public = before[-1:] == ["pub"] or (before[-1:] == [")"] and "pub" in before)
            at += 1
            if toks[at : at + 1] == ["<"]:  # `impl Trait + use<'a>`
                continue
            found, at = leaves(toks, at + (toks[at : at + 1] == ["::"]))
            for path, name in found:
                paths.append((path, here, test or marked, "pub use" if public else "use"))
                if path[-1] == "*":
                    globs.add(absolute(path[:-1], crate, here))
                elif name and name != "_":
                    alias.setdefault(name, set()).add(absolute(path, crate, here))
            marked = False
            continue
        elif is_name(t):
            path = [t]
            while at + 2 < len(toks) and toks[at + 1] == "::" and is_name(toks[at + 2]):
                path.append(toks[at + 2])
                at += 2
            if len(path) > 1:
                paths.append((tuple(path), here, test or marked, ""))
        at += 1
    out = []
    for path, here, test, how in paths:
        whole = {absolute(path, crate, here)}
        if path[0] not in ("crate", "self", "super"):
            if path[0] in alias and not (how and len(path) == 1):
                # A module taken in by `use`, then written short: what it stands for. A type's own names are not.
                whole = {a + path[1:] for a in alias[path[0]] if a and a[-1][0].islower()} or {()}
            elif path[0] != "sioul_core" and not (how and len(path) == 1):
                # What a `*` brings: of any module it opens; in the core, of its root whatever opens it.
                whole |= {g + path for g in globs} | ({("sioul_core",) + path} if crate == "sioul_core" else set())
        out += [(w, test, how) for w in whole]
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


def holds(entry, path):
    return path == entry or (entry.endswith("/") and path.startswith(entry))


def side_of(side, path):
    """Whether `path` (under crates/) is a file of `side`: "core", "own" (the window's, the command line's), None."""
    core = f"{CORE}/src/"
    if path.startswith(core):
        return "core" if any(holds(c, path[len(core) :]) for c in side["core"]) else None
    return "own" if any(holds(f, path) for f in side["files"]) else None


def unnamed(path):
    """What to say of a file whose name says a side and that the table names in none; None for any other."""
    if path in NEITHER or any(side_of(side, path) for pair in PAIRS for side in pair):
        return None
    for pair in PAIRS:
        for side in pair:
            if side["word"] in path.split("/src/", 1)[1]:
                where = "core" if path.startswith(f"{CORE}/") else "files"
                return f"crates/{path}: of no side, and its name says “{side['word']}”: add it to `{where}` of `{side['module']}` in PAIRS (tools/check-modules.py), or to NEITHER if it is of neither side"
    return None


# How a name around a door counts.
PROGRAM = "in the core's program"  # refused
STAR = "by a `*`"  # refused
SECOND = "given again by `pub use`"  # refused
COUNTED = "counted"  # as many as the list says


def crossings(path, text):
    """What a file under crates/ names of the other side of its pair, the door aside, and what a file of neither gives again: {(module, how it counts): how many}."""
    folder = path.split("/", 1)[0]
    crate, under = CRATES[folder], path.split("/src/", 1)[1]
    count, read = {}, None
    for a, b in PAIRS:
        neither = folder == CORE and not side_of(a, path) and not side_of(b, path)
        for mine, other in ((a, b), (b, a)):
            where = "neither" if neither else side_of(mine, path)
            if not where:
                continue
            targets = [("sioul_core", *other["module"].split("::"))]
            for file in other["files"] if where == "own" else []:
                target = (crate, *module_of(file.split("/src/", 1)[1].rstrip("/").removesuffix(".rs") + ".rs"))
                if file.startswith(folder + "/") and target not in targets:
                    targets.append(target)
            read = names(text, crate, module_of(under), is_test_file(under)) if read is None else read
            for named, test, how in read:
                if neither and how != "pub use":
                    continue
                for n, target in enumerate(targets):
                    rest = named[len(target) :]
                    if named[: len(target)] != target or (n == 0 and rest[:1] == (other["door"],)):
                        continue
                    kind = SECOND if neither else STAR if how and rest[-1:] == ("*",) else PROGRAM if where == "core" and not test else COUNTED
                    key = ("::".join(target), kind)
                    count[key] = count.get(key, 0) + 1
    return count


def gives(text):
    """The public names of a door, outside its tests: what it declares, what it gives again, its types' fields and functions (`Named::address`)."""
    toks, out = tokens(text), set()
    stack, owner, start, at, marked, test = [], "", 0, 0, False, False
    while at < len(toks):
        t = toks[at]
        if t == "#" and toks[at + 1 : at + 2] == ["["]:
            end = at + toks[at:].index("]") + 1
            marked = marked or tests_only(toks[at:end])
            at = start = end
            continue
        if t == "{":
            stack.append((owner, test))
            test, marked = test or marked, False
            head = toks[start:at]
            if "impl" in head:
                owner = ([x for x in head[head.index("for") + 1 if "for" in head else 1 :] if is_name(x)] or [""])[-1] + "::"
            elif any(k in head for k in ("struct", "enum", "trait", "union", "mod")):
                owner = next(head[n + 1] for n, x in enumerate(head) if x in ("struct", "enum", "trait", "union", "mod")) + "::"
            start = at + 1
        elif t == "}":
            owner, test = stack.pop() if stack else ("", False)
            start, marked = at + 1, False
        elif t == ";":
            start, marked = at + 1, False
        elif t == "pub" and not (test or marked):
            n = at + 1
            if toks[n] == "(":
                n += toks[n:].index(")") + 1
            if toks[n] == "use":
                found, at = leaves(toks, n + 1)
                out |= {owner + (name or "::".join(path)) for path, name in found}
                continue
            while toks[n] in ("async", "unsafe", "extern", "const", "static", "mut") and is_name(toks[n + 1]) and toks[n + 2] != ":" or toks[n][0] == '"':
                n += 1
            if toks[n] in ("fn", "struct", "enum", "union", "trait", "type", "mod", "const", "static"):
                n += 1
            out.add(owner + toks[n])
        at += 1
    return out


def files():
    """Every Rust source of the crates read, as a path under crates/."""
    for folder in CRATES:
        for dirpath, dirnames, filenames in os.walk(os.path.join(ROOT, "crates", folder, "src")):
            dirnames.sort()
            for name in sorted(filenames):
                if name.endswith(".rs"):
                    yield os.path.relpath(os.path.join(dirpath, name), os.path.join(ROOT, "crates")).replace(os.sep, "/")


def doors():
    return [f"{CORE}/src/{side['module'].replace('::', '/')}/{side['door']}.rs" for pair in PAIRS for side in pair]


def missing():
    """The table's files that are not there: a file renamed would leave the check without a word."""
    wanted = [f"{CORE}/src/{c}" for pair in PAIRS for side in pair for c in side["core"]] + [f for pair in PAIRS for side in pair for f in side["files"] if not f.endswith("/")] + doors()
    return [f"crates/{f}: named in the table of tools/check-modules.py, and not there" for f in wanted if not os.path.exists(os.path.join(ROOT, "crates", f))]


def read_list():
    """The counts by (file, module), and the names listed by door."""
    allowed, given = {}, {}
    with open(LIST, encoding="utf-8") as f:
        for number, line in enumerate(f, 1):
            line = line.rstrip("\n")
            if not line.strip() or line.startswith("#"):
                continue
            parts = line.split("\t")
            if len(parts) == 3 and parts[1] == "gives":
                given.setdefault(parts[0], set()).add(parts[2])
            elif len(parts) == 3 and parts[2].isdigit():
                allowed[(parts[0], parts[1])] = int(parts[2])
            else:
                sys.exit(f"{LIST}:{number}: a file, a module and a count, or a door, `gives` and a name, by tabs: {line!r}")
    return allowed, given


HEADER = """# What a file names of a module kept apart from its own, around the door meant
# for it (tools/check-modules.py, docs/clients.md, "The door with invoices").
# In sioul-core, tests alone: what one must build or read of the other side.
# In the window and the command line, what is left of before the doors.
# These counts only shrink.
"""


GIVES = """
# What each door gives, name by name: a new one is added here, by hand, for both
# sides to see.
"""


def write_list(counts, given):
    with open(LIST, "w", encoding="utf-8") as f:
        f.write(HEADER)
        for path, module in sorted(counts):
            if counts[(path, module)] > 0:
                f.write(f"{path}\t{module}\t{counts[(path, module)]}\n")
        f.write(GIVES)
        for door in sorted(given):
            f.writelines(f"{door}\tgives\t{name}\n" for name in sorted(given[door]))


def door_for(path, module):
    """The door to name instead, for a refusal's line."""
    for a, b in PAIRS:
        for mine, other in ((a, b), (b, a)):
            if side_of(mine, path.removeprefix("crates/")):
                return f"sioul_core::{other['module']}::{other['door']}"
    return "the door"


def judge(found, allowed):
    """What is refused, and what only asks for lower counts, a line each. `found`: {(file, module, how it counts): how many}."""
    problems, notes, counted = [], [], {}
    for (path, module, kind), count in sorted(found.items()):
        if kind == COUNTED:
            counted[(path, module)] = count
        elif kind == SECOND:
            problems.append(f"{path}: {module} {kind}: a second door; each side asks through its own")
        else:
            problems.append(f"{path}: {count} × {module} {kind}: ask {door_for(path, module)}")
    for (path, module), count in sorted(counted.items()):
        most = allowed.get((path, module), 0)
        if count > most:
            problems.append(f"{path}: {count} × {module}, {most or 'none'} allowed: ask {door_for(path, module)}")
    for (path, module), count in sorted(allowed.items()):
        now = counted.get((path, module), 0)
        if now < count:
            notes.append(f"{path}: {now} × {module}, {count} listed: tools/check-modules.py --lower writes it")
    return problems, notes


def judge_doors(now, given):
    """The same of what the doors give: {a door's file: its names}."""
    problems, notes = [], []
    for door in sorted(now.keys() | given.keys()):
        have, listed = now.get(door, set()), given.get(door, set())
        problems += [f"{door}: gives {name}, not listed: a door is widened by both sides, with its line in tools/modules-allowed.txt" for name in sorted(have - listed)]
        notes += [f"{door}: {name} is listed and no longer given: tools/check-modules.py --lower takes it out" for name in sorted(listed - have)]
    return problems, notes


def self_test():
    clients, invoice, window = "sioul-core/src/clients/moving.rs", "sioul-core/src/invoice/life.rs", "sioul-app/src/clientcard.rs"
    program, star, second = (("sioul_core::invoice", kind) for kind in (PROGRAM, STAR, SECOND))
    test = own = ("sioul_core::invoice", COUNTED)
    of_clients = ("sioul_core::clients", PROGRAM)
    cases = [
        # Refused: every way of writing it.
        (clients, "fn f() { crate::invoice::all_in(&d); }", {program: 1}),
        (clients, "use crate::invoice::{Address, Invoice};", {program: 2}),
        (clients, "use crate::{\n    agenda,\n    invoice::{\n        self,\n        Line,\n    },\n};", {program: 2}),
        (clients, "use crate::{agenda, invoice};\nfn f() { invoice::folder(); }", {program: 2}),
        (clients, "use crate::invoice as bills;\nfn f() { bills::folder(); }", {program: 2}),
        (clients, "use crate::invoice::*;", {star: 1}),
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
        (window, "use sioul_core::invoice::{Address, Invoice};\nfn f() { crate::invoices::checked(c); sioul_core::invoice::for_clients::all(); }", {own: 2, ("sioul_app::invoices", COUNTED): 1}),
        (window, "use sioul_core::invoice;\nfn f() { invoice::folder(); }", {own: 2}),
        (window, "fn f() { crate::invoice::x(); }", {}),
        ("sioul-cli/src/mcp/invoices.rs", "use super::clients::shown;\nfn f() { sioul_core::clients::Clients::load(r); }", {("sioul::mcp::clients", COUNTED): 1, ("sioul_core::clients", COUNTED): 1}),
        ("sioul-app/src/backend.rs", "use sioul_core::{clients, invoice};", {}),
        # A `*`: of the other side, refused even in a test; of a module above it, what it brings is counted.
        (window, "use sioul_core::invoice::external::*;\nuse crate::invoices::*;", {star: 1, ("sioul_app::invoices", STAR): 1}),
        (clients, "#[cfg(test)]\nmod tests { use crate::invoice::*; }", {star: 1}),
        (clients, "use crate::invoice::for_clients::*;", {}),
        (window, "use sioul_core::*;\nfn f() { invoice::save_draft(d); }", {own: 1}),
        (window, "use crate::*;\nfn f() { invoices::checked(c); invoice::x(); }", {("sioul_app::invoices", COUNTED): 1}),
        # What serde is given between quotes; any other text names nothing.
        (clients, "struct S {\n    #[serde(default = \"crate::invoice::x\")]\n    a: u8,\n}", {program: 1}),
        (clients, "#[serde(rename = \"crate::invoice::x\")]\nstruct S; #[doc = \"crate::invoice::x\"] struct T;", {}),
        # A file of neither side: it may name both, never give them again.
        ("sioul-core/src/books/mod.rs", "pub use crate::invoice::{Invoice as Bill, all_in as bills};", {second: 2}),
        ("sioul-core/src/books/mod.rs", "use crate::clients;\npub(crate) use clients::resolve;", {("sioul_core::clients", SECOND): 1}),
        ("sioul-core/src/books/mod.rs", "use crate::invoice::Invoice;\npub use crate::party::Party;\npub fn f() { crate::invoice::folder(); }", {}),
        # A macro's own signs end.
        (clients, "macro_rules! m { ($($x:ident),*) => { use crate::{$($x),*}; } }\nfn f() { crate::invoice::folder(); }", {program: 1}),
        # Tests, by any of their marks; a mark ends with its field.
        (clients, "#[cfg(all(unix, test))]\nmod t { use crate::invoice::Invoice; }", {test: 1}),
        (clients, "#[test]\nfn f() { crate::invoice::folder(); }\nfn g() { crate::invoice::folder(); }", {test: 1, program: 1}),
        (clients, "#[cfg(test)]\nfn f(a: A, b: B) { crate::invoice::folder(); }", {test: 1}),
        (clients, "#[cfg(not(test))]\nfn f() { crate::invoice::folder(); }", {program: 1}),
        (clients, "#[cfg(any(test, unix))]\nfn f() { crate::invoice::folder(); }", {program: 1}),
        (clients, "struct S {\n    #[cfg(test)]\n    a: u8,\n    b: u8,\n}\nfn f() { crate::invoice::folder(); }", {program: 1}),
        (clients, "struct S {\n    #[cfg(test)]\n    a: u8\n}\nfn f() { crate::invoice::folder(); }", {program: 1}),
        # A module of its own by the other side's name.
        ("sioul-core/src/invoice/mod.rs", "mod clients;\nfn f() { clients::x(); }", {}),
        # A submodule of a window file.
        ("sioul-app/src/invoices/list.rs", "use sioul_core::clients::Clients;\nfn f() { crate::clientcard::card::x(); }", {("sioul_core::clients", COUNTED): 1, ("sioul_app::clientcard", COUNTED): 1}),
    ]
    failed = 0
    for path, text, expected in cases:
        got = crossings(path, text)
        if got != expected:
            failed += 1
            print(f"self-test: {path}: {text!r}\n  expected {expected}\n  got      {got}")
    a, m, core = f"crates/{window}", "sioul_core::invoice", f"crates/{clients}"
    for found, allowed, wrong in [
        ({(a, m, COUNTED): 2}, {(a, m): 2}, (0, 0)),
        ({(a, m, COUNTED): 3}, {(a, m): 2}, (1, 0)),
        ({(a, m, COUNTED): 1}, {(a, m): 2}, (0, 1)),
        ({(a, m, COUNTED): 1}, {}, (1, 0)),
        ({}, {(a, m): 2}, (0, 1)),
        ({(a, m, STAR): 1}, {(a, m): 2}, (1, 1)),
        ({(core, m, PROGRAM): 1}, {(core, m): 1}, (1, 1)),
        ({("crates/sioul-core/src/books/mod.rs", m, SECOND): 1}, {}, (1, 0)),
    ]:
        got = tuple(len(lines) for lines in judge(found, allowed))
        if got != wrong:
            failed += 1
            print(f"self-test: {found} with {allowed}: {judge(found, allowed)}")
    for path, refused in [
        ("sioul-app/src/invoices/list.rs", False),
        ("sioul-app/src/clientnew.rs", True),
        ("sioul-cli/src/mcp/tests/invoice_lines.rs", True),
        ("sioul-app/src/backend.rs", False),
        (clients, False),
        ("sioul-core/src/books/invoices.rs", True),
    ]:
        if bool(unnamed(path)) != refused:
            failed += 1
            print(f"self-test: unnamed {path}: {unnamed(path)}")
    door = """
        pub use super::{Invoice, all_in as every};
        #[derive(Debug)]
        pub struct Named { /// Its address.
            pub address: String, hidden: u8 }
        impl Named { fn of() {} pub fn day(&self) -> Option<Date> { None } }
        impl From<Named> for Other { fn from(n: Named) -> Other { x } }
        pub const fn named() {} pub const MOST: usize = 1; pub(crate) enum Done { No }
        #[cfg(test)] mod tests { pub fn stand_in() {} }
    """
    expected = {"Invoice", "every", "Named", "Named::address", "Named::day", "named", "MOST", "Done"}
    if gives(door) != expected:
        failed += 1
        print(f"self-test: a door gives {sorted(gives(door))}, expected {sorted(expected)}")
    for now, listed, wrong in [({"d": {"a"}}, {"d": {"a"}}, (0, 0)), ({"d": {"a", "b"}}, {"d": {"a"}}, (1, 0)), ({"d": {"a"}}, {"d": {"a", "b"}}, (0, 1)), ({"d": {"a"}}, {}, (1, 0))]:
        if tuple(len(lines) for lines in judge_doors(now, listed)) != wrong:
            failed += 1
            print(f"self-test: doors {now} with {listed}: {judge_doors(now, listed)}")
    print("check-modules --self-test:", f"{failed} wrong" if failed else "ok")
    return 1 if failed else 0


def main(args):
    if args == ["--self-test"]:
        return self_test()
    gone = missing()
    if gone:
        print("\n".join(gone))
        return 1
    found, given_now, problems = {}, {}, []
    again = re.compile(r"\bpub\b(?:\s*\([^)]*\))?\s+use\b")
    for path in files():
        side = any(side_of(side, path) for pair in PAIRS for side in pair)
        if not side:
            said = unnamed(path)
            if said:
                problems.append(said)
            if not path.startswith(f"{CORE}/"):
                continue
        with open(os.path.join(ROOT, "crates", path), encoding="utf-8") as f:
            text = f.read()
        if path in doors():
            given_now[f"crates/{path}"] = gives(text)
        if side or again.search(text):
            for (module, kind), count in crossings(path, text).items():
                found[(f"crates/{path}", module, kind)] = count
    counted = {(p, m): n for (p, m, kind), n in found.items() if kind == COUNTED}
    if args == ["--init"]:
        if os.path.exists(LIST):
            sys.exit(f"{LIST} exists: its counts only shrink (--lower).")
        write_list(counted, given_now)
        print(f"{len({p for p, _ in counted})} files, {sum(counted.values())} names listed.")
        return 0
    allowed, given = read_list()
    if args == ["--lower"]:
        write_list({key: min(count, counted.get(key, 0)) for key, count in allowed.items()}, {door: names & given_now.get(door, set()) for door, names in given.items()})
        allowed, given = read_list()
        args = []
    if args:
        sys.exit(__doc__)
    notes = []
    for refused, lower in (judge(found, allowed), judge_doors(given_now, given)):
        problems += refused
        notes += lower
    if notes:
        print("\n".join(notes))
    if problems:
        print("\n".join(problems))
        return 1
    print(f"Every module asks through its door: {sum(counted.values())} names around one in {len({p for p, _ in counted})} files, none more than listed.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
