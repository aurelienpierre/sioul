#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
#
# An extension tried through Sioul's own window against a stand-in of its
# service, in a closed world: the programs as they ship, the extension's file
# installed from a trial manifest, a profile made for the trial, no network.
#
#     tools/trial/extension.sh OUT MANIFEST STANDIN [en|fr]
#
#     OUT       a folder for the trial: its profile, its pictures and its logs (OUT/trial is emptied first)
#     MANIFEST  the trial's manifest, its extension's file beside it
#               (in the extensions' repository: tools/trial-manifest.sh ID, then out/trial/manifest.toml)
#     STANDIN   the extension's stand-in: a folder with trial.toml (what it serves, the sign-in, the
#               steps), the server and the checks it names, and the cards the profile holds before
#               (in the extensions' repository: ID/standin)
#
#     PROGRAMS=DIR  where sioul and sioul-app are (default: target/release, or CARGO_TARGET_DIR's)
#     STEPS="a b"   these steps alone, in the order of trial.toml (default: all)
#     SHOW=1        the window on this screen (Wayland), after the steps, until it is closed
#
# What the world is made of (docs/building.md, "Trying an extension against a stand-in of its service"):
# - a network namespace of its own, with no way out: the service's name leads to an address of this
#   computer that Sioul's rules take for a public one (192.88.99.10: the retired 6to4 relays', nobody's);
# - the stand-in there on port 443, its certificate signed by an authority made for this run and
#   trusted through SSL_CERT_FILE alone, inside the sandbox alone;
# - bubblewrap's sandbox: the real home, the session's and the system's buses out of reach, a session
#   bus and a keyring of its own (gnome-keyring), which holds the stand-in's sign-in;
# - the demo profile (tools/demo/make-demo.py), sealed at its first start, and the extension's record
#   in it, as Settings ▸ Extensions would have written it (tools/trial/seed.py).
# SIOUL_DEMO is never set: it would keep the extension from running. The demo's mail and server
# addresses lead nowhere there, and fail quietly.
#
# Linux only. Refuses programs built for tests (tools/check-test-marks.sh). Ends with 1 when a step
# did not come to its end or a check failed, 2 when something it needs is missing.
set -euo pipefail

usage="usage: tools/trial/extension.sh OUT MANIFEST STANDIN [en|fr]"
if [[ $# -lt 3 || $# -gt 4 ]]; then
    echo "$usage" >&2
    exit 2
fi
repo=$(cd "$(dirname "$0")/../.." && pwd)
language=${4:-en}
case "$language" in
    en) locale=en_US.UTF-8 ;;
    fr) locale=fr_FR.UTF-8 ;;
    *) echo "$usage" >&2; exit 2 ;;
esac
missing=()
for tool in unshare bwrap ip openssl python3 dbus-run-session gnome-keyring-daemon secret-tool; do
    command -v "$tool" > /dev/null || missing+=("$tool")
