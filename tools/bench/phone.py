#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre

"""Sioul's speed and memory on a phone, through adb, on a test install
only, never on a person's own profile (docs/benchmarks.md, "Phones").

    tools/bench/phone.py OUT --test-profile [--package ID] [--serial S] [--starts N]
                         [--views LIST] [--view-wait S] [--watch-minutes M] [--every S]
                         [--stay-awake] [--dry-run]
    tools/bench/phone.py --self-test

A first version: its readings are checked on invented phone outputs
(--self-test), not yet on a phone; docs/benchmarks.md says what it lacks.

The package measured is com.aurelienpierre.sioul unless --package names a
test build under its own id (com.aurelienpierre.sioul.<something>, beside
a person's Sioul). The shipped id is refused unless --test-profile says
that the profile on that phone is a test one (invented data, no one's own):
the benchmark opens every view of it and reads its log. Nothing else on
the phone is read: before every tap, key and look at the screen's
structure (`uiautomator dump`), the app in front is checked to be the
package measured, and the benchmark stops at once when it is not; its own
lines are the only ones of the phone's log kept (its tags `sioul` and
`qml`, from its own processes); the screen's structure is read into memory
and deleted from the phone at once, never kept.

What it does, each step said as it begins:
1. Checks adb, the phone (one, allowed, unlocked, its screen on), the
   package, its launcher activity.
2. Starts the window --starts times cold (`am force-stop`, then `am start
   -W`: Android's TotalTime and LaunchState, and the window's own line
   « the first frame drawn N ms after the start ») and warm (home, then
   `am start -W` again).
3. Opens each view of --views twice, from a cold start: by its name on the
   screen (`uiautomator dump`, the names Sioul's own words give it,
   `crates/sioul-core/locales/`), else, when the window gives the tools no
   name (Qt's accessibility is kept for screen readers: StartChoices.java),
   by the keys Ctrl+1 to Ctrl+0 (`input keycombination`, Android 13 and
   later), which reach the first ten places of the menu only; never by a
   fixed place on the screen. After each opening, `dumpsys meminfo` of the
   window's process (PSS, swap, the native heap allocated and its size,
   the Java heap, graphics, RSS) and the page's making time
   (`sioul-perf: … made in … ms`).
4. Leaves the window on the Porch --watch-minutes minutes (5), reading
   `dumpsys meminfo` every --every seconds (30) and the CPU from
   /proc/<pid>/stat every ten, to tell growth from a plateau.
5. Sums the network each background step said (`sioul-perf: step net:`),
   and writes the results (the same folder as tools/bench/computer.py's).

--stay-awake keeps the screen on while the phone is plugged in, for the
run (`svc power stayon usb`), and gives the setting back at the end; else
keep the screen on by hand. --dry-run checks the phone and says what would
run, and taps, starts and stops nothing.
"""

import argparse
import os
import pathlib
import re
import shutil
import statistics
import subprocess
import sys
import threading
import time
import xml.etree.ElementTree as ET

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import results as R  # noqa: E402

TOOL = "phone.py"
REPO = pathlib.Path(__file__).resolve().parents[2]
SHIPPED = "com.aurelienpierre.sioul"
QT_ACTIVITY = "org.qtproject.qt.android.bindings.QtActivity"
DUMP = "/data/local/tmp/sioul-bench-ui.xml"

# Each view: its page's number (main.qml), the key of its name in Sioul's words, its page's file.
VIEWS = {
    "porch": (0, "ui-porch", "PorchPage.qml"), "tasks": (1, "ui-tasks", "TasksPage.qml"), "mail": (2, "ui-mail", "MailPage.qml"),
    "sites": (3, "ui-sites", "android/SitesPage.qml"), "agenda": (4, "ui-agenda", "AgendaPage.qml"), "contacts": (5, "ui-contacts", "ContactsPage.qml"),
    "notes": (6, "ui-notes", "NotesPage.qml"), "projects": (7, "ui-projects", "ProjectsPage.qml"), "time": (8, "ui-time", "TimePage.qml"),
    "budgets": (9, "ui-budgets", "BudgetsPage.qml"), "health": (10, "ui-health", "HealthPage.qml"), "accounts": (11, "ui-accounts", "AccountsPage.qml"),
    "settings": (12, "ui-parameters", "ParametersPage.qml"), "papers": (13, "ui-papers", "PapersPage.qml"), "texts": (14, "texts-page-title", "TextsPage.qml"),
    "letters": (15, "ui-letters", "LettersPage.qml"), "supplies": (17, "ui-supplies", "SuppliesPage.qml"), "rules": (19, "ui-rules", "RulesPage.qml"),
}
# The menu's order on a phone (PlaceOrder.qml's `all`, Bookmarks left out): Ctrl+1 to Ctrl+0 reach its first ten.
PHONE_ORDER = ["porch", "health", "projects", "mail", "texts", "agenda", "tasks", "contacts", "notes", "papers", "sites", "letters", "time", "budgets", "supplies"]
# By default every view but Texts (a phone's texts may be real ones) and Sites (pages from the network).
DEFAULT_VIEWS = "porch,tasks,mail,agenda,contacts,notes,projects,health,papers,budgets,time,letters,supplies,settings"


class Adb:
    """adb, for one phone; every call with a time limit."""

    def __init__(self, serial: str | None = None):
        self.program = os.environ.get("ADB") or shutil.which("adb")
        self.serial = serial

    def run(self, args: list[str], timeout: float = 60) -> subprocess.CompletedProcess:
        command = [self.program] + (["-s", self.serial] if self.serial else []) + args
        try:
            return subprocess.run(command, capture_output=True, text=True, timeout=timeout, errors="replace")
        except subprocess.TimeoutExpired:
            raise R.Refused(f"adb did not answer within {timeout:.0f} s ({' '.join(args[:3])}…): unplug and plug the phone again, or run `adb kill-server`.")

    def shell(self, command: str, timeout: float = 60) -> str:
        return self.run(["shell", "-T", command], timeout).stdout


