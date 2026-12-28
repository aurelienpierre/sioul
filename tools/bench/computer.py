#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre

"""Sioul's speed and memory on a computer, on an invented profile, never on
a person's own (docs/benchmarks.md).

    tools/bench/computer.py OUT [--size demo|medium|large] [--mails N] [--tasks N]
                            [--contacts N] [--notes N] [--events N] [--light-mail]
                            [--app PATH] [--repeat N] [--only RUNS] [--rest-long]
                            [--language en|fr] [--hour H] [--as-now] [--dry-run]
    tools/bench/computer.py --self-test

OUT is the result folder (results.json, metrics.csv, samples.csv,
summary.md, logs/, and the profile measured): new, empty, or one a
benchmark made, never inside a git work tree. The program measured is the
installed one (`sioul-app` on the PATH), or the one --app names.

What it does, in this order, each step said as it begins:
1. Makes a demo profile in OUT/profile (tools/demo/make-demo.py), larger by
   --size: medium (the default) adds 5,000 messages, 500 tasks, 1,000
   contacts, 1,500 notes and 2,000 events; large 20,000, 3,000, 5,000, 5,000
   and 10,000; demo adds none. --mails, --tasks, --contacts, --notes and
   --events set each count. The messages are as a provider delivers them
   (some 15 kB each) unless --light-mail (some 250 bytes). The demo's sites
   are taken out: no web engine starts (tools/measure-memory.py --sites
   measures sites).
2. Starts the window on it in a sandbox, as tools/demo/run.sh does
   (bubblewrap: the real home out of reach, no network, SIOUL_DEMO=1, its
   own D-Bus session, offscreen and drawn in software), three times or more,
   each with one of the window's step lists (main.qml, `grabber.steps`):
   - "idle", the first start on the new profile: the time to its first
     frame; then the window left alone two and a half minutes, its CPU read
     from /proc each second, the store's counts (SIOUL_STORE_COUNTS) summed
     over the minute the list marks;
   - "speed", a later start, --repeat times (1 by default): Tasks, the
     Mailbox, the Agenda, Notes and Budgets made, then each shown again, a
     message opened from the Porch and from the Mailbox, a task ticked and
     unticked, each timed from the act to its first frame (`sioul-perf:
     speed:` lines), the window's memory read from /proc a second after each;
   - "memory", a later start: a minute on the Porch, every page and form
     opened, the same once the scripts' garbage is collected, each moment's
     memory read whole from /proc (PSS, USS, RSS, by kind of mapping: the
     heap, the other anonymous memory, the QML engine's JavaScript heap), and
     each page's making time (`… made in … ms`);
   - with --rest-long, "rest": the window shown, hidden, then with the Sites
     page, three minutes each (some twenty minutes in all), its CPU in each.
   --only idle,speed runs those alone (the first start is then the first
   one listed).
3. Writes the results and prints the summary.

Some ten minutes on a medium profile; --rest-long adds twenty. Linux only:
the sandbox is bubblewrap's (bwrap), and the readings are /proc's. Needs
bwrap, dbus-run-session and timeout (coreutils). It never starts the window
on the person's own profile, and never outside the sandbox.

--dry-run says what would run (the program, the profile, the sandbox's
command) and starts nothing. --hour H measures at that hour of a weekday
(tools/demo/moment.py) rather than the afternoon; --as-now measures this
moment as it is, in this computer's own time zone, when no weekday is close
enough (from Saturday afternoon to Sunday morning, UTC): its results then
compare only with runs made the same way at a like hour.
"""

import argparse
import hashlib
import importlib.util
import os
import pathlib
import re
import shlex
import shutil
import signal
import statistics
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import results as R  # noqa: E402

TOOL = "computer.py"
REPO = pathlib.Path(__file__).resolve().parents[2]
HOME = "/home/demo"
HZ = os.sysconf("SC_CLK_TCK")

# The profile's sizes: what is added to the demo's own life.
SIZES = {
    "demo": dict(mails=0, tasks=0, contacts=0, notes=0, events=0),
    "medium": dict(mails=5000, tasks=500, contacts=1000, notes=1500, events=2000),
    "large": dict(mails=20000, tasks=3000, contacts=5000, notes=5000, events=10000),
}

# The longest each step list may take, in seconds, before the window is stopped.
LIMITS = {"idle": 420, "speed": 300, "memory": 720, "rest": 1600}

# The views the step list "speed" opens, by their words in its lines (main.qml, `speedSteps`).
SPEED_VIEWS = {"Porch": "porch", "Tasks": "tasks", "Mailbox": "mailbox", "Agenda": "agenda", "Notes": "notes", "Budgets": "budgets"}

# The memory run's moments (main.qml, `memorySteps`), in their order, with their words.
MEMORY_MOMENTS = {"rest": "A minute on the Porch", "pages": "Every page and form opened", "pages-gc": "The same, the scripts' garbage collected", "sites": "The Sites page shown"}

# The rest run's moments (main.qml, `restSteps`), measured from 15 s to 175 s each, as tools/measure-idle.py does.
REST_MOMENTS = {"porch": "The Porch shown", "hidden": "Hidden, as to the tray", "sites": "The Sites page, then the Porch", "sites-hidden": "Hidden after the Sites page",
                "site-hidden": "Hidden, the Sites page in view"}


