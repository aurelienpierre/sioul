#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
"""The scenarios of tests/life/, read as the tests read them.

    python3 tools/demo/life.py check [FILE…]     say whether each scenario reads, and where not
    python3 tools/demo/life.py list              each scenario, its file, and the bug it shows

A scenario is a small text file: its tasks, then dated lines of what is done
and of what must be true after it (docs/building.md, "Scenarios of a life").
The tests that play them are Rust (crates/sioul-core/tests/life.rs through
the core's functions, crates/sioul-cli/src/mcp/tests/life.rs through MCP);
this file reads the same words, so that a scenario can be checked without
building anything, and so that make-demo.py --scenario can write its start
into a demo profile. Both readers follow the grammar below: a change here is
a change there.

The grammar, line by line (blank lines and lines starting with # are skipped):
- header, before the first task: `scenario: TITLE` (needed), `bug: ENTRY`
  (the TODO entry of a known bug: the scenario must fail until it is fixed),
  `zone: Europe/Paris`, `room: MINUTES` (a day's room for tasks, 480 unsaid),
  `mcp: no` (left out of the MCP run), `start: YYYY-MM-DD HH:MM` (needed);
- a task: `task NAME: TITLE`, then indented `key: value` lines: repeat, until,
  start, due, length, waits for, step of, done, tags, project, and the bare
  word `not negotiable`; `checklist: Towel, Goggles` gives it a checklist;
- a moment: `YYYY-MM-DD HH:MM ACT`, `HH:MM ACT` (the same day) or
  `next day [HH:MM] [ACT]`; the act may be left out (only the clock moves);
- under a moment, indented checks: `NAME: CHECK` or `project ID: CHECK`.
"""

import re
import sys
from dataclasses import dataclass, field
from datetime import date, datetime, timedelta
from pathlib import Path

FOLDER = Path(__file__).resolve().parents[2] / "tests" / "life"

HEADER_KEYS = ("scenario", "bug", "zone", "room", "mcp", "start")
TASK_KEYS = ("repeat", "until", "start", "due", "length", "waits for", "step of", "done", "tags", "project", "checklist")
ACTS = ("done", "started", "stopped", "given up", "not today", "reopened")
EVENTS = ("done", "put off", "set aside", "due", "last step done")
NAME = re.compile(r"^[A-Za-z0-9_-]+$")
UNITS = {"day": "day", "days": "day", "week": "week", "weeks": "week", "month": "month", "months": "month", "year": "year", "years": "year"}


class Unread(Exception):
    """A line that does not read: its number and why."""

    def __init__(self, line: int, why: str):
        super().__init__(f"line {line}: {why}")
        self.line = line


@dataclass
class Wait:
    name: str
    # The delay after it: (number, "minute" | "day" | "week" | "month"); (0, "minute") for none.
    delay: tuple = (0, "minute")


@dataclass
class TaskSpec:
    name: str
    title: str
    line: int
    repeat: str = ""          # daily, weekly, monthly, yearly, when wanted
    every: int = 1
    until: date | None = None
    start: str = ""           # "2026-03-02" or "2026-03-02T09:00"
    due: str = ""
    minutes: int = 0
    waits: list = field(default_factory=list)
    parent: str = ""
    done: datetime | None = None
    tags: list = field(default_factory=list)
    project: str = ""
    not_negotiable: bool = False
    checklist: list = field(default_factory=list)


@dataclass
class Check:
    line: int
    subject: str              # a task's name, or "project ID"
    words: str


@dataclass
class Moment:
    line: int
    at: datetime
    act: str                  # "", "done", "noted", "ticked", "undo"…
    name: str = ""
    minutes: int = 0
    item: str = ""            # the checklist's item, for "ticked"
    checks: list = field(default_factory=list)


@dataclass
class Scenario:
    path: Path
    title: str = ""
    bug: str = ""
    zone: str = "Europe/Paris"
    room: int = 480
    mcp: bool = True
    start: datetime | None = None
    tasks: dict = field(default_factory=dict)
    moments: list = field(default_factory=list)


def moment_of(text: str, line: int) -> datetime:
    try:
        if not re.fullmatch(r"\d{4}-\d{2}-\d{2} \d{2}:\d{2}", text.strip()):
            raise ValueError
        return datetime.strptime(text.strip(), "%Y-%m-%d %H:%M")
    except ValueError:
        raise Unread(line, f"“{text.strip()}” is not a day and a time, as 2026-03-02 08:00") from None