# --- Checks -------------------------------------------------------------------

def choose_phone(adb: Adb) -> str:
    """The one phone to use, refused with words when there is none, more
    than one, or one that has not allowed this computer."""
    if not adb.program:
        raise R.Refused("no adb: install Android's platform tools (Fedora: android-tools; Debian: adb; or the SDK's platform-tools), or name it with ADB=path.")
    listed = adb.run(["devices"], 30).stdout.splitlines()[1:]
    phones = [line.split() for line in listed if line.strip() and not line.startswith("*")]
    wanted = adb.serial or os.environ.get("ANDROID_SERIAL")
    if wanted:
        phones = [p for p in phones if p[0] == wanted]
        if not phones:
            raise R.Refused(f"no phone {wanted} among those adb sees: check its cable or its wireless debugging, and `adb devices`.")
    if not phones:
        raise R.Refused("no phone: plug it in, turn on USB debugging (Settings ▸ System ▸ Developer options), and allow this computer when the phone asks.")
    if len(phones) > 1:
        raise R.Refused("several phones: name one with --serial (or ANDROID_SERIAL), among " + ", ".join(p[0] for p in phones) + ".")
    serial, state = phones[0][0], phones[0][1] if len(phones[0]) > 1 else "?"
    if state == "unauthorized":
        raise R.Refused(f"the phone {serial} has not allowed this computer yet: unlock it and accept « Allow USB debugging ».")
    if state != "device":
        raise R.Refused(f"the phone {serial} is « {state} »: wait for it to start, or plug it in again.")
    return serial


def check_package(adb: Adb, package: str, test_profile: bool) -> None:
    if package != SHIPPED and not package.startswith(SHIPPED + "."):
        raise R.Refused(f"--package {package} is not Sioul's: the benchmark drives Sioul alone ({SHIPPED}, or a test build {SHIPPED}.<name>).")
    if package == SHIPPED and not test_profile:
        raise R.Refused(f"{SHIPPED} is Sioul as people install it: its profile may be a person's own, and the benchmark opens every view of it. "
                        "Run it on a test install (a phone that holds no one's own data, or a test build under its own id, --package) "
                        "and say so with --test-profile.")
    listed = adb.shell(f"pm list packages {package}")
    if f"package:{package}" not in listed.split():
        raise R.Refused(f"{package} is not installed on this phone: install the test build first (docs/android.md, \"Building it\").")


def screen_state(adb: Adb) -> tuple[bool, bool]:
    """Whether the screen is on, and whether the lock screen shows."""
    power = adb.shell("dumpsys power")
    awake = "mWakefulness=Awake" in power or "getWakefulnessLocked()=Awake" in power
    window = adb.shell("dumpsys window")
    locked = bool(re.search(r"(mDreamingLockscreen=true|mShowingLockscreen=true|isKeyguardShowing=true|KeyguardServiceDelegate[\s\S]{0,200}?showing=true)", window))
    return awake, locked


def check_screen(adb: Adb) -> None:
    awake, locked = screen_state(adb)
    if not awake:
        raise R.Refused("the phone's screen is off: wake it and unlock it, then run again (--stay-awake keeps it on while plugged in).")
    if locked:
        raise R.Refused("the phone is locked: unlock it, then run again. The benchmark never types a code.")


def in_front(adb: Adb) -> str:
    """The app whose window is in front ("package/activity"), "" when none is said."""
    said = adb.shell("dumpsys activity activities")
    m = re.search(r"(?:topResumedActivity|mResumedActivity|ResumedActivity)[:=]\s*ActivityRecord\{\S+ \S+ (\S+?)/(\S+?)[\s}]", said)
    return f"{m.group(1)}/{m.group(2)}" if m else ""


def ensure_front(adb: Adb, package: str, what: str) -> None:
    """Stops at once when the app in front is not the package measured:
    nothing of another app is ever looked at or touched."""
    front = in_front(adb)
    if not front.startswith(package + "/"):
        raise R.Refused(f"before {what}, the app in front was not {package} ({front.split('/')[0] or 'none said'}): stopped, nothing more done. "
                        "Leave the phone alone while the benchmark runs.")
    awake, locked = screen_state(adb)
    if not awake or locked:
        raise R.Refused(f"before {what}, the phone's screen went off or locked: stopped. Keep it on (--stay-awake) and run again.")


def launcher_activity(adb: Adb, package: str) -> str:
    said = adb.shell(f"cmd package resolve-activity --brief -c android.intent.category.LAUNCHER {package}").split()
    return said[-1] if said and said[-1].startswith(package + "/") else f"{package}/{QT_ACTIVITY}"


# --- What the phone says ------------------------------------------------------

def parse_start(text: str) -> dict:
    """`am start -W`'s answer: TotalTime, WaitTime, LaunchState."""
    out = {}
    for key in ("TotalTime", "WaitTime", "ThisTime"):
        m = re.search(rf"^{key}: (\d+)", text, re.M)
        if m:
            out[key] = int(m.group(1))
    m = re.search(r"^LaunchState: (\w+)", text, re.M)
    if m:
        out["LaunchState"] = m.group(1)
    if "Error" in text or "Status: ok" not in text and "TotalTime" not in out:
        out["error"] = text.strip().splitlines()[-1] if text.strip() else "no answer"
    return out