def load_measure_memory():
    """tools/measure-memory.py's readings of /proc (`mappings`, `descendants`,
    `program`, `keep_sites`), shared rather than copied."""
    spec = importlib.util.spec_from_file_location("measure_memory", REPO / "tools" / "measure-memory.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


MEMORY = load_measure_memory()


# --- Checks before anything starts -------------------------------------------

def find_program(given: str | None) -> pathlib.Path:
    """The window measured: --app's, else the installed `sioul-app`."""
    if given:
        app = pathlib.Path(given).expanduser()
        if not app.exists():
            raise R.Refused(f"--app {given}: no such file. Name a built window, such as target/release/sioul-app.")
    else:
        found = shutil.which("sioul-app")
        if not found:
            raise R.Refused("no installed sioul-app on the PATH. Install the window (tools/install.sh, docs/building.md, \"The window\"), "
                            "or name a build with --app, such as --app target/release/sioul-app.")
        app = pathlib.Path(found)
    app = app.resolve()
    if not os.access(app, os.X_OK) or not app.is_file():
        raise R.Refused(f"{app} is not a program this user may run.")
    return app


def check_system() -> None:
    if not sys.platform.startswith("linux"):
        raise R.Refused("the computer's benchmark runs on Linux only: its sandbox is bubblewrap's and its readings come from /proc. "
                        "On another system, nothing keeps the window away from the person's own profile, so nothing is started.")
    for program, package in (("bwrap", "bubblewrap"), ("dbus-run-session", "dbus (dbus-daemon or dbus-broker's tools)"), ("timeout", "coreutils")):
        if not shutil.which(program):
            raise R.Refused(f"{program} is needed: the window runs only in its sandbox. Install {package} (Fedora, Debian, Arch: the same name).")


def the_build(app: pathlib.Path) -> dict:
    """What the program says of itself, found in its own bytes: its version
    and commit ("0.6.1 (95414d689362)", `sioul_core::build::DESCRIBED`), the
    tests' features it was built with (their `SIOUL_TEST_BUILD_` marks,
    docs/building.md), its size and SHA-256. Reading it whole also leaves it
    in the system's file cache, as a day's use does, so that every run
    starts from the same cache (tools/measure-memory.py does the same)."""
    pattern = re.compile(rb"(?<![0-9.])(\d+\.\d+\.\d+) \(([0-9a-f]{12}(?:-dirty)?|unknown)\)")
    marks = re.compile(rb"SIOUL_TEST_BUILD_([A-Z_]+)")
    digest, found, features, tail = hashlib.sha256(), {}, set(), b""
    with open(app, "rb") as f:
        while chunk := f.read(1 << 24):
            digest.update(chunk)
            data = tail + chunk
            for m in pattern.finditer(data):
                found[m.group(0).decode()] = found.get(m.group(0).decode(), 0) + 1
            features.update(m.group(1).decode() for m in marks.finditer(data))
            tail = data[-80:]
    described = max(found, key=found.get) if found else None
    return {"program": str(app), "described": described, "version": described.split()[0] if described else None,
            "size": app.stat().st_size, "sha256": digest.hexdigest(), "test_features": sorted(features)}


def libraries_under_home(app: pathlib.Path) -> list[str]:
    """The folders under /home that the program needs (its libraries, as ldd
    finds them; Qt's plugin and QML paths set in the environment), bound
    read-only into the sandbox, whose /home is otherwise empty: a Qt built
    in one's home stays reachable."""
    folders = set()
    if shutil.which("ldd"):
        try:
            listed = subprocess.run(["ldd", str(app)], capture_output=True, text=True, timeout=30).stdout
            for path in re.findall(r"=> (/\S+)", listed):
                if path.startswith("/home/"):
                    folders.add(str(pathlib.Path(path).resolve().parent))
        except (OSError, subprocess.TimeoutExpired):
            pass
    for variable in ("LD_LIBRARY_PATH", "QT_PLUGIN_PATH", "QML_IMPORT_PATH", "QML2_IMPORT_PATH", "QT_QPA_PLATFORM_PLUGIN_PATH"):
        for entry in os.environ.get(variable, "").split(":"):
            if entry.startswith("/home/") and os.path.isdir(entry):
                folders.add(os.path.realpath(entry))
    return sorted(folders)


def the_moment(args) -> tuple[str, str]:
    """The moment the profile is made for and the zone the window runs in."""
    if args.as_now:
        now = time.strftime("%Y-%m-%dT%H:%M:%S%z")
        now = now[:-2] + ":" + now[-2:]
        return now, os.environ.get("TZ", "")
    command = [sys.executable, str(REPO / "tools" / "demo" / "moment.py")] + (["--hour", str(args.hour)] if args.hour is not None else [])
    now, zone = subprocess.run(command, capture_output=True, text=True, check=True).stdout.split()
    if now == "none":
        raise R.Refused("no weekday's afternoon is within a day of this moment (from Saturday 16:00 to Sunday 10:00, UTC, for 14:00): "
                        "run again later, or with --as-now to measure this moment as it is (its results then compare only with runs made with --as-now at a like hour).")
    return now, zone


# --- The profile --------------------------------------------------------------

def counts_of(args) -> dict:
    size = dict(SIZES[args.size])
    for name in size:
        given = getattr(args, name)
        if given is not None:
            if given < 0:
                raise R.Refused(f"--{name} {given}: a count is 0 or more.")
            size[name] = given
    return size


def estimate_bytes(counts: dict, light: bool) -> int:
    """About what the profile takes on the disk (a file takes a block at least)."""
    block = 4096
    each = {"mails": 300 if light else 14000, "tasks": 600, "contacts": 300, "notes": 1500, "events": 400}
    return 4_000_000 + sum(n * max(block, each[name]) for name, n in counts.items())


def make_profile(out: pathlib.Path, counts: dict, args, now: str) -> pathlib.Path:
    profile = out / "profile"
    command = [sys.executable, str(REPO / "tools" / "demo" / "make-demo.py"), "--into", str(profile), "--now", now, "--language", args.language, "--notes-at", f"{HOME}/Notes"]
    if counts["mails"]:
        command += ["--bulk", str(counts["mails"]), "--bulk-shape", "light" if args.light_mail else "full"]
    for name, option in (("tasks", "--bulk-tasks"), ("contacts", "--bulk-contacts"), ("notes", "--bulk-notes"), ("events", "--bulk-events")):
        if counts[name]:
            command += [option, str(counts[name])]
    done = subprocess.run(command, capture_output=True, text=True)
    if done.returncode != 0:
        raise R.Refused("the demo profile could not be made (tools/demo/make-demo.py): " + (done.stderr.strip().splitlines() or ["no word from it"])[-1])
    (profile / "documents").mkdir(exist_ok=True)
    # No site: the web engine never starts, and the memory measured is Sioul's own.
    MEMORY.keep_sites(profile / "config" / "sioul" / "config.toml", None, 0)
    return profile


def profile_counts(profile: pathlib.Path) -> dict:
    """What the profile holds, counted from its files."""
    data = profile / "data" / "sioul"
    mails = sum(1 for p in (data / "mail").rglob("*") if p.is_file() and p.parent.name in ("cur", "new"))
    tasks = events = 0
    for path in (data / "calendars").rglob("*.ics"):
        head = path.read_text(encoding="utf-8", errors="replace")
        tasks += "BEGIN:VTODO" in head
        events += "BEGIN:VEVENT" in head
    contacts = sum(1 for _ in (data / "contacts").rglob("*.vcf"))
    notes = sum(1 for _ in (profile / "notes").rglob("*.md"))
    return {"messages": mails, "tasks": tasks, "events": events, "contacts": contacts, "notes": notes}


# --- The window, in its sandbox -----------------------------------------------

def sandbox_command(app: pathlib.Path, profile: pathlib.Path, out: pathlib.Path, runtime: str, extra_binds: list[str], limit: int) -> list[str]:
    """bubblewrap's command, as tools/demo/run.sh builds it: the real home
    out of reach (a tmpfs on /home), the profile as the home of a user
    "demo", the repository read-only (for the demo's fonts), the program and
    the libraries it needs under /home read-only, no network, a /dev without
    the graphics card, the session's runtime folder and the system's bus
    hidden, a D-Bus session of the sandbox's own standing in for both."""
    hide = []
    if os.environ.get("XDG_RUNTIME_DIR") and os.path.isdir(os.environ["XDG_RUNTIME_DIR"]):
        hide += ["--tmpfs", os.environ["XDG_RUNTIME_DIR"]]
    if os.path.isdir("/run/dbus"):
        hide += ["--tmpfs", "/run/dbus"]
    binds = ["--ro-bind", str(REPO), str(REPO), "--ro-bind", str(app), str(app)]
    for folder in extra_binds:
        binds += ["--ro-bind", folder, folder]
    homes = [("config", ".config"), ("data", ".local/share"), ("state", ".local/state"), ("cache", ".cache"), ("notes", "Notes"), ("documents", "Documents")]
    for inside, outside in homes:
        binds += ["--bind", str(profile / inside), f"{HOME}/{outside}"]
    binds += ["--bind", str(out), str(out), "--bind", runtime, runtime]
    return (["bwrap", "--die-with-parent", "--unshare-net", "--dev-bind", "/", "/", "--dev", "/dev", "--tmpfs", "/home"] + hide + binds
            + ["--chdir", HOME, "env", f"HOME={HOME}", f"XDG_CONFIG_HOME={HOME}/.config", f"XDG_DATA_HOME={HOME}/.local/share",
               f"XDG_STATE_HOME={HOME}/.local/state", f"XDG_CACHE_HOME={HOME}/.cache",
               "timeout", "--foreground", str(limit), "dbus-run-session", "--",
               "sh", "-c", 'DBUS_SYSTEM_BUS_ADDRESS="$DBUS_SESSION_BUS_ADDRESS" exec "$1"', "sh", str(app)])


def window_environment(steps: str, grab: pathlib.Path, runtime: str, zone: str, language: str) -> dict:
    """The window's environment: the step list, offline (SIOUL_DEMO), a test
    password in place of the keyring, the demo's fonts and theme, offscreen
    and in software, the timing lines and QML's info lines on the error
    output; the store's counts for "idle" alone (counting costs a little at
    each call, which the timed runs leave out)."""
    locale = "fr_FR.UTF-8" if language == "fr" else "en_US.UTF-8"
    keep = {k: v for k, v in os.environ.items() if k not in ("DISPLAY", "WAYLAND_DISPLAY", "SESSION_MANAGER", "DBUS_SESSION_BUS_ADDRESS", "QT_LOGGING_RULES", "SIOUL_STORE_COUNTS")}
    keep.update({"XDG_RUNTIME_DIR": runtime, "SIOUL_DEMO": "1", "SIOUL_GRAB": str(grab), "SIOUL_GRAB_STEPS": steps, "SIOUL_TEST_PASSWORD": "x", "SIOUL_THEME": "light",
                 "SIOUL_TIMING": "1", "FONTCONFIG_FILE": str(REPO / "tools" / "demo" / "fonts.conf"), "QT_FORCE_STDERR_LOGGING": "1",
                 "QT_QPA_PLATFORM": "offscreen", "QT_QUICK_BACKEND": "software", "QT_LOGGING_RULES": "js.info=true;qml.info=true",
                 "LANG": locale, "LC_ALL": locale, "COMPUTERNAME": "noa-laptop"})
    if zone:
        keep["TZ"] = zone
    if steps == "idle":
        keep["SIOUL_STORE_COUNTS"] = "1"
    return keep


def proc_reading(pid: int, wakes: bool = False) -> dict | None:
    """The window's process now, from /proc: CPU ticks, threads, memory
    (smaps_rollup: RSS, PSS, USS, swap; status: anonymous, files, the peak),
    disk I/O, the processes under it; with `wakes`, each thread's ticks and
    context switches too (a wake each)."""
    try:
        with open(f"/proc/{pid}/stat") as f:
            s = f.read()
        fields = s[s.rindex(")") + 2:].split()
        out = {"cpu_ticks": int(fields[11]) + int(fields[12]), "threads": int(fields[17]), "major_faults": int(fields[9])}
        roll = {}
        with open(f"/proc/{pid}/smaps_rollup") as f:
            for line in f:
                key, _, value = line.partition(":")
                if key in ("Rss", "Pss", "Pss_Anon", "Pss_File", "Private_Clean", "Private_Dirty", "Swap", "SwapPss"):
                    roll[key] = int(value.split()[0])
        status = {}
        with open(f"/proc/{pid}/status") as f:
            for line in f:
                key, _, value = line.partition(":")
                if key in ("VmHWM", "RssAnon", "RssFile", "RssShmem"):
                    status[key] = int(value.split()[0])
        io = {}
        try:
            with open(f"/proc/{pid}/io") as f:
                for line in f:
                    key, _, value = line.partition(":")
                    if key in ("read_bytes", "write_bytes"):
                        io[key] = int(value)
        except OSError:
            pass
    except (OSError, ValueError, IndexError):
        return None
    mb = lambda kb: round(kb / 1024, 2)
    out.update(rss_mb=mb(roll.get("Rss", 0)), pss_mb=mb(roll.get("Pss", 0)), uss_mb=mb(roll.get("Private_Clean", 0) + roll.get("Private_Dirty", 0)),
               pss_anon_mb=mb(roll.get("Pss_Anon", 0)), pss_file_mb=mb(roll.get("Pss_File", 0)), swap_mb=mb(roll.get("Swap", 0)),
               anon_mb=mb(status.get("RssAnon", 0)), file_mb=mb(status.get("RssFile", 0)), peak_rss_mb=mb(status.get("VmHWM", 0)),
               read_bytes=io.get("read_bytes"), write_bytes=io.get("write_bytes"))
    children = [MEMORY.rollup(child) for child in MEMORY.descendants(pid)]
    out["children"] = sum(1 for c in children if c)
    out["children_pss_mb"] = mb(sum(c["Pss"] for c in children if c))
    if wakes:
        per = {}
        for tid in os.listdir(f"/proc/{pid}/task"):
            try:
                with open(f"/proc/{pid}/task/{tid}/stat") as f:
                    t = f.read()
                name = t[t.index("(") + 1:t.rindex(")")]
                ticks = sum(int(x) for x in t[t.rindex(")") + 2:].split()[11:13])
                switches = 0
                with open(f"/proc/{pid}/task/{tid}/status") as f:
                    for line in f:
                        if line.startswith(("voluntary_ctxt_switches", "nonvoluntary_ctxt_switches")):
                            switches += int(line.split(":")[1])
                had = per.setdefault(name, [0, 0])
                had[0] += ticks
                had[1] += switches
            except (OSError, ValueError, IndexError):
                pass
        out["per_thread"] = per
        out["wakes"] = sum(v[1] for v in per.values())
    return out


def by_kind(pid: int) -> dict | None:
    """The window's memory by kind of mapping (tools/measure-memory.py's
    reading of /proc/<pid>/smaps): the heap, the other anonymous memory, the
    QML engine's JavaScript heap, Sioul's program, the fonts, each library;
    in MB of PSS, with USS and RSS."""
    try:
        kinds = MEMORY.mappings(pid)
    except OSError:
        return None
    return {kind: {k: round(v / 1024, 2) for k, v in figures.items()} for kind, figures in kinds.items()}


class Window:
    """One start of the window with a step list, read while it runs: its log
    line by line as it comes, /proc at each tick, the readings by kind of
    mapping when asked; ended when its steps close it, or at its limit."""

    def __init__(self, name: str, steps: str, app: pathlib.Path, profile: pathlib.Path, out: pathlib.Path, zone: str, language: str, binds: list[str]):
        self.name, self.steps, self.app = name, steps, app
        self.log_path = out / "logs" / f"{name}.log"
        grab = out / "runs" / name
        grab.mkdir(parents=True, exist_ok=True)
        self.runtime = tempfile.mkdtemp(prefix="sioul-run.", dir="/tmp")
        self.command = sandbox_command(app, profile, out, self.runtime, binds, LIMITS[steps])
        self.env = window_environment(steps, grab, self.runtime, zone, language)
        self.lines: list[dict] = []
        self.samples: list[dict] = []
        self.pid = None
        self.started = None
        self.status = None
        # What the reader must know of this run (a mark missing from its log), said in the summary.
        self.note = None

    def run(self, every: float, on_line=None, on_tick=None, wakes: bool = False) -> None:
        log = open(self.log_path, "w")
        reader = open(self.log_path, "r", errors="replace")
        self.started = time.monotonic()
        launcher = subprocess.Popen(self.command, stdout=log, stderr=subprocess.STDOUT, env=self.env, start_new_session=True)
        pending, last = "", 0.0
        try:
            while self.pid is None and time.monotonic() - self.started < 30 and launcher.poll() is None:
                self.pid = next((p for p in MEMORY.descendants(launcher.pid) if MEMORY.program(p) == str(self.app)), None)
                time.sleep(0.05)
            if self.pid is None:
                raise R.Refused(f"the window did not start in its sandbox ({self.name}): its log is {self.log_path}; its last lines say why.")
            while True:
                # Whether it ended is asked before the log is read, so that its last lines are read.
                ended = launcher.poll() is not None
                now = time.monotonic() - self.started
                pending += reader.read()
                *complete, pending = pending.split("\n")
                if ended and pending:
                    complete.append(pending)
                for text in complete:
                    parsed = R.parse_line(text)
                    if parsed is not None:
                        parsed.update(run=self.name, t=round(now, 3))
                        self.lines.append(parsed)
                        if on_line:
                            on_line(self, parsed)
                if ended:
                    break
                if now - last >= every:
                    last = now
                    sample = proc_reading(self.pid, wakes)
                    if sample is not None:
                        sample.update(run=self.name, t=round(now, 3))
                        self.samples.append(sample)
                        if on_tick:
                            on_tick(self, sample)
                time.sleep(0.05)
        finally:
            try:
                os.killpg(launcher.pid, signal.SIGKILL)
            except OSError:
                pass
            self.status = launcher.wait()
            log.close()
            reader.close()
            shutil.rmtree(self.runtime, ignore_errors=True)
        if self.status == 124:
            raise R.Refused(f"the window was still open after {LIMITS[self.steps]} seconds ({self.name}): stopped. Its log is {self.log_path}.")
        errors = [line for line in self.log_path.read_text(errors="replace").splitlines() if "TypeError" in line or "ReferenceError" in line]
        if errors:
            R.say(TOOL, f"{self.name}: the window's log holds script errors (first: {errors[0][:160]}); its figures may lack a step.")

    def since(self, t: float) -> float:
        return round(time.monotonic() - self.started - t, 3)


# --- The runs -----------------------------------------------------------------

def first_frame(window: Window) -> dict:
    """The start's figures from its lines: the first frame, the window's
    thread at the start, each view of the first page as it was first shown
    (from the last view this device kept, or fresh) and as it was shown
    fresh, and each job's first run (`sioul-perf: job …`)."""
    out = {"jobs": {}}
    for line in window.lines:
        kind = line["kind"]
        if kind == "first-frame":
            out.setdefault("first_frame", line["ms"])
        elif kind == "start":
            out.setdefault("start", line["ms"])
        elif kind == "shown":
            out.setdefault(f"{line['view']} {line['what']}", line["ms"])
            if not line["kept"]:
                out.setdefault(f"{line['view']} {line['what']} fresh", line["ms"])
        elif kind == "job":
            out["jobs"].setdefault(line["name"], line["ms"])
    return out


def run_idle(window: Window) -> dict:
    """The first start, then the window left alone: CPU per minute, the
    minute between "sioul-idle: begin" and "end" with its wakes, its disk
    writes and the store's counts."""
    window.run(1.0, wakes=True)
    marks = {line["moment"]: line["t"] for line in window.lines if line["kind"] == "mark" and line["list"] == "idle"}
    result = {"start": first_frame(window), "minutes": [], "measured": None}
    samples = window.samples
    if len(samples) >= 2:
        for minute in range(int(samples[-1]["t"] // 60) + 1):
            inside = [s for s in samples if minute * 60 <= s["t"] < (minute + 1) * 60]
            if len(inside) >= 2:
                result["minutes"].append(cpu_between(inside[0], inside[-1]))
    if "begin" in marks and "end" in marks:
        inside = [s for s in samples if marks["begin"] <= s["t"] <= marks["end"]]
        if len(inside) >= 2:
            measured = cpu_between(inside[0], inside[-1])
            measured["busiest"] = busiest_threads(inside[0], inside[-1])
            if inside[0].get("write_bytes") is not None and inside[-1].get("write_bytes") is not None:
                measured["written_bytes"] = inside[-1]["write_bytes"] - inside[0]["write_bytes"]
            stores = [line for line in window.lines if line["kind"] == "store" and marks["begin"] <= line["t"] <= marks["end"]]
            measured["store"] = R.store_sum(stores)
            result["measured"] = measured
    else:
        window.note = "the step list never marked its minute (no « sioul-idle: begin » and « end » in its log)"
    return result


def cpu_between(a: dict, b: dict) -> dict:
    seconds = b["t"] - a["t"]
    out = {"from": a["t"], "seconds": round(seconds, 1), "cpu_pct": round((b["cpu_ticks"] - a["cpu_ticks"]) / HZ / seconds * 100, 3) if seconds > 0 else None}
    if "wakes" in a and "wakes" in b and seconds > 0:
        out["wakes_per_s"] = round((b["wakes"] - a["wakes"]) / seconds, 2)
    return out


def busiest_threads(a: dict, b: dict) -> list:
    seconds = b["t"] - a["t"]
    rows = []
    for name, (ticks, switches) in b.get("per_thread", {}).items():
        before = a.get("per_thread", {}).get(name, [0, 0])
        rows.append((name, (ticks - before[0]) / HZ / seconds * 100, (switches - before[1]) / seconds))
    rows.sort(key=lambda r: (-r[1], -r[2]))
    return [{"name": n, "cpu_pct": round(c, 3), "wakes_per_s": round(w, 2)} for n, c, w in rows[:6]]


def run_speed(window: Window) -> dict:
    """A later start, then the step list "speed": each act's time to its
    first frame, and the window's memory a second after it (by kind of
    mapping), before the next act (the list moves every 1.5 s)."""
    due: list[tuple[float, str]] = []
    readings: dict[str, dict] = {}

    def on_line(w: Window, line: dict):
        if line["kind"] == "act":
            due.append((line["t"] + 1.0, line["label"]))

    def on_tick(w: Window, sample: dict):
        while due and sample["t"] >= due[0][0]:
            _, label = due.pop(0)
            reading = dict(sample, kinds=by_kind(w.pid), moment=f"after: {label}")
            readings[label] = reading
            w.samples.append(reading)

    window.run(0.2, on_line, on_tick)
    acts = {}
    for line in window.lines:
        if line["kind"] == "act":
            acts.setdefault(line["label"], {})["act_ms"] = line["ms"]
        elif line["kind"] == "act-frame":
            acts.setdefault(line["label"], {})["frame_ms"] = line["ms"]
        elif line["kind"] == "act-reads":
            acts.setdefault(line["label"], {})["reads"] = {k: v for k, v in line.items() if k not in ("kind", "label", "run", "t")}
    for label, reading in readings.items():
        acts.setdefault(label, {})["memory"] = memory_figures(reading)
    return {"start": first_frame(window), "acts": acts}


def memory_figures(reading: dict) -> dict:
    """The figures of a reading that the summary shows: PSS, USS, RSS, and by
    kind the heap, the other anonymous memory and the JavaScript heap."""
    kinds = reading.get("kinds") or {}
    pss = lambda kind: kinds.get(kind, {}).get("pss")
    return {"pss_mb": reading["pss_mb"], "uss_mb": reading["uss_mb"], "rss_mb": reading["rss_mb"], "swap_mb": reading["swap_mb"],
            "heap_mb": pss("heap"), "anonymous_mb": pss("anonymous"), "js_heap_mb": pss("JavaScript heap"), "program_mb": pss("Sioul's program")}


def run_memory(window: Window) -> dict:
    """A later start, then the step list "memory": each moment it marks read
    whole 25 s after its mark (as tools/measure-memory.py does), the pages'
    making times, the window's own memory lines."""
    due: list[tuple[float, str]] = []
    moments: dict[str, dict] = {}

    def on_line(w: Window, line: dict):
        if line["kind"] == "mark" and line["list"] == "memory":
            due.append((line["t"] + 25, line["moment"]))

    def on_tick(w: Window, sample: dict):
        while due and sample["t"] >= due[0][0]:
            _, moment = due.pop(0)
            reading = dict(sample, kinds=by_kind(w.pid), moment=moment)
            moments[moment] = reading
            w.samples.append(reading)

    window.run(1.0, on_line, on_tick)
    made = {}
    for line in window.lines:
        if line["kind"] == "made":
            made.setdefault(line["page"], line["ms"])
    own = [line for line in window.lines if line["kind"] == "memory"]
    peak = max((s.get("peak_rss_mb") or 0 for s in window.samples), default=None)
    return {"start": first_frame(window), "moments": {m: memory_figures(r) for m, r in moments.items()}, "made": made, "own_lines": own, "peak_rss_mb": peak}


def run_rest(window: Window) -> dict:
    """The step list "rest": each moment's CPU and wakes, from 15 s to 175 s
    after its mark (tools/measure-idle.py's window)."""
    window.run(1.0, wakes=True)
    marks = [(line["moment"], line["t"]) for line in window.lines if line["kind"] == "mark" and line["list"] == "rest" and line["moment"] not in ("warm", "end")]
    if not marks:
        window.note = "the step list never marked its moments (no « sioul-rest: » line in its log)"
    out = {}
    for moment, at in marks:
        inside = [s for s in window.samples if at + 15 <= s["t"] <= at + 175]
        if len(inside) >= 2:
            out[moment] = cpu_between(inside[0], inside[-1])
            out[moment]["busiest"] = busiest_threads(inside[0], inside[-1])
    return {"start": first_frame(window), "moments": out}


# --- Metrics and the summary --------------------------------------------------

def act_metric(label: str) -> tuple[str, str] | None:
    """The metric of a "speed" act, by its words in the log, with its words in the summary."""
    m = re.match(r"(Porch|Tasks|Mailbox|Agenda|Notes|Budgets), (made|again|a third time)$", label)
    if m:
        phase = {"made": "first", "again": "again", "a third time": "third"}[m.group(2)]
        return f"view.{SPEED_VIEWS[m.group(1)]}.{phase}_ms", f"{m.group(1)}, {'first opening' if phase == 'first' else 'opened again' if phase == 'again' else 'a third time'}, to its first frame"
    m = re.match(r"(Porch|Mailbox), a message opened$", label)
    if m:
        return f"act.{SPEED_VIEWS[m.group(1)]}_message_ms", f"A message opened from the {m.group(1)}, to its first frame"
    slug = re.sub(r"[^a-z]+", "_", label.lower()).strip("_")
    return f"act.{slug}_ms", f"{label[0].upper() + label[1:]}, to its first frame"


# The start's figures (`first_frame`), by metric: its words, its key.
START_FIGURES = [
    ("first_frame_ms", "The first frame", "first_frame"),
    ("porch_drawn_ms", "The Porch drawn, from the last view or fresh", "the Porch drawn"),
    ("porch_fresh_ms", "The Porch drawn fresh", "the Porch drawn fresh"),
    ("tasks_fresh_ms", "The tasks' lists filled fresh", "the tasks' lists filled fresh"),
    ("window_thread_ms", "The window's thread held by the start", "start"),
]


def view_words(words: str, what: str) -> str:
    """An act's words for a memory metric: "Tasks, first opening: PSS a second after"."""
    return words.replace(", to its first frame", "") + f": {what} a second after"


def metrics(r: R.Results, found: dict) -> None:
    idle, speeds, mem, rest = found.get("idle"), found.get("speed", []), found.get("memory"), found.get("rest")
    starts = found.get("starts", [])
    first, later = (starts[0], starts[1:]) if starts else (None, [])
    for name, words, key in START_FIGURES:
        if first:
            r.metric(f"start.first.{name}", first.get(key), "ms", f"{words}, the first start on a new profile")
        r.median_metric(f"start.later.{name}", [s.get(key) for s in later], "ms", f"{words}, a later start")
    for job in sorted({job for s in starts for job in s.get("jobs", {})}):
        if first and job in first.get("jobs", {}):
            r.metric(f"start.first.job_{job}_ms", first["jobs"][job], "ms", f"The job {job}'s first run, the first start")
        r.median_metric(f"start.later.job_{job}_ms", [s.get("jobs", {}).get(job) for s in later], "ms", f"The job {job}'s first run, a later start")
    labels = []
    for speed in speeds:
        labels += [label for label in speed["acts"] if label not in labels]
    for label in labels:
        named = act_metric(label)
        if named is None:
            continue
        name, words = named
        r.median_metric(name, [s["acts"].get(label, {}).get("frame_ms") for s in speeds], "ms", words)
        if name.startswith("view.") and not name.endswith("third_ms"):
            base = name[:-3]
            for key, what in (("pss_mb", "PSS"), ("rss_mb", "RSS")):
                r.median_metric(f"{base}_{key}", [(s["acts"].get(label, {}).get("memory") or {}).get(key) for s in speeds], "MB", view_words(words, what))
    if mem:
        for moment, figures in mem["moments"].items():
            words = MEMORY_MOMENTS.get(moment, moment)
            for key, unit_words in (("pss_mb", "PSS"), ("uss_mb", "USS"), ("rss_mb", "RSS"), ("heap_mb", "the heap's PSS"), ("anonymous_mb", "other anonymous memory, PSS"), ("js_heap_mb", "the JavaScript heap's PSS")):
                r.metric(f"memory.{moment}.{key}", figures.get(key), "MB", f"{words}: {unit_words}")
        r.metric("memory.peak_rss_mb", mem.get("peak_rss_mb"), "MB", "The highest RSS of the memory run")
        for page, ms in mem["made"].items():
            r.metric(f"page.{page.replace('.qml', '').replace('/', '-')}.made_ms", ms, "ms", f"{page} made at its first opening")
        if mem["own_lines"]:
            line = mem["own_lines"][0]
            r.metric("memory.own.heap_used_mb", line.get("heap_used"), "MB", "The C library's heap in use, said by the window 30 s after its jobs began")
            r.metric("memory.own.heap_free_mb", line.get("heap_free"), "MB", "The C library's heap freed but kept, said by the window then")
    if idle:
        for i, minute in enumerate(idle["minutes"][:3]):
            r.metric(f"rest.minute{i + 1}_cpu_pct", minute["cpu_pct"], "%", f"CPU in minute {i + 1} after the first start, % of one core")
        measured = idle["measured"]
        if measured:
            r.metric("rest.cpu_pct", measured["cpu_pct"], "%", "CPU in the minute at rest, % of one core")
            r.metric("rest.wakes_per_s", measured.get("wakes_per_s"), "/s", "The window's threads woken in that minute, a second")
            r.metric("rest.written_bytes", measured.get("written_bytes"), "bytes", "Written to the disk in that minute")
            for kind, (count, _ms) in measured["store"]["calls"].items():
                r.metric(f"store.{kind.replace(' ', '_')}", count, "count", f"The store's calls in that minute: {kind}")
    if rest:
        for moment, figures in rest["moments"].items():
            r.metric(f"rest.{moment}.cpu_pct", figures["cpu_pct"], "%", f"{REST_MOMENTS.get(moment, moment)}: CPU, % of one core")
            r.metric(f"rest.{moment}.wakes_per_s", figures.get("wakes_per_s"), "/s", f"{REST_MOMENTS.get(moment, moment)}: threads woken a second")


def summary(r: R.Results, found: dict) -> str:
    f = r.facts
    m = r.metrics
    value = lambda name: R.figure(m[name]["value"], m[name]["unit"]) if name in m else ""
    spread = lambda name: (f" ({R.figure(m[name]['spread'][0], m[name]['unit'])}–{R.figure(m[name]['spread'][1], m[name]['unit'])})" if name in m and "spread" in m[name] else "")
    c = f["profile"]["counts"]
    out = ["# Sioul's benchmark on a computer\n",
           f"- **Build**: {f['build'].get('described') or 'version not found in the program'}, `{f['build']['program']}`" + (f"; built with the tests' features {', '.join(f['build']['test_features'])}: its figures differ from a release's" if f['build']['test_features'] else "") + ".",
           f"- **Computer**: {f['machine']['system']} {f['machine']['release']}, {f['machine'].get('cpus', '?')} cores, {f['machine'].get('memory_gb', '?')} GB of memory.",
           f"- **Profile**: {f['profile']['size']}: {c['messages']:,} messages ({f['profile']['mail_shape']}), {c['tasks']:,} tasks, {c['events']:,} events, {c['contacts']:,} contacts, {c['notes']:,} notes, invented; made for {f['profile']['moment']}.",
           "- **How**: in a sandbox without network, offscreen, drawn in software (no graphics card): times include drawing on the processor.", ""]
    out.append("## Starting\n")
    out.append(R.table(["", "First start, new profile", "Later starts"],
                       [[words, value(f"start.first.{name}"), value(f"start.later.{name}") + spread(f"start.later.{name}")] for name, words, _ in START_FIGURES]))
    jobs = sorted({name.split(".")[2] for name in m if name.startswith(("start.first.job_", "start.later.job_"))})
    if jobs:
        out.append("Each job's first run after the start (`sioul-perf: job …`): " + ", ".join(
            f"{job[4:-3]} {value('start.first.' + job) or '–'} first, {value('start.later.' + job) or '–'} later" for job in jobs) + ".\n")
    if found.get("speed"):
        out.append("## Each view (to its first frame)\n")
        rows = []
        for view, name in (("Porch", "porch"), ("Tasks", "tasks"), ("Mailbox", "mailbox"), ("Agenda", "agenda"), ("Notes", "notes"), ("Budgets", "budgets")):
            rows.append([view, value(f"view.{name}.first_ms") or ("made at the start" if name == "porch" else ""), value(f"view.{name}.again_ms"),
                         " / ".join(x for x in (value(f"view.{name}.first_pss_mb") or value(f"view.{name}.again_pss_mb"), value(f"view.{name}.first_rss_mb") or value(f"view.{name}.again_rss_mb")) if x)])
        out.append(R.table(["View", "First opening", "Again", "Memory a second after (PSS / RSS)"], rows))
        acts = [(name, entry) for name, entry in m.items() if name.startswith("act.")]
        if acts:
            out.append(", ".join(f"{entry['words'].replace(', to its first frame', '')}: {R.figure(entry['value'], entry['unit'])}" for name, entry in acts) + ".\n")
    mem = found.get("memory")
    if mem:
        made = sorted(((name, entry) for name, entry in m.items() if name.startswith("page.")), key=lambda kv: -kv[1]["value"])
        if made:
            out.append("Each page made at its first opening (the memory run): " + ", ".join(f"{entry['words'].split(' made')[0].replace('.qml', '')} {R.figure(entry['value'], 'ms')}" for _, entry in made) + ".\n")
        out.append("## Memory\n")
        rows = []
        for moment, words in MEMORY_MOMENTS.items():
            if moment in mem["moments"]:
                rows.append([words] + [value(f"memory.{moment}.{key}") for key in ("pss_mb", "uss_mb", "rss_mb", "heap_mb", "anonymous_mb", "js_heap_mb")])
        out.append(R.table(["Moment", "PSS", "USS", "RSS", "Heap", "Other anonymous", "JavaScript heap"], rows))
        own = f"; the window's own count, 30 s after its jobs began: the C library's heap {value('memory.own.heap_used_mb')} in use, {value('memory.own.heap_free_mb')} freed but kept" if "memory.own.heap_used_mb" in m else ""
        out.append(f"The highest RSS: {value('memory.peak_rss_mb')}{own}. Heap, other anonymous and JavaScript heap are PSS by kind of mapping (/proc/<pid>/smaps).\n")
    idle = found.get("idle")
    if idle:
        out.append("## At rest\n")
        minutes = ", ".join(f"minute {i + 1} {R.figure(x['cpu_pct'], '%')}" for i, x in enumerate(idle["minutes"][:3]) if x.get("cpu_pct") is not None)
        out.append(f"CPU after the first start, % of one core: {minutes}.\n")
        measured = idle["measured"]
        if measured:
            out.append(f"The minute at rest (its step list's marks): {value('rest.cpu_pct')} of one core, {value('rest.wakes_per_s')} threads woken, {value('rest.written_bytes')} written. "
                       "Busiest threads: " + ", ".join(f"{t['name']} {t['cpu_pct']:.2f} %" for t in measured["busiest"][:4]) + ".\n")
            calls = measured["store"]["calls"]
            out.append("The store's calls in that minute: " + (", ".join(f"{kind} {count:,} ({ms} ms)" for kind, (count, ms) in calls.items()) or "none") + "; "
                       "the threads that called most: " + (", ".join(f"{name} {n:,}" for name, n in list(measured["store"]["busiest"].items())[:4]) or "none") + "; "
                       "writes: " + (", ".join(f"{name} {n}" for name, n in list(measured["store"]["writes"].items())[:4]) or "none") + ".\n")
    rest = found.get("rest")
    if rest:
        out.append("## At rest, longer (the step list \"rest\")\n")
        out.append(R.table(["Moment", "CPU, % of one core", "Threads woken a second"], [[REST_MOMENTS.get(moment, moment), value(f"rest.{moment}.cpu_pct"), value(f"rest.{moment}.wakes_per_s")] for moment in rest["moments"]]))
    if r.notes:
        out.append("## Notes\n")
        out += [f"- {note}" for note in r.notes]
        out.append("")
    out.append("Every figure, and every sample, is in results.json, metrics.csv and samples.csv; tools/bench/compare.py compares two result folders.\n")
    return "\n".join(out)


# --- The whole -----------------------------------------------------------------

def plan_of(args) -> list[str]:
    runs = ["idle", "speed", "memory"] + (["rest"] if args.rest_long else [])
    if args.only:
        wanted = [x.strip() for x in args.only.split(",") if x.strip()]
        unknown = [x for x in wanted if x not in ("idle", "speed", "memory", "rest")]
        if unknown:
            raise R.Refused(f"--only {args.only}: no run named {', '.join(unknown)} (idle, speed, memory, rest).")
        runs = [x for x in runs + ["rest"] if x in wanted]
        runs = list(dict.fromkeys(runs))
    return runs


def machine() -> dict:
    out = {"cpus": os.cpu_count()}
    try:
        with open("/proc/meminfo") as f:
            total = next(int(line.split()[1]) for line in f if line.startswith("MemTotal:"))
        out["memory_gb"] = round(total / 1048576, 1)
    except (OSError, StopIteration, ValueError):
        pass
    try:
        with open("/proc/cpuinfo") as f:
            out["processor"] = next((line.split(":", 1)[1].strip() for line in f if line.startswith("model name")), None)
    except OSError:
        pass
    return out


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0], formatter_class=argparse.RawDescriptionHelpFormatter,
                                     epilog="docs/benchmarks.md says what each number means and how to compare two runs.")
    parser.add_argument("out", nargs="?", help="the result folder (new, empty, or one a benchmark made; never inside a git work tree)")
    parser.add_argument("--size", choices=sorted(SIZES), default="medium", help="what the profile adds to the demo's own life (default: medium)")
    for name in ("mails", "tasks", "contacts", "notes", "events"):
        parser.add_argument(f"--{name}", type=int, metavar="N", help=f"{name} added, in place of the size's")
    parser.add_argument("--light-mail", action="store_true", help="light messages (some 250 bytes) rather than full ones (some 15 kB)")
    parser.add_argument("--app", metavar="PATH", help="the window to measure (default: the installed sioul-app)")
    parser.add_argument("--repeat", type=int, default=1, metavar="N", help="the speed run N times; medians with their least and most (default: 1)")
    parser.add_argument("--only", metavar="RUNS", help="these runs alone, among idle, speed, memory and rest (comma between)")
    parser.add_argument("--rest-long", action="store_true", help="the step list \"rest\" too: some twenty minutes at rest, shown and hidden")
    parser.add_argument("--language", choices=("en", "fr"), default="en", help="the profile's and the window's language (default: en)")
    parser.add_argument("--hour", type=int, metavar="H", help="this hour of a weekday rather than the afternoon (tools/demo/moment.py)")
    parser.add_argument("--as-now", action="store_true", help="this moment as it is, in this computer's zone, when no weekday is close enough")
    parser.add_argument("--dry-run", action="store_true", help="say what would run, start nothing")
    parser.add_argument("--self-test", action="store_true", help="check the readings, the plan and the refusals, start nothing")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return 0
    if not args.out:
        parser.error("OUT, the result folder, is needed")
    if args.repeat < 1:
        parser.error("--repeat is 1 or more")
    try:
        check_system()
        app = find_program(args.app)
        runs = plan_of(args)
        counts = counts_of(args)
        now, zone = the_moment(args)
        out = pathlib.Path(args.out).expanduser().resolve()
        tree = R.inside_a_work_tree(out)
        if tree is not None:
            raise R.Refused(f"{out} is inside the git work tree {tree}: results are kept out of every repository (this one is public). Name a folder elsewhere.")
        need = estimate_bytes(counts, args.light_mail)
        free = shutil.disk_usage(next(p for p in [out, *out.parents] if p.exists())).free
        if free - need < 1 << 30:
            raise R.Refused(f"the profile takes about {need / 1e6:.0f} MB and {free / 1e9:.1f} GB are free where {out} is: less than 1 GB would be left. "
                            "Name a folder on another disk, or a smaller --size.")
        binds = libraries_under_home(app)
        R.say(TOOL, f"the program: {app}; the runs: {', '.join(runs)} (speed ×{args.repeat}); the profile: {args.size} {counts}, about {need / 1e6:.0f} MB; "
                    f"the moment: {now}{' (TZ=' + zone + ')' if zone else ''}")
        if args.dry_run:
            command = sandbox_command(app, out / "profile", out, "/tmp/sioul-run.XXXXXX", binds, LIMITS["speed"])
            print("Would make the profile with tools/demo/make-demo.py in", out / "profile")
            print("Would start, for each run (here \"speed\"):")
            print("  " + shlex.join(command))
            print("with SIOUL_DEMO=1 SIOUL_GRAB_STEPS=<run> QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software, and nothing else of this session.")
            return 0
        out = R.prepare_folder(out, TOOL)
        r = R.Results("computer")
        R.say(TOOL, "reading the program (its version, and into the file cache)")
        build = r.facts["build"] = the_build(app)
        if build["test_features"]:
            r.note(f"The program was built with the tests' features ({', '.join(build['test_features'])}): a release build's figures differ.")
        if not build["described"]:
            r.note("The program's version was not found in it: say which build it is beside the results.")
        r.facts["machine"].update(machine())
        R.say(TOOL, "making the profile")
        profile = make_profile(out, counts, args, now)
        r.facts["profile"] = {"size": args.size if not any(getattr(args, n) is not None for n in SIZES["demo"]) else "custom", "added": counts,
                              "mail_shape": "light messages" if args.light_mail else "full messages", "moment": now, "zone": zone, "as_now": args.as_now,
                              "language": args.language, "counts": profile_counts(profile)}
        found: dict = {}
        stopped = None
        try:
            measure(runs, args, app, profile, out, zone, binds, r, found)
        except (R.Refused, KeyboardInterrupt) as why:
            stopped = why
            r.note("Stopped before its end: " + (str(why) if isinstance(why, R.Refused) else "by the keyboard") + ". The figures below are those of the runs done.")
        if runs[0] != "idle":
            r.note(f"No idle run first: the first start on the new profile is the {runs[0]} run's.")
        metrics(r, found)
        text = summary(r, found)
        r.details = found
        r.write(out, text)
        print(text)
        R.say(TOOL, f"results in {out}")
        if isinstance(stopped, KeyboardInterrupt):
            return 130
        return 1 if stopped else 0
    except R.Refused as refused:
        R.say(TOOL, str(refused))
        return 1
    except subprocess.CalledProcessError as failed:
        R.say(TOOL, f"a step failed: {' '.join(map(str, failed.cmd))} ended with status {failed.returncode}.")
        return 1
    except KeyboardInterrupt:
        R.say(TOOL, "stopped by the keyboard; the window, if any, was stopped with it.")
        return 130


def measure(runs, args, app, profile, out, zone, binds, r, found) -> None:
    """Each run in turn, its findings kept in `found` as they come, and its
    samples and lines in `r` even when it stops before its end."""
    for name in runs:
        repeats = args.repeat if name == "speed" else 1
        for i in range(repeats):
            label = name if repeats == 1 else f"{name}-{i + 1}"
            R.say(TOOL, f"starting the window: {label} (at most {LIMITS[name] // 60} minutes)")
            window = Window(label, name, app, profile, out, zone, args.language, binds)
            try:
                outcome = {"idle": run_idle, "speed": run_speed, "memory": run_memory, "rest": run_rest}[name](window)
            finally:
                r.samples += [{k: v for k, v in sample.items() if k != "per_thread"} for sample in window.samples]
                r.lines += window.lines
            if name == "speed":
                found.setdefault("speed", []).append(outcome)
            else:
                found[name] = outcome
            found.setdefault("starts", []).append(outcome["start"])
            if window.note:
                r.note(f"{label}: {window.note}.")
            R.say(TOOL, f"{label}: done in {window.samples[-1]['t'] if window.samples else 0:.0f} s, {len(window.lines)} timing lines read")


# --- Self-test ----------------------------------------------------------------

def self_test() -> None:
    """The plan, the refusals and the sandbox's command, checked without
    starting the window; the readings of /proc on this very process."""
    class Args:
        size, mails, tasks, contacts, notes, events, light_mail, only, rest_long = "medium", None, 7, None, None, None, False, None, False
    args = Args()
    assert counts_of(args) == {"mails": 5000, "tasks": 7, "contacts": 1000, "notes": 1500, "events": 2000}
    assert plan_of(args) == ["idle", "speed", "memory"]
    args.only = "speed,idle"
    assert plan_of(args) == ["idle", "speed"]
    args.only = "rest"
    assert plan_of(args) == ["rest"]
    args.only = "fast"
    try:
        plan_of(args)
        raise AssertionError("an unknown run was taken")
    except R.Refused:
        pass
    assert estimate_bytes(SIZES["demo"], False) == 4_000_000
    assert estimate_bytes({"mails": 10, "tasks": 0, "contacts": 0, "notes": 0, "events": 0}, True) == 4_000_000 + 10 * 4096
    # The sandbox: the home hidden, no network, the profile as /home/demo, the program read-only, nothing of the session.
    command = sandbox_command(pathlib.Path("/usr/bin/sioul-app"), pathlib.Path("/x/profile"), pathlib.Path("/x"), "/tmp/sioul-run.1", ["/home/u/Qt/lib"], 300)
    joined = " ".join(command)
    for part in ("--unshare-net", "--tmpfs /home", "--dev /dev", "--ro-bind /usr/bin/sioul-app /usr/bin/sioul-app", "--ro-bind /home/u/Qt/lib /home/u/Qt/lib",
                 "--bind /x/profile/config /home/demo/.config", "--bind /x/profile/notes /home/demo/Notes", "timeout --foreground 300 dbus-run-session"):
        assert part in joined, part
    assert command.index("--tmpfs") < command.index("--ro-bind"), "the home is hidden before anything is bound into it"
    env = window_environment("idle", pathlib.Path("/x/runs/idle"), "/tmp/sioul-run.1", "DEMO-02", "fr")
    assert env["SIOUL_DEMO"] == "1" and env["SIOUL_STORE_COUNTS"] == "1" and env["LANG"] == "fr_FR.UTF-8" and env["TZ"] == "DEMO-02"
    assert "DISPLAY" not in env and "WAYLAND_DISPLAY" not in env and "DBUS_SESSION_BUS_ADDRESS" not in env
    assert "SIOUL_STORE_COUNTS" not in window_environment("speed", pathlib.Path("/x"), "/tmp/r", "", "en")
    # The acts' metrics, by their words in main.qml's speedSteps.
    assert act_metric("Tasks, made") == ("view.tasks.first_ms", "Tasks, first opening, to its first frame")
    assert act_metric("Porch, a third time")[0] == "view.porch.third_ms"
    assert act_metric("Mailbox, a message opened")[0] == "act.mailbox_message_ms"
    assert act_metric("a view's word kept")[0] == "act.a_view_s_word_kept_ms"
    labels = re.findall(r'timeAct\("([^"]+)"', (REPO / "crates" / "sioul-app" / "qml" / "main.qml").read_text(encoding="utf-8"))
    assert "Tasks, made" in labels and "a task ticked" in labels, "main.qml's speed steps changed their words: update SPEED_VIEWS and act_metric"
    for label in labels:
        view = re.match(r"(\w+), (made|again|a third time|a message opened)$", label)
        assert view is None or view.group(1) in SPEED_VIEWS, f"main.qml times a view this script does not know: {label}"
    qml = (REPO / "crates" / "sioul-app" / "qml" / "main.qml").read_text(encoding="utf-8")
    for moment in MEMORY_MOMENTS:
        assert f'"sioul-memory: {moment}"' in qml or f"sioul-memory: {moment}" in qml, f"main.qml's memory steps no longer mark {moment}"
    for moment in REST_MOMENTS:
        assert f'grabber.rested("{moment}")' in qml, f"main.qml's rest steps no longer mark {moment}"
    assert '"sioul-idle: begin"' in qml and '"sioul-idle: end"' in qml
    # /proc read on this process itself: its figures are there and sane.
    reading = proc_reading(os.getpid(), wakes=True)
    assert reading and reading["rss_mb"] > 0 and reading["threads"] >= 1 and reading["per_thread"], reading
    kinds = by_kind(os.getpid())
    assert kinds and any(k in kinds for k in ("heap", "anonymous")), kinds
    a = {"t": 0.0, "cpu_ticks": 0, "wakes": 0, "per_thread": {"main": [0, 0]}}
    b = {"t": 10.0, "cpu_ticks": HZ, "wakes": 50, "per_thread": {"main": [HZ, 50]}}
    assert cpu_between(a, b) == {"from": 0.0, "seconds": 10.0, "cpu_pct": 10.0, "wakes_per_s": 5.0}
    assert busiest_threads(a, b) == [{"name": "main", "cpu_pct": 10.0, "wakes_per_s": 5.0}]
    # A program that is not there, and a result folder inside this repository, are refused.
    try:
        find_program("/nonexistent/sioul-app")
        raise AssertionError("a missing program was taken")
    except R.Refused:
        pass
    assert R.inside_a_work_tree(REPO / "tools") is not None
    # The summary and the metrics from invented findings.
    r = R.Results("computer")
    r.facts.update(build={"program": "/usr/bin/sioul-app", "described": "0.6.1 (0123456789ab)", "test_features": []},
                   profile={"size": "medium", "mail_shape": "full messages", "moment": "2026-12-23T14:05:00+02:00", "counts": {"messages": 5100, "tasks": 530, "events": 2040, "contacts": 1015, "notes": 1530}})
    found = {"idle": {"start": {"first_frame": 1200, "the Porch drawn": 1500, "start": 40}, "minutes": [{"cpu_pct": 30.0}, {"cpu_pct": 2.0}], "measured": {
                "cpu_pct": 0.2, "wakes_per_s": 12.0, "written_bytes": 4096, "busiest": [{"name": "main", "cpu_pct": 0.1, "wakes_per_s": 5.0}],
                "store": {"calls": {"route": [100, 2], "read opened": [3, 1]}, "busiest": {"main": 90}, "writes": {}}}},
             "speed": [{"start": {"first_frame": 800, "the Porch drawn": 900}, "acts": {"Tasks, made": {"frame_ms": 120, "memory": {"pss_mb": 200.0, "rss_mb": 250.0}},
                                                                                       "Tasks, again": {"frame_ms": 30}, "a task ticked": {"frame_ms": 20}}},
                       {"start": {"first_frame": 840}, "acts": {"Tasks, made": {"frame_ms": 100}}}],
             "memory": {"start": {"first_frame": 820}, "moments": {"rest": {"pss_mb": 150.0, "uss_mb": 140.0, "rss_mb": 200.0, "heap_mb": 20.0, "anonymous_mb": 60.0, "js_heap_mb": 8.0}},
                        "made": {"ContactsPage.qml": 50}, "own_lines": [{"heap_used": 90.0, "heap_free": 10.0}], "peak_rss_mb": 300.0}}
    found["starts"] = [found["idle"]["start"]] + [s["start"] for s in found["speed"]] + [found["memory"]["start"]]
    metrics(r, found)
    assert r.metrics["start.first.first_frame_ms"]["value"] == 1200.0
    assert r.metrics["start.later.first_frame_ms"] == {"value": 820.0, "unit": "ms", "words": "The first frame, a later start", "spread": [800.0, 840.0]}, r.metrics["start.later.first_frame_ms"]
    assert r.metrics["view.tasks.first_ms"]["value"] == 110.0 and r.metrics["store.read_opened"]["value"] == 3.0
    assert r.metrics["page.ContactsPage.made_ms"]["value"] == 50.0 and r.metrics["memory.rest.js_heap_mb"]["value"] == 8.0
    text = summary(r, found)
    assert "| Tasks | 110 ms | 30 ms | 200.0 MB / 250.0 MB |" in text, text
    print("computer.py: self-test passed")


if __name__ == "__main__":
    sys.exit(main())
