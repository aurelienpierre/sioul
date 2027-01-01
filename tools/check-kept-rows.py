#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre

"""Refuses, in the window's QML, what takes a field away from who types in it.

- A list of rows holding an entry (a text, a number, a choice, a day, an
  hour) is never given a JavaScript list: a Repeater or a ListView makes every
  row again at each change of such a list, and the field typed in goes with its
  row, a phone's keyboard with it. The way out is `KeptRows` (a Repeater) or a
  `RowKeeper` (a ListView), which keep their rows.
  What is accepted without them: a number or a count (`lines.length`, a
  property `int`), a list of constants, the id of a ListModel, a RowKeeper's
  model. Or a comment on the line above `model:`, which says why this list
  never changes while one types: `// Rows that stay: …`.
- Rows kept are never known by their place (`keyOf: (row, index) => index`,
  `row.at`): a line another device adds above would put its neighbour under the
  words being typed, which would then be saved over it. Their own id, or what
  they hold. Where they have no name (no `keyOf`), what becomes of words typed
  in a row that goes is said: `onTypedGone`, or a comment above `list:`,
  `// Rows with no name: …`. A `RowKeeper` is told its `view:`, without which it
  does not know the row typed in.
- An entry kept when it is left (`onEditingFinished`: `TextField`, `TextArea`,
  `ClockField`) never binds `text:` to what its form holds: the form read again
  meanwhile would put its own words over those being typed. The way out is
  `given: [the words]`, which `FormField`, `FormArea` and `ClockField` have.
- A `DateField` whose day is kept (`onEdited`) never binds `date:`, a binding
  that ends at the first digit typed: another thing's day would then stay under
  the first one's. The way out is `given: [the day]`, or a comment above it that
  says where it is bound again: `// A day bound again: …`.

What an entry is, is found by reading: Qt's own, and every component of the
window that holds one. docs/qt-quick.md, "A list of rows with fields".
Exit status 1 when something is refused.

    tools/check-kept-rows.py [--self-test]
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
QML = ROOT / "crates" / "sioul-app" / "qml"

ENTRIES = {"TextField", "TextArea", "TextInput", "TextEdit", "SpinBox", "DoubleSpinBox", "ComboBox"}
VIEWS = {"Repeater", "ListView", "GridView", "TableView", "TreeView", "PathView", "Instantiator"}
OBJECT = re.compile(r"(?<![\w.])(?:component\s+(\w+)\s*:\s*)?((?:\w+\.)?[A-Z]\w*)\s*(?:on\s+[\w.]+\s*)?\{")
STAYS = re.compile(r"//\s*Rows that stay: \S")
NAMELESS = re.compile(r"//\s*Rows with no name: \S")
REBOUND = re.compile(r"//\s*A day bound again: \S")


def blank(text):
    """The code alone, as long as the text: comments as spaces, strings as underscores between their quotes."""
    out, at, before = [], 0, "\n"
    hide = lambda part, by: "".join("\n" if c == "\n" else by for c in part)
    while at < len(text):
        c = text[at]
        if text.startswith("//", at):
            end = text.find("\n", at)
            end = len(text) if end < 0 else end
            out.append(" " * (end - at))
        elif text.startswith("/*", at):
            end = text.find("*/", at)
            end = len(text) if end < 0 else end + 2
            out.append(hide(text[at:end], " "))
        elif c in "\"'`":
            end = at + 1
            while end < len(text) and text[end] != c:
                end += 2 if text[end] == "\\" else 1
            out.append(c + hide(text[at + 1:end], "_") + c)
            end += 1
            before = c
        elif c == "/" and before in "(=,:[!&|?{;\n" and (found := re.match(r"/(?:\\.|\[(?:\\.|[^\]\\\n])*\]|[^/\\\n\[])+/[a-z]*", text[at:])):
            end = at + len(found[0])
            out.append("/" + "_" * (len(found[0]) - 2) + "/")
            before = "/"
        else:
            end = at + 1
            out.append(c)
            before = before if c.isspace() else c
        at = end
    return "".join(out)


def closing(code, at):
    """The place of the brace that closes the one at `at`."""
    depth = 0
    for i in range(at, len(code)):
        depth += {"{": 1, "}": -1}.get(code[i], 0)
        if depth == 0:
            return i
    return len(code)


class File:
    def __init__(self, name, text):
        self.name, self.text, self.code = name, text, blank(text)
        # (type, its opening brace, its closing one, the inline component it declares, where it starts)
        self.objects = []
        for found in OBJECT.finditer(self.code):
            at = found.end() - 1
            self.objects.append((found[2].split(".")[-1], at, closing(self.code, at), found[1], found.start(2)))

    def line(self, at):
        return self.code.count("\n", 0, at) + 1

    def given(self, start, end, name):
        """What an object's own `name:` is bound to: (where the value starts, where it ends), or None."""
        at = start + 1
        while at < end:
            if self.code[at] == "{":
                at = closing(self.code, at)
            elif (found := re.match(name + r"\s*:", self.code[at:at + 60])) and not re.match(r"[\w.]", self.code[at - 1]):
                first = last = at + found.end()
                depth = 0
                while last < end:
                    c = self.code[last]
                    if c in "([{":
                        depth += 1
                    elif c in ")]}":
                        depth -= 1
                    elif c in "\n;" and depth == 0 and self.code[first:last].strip():
                        # A line that ends on an operator, or begins the next by one, goes on.
                        if c == ";" or not (re.search(r"[?:&|+,=(]\s*$", self.code[first:last]) or re.match(r"\s*[?:&|+.]", self.code[last + 1:])):
                            break
                    last += 1
                return first, last
            at += 1
        return None

    def rows(self, kind, start, end):
        """Where a view's rows are written: [(start, end)]."""
        found = self.given(start, end, "delegate")
        if found is None:
            # A Repeater's rows may be written inside it, without their name.
            inside = []
            for (_, a, b, _, first) in self.objects:
                lone = not re.search(r":\s*$", self.code[start + 1:first])
                if kind in ("Repeater", "Instantiator") and start < a < end and lone and not any(x <= a <= y for x, y in inside):
                    inside.append((first, b))
            return inside[:1]
        words = self.code[found[0]:found[1]]
        if "{" in words:
            return [found]
        out = []
        for name in re.findall(r"\b[a-z]\w*", words):
            for (kind, a, b, _, first) in self.objects:
                if kind == "Component" and (held := self.given(a, b, "id")) and self.code[held[0]:held[1]].strip() == name:
                    out.append((a, b))
        return out