def parse_meminfo(text: str) -> dict:
    """`dumpsys meminfo <pid>`: each row of its table by its columns' names
    (Pss Total, Private Dirty, Private Clean, SwapPss Dirty, Rss Total, Heap
    Size, Heap Alloc, Heap Free; older Androids have fewer), and its App
    Summary; in kB. Reads every version since Android 9."""
    lines = text.splitlines()
    out = {"rows": {}, "summary": {}}
    head = next((i for i, line in enumerate(lines) if re.match(r"^\s+Pss\s+Private", line)), None)
    if head is not None:
        first, second = lines[head].split(), lines[head + 1].split()
        columns = [f"{a} {b}" for a, b in zip(first, second)]
        for line in lines[head + 3:]:
            if not line.strip() or line.strip().startswith("App Summary"):
                break
            m = re.match(r"^\s*(.*?[A-Za-z)])\s+(\d[\d\s]*)$", line)
            if not m:
                continue
            numbers = [int(x) for x in m.group(2).split()]
            out["rows"][m.group(1).strip()] = dict(zip(columns, numbers))
    for name in ("Java Heap", "Native Heap", "Code", "Stack", "Graphics", "Private Other", "System"):
        m = re.search(rf"^\s*{name}:\s+(\d+)(?:\s+(\d+))?", text, re.M)
        if m:
            out["summary"][name] = int(m.group(1))
    for name, pattern in (("TOTAL PSS", r"TOTAL PSS:\s+(\d+)"), ("TOTAL RSS", r"TOTAL RSS:\s+(\d+)"), ("TOTAL SWAP PSS", r"TOTAL SWAP PSS:\s+(\d+)"), ("TOTAL", r"^\s*TOTAL:\s+(\d+)")):
        m = re.search(pattern, text, re.M)
        if m:
            out["summary"][name] = int(m.group(1))
    return out


def memory_figures(meminfo: dict) -> dict:
    """The figures the summary shows, in MB."""
    rows, summary = meminfo["rows"], meminfo["summary"]
    native, dalvik, total = rows.get("Native Heap", {}), rows.get("Dalvik Heap", {}), rows.get("TOTAL", {})
    mb = lambda kb: None if kb is None else round(kb / 1024, 2)
    return {"pss_mb": mb(summary.get("TOTAL PSS", summary.get("TOTAL", total.get("Pss Total")))), "rss_mb": mb(summary.get("TOTAL RSS", total.get("Rss Total"))),
            "swap_mb": mb(summary.get("TOTAL SWAP PSS", total.get("SwapPss Dirty", total.get("Swap Dirty")))),
            "native_alloc_mb": mb(native.get("Heap Alloc")), "native_size_mb": mb(native.get("Heap Size")), "native_pss_mb": mb(native.get("Pss Total")),
            "java_heap_mb": mb(summary.get("Java Heap", dalvik.get("Pss Total"))), "graphics_mb": mb(summary.get("Graphics"))}


LOGCAT = re.compile(r"^\s*(\d+\.\d+)\s+(\d+)\s+(\d+)\s+([VDIWEF])\s+(\S+?)\s*: (.*)$")


def parse_logcat(line: str) -> tuple | None:
    """One line of `logcat -v epoch`: its time, pid, tag and message."""
    m = LOGCAT.match(line)
    return (float(m.group(1)), int(m.group(2)), m.group(5), m.group(6)) if m else None


def view_names(language_files: dict[str, str]) -> dict[str, set[str]]:
    """Each view's names as Sioul says them, in every language it has: its
    places' accessible names (RailButton.qml's `Accessible.name`)."""
    keys = {key for _, key, _ in VIEWS.values()} | {"ui-menu"}
    names: dict[str, set[str]] = {key: set() for key in keys}
    for text in language_files.values():
        for line in text.splitlines():
            m = re.match(r"^([a-z0-9-]+) = (.+)$", line)
            if m and m.group(1) in keys:
                names[m.group(1)].add(m.group(2).strip())
    return names


