#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
#
# The window, to try a change by hand: no test run, nothing installed
# (docs/building.md, "Trying the window").
#
#     tools/try-window.sh
#     tools/try-window.sh --build
#     tools/try-window.sh --my-data [sioul-app's own arguments…]
#
# Built with the profile `trial` (Cargo.toml): Sioul's crates little optimised
# and compiled again by parts, what they are made of as in a release. Its pages
# are read from this folder, not from the program (the feature
# `qml-from-folder`): when only a page's QML changed since the last build,
# nothing is built, and the window opens at once. A page added, or Rust or C++
# changed, builds first. `--build` builds whatever changed, and starts nothing.
#
# It opens made-up data, made anew at each start, in a sandbox without network
# (tools/demo/run.sh with SHOW=1: bubblewrap and a Wayland session), beside the
# installed Sioul, open or not. In French when the session is, else in English.
#
# `--my-data` opens the installed Sioul's own profile instead, with the network:
# close that Sioul first. A version not released yet may write that profile in
# a form the installed one does not read, for good.
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd)
cd "$repo"
only_build=no my_data=no
case "${1:-}" in
    --build) only_build=yes; shift ;;
    --my-data) my_data=yes; shift ;;
esac
if [ "$my_data" = no ] && [ $# -gt 0 ]; then
    echo "usage: tools/try-window.sh [--build | --my-data [sioul-app's own arguments…]]" >&2
    exit 2
fi

out=$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
app="$out/trial/sioul-app"
# What the program is made of, its pages aside: anything newer than it?
if [ "$only_build" = yes ] || [ ! -x "$app" ] || [ -n "$(find Cargo.toml Cargo.lock crates third_party website/docs/guide website/po website/i18n.py -newer "$app" -type f ! -path 'crates/sioul-app/qml/*' ! -path 'crates/*/tests/*' -print -quit 2> /dev/null)" ]; then
    cargo build --profile trial -p sioul-app --features qml-from-folder
    touch "$app"
fi
[ "$only_build" = no ] || exit 0
export SIOUL_QML="$repo/crates/sioul-app"
if [ "$my_data" = yes ]; then
    echo "try-window.sh: your own data, in a version not released yet: the installed Sioul may not read afterwards what this one writes."
    exec "$app" "$@"
fi
case "${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}" in fr*) language=fr ;; *) language=en ;; esac
SHOW=1 CARGO_TARGET_DIR="$out" exec "$repo/tools/demo/run.sh" --trial "$out/try-window" "$language" show
