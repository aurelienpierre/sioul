#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
#
# Sioul's window on a fresh demo profile, in a sandbox, going through one of
# its step lists: the one way to start the window for a check.
#
#     tools/demo/run.sh [--release|--trial] OUT en|fr STEPS [phone]
#     tools/demo/run.sh [--release|--trial] OUT en|fr tablet
#
# OUT receives the demo profile, made anew by make-demo.py (OUT/profile), and
# the pictures and the window's log (OUT/shots/, OUT/shots/log): those two are
# emptied first, nothing else in OUT is touched. STEPS names a step list of the window (SIOUL_GRAB_STEPS;
# main.qml's `grabber.steps`): "pages" and "demo" take a picture of each
# page, others act in the window, take their pictures and say what they did
# in the log. Which lists this build allows is `grab_steps` in
# crates/sioul-app/src/backend.rs; any other runs "pages". "phone" gives the
# window a phone's size and layout (SIOUL_GRAB_PHONE). "tablet" as STEPS takes
# each page at a tablet's 1280 by 800, the device a tablet (SIOUL_DEVICE_KIND),
# without the window's own title bar and with touch, as on Android: a
# computer's layout, since the room decides it (docs/android.md, "Tablets"). --release runs
# target/release/sioul-app rather than target/debug/sioul-app, --trial the one of
# tools/try-window.sh, its pages read from the folder SIOUL_QML when that is set;
# build it first. CARGO_TARGET_DIR, when set, stands for target.
# RUN_HOUR=19 shows 19:xx on a weekday rather than the afternoon (moment.py).
# SCENARIO=NAME writes a scenario of tests/life/ at its start into the profile's list Home
# (make-demo.py --scenario; docs/building.md, "Scenarios of a life") and prints what to do.
# SHOW=1 opens the window on this screen (Wayland), still in the sandbox, to click through
# it; STEPS is then not used, and the window runs until it is closed.
# SEALED=1 seals the demo profile at the window's start under the tests' key
# (SIOUL_TEST_STORE_KEY; a build with `--features sioul-sync/test-store-key`,
# else it stays in clear). "window-reads" on it is the check that the window's
# thread decrypts nothing during a page switch, a message opened or a tick, and
# writes, asks the disk and calls the keyring only where main.qml's allow-list
# (`windowAllowed`) still lets it (docs/store.md, "Threads"): it fails when the
# window says it did.
#
# The sandbox, bubblewrap's (no bwrap, no run):
# - the real home out of reach (a tmpfs on /home), the profile mounted as the
#   home of a user "demo", the repository read-only;
# - no network (a network namespace of its own), and SIOUL_DEMO=1, which keeps
#   Sioul from fetching or sending anything by itself;
# - no display (DISPLAY and WAYLAND_DISPLAY unset; offscreen, software
#   rendering), a D-Bus session of its own (dbus-run-session), whose bus
#   stands in for the system's too (DBUS_SYSTEM_BUS_ADDRESS, the system's own
#   socket folder /run/dbus hidden): nothing in the window reads the session
#   or the system of whoever runs it (logind's lock and idle hints), a runtime
#   folder of its own (/tmp/sioul-run.*, removed after: a short path, since a
#   socket's path holds 108 bytes at most, and past them Qt's audio waited
#   half a minute at each step), and the session's own runtime folder hidden
#   (its bus, its Wayland and audio sockets);
# - the profile's fonts, Noto Sans and Hack (fonts.conf), the light theme (DEMO_THEME=dark for the dark one), a
#   test password standing in for the keyring;
# - 400 seconds at most (TIMEOUT=seconds for a longer list, such as "tour").
# Afterwards it prints the log's lines from QML and its errors, and the
# pictures taken. Exits with 1 when the window ended badly (a crash, or
# stopped at its time) or its log holds a script error (TypeError,
# ReferenceError).
set -euo pipefail

usage="usage: tools/demo/run.sh [--release|--trial] OUT en|fr STEPS [phone]"
build=debug
case "${1:-}" in
    --release) build=release; shift ;;
    --trial) build=trial; shift ;;
esac
if [[ $# -lt 3 || $# -gt 4 || ( $# -eq 4 && "$4" != "phone" ) ]]; then
    echo "$usage" >&2
    exit 2
fi
out=$1 language=$2 steps=$3 phone=${4:-}
limit=${TIMEOUT:-400}
[[ $limit =~ ^[0-9]+$ ]] || { echo "run.sh: TIMEOUT is a number of seconds" >&2; exit 2; }
case "$language" in
    en) locale=en_US.UTF-8 ;;
    fr) locale=fr_FR.UTF-8 ;;
    *) echo "$usage" >&2; exit 2 ;;