def nodes(xml_text: str, package: str) -> list[dict]:
    """The package's nodes in a `uiautomator dump`: each one's name (its
    content description, else its text) and its bounds' centre."""
    out = []
    # The dump alone, without what uiautomator says around it (« UI hierchary dumped to: … »).
    begin, end = xml_text.find("<"), xml_text.rfind("</hierarchy>")
    if begin < 0 or end < 0:
        return out
    try:
        root = ET.fromstring(xml_text[begin:end + len("</hierarchy>")])
    except ET.ParseError:
        return out
    for node in root.iter("node"):
        if node.get("package") != package:
            continue
        name = (node.get("content-desc") or node.get("text") or "").strip()
        m = re.match(r"\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\]", node.get("bounds", ""))
        if name and m:
            x1, y1, x2, y2 = (int(v) for v in m.groups())
            if x2 > x1 and y2 > y1:
                out.append({"name": name, "x": (x1 + x2) // 2, "y": (y1 + y2) // 2})
    return out


def slope(points: list[tuple[float, float]]) -> float | None:
    """The least-squares slope of (minutes, MB): MB a minute."""
    if len(points) < 3:
        return None
    xs, ys = [p[0] for p in points], [p[1] for p in points]
    mx, my = statistics.mean(xs), statistics.mean(ys)
    den = sum((x - mx) ** 2 for x in xs)
    return None if den == 0 else round(sum((x - mx) * (y - my) for x, y in points) / den, 3)


# --- The run ------------------------------------------------------------------

class Phone:
    """The phone, the package measured, and Sioul's lines of its log as they come."""

    def __init__(self, adb: Adb, package: str, activity: str):
        self.adb, self.package, self.activity = adb, package, activity
        self.lines: list[tuple] = []
        self.pids: set[int] = set()
        self.started = time.time()
        self.reader = None
        self.mode = "names"
        self.names = view_names({lang: (REPO / "crates" / "sioul-core" / "locales" / lang / "sioul.ftl").read_text(encoding="utf-8") for lang in ("en", "fr")})
        self.sdk = int((adb.shell("getprop ro.build.version.sdk").strip() or "0"))
        hz = adb.shell("getconf CLK_TCK").strip()
        self.hz = int(hz) if hz.isdigit() else 100

    def listen(self) -> None:
        """Sioul's tags from the phone's log, from now on (`-T` the phone's own clock)."""
        since = self.adb.shell("date +%s").strip() or str(int(time.time()))
        command = [self.adb.program] + (["-s", self.adb.serial] if self.adb.serial else []) + ["logcat", "-v", "epoch", "-T", f"{since}.000", "-s", "sioul:V", "qml:V"]
        self.reader = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, errors="replace")
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self) -> None:
        for raw in self.reader.stdout:
            parsed = parse_logcat(raw)
            if parsed:
                self.lines.append(parsed)

    def stop(self) -> None:
        if self.reader:
            self.reader.terminate()
            try:
                self.reader.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.reader.kill()

    def window_pid(self) -> int | None:
        said = self.adb.shell(f"pidof {self.package}").split()
        pid = int(said[0]) if said and said[0].isdigit() else None
        if pid:
            self.pids.add(pid)
        steps = self.adb.shell(f"pidof {self.package}:steps").split()
        if steps and steps[0].isdigit():
            self.pids.add(int(steps[0]))
        return pid

    def kept_lines(self) -> list[tuple]:
        """Sioul's own lines: its tag `sioul`, and `qml` from its own processes alone."""
        return [line for line in self.lines if line[2] == "sioul" or line[1] in self.pids]

    def meminfo(self, pid: int) -> dict:
        return parse_meminfo(self.adb.shell(f"dumpsys meminfo {pid}", 90))

    def cpu_ticks(self, pid: int) -> int | None:
        s = self.adb.shell(f"cat /proc/{pid}/stat")
        try:
            fields = s[s.rindex(")") + 2:].split()
            return int(fields[11]) + int(fields[12])
        except (ValueError, IndexError):
            return None

    def start(self, cold: bool) -> dict:
        if cold:
            self.adb.shell(f"am force-stop {self.package}")
            time.sleep(2)
        else:
            self.adb.shell("input keyevent KEYCODE_HOME")
            time.sleep(3)
        began = len(self.lines)
        said = parse_start(self.adb.shell(f"am start -W -n {self.activity}", 120))
        pid = None
        for _ in range(60):
            pid = self.window_pid()
            if pid:
                break
            time.sleep(0.5)
        said["pid"] = pid
        if cold:
            for _ in range(60):
                frame = next((R.parse_line(text) for _, p, _, text in self.lines[began:] if "first frame drawn" in text and p == pid), None)
                if frame:
                    said["first_frame"] = frame["ms"]
                    break
                time.sleep(0.5)
        return said

    def go(self, view: str, result: R.Results) -> bool:
        """The view opened as a person opens it: by its name on the screen,
        else by its key; False when neither reaches it."""
        names = self.names[VIEWS[view][1]]
        if self.mode == "names":
            ensure_front(self.adb, self.package, f"looking at the screen for « {view} »")
            found = self.screen()
            if not found:
                self.mode = "keys"
                result.note("The window gave uiautomator no name (Qt's accessibility is kept for screen readers, StartChoices.java): "
                            "the views were opened by the keys Ctrl+1 to Ctrl+0, which reach the first ten places of the menu only.")
            else:
                target = next((n for n in found if n["name"] in names), None)
                if target is None:
                    menu = next((n for n in found if n["name"] in self.names["ui-menu"]), None)
                    if menu is None:
                        return False
                    ensure_front(self.adb, self.package, "opening the menu")
                    self.adb.shell(f"input tap {menu['x']} {menu['y']}")
                    time.sleep(1.5)
                    ensure_front(self.adb, self.package, f"looking at the menu for « {view} »")
                    target = next((n for n in self.screen() if n["name"] in names), None)
                    if target is None:
                        return False
                ensure_front(self.adb, self.package, f"opening « {view} »")
                self.adb.shell(f"input tap {target['x']} {target['y']}")
                return True
        index = PHONE_ORDER.index(view) if view in PHONE_ORDER else 99
        if index >= 10 or self.sdk < 33:
            return False
        ensure_front(self.adb, self.package, f"the key of « {view} »")
        self.adb.shell(f"input keycombination KEYCODE_CTRL_LEFT KEYCODE_{(index + 1) % 10}")
        return True

    def screen(self) -> list[dict]:
        """The package's named nodes on the screen now: read, then deleted from the phone at once."""
        self.adb.shell(f"uiautomator dump {DUMP}", 60)
        text = self.adb.shell(f"cat {DUMP}; rm -f {DUMP}", 60)
        return nodes(text, self.package)


