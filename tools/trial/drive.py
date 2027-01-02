#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
"""The steps of an extension's trial, inside its sandbox (tools/trial/extension.sh, which alone starts it).

It keeps the stand-in's sign-in in the sandbox's keyring, starts Sioul's window off screen once to seal
the profile, then goes through the steps of the stand-in's trial.toml: each sets a scenario, starts the
window, waits for what the step names, closes the window and runs the stand-in's checks. It waits for a
state (the extension's record, its log), never for a fixed time, and says in one line why a step
stopped. What it said is kept in OUT/report.txt, the window's own words in OUT/window.log.

trial.toml:
    id = "service"                      the extension's id, as its manifest says it
    host = "service.example"            the service's name, which leads to the stand-in
    server = ["python3", "server.py", "--cert", "{cert}", "--key", "{key}", …]    also {journal}, {scenario}
    secret = '{"t":"…"}'                what the extension keeps in the keyring once signed in
    check = ["python3", "check.py"]     run after each step, the step's name after it, with TRIAL_* set
    contacts = { set = "…", cards = "cards" }    its set of contacts, and the cards there before
    [[step]]
    name = "first"
    scenario = "plain"                  written for the stand-in: a name, or a table written as JSON
    until = "settled"                   its last run ended and nothing more is to hand; or "ran", one run ended
    minutes = 25                        the most it may take
"""
import argparse
import datetime
import json
import os
import pathlib
import signal
import subprocess
import sys
import time
import tomllib


class Stopped(Exception):
    pass


