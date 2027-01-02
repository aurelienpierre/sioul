#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
#
# The tests against mail servers of this computer's own (docs/building.md,
# "Testing against a local mail server"), each test alone in folders of its
# own, the servers stopped at the end. Two servers, one after the other:
#   - GreenMail, started from its jar (Java, no container): every greenmail_ test;
#   - Dovecot, when it is installed (Ubuntu's `dovecot-imapd`; its own service
#     need not run): the same tests, and the dovecot_ ones, for what only a
#     server that numbers its changes (CONDSTORE) does.
# Invented mail only; nothing leaves the computer but the jar's download,
# checked by its SHA-256 and kept in target/.
#
#     tools/mail-server-tests.sh [a test's whole name…]      by default, every one
#
# SIOUL_GREENMAIL_JAR=<file> takes a jar already there. A server already on
# port 3993 (the container) is used as it is, alone.
set -euo pipefail
cd "$(dirname "$0")/.."

version=2.1.8
sha=332bfed79603101308927a951c4b56e89798edf614ed354a927ac9099e8ab4e4
work=$(mktemp -d)
server=
stop_server() {
    if [ -n "$server" ]; then
        kill "$server" 2> /dev/null || true
        wait "$server" 2> /dev/null || true
        server=
    fi
}
trap 'stop_server; rm -rf "$work"' EXIT

listening() { (exec 3<> /dev/tcp/127.0.0.1/3993) 2> /dev/null; }

# started NAME LOG: waits until the server started answers.
started() {
    for _ in $(seq 60); do
        if listening; then return; fi
        sleep 0.5
    done
    cat "$2"
    echo "$1 does not answer on port 3993"
    exit 1
}

greenmail() {
    local jar=${SIOUL_GREENMAIL_JAR:-target/greenmail-standalone-$version.jar}
    if [ ! -f "$jar" ]; then
        mkdir -p "$(dirname "$jar")"
        curl -sSfL --retry 3 -o "$jar.part" "https://repo1.maven.org/maven2/com/icegreen/greenmail-standalone/$version/greenmail-standalone-$version.jar"
        mv "$jar.part" "$jar"
    fi
    echo "$sha  $jar" | sha256sum --check --quiet
    java -Dgreenmail.setup.test.all -Dgreenmail.hostname=127.0.0.1 -Dgreenmail.auth.disabled -jar "$jar" > "$work/greenmail.log" 2>&1 &
    server=$!
    started GreenMail "$work/greenmail.log"
}

# Dovecot as this person, in the work folder: any login, a certificate of its own.
dovecot_here() {
    local at="$work/dovecot" user group
    user=$(id -un) group=$(id -gn)
    mkdir -p "$at/run" "$at/state" "$at/mail"
    openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj /CN=localhost -keyout "$at/key.pem" -out "$at/cert.pem" 2> /dev/null
    cat > "$at/dovecot.conf" << CONF
base_dir = $at/run
state_dir = $at/state
log_path = $at/log
protocols = imap
listen = 127.0.0.1
default_internal_user = $user
default_internal_group = $group
default_login_user = $user
first_valid_uid = 0
ssl = required
ssl_cert = <$at/cert.pem
ssl_key = <$at/key.pem
mail_location = maildir:$at/mail/%u
passdb {
  driver = static
  args = nopassword=y
}
userdb {
  driver = static
  args = uid=$(id -u) gid=$(id -g) home=$at/mail/%u
}
service anvil {
  chroot =
}
service imap-login {
  chroot =
  inet_listener imap {
    port = 0
  }
  inet_listener imaps {
    port = 3993
    ssl = yes
  }
}
CONF
    "$dovecot" -F -c "$at/dovecot.conf" > "$at/out" 2>&1 &
    server=$!
    touch "$at/log"
    started Dovecot "$at/log"
}

# sioul-sync alone: the feature never goes into a program (docs/rust.md). No keyring asked.
cargo test --profile=fast --locked -p sioul-sync --features insecure-test-tls,no-keyring --lib --no-run 2>&1 | tee "$work/build.log"
program=$(realpath "$(sed -n 's/^ *Executable unittests src.lib\.rs (\(.*\))$/\1/p' "$work/build.log" | tail -n 1)")
run() { (cd crates/sioul-sync && "$program" "$@"); }

failed=0
# against NAME FILTER…: the tests asked, else those whose names hold a filter.
against() {
    local name=$1 tests=() found=()
    shift
    if [ ${#asked[@]} -gt 0 ]; then
        # `--exact` with a name no test has is a success: each name is looked for first.
        for test in "${asked[@]}"; do
            run --list --ignored --exact "$test" | grep ': test$' > /dev/null || { echo "No test named $test"; exit 1; }
        done
        tests=("${asked[@]}")
    else
        for filter in "$@"; do
            mapfile -t found < <(run --list --ignored "$filter" | sed -n 's/: test$//p')
            if [ ${#found[@]} -eq 0 ]; then
                echo "No test $filter found for $name"
                exit 1
            fi
            tests+=("${found[@]}")
        done
    fi
    for test in "${tests[@]}"; do
        echo "== $name: $test"
        folders=$(mktemp -d "$work/xdg.XXXXXX")
        for folder in config data state cache; do
            mkdir "$folders/$folder"
            echo "A folder made for Sioul's tests." > "$folders/$folder/.sioul-stand-in"
        done
        XDG_CONFIG_HOME=$folders/config XDG_DATA_HOME=$folders/data XDG_STATE_HOME=$folders/state XDG_CACHE_HOME=$folders/cache \
            SIOUL_TEST_INSECURE_TLS=1 SIOUL_TEST_PASSWORD=any run --ignored --exact "$test" || failed=1
    done
}

asked=("$@")
if listening; then
    against "the server on port 3993" greenmail_
    exit $failed
fi
greenmail
against GreenMail greenmail_
stop_server
dovecot=$(command -v dovecot || ls /usr/sbin/dovecot 2> /dev/null || true)
if [ "$(id -u)" -eq 0 ]; then
    echo "Dovecot is not started as root: its tests not run"
elif [ -n "$dovecot" ]; then
    dovecot_here
    against Dovecot greenmail_ dovecot_
else
    echo "Dovecot is not installed: its tests not run"
fi
exit $failed
