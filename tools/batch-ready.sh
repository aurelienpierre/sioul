#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
#
# The batch of changes on this branch is ready: pushes the branch, then starts
# on GitHub, once for all of them, the fast tests and the builds to try
# (docs/building.md, "One build for each batch"). A push alone starts neither.
#
#     tools/batch-ready.sh [--no-builds | --no-tests] [--everything]
#
#   --no-builds    the tests alone: nothing in the batch shows in the window
#   --no-tests     the builds alone: to try the window before the batch is done
#   --everything   every test, whatever changed since the last green run
#
# Nothing starts while a file is not committed, or when a check that reads the
# sources finds something: those take seconds here, a round trip there.
set -euo pipefail

cd "$(dirname "$0")/.."
tests=yes builds=yes everything=false
for option in "$@"; do
    case "$option" in
        --no-builds) builds=no ;;
        --no-tests) tests=no ;;
        --everything) everything=true ;;
        *) sed -n '5,16p' "$0" | sed 's/^# \{0,1\}//' >&2; exit 2 ;;
    esac
done
if [ "$tests$builds" = nono ]; then
    echo "--no-tests with --no-builds leaves nothing to start." >&2
    exit 2
fi

branch=$(git symbolic-ref --quiet --short HEAD) || { echo "No branch here: a run starts on a branch." >&2; exit 1; }
if [ -n "$(git status --porcelain --untracked-files=no)" ]; then
    echo "Not committed yet:" >&2
    git status --short --untracked-files=no >&2
    exit 1
fi

for check in check-messages.py check-store-door.py check-modules.py check-plain-text.py check-kept-rows.py check-word-packs.py "affected-tests.py --check"; do
    # shellcheck disable=SC2086
    python3 tools/$check > /dev/null || { echo "tools/$check found something: run it to read it." >&2; exit 1; }
done
python3 tools/check-places.py >&2 || exit 1
tools/check-qml-compiles.sh > /dev/null || { echo "tools/check-qml-compiles.sh found something: the lines above." >&2; exit 1; }
cargo metadata --locked --no-deps --format-version 1 > /dev/null
tools/source-tests.sh > /dev/null || { echo "tools/source-tests.sh found something: run it to read it." >&2; exit 1; }

git push -u origin "$branch"

# owner/name, from origin's address.
repository=$(git remote get-url origin | sed -E 's#(\.git)?/?$##; s#^.*[/:]([^/:]+/[^/]+)$#\1#')
start() {
    gh api -X POST "repos/$repository/actions/workflows/$1/dispatches" -f ref="$branch" "${@:2}"
    echo "Started: https://github.com/$repository/actions/workflows/$1?query=branch%3A$branch"
}
[ "$tests" = no ] || start fast.yml -f "inputs[everything]=$everything"
[ "$builds" = no ] || start try.yml
