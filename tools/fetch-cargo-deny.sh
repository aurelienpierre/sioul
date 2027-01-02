#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
#
# cargo-deny as its release publishes it, for Linux on x86-64, put in the folder
# named: never compiled, its archive checked against the sum below. To raise it:
# the version, and the sum of its archive
# (cargo-deny-VERSION-x86_64-unknown-linux-musl.tar.gz, on its releases' page).
#
#     tools/fetch-cargo-deny.sh FOLDER
#
# tools/check-libraries.py runs it, by CARGO_DENY or from the PATH.
set -euo pipefail

version=0.22.3
sum=f035cdae94653ba549241b4ef9e442b35649e9f7f5c1ee462381571763a9ff8c

folder=${1:?the folder to put it in}
name=cargo-deny-$version-x86_64-unknown-linux-musl
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
curl -sSfL --retry 3 -o "$work/archive.tar.gz" "https://github.com/EmbarkStudios/cargo-deny/releases/download/$version/$name.tar.gz"
echo "$sum  $work/archive.tar.gz" | sha256sum -c -
tar -xzf "$work/archive.tar.gz" -C "$work" "$name/cargo-deny"
mkdir -p "$folder"
install -m 755 "$work/$name/cargo-deny" "$folder/cargo-deny"
