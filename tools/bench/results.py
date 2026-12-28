#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre

"""What a benchmark found, kept the same way on a computer and on a phone
(docs/benchmarks.md): the result folder, the reading of Sioul's own timing
lines, the summary, and the comparison of two result folders.

    tools/bench/results.py --self-test

A result folder holds:
    results.json   the run's facts (the build, the system, the profile's
                   size), its metrics (one number each, with its unit), its
                   findings as gathered, every sample and every timing line
                   read, with when it came
    metrics.csv    one line per metric: its name, value, unit, spread, words
    samples.csv    one line per sample (memory, CPU, ...), its moment
    summary.md     the short summary, in Markdown
    logs/          the window's logs (a computer) or Sioul's lines of the
                   phone's log (a phone), as they came
    .sioul-bench   the mark of a folder a benchmark made: only such a folder,
                   or an empty one, is written into

Every figure is a count, a size or a time: the lines Sioul writes never name
a person, a title or an address (docs/building.md, "Timing lines"), and the
benchmarks run on invented profiles only.
"""

import csv
import json
import os
import pathlib
import platform
import re
import statistics
import sys
import time

FORMAT = 1
MARK = ".sioul-bench"


class Refused(Exception):
    """A step that cannot go on, said in words: what, why, what to try."""


def say(tool: str, words: str) -> None:
    """One line of progress, on the error output, so that the summary on the
    standard output stays clean."""
    print(f"{tool}: {words}", file=sys.stderr, flush=True)


# --- The result folder --------------------------------------------------------

def inside_a_work_tree(path: pathlib.Path) -> pathlib.Path | None:
    """The git work tree `path` is in (its own folder or one above it holds
    .git), or None. Results never go into one: this repository is public."""
    for folder in [path, *path.parents]:
        if (folder / ".git").exists():
            return folder
    return None


def prepare_folder(out: pathlib.Path, tool: str) -> pathlib.Path:
    """The result folder, made or emptied of a previous result: refused when
    it is inside a git work tree, or holds files a benchmark did not make."""
    out = out.expanduser().resolve()
    tree = inside_a_work_tree(out)
    if tree is not None:
        raise Refused(f"{out} is inside the git work tree {tree}: results are kept out of every repository "
                      "(this one is public). Name a folder elsewhere, such as ~/sioul-bench/today.")
    if out.exists():
        if not out.is_dir():
            raise Refused(f"{out} is a file, not a folder.")
        entries = list(out.iterdir())
        if entries and not (out / MARK).exists():
            raise Refused(f"{out} holds files a benchmark did not make: name a new or empty folder.")
        for entry in entries:
            if entry.is_dir() and not entry.is_symlink():
                import shutil
                shutil.rmtree(entry)
            else:
                entry.unlink()
    out.mkdir(parents=True, exist_ok=True)
    (out / MARK).write_text(f"A result folder made by tools/bench/{tool}; it may be emptied and made again.\n", encoding="utf-8")
    (out / "logs").mkdir()
    return out


