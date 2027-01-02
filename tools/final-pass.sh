#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
#
# The final pass before a commit: what a change could break, from the
# repository alone, each step's log in one folder.
#
#     tools/final-pass.sh [FOLDER]
#
# FOLDER receives the logs (default: a new folder under
# ~/.cache/sioul-final-pass/). In order:
# 1. the JVM checks (android/jvm-checks/run.sh): the phone's Java against what
#    Rust decides, then javadoc, strict; skipped without a JDK or android.jar.
#    Their lines of the calls' log are kept for step 2;
# 2. each crate's tests, in release, one crate at a time, each on a D-Bus
#    session of its own that can start nothing (`dbus-run-session` with a
#    configuration that names no service directory: the system's keyring is
#    never started on it), so that no test reaches the desktop's; then again
#    with no locale set, as CI runs them, on such a bus watched by
#    `dbus-monitor`: a single call to the keyring's service
#    (`org.freedesktop.secrets`) fails the pass (review of 19 October 2026,
#    F11); sioul-core's reads the JVM's lines of the calls' log
#    (SIOUL_CALLS_SAMPLE, calls::tests::java_s_lines_read_here); then the
#    kept keyring session's own test apart, on a bus nobody counts, since it
#    starts a GNOME keyring of its own (step 2b);
# 3. the two programs, in release, after every test run, and no test hook in
#    them (tools/check-test-marks.sh: no SIOUL_TEST_ name at all; a test run
#    leaves them built with the tests' features, which keep no password:
#    review of 19 October 2026, N1);
# 4. every message in every language, and French typography
#    (tools/check-messages.py);
# 5. the QML: words from outside drawn as plain text (tools/check-plain-text.py),
#    no field taken away from who types in it (tools/check-kept-rows.py),
#    qmllint (tools/lint-qml.sh, which reads the types of the newest build:
#    `cargo build --release -p sioul-app` first, and runs the plain-text check
#    again) and the QML tests (tools/qml-test.sh);
# 6. rustdoc for each crate in release mode (it reuses the release build;
#    a debug tree would take 1.8 to 2.6 GB), its private items included, warnings as errors
#    (the website's API reference).
# Builds without incremental files (CARGO_INCREMENTAL=0: they double target/),
# and stops before a build when the disk that holds target/ has less than
# 1.5 GB free (MIN_FREE_GB sets another floor). The window itself is never
# started here: tools/demo/run.sh does that (docs/building.md). One line per
# step, the logs' gist under it; exits with 1 when a step failed.
set -uo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd)
cd "$repo" || exit 1
export CARGO_INCREMENTAL=0 DEBUGINFOD_URLS=
out=${1:-${XDG_CACHE_HOME:-$HOME/.cache}/sioul-final-pass/$(date +%Y%m%d-%H%M%S)}
mkdir -p "$out" || exit 1
out=$(cd "$out" && pwd)
# The tests and the QML tests run with folders of their own, empty, as on CI:
# a test that reads or writes `config::state_dir()` (or the data, the
# configuration, the caches) never reaches the folders of whoever runs it.
# Emptied again before each run (`fresh`): no run reads what another left.
# Each holds the mark of a folder made for tests (core config::STAND_IN_MARK),
# without which a test that writes Sioul's files refuses to run.
xdg="$out/xdg"
fresh() {
    rm -rf "$xdg" || return 1
    for folder in config data state cache; do
        mkdir -p "$xdg/$folder" && echo "A folder made for Sioul's tests." > "$xdg/$folder/.sioul-stand-in" || return 1
    done
}
fresh || exit 1
apart=(XDG_CONFIG_HOME="$xdg/config" XDG_DATA_HOME="$xdg/data" XDG_STATE_HOME="$xdg/state" XDG_CACHE_HOME="$xdg/cache")
min_free_gb=${MIN_FREE_GB:-1.5}
# The tests' session bus: nothing can be started on it (no service directory),
# and it may be watched (eavesdropping allowed), for the keyring's count.
bus_conf="$out/session.conf"
cat > "$bus_conf" <<CONF || exit 1
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <keep_umask/>
  <listen>unix:tmpdir=$out</listen>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
    <!-- Replies too: without it this bus rejects every reply, and dbus-send waits for ever. -->
    <allow receive_sender="*"/>
  </policy>
</busconfig>
CONF
# The keyring's calls on a bus of its own while `command` runs: its address
# given to the command, every call heard written to `log`; the bus and its
# watcher stopped by their own numbers. Returns the command's status.
watched() {
    local log=$1; shift
    local address pid watcher status
    address=$(dbus-daemon --config-file="$bus_conf" --fork --print-address=1 --print-pid=3 3>"$log.pid") || return 1
    pid=$(head -1 "$log.pid")
    dbus-monitor --address "$address" > "$log" 2>&1 &
    watcher=$!
    sleep 1
    DBUS_SESSION_BUS_ADDRESS=$address "$@"
    status=$?
    kill "$watcher" "$pid" 2>/dev/null
    rm -f "$log.pid"
    return $status
}
crates=(sioul-manual sioul-core sioul-sync sioul-learn sioul-cli sioul-app)
failed=()
skipped=()