def run(out: pathlib.Path, args, adb: Adb, r: R.Results) -> dict:
    activity = launcher_activity(adb, args.package)
    phone = Phone(adb, args.package, activity)
    found = {"starts": [], "views": [], "watch": [], "cpu": []}
    stay = None
    if args.stay_awake:
        stay = adb.shell("settings get global stay_on_while_plugged_in").strip()
        adb.shell("svc power stayon usb")
    phone.listen()
    try:
        for i in range(args.starts):
            for cold in (True, False):
                R.say(TOOL, f"start {i + 1}, {'cold' if cold else 'warm'}")
                said = phone.start(cold)
                said["cold"] = cold
                found["starts"].append(said)
        R.say(TOOL, "a cold start for the views, then half a minute for its own work")
        phone.start(True)
        time.sleep(30)
        pid = phone.window_pid()
        if pid is None:
            raise R.Refused(f"{args.package}'s window was not running half a minute after its start: it may have stopped. `adb logcat -b crash -d` says whether it crashed.")
        views = [v.strip() for v in args.views.split(",") if v.strip()]
        for second in (False, True):
            for view in views:
                began = len(phone.lines)
                R.say(TOOL, f"{view}, {'again' if second else 'first opening'}")
                if not phone.go(view, r):
                    if not second:
                        r.note(f"« {view} » could not be reached ({'not among the first ten places' if phone.mode == 'keys' else 'its name was not on the screen'}): left out.")
                    continue
                time.sleep(args.view_wait)
                made = next((R.parse_line(text)["ms"] for _, p, _, text in phone.lines[began:] if f" {VIEWS[view][2]} made in " in text and p == pid), None)
                memory = memory_figures(phone.meminfo(pid))
                found["views"].append({"view": view, "again": second, "made_ms": made, **memory})
                r.samples.append({"run": "views", "t": round(time.time() - phone.started, 1), "moment": f"{view}{' again' if second else ''}", **memory})
        phone.go("porch", r)
        R.say(TOOL, f"left alone on the Porch {args.watch_minutes} minutes")
        began_at = time.time()
        next_memory = began_at
        while time.time() - began_at < args.watch_minutes * 60:
            now = time.time()
            ticks = phone.cpu_ticks(pid)
            if ticks is not None:
                found["cpu"].append((now - began_at, ticks))
            if now >= next_memory:
                memory = memory_figures(phone.meminfo(pid))
                awake, locked = screen_state(adb)
                found["watch"].append({"minutes": round((now - began_at) / 60, 2), "screen_on": awake and not locked, **memory})
                r.samples.append({"run": "watch", "t": round(now - phone.started, 1), "moment": "on the Porch" if awake and not locked else "screen off", **memory})
                next_memory = now + args.every
            time.sleep(10)
        if any(not w["screen_on"] for w in found["watch"]):
            r.note("The screen went off or locked during the watch on the Porch: part of it was measured in the background (--stay-awake keeps it on).")
    finally:
        phone.stop()
        if stay is not None:
            adb.shell(f"settings put global stay_on_while_plugged_in {stay if stay.isdigit() else 0}")
        kept = phone.kept_lines()
        (out / "logs" / "logcat-sioul.txt").write_text("".join(f"{t:.3f} {p} {tag}: {text}\n" for t, p, tag, text in kept), encoding="utf-8")
        for t, p, tag, text in kept:
            parsed = R.parse_line(text)
            if parsed:
                parsed.update(run="phone", t=round(t - phone.started, 3), pid=p)
                r.lines.append(parsed)
    found["hz"] = phone.hz
    found["mode"] = phone.mode
    return found


def metrics(r: R.Results, found: dict) -> None:
    cold = [s for s in found["starts"] if s.get("cold")]
    warm = [s for s in found["starts"] if not s.get("cold")]
    r.median_metric("start.cold.total_ms", [s.get("TotalTime") for s in cold], "ms", "A cold start, Android's TotalTime (am start -W)")
    r.median_metric("start.cold.first_frame_ms", [s.get("first_frame") for s in cold], "ms", "A cold start, the window's first frame (its own line)")
    r.median_metric("start.warm.total_ms", [s.get("TotalTime") for s in warm], "ms", "A start from the background, Android's TotalTime")
    for entry in found["views"]:
        phase = "again" if entry["again"] else "first"
        view = entry["view"]
        if not entry["again"]:
            r.metric(f"view.{view}.made_ms", entry["made_ms"], "ms", f"{view}: its page made at its first opening")
        for key, words in (("pss_mb", "PSS"), ("native_alloc_mb", "native heap allocated"), ("java_heap_mb", "Java heap")):
            r.metric(f"view.{view}.{phase}_{key}", entry.get(key), "MB", f"{view}, {'opened again' if entry['again'] else 'first opening'}: {words} after")
    watch = found["watch"]
    if watch:
        last = watch[-1]
        for key, words in (("pss_mb", "PSS"), ("swap_mb", "swapped PSS"), ("native_alloc_mb", "native heap allocated"), ("native_size_mb", "native heap's size"),
                           ("java_heap_mb", "Java heap"), ("graphics_mb", "graphics"), ("rss_mb", "RSS")):
            r.metric(f"memory.watch_end.{key}", last.get(key), "MB", f"At the end of the watch on the Porch: {words}")
        for key, words in (("pss_mb", "PSS"), ("native_alloc_mb", "native heap allocated")):
            points = [(w["minutes"], w[key]) for w in watch if w.get(key) is not None]
            r.facts.setdefault("watch", {})[f"{key}_per_minute"] = slope(points)
            half = [p for p in points if p[0] >= points[-1][0] / 2] if points else []
            r.facts["watch"][f"{key}_per_minute_second_half"] = slope(half)
    cpu = found["cpu"]
    if len(cpu) >= 2 and cpu[-1][0] > cpu[0][0]:
        r.metric("rest.cpu_pct", (cpu[-1][1] - cpu[0][1]) / found["hz"] / (cpu[-1][0] - cpu[0][0]) * 100, "%", "CPU on the Porch at rest, % of one core")
    nets = [line for line in r.lines if line["kind"] == "step-net"]
    if nets:
        r.metric("net.steps", len(nets), "count", "Background steps that said their network")
        r.metric("net.received_bytes", sum((n.get("all") or [0, 0])[0] for n in nets), "bytes", "Received over those steps (Android's count)")
        r.metric("net.sent_bytes", sum((n.get("all") or [0, 0])[1] for n in nets), "bytes", "Sent over those steps")


