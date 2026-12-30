#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
"""Opens what Sioul keeps sealed on a computer, without Sioul: a second
reader of the sealed store, which shares none of Sioul's code. The format,
byte by byte: docs/store-format.md. It reads, and writes only into the empty folder
named: never into the profile.

    tools/open-store.py PROFILE --list                    the files it holds
    tools/open-store.py PROFILE --to FOLDER               every file, in clear
    tools/open-store.py --config … --data … --state … --to FOLDER

PROFILE is a home folder, or a copy of one (`.config/sioul`,
`.local/share/sioul`, `.local/state/sioul`, `.cache/sioul`), or a folder
holding `config`, `data`, `state` and `cache`.

The key comes from a way back kept in Settings ▸ Sealing, asked for without
being shown: the passphrase (the default), or the recovery code (--code).
--key-stdin takes the key itself, 32 bytes, from another program: from gpg,
for a security key's way (docs/store-format.md, "The ways back").

Clients' files are left out without --clients, and the kept passphrases of
OpenPGP keys are always left out, as `sioul store export` leaves them.

It needs Python 3.11 and PyNaCl (Debian, Ubuntu and Fedora: python3-nacl).
Exits with 1 when a file did not open, 2 when nothing could be opened.
"""

from __future__ import annotations

import argparse
import base64
import getpass
import hashlib
import hmac
import json
import os
import sys
import tomllib
import zlib
from pathlib import Path

try:
    from nacl import bindings as nacl
    from nacl import pwhash
    from nacl.exceptions import CryptoError
except ImportError:
    sys.exit("PyNaCl is needed: install python3-nacl, or pip install pynacl.")

FORMAT = 1
MAGIC = b"sioul-sealed\n"
HEADER = 28
AROUND = 24 + 16
LARGEST_PIECE = 16 << 20
END = 1 << 31
FILE, MANIFEST, JOURNAL, LINES, ROOT = 1, 2, 3, 4, 5
ROOTS = ("config", "data", "state", "cache")
US = b"\x1f"


class Broken(Exception):
    """Something there does not open, or is not what it should be."""


def u64(n: int) -> bytes:
    return n.to_bytes(8, "big")


def unseal(key: bytes, sealed: bytes, bound: bytes) -> bytes:
    """A nonce of 24 bytes, then XChaCha20-Poly1305's output, bound to `bound`."""
    if len(sealed) < AROUND:
        raise Broken("too short")
    try:
        return nacl.crypto_aead_xchacha20poly1305_ietf_decrypt(sealed[24:], bound, sealed[:24], key)
    except CryptoError:
        raise Broken("does not open") from None


def unseal_text(key: bytes, text: str, bound: bytes) -> bytes:
    try:
        sealed = base64.b64decode(text.strip(), validate=True)
    except ValueError:
        raise Broken("not base64") from None
    return unseal(key, sealed, bound)


def hkdf(secret: bytes, salt: bytes, info: bytes) -> bytes:
    """HKDF-SHA-256, 32 bytes: one block."""
    prk = hmac.digest(salt, secret, "sha256")
    return hmac.digest(prk, info + b"\x01", "sha256")


# The key, and the ways back to it.


def read_store_file(folders: dict[str, Path]) -> dict:
    """`store.toml`, or its second copy in the data folder's `sealed/`."""
    why = "store.toml is not there: this is no sealed profile, or not all of it was copied"
    for place in (folders["config"] / "store.toml", folders["data"] / "sealed" / "store.toml"):
        try:
            store = tomllib.loads(place.read_text(encoding="utf-8"))
            fmt, _, _ = store["format"], store["id"], store["check"]
        except FileNotFoundError:
            continue
        except (OSError, ValueError, KeyError) as e:
            why = f"{place} does not read: {e}"
            continue
        if fmt != FORMAT:
            raise Broken(f"the store's format is {fmt}, and this program knows format {FORMAT} alone")
        return store
    raise Broken(why)


