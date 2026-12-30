#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
#
# The tests against a mail server of this computer's own (docs/building.md,
# "Testing against a local mail server"): GreenMail started from its jar
# (Java, no container), each test run alone in folders of its own, the server
# stopped at the end. Invented mail only; nothing leaves the computer but the
# jar's download, checked by its SHA-256 and kept in target/.
#
#     tools/mail-server-tests.sh [a test's whole name…]      by default, every greenmail_ test
#
# SIOUL_GREENMAIL_JAR=<file> takes a jar already there. A server already on
# port 3993 (the container) is used as it is.
set -euo pipefail
cd "$(dirname "$0")/.."

version=2.1.8
sha=332bfed79603101308927a951c4b56e89798edf614ed354a927ac9099e8ab4e4
work=$(mktemp -d)
server=
stop() {
    if [ -n "$server" ]; then kill "$server" 2> /dev/null || true; fi
    rm -rf "$work"
}
trap stop EXIT

listening() { (exec 3<> /dev/tcp/127.0.0.1/3993) 2> /dev/null; }

if ! listening; then
    jar=${SIOUL_GREENMAIL_JAR:-target/greenmail-standalone-$version.jar}
    if [ ! -f "$jar" ]; then
        mkdir -p "$(dirname "$jar")"
        curl -sSfL --retry 3 -o "$jar.part" "https://repo1.maven.org/maven2/com/icegreen/greenmail-standalone/$version/greenmail-standalone-$version.jar"
        mv "$jar.part" "$jar"
    fi
    echo "$sha  $jar" | sha256sum --check --quiet
    java -Dgreenmail.setup.test.all -Dgreenmail.hostname=127.0.0.1 -Dgreenmail.auth.disabled -jar "$jar" > "$work/server.log" 2>&1 &
    server=$!
    for _ in $(seq 60); do
        if listening; then break; fi
        sleep 0.5
    done
    if ! listening; then
        cat "$work/server.log"
        echo "GreenMail does not answer on port 3993"
        exit 1
    fi
fi

# sioul-sync alone: the feature never goes into a program (docs/rust.md). No keyring asked.
cargo test --profile=fast --locked -p sioul-sync --features insecure-test-tls,no-keyring --lib --no-run 2>&1 | tee "$work/build.log"
program=$(realpath "$(sed -n 's/^ *Executable unittests src.lib\.rs (\(.*\))$/\1/p' "$work/build.log" | tail -n 1)")
run() { (cd crates/sioul-sync && "$program" "$@"); }

if [ $# -gt 0 ]; then
    tests=("$@")
else
    mapfile -t tests < <(run --list --ignored greenmail_ | sed -n 's/: test$//p')
fi
if [ ${#tests[@]} -eq 0 ]; then
    echo "No greenmail_ test found"
    exit 1
fi

failed=0
for test in "${tests[@]}"; do
    echo "== $test"
    folders=$(mktemp -d "$work/xdg.XXXXXX")
    for folder in config data state cache; do
        mkdir "$folders/$folder"
        echo "A folder made for Sioul's tests." > "$folders/$folder/.sioul-stand-in"
    done
    XDG_CONFIG_HOME=$folders/config XDG_DATA_HOME=$folders/data XDG_STATE_HOME=$folders/state XDG_CACHE_HOME=$folders/cache \
        SIOUL_TEST_INSECURE_TLS=1 SIOUL_TEST_PASSWORD=any run --ignored --exact "$test" || failed=1
done
exit $failed