def summary(r: R.Results, found: dict) -> str:
    f, m = r.facts, r.metrics
    value = lambda name: R.figure(m[name]["value"], m[name]["unit"]) if name in m else ""
    out = ["# Sioul's benchmark on a phone\n",
           f"- **Phone**: {f['phone'].get('model', '?')}, Android {f['phone'].get('release', '?')} (SDK {f['phone'].get('sdk', '?')}).",
           f"- **Package**: {f['package']['id']} {f['package'].get('version', '')}, its profile a test one ({'said by --test-profile' if f['package']['id'] == SHIPPED else 'a test build under its own id'}).",
           f"- **Views reached** by {'their names on the screen' if found.get('mode') == 'names' else 'the keys Ctrl+1 to Ctrl+0'}.", ""]
    out.append("## Starting\n")
    out.append(R.table(["", "Median"], [["A cold start, Android's TotalTime", value("start.cold.total_ms")], ["A cold start, the window's first frame", value("start.cold.first_frame_ms")],
                                        ["A start from the background, Android's TotalTime", value("start.warm.total_ms")]]))
    out.append("## Each view\n")
    rows = []
    for view in dict.fromkeys(e["view"] for e in found["views"]):
        rows.append([view, value(f"view.{view}.made_ms"), value(f"view.{view}.first_pss_mb"), value(f"view.{view}.first_native_alloc_mb"), value(f"view.{view}.again_pss_mb")])
    out.append(R.table(["View", "Page made", "PSS after", "Native heap after", "PSS, opened again"], rows))
    if found["watch"]:
        w = f.get("watch", {})
        out.append("## Left on the Porch\n")
        out.append(f"At the end: PSS {value('memory.watch_end.pss_mb')} ({value('memory.watch_end.swap_mb')} swapped), native heap {value('memory.watch_end.native_alloc_mb')} allocated "
                   f"of {value('memory.watch_end.native_size_mb')}, Java heap {value('memory.watch_end.java_heap_mb')}, graphics {value('memory.watch_end.graphics_mb')}; "
                   f"CPU {value('rest.cpu_pct')} of one core. PSS moved {w.get('pss_mb_per_minute')} MB a minute over the watch, {w.get('pss_mb_per_minute_second_half')} over its second half "
                   "(near zero: a plateau; above one: growth).\n")
    if "net.steps" in m:
        out.append(f"## Network\n\n{value('net.steps')} background steps said {value('net.received_bytes')} received and {value('net.sent_bytes')} sent.\n")
    if r.notes:
        out.append("## Notes\n")
        out += [f"- {note}" for note in r.notes]
        out.append("")
    return "\n".join(out)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0], formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("out", nargs="?", help="the result folder (new, empty, or one a benchmark made; never inside a git work tree)")
    parser.add_argument("--package", default=SHIPPED, help=f"the package measured (default {SHIPPED}, refused without --test-profile)")
    parser.add_argument("--test-profile", action="store_true", help="the profile on that phone is a test one: invented data, no one's own")
    parser.add_argument("--serial", help="the phone, when adb sees several (or ANDROID_SERIAL)")
    parser.add_argument("--starts", type=int, default=3, metavar="N", help="cold and warm starts, each N times (default 3)")
    parser.add_argument("--views", default=DEFAULT_VIEWS, help="the views opened, in order (default: every view but Texts and Sites)")
    parser.add_argument("--view-wait", type=float, default=4.0, metavar="S", help="seconds after each opening before its memory is read (default 4)")
    parser.add_argument("--watch-minutes", type=float, default=5.0, metavar="M", help="minutes left on the Porch at the end (default 5)")
    parser.add_argument("--every", type=float, default=30.0, metavar="S", help="seconds between two memory readings then (default 30)")
    parser.add_argument("--stay-awake", action="store_true", help="the screen kept on while plugged in, for the run, the setting given back after")
    parser.add_argument("--dry-run", action="store_true", help="check the phone and say what would run; tap, start and stop nothing")
    parser.add_argument("--self-test", action="store_true", help="check the readings and the refusals on invented outputs; no phone")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return 0
    if not args.out:
        parser.error("OUT, the result folder, is needed")
    unknown = [v for v in args.views.split(",") if v.strip() and v.strip() not in VIEWS]
    if unknown:
        parser.error(f"--views: no view named {', '.join(unknown)} (among {', '.join(VIEWS)})")
    try:
        out = pathlib.Path(args.out).expanduser().resolve()
        tree = R.inside_a_work_tree(out)
        if tree is not None:
            raise R.Refused(f"{out} is inside the git work tree {tree}: results are kept out of every repository (this one is public). Name a folder elsewhere.")
        adb = Adb(args.serial)
        adb.serial = choose_phone(adb)
        check_package(adb, args.package, args.test_profile)
        check_screen(adb)
        phone = {"model": adb.shell("getprop ro.product.model").strip(), "release": adb.shell("getprop ro.build.version.release").strip(),
                 "sdk": adb.shell("getprop ro.build.version.sdk").strip()}
        version = re.search(r"versionName=(\S+)", adb.shell(f"dumpsys package {args.package}"))
        R.say(TOOL, f"the phone: {phone['model']}, Android {phone['release']}; the package: {args.package} {version.group(1) if version else ''}")
        if args.dry_run:
            print(f"Would start {launcher_activity(adb, args.package)} cold and warm {args.starts} times each, open {args.views} twice, "
                  f"then leave it on the Porch {args.watch_minutes} minutes; nothing was started, tapped or stopped.")
            return 0
        out = R.prepare_folder(out, TOOL)
        r = R.Results("phone")
        r.facts.update(phone=phone, package={"id": args.package, "version": version.group(1) if version else None, "test_profile": args.test_profile},
                       build={"version": version.group(1) if version else None}, profile={"size": "the test install's own", "counts": None})
        found = {"starts": [], "views": [], "watch": [], "cpu": []}
        stopped = None
        try:
            found = run(out, args, adb, r)
        except (R.Refused, KeyboardInterrupt) as why:
            stopped = why
            r.note("Stopped before its end: " + (str(why) if isinstance(why, R.Refused) else "by the keyboard") + ".")
        metrics(r, found)
        text = summary(r, found)
        r.details = found
        r.write(out, text)
        print(text)
        R.say(TOOL, f"results in {out}")
        return 130 if isinstance(stopped, KeyboardInterrupt) else (1 if stopped else 0)
    except R.Refused as refused:
        R.say(TOOL, str(refused))
        return 1


