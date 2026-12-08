#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
#
# Prepares a release: tools/release.sh 0.2.5 [--tag]
#
# Sioul's version lives in one place, [workspace.package] in Cargo.toml; every
# crate inherits it. In six steps, each said before it runs:
#   1. checks the version asked (X.Y.Z, above Cargo.toml's) and a clean tree;
#   2. checks this is main, as on GitHub (`git fetch`), and that no tag
#      vX.Y.Z exists here or on GitHub;
#   3. writes the version into [workspace.package] (tools/release-version.py,
#      which reads it back);
#   4. lets Cargo rewrite the lock file's entries for Sioul's own crates
#      (`cargo update --workspace` touches no dependency: never edit
#      Cargo.lock by text, a dependency can share a number) and checks it
#      holds with --locked;
#   5. commits "Release X.Y.Z" (your signing key may ask for its PIN or a touch);
#   6. with --tag, tags that commit vX.Y.Z.
# Nothing is pushed: the last line says the command. Pushing the tag
# (git push origin main vX.Y.Z) starts .github/workflows/release.yml, which
# refuses a tag whose version is not Cargo.toml's. A tag once pushed is never
# moved: a fix after it is the next version.
# When a step fails, the script says which, why when it knows, and what to
# do next (docs/building.md, "Releasing").
set -uo pipefail
cd "$(dirname "$0")/.." || { echo "release.sh: cannot reach the repository's folder." >&2; exit 1; }

step="0/6 (reading the arguments)"
hint="Fix what the line above says and run tools/release.sh again."
stop() {
    trap - ERR
    echo "release.sh stopped at step $step: ${1:-a command above failed (its message is above)}." >&2
    echo "Nothing was pushed. $hint" >&2
    exit 1
}
trap 'stop' ERR
set -e
say() {
    step=$1
    echo "Step $step"
}

version=${1:-}
if ! [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]] || [[ -n ${2:-} && ${2:-} != --tag ]]; then
    trap - ERR
    echo "Usage: tools/release.sh X.Y.Z[-pre] [--tag]" >&2
    exit 2
fi

say "1/6 (checking the version asked and the working tree)"
current=$(python3 tools/release-version.py) || stop "Cargo.toml's version cannot be read"
if [[ $current == "$version" || $(printf '%s\n%s\n' "$current" "$version" | sort -V | tail -n 1) != "$version" ]]; then
    stop "Cargo.toml says $current; the new version must be above it"
fi
if ! git diff --quiet || ! git diff --cached --quiet; then
    hint="Commit or stash your changes, then run it again: the release commit holds the version alone."
    stop "the working tree has changes"
fi

say "2/6 (checking this is main as on GitHub, and that v$version is new)"
hint="Check your network and that 'origin' is GitHub's repository, then run it again."
git fetch --quiet origin main --tags
branch=$(git symbolic-ref --quiet --short HEAD || true)
if [[ $branch != main ]]; then
    hint="Run it on main: git switch main && git pull --ff-only."
    stop "this is '${branch:-a detached HEAD}', not main"
fi
if [[ $(git rev-parse HEAD) != $(git rev-parse origin/main) ]]; then
    hint="Push your commits or pull GitHub's (git pull --ff-only), so that the release commit follows what CI saw."
    stop "main here and main on GitHub differ"
fi
if git rev-parse -q --verify "refs/tags/v$version" > /dev/null || [[ -n $(git ls-remote --tags origin "refs/tags/v$version") ]]; then
    hint="A tag is never moved: choose the next version."
    stop "the tag v$version exists already"
fi

say "3/6 (writing $version into Cargo.toml's [workspace.package])"
hint="Undo with: git checkout Cargo.toml"
python3 tools/release-version.py --set "$version" > /dev/null

say "4/6 (Cargo updates the lock file for Sioul's own crates)"
hint="Cargo needs its index (network). Undo with: git checkout Cargo.toml Cargo.lock"
cargo update --workspace
cargo metadata --locked --format-version 1 > /dev/null

say "5/6 (committing \"Release $version\")"
hint="If your signing key refused (PIN, touch), run it again after: git checkout Cargo.toml Cargo.lock"
git --no-pager diff --stat
git commit -a -m "Release $version"

if [[ ${2:-} == --tag ]]; then
    say "6/6 (tagging the release commit v$version)"
    hint="The release commit is made; undo it with: git reset --hard HEAD~1"
    git tag -a "v$version" -m "Sioul $version"
    echo "Done: the release commit and the tag v$version are made here. Publish with: git push origin main v$version"
else
    echo "Step 6/6 (no tag asked). Done: the release commit is made here. Tag and publish with: git tag -a v$version -m \"Sioul $version\" && git push origin main v$version"
fi
