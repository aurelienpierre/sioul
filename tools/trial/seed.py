#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
"""What a trial of an extension writes into a demo profile before its first start (tools/trial/extension.sh).

    seed.py --profile DIR --manifest FILE --standin DIR

Into a profile of tools/demo/make-demo.py: the trial's manifest as the list's address and the record
that trusts it, the extension enabled and signed in as Settings ▸ Extensions would have left it, its
file under the name Sioul keeps it by, and, for an extension that brings contacts, an address book
kept here chosen for its set, with the stand-in's cards in it. Two more ways read trial.toml for the
shell: --host FILE prints the service's name, --server FILE the stand-in's command, a word a line.
"""
import argparse
import hashlib
import json
import pathlib
import re
import shutil
import sys
import tomllib


def entry_of(manifest: pathlib.Path):
    """The manifest's one extension, read, and its text as the record's `[extension.offer]`."""
    text = manifest.read_text(encoding="utf-8")
    read = tomllib.loads(text)
    if len(read.get("extension", [])) != 1:
        sys.exit(f"seed.py: {manifest}: a trial's manifest names one extension")
    own = text.split("[[extension]]", 1)[1]
    return read, "[extension.offer]" + re.sub(r"^\[extension\.", "[extension.offer.", own, flags=re.M)


def seed(profile: pathlib.Path, manifest: pathlib.Path, standin: pathlib.Path):
    trial = tomllib.loads((standin / "trial.toml").read_text(encoding="utf-8"))
    read, offer_text = entry_of(manifest)
    offer = read["extension"][0]
    file = manifest.parent / offer["file"]
    if hashlib.sha256(file.read_bytes()).hexdigest() != offer["sha256"]:
        sys.exit(f"seed.py: {file} is not the file {manifest} names")
    state, data, config = (profile / kind / "sioul" for kind in ("state", "data", "config"))
    # crates/sioul-core/src/extensions/state.rs: State, Installed, file_path.
    (state / "extensions.toml").write_text(
        f"checked = 0\nsource = {json.dumps(str(manifest))}\n\n[[extension]]\nenabled = true\nsigned_in = true\n\n{offer_text}", encoding="utf-8")
    (data / "extensions").mkdir(parents=True, exist_ok=True)
    shutil.copyfile(file, data / "extensions" / f"{offer['id']}-{offer['sha256'][:16]}.wasm")
    settings = f"\n[extensions]\nmanifest = {json.dumps(str(manifest))}\n"
    if contacts := trial.get("contacts"):
        book = data / "contacts" / "local" / "trial"
        book.mkdir(parents=True, exist_ok=True)
        (book / "displayname").write_text("Trial", encoding="utf-8")
        for card in sorted((standin / contacts["cards"]).glob("*.vcf")):
            shutil.copyfile(card, book / card.name)
        kept = state / "dav" / "local" / "contacts"
        kept.mkdir(parents=True, exist_ok=True)
        (kept / "trial.toml").write_text("read_only = false\n", encoding="utf-8")
        settings += f'\n[extensions.addressbooks]\n{json.dumps(offer["id"] + "/" + contacts["set"])} = "local/trial"\n'
    settings += trial.get("settings", "")
    with (config / "config.toml").open("a", encoding="utf-8") as written:
        written.write(settings)


def main():
    about = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    for name in ("--profile", "--manifest", "--standin", "--host", "--server", "--cert", "--key", "--out"):
        about.add_argument(name, type=pathlib.Path)
    asked = about.parse_args()
    if asked.host:
        print(tomllib.loads(asked.host.read_text(encoding="utf-8"))["host"])
    elif asked.server:
        named = {"cert": asked.cert, "key": asked.key, "journal": asked.out / "journal.jsonl", "scenario": asked.out / "scenario"}
        for word in tomllib.loads(asked.server.read_text(encoding="utf-8"))["server"]:
            print(word.format(**named))
    elif asked.profile and asked.manifest and asked.standin:
        seed(asked.profile, asked.manifest, asked.standin)
    else:
        about.error("--profile, --manifest and --standin; or --host; or --server")


if __name__ == "__main__":
    main()