# --- Self-test ----------------------------------------------------------------

class FakeAdb(Adb):
    """adb answering from a table of invented outputs."""

    def __init__(self, answers: dict, devices: str):
        self.program, self.serial, self.answers, self.devices, self.asked = "adb", None, answers, devices, []

    def run(self, args, timeout=60):
        if args == ["devices"]:
            return subprocess.CompletedProcess(args, 0, self.devices, "")
        return subprocess.CompletedProcess(args, 0, self.shell(args[-1]), "")

    def shell(self, command, timeout=60):
        self.asked.append(command)
        return next((answer for start, answer in self.answers.items() if command.startswith(start)), "")


MEMINFO = """Applications Memory Usage (in Kilobytes):
Uptime: 1 Realtime: 1

** MEMINFO in pid 4321 [com.aurelienpierre.sioul] **
                   Pss  Private  Private  SwapPss      Rss     Heap     Heap     Heap
                 Total    Dirty    Clean    Dirty    Total     Size    Alloc     Free
                ------   ------   ------   ------   ------   ------   ------   ------
  Native Heap   300000   299000      100    20000   301000   520000   316000   200000
  Dalvik Heap     5000     4800        0      100     6000    12000     6000     6000
 Dalvik Other     2000     1900        0        0     2500
        TOTAL   465000   400000    20000   110000   500000   532000   322000   206000

 App Summary
                       Pss(KB)                        Rss(KB)
                        ------                         ------
           Java Heap:     4800                           12000
         Native Heap:   299000                          301000
                Code:    20000                           50000
               Stack:     1000                            1000
            Graphics:    30000                           30000
       Private Other:     5000
              System:    10000

           TOTAL PSS:   465000            TOTAL RSS:   500000       TOTAL SWAP PSS:   110000
"""

UI = """<?xml version='1.0' encoding='UTF-8' standalone='yes' ?><hierarchy rotation="0">
<node index="0" text="" package="com.aurelienpierre.sioul" content-desc="Menu" bounds="[0,100][120,220]" />
<node index="1" text="Tasks" package="com.aurelienpierre.sioul" content-desc="" bounds="[0,300][400,380]" />
<node index="2" text="Secret" package="com.other.app" content-desc="Tasks" bounds="[0,400][400,480]" />
<node index="3" text="" package="com.aurelienpierre.sioul" content-desc="Hidden" bounds="[0,0][0,0]" />
</hierarchy>
UI hierchary dumped to: /dev/tty"""