esac

repo=$(cd "$(dirname "$0")/../.." && pwd)
made=${CARGO_TARGET_DIR:-$repo/target}
app="$made/$build/sioul-app"
if ! command -v bwrap > /dev/null; then
    echo "run.sh: bubblewrap (bwrap) is needed: the window runs only in its sandbox (Fedora, Debian, Arch: bubblewrap)." >&2
    exit 1
fi
if [[ ! -x "$app" ]]; then
    case "$build" in
        debug) how="CARGO_INCREMENTAL=0 cargo build -p sioul-app" ;;
        release) how="CARGO_INCREMENTAL=0 cargo build --release -p sioul-app" ;;
        trial) how="tools/try-window.sh --build" ;;
    esac
    echo "run.sh: no $app: build it first ($how)." >&2
    exit 1
fi
# A checkout's target may be elsewhere (CARGO_TARGET_DIR), or a link to a folder
# elsewhere (a worktree's own build folder, under the home the sandbox hides):
# that folder is bound too, read-only, so that the program is found inside.
built=()
if [[ -L "$made" || -n "${CARGO_TARGET_DIR:-}" ]]; then
    target=$(readlink -f "$made")
    app="$target/$build/sioul-app"
    built=(--ro-bind "$target" "$target")
fi

read -r now zone < <(python3 "$repo/tools/demo/moment.py" ${RUN_HOUR:+--hour "$RUN_HOUR"})
if [[ "$now" == none ]]; then
    echo "run.sh: no weekday is within a day of now at that hour (Saturday 16:00 to Sunday 10:00, UTC, for 14:00): try again later, or another RUN_HOUR." >&2
    exit 1
fi

mkdir -p "$out"
out=$(cd "$out" && pwd)
profile="$out/profile"
shots="$out/shots"
rm -rf "$profile" "$shots"
mkdir -p "$shots"
# A runtime folder of its own: Sioul keeps one window per profile through a
# socket there, and every demo profile is the same /home/demo, so runs side by
# side would hand over to each other and the second would take no pictures.
runtime=$(mktemp -d /tmp/sioul-run.XXXXXX)
trap 'rm -rf "$runtime"' EXIT
home=/home/demo
# SCENARIO=NAME: a scenario of tests/life/ written at its start in the list Home (make-demo.py --scenario);
# what to do moment by moment is printed and kept in OUT/scenario.txt.
if [[ -n "${SCENARIO:-}" ]]; then
    if ! python3 "$repo/tools/demo/make-demo.py" --into "$profile" --now "$now" --language "$language" --notes-at "$home/Notes" --scenario "$SCENARIO" > "$out/scenario.txt"; then
        echo "run.sh: the demo profile with the scenario “$SCENARIO” could not be made (above); python3 tools/demo/life.py list names the scenarios." >&2
        exit 1
    fi
    tail -n +2 "$out/scenario.txt"
else
    python3 "$repo/tools/demo/make-demo.py" --into "$profile" --now "$now" --language "$language" --notes-at "$home/Notes" > /dev/null
fi
# Papers' and letters' folders (none in a profile of the old layout: SIOUL_DEMO_OLD_LAYOUT).
mkdir -p "$profile/documents"

# COMPUTERNAME: the system's name for this computer, which Sioul reads before /etc/hostname
# (sioul-sync's `lease::host_name`): an invented one, not the machine's.
env=(XDG_RUNTIME_DIR="$runtime" SIOUL_DEMO=1 SIOUL_GRAB="$shots" SIOUL_GRAB_STEPS="$steps" SIOUL_TEST_PASSWORD=x SIOUL_THEME="${DEMO_THEME:-light}"
     FONTCONFIG_FILE="$repo/tools/demo/fonts.conf" QT_FORCE_STDERR_LOGGING=1 QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software
     LANG="$locale" LC_ALL="$locale" TZ="$zone" COMPUTERNAME=noa-laptop)
# SHOW=1: the window on this screen, still in the sandbox (its own D-Bus session, no
# network, the demo profile alone), with no step list, no picture and no time limit, for
# a person to click through (a scenario's moments: SCENARIO above). Wayland only: the
# session's socket alone is bound into the sandbox's runtime folder. Close the window to end.
show=()
if [[ -n "${SHOW:-}" ]]; then
    if [[ -z "${WAYLAND_DISPLAY:-}" || -z "${XDG_RUNTIME_DIR:-}" || ! -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ]]; then
        echo "run.sh: SHOW=1 needs a Wayland session (WAYLAND_DISPLAY, and its socket in XDG_RUNTIME_DIR); none here. Without SHOW the window runs offscreen." >&2
        exit 1
    fi
    show=(--bind "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" "$runtime/wayland-0")
    env=(XDG_RUNTIME_DIR="$runtime" SIOUL_DEMO=1 SIOUL_TEST_PASSWORD=x SIOUL_THEME="${DEMO_THEME:-light}"
         FONTCONFIG_FILE="$repo/tools/demo/fonts.conf" QT_FORCE_STDERR_LOGGING=1 QT_QPA_PLATFORM=wayland WAYLAND_DISPLAY=wayland-0
         LANG="$locale" LC_ALL="$locale" TZ="$zone" COMPUTERNAME=noa-laptop)
    limit=0