def stretched(passphrase: str, way: dict) -> bytes:
    memory, passes = way["memory_kib"], way["passes"]
    # Never more than Sioul writes: a forged file asks for no gigabytes.
    if not (8 * 1024 <= memory <= 64 * 1024 and 1 <= passes <= 3):
        raise Broken("a cost Sioul never writes")
    return pwhash.argon2id.kdf(32, passphrase.encode(), base64.b64decode(way["salt"]), opslimit=passes, memlimit=memory * 1024)


def code_bytes(code: str) -> bytes:
    """A recovery code as typed: case, spaces and dashes ignored, O read 0, I and L read 1."""
    alphabet = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
    held = bits = 0
    out = bytearray()
    for c in code.upper().replace("O", "0").replace("I", "1").replace("L", "1"):
        if c.isspace() or c == "-":
            continue
        if c not in alphabet:
            raise Broken("not a recovery code")
        held, bits = (held << 5) | alphabet.index(c), bits + 5
        if bits >= 8:
            bits -= 8
            out.append(held >> bits & 0xFF)
    if len(out) != 32:
        raise Broken("a recovery code has 52 letters and digits")
    return bytes(out)


def keys_from(store: dict, kind: str, secret: str) -> list[bytes]:
    """Every root key `secret` opens among the ways of this kind."""
    ident = store["id"].encode()
    found, there = [], False
    for way in store.get("ways", []):
        if way.get("kind") != kind:
            continue
        there = True
        try:
            wrapping = stretched(secret, way) if kind == "passphrase" else hkdf(code_bytes(secret), ident, b"sioul-store recovery code")
            found.append(unseal_text(wrapping, way["key"], b"sioul-store way back" + US + kind.encode() + US + ident))
        except (Broken, KeyError, ValueError):
            continue
    if kind == "passphrase" and "wrapped" in store:
        there = True
        try:
            found.append(unseal_text(stretched(secret, store["wrapped"]), store["wrapped"]["key"], b"sioul-store wrapped" + US + ident))
        except (Broken, KeyError, ValueError):
            pass
    if not there:
        raise Broken(f"no {kind} was kept as a way back for this store")
    return found