done
if [[ ${#missing[@]} -gt 0 ]]; then
    echo "extension.sh: missing here: ${missing[*]} (Fedora: util-linux bubblewrap iproute openssl python3 dbus-daemon gnome-keyring libsecret)." >&2
    exit 2
fi
manifest=$(realpath -e "$2") || { echo "extension.sh: no manifest $2: make it first (tools/trial-manifest.sh, in the extensions' repository)." >&2; exit 2; }
standin=$(realpath -e "$3") || { echo "extension.sh: no stand-in $3." >&2; exit 2; }
[[ -f "$standin/trial.toml" ]] || { echo "extension.sh: $standin holds no trial.toml: it says what the stand-in serves, and the steps." >&2; exit 2; }
programs=$(realpath -e "${PROGRAMS:-${CARGO_TARGET_DIR:-$repo/target}/release}") || { echo "extension.sh: no folder of programs: build them (cargo build --release), or PROGRAMS=DIR." >&2; exit 2; }
"$repo/tools/check-test-marks.sh" "$programs/sioul" "$programs/sioul-app" || { echo "extension.sh: the trial runs the programs as they ship, never a test build." >&2; exit 2; }
if [[ -n "${SHOW:-}" && ! -S "${XDG_RUNTIME_DIR:-}/${WAYLAND_DISPLAY:-}" ]]; then
    echo "extension.sh: SHOW=1 needs a Wayland session; none here." >&2
    exit 2
fi

mkdir -p "$1"
out=$(cd "$1" && pwd)/trial
rm -rf "$out"
mkdir -p "$out"
# A short path: a socket's holds 108 bytes at most.
runtime=$(mktemp -d /tmp/sioul-trial.XXXXXX)
trap 'rm -rf "$runtime"' EXIT
mkdir -p "$runtime/ca" "$runtime/run"
chmod 700 "$runtime/run"
service=$(python3 "$repo/tools/trial/seed.py" --host "$standin/trial.toml")

# The authority and the certificate of this run: two days, their keys gone with the runtime folder.
(
    cd "$runtime/ca"
    openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 2 -subj "/CN=Sioul trial authority" \
        -keyout ca.key -out ca.pem -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign"
    openssl req -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -subj "/CN=$service" -keyout server.key -out server.csr
    printf 'subjectAltName=DNS:%s\nbasicConstraints=CA:FALSE\nkeyUsage=digitalSignature\nextendedKeyUsage=serverAuth\n' "$service" > ext
    openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -CAcreateserial -days 2 -extfile ext -out server.pem
) > "$out/certificates.log" 2>&1 || { cat "$out/certificates.log" >&2; echo "extension.sh: the certificate could not be made." >&2; exit 2; }
printf '192.88.99.10 %s\n127.0.0.1 localhost\n' "$service" > "$runtime/hosts"

home=/home/demo
python3 "$repo/tools/demo/make-demo.py" --into "$out/profile" --language "$language" --notes-at "$home/Notes" > /dev/null
mkdir -p "$out/profile/documents"
python3 "$repo/tools/trial/seed.py" --profile "$out/profile" --manifest "$manifest" --standin "$standin"
echo plain > "$out/scenario"

show=()
if [[ -n "${SHOW:-}" ]]; then
    show=(--bind "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" "$runtime/run/wayland-0")
fi
hide=()
for folder in /run/dbus /run/systemd/resolve "/run/user/$(id -u)"; do
    [[ -d "$folder" ]] && hide+=(--tmpfs "$folder")
done
sandbox=(env -u DISPLAY -u WAYLAND_DISPLAY -u SESSION_MANAGER -u DBUS_SESSION_BUS_ADDRESS -u SSL_CERT_DIR -u SIOUL_DEMO
    bwrap --die-with-parent --unshare-user --uid "$(id -u)" --gid "$(id -g)" --dev-bind / / --tmpfs /home "${hide[@]}"
    --ro-bind "$repo" "$repo" --ro-bind "$standin" "$standin" --ro-bind "$(dirname "$manifest")" "$(dirname "$manifest")"
    --ro-bind "$programs/sioul" /home/programs/sioul --ro-bind "$programs/sioul-app" /home/programs/sioul-app
    --bind "$out/profile/config" "$home/.config" --bind "$out/profile/data" "$home/.local/share"
    --bind "$out/profile/state" "$home/.local/state" --bind "$out/profile/cache" "$home/.cache"
    --bind "$out/profile/notes" "$home/Notes" --bind "$out/profile/documents" "$home/Documents"
    --bind "$out" "$out" --bind "$runtime/run" "$runtime/run" "${show[@]}"
    --ro-bind "$runtime/ca/ca.pem" "$runtime/ca/ca.pem" --ro-bind "$runtime/hosts" /etc/hosts --chdir "$home"
    env HOME="$home" XDG_CONFIG_HOME="$home/.config" XDG_DATA_HOME="$home/.local/share" XDG_STATE_HOME="$home/.local/state"
    XDG_CACHE_HOME="$home/.cache" XDG_RUNTIME_DIR="$runtime/run" SSL_CERT_FILE="$runtime/ca/ca.pem" LANG="$locale" LC_ALL="$locale"
    FONTCONFIG_FILE="$repo/tools/demo/fonts.conf" QT_FORCE_STDERR_LOGGING=1 QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software
    COMPUTERNAME=noa-laptop SIOUL_THEME=light SIOUL_TRIAL=sandbox STEPS="${STEPS:-}" SHOW="${SHOW:-}" PYTHONDONTWRITEBYTECODE=1
    dbus-run-session -- sh -c 'DBUS_SYSTEM_BUS_ADDRESS="$DBUS_SESSION_BUS_ADDRESS" exec "$@"' sh
    python3 "$repo/tools/trial/drive.py" --programs /home/programs --standin "$standin" --out "$out")

# Inside a user and a network namespace: root there, over nothing but them.
export out standin runtime repo
status=0
unshare --user --map-root-user --net --mount bash -c '
    set -euo pipefail
    ip link set lo up
    ip addr add 192.88.99.10/32 dev lo
    sysctl -q -w net.ipv4.ip_unprivileged_port_start=0
    mapfile -t server < <(python3 "$repo/tools/trial/seed.py" --server "$standin/trial.toml" --cert "$runtime/ca/server.pem" --key "$runtime/ca/server.key" --out "$out")
    (cd "$standin" && PYTHONDONTWRITEBYTECODE=1 exec "${server[@]}") > "$out/standin.log" 2>&1 &
    standing=$!
    trap "kill $standing 2> /dev/null || true" EXIT
    for _ in $(seq 100); do
        (exec 3<> /dev/tcp/192.88.99.10/443) 2> /dev/null && break
        kill -0 $standing 2> /dev/null || { cat "$out/standin.log" >&2; echo "extension.sh: the stand-in did not start." >&2; exit 2; }
        sleep 0.1
    done
    "$@"
' trial "${sandbox[@]}" || status=$?
echo "extension.sh: what was done and found: $out/report.txt"
exit "$status"