def entries_of(files):
    """The names of every component that holds an entry one may change."""
    holds = set(ENTRIES)

    def inside(file, start, end):
        return any(kind in holds and a >= start and b <= end and not read_only(file, a, b) for (kind, a, b, _, _) in file.objects)

    def read_only(file, a, b):
        found = file.given(a, b, "readOnly")
        return found is not None and file.code[found[0]:found[1]].strip() == "true"

    more = True
    while more:
        more = False
        for file in files:
            stem = Path(file.name).stem
            if stem not in holds and stem != "main" and not stem.startswith("Style") and inside(file, 0, len(file.code)):
                holds.add(stem)
                more = True
            for (kind, a, b, own, _) in file.objects:
                if own and own not in holds and (kind in holds or inside(file, a, b)):
                    holds.add(own)
                    more = True
    return inside


def constant(words):
    """A list written out, nothing in it read from elsewhere."""
    bare = re.sub(r"([\"'`])[_\n]*\1", "", words)
    return bare.startswith("[") and bare.endswith("]") and not re.search(r"\b[A-Za-z_]\w*\b(?!\s*:)", bare)


def lasting(file, words):
    """A model whose rows are not made again at a value's change."""
    words = words.strip()
    while words.startswith("(") and words.endswith(")"):
        words = words[1:-1].strip()
    if choice := re.match(r"[^?]*\?(?![?.])(.*?)(?<!\w):(.*)$", re.sub(r"\s+", " ", words)) or re.match(r"[^?]*\?(?![?.])(.*?):(.*)$", re.sub(r"\s+", " ", words)):
        return all(lasting(file, part) for part in choice.groups())
    if re.fullmatch(r"\d+", words) or constant(words):
        return True
    if re.fullmatch(r"(?:[\w.\[\]]+|\([^()]*\))\.(?:length|count)(?:\s*\+\s*(?:[\w.]+))*", words):
        return True
    last = words.split(".")[-1]
    if not re.fullmatch(r"[\w.]+", words):
        return False
    if re.search(r"\bproperty\s+(?:int|ListModel)\s+" + last + r"\b", file.code):
        return True
    if found := re.search(r"\breadonly\s+property\s+var\s+" + last + r"\s*:", file.code):
        start = found.end()
        opening = re.match(r"\s*\[", file.code[start:])
        if opening:
            depth, end = 0, start + opening.end() - 1
            while end < len(file.code):
                depth += {"[": 1, "]": -1}.get(file.code[end], 0)
                end += 1
                if depth == 0:
                    break
            if constant(file.code[start:end].strip()):
                return True
    wanted, names = ("RowKeeper", words[:-len(".model")]) if words.endswith(".model") else ("ListModel", words)
    return any(kind == wanted and (held := file.given(a, b, "id")) and file.code[held[0]:held[1]].strip() == names for (kind, a, b, _, _) in file.objects)


