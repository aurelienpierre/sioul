#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
#
# Lints the window's QML as one module: the qmldir and types the build
# generated, with the pages beside them, so qmllint knows Sioul's own types.
# Run `cargo build --release -p sioul-app` first. Then checks that words from outside
# are drawn as plain text, never guessed rich (tools/check-plain-text.py).
# Exits with 1 when qmllint warns of anything or a binding does.
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
target=${CARGO_TARGET_DIR:-$repo/target}
# The newest build's types, debug or release: each feature set builds in its own folder.
types=$(ls -t \
    "$target"/{debug,release,trial}/build/sioul-app-*/out/qt-build-utils/qml_modules/com/aurelienpierre/sioul/plugin.qmltypes \
    "$target"/{debug,release,trial}/build/sioul-app/*/out/qt-build-utils/qml_modules/com/aurelienpierre/sioul/plugin.qmltypes \
    2>/dev/null | head -1 || true)
generated=${types%/com/aurelienpierre/sioul/plugin.qmltypes}
if [ -z "$types" ]; then
    echo "Build the window first: cargo build --release -p sioul-app (or without --release)" >&2
    exit 1
fi
lint=$(mktemp -d "${TMPDIR:-/tmp}/lint-qml.XXXX")
trap 'rm -rf "$lint"' EXIT
module=$lint/com/aurelienpierre/sioul
mkdir -p "$module/qml/style" "$module/qml-desktop" "$module/qml/android"
cp "$generated/com/aurelienpierre/sioul/qmldir" "$generated/com/aurelienpierre/sioul/plugin.qmltypes" "$module/"
cp "$repo"/crates/sioul-app/qml/*.qml "$module/qml/"
# Sioul's overrides of the Basic style (cpp/style.cpp).
cp "$repo"/crates/sioul-app/qml/style/*.qml "$module/qml/style/"
# The desktop's own pages (the system tray), apart from what the phone's build reads.
cp "$repo"/crates/sioul-app/qml-desktop/*.qml "$module/qml-desktop/"
# The phone's own pages, which take the place of their namesakes in its build.
cp "$repo"/crates/sioul-app/qml/android/*.qml "$module/qml/android/"
cd "$module"
# Fedora names the Qt 6 tool qmllint-qt6; a bare qmllint may be Qt 5's. QMLLINT names
# another: CI gives the one of the Qt it installed (`$QT_ROOT_DIR/bin/qmllint`).
qmllint=${QMLLINT:-$(command -v qmllint-qt6 || command -v qmllint6 || echo /usr/lib64/qt6/bin/qmllint)}
if ! command -v "$qmllint" > /dev/null; then
    echo "Qt 6's qmllint not found at $qmllint (Fedora: qt6-qtdeclarative-devel; Debian: qt6-declarative-dev-tools); QMLLINT may name it." >&2
    exit 1
fi
echo "lint-qml.sh: $("$qmllint" --version 2>/dev/null || echo "$qmllint") on $types"
status=0
"$qmllint" --max-warnings 0 -I "$lint" qml/*.qml qml/style/*.qml qml-desktop/*.qml || status=$?
"$qmllint" --max-warnings 0 -I "$lint" qml/android/*.qml || status=$?
python3 "$repo/tools/check-plain-text.py" || status=1
python3 "$repo/tools/check-kept-rows.py" || status=1
# A line that starts with "(" right after a call continues that call: JavaScript
# inserts no semicolon there, so `f(x)` then `(a as B).go()` calls what f gave
# back, and qmllint says nothing. Only a condition's own parenthesis (if,
# while, for) or a comment may come before such a line.
joined=$(awk 'FNR == 1 { before = "" }
    before ~ /\)[ \t]*$/ && $0 ~ /^[ \t]*\(/ && before !~ /^[ \t]*(\}[ \t]*)?(else[ \t]+)?(if|while|for)[ \t]*\(/ && before !~ /^[ \t]*\/\// { print FILENAME ":" FNR ": " $0 }
    { before = $0 }' qml/*.qml qml/style/*.qml qml-desktop/*.qml qml/android/*.qml)
if [ -n "$joined" ]; then
    echo "A line that starts with ( continues the call above it: put that step in braces" >&2
    echo "$joined" >&2
    status=1
fi
exit "$status"