class Results:
    """One run's findings, on one side ("computer" or "phone")."""

    def __init__(self, side: str):
        self.side = side
        self.facts: dict = {"tool": "sioul-bench", "format": FORMAT, "side": side,
                            "made": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
                            "machine": {"system": platform.system(), "release": platform.release(), "python": platform.python_version()}}
        self.metrics: dict[str, dict] = {}
        self.samples: list[dict] = []
        self.lines: list[dict] = []
        self.notes: list[str] = []
        # The runs' findings as they were gathered (each start, act, moment, minute), kept whole.
        self.details: dict = {}

    def metric(self, name: str, value, unit: str, words: str, spread: tuple | None = None) -> None:
        """A number to compare between runs, lower being better: a time, a
        size, a share of a core, a count of calls."""
        if value is None:
            return
        entry = {"value": round(float(value), 3), "unit": unit, "words": words}
        if spread is not None:
            entry["spread"] = [round(float(spread[0]), 3), round(float(spread[1]), 3)]
        self.metrics[name] = entry

    def median_metric(self, name: str, values: list, unit: str, words: str) -> None:
        """The median of repeated measures, with their least and most."""
        values = [float(v) for v in values if v is not None]
        if values:
            self.metric(name, statistics.median(values), unit, words, (min(values), max(values)) if len(values) > 1 else None)

    def note(self, words: str) -> None:
        """Something the reader of the summary must know (a step left out, a
        way of driving the window that changes what is measured)."""
        self.notes.append(words)

    def write(self, out: pathlib.Path, summary: str) -> None:
        data = {"facts": self.facts, "metrics": self.metrics, "notes": self.notes, "details": self.details, "samples": self.samples, "lines": self.lines}
        (out / "results.json").write_text(json.dumps(data, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
        with open(out / "metrics.csv", "w", newline="", encoding="utf-8") as f:
            w = csv.writer(f)
            w.writerow(["metric", "value", "unit", "least", "most", "what"])
            for name, m in sorted(self.metrics.items()):
                least, most = m.get("spread", ["", ""])
                w.writerow([name, m["value"], m["unit"], least, most, m["words"]])
        keys = ["run", "t", "moment"]
        for sample in self.samples:
            keys += [k for k in sample if k not in keys and not isinstance(sample[k], (dict, list))]
        with open(out / "samples.csv", "w", newline="", encoding="utf-8") as f:
            w = csv.DictWriter(f, fieldnames=keys, extrasaction="ignore")
            w.writeheader()
            for sample in self.samples:
                w.writerow(sample)
        (out / "summary.md").write_text(summary, encoding="utf-8")


def load(folder: pathlib.Path) -> dict:
    """A result folder's results.json, refused with words when it is not one."""
    path = pathlib.Path(folder).expanduser() / "results.json"
    if not path.is_file():
        raise Refused(f"{folder} holds no results.json: name a folder a benchmark wrote (tools/bench/computer.py or phone.py).")
    data = json.loads(path.read_text(encoding="utf-8"))
    if data.get("facts", {}).get("tool") != "sioul-bench":
        raise Refused(f"{path} is not a benchmark's result.")
    if data["facts"].get("format", 0) > FORMAT:
        raise Refused(f"{path} was written by a newer benchmark (format {data['facts']['format']}): compare it with that one.")
    return data


# --- Sioul's lines ------------------------------------------------------------

NUMBER = r"(\d+(?:\.\d+)?)"

PATTERNS = [
    ("first-frame", re.compile(r"sioul-perf: the first frame drawn (\d+) ms after the start")),
    ("shown", re.compile(r"sioul-perf: shown: (.+?) (filled|drawn) (from the last view|fresh) (\d+) ms after the start")),
    ("start", re.compile(r"sioul-perf: start: (\d+) ms on the window's thread")),
    ("last-view", re.compile(r"sioul-perf: the last view read in (\d+) ms, ended (\d+) ms after the start")),
    ("made", re.compile(r"sioul-perf: (\S+\.qml) made in (\d+) ms")),
    ("act-frame", re.compile(r"sioul-perf: speed: (.+?): (\d+) ms to its first frame")),
    ("act", re.compile(r"sioul-perf: speed: (.+?): (\d+) ms in the act")),
    ("act-reads", re.compile(r"sioul-perf: speed: (.+?): on the window's thread, (\d+) contents decrypted, (\d+) given from memory, (\d+) lists asked, "
                             r"(\d+) written, (\d+) asked of the disk, (\d+) keyring calls")),
    ("rows", re.compile(r"sioul-perf: (.+?): rows published in (\d+) ms, drawn in (\d+) ms")),
    ("job", re.compile(r"sioul-perf: job (\S+): (\d+) ms on thread (.+?), ended (\d+) ms after the start")),
    ("memory", re.compile(r"sioul-perf: memory: resident " + NUMBER + r" MB \(anonymous " + NUMBER + r", files " + NUMBER + r"\), swapped "
                          + NUMBER + r" MB, (\d+) threads(?:; heap " + NUMBER + r" MB in use, " + NUMBER + r" MB free)?")),
    ("plan-run", re.compile(r"sioul-perf: plan run: read (\d+) ms, planned (\d+) ms, upkeep (\d+) ms, views (\d+) ms; the tasks' lists sent (\d+) ms after the run began")),
    ("plan", re.compile(r"sioul-perf: plan: (\d+) tasks planned in (\d+) ms, after everything read in (\d+) ms")),
    ("views", re.compile(r"sioul-perf: views: world read (\d+) ms; (\d+) inbox messages gathered in (\d+) ms \((\d+) cards read in (\d+) ms, (\d+) triaged in (\d+) ms, the rest kept\); "
                         r"the Porch sent (\d+) ms after the making began; budgets (\d+) ms")),
    ("mailbox", re.compile(r"sioul-perf: mailbox: (\d+) rows")),
    ("mail-job", re.compile(r"sioul-perf: mail job (\d+) ms, the mailbox (\d+) ms, (\d+) page\(s\) published (\d+) ms after the job began")),
    ("agenda-job", re.compile(r"sioul-perf: agenda job (\d+) ms, its calendars read (\d+) ms, (\d+) bytes")),
    ("kept", re.compile(r"sioul-perf: kept: everything updated in (\d+) ms")),
    ("ties", re.compile(r"sioul-perf: ties: (\d+) (built|kept) in (\d+) ms")),
    ("read-all", re.compile(r"sioul-perf: everything read in (\d+) ms")),
    ("asked", re.compile(r"sioul-perf: asked (\S+): (\d+) ms")),
    ("step-net", re.compile(r"sioul-perf: step net: (.+)$")),
    ("store", re.compile(r"sioul-store: (route|stat|list|read kept|read opened|read locked|write) \d+ in \d+ ms.*$")),
    ("mark", re.compile(r"sioul-(idle|memory|rest): (\S+)")),
    ("start-step", re.compile(r"\bSioul: (.+?) after (\d+) ms")),
]


def parse_line(text: str) -> dict | None:
    """One line of the window's log as numbers, by its kind; None for a line
    that is not one of Sioul's timing lines (`docs/building.md`, "Timing
    lines"). A timing line of a kind not known here is kept as "other"."""
    for kind, pattern in PATTERNS:
        m = pattern.search(text)
        if not m:
            continue
        g = m.groups()
        if kind == "first-frame":
            return {"kind": kind, "ms": int(g[0])}
        if kind == "shown":
            return {"kind": kind, "view": g[0], "what": g[1], "kept": g[2] != "fresh", "ms": int(g[3])}
        if kind == "start":
            return {"kind": kind, "ms": int(g[0])}
        if kind == "last-view":
            return {"kind": kind, "ms": int(g[0]), "ended": int(g[1])}
        if kind == "made":
            return {"kind": kind, "page": g[0], "ms": int(g[1])}
        if kind in ("act", "act-frame"):
            return {"kind": kind, "label": g[0], "ms": int(g[1])}
        if kind == "act-reads":
            return {"kind": kind, "label": g[0], "decrypted": int(g[1]), "kept": int(g[2]), "lists": int(g[3]), "written": int(g[4]), "stat": int(g[5]), "keyring": int(g[6])}
        if kind == "rows":
            return {"kind": kind, "label": g[0], "published": int(g[1]), "drawn": int(g[2])}
        if kind == "job":
            return {"kind": kind, "name": g[0], "ms": int(g[1]), "thread": g[2], "ended": int(g[3])}
        if kind == "memory":
            out = {"kind": kind, "resident": float(g[0]), "anonymous": float(g[1]), "files": float(g[2]), "swapped": float(g[3]), "threads": int(g[4])}
            if g[5] is not None:
                out["heap_used"], out["heap_free"] = float(g[5]), float(g[6])
            for name, pattern in (("porch", r"Porch (\d+) cards " + NUMBER + r" MB, (\d+) triages " + NUMBER + " MB"),
                                  ("mailbox", r"mailbox (\d+) folders, (\d+) lines " + NUMBER + " MB"),
                                  ("store", r"store (\d+) contents " + NUMBER + r" MB, (\d+) lists of (\d+) files"),
                                  ("answers", r"answers (\d+) kept " + NUMBER + " MB"),
                                  ("window", r"window: (\d+) tasks, (\d+) events, (\d+) contacts, (\d+) notes, (\d+) messages")):
                found = re.search(pattern, text)
                if found:
                    out[name] = [float(x) if "." in x else int(x) for x in found.groups()]
            return out
        if kind == "plan-run":
            return {"kind": kind, "read": int(g[0]), "planned": int(g[1]), "upkeep": int(g[2]), "views": int(g[3]), "sent": int(g[4])}
        if kind == "plan":
            return {"kind": kind, "tasks": int(g[0]), "ms": int(g[1]), "read": int(g[2])}
        if kind == "views":
            return {"kind": kind, "world": int(g[0]), "inbox": int(g[1]), "gathered": int(g[2]), "cards": int(g[3]), "cards_ms": int(g[4]),
                    "triaged": int(g[5]), "triaged_ms": int(g[6]), "porch_sent": int(g[7]), "budgets": int(g[8])}
        if kind == "mailbox":
            return {"kind": kind, "rows": int(g[0])}
        if kind == "mail-job":
            return {"kind": kind, "ms": int(g[0]), "mailbox": int(g[1]), "pages": int(g[2]), "published": int(g[3])}
        if kind == "agenda-job":
            return {"kind": kind, "ms": int(g[0]), "read": int(g[1]), "bytes": int(g[2])}
        if kind == "kept":
            out = {"kind": kind, "ms": int(g[0])}
            counts = re.search(r"(\d+) tasks, (\d+) events, (\d+) contacts, (\d+) notes, (\d+) drafts, (\d+) messages", text)
            if counts:
                out.update(dict(zip(("tasks", "events", "contacts", "notes", "drafts", "messages"), (int(x) for x in counts.groups()))))
            return out
        if kind == "ties":
            return {"kind": kind, "ties": int(g[0]), "how": g[1], "ms": int(g[2])}
        if kind == "read-all":
            return {"kind": kind, "ms": int(g[0])}
        if kind == "asked":
            return {"kind": kind, "what": g[0], "ms": int(g[1])}
        if kind == "step-net":
            return step_net(g[0])
        if kind == "store":
            return store_line(text[text.index("sioul-store: "):])
        if kind == "mark":
            return {"kind": kind, "list": g[0], "moment": g[1]}
        if kind == "start-step":
            return {"kind": kind, "what": g[0], "ms": int(g[1])}
    if "sioul-perf: " in text:
        return {"kind": "other", "text": text[text.index("sioul-perf: "):].strip()[:300]}
    return None


def step_net(rest: str) -> dict:
    """« all 2513408/12034; sharing 140233/3021; …; other 2361141/9013 »:
    bytes received and sent over one background step, in all and by part."""
    out = {"kind": "step-net", "parts": {}}
    for piece in rest.split("; "):
        name, _, figures = piece.strip().rpartition(" ")
        received, _, sent = figures.partition("/")
        if name == "all":
            out["all"] = [int(received), int(sent)] if received.isdigit() and sent.isdigit() else None
        elif received.isdigit() and sent.isdigit():
            out["parts"][name] = [int(received), int(sent)]
    return out


def store_line(line: str) -> dict:
    """One second of the store's counts (`SIOUL_STORE_COUNTS`, docs/store.md,
    "Bench"): the calls by kind with their time, their parts, the threads
    that called most, the writes by folder and writer."""
    out = {"kind": "store", "calls": {}, "parts": {}, "busiest": {}, "writes": {}}
    sections = line[len("sioul-store: "):].split("; ")
    calls = sections[0]
    named = {}
    for section in sections[1:]:
        head, _, body = section.partition(": ")
        named[head] = body
    for call in calls.split(", "):
        m = re.match(r"(.+) (\d+) in (\d+) ms$", call.strip())
        if m:
            out["calls"][m.group(1)] = [int(m.group(2)), int(m.group(3))]
    for part in named.get("parts", "").split(", "):
        m = re.match(r"(.+) (\d+) in (\d+) ms$", part.strip())
        if m:
            out["parts"][m.group(1)] = [int(m.group(2)), int(m.group(3))]
    for thread in named.get("busiest threads", "").split(", "):
        name, _, count = thread.strip().rpartition(" ")
        if count.isdigit():
            out["busiest"][name] = int(count)
    for write in named.get("writes", "").split(", "):
        m = re.match(r"(\S+) (\d+) by (.+)$", write.strip())
        if m:
            out["writes"][f"{m.group(1)} by {m.group(3)}"] = int(m.group(2))
    return out


def store_sum(lines: list[dict]) -> dict:
    """The store's lines of a stretch summed: calls by kind (count, ms), the
    threads that called most, the writes by folder and writer."""
    calls, busiest, writes = {}, {}, {}
    for line in lines:
        for kind, (count, ms) in line["calls"].items():
            had = calls.setdefault(kind, [0, 0])
            had[0] += count
            had[1] += ms
        for name, count in line["busiest"].items():
            busiest[name] = busiest.get(name, 0) + count
        for name, count in line["writes"].items():
            writes[name] = writes.get(name, 0) + count
    order = lambda d: dict(sorted(d.items(), key=lambda kv: (-kv[1], kv[0])))
    return {"calls": calls, "busiest": order(busiest), "writes": order(writes)}


# --- The words of the summary and of the comparison ---------------------------

def table(headers: list[str], rows: list[list]) -> str:
    """A Markdown table."""
    out = ["| " + " | ".join(headers) + " |", "|" + "---|" * len(headers)]
    out += ["| " + " | ".join("" if cell is None else str(cell) for cell in row) + " |" for row in rows]
    return "\n".join(out) + "\n"


def figure(value, unit: str) -> str:
    """A metric as people read it: 812 ms, 143.2 MB, 0.21 %."""
    if value is None:
        return ""
    if unit == "ms":
        return f"{value:.0f} ms"
    if unit == "MB":
        return f"{value:.1f} MB"
    if unit == "%":
        return f"{value:.2f} %"
    if unit == "bytes":
        return f"{value / 1024:.0f} kB" if value >= 1024 else f"{value:.0f} B"
    if unit == "/s":
        return f"{value:.1f}/s"
    return f"{value:.0f}" if float(value).is_integer() else f"{value:.2f}"


# How far apart two values must be to be said, by unit: as a share of the
# first and as an amount, both passed. Below them, two runs of the same
# build differ as much (docs/benchmarks.md, "Comparing").
THRESHOLDS = {"ms": (0.10, 20.0), "MB": (0.05, 5.0), "%": (0.25, 0.10), "count": (0.10, 5.0), "bytes": (0.10, 102400.0), "/s": (0.20, 1.0)}


def compare(before: dict, after: dict) -> list[dict]:
    """Each metric of either result side by side: its change, and "worse",
    "better" or "" (within what two runs of one build differ by). A metric
    in one result alone is listed with nothing to compare."""
    rows = []
    for name in sorted(set(before["metrics"]) | set(after["metrics"])):
        a, b = before["metrics"].get(name), after["metrics"].get(name)
        row = {"metric": name, "unit": (a or b)["unit"], "words": (a or b)["words"], "before": a and a["value"], "after": b and b["value"], "change": None, "said": ""}
        if a and b:
            diff = b["value"] - a["value"]
            relative, amount = THRESHOLDS.get(row["unit"], (0.10, 0.0))
            width = lambda m: (m["spread"][1] - m["spread"][0]) if m.get("spread") else 0.0
            noise = (width(a) + width(b)) / 2
            row["change"] = diff
            if abs(diff) > max(amount, relative * abs(a["value"]), noise):
                row["said"] = "worse" if diff > 0 else "better"
        rows.append(row)
    return rows


def comparison_markdown(before: dict, after: dict, rows: list[dict], names: tuple[str, str]) -> str:
    """The comparison in Markdown: what changed beyond the noise first, then
    every metric."""
    out = [f"# Benchmarks compared: {names[0]} → {names[1]}\n"]
    for label, data in (("Before", before), ("After", after)):
        facts = data["facts"]
        build = facts.get("build", {}).get("described") or facts.get("build", {}).get("version") or "?"
        out.append(f"- **{label}**: {facts.get('side')}, build {build}, made {facts.get('made', '?')}, profile {facts.get('profile', {}).get('size', '?')}.")
    if before["facts"].get("side") != after["facts"].get("side"):
        out.append("- The two results come from different sides (a computer and a phone): their figures do not compare.")
    if before["facts"].get("profile", {}).get("counts") != after["facts"].get("profile", {}).get("counts"):
        out.append("- The two profiles differ in size: what grows with them differs too.")
    flagged = [r for r in rows if r["said"]]
    out.append("")
    if flagged:
        out.append("## Beyond the noise\n")
        out.append(table(["Metric", "Before", "After", "Change", ""], [[r["words"], figure(r["before"], r["unit"]), figure(r["after"], r["unit"]),
                                                                        signed(r["change"], r["unit"]), r["said"]] for r in flagged]))
    else:
        out.append("Nothing changed beyond what two runs of one build differ by.\n")
    out.append("## Every metric\n")
    out.append(table(["Metric", "Name", "Before", "After", "Change", ""], [[r["words"], f"`{r['metric']}`", figure(r["before"], r["unit"]), figure(r["after"], r["unit"]),
                                                                          signed(r["change"], r["unit"]), r["said"]] for r in rows]))
    return "\n".join(out)


def signed(change, unit: str) -> str:
    if change is None:
        return ""
    return ("+" if change > 0 else "−" if change < 0 else "±") + figure(abs(change), unit)


# --- Self-test ----------------------------------------------------------------

# Lines as Sioul writes them (their format strings in crates/sioul-app/src/perf.rs,
# backend.rs, work.rs, mail.rs, steps.rs, crates/sioul-core/src/sealed/counts.rs
# and main.qml), with invented figures.
SAMPLES = {
    "sioul-perf: the first frame drawn 1099 ms after the start": {"kind": "first-frame", "ms": 1099},
    "sioul-perf: shown: the Porch filled from the last view 80 ms after the start": {"kind": "shown", "view": "the Porch", "what": "filled", "kept": True, "ms": 80},
    "sioul-perf: shown: the tasks' lists drawn fresh 7000 ms after the start": {"kind": "shown", "view": "the tasks' lists", "what": "drawn", "kept": False, "ms": 7000},
    "sioul-perf: start: 41 ms on the window's thread": {"kind": "start", "ms": 41},
    "qml: sioul-perf: TasksPage.qml made in 184 ms": {"kind": "made", "page": "TasksPage.qml", "ms": 184},
    "I qml     : sioul-perf: android/SitesPage.qml made in 22 ms": {"kind": "made", "page": "android/SitesPage.qml", "ms": 22},
    "qml: sioul-perf: speed: Tasks, made: 12 ms in the act": {"kind": "act", "label": "Tasks, made", "ms": 12},
    "qml: sioul-perf: speed: Mailbox, again: 85 ms to its first frame": {"kind": "act-frame", "label": "Mailbox, again", "ms": 85},
    "qml: sioul-perf: speed: a task ticked: on the window's thread, 0 contents decrypted, 3 given from memory, 1 lists asked, 0 written, 2 asked of the disk, 0 keyring calls":
        {"kind": "act-reads", "label": "a task ticked", "decrypted": 0, "kept": 3, "lists": 1, "written": 0, "stat": 2, "keyring": 0},
    "sioul-perf: job agenda: 27 ms on thread backend, ended 3400 ms after the start, asked 3 times since its last run: work.rs:1 ×2":
        {"kind": "job", "name": "agenda", "ms": 27, "thread": "backend", "ended": 3400},
    "sioul-perf: plan run: read 420 ms, planned 130 ms, upkeep 65 ms, views 40 ms; the tasks' lists sent 700 ms after the run began":
        {"kind": "plan-run", "read": 420, "planned": 130, "upkeep": 65, "views": 40, "sent": 700},
    "sioul-perf: views: world read 216 ms; 491 inbox messages gathered in 1122 ms (491 cards read in 969 ms, 1 triaged in 4 ms, the rest kept); the Porch sent 1738 ms after the making began; budgets 341 ms":
        {"kind": "views", "world": 216, "inbox": 491, "gathered": 1122, "cards": 491, "cards_ms": 969, "triaged": 1, "triaged_ms": 4, "porch_sent": 1738, "budgets": 341},
    "sioul-perf: mail job 65 ms, the mailbox 64 ms, 0 page(s) published 66 ms after the job began": {"kind": "mail-job", "ms": 65, "mailbox": 64, "pages": 0, "published": 66},
    "sioul-perf: step net: all 2513408/12034; sharing 140233/3021; sealed 0/0; mail 12034/0; other 2361141/9013":
        {"kind": "step-net", "all": [2513408, 12034], "parts": {"sharing": [140233, 3021], "sealed": [0, 0], "mail": [12034, 0], "other": [2361141, 9013]}},
    "sioul-perf: step net: all ?; sharing 1/2": {"kind": "step-net", "all": None, "parts": {"sharing": [1, 2]}},
    "qml: sioul-idle: begin": {"kind": "mark", "list": "idle", "moment": "begin"},
    "qml: sioul-memory: pages-gc": {"kind": "mark", "list": "memory", "moment": "pages-gc"},
    "Sioul: the window loaded after 812 ms": {"kind": "start-step", "what": "the window loaded", "ms": 812},
    "sioul-perf: something new: 3 ms": {"kind": "other", "text": "sioul-perf: something new: 3 ms"},
    "qt.qpa: nothing of ours": None,
}


def self_test() -> None:
    for text, expected in SAMPLES.items():
        got = parse_line(text)
        assert got == expected, (text, got)
    memory = parse_line("sioul-perf: memory: resident 675.0 MB (anonymous 520.0, files 155.0), swapped 0.0 MB, 48 threads; heap 400.0 MB in use, 120.0 MB free; "
                        "Porch 12 cards 1.5 MB, 30 triages 0.1 MB, 4 verdicts; mailbox 3 folders, 122 lines 0.4 MB; agenda 40 files, 90 occurrences; "
                        "store 10 contents 2.0 MB, 5 lists of 90 files; answers 7 kept 0.3 MB; reading kept: 1 calendar files (texts 0.1 MB), 2 cards (texts 0.1 MB), "
                        "3 notes, 4 mail folders of 5 messages, 6 handles; window: 413 tasks, 2000 events, 1000 contacts, 1254 notes, 3707 messages")
    assert memory["resident"] == 675.0 and memory["heap_used"] == 400.0 and memory["heap_free"] == 120.0 and memory["threads"] == 48, memory
    assert memory["window"] == [413, 2000, 1000, 1254, 3707] and memory["porch"] == [12, 1.5, 30, 0.1], memory
    # On a system whose C library does not say its heap, the line has no heap.
    assert "heap_used" not in parse_line("sioul-perf: memory: resident 1.0 MB (anonymous 1.0, files 0.0), swapped 0.0 MB, 3 threads; Porch 0 cards 0.0 MB, 0 triages 0.0 MB, 0 verdicts")
    store = parse_line("sioul-store: route 120 in 3 ms, stat 40 in 1 ms, read opened 2 in 5 ms; parts: look 40 in 1 ms, open 2 in 2 ms; "
                       "slowest reads: data/notes 2 in 5 ms by main; busiest threads: main 100, pool minute 60; writes: state/sioul 2 by work-show")
    assert store["calls"] == {"route": [120, 3], "stat": [40, 1], "read opened": [2, 5]}, store
    assert store["parts"] == {"look": [40, 1], "open": [2, 2]} and store["busiest"] == {"main": 100, "pool minute": 60}, store
    assert store["writes"] == {"state/sioul by work-show": 2}, store
    summed = store_sum([store, store])
    assert summed["calls"]["route"] == [240, 6] and summed["busiest"]["main"] == 200 and summed["writes"]["state/sioul by work-show"] == 4, summed
    kept = parse_line("sioul-perf: kept: everything updated in 12 ms, from the copy kept: 3 files and 2 parts read again, 40 stamped in 2 ms (calendars 1 ms, cards 0 ms, notes 1 ms, drafts 0 ms, mail 0 ms, budget, projects and links 0 ms, assembled 1 ms); notes: 3 named; 413 tasks, 2000 events, 1000 contacts, 1254 notes, 0 drafts, 3707 messages")
    assert kept["ms"] == 12 and kept["tasks"] == 413 and kept["messages"] == 3707, kept
    # The comparison: a change beyond both thresholds is said, one within them is not;
    # the noise of repeated runs widens what is left unsaid.
    before = {"facts": {"side": "computer"}, "metrics": {"a": {"value": 100.0, "unit": "ms", "words": "A"}, "b": {"value": 100.0, "unit": "MB", "words": "B"},
                                                        "c": {"value": 200.0, "unit": "ms", "words": "C", "spread": [150.0, 250.0]}, "d": {"value": 1.0, "unit": "%", "words": "D"}}}
    after = {"facts": {"side": "computer"}, "metrics": {"a": {"value": 130.0, "unit": "ms", "words": "A"}, "b": {"value": 103.0, "unit": "MB", "words": "B"},
                                                       "c": {"value": 260.0, "unit": "ms", "words": "C", "spread": [150.0, 350.0]}, "e": {"value": 5.0, "unit": "count", "words": "E"}}}
    said = {r["metric"]: r["said"] for r in compare(before, after)}
    assert said == {"a": "worse", "b": "", "c": "", "d": "", "e": ""}, said
    after["metrics"]["a"]["value"] = 70.0
    assert {r["metric"]: r["said"] for r in compare(before, after)}["a"] == "better"
    text = comparison_markdown(before, after, compare(before, after), ("x", "y"))
    assert "Beyond the noise" in text and "−30 ms" in text, text
    assert figure(1536, "bytes") == "2 kB" and figure(0.2134, "%") == "0.21 %" and figure(12.0, "count") == "12"
    # A result folder is never made inside a git work tree.
    import tempfile
    with tempfile.TemporaryDirectory() as scratch:
        root = pathlib.Path(scratch)
        (root / "tree" / ".git").mkdir(parents=True)
        try:
            prepare_folder(root / "tree" / "out", "results.py")
            raise AssertionError("a folder inside a work tree was taken")
        except Refused:
            pass
        (root / "busy").mkdir()
        (root / "busy" / "someone's.txt").write_text("x")
        try:
            prepare_folder(root / "busy", "results.py")
            raise AssertionError("a folder holding other files was taken")
        except Refused:
            pass
        out = prepare_folder(root / "fresh", "results.py")
        (out / "old.txt").write_text("x")
        prepare_folder(root / "fresh", "results.py")
        assert not (out / "old.txt").exists() and (out / MARK).exists()
        r = Results("computer")
        r.metric("start.first_frame_ms", 812.4, "ms", "The first frame")
        r.median_metric("view.tasks.first_ms", [100, 120, 90], "ms", "Tasks, first")
        r.samples.append({"run": "speed", "t": 1.0, "moment": "x", "rss_mb": 100.0})
        r.write(out, "# x\n")
        loaded = load(out)
        assert loaded["metrics"]["view.tasks.first_ms"] == {"value": 100.0, "unit": "ms", "words": "Tasks, first", "spread": [90.0, 120.0]}, loaded
        assert (out / "samples.csv").read_text().splitlines()[0] == "run,t,moment,rss_mb"
    print("results.py: self-test passed")


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        self_test()
    else:
        print(__doc__)
        sys.exit(0 if sys.argv[1:] in ([], ["--help"], ["-h"]) else 2)