def explained(file, at, by=STAYS):
    """A comment right above the line says why this is right here."""
    lines = file.text.splitlines()
    above = file.line(at) - 2
    while above >= 0 and lines[above].strip().startswith("//"):
        if by.search(lines[above]):
            return True
        above -= 1
    return False


def by_place(words):
    """Whether what `keyOf` gives holds the row's place."""
    words = words.strip()
    if second := re.match(r"\(\s*\w+\s*,\s*(\w+)\s*\)\s*=>", words):
        return re.search(r"\b" + second[1] + r"\b", words[second.end():]) is not None
    return re.search(r"\.(?:at|index|position)\b", words) is not None


def unnamed(file, kind, a, b, first):
    """What is wrong with how kept rows are known, or ""."""
    key, rows = file.given(a, b, "keyOf"), file.given(a, b, "list")
    if rows is None:
        return ""
    if key is not None and by_place(file.code[key[0]:key[1]]):
        return "its rows are known by their place, which another device's line above changes: known by their id, or by what they hold (no keyOf)"
    if kind == "RowKeeper" and file.given(a, b, "view") is None:
        return "it is not told the `view:` that shows its rows, and cannot know the one typed in"
    at = rows[0] + len(file.code[rows[0]:rows[1]]) - len(file.code[rows[0]:rows[1]].lstrip())
    if key is None and file.given(a, b, "onTypedGone") is None and not explained(file, at, NAMELESS):
        return "its rows have no name: give `keyOf` their id, take the words of a row that goes (onTypedGone), or say above `list:` why none is lost (// Rows with no name: …)"
    return ""


def refused(files):
    holds_entry = entries_of(files)
    out = []
    for file in files:
        for (kind, a, b, _, first) in file.objects:
            if kind in VIEWS:
                model = file.given(a, b, "model")
                if model is None or not any(holds_entry(file, x, y) for x, y in file.rows(kind, a, b)):
                    continue
                at = model[0] + len(file.code[model[0]:model[1]]) - len(file.code[model[0]:model[1]].lstrip())
                if not lasting(file, file.code[model[0]:model[1]]) and not explained(file, at):
                    words = re.sub(r"\s+", " ", file.text[model[0]:model[1]]).strip()
                    way = "a RowKeeper's model" if kind != "Repeater" else "KeptRows { list: … }"
                    out.append(f"{file.name}:{file.line(at)}: the rows of this {kind} hold an entry and are all made again when its list changes ({words[:80]}): use {way}, or say above it why the list never changes while one types (// Rows that stay: …)")
            elif kind in ("KeptRows", "RowKeeper") and file.name not in ("KeptRows.qml", "RowKeeper.qml"):
                if wrong := unnamed(file, kind, a, b, first):
                    out.append(f"{file.name}:{file.line(first)}: {kind}: {wrong}")
            elif kind == "DateField":
                day = file.given(a, b, "date")
                if day is None or file.given(a, b, "onEdited") is None or re.fullmatch(r"\s*([\"'`])_*\1\s*", file.code[day[0]:day[1]]):
                    continue
                at = day[0] + len(file.code[day[0]:day[1]]) - len(file.code[day[0]:day[1]].lstrip())
                if not explained(file, at, REBOUND):
                    out.append(f"{file.name}:{file.line(at)}: this DateField's binding on `date:` ends at the first digit typed: use given: [ … ], or say above it where it is bound again (// A day bound again: …)")
            elif kind in ("TextField", "TextArea", "ClockField"):
                text = file.given(a, b, "text")
                if text is None or file.given(a, b, "onEditingFinished") is None:
                    continue
                words = file.code[text[0]:text[1]].strip()
                if not re.fullmatch(r"([\"'`])_*\1", words):
                    way = {"TextField": "FormField", "TextArea": "FormArea"}.get(kind, kind)
                    out.append(f"{file.name}:{file.line(first)}: this {kind} is kept when it is left, and its `text:` is written over while one types: use {way} {{ given: [ … ] }}")
    return out