# Free space where target/ is, in GB with one decimal.
free_gb() {
    local where="$repo/target"
    [[ -d "$where" ]] || where="$repo"
    df -Pk "$where" | awk 'NR == 2 { printf "%.1f", $4 / 1048576 }'
}
# Stops the pass before a build that could fill the disk.
room() {
    local free
    free=$(free_gb)
    if awk -v free="$free" -v floor="$min_free_gb" 'BEGIN { exit !(free < floor) }'; then
        echo "$(date +%H:%M:%S) stopped: ${free} GB free where target/ is, under ${min_free_gb} GB." >&2
        failed+=(stopped-at-the-disk-floor)
        summary
        exit 1
    fi
}
summary() {
    echo "$(date +%H:%M:%S) done, $(free_gb) GB free; logs in $out"
    [[ ${#skipped[@]} -eq 0 ]] || echo "skipped: ${skipped[*]}"
    if [[ ${#failed[@]} -gt 0 ]]; then
        echo "failed: ${failed[*]}"
        return 1
    fi
    echo "every step passed"
}

gc_target() {
    python3 "$repo/tools/gc-target.py" --apply >> "$out/target-gc.log" 2>&1
    local status=$?
    if [[ $status -ne 0 ]]; then
        echo "$(date +%H:%M:%S) target GC failed"
        tail -8 "$out/target-gc.log"
        failed+=(target-gc)
    fi
}

echo "$(date +%H:%M:%S) final pass of $(git -C "$repo" log -1 --format=%h 2>/dev/null || echo "this tree")$([[ -n "$(git -C "$repo" status --porcelain --untracked-files=no 2>/dev/null)" ]] && echo " with changes"), logs in $out"
gc_target

# 1. The JVM checks.
sample="$out/calls-sample.jsonl"
rm -f "$sample"
SIOUL_CALLS_SAMPLE="$sample" bash android/jvm-checks/run.sh > "$out/jvm-checks.log" 2>&1
status=$?
said=$(tail -1 "$out/jvm-checks.log" | sed 's/^jvm-checks: //')
case $status in
    0) echo "$(date +%H:%M:%S) jvm-checks: $said" ;;
    77) echo "$(date +%H:%M:%S) jvm-checks skipped: $said"; skipped+=(jvm-checks) ;;
    *) echo "$(date +%H:%M:%S) jvm-checks failed (exit $status)"; grep -E "FAIL|failed|error" "$out/jvm-checks.log" | head -8; failed+=(jvm-checks) ;;
esac

# 2. Each crate's tests.
for crate in "${crates[@]}"; do
    room
    echo "$(date +%H:%M:%S) test $crate, $(free_gb) GB free"
    env=()
    test_features=()
    # CI runs several crates together, so Cargo unifies no-keyring from the
    # dependent crates' dev-dependencies. This pass tests one crate at a time.
    [[ "$crate" == sioul-sync ]] && test_features=(--features no-keyring)
    [[ "$crate" == sioul-core && -s "$sample" ]] && env=(SIOUL_CALLS_SAMPLE="$sample")
    fresh || exit 1
    env "${apart[@]}" "${env[@]}" timeout 3600 dbus-run-session --config-file="$bus_conf" -- cargo test --release -p "$crate" "${test_features[@]}" > "$out/test-$crate.log" 2>&1
    status=$?
    grep -E "^test result: [A-Za-z]+\. [0-9]+ passed|FAILED|panicked|^error" "$out/test-$crate.log" | grep -v " 0 passed; 0 failed" | sort | uniq -c | head -12
    [[ $status -eq 0 ]] || { echo "  exit $status"; failed+=("test-$crate"); }
    # Again with no locale, as CI runs them: a test that names no language
    # reads English only there, and a French word it relies on is missed
    # (8 October 2026: CI failed on such a test that passed here).
    fresh || exit 1
    watched "$out/bus-$crate.log" env -u LANG -u LC_ALL -u LC_MESSAGES -u LANGUAGE -u LC_TELEPHONE "${apart[@]}" "${env[@]}" timeout 3600 cargo test --release -p "$crate" "${test_features[@]}" > "$out/test-$crate-no-locale.log" 2>&1
    status=$?
    grep -E "FAILED|panicked|^error" "$out/test-$crate-no-locale.log" | sort | uniq -c | head -8 | sed 's/^/  no locale: /'
    [[ $status -eq 0 ]] || { echo "  exit $status with no locale"; failed+=("test-$crate-no-locale"); }
    secrets=$(grep -c "destination=org.freedesktop.secrets" "$out/bus-$crate.log")
    [[ $secrets -eq 0 ]] || { echo "  $secrets call(s) to the keyring's service"; failed+=("keyring-$crate"); }
    gc_target
done

# 2b. The kept keyring session's own tests (sioul-sync, secret.rs, kept_tests:
# the session kept, a Secret Service that never answers, given up after
# its time limit, and a secret that is not text kept as bytes), apart, on a bus of its own that nobody counts: it starts a GNOME keyring of
# its own there, and checks itself that the service it reads is the one it
# started (ignored in the crate's runs above, where any call to a keyring's
# service fails the pass). It says "skipped" without gnome-keyring-daemon.
room
echo "$(date +%H:%M:%S) the kept keyring session, apart"
fresh || exit 1
env "${apart[@]}" timeout 600 dbus-run-session --config-file="$bus_conf" -- cargo test --release -p sioul-sync --lib -- secret::kept_tests::one_session_serves_every_read_and_is_made_again_once_the_service_went secret::kept_tests::a_secret_service_that_never_answers_is_given_up_after_its_limit secret::kept_tests::a_secret_that_is_not_text_is_kept_as_bytes_kde_takes --ignored --exact --nocapture > "$out/test-kept-keyring.log" 2>&1
status=$?
grep -E "^test result:|FAILED|panicked|skipped" "$out/test-kept-keyring.log" | head -4 | sed 's/^/  /'
[[ $status -eq 0 ]] || { echo "  exit $status"; failed+=(kept-keyring); }

# 3. The programs, and no test hook in them.
# Both in one command, as tools/install.sh and GitHub's builds do: one
# dependency graph, so an install after this pass reuses these programs.
room
echo "$(date +%H:%M:%S) build sioul-app and sioul-cli"
timeout 3600 cargo build --release -p sioul-app -p sioul-cli > "$out/build-programs.log" 2>&1
status=$?
grep -E "^warning: unused|never used|^error" "$out/build-programs.log" | sort | uniq -c | head
[[ $status -eq 0 ]] || { echo "  exit $status"; failed+=(build-programs); }
for program in target/release/sioul-app target/release/sioul; do
    [[ -f "$program" ]] && echo "$program, built $(date -r "$program" '+%Y-%m-%d %H:%M')"
done
sh tools/check-test-marks.sh target/release/sioul-app target/release/sioul 2>&1 | sed 's/^/  /'
[[ ${PIPESTATUS[0]} -eq 0 ]] || failed+=(test-marks-in-programs)

# 4. The messages.
python3 tools/check-messages.py > "$out/check-messages.log" 2>&1
status=$?
echo "$(date +%H:%M:%S) check-messages exit $status"
tail -3 "$out/check-messages.log"
[[ $status -eq 0 ]] || failed+=(check-messages)
# No new direct file call outside the sealed store's door (docs/store.md).
python3 tools/check-store-door.py > "$out/store-door.log" 2>&1
status=$?
echo "$(date +%H:%M:%S) $(tail -1 "$out/store-door.log")"
[[ $status -eq 0 ]] || { head -5 "$out/store-door.log"; failed+=(store-door); }
# Clients and invoices ask each other only through their doors (docs/clients.md).
python3 tools/check-modules.py > "$out/modules.log" 2>&1
status=$?
echo "$(date +%H:%M:%S) $(tail -1 "$out/modules.log")"
[[ $status -eq 0 ]] || { head -5 "$out/modules.log"; failed+=(modules); }

# 5. The QML.
python3 tools/check-plain-text.py > "$out/plain-text.log" 2>&1
status=$?
echo "$(date +%H:%M:%S) $(tail -1 "$out/plain-text.log")"
[[ $status -eq 0 ]] || { head -5 "$out/plain-text.log"; failed+=(plain-text); }
python3 tools/check-kept-rows.py > "$out/kept-rows.log" 2>&1
status=$?
echo "$(date +%H:%M:%S) $(tail -1 "$out/kept-rows.log")"
[[ $status -eq 0 ]] || { head -5 "$out/kept-rows.log"; failed+=(kept-rows); }
bash tools/lint-qml.sh > "$out/lint-qml.log" 2>&1
status=$?
echo "$(date +%H:%M:%S) lint-qml exit $status, $(grep -c '^Warning' "$out/lint-qml.log") warnings"
grep '^Warning' "$out/lint-qml.log" | grep -v 'missing-property' | head -5
[[ $status -eq 0 ]] || failed+=(lint-qml)
fresh || exit 1
env "${apart[@]}" bash tools/qml-test.sh > "$out/qml-test.log" 2>&1
status=$?
echo "$(date +%H:%M:%S) $(tail -1 "$out/qml-test.log")"
[[ $status -eq 0 ]] || { grep -E "^FAIL" "$out/qml-test.log" | head -8; failed+=(qml-test); }

# 6. rustdoc.
for crate in "${crates[@]}"; do
    room
    RUSTDOCFLAGS="-D warnings" timeout 1800 cargo doc --release --no-deps --document-private-items -p "$crate" > "$out/doc-$crate.log" 2>&1
    status=$?
    echo "$(date +%H:%M:%S) rustdoc $crate exit $status"
    grep -E "^(warning|error)" "$out/doc-$crate.log" | head -3
    [[ $status -eq 0 ]] || failed+=("doc-$crate")
done

gc_target
summary
