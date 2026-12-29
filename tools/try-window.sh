#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
#
# The window, to try a change by hand: no test run, nothing installed
# (docs/building.md, "Trying the window").
#
#     tools/try-window.sh [--build] [sioul-app's own arguments…]
#
# Built with the profile `trial` (Cargo.toml): Sioul's crates little optimised
# and compiled again by parts, what they are made of as in a release. Its pages
# are read from this folder, not from the program (the feature
# `qml-from-folder`): when only a page's QML changed since the last build,
# nothing is built, and the window opens at once. A page added, or Rust or C++
# changed, builds first. `--build` builds whatever changed, and starts nothing.
#
# It opens the profile the installed Sioul opens: close that one first. To try
# on made-up data, tools/demo/run.sh (docs/building.md, "Running the window
# for a check").
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd)
cd "$repo"
only_build=no
if [ "${1:-}" = --build ]; then only_build=yes; shift; fi

out=$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
app="$out/trial/sioul-app"
# What the program is made of, its pages aside: anything newer than it?
if [ "$only_build" = yes ] || [ ! -x "$app" ] || [ -n "$(find Cargo.toml Cargo.lock crates third_party website/docs/guide website/po website/i18n.py -newer "$app" -type f ! -path 'crates/sioul-app/qml/*' ! -path 'crates/*/tests/*' -print -quit 2> /dev/null)" ]; then
    cargo build --profile trial -p sioul-app --features qml-from-folder
    touch "$app"
fi
[ "$only_build" = no ] || exit 0
SIOUL_QML="$repo/crates/sioul-app" exec "$app" "$@"
