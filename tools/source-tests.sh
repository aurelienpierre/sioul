#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
#
# The window's tests that read its sources alone, no window started: the one
# frame of its cards and of its dialogs, its shared parts, no long text printed, the phone's safe
# area, the tours' steps. Each is one file with nothing of Sioul's in it: it is
# compiled by itself, in seconds, where `cargo test -p sioul-app` compiles the
# window first. The fast tests run this before anything else.
#
#     tools/source-tests.sh [name…]
#
# `cargo test -p sioul-app --test card_frame` runs the same one, the long way.
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd)
crate="$repo/crates/sioul-app"
out="${CARGO_TARGET_DIR:-$repo/target}/source-tests"
mkdir -p "$out"
[ $# -gt 0 ] || set -- card_frame dialog_frame long_texts safe_area shared_parts tour_steps

compiling=()
for name in "$@"; do
    CARGO_MANIFEST_DIR="$crate" rustc --edition 2024 --test -o "$out/$name" "$crate/tests/$name.rs" &
    compiling+=($!)
done
for one in "${compiling[@]}"; do wait "$one"; done

failed=0
cd "$crate"
for name in "$@"; do
    echo "== $name"
    "$out/$name" || failed=1
done
exit $failed
