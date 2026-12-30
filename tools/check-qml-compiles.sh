#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
#
# Every QML file of the window through qmlcachegen, as the build does
# (cxx-qt-build), in seconds and with nothing built: what stops the build there
# (a name declared twice, a word misplaced) is said here, by its line.
#
#     tools/check-qml-compiles.sh
#
# QMLCACHEGEN names Qt 6's qmlcachegen; else the one of the Qt 6 found: the
# system's, or that of a PySide6 installed by pip. With none, it says so and
# checks nothing: the build will.
set -euo pipefail

cd "$(dirname "$0")/../crates/sioul-app"
export LC_ALL=C.UTF-8
tool=${QMLCACHEGEN:-}
if [ -z "$tool" ]; then
    for path in /usr/lib64/qt6/libexec/qmlcachegen /usr/lib/qt6/libexec/qmlcachegen \
        "$(python3 -c 'import importlib.util as u; s = u.find_spec("PySide6"); print(s.submodule_search_locations[0] if s else "")' 2>/dev/null)/Qt/libexec/qmlcachegen"; do
        [ -x "$path" ] && tool=$path && break
    done
fi
if [ -z "$tool" ]; then
    echo "check-qml-compiles: no Qt 6 qmlcachegen here (QMLCACHEGEN may name it): nothing checked." >&2
    exit 0
fi

out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
export tool out
# One output a file: xargs' children share nothing.
find qml qml-desktop -name '*.qml' -print0 | xargs -0 -P "$(nproc)" -I{} bash -c \
    'n=${1//\//_}; "$tool" --only-bytecode -o "$out/$n.qmlc" "$1" > "$out/$n.said" 2>&1 || { cat "$out/$n.said" >&2; exit 1; }' _ {} \
    || { echo "check-qml-compiles: the build would stop on the files above." >&2; exit 1; }