def day_of(text: str, line: int) -> date:
    try:
        if not re.fullmatch(r"\d{4}-\d{2}-\d{2}", text.strip()):
            raise ValueError
        return datetime.strptime(text.strip(), "%Y-%m-%d").date()
    except ValueError:
        raise Unread(line, f"“{text.strip()}” is not a day, as 2026-03-02") from None


def date_or_moment(text: str, line: int) -> str:
    """A task's start or date asked: a day, or a day and a time, as Sioul writes them ("2026-03-02T09:00")."""
    text = text.strip()
    if " " in text:
        return moment_of(text, line).strftime("%Y-%m-%dT%H:%M")
    return day_of(text, line).isoformat()


def length_of(text: str, line: int) -> int:
    """Minutes: "20", "20 min", "1 h", "1 h 30 min", "90 minutes"."""
    words = text.replace("minutes", "min").replace("minute", "min").replace("hours", "h").replace("hour", "h").split()
    minutes, number = 0, None
    for word in words:
        if word.isdigit() and number is None:
            number = int(word)
        elif word in ("min", "h") and number is not None:
            minutes += number * (60 if word == "h" else 1)
            number = None
        else:
            raise Unread(line, f"“{text}” is not a length, as 20 min or 1 h 30 min")
    if number is not None:
        minutes += number
    if not words:
        raise Unread(line, "a length is needed, as 20 min")
    return minutes


def repeat_of(text: str, line: int) -> tuple:
    text = text.strip()
    if text in ("daily", "weekly", "monthly", "yearly"):
        return text, 1
    if text == "when wanted":
        return text, 0
    m = re.fullmatch(r"every (\d+) (\w+)", text)
    if m and m.group(2) in UNITS and int(m.group(1)) > 0:
        return {"day": "daily", "week": "weekly", "month": "monthly", "year": "yearly"}[UNITS[m.group(2)]], int(m.group(1))
    raise Unread(line, f"“{text}” is not a repeat: daily, weekly, monthly, yearly, when wanted, or every 2 days (weeks, months, years)")


def wait_of(text: str, line: int) -> Wait:
    """`NAME` or `NAME, 2 days after` (minutes, hours, days, weeks, months)."""
    name, _, delay = text.partition(",")
    name = name.strip()
    if not NAME.match(name):
        raise Unread(line, f"“{name}” is not a task's name")
    delay = delay.strip()
    if not delay:
        return Wait(name)
    m = re.fullmatch(r"(\d+) (\w+) after", delay)
    unit = m and {"min": "min", "minute": "min", "minutes": "min", "hour": "hour", "hours": "hour", **UNITS}.get(m.group(2))
    if not m or not unit:
        raise Unread(line, f"“{delay}” is not a delay, as 2 days after (minutes, hours, days, weeks, months)")
    number = int(m.group(1))
    if unit == "min":
        return Wait(name, (number, "minute"))
    if unit == "hour":
        return Wait(name, (number * 60, "minute"))
    if unit == "year":
        return Wait(name, (number * 12, "month"))
    return Wait(name, (number, unit))


def split_key(text: str, line: int) -> tuple:
    key, colon, value = text.partition(":")
    if not colon:
        raise Unread(line, f"“{text}” says no “key: value”")
    return key.strip().lower(), value.strip()