REFUSED = {
    "a list given again by its rows": "Repeater { model: form.rows; delegate: RowLayout { TextField { text: modelData.name; onTextEdited: form.change(index, text) } } }",
    "rows without their name": "Repeater { model: form.on ? form.rows : []\n RowLayout { ComboBox {} } }",
    "a list read from the backend": "ListView { model: JSON.parse(form.sioul.rows()); delegate: SpinBox {} }",
    "rows written elsewhere in the file": "Item { Component { id: line; Item { TextArea {} } }\n ListView { model: page.lines; delegate: line } }",
    "a component that holds an entry": "Repeater { model: page.days; delegate: Hour {} }",
    "a field kept when it is left": "TextField { text: form.name; onEditingFinished: form.keep(text) }",
    "a list computed": "Repeater { model: form.rows.filter(r => r.on); delegate: TextField {} }",
    "rows kept by their place": "KeptRows { list: form.rows; keyOf: (row, index) => form.key + index; onTypedGone: w => form.keep(w); delegate: TextField {} }",
    "rows kept by the place they hold": 'KeptRows { list: form.rows; keyOf: row => [row.date, row.at].join("|"); delegate: TextField {} }',
    "rows with no name": "KeptRows { list: form.rows; delegate: TextField {} }",
    "a keeper that is not told its view": "Item { RowKeeper { id: lines; list: form.rows; keyOf: row => row.id }\n ListView { model: lines.model; delegate: TextField {} } }",
    "an hour kept when it is left": "ClockField { text: form.from; onEditingFinished: form.keep(text) }",
    "a day bound": "DateField { date: form.day; onEdited: form.keep(date) }",
}
ACCEPTED = {
    "a count": "Repeater { model: (form.rows || []).length; delegate: TextField {} }",
    "a number": "Repeater { model: form.week ? 7 : 0; delegate: TextField {} }",
    "constants": 'Repeater { model: ["from", "to"]; delegate: TextField {} }',
    "constants with a name": 'Item { id: form; readonly property var ends: [{ at: "from" }, { at: "to" }]\n Repeater { model: form.ends; delegate: TextField {} } }',
    "a ListModel": "Item { ListModel { id: rows }\n Repeater { model: rows; delegate: TextField {} } }",
    "rows kept": "KeptRows { list: form.rows; keyOf: row => row.id; delegate: TextField {} }",
    "rows with no name, their words taken": "KeptRows { list: form.rows; onTypedGone: words => form.keep(words); delegate: TextField {} }",
    "rows with no name, explained": "KeptRows {\n // Rows with no name: the form's own list.\n list: form.rows\n delegate: TextField {} }",
    "rows named, their place unread": "KeptRows { list: form.rows; keyOf: (row, index) => row.id; delegate: TextField {} }",
    "an hour of its form": "ClockField { given: [form.from]; onEditingFinished: form.keep(text) }",
    "a day of its form": "DateField { given: [form.day]; onEdited: form.keep(date) }",
    "a day shown": "DateField { date: form.day }",
    "a day bound again": "DateField {\n // A day bound again: as the form opens.\n date: form.day\n onEdited: form.keep(date) }",
    "a list's rows kept": "Item { RowKeeper { id: lines; view: list; list: form.rows; keyOf: row => row.id }\n ListView { model: lines.model; delegate: TextField {} } }",
    "explained": "Repeater {\n // Rows that stay: the columns change with the window's width alone.\n model: form.columns\n delegate: TextField {} }",
    "no entry": "Repeater { model: form.rows; delegate: Label {} }",
    "read only": "Repeater { model: form.rows; delegate: TextEdit { readOnly: true } }",
    "an entry beside the rows": "ListView { model: form.rows; delegate: Label {}\n header: TextField {} }",
    "a field of its form": "FormField { given: [form.name]; onEditingFinished: form.keep(text) }",
}


def self_test():
    hour = File("Hour.qml", "Item { TextInput {} }")
    wrong = []
    for name, text in REFUSED.items():
        if not refused([File("Case.qml", text), hour]):
            wrong.append(f"accepted, and should be refused: {name}")
    for name, text in ACCEPTED.items():
        for said in refused([File("Case.qml", text), hour]):
            wrong.append(f"refused, and should be accepted: {name}: {said}")
    return wrong


def main():
    if sys.argv[1:] == ["--self-test"]:
        said = self_test()
        done = f"kept rows: {len(REFUSED)} cases refused, {len(ACCEPTED)} accepted"
    else:
        files = [File(path.relative_to(QML).as_posix(), path.read_text(encoding="utf-8")) for path in sorted(QML.rglob("*.qml"))]
        said = refused(files)
        done = f"kept rows: {len(files)} files"
    for one in said:
        print(one)
    if not said:
        print(done)
    return 1 if said else 0


if __name__ == "__main__":
    sys.exit(main())