fi
if [[ -n "$phone" ]]; then
    env+=(SIOUL_GRAB_PHONE=1)
fi
if [[ "$steps" == "tablet" ]]; then
    env+=(SIOUL_DEVICE_KIND=tablet)
fi
if [[ -n "${SEALED:-}" ]]; then
    env+=(SIOUL_TEST_STORE_KEY=1 SIOUL_STORE_WINDOW=1 QT_LOGGING_RULES="js.info=true;qml.info=true")
fi
# The session's runtime folder (/run/user/<uid>) hidden: its D-Bus, Wayland and audio sockets;
# and the system's bus (/run/dbus): the sandbox's own session bus stands in for it.
hide=()
if [[ -n "${XDG_RUNTIME_DIR:-}" && -d "$XDG_RUNTIME_DIR" ]]; then
    hide=(--tmpfs "$XDG_RUNTIME_DIR")
fi
if [[ -d /run/dbus ]]; then
    hide+=(--tmpfs /run/dbus)
fi
if [[ -n "${SHOW:-}" ]]; then
    echo "run.sh: the window on this screen, in $language, the demo made for $now (TZ=$zone), $build build; close it to end. Its log goes to $shots/log."
else
    echo "run.sh: $steps, in $language, at $now (TZ=$zone), $build build, into $out"
fi
status=0
env -u DISPLAY -u WAYLAND_DISPLAY -u SESSION_MANAGER -u DBUS_SESSION_BUS_ADDRESS \
    bwrap --die-with-parent --unshare-net --dev-bind / / --tmpfs /home "${hide[@]}" --ro-bind "$repo" "$repo" "${built[@]}" \
    --bind "$profile/config" "$home/.config" --bind "$profile/data" "$home/.local/share" \
    --bind "$profile/state" "$home/.local/state" --bind "$profile/cache" "$home/.cache" \
    --bind "$profile/notes" "$home/Notes" --bind "$profile/documents" "$home/Documents" --bind "$out" "$out" --bind "$runtime" "$runtime" "${show[@]}" --chdir "$home" \
    env HOME="$home" XDG_CONFIG_HOME="$home/.config" XDG_DATA_HOME="$home/.local/share" \
        XDG_STATE_HOME="$home/.local/state" XDG_CACHE_HOME="$home/.cache" "${env[@]}" \
        timeout "$limit" dbus-run-session -- sh -c 'DBUS_SYSTEM_BUS_ADDRESS="$DBUS_SESSION_BUS_ADDRESS" exec "$1"' sh "$app" > "$shots/log" 2>&1 || status=$?

grep -E "qml:|TypeError|ReferenceError|OVERFLOW|WIDE|rror" "$shots/log" | grep -v "sioul-perf" | head -40 || true
pictures=$(find "$shots" -name '*.png' | wc -l)
echo "run.sh: $pictures pictures in $shots, the log in $shots/log"
if [[ $status -eq 124 ]]; then
    echo "run.sh: the window was still open after $limit seconds: stopped." >&2
    exit 1
elif [[ $status -ne 0 ]]; then
    echo "run.sh: the window ended with status $status." >&2
    exit 1
fi
if grep -qE "TypeError|ReferenceError" "$shots/log"; then
    echo "run.sh: script errors in the log (above)." >&2
    exit 1
fi
if [[ -n "${SEALED:-}" ]]; then
    grep -E "the window's thread (decrypted|wrote|called the keyring|asked the disk) in|window reads:" "$shots/log" | head -40 || true
fi
if grep -q "window reads: FAILED" "$shots/log"; then
    echo "run.sh: the window's thread decrypted what Sioul keeps, or wrote, asked the disk or called the keyring outside the allow-list, during an act (above)." >&2
    exit 1
fi
# The check passes only when the window said it passed: a run that never reached its end checked nothing.
if [[ "$steps" == "window-reads" ]] && ! grep -q "window reads: none decrypted" "$shots/log"; then
    echo "run.sh: window-reads: the window never said whether its thread decrypted anything (its steps did not reach their end)." >&2
    exit 1
fi