def read(path: Path) -> Scenario:
    """The scenario `path` holds; `Unread` at its first line that does not read."""
    s = Scenario(path)
    task = None
    moment = None
    phase = "header"
    clock = None
    for number, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), start=1):
        line = raw.rstrip()
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        indented = line[0] in " \t"
        if indented:
            if phase == "task" and task is not None:
                task_line(s, task, stripped, number)
            elif phase == "moments" and moment is not None:
                subject, words = split_key(stripped, number)
                check_line(s, subject, words, number)
                moment.checks.append(Check(number, subject, words))
            else:
                raise Unread(number, "an indented line belongs under a task or a moment")
            continue
        if stripped.startswith("task "):
            if phase == "moments":
                raise Unread(number, "tasks come before the first moment")
            if s.start is None or not s.title:
                raise Unread(number, "the header needs “scenario:” and “start:” before the tasks")
            name, colon, title = stripped[5:].partition(":")
            name = name.strip()
            if not colon or not NAME.match(name) or not title.strip():
                raise Unread(number, "a task reads “task NAME: TITLE”, NAME of letters, digits, - and _")
            if name in s.tasks:
                raise Unread(number, f"the task “{name}” is there twice")
            task = TaskSpec(name, title.strip(), number)
            s.tasks[name] = task
            phase = "task"
            continue
        if stripped[0].isdigit() or stripped.startswith("next day"):
            if s.start is None or not s.title:
                raise Unread(number, "the header needs “scenario:” and “start:” before the first moment")
            if phase != "moments":
                for t in s.tasks.values():
                    for w in t.waits:
                        if w.name not in s.tasks:
                            raise Unread(t.line, f"“{t.name}” waits for “{w.name}”, which is no task here")
                    if t.parent and t.parent not in s.tasks:
                        raise Unread(t.line, f"“{t.name}” is a step of “{t.parent}”, which is no task here")
                clock = s.start
            phase = "moments"
            clock, act = moment_line(stripped, clock, number)
            moment = Moment(number, clock, *act)
            if moment.name and moment.name not in s.tasks:
                raise Unread(number, f"“{moment.name}” is no task here")
            if moment.act == "ticked" and moment.item not in s.tasks[moment.name].checklist:
                raise Unread(number, f"“{moment.item}” is not in the checklist of “{moment.name}”")
            s.moments.append(moment)
            continue
        if phase != "header":
            raise Unread(number, f"“{stripped}” is neither a task, nor a moment (a day and a time, or “next day”)")
        key, value = split_key(stripped, number)
        if key == "scenario":
            s.title = value
        elif key == "bug":
            if not re.fullmatch(r"\d+[a-z]*", value):
                raise Unread(number, "a bug is named by its TODO entry, as 15m")
            s.bug = value
        elif key == "zone":
            s.zone = value
        elif key == "room":
            if not value.isdigit():
                raise Unread(number, "room is minutes, as 480")
            s.room = int(value)
        elif key == "mcp":
            if value not in ("yes", "no"):
                raise Unread(number, "mcp is yes or no")
            s.mcp = value == "yes"
        elif key == "start":
            s.start = moment_of(value, number)
        else:
            raise Unread(number, f"“{key}” is not a word of the header ({', '.join(HEADER_KEYS)})")
    if not s.title or s.start is None:
        raise Unread(1, "the header needs “scenario:” and “start:”")
    if not s.moments:
        raise Unread(1, "a scenario needs at least one moment")
    return s


def task_line(s: Scenario, task: TaskSpec, text: str, number: int):
    if text.lower() == "not negotiable":
        task.not_negotiable = True
        return
    key, value = split_key(text, number)
    if key == "repeat":
        task.repeat, task.every = repeat_of(value, number)
    elif key == "until":
        task.until = day_of(value, number)
    elif key == "start":
        task.start = date_or_moment(value, number)
    elif key == "due":
        task.due = date_or_moment(value, number)
    elif key == "length":
        task.minutes = length_of(value, number)
    elif key == "waits for":
        task.waits.append(wait_of(value, number))
    elif key == "step of":
        if not NAME.match(value):
            raise Unread(number, f"“{value}” is not a task's name")
        task.parent = value
    elif key == "done":
        task.done = moment_of(value, number)
    elif key == "tags":
        task.tags = [t.strip() for t in value.split(",") if t.strip()]
    elif key == "project":
        task.project = value
    elif key == "checklist":
        task.checklist = [i.strip() for i in value.split(",") if i.strip()]
    else:
        raise Unread(number, f"“{key}” is not a word of a task ({', '.join(TASK_KEYS)}, not negotiable)")


def moment_line(text: str, clock: datetime, number: int) -> tuple:
    """The moment a line says, and its act: (kind, name, minutes)."""
    rest = text
    m = re.match(r"^(\d{4}-\d{2}-\d{2} \d{2}:\d{2})\b\s*(.*)$", text)
    if m:
        at, rest = moment_of(m.group(1), number), m.group(2)
    elif (m := re.match(r"^(\d{2}:\d{2})\b\s*(.*)$", text)):
        hour, minute = (int(x) for x in m.group(1).split(":"))
        if hour > 23 or minute > 59:
            raise Unread(number, f"“{m.group(1)}” is not a time")
        at, rest = clock.replace(hour=hour, minute=minute), m.group(2)
    elif text.startswith("next day"):
        rest = text[len("next day"):].strip()
        at = clock + timedelta(days=1)
        if (m := re.match(r"^(\d{2}):(\d{2})\b\s*(.*)$", rest)):
            hour, minute = int(m.group(1)), int(m.group(2))
            if hour > 23 or minute > 59:
                raise Unread(number, "not a time")
            at, rest = at.replace(hour=hour, minute=minute), m.group(3)
    else:
        raise Unread(number, "a moment starts with a day and a time, a time, or “next day”")
    if at < clock:
        raise Unread(number, "the clock goes back: moments come in their order")
    return at, act_of(rest.strip(), number)