class Trial:
    def __init__(self, programs, standin, out):
        self.sioul, self.window_program = programs / "sioul", programs / "sioul-app"
        self.standin, self.out = standin, out
        self.trial = tomllib.loads((standin / "trial.toml").read_text(encoding="utf-8"))
        self.id = self.trial.get("id")
        if not self.id:
            sys.exit("drive.py: trial.toml names no id: the extension's, as its manifest says it")
        self.window = None
        self.failed = 0

    def say(self, line):
        line = f"{datetime.datetime.now():%H:%M:%S} {line}"
        print(line, flush=True)
        with (self.out / "report.txt").open("a", encoding="utf-8") as report:
            report.write(line + "\n")

    # --- the keyring, and what Sioul keeps

    def keyring(self):
        opened = subprocess.run(["gnome-keyring-daemon", "--unlock", "--components=secrets"], input=b"trial", capture_output=True)
        if opened.returncode:
            raise Stopped(f"the sandbox's keyring did not open: {opened.stderr.decode(errors='replace').strip()}")
        kept = self.trial["secret"].encode()
        named = ["target", "default", "service", "sioul", "username", f"extension {self.id}"]
        for _ in range(20):
            stored = subprocess.run(["secret-tool", "store", "--label=trial", *named], input=kept, capture_output=True)
            if stored.returncode == 0:
                break
            time.sleep(0.5)
        if subprocess.run(["secret-tool", "lookup", *named], capture_output=True).stdout != kept:
            raise Stopped("the sandbox's keyring does not give back what it was given")

    def kept(self, path):
        """A file Sioul keeps, through the seal; "" while there is none, never for one that did not read."""
        read = subprocess.run([self.sioul, "store", "cat", path, "--any"], capture_output=True, text=True)
        if read.returncode == 0:
            return read.stdout
        # Listed, or not to be listed: the file is there, or nobody knows.
        listed = subprocess.run([self.sioul, "store", "ls", path, "--any"], capture_output=True, text=True)
        if listed.returncode or listed.stdout.strip():
            raise Stopped(f"{path} did not read: {read.stderr.strip()}")
        return ""

    def record(self):
        try:
            read = tomllib.loads(self.kept("state/extensions.toml"))
        except tomllib.TOMLDecodeError:
            return {}
        return next((one for one in read.get("extension", []) if one["offer"].get("id") == self.id), {})

    # --- the window

    def start(self, **more):
        self.log = (self.out / "window.log").open("a", encoding="utf-8")
        self.log.write(f"\n=== {datetime.datetime.now():%H:%M:%S}\n")
        self.log.flush()
        self.window = subprocess.Popen([self.window_program], stdout=self.log, stderr=subprocess.STDOUT, env={**os.environ, **more}, start_new_session=True)

    def stop(self):
        if self.window is None:
            return
        for sent, wait in ((signal.SIGTERM, 20), (signal.SIGKILL, 5)):
            try:
                os.killpg(self.window.pid, sent)
            except ProcessLookupError:
                break
            try:
                self.window.wait(wait)
                break
            except subprocess.TimeoutExpired:
                continue
        self.window = None
        self.log.close()

    def alive(self):
        if self.window.poll() is not None:
            raise Stopped(f"the window ended by itself (status {self.window.returncode}); its last words are in {self.out / 'window.log'}")

    def seal(self):
        """The first start seals the profile. Its screen asks a person to keep a recovery code; the window's
        own way of taking pictures (SIOUL_GRAB) goes past it, and the window is closed once it is done."""
        self.start(SIOUL_GRAB=str(self.out / "shots"), SIOUL_GRAB_STEPS="tablet")
        for _ in range(180):
            said = (self.out / "window.log").read_text(encoding="utf-8", errors="replace")
            if "is sealed (" in said:
                self.say("the profile is sealed")
                return self.stop()
            if "the sealing stopped" in said or "not sealed" in said:
                break
            self.alive()
            time.sleep(1)
        raise Stopped(f"the profile was not sealed; see {self.out / 'window.log'}")

    # --- the steps

    def step(self, step):
        scenario = step.get("scenario", "plain")
        (self.out / "scenario").write_text(scenario if isinstance(scenario, str) else json.dumps(scenario), encoding="utf-8")
        before = self.record().get("last_run", 0)
        began, most = time.time(), step.get("minutes", 5) * 60
        self.say(f"step {step['name']}")
        self.start()
        until, runs, last = step.get("until", "ran"), 0, before
        while True:
            time.sleep(5)
            self.alive()
            record = self.record()
            if record.get("last_run", 0) > last:
                last, runs = record["last_run"], runs + 1
                self.say(f"  run {runs}: {record.get('problem') or 'no problem'}, {(record.get('invoices') or {}).get('kept', 0)} invoices kept, {len(record.get('wanted', []))} files asked next, {'more to hand' if record.get('more') else 'nothing more to hand'}")
            if last > before and (until == "ran" or not record.get("more")):
                break
            if time.time() - began > most:
                raise Stopped(f"step {step['name']}: not {until} after {step.get('minutes', 5)} minutes ({runs} runs; last problem: {record.get('problem') or 'none'} {record.get('detail', '')})")
        self.stop()
        # What Sioul keeps of the extension, in clear for whoever reads the trial: everything in it is invented.
        for name, path in (("record", "state/extensions.toml"), ("log", f"state/extensions/{self.id}.log")):
            (self.out / f"{step['name']}.{name}").write_text(self.kept(path), encoding="utf-8")
        checked = subprocess.run([*self.trial["check"], step["name"]], cwd=self.standin, text=True, capture_output=True, env={
            **os.environ, "TRIAL_SIOUL": str(self.sioul), "TRIAL_OUT": str(self.out), "TRIAL_ID": self.id, "TRIAL_BEFORE": str(before)})
        for line in (checked.stdout + checked.stderr).splitlines():
            self.say("  " + line)
        if checked.returncode:
            self.failed += 1

    def go(self):
        asked = os.environ.get("STEPS", "").split()
        known = [step["name"] for step in self.trial["step"]]
        if unknown := set(asked) - set(known):
            raise Stopped(f"no step {', '.join(sorted(unknown))}: {', '.join(known)}")
        self.keyring()
        self.seal()
        for step in self.trial["step"]:
            if not asked or step["name"] in asked:
                self.step(step)
        if os.environ.get("SHOW"):
            self.say("the window on this screen; close it to end")
            self.start(QT_QPA_PLATFORM="wayland", WAYLAND_DISPLAY="wayland-0")
            self.window.wait()


def main():
    about = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    for name in ("--programs", "--standin", "--out"):
        about.add_argument(name, type=pathlib.Path, required=True)
    asked = about.parse_args()
    # Its keyring and its window must never be the session's own.
    if os.environ.get("SIOUL_TRIAL") != "sandbox" or os.environ.get("HOME") != "/home/demo":
        sys.exit("drive.py: only tools/trial/extension.sh starts it, inside its sandbox")
    trial = Trial(asked.programs, asked.standin, asked.out)
    try:
        trial.go()
    except Stopped as why:
        trial.say(f"stopped: {why}")
        trial.failed += 1
    finally:
        trial.stop()
    trial.say("every step and every check passed" if not trial.failed else f"{trial.failed} step(s) not passed")
    sys.exit(1 if trial.failed else 0)


if __name__ == "__main__":
    main()
