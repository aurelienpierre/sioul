#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Trim the oldest Cargo build units when this checkout's target tree grows too large."""

import argparse
import os
import shutil
import stat
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
TARGET = REPO / "target"
MAX_BYTES = 12 * 1024**3
TRIM_BYTES = 10 * 1024**3


def tree_stats(path: Path) -> tuple[int, float]:
    size = 0
    newest = path.stat().st_mtime
    inodes: set[tuple[int, int]] = set()
    for root, dirs, files in os.walk(path, followlinks=False):
        root_path = Path(root)
        dirs[:] = [name for name in dirs if not (root_path / name).is_symlink()]
        for name in dirs + files:
            item = root_path / name
            try:
                info = item.stat(follow_symlinks=False)
            except FileNotFoundError:
                continue
            newest = max(newest, info.st_mtime)
            if stat.S_ISREG(info.st_mode):
                inode = (info.st_dev, info.st_ino)
                if inode not in inodes:
                    inodes.add(inode)
                    size += getattr(info, "st_blocks", 0) * 512 or info.st_size
    return size, newest


def build_units() -> list[tuple[Path, int, float]]:
    units = []
    for profile in ("debug", "release"):
        for kind in ("build", "incremental"):
            parent = TARGET / profile / kind
            if not parent.is_dir():
                continue
            for path in parent.iterdir():
                if path.is_dir() and not path.is_symlink():
                    size, newest = tree_stats(path)
                    units.append((path, size, newest))
    return units


def cargo_is_running() -> list[str]:
    proc = Path("/proc")
    if not proc.is_dir():
        raise RuntimeError("safe process checking requires Linux /proc")

    running = []
    for entry in proc.iterdir():
        if not entry.name.isdigit():
            continue
        try:
            executable = (entry / "exe").resolve().name
            if executable not in {"cargo", "rustc"}:
                continue
            cwd = (entry / "cwd").resolve()
            environment = (entry / "environ").read_bytes().split(b"\0")
        except (FileNotFoundError, PermissionError, ProcessLookupError):
            continue
        target_dir = next(
            (value.split(b"=", 1)[1] for value in environment if value.startswith(b"CARGO_TARGET_DIR=")),
            None,
        )
        uses_repo = cwd == REPO or REPO in cwd.parents
        configured_target = Path(os.fsdecode(target_dir)) if target_dir is not None else None
        if configured_target is not None and not configured_target.is_absolute():
            configured_target = cwd / configured_target
        uses_target = configured_target is not None and configured_target.resolve() == TARGET
        if uses_repo or uses_target:
            running.append(f"{executable} (pid {entry.name})")
    return running


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--apply",
        action="store_true",
        help="delete the oldest build units (otherwise only report what would be removed)",
    )
    args = parser.parse_args()

    # A link: one build folder for several checkouts, kept elsewhere. Its oldest
    # units are the external libraries, which are exactly what it is kept for.
    if TARGET.is_symlink():
        print(f"target/ is a link to {TARGET.resolve()}, shared and kept elsewhere; nothing pruned")
        return 0
    if not TARGET.is_dir():
        print("target/ does not exist; nothing to prune")
        return 0
    if args.apply:
        running = cargo_is_running()
        if running:
            raise RuntimeError(f"refusing to prune while Cargo is running: {', '.join(running)}")

    total, _ = tree_stats(TARGET)
    if total <= MAX_BYTES:
        print(f"target/ uses {total / 1024**3:.1f} GiB; below the {MAX_BYTES / 1024**3:.0f} GiB limit")
        return 0

    print(f"target/ uses {total / 1024**3:.1f} GiB; trimming toward {TRIM_BYTES / 1024**3:.0f} GiB")
    action = "would remove" if not args.apply else "removing"
    for path, size, newest in sorted(build_units(), key=lambda unit: (unit[2], str(unit[0]))):
        if total <= TRIM_BYTES:
            break
        if size == 0:
            continue
        print(f"{action} {path.relative_to(TARGET)} ({size / 1024**3:.2f} GiB)")
        if args.apply:
            shutil.rmtree(path)
        total -= size

    if args.apply:
        total, _ = tree_stats(TARGET)
        print(f"target/ now uses {total / 1024**3:.1f} GiB")
        if total > TRIM_BYTES:
            print("target/ remains above the trim target; no more eligible build units", file=sys.stderr)
            return 1
    elif total > TRIM_BYTES:
        print(f"target/ would still use about {total / 1024**3:.1f} GiB; no more eligible build units")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError) as error:
        print(f"target GC: {error}", file=sys.stderr)
        sys.exit(1)