class Store:
    """A sealed store, read alone."""

    def __init__(self, folders: dict[str, Path], store: dict, root_key: bytes):
        ident = store["id"].encode()
        if len(root_key) != 32:
            raise Broken("a key is 32 bytes")
        self.folders = folders
        self.sealing, self.naming, self.lines_key, check = (hkdf(root_key, ident, b"sioul-store 1: " + use) for use in (b"sealing", b"naming", b"lines", b"check"))
        if unseal_text(check, store["check"], b"sioul-store check" + US + ident) != b"sioul-store check 1" + US + ident:
            raise Broken("this key is not this store's")
        self.blobs: dict[str, list] = {}
        # Folders whose list did not read, made again from their files.
        self.made_again: list[str] = []

    # Names and places.

    def name(self, role: int, path: str, generation: int, copy: int) -> str:
        said = b"sioul-store 1" + US + bytes([role]) + US + path.encode() + US + u64(generation) + US + bytes([copy])
        return base64.b32encode(hmac.digest(self.naming, said, "sha256")).decode().rstrip("=").lower()

    def sealed_folder(self, path: str) -> Path:
        root = path.split("/", 1)[0]
        # The store's own files lie in the configuration's folder.
        return self.folders[root if root in ROOTS else "config"] / "sealed"

    def place(self, path: str, name: str) -> Path:
        return self.sealed_folder(path) / name[:2] / name[2:]

    # A blob.

    def open_blob(self, bytes_: bytes, name: str, role: int, path: str | None, copy: int | None, generation: int | None, head_only: bool = False):
        """A blob's (role, copy, generation, path, content): checked to its end, or its head alone."""
        clear = bytes_[:HEADER]
        if len(clear) < HEADER or clear[:13] != MAGIC or clear[13] != FORMAT:
            raise Broken("not a sealed file")
        said_role, said_copy = clear[14], clear[15]
        piece, said_generation = int.from_bytes(clear[16:20], "big"), int.from_bytes(clear[20:28], "big")
        if not 1 <= piece <= LARGEST_PIECE:
            raise Broken("a piece size out of bounds")
        if (role and said_role != role) or (copy is not None and said_copy != copy) or (generation is not None and said_generation != generation):
            raise Broken("another blob")

        def pieces():
            at, index = HEADER, 0
            while True:
                word = int.from_bytes(bytes_[at : at + 4], "big")
                length, last = word & ~END, bool(word & END)
                sealed = bytes_[at + 4 : at + 4 + length]
                if not AROUND <= length <= piece + AROUND + 64 or len(sealed) != length:
                    raise Broken("cut short")
                bound = clear + US + b"sealed" + US + name.encode() + US + u64(index) + bytes([last])
                yield last, unseal(self.sealing, sealed, bound)
                at, index = at + 4 + length, index + 1
                if last:
                    if at != len(bytes_):
                        raise Broken("more after its end")
                    return

        each = pieces()
        last, head = next(each)
        if last:
            raise Broken("no content")
        said_path, compressed = read_head(head)
        if path is not None and said_path != path:
            raise Broken("another file")
        if head_only:
            return said_role, said_copy, said_generation, said_path, b""
        content, size = [], None
        for last, plain in each:
            if last:
                size = int.from_bytes(plain, "big")
            else:
                content.append(plain)
        content = b"".join(content)
        if compressed:
            try:
                content = zlib.decompress(content, wbits=31)
            except zlib.error:
                raise Broken("its content does not inflate") from None
        if len(content) != size:
            raise Broken("not the size it was sealed at")
        return said_role, said_copy, said_generation, said_path, content

    def read_blob(self, role: int, path: str, generation: int, copy: int, any_generation: bool = False, expected: str = ""):
        """The blob of (role, path, generation, copy), its sealed bytes held to `expected`, its hash in the list."""
        name = self.name(role, path, generation, copy)
        try:
            sealed = self.place(path, name).read_bytes()
        except OSError:
            raise Broken("not there") from None
        if expected and hashlib.sha256(sealed).hexdigest()[:32] != expected:
            raise Broken("not the bytes its list names")
        _, _, said, _, content = self.open_blob(sealed, name, role, path, copy, None if any_generation else generation)
        return said, content

    # Files of lines, and journals.

    def read_lines(self, place: Path, role: int, bound_to: str, generation: int | None):
        """A file of lines: its generation, and each whole line's (number, bytes, or None when it does not open)."""
        try:
            whole = place.read_bytes()
        except OSError:
            raise Broken("not there") from None
        parts = whole.split(b"\n")[:-1]  # What follows the last line end is a line cut short.
        if not parts:
            raise Broken("cut short")
        first = parts[0].split(b" ")
        if generation is None:
            if len(first) != 4 or first[0] != b"sioul-lines" or first[1] != str(FORMAT).encode() or first[2] != str(role).encode() or not first[3].isdigit():
                raise Broken("not a file of lines")
            generation = int(first[3])
        lines = []
        for part in parts[1:]:
            number, _, text = part.partition(b" ")
            try:
                number = int(number)
                plain = unseal_text(self.lines_key, text.decode("ascii"), b"sioul-lines" + US + bound_to.encode() + US + u64(generation) + US + u64(number))
            except (Broken, ValueError, OverflowError):
                lines.append((None, None))
                continue
            if number != 0:
                lines.append((number, plain))
        return generation, lines

    # The lists.

    def root_folders(self, root: str) -> list[str]:
        """The folders a root holds: the newer of its list's two copies."""
        found = []
        for copy in (0, 1):
            try:
                said, content = self.read_blob(ROOT, root, 0, copy, any_generation=True)
                found.append((said, -copy, json.loads(content).get("folders", [])))
            except (Broken, ValueError):
                continue
        if found:
            return sorted(max(found)[2])
        folders = {path.rsplit("/", 1)[0] for path in self.scan(root)}
        if folders:
            self.made_again.append(root)
        return sorted(folders)

    def folder_list(self, folder: str) -> dict[str, dict]:
        """A folder's files, each with its record: its manifest, then its journal's changes."""
        manifests = []
        for copy in (0, 1):
            try:
                said, content = self.read_blob(MANIFEST, folder, 0, copy, any_generation=True)
                manifests.append((said, json.loads(content)))
            except (Broken, ValueError):
                continue
        journal_place = self.place(folder, self.name(JOURNAL, folder, 0, 0))
        bound = "journal\x1f" + folder
        journal = None
        try:
            journal = self.read_lines(journal_place, JOURNAL, bound, None)
        except Broken:
            pass
        whole = True
        if manifests and (journal is None or manifests[0][0] >= journal[0]):
            generation, body = manifests[0]
        elif manifests and manifests[-1][0] >= journal[0]:
            generation, body = manifests[-1]
        elif not manifests and journal and journal[0] == 0:
            generation, body = 0, {}
        else:
            # The list the journal extends is gone: what is left of both, over the files themselves.
            generation, body, whole = (journal[0] if journal else 0), (manifests[0][1] if manifests else {}), False
        entries = dict(body.get("entries", {}))
        gone: set[str] = set()
        if journal and journal[0] == generation:
            for _, line in journal[1]:
                try:
                    (what, said), = json.loads(line).items()
                except (TypeError, ValueError, AttributeError):
                    whole = False
                    continue
                if what == "P":
                    entries[said[0]] = said[1]
                    gone.discard(said[0])
                elif what == "D":
                    entries.pop(said, None)
                    gone.add(said)
                elif what == "R":
                    entries.pop(said[0], None)
                    gone.add(said[0])
                    entries[said[1]] = said[2]
                    gone.discard(said[1])
        elif journal is None and (journal_place.exists() or self.newer_there(folder, entries, body.get("top", 0))):
            whole = False
        if not whole:
            self.made_again.append(folder)
            self.from_blobs(folder, entries, gone)
        return {name: rec for name, rec in entries.items() if not rec.get("rm")}

    def newer_there(self, folder: str, entries: dict[str, dict], top: int) -> bool:
        """Whether a file has a generation its list does not know: the journal that said it is lost."""
        for rec in entries.values():
            top = max(top, rec["g"], *(v["g"] for v in rec.get("v", [])), *rec.get("d", []))
        for name, rec in entries.items():
            path, role = f"{folder}/{name}", LINES if rec.get("k") == 1 else FILE
            if any(self.place(path, self.name(role, path, g, 0)).exists() for g in (top + 1, top + 2)):
                return True
        return False

    def scan(self, root: str) -> dict[str, list]:
        """Every file's blobs under a root, each opened by its own name: what a lost list is made again from."""
        if root in self.blobs:
            return self.blobs[root]
        found: dict[str, list] = {}
        for place in sorted((self.folders[root] / "sealed").glob("[a-z2-7][a-z2-7]/*")):
            name = place.parent.name + place.name
            try:
                if len(name) != 52:
                    continue
                with place.open("rb") as f:
                    start = f.read(HEADER + 4 + LARGEST_PIECE // 16)
                if start.startswith(b"sioul-lines "):
                    path, generation, copy = self.lines_head(place, name)
                    found.setdefault(path, []).append((generation, copy, LINES))
                else:
                    role, copy, generation, path, _ = self.open_blob(start, name, 0, None, None, None, head_only=True)
                    if role == FILE:
                        found.setdefault(path, []).append((generation, copy, FILE))
            except (Broken, OSError):
                continue
        # The configuration's folder holds the store's own files too: not the person's.
        self.blobs[root] = {path: blobs for path, blobs in found.items() if path.split("/", 1)[0] == root}
        return self.blobs[root]

    def lines_head(self, place: Path, name: str) -> tuple[str, int, int]:
        """The path a file of lines says in its line 0, its generation and its copy."""
        with place.open("rb") as f:
            first, second = f.readline().split(b" "), f.readline().rstrip(b"\n")
        if len(first) != 4 or first[2] != str(LINES).encode():
            raise Broken("not a file of lines")
        generation = int(first[3])
        number, _, text = second.partition(b" ")
        plain = unseal_text(self.lines_key, text.decode("ascii"), b"sioul-lines" + US + name.encode() + US + u64(generation) + US + u64(int(number)))
        path, _ = read_head(plain)
        for copy in (0, 1):
            if self.name(LINES, path, generation, copy) == name:
                return path, generation, copy
        raise Broken("another file")

    def from_blobs(self, folder: str, entries: dict[str, dict], gone: set[str]) -> None:
        """A folder's list completed from its files: the newest generation of each is its content."""
        for path, blobs in self.scan(folder.split("/", 1)[0]).items():
            where, _, name = path.rpartition("/")
            if where != folder or name in gone:
                continue
            said = entries.get(name, {})
            generations = sorted({g for g, _, _ in blobs}, reverse=True)
            if said.get("g", -1) >= generations[0]:
                continue
            role = max(blobs)[2]
            versions = [{"g": g} for g in generations[1:]] if role == FILE else []
            entries[name] = {"g": generations[0], "tw": any(c == 1 and g == generations[0] for g, c, _ in blobs), "k": int(role == LINES), "v": versions}

    # A file.

    def read(self, path: str, rec: dict) -> tuple[bytes, str]:
        """A file's content, and what to say of it (nothing when it is whole and current)."""
        if rec.get("k") == 1:
            return self.read_grown(path, rec)
        tries = [(rec["g"], 0, rec.get("h", ""), "")]
        if rec.get("tw"):
            tries.append((rec["g"], 1, rec.get("th", ""), ""))
        tries += [(v["g"], 0, v.get("h", ""), "an earlier version: its current one does not open") for v in rec.get("v", [])]
        for generation, copy, expected, said in tries:
            try:
                return self.read_blob(FILE, path, generation, copy, expected=expected)[1], said
            except Broken:
                continue
        raise Broken("no copy of it opens")

    def read_grown(self, path: str, rec: dict) -> tuple[bytes, str]:
        lines: dict[int, bytes] = {}
        read_any = False
        for copy in (0, 1) if rec.get("tw") else (0,):
            name = self.name(LINES, path, rec["g"], copy)
            try:
                _, got = self.read_lines(self.place(path, name), LINES, name, rec["g"])
            except Broken:
                continue
            read_any = True
            for number, plain in got:
                if plain is not None:
                    lines.setdefault(number, plain)
        if not read_any:
            raise Broken("no copy of it opens")
        last = max([rec.get("lc", 0), *lines])
        lost = last - len(lines)
        return b"".join(lines[n] + b"\n" for n in sorted(lines)), f"{lost} of its {last} lines do not open" if lost else ""


def read_head(plain: bytes) -> tuple[str, bool]:
    """Piece 0, or line 0: the file's path, and whether its content is compressed."""
    if len(plain) < 4 or plain[0] != 1 or plain[1] > 1:
        raise Broken("its head does not read")
    length = int.from_bytes(plain[2:4], "big")
    try:
        path = plain[4 : 4 + length].decode()
    except UnicodeDecodeError:
        raise Broken("its head does not read") from None
    return path, plain[1] == 1


# What goes out, as `sioul store export` chooses it.


def client_file(path: str) -> bool:
    while path.startswith("data/set-aside/"):
        path = path.removeprefix("data/set-aside/").partition("/")[2]
    parts = path.split("/")
    return parts[:2] in (["data", "clients"], ["state", "clients"]) or (parts[:2] == ["state", "share"] and "clients" in parts)


def key_passphrase(path: str) -> bool:
    return ("/pgp/own/" in path or "/pgp/removed/" in path or "/smime-own/" in path) and path.endswith(".passphrase")


def safe(path: str) -> bool:
    parts = path.split("/")
    return parts[0] in ROOTS and len(parts) > 1 and not any(p in ("", ".", "..") or "\\" in p or "\0" in p for p in parts)


def profile_folders(args) -> dict[str, Path]:
    folders = {}
    if args.profile:
        home = args.profile
        folders = {root: home / root for root in ROOTS}
        if not (home / "config").is_dir() and (home / ".config/sioul").is_dir():
            folders = {"config": home / ".config/sioul", "data": home / ".local/share/sioul", "state": home / ".local/state/sioul", "cache": home / ".cache/sioul"}
    for root in ROOTS:
        if getattr(args, root):
            folders[root] = getattr(args, root)
    missing = [root for root in ROOTS[:3] if root not in folders]
    if missing:
        raise Broken(f"name the profile, or its folders: {', '.join('--' + m for m in missing)}")
    folders.setdefault("cache", folders["state"] / "no-cache-given")
    return folders


def check_target(to: Path, folders: dict[str, Path]) -> None:
    to = to.resolve()
    for folder in (f.resolve() for f in folders.values()):
        if to.is_relative_to(folder) or folder.is_relative_to(to):
            raise Broken("the folder to write into lies inside the profile, or holds it")
    if to.exists() and (not to.is_dir() or any(to.iterdir())):
        raise Broken("the folder to write into is not empty")


def root_key(args, store: dict) -> list[bytes]:
    if args.key_stdin:
        return [sys.stdin.buffer.read()]
    kind = "code" if args.code else "passphrase"
    if args.secret_stdin:
        secret = sys.stdin.readline().rstrip("\n")
    else:
        secret = getpass.getpass("The recovery code: " if args.code else "The passphrase kept in Settings ▸ Sealing: ")
    return keys_from(store, kind, secret)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("profile", nargs="?", type=Path)
    for root in ROOTS:
        parser.add_argument(f"--{root}", type=Path, help=f"the {root} folder, where it is not in PROFILE")
    what = parser.add_mutually_exclusive_group(required=True)
    what.add_argument("--to", type=Path, help="the empty folder to write every file into, in clear")
    what.add_argument("--list", action="store_true", help="say the files, write nothing")
    parser.add_argument("--code", action="store_true", help="open with the recovery code")
    parser.add_argument("--secret-stdin", action="store_true", help="read the passphrase or the code from the first line of the input")
    parser.add_argument("--key-stdin", action="store_true", help="read the key itself (32 bytes) from the input")
    parser.add_argument("--clients", action="store_true", help="clients' files too")
    args = parser.parse_args()

    folders = profile_folders(args)
    if args.to:
        check_target(args.to, folders)
    said = read_store_file(folders)
    store = None
    for key in root_key(args, said):
        try:
            store = Store(folders, said, key)
            break
        except Broken:
            continue
    if store is None:
        raise Broken("this opens nothing here: another passphrase, code or key is needed")

    os.umask(0o077)
    written = clients = passphrases = 0
    lost = []
    for root in ROOTS:
        for folder in store.root_folders(root):
            for name, rec in sorted(store.folder_list(folder).items()):
                path = f"{folder}/{name}"
                if key_passphrase(path):
                    passphrases += 1
                    continue
                if client_file(path) and not args.clients:
                    clients += 1
                    continue
                if args.list:
                    print(path)
                    continue
                try:
                    if not safe(path):
                        raise Broken("not a path of Sioul's")
                    content, note = store.read(path, rec)
                except Broken as e:
                    lost.append(f"{path}: {e}")
                    continue
                if note:
                    lost.append(f"{path}: {note}")
                target = args.to / path
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(content)
                written += 1
    for folder in store.made_again:
        print(f"{folder}: its list does not read, made again from its files.", file=sys.stderr)
    for one in lost:
        print(one, file=sys.stderr)
    if args.to:
        print(f"{written} files written in {args.to}.", file=sys.stderr)
    if clients:
        print(f"{clients} clients' files left out: add --clients for them.", file=sys.stderr)
    if passphrases:
        print(f"{passphrases} kept passphrases of OpenPGP keys left out.", file=sys.stderr)
    return 1 if lost else 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Broken as e:
        print(e, file=sys.stderr)
        sys.exit(2)
