#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
#
# A program or library about to ship holds no test-only code marker. The
# documentation bundled with the MCP server contains examples of `SIOUL_TEST_`
# variables, and the developers' notes name the marks' prefix; those are
# data, not enabled hooks. Feature-gated code therefore carries an explicit
# mark, `SIOUL_TEST_BUILD_<NAME>: this build …`, and the check looks for the
# whole of it, the words after the name included, which no page quotes (the
# 0.2.5 release stopped on the prefix alone, written in docs/building.md and
# bundled into `sioul`). A release build names none.
# A test run builds with the
# features of the tests, each with its mark: sioul-sync's `no-keyring`, which
# keeps no password (SIOUL_TEST_BUILD_NO_KEYRING), and `insecure-test-tls`,
# which accepts any certificate (SIOUL_TEST_BUILD_INSECURE_TLS); sioul-core's
# `test-hooks`, which sets your addresses and the organizer's door for one
# test's thread (SIOUL_TEST_BUILD_HOOKS), `test-store-key`, the store's fixed
# test key (SIOUL_TEST_BUILD_STORE_KEY), and `stand-in-guard`
# (SIOUL_TEST_BUILD_STAND_IN_GUARD). sioul-core's test
# `every_test_feature_leaves_a_mark_the_shipping_check_finds` fails when a
# crate declares a feature without one;
# and Cargo unifies them into every unit that run builds, the programs
# included: after `cargo test`, `target/release/sioul` and `sioul-app` are
# such programs until the next `cargo build --release` (review of
# 19 October 2026, N1). Every path that ships one runs this on it: the
# packages' workflows, the Flatpak's manifest, tools/install.sh and
# tools/final-pass.sh.
#
#     tools/check-test-marks.sh FILE...
#
# Says each file's marks; exits 1 when a file holds one, 2 when one is
# missing. POSIX sh: it runs in the Flatpak's sandbox and in Git Bash.
set -u
if [ "$#" -eq 0 ]; then
    echo "usage: $0 FILE..." >&2
    exit 2
fi
status=0
for file in "$@"; do
    if [ ! -f "$file" ]; then
        echo "$file: missing" >&2
        status=2
        continue
    fi
    marks=$(grep -a -o 'SIOUL_TEST_BUILD_[A-Z_]*: this build' "$file" | sed 's/: this build$//' | sort | uniq -c | awk '{ printf "%s%s (%s)", (NR > 1 ? ", " : ""), $2, $1 }')
    if [ -n "$marks" ]; then
        echo "$file: built for tests, never to ship: $marks" >&2
        [ "$status" -eq 0 ] && status=1
    else
        echo "$file: no test mark"
    fi
done
exit "$status"