def self_test() -> None:
    # The table of views follows the window: pages and files (main.qml), the menu's order (PlaceOrder.qml), the words of both languages.
    qml = (REPO / "crates" / "sioul-app" / "qml" / "main.qml").read_text(encoding="utf-8")
    files = re.search(r"readonly property var pageFiles: \[(.*)\]", qml).group(1)
    listed = re.findall(r'"([A-Za-z/]+\.qml|)"', files.replace('Qt.platform.os === "android" ? ', "").replace(' : "SitesPage.qml"', "").replace(' : "BookmarksPage.qml"', ""))
    for view, (page, key, file) in VIEWS.items():
        assert listed[page] == file, f"main.qml's page {page} is {listed[page]}, not {file} ({view})"
    order = re.findall(r'\{ page: (\d+), name: "([^"]+)"', (REPO / "crates" / "sioul-app" / "qml" / "PlaceOrder.qml").read_text(encoding="utf-8"))
    by_page = {page: view for view, (page, _, _) in VIEWS.items()}
    assert [by_page[int(p)] for p, _ in order if int(p) != 18] == PHONE_ORDER, "PlaceOrder.qml's order changed: update PHONE_ORDER"
    names = view_names({lang: (REPO / "crates" / "sioul-core" / "locales" / lang / "sioul.ftl").read_text(encoding="utf-8") for lang in ("en", "fr")})
    for key, said in names.items():
        assert len(said) >= 1, f"no words for {key}"
    assert "Tasks" in names["ui-tasks"] and "Tâches" in names["ui-tasks"] and "Menu" in names["ui-menu"], names
    for view in DEFAULT_VIEWS.split(","):
        assert view in VIEWS and view not in ("texts", "sites")
    assert "android/SitesPage.qml" in qml, "the phone's Sites page moved"
    # What the phone says, read.
    m = parse_meminfo(MEMINFO)
    assert m["rows"]["Native Heap"]["Heap Alloc"] == 316000 and m["rows"]["Dalvik Other"]["Rss Total"] == 2500 and m["summary"]["TOTAL SWAP PSS"] == 110000, m
    figures = memory_figures(m)
    assert figures["pss_mb"] == round(465000 / 1024, 2) and figures["native_alloc_mb"] == round(316000 / 1024, 2) and figures["java_heap_mb"] == round(4800 / 1024, 2), figures
    older = parse_meminfo(MEMINFO.replace("SwapPss      Rss", "SwapPss").replace("Dirty    Total     Size", "Dirty     Size").replace("TOTAL PSS:", "TOTAL:"))
    assert older["summary"]["TOTAL"] == 465000
    started = parse_start("Starting: Intent { cmp=com.aurelienpierre.sioul/.X }\nStatus: ok\nLaunchState: COLD\nActivity: com.aurelienpierre.sioul/.X\nTotalTime: 1712\nWaitTime: 1720\nComplete\n")
    assert started == {"TotalTime": 1712, "WaitTime": 1720, "LaunchState": "COLD"}, started
    assert "error" in parse_start("Error: Activity not started, unable to resolve Intent")
    assert parse_logcat("  1735400000.123  4321  4350 I qml     : sioul-perf: TasksPage.qml made in 184 ms") == (1735400000.123, 4321, "qml", "sioul-perf: TasksPage.qml made in 184 ms")
    found = nodes(UI, SHIPPED)
    assert found == [{"name": "Menu", "x": 60, "y": 160}, {"name": "Tasks", "x": 200, "y": 340}], found
    assert slope([(0, 100), (1, 101), (2, 102), (3, 103)]) == 1.0 and slope([(0, 1)]) is None
    # The refusals: no phone, one not allowed, several, the person's package, another app's, one not installed, a locked screen, another app in front.
    refused = lambda f: (lambda: (f(), False))
    cases = [
        (lambda: choose_phone(FakeAdb({}, "List of devices attached\n\n")), "no phone"),
        (lambda: choose_phone(FakeAdb({}, "List of devices attached\nX1\tunauthorized\n")), "not allowed"),
        (lambda: choose_phone(FakeAdb({}, "List of devices attached\nX1\tdevice\nX2\tdevice\n")), "several"),
        (lambda: check_package(FakeAdb({"pm list": "package:com.aurelienpierre.sioul\n"}, ""), SHIPPED, False), "the shipped id without --test-profile"),
        (lambda: check_package(FakeAdb({}, ""), "com.example.other", True), "another app"),
        (lambda: check_package(FakeAdb({"pm list": ""}, ""), SHIPPED + ".trial", False), "not installed"),
        (lambda: check_screen(FakeAdb({"dumpsys power": "mWakefulness=Awake", "dumpsys window": "    KeyguardServiceDelegate\n      showing=true\n"}, "")), "locked"),
        (lambda: check_screen(FakeAdb({"dumpsys power": "mWakefulness=Asleep", "dumpsys window": ""}, "")), "screen off"),
        (lambda: ensure_front(FakeAdb({"dumpsys activity": "  topResumedActivity=ActivityRecord{a1 u0 com.other.chat/.Main t5}", "dumpsys power": "mWakefulness=Awake"}, ""), SHIPPED, "a tap"), "another app in front"),
    ]
    for case, words in cases:
        try:
            case()
            raise AssertionError(f"not refused: {words}")
        except R.Refused:
            pass
    assert choose_phone(FakeAdb({}, "List of devices attached\nX1\tdevice usb:1 product:p model:m\n")) == "X1"
    check_package(FakeAdb({"pm list": "package:com.aurelienpierre.sioul.trial\n"}, ""), SHIPPED + ".trial", False)
    check_package(FakeAdb({"pm list": "package:com.aurelienpierre.sioul\n"}, ""), SHIPPED, True)
    front = FakeAdb({"dumpsys activity": "  topResumedActivity=ActivityRecord{a1 u0 com.aurelienpierre.sioul/org.qtproject.qt.android.bindings.QtActivity t5}",
                     "dumpsys power": "mWakefulness=Awake", "dumpsys window": "showing=false"}, "")
    ensure_front(front, SHIPPED, "a tap")
    assert in_front(front) == "com.aurelienpierre.sioul/org.qtproject.qt.android.bindings.QtActivity"
    # The metrics and the summary, from invented findings.
    r = R.Results("phone")
    r.facts.update(phone={"model": "Test phone", "release": "16", "sdk": "36"}, package={"id": SHIPPED + ".trial", "version": "0.6.1"})
    r.lines.append(R.parse_line("sioul-perf: step net: all 1000/200; sharing 10/2") | {"run": "phone", "t": 1.0})
    found = {"starts": [{"cold": True, "TotalTime": 1700, "first_frame": 1500}, {"cold": False, "TotalTime": 120}, {"cold": True, "TotalTime": 1800, "first_frame": 1600}],
             "views": [{"view": "tasks", "again": False, "made_ms": 184, "pss_mb": 400.0, "native_alloc_mb": 300.0, "java_heap_mb": 5.0},
                       {"view": "tasks", "again": True, "made_ms": None, "pss_mb": 410.0, "native_alloc_mb": 305.0, "java_heap_mb": 5.0}],
             "watch": [{"minutes": 0.0, "pss_mb": 400.0, "native_alloc_mb": 300.0}, {"minutes": 1.0, "pss_mb": 400.0, "native_alloc_mb": 300.0}, {"minutes": 2.0, "pss_mb": 401.0, "native_alloc_mb": 300.0}],
             "cpu": [(0.0, 0), (100.0, 50)], "hz": 100, "mode": "keys"}
    metrics(r, found)
    assert r.metrics["start.cold.total_ms"]["value"] == 1750.0 and r.metrics["start.cold.first_frame_ms"]["spread"] == [1500.0, 1600.0], r.metrics
    assert r.metrics["view.tasks.made_ms"]["value"] == 184.0 and r.metrics["view.tasks.again_pss_mb"]["value"] == 410.0
    assert r.metrics["rest.cpu_pct"]["value"] == 0.5 and r.metrics["net.received_bytes"]["value"] == 1000.0
    text = summary(r, found)
    assert "| tasks | 184 ms | 400.0 MB | 300.0 MB | 410.0 MB |" in text and "the keys Ctrl+1 to Ctrl+0" in text, text
    print("phone.py: self-test passed")


if __name__ == "__main__":
    sys.exit(main())