def act_of(text: str, number: int) -> tuple:
    if not text:
        return ("", "", 0)
    if text == "undo":
        return ("undo", "", 0)
    m = re.fullmatch(r"noted (.+) on ([A-Za-z0-9_-]+)", text)
    if m:
        return ("noted", m.group(2), length_of(m.group(1), number))
    m = re.fullmatch(r"ticked (.+) on ([A-Za-z0-9_-]+)", text)
    if m:
        return ("ticked", m.group(2), 0, m.group(1).strip())
    for act in ACTS:
        if text.startswith(act + " "):
            name = text[len(act) + 1:].strip()
            if not NAME.match(name):
                raise Unread(number, f"“{name}” is not a task's name")
            return (act, name, 0)
    raise Unread(number, f"“{text}” is not an act: {', '.join(a + ' NAME' for a in ACTS)}, noted 20 min on NAME, ticked ITEM on NAME, undo")


def check_line(s: Scenario, subject: str, words: str, number: int):
    """Refuses a check the tests would not know."""
    if subject.startswith("project "):
        if words in ("waits", "free") or re.fullmatch(r"waits for [A-Za-z0-9_-]+", words):
            other = words[len("waits for "):] if words.startswith("waits for ") else ""
            if other and other not in s.tasks:
                raise Unread(number, f"“{other}” is no task here")
            return
        raise Unread(number, "a project's check is: waits, free, or waits for NAME")
    if subject not in s.tasks:
        raise Unread(number, f"“{subject}” is no task here")
    fixed = ("free", "waiting", "laid today", "laid tomorrow", "not laid today", "optional", "not optional", "to do", "started", "done",
             "given up", "no date", "shown as done", "not shown as done", "offered", "not offered", "raised nothing", "reminded", "not reminded",
             "not negotiable today", "negotiable today")
    if words in fixed:
        return
    if words.startswith("waiting for "):
        for other in words[len("waiting for "):].split(" and "):
            if other.strip() not in s.tasks:
                raise Unread(number, f"“{other.strip()}” is no task here")
        return
    for prefix in ("waiting until ", "laid on ", "reminded on "):
        if words.startswith(prefix):
            day_of(words[len(prefix):], number)
            return
    for prefix in ("due ", "starts "):
        if words.startswith(prefix):
            date_or_moment(words[len(prefix):], number)
            return
    for prefix in ("spent ", "left "):
        if words.startswith(prefix):
            length_of(words[len(prefix):], number)
            return
    for prefix in ("not ticked ", "ticked "):
        if words.startswith(prefix):
            if words[len(prefix):] not in s.tasks[subject].checklist:
                raise Unread(number, f"“{words[len(prefix):]}” is not in the checklist of “{subject}”")
            return
    for prefix in ("raised ", "not raised "):
        if words.startswith(prefix) and (words[len(prefix):] in EVENTS or re.fullmatch(r"[a-z]+(-[a-z]+)+", words[len(prefix):])):
            return
    raise Unread(number, f"“{words}” is not a check (docs/building.md lists them)")


def every(paths=None) -> list:
    """Every scenario file: those given, else tests/life/*.life."""
    return [Path(p) for p in paths] if paths else sorted(FOLDER.glob("*.life"))


def main():
    if len(sys.argv) < 2 or sys.argv[1] not in ("check", "list"):
        sys.exit("usage: python3 tools/demo/life.py check [FILE…] | list")
    files = every(sys.argv[2:])
    if not files:
        sys.exit(f"no scenario in {FOLDER}")
    failed = 0
    for path in files:
        try:
            s = read(path)
        except Unread as e:
            failed += 1
            print(f"{path}: {e}")
            continue
        except OSError as e:
            failed += 1
            print(f"{path}: {e}")
            continue
        if sys.argv[1] == "list":
            mark = f"  [bug {s.bug}: fails until it is fixed]" if s.bug else ""
            mcp = "" if s.mcp else "  [not through MCP]"
            print(f"{path.name}: {s.title}{mark}{mcp}")
        else:
            checks = sum(len(m.checks) for m in s.moments)
            print(f"{path.name}: reads: {len(s.tasks)} tasks, {len(s.moments)} moments, {checks} checks")
    if failed:
        sys.exit(f"{failed} of {len(files)} scenarios do not read")


if __name__ == "__main__":
    main()
