#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
#
# Builds Sioul's website into website/site/ (the French guide into
# website/site/fr/), here and in the Pages workflow (.github/workflows/pages.yml).
#
# The developers' section is the design notes of ../docs, as they are: they are
# copied into docs/dev/ at each build (git-ignored there, but for the
# docs/dev/index.md written for the site), never by hand. On the copies only,
# links that leave ../docs (to ../examples, ../packaging…) are turned into
# their address on GitHub, since the site does not hold those files.
#
# The API reference is made from the code's own comments (docs/dev/api.md).
# The QML files' page, docs/dev/qml.md, is written at each build by
# ../tools/qml-docs.py (git-ignored, as the copied notes are). With --api,
# rustdoc documents the five crates, their private items included (into
# target/doc/, where `cargo doc` puts it), and javadoc the Android code; both
# are copied into site/api/rust/ and site/api/java/ once Zensical has built
# the site. --api-only makes them and copies them into the site built before,
# touching nothing else: the workflow builds the site first, then the
# references, so that a reference that fails never holds back the guide.
#
#   website/build.sh             build into website/site/
#   website/build.sh --strict    stop at the first warning (the workflow does)
#   website/build.sh --api       also the Rust and Java references (with --strict,
#                                their warnings stop the build too)
#   website/build.sh --api-only  the references alone, into the site built before
#                                (the workflow runs --strict, then --strict --api-only)
#   website/build.sh serve       build, then show it at http://localhost:8000/
#                                while you edit (run it again after changing ../docs)
#
# The French pages are made from the catalogs in website/po/fr/ by
# website/i18n.py at each build (docs/translating.md); never edit fr/docs/*.md,
# which git ignores.
#
# Needs Python 3.11 or newer, and Zensical: pip install zensical==0.0.67
# --api and --api-only also need Rust (cargo), Qt 6's development files (the
# window's crate builds its QML module even to be documented:
# docs/building.md), and a JDK (javadoc). Android's android.jar (the SDK's
# platforms;android-36, found by ANDROID_JAR, ANDROID_HOME, ANDROID_SDK_ROOT,
# else ~/Android/Sdk) links Android's classes to Android's own reference;
# without it the Java reference is made all the same, those classes unlinked
# (never with --strict).
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# --api and --api-only are this script's own; every other argument goes on to
# Zensical, as before (each is shifted off the front of the list and put back
# at its end).
api=no
api_only=no
strict=no
for argument in "$@"; do
    shift
    case "$argument" in
        --api) api=yes ;;
        --api-only) api=yes api_only=yes ;;
        *)
            [ "$argument" != --strict ] || strict=yes
            set -- "$@" "$argument"
            ;;
    esac
done

if [ "$api_only" = no ] && ! command -v zensical >/dev/null; then
    echo "build.sh: Zensical is not installed: python3 -m venv <folder>, then <folder>/bin/pip install zensical==0.0.67 and run this again with <folder>/bin on PATH." >&2
    exit 1
fi
if [ "$api_only" = yes ] && [ ! -f "$here/site/index.html" ]; then
    echo "build.sh: --api-only adds the references to the site built before: run website/build.sh first." >&2
    exit 1
fi

# The site's pages: the notes copied, the QML page written, the French
# guide's pictures. --api-only leaves the site as it was built.
if [ "$api_only" = no ]; then
    python3 - "$here" <<'PY'
import re
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

website = Path(sys.argv[1]).resolve()
root = website.parent
notes = root / "docs"
dev = website / "docs" / "dev"
repository = "https://github.com/aurelienpierre/sioul"

# The site's own pages in docs/dev/, written for it and kept by git.
own = {"index.md", "api.md"}

# What was copied last time goes: a note removed from ../docs leaves the site.
dev.mkdir(parents=True, exist_ok=True)
for entry in dev.iterdir():
    if entry.name in own:
        continue
    if entry.is_dir():
        shutil.rmtree(entry)
    else:
        entry.unlink()

link = re.compile(r'(\]\()(<[^>]*>|[^)\s]+)((?:\s+"[^"]*")?\))')
reference = re.compile(r'^(\s{0,3}\[[^\]]+\]:\s*)(\S+)')
fence = re.compile(r'^\s*(```|~~~)')


def on_github(target: str, source: Path) -> str | None:
    """GitHub's address for a relative link that leaves ../docs, else None."""
    bare = target.strip("<>")
    if not bare or bare.startswith(("#", "/")) or re.match(r"^[a-z][a-z0-9+.-]*:", bare, re.I):
        return None
    path, hash_sign, anchor = bare.partition("#")
    resolved = (source.parent / path).resolve()
    if resolved.is_relative_to(notes) or not resolved.is_relative_to(root):
        return None
    kind = "tree" if resolved.is_dir() else "blob"
    return f"{repository}/{kind}/main/{resolved.relative_to(root).as_posix()}{hash_sign}{anchor}"


item = re.compile(r"^( *)([-*+]|\d+[.)])( +)(.*\n?)$")


def lists(text: str) -> str:
    """Lists as the site's Markdown reads them: the notes are written for
    GitHub, where a list may follow a line of text and nest by two or three
    spaces; Python-Markdown wants a blank line before a list and four spaces
    a level. Code is left alone.

    Python-Markdown also reads a block (lines between blank lines) that
    starts indented as wholly inside the item above it: an item less
    indented than such a block's first line would be swallowed into it, as
    text or as a deeper item. Such an item starts a block of its own (a blank
    line before it). And a paragraph after a blank line belongs, as on GitHub,
    to the item its indentation is under, not always to the deepest one."""
    out, in_code, levels = [], False, []
    previous = ""
    # The indentation of the block's first line, as written out; the depth of
    # the paragraph going on inside a list (None: none, or a lazy one).
    block, paragraph = 0, None
    for line in text.splitlines(keepends=True):
        if fence.match(line):
            in_code = not in_code
        found = None if in_code else item.match(line)
        if found:
            indent = len(found.group(1))
            if not levels:
                levels = [indent]
                # A list right under a line of text starts its own block.
                if previous.strip() and not item.match(previous) and not previous.lstrip().startswith(("|", ">", "#")):
                    out.append("\n")
                    previous = "\n"
            elif indent > levels[-1]:
                levels.append(indent)
            else:
                while len(levels) > 1 and levels[-1] > indent:
                    levels.pop()
            line = " " * (4 * (len(levels) - 1)) + found.group(2) + " " + found.group(4)
            # Less indented than its block's start: a block of its own, or it is swallowed.
            if previous.strip() and 4 * (len(levels) - 1) < block:
                out.append("\n")
                previous = "\n"
            paragraph = None
        elif not in_code and line.strip() and not line.startswith(" "):
            # A line of text at the margin ends the list (or continues the item lazily).
            if not (levels and previous.strip() and item.match(previous)):
                levels = []
            paragraph = None
        elif not in_code and line.strip() and levels:
            # A line inside an item: under its item's text. After a blank line,
            # under the item its indentation is under (GitHub's reading); a
            # paragraph's next lines go with it; without a blank line, the
            # deepest item's text goes on (a lazy continuation).
            if not previous.strip():
                indent = len(line) - len(line.lstrip(" "))
                paragraph = max(1, sum(1 for level in levels if level < indent))
            depth = paragraph if paragraph is not None else len(levels)
            line = " " * (4 * depth) + line.lstrip(" ")
        elif not line.strip():
            pass
        if line.strip() and not previous.strip():
            block = len(line) - len(line.lstrip(" "))
        out.append(line)
        previous = line
    return "".join(out)


# The shapes that once broke a page, checked at each build: an item after a
# paragraph or a nested list resumed past a blank line stays an item of its
# own list, never text of the paragraph above nor a deeper item; a lazy line
# under an item is left as it was.
for shape, wanted in [
    ("- A\n  - a1\n\n  Text of A.\n- B\n", "- A\n    - a1\n\n    Text of A.\n\n- B\n"),
    ("- A\n  - a1\n\n  - a2\n- B\n", "- A\n    - a1\n\n    - a2\n\n- B\n"),
    ("- A\n\n  | x |\n  |---|\n  | 1 |\n- B\n", "- A\n\n    | x |\n    |---|\n    | 1 |\n\n- B\n"),
    ("- A\n  goes on\n- B\n", "- A\n    goes on\n- B\n"),
]:
    if lists(shape) != wanted:
        sys.exit(f"build.sh: lists() reads {shape!r} as {lists(shape)!r}, not {wanted!r}")


def rewrite(text: str, source: Path) -> str:
    out, in_code = [], False
    for line in text.splitlines(keepends=True):
        if fence.match(line):
            in_code = not in_code
        if not in_code:
            line = link.sub(lambda m: m.group(1) + (on_github(m.group(2), source) or m.group(2)) + m.group(3), line)
            line = reference.sub(lambda m: m.group(1) + (on_github(m.group(2), source) or m.group(2)), line)
        out.append(line)
    return lists("".join(out))


for source in sorted(notes.rglob("*")):
    if source.is_dir() or any(part.startswith(".") for part in source.relative_to(notes).parts):
        continue
    target = dev / source.relative_to(notes)
    if target.parent == dev and target.name in own | {"qml.md"}:
        print(f"build.sh: ../docs/{target.name} is left out: docs/dev/{target.name} is the site's own page.", file=sys.stderr)
        continue
    target.parent.mkdir(parents=True, exist_ok=True)
    if source.suffix == ".md":
        target.write_text(rewrite(source.read_text(encoding="utf-8"), source), encoding="utf-8")
    else:
        shutil.copy2(source, target)

# The QML files' page, from their comments: needs Python alone, so it is
# written at every build, --api or not.
subprocess.run([sys.executable, str(root / "tools" / "qml-docs.py"), "--out", str(dev / "qml.md")], check=True)

# Every page in the navigation, and every note listed there.
config = tomllib.loads((website / "zensical.toml").read_text(encoding="utf-8"))


def listed(items):
    for item in items:
        if isinstance(item, str):
            yield item
        elif isinstance(item, dict):
            for value in item.values():
                yield from ([value] if isinstance(value, str) else listed(value))


pages = website / "docs"
in_nav = {entry for entry in listed(config["project"]["nav"]) if entry.endswith(".md")}
copied = {p.relative_to(pages).as_posix() for p in dev.rglob("*.md")}
for entry in sorted(in_nav):
    if not (pages / entry).is_file():
        print(f"build.sh: the navigation (website/zensical.toml) names {entry}, which is not there.", file=sys.stderr)
for entry in sorted(copied - in_nav):
    print(f"build.sh: {entry} is on the site but not in its navigation: add it to website/zensical.toml.", file=sys.stderr)
PY

    # The French guide (fr/): each page is made from its English page and its
    # catalog, website/po/fr/<page>.po (docs/translating.md), into fr/docs/,
    # where git ignores it. A passage not translated yet, or changed in English
    # since, shows in English, and the page says so in a notice; a page under
    # half translated shows whole in English. The pictures and styles are
    # shared, copied in at each build (git-ignored there too).
    rm -rf "$here/fr/docs/assets"
    cp -r "$here/docs/assets" "$here/fr/docs/assets"
    if ! python3 "$here/i18n.py" pages fr; then
        echo "build.sh: the French pages could not be made from website/po/fr/ (the lines above say why; python3 website/i18n.py pages fr runs this step alone)." >&2
        exit 1
    fi
fi

cd "$here"
if [ "$api_only" = no ] && [ "${1:-}" = "serve" ]; then
    [ "$api" = no ] || echo "build.sh: serve shows the site without the Rust and Java references; cargo doc --open shows the Rust one." >&2
    exec zensical serve
fi

# The Rust and Java references, made before the site, so that a missing tool
# or a failing build stops at once; copied in after it, since Zensical's
# --clean empties site/.
if [ "$api" = yes ]; then
    root="$(dirname "$here")"
    for tool in cargo javadoc; do
        if ! command -v "$tool" >/dev/null; then
            echo "build.sh: the API reference needs $tool: Rust (https://rustup.rs) for cargo, a JDK for javadoc." >&2
            exit 1
        fi
    done

    # Rust: one crate at a time, its private items included (the window's
    # modules are all private, and a contributor reads them too). The command
    # line's crate is the program `sioul`: its pages are in sioul/. With
    # --strict, rustdoc's warnings (a link to nothing, an unclosed tag) are errors.
    flags="${RUSTDOCFLAGS:-}"
    [ "$strict" = no ] || flags="$flags -D warnings"
    for crate in sioul-core sioul-sync sioul-learn sioul-cli sioul-app; do
        (cd "$root" && RUSTDOCFLAGS="$flags" cargo doc --locked --no-deps --document-private-items -p "$crate")
    done
    # Where cargo builds: target/, unless CARGO_TARGET_DIR or a cargo configuration says otherwise.
    rust_doc="$(cd "$root" && cargo metadata --format-version 1 --no-deps --locked | python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')/doc"

    # Java: the Android side (../android/package/src), its private members
    # included, made in a folder of its own. Android's classes link to
    # Android's reference by android.jar's package names, nothing fetched;
    # the JDK's own link to Oracle's, as javadoc does by itself. The Android
    # libraries the code names beside android.jar (androidx.webkit) are read
    # from the JVM checks' stand-ins, never documented here.
    java="$(mktemp -d)"
    trap 'rm -rf "$java"' EXIT
    jar="${ANDROID_JAR:-}"
    if [ -n "$jar" ] && [ ! -f "$jar" ]; then
        echo "build.sh: ANDROID_JAR names $jar, which is not there." >&2
        exit 1
    fi
    if [ -z "$jar" ]; then
        for sdk in "${ANDROID_HOME:-}" "${ANDROID_SDK_ROOT:-}" "$HOME/Android/Sdk"; do
            if [ -n "$sdk" ] && [ -f "$sdk/platforms/android-36/android.jar" ]; then
                jar="$sdk/platforms/android-36/android.jar"
                break
            fi
        done
    fi
    options=(-private -encoding UTF-8 -docencoding UTF-8 -charset UTF-8 -notimestamp -quiet -linksource
        -windowtitle "Sioul's Android code" -doctitle "Sioul's Android code"
        -sourcepath "$root/android/package/src:$root/android/jvm-checks/androidx" -d "$java/html")
    if [ -n "$jar" ]; then
        mkdir "$java/android"
        python3 - "$jar" "$java/android/element-list" <<'LIST'
import sys
import zipfile

# Android's own packages (android.*, dalvik.*, org.json), as javadoc's
# element-list: java.* and javax.* are the JDK's, linked to Oracle's. The
# name element-list, rather than package-list, makes javadoc link a method
# as Android's pages name it: #getResultCode(), not #getResultCode--.
names = zipfile.ZipFile(sys.argv[1]).namelist()
packages = sorted({n.rsplit("/", 1)[0].replace("/", ".") for n in names if n.endswith(".class") and "/" in n})
kept = [p for p in packages if p.startswith(("android.", "dalvik.")) or p == "org.json"]
with open(sys.argv[2], "w", encoding="utf-8") as listing:
    listing.write("\n".join(kept) + "\n")
LIST
        # The comments are checked (their HTML, their references), not asked
        # to name every parameter.
        options+=(--class-path "$jar" -linkoffline https://developer.android.com/reference/ "$java/android" -Xdoclint:all,-missing)
        [ "$strict" = no ] || options+=(-Werror)
    elif [ "$strict" = yes ]; then
        echo "build.sh: --strict --api needs Android's android.jar (the Android SDK's platforms;android-36; ANDROID_JAR may name it)." >&2
        exit 1
    else
        echo "build.sh: no android.jar (ANDROID_JAR, or ANDROID_HOME with platforms;android-36): Android's classes stay unlinked in the Java reference." >&2
        options+=(--ignore-source-errors -Xdoclint:none)
    fi
    if ! javadoc "${options[@]}" com.aurelienpierre.sioul; then
        if [ "$strict" = yes ] || [ ! -f "$java/html/index.html" ]; then
            echo "build.sh: javadoc failed (above)." >&2
            exit 1
        fi
        echo "build.sh: javadoc found faults in the comments (above); the Java reference is made all the same." >&2
    fi
fi

# English first: its build empties site/, French goes into site/fr/ after.
if [ "$api_only" = no ]; then
    zensical build --clean "$@"
    zensical build --clean -f zensical-fr.toml "$@"
    # Zensical skips dot folders: the funding manifest's pointer is copied by hand.
    cp -r "$here/docs/.well-known" "$here/site/.well-known"

    # Give AI agents the website's Markdown source, page by page: no rendered
    # pages, sidebar, or hand-maintained duplicate. The directory layout is
    # kept so relative links between copied pages continue to work. Each
    # language gets an index, ai/llms.txt and fr/ai/llms.txt: one line per
    # page, its title and the description of its front matter (else its
    # first sentence), the guide first, then the other pages, then the
    # developers' notes. No file holds every page at once: the English guide
    # alone is about 1.7 MB, more than an agent reads (docs/mcp.md, "The
    # offline website documentation"). /llms.txt and /fr/llms.txt, the site's
    # own pages, point here.
    python3 - "$here" <<'PY'
import re
import sys
from pathlib import Path

website = Path(sys.argv[1]).resolve()
front_matter = re.compile(r"\A---\r?\n(.*?)\r?\n---\r?\n", re.S)


def field(meta: str, key: str) -> str:
    """A front matter's value of `key`, unquoted; "" when it has none."""
    found = re.search(rf"^{key}:\s*(.*)$", meta, re.M)
    if not found:
        return ""
    value = found.group(1).strip()
    if len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'":
        value = value[1:-1]
    return value.strip()


def first_sentence(body: str) -> str:
    """The first sentence of the first paragraph of text, at most 200 characters."""
    for paragraph in body.split("\n\n"):
        paragraph = paragraph.strip()
        if paragraph and not paragraph.startswith(("#", "<", "!", "|", "```", "-", "*", ">")):
            flat = " ".join(paragraph.split())
            sentence = flat.split(". ")[0].rstrip(".") + "."
            return sentence if len(sentence) <= 200 else sentence[:199].rstrip() + "…"
    return ""


for source, target, language in (
    (website / "docs", website / "site" / "ai", "en"),
    (website / "fr" / "docs", website / "site" / "fr" / "ai", "fr"),
):
    target.mkdir(parents=True, exist_ok=True)
    groups = {"guide": [], "other": [], "dev": []}
    for page in sorted(source.rglob("*.md")):
        relative = page.relative_to(source)
        text = page.read_text(encoding="utf-8")
        found = front_matter.match(text)
        meta = found.group(1) if found else ""
        content = text[found.end():] if found else text
        destination = target / relative
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_text(content, encoding="utf-8")
        heading = re.search(r"^#\s+(.+)$", content, re.M)
        title = field(meta, "title") or (heading.group(1).strip() if heading else relative.stem.replace("-", " ").title())
        title = re.sub(r"\s*\{#.+\}$", "", title)
        description = field(meta, "description") or first_sentence(content)
        group = relative.parts[0] if len(relative.parts) > 1 and relative.parts[0] in groups else "other"
        groups[group].append((relative.as_posix(), title, description))

    if language == "fr":
        lines = [
            "# Documentation Sioul en Markdown",
            "",
            "> Chaque page du site français, en Markdown, une ligne par page : son titre, son adresse et ce qu’elle dit. Chaque page est un fichier Markdown à part, à lire seul ; ses liens relatifs sont conservés. Aucun fichier ne réunit toutes les pages.",
            "",
            "Pour configurer Sioul, commencez par [Les paramètres](guide/settings.md), puis lisez [Utiliser un agent d’IA](guide/ai-agent.md) et [Installer](guide/install.md). Un agent sur un ordinateur où Sioul est installé lit la même documentation sans réseau : `sioul docs` dans un terminal, ou l’outil `docs` du serveur MCP. Les notes des développeurs sont en anglais : [index anglais](https://sioul.aurelienpierre.com/ai/llms.txt).",
        ]
        headings = {"guide": "Le guide", "other": "Les autres pages", "dev": "Les notes des développeurs"}
    else:
        lines = [
            "# Sioul documentation in Markdown",
            "",
            "> Every page of the English website in Markdown, one line per page: its title, its address and what it says. Each page is a separate Markdown file, to be read on its own; relative links are preserved. No file holds every page at once.",
            "",
            "For setup, start with [Settings](guide/settings.md), then read [Using an AI agent](guide/ai-agent.md) and [Install](guide/install.md). An agent on a computer where Sioul is installed reads the same documentation offline: `sioul docs` in a terminal, or the MCP server's `docs` tool. French pages: [French index](https://sioul.aurelienpierre.com/fr/ai/llms.txt).",
        ]
        headings = {"guide": "The guide", "other": "Other pages", "dev": "Developers' notes"}
    for group, entries in groups.items():
        if not entries:
            continue
        lines.extend(["", f"## {headings[group]}", ""])
        separator = "\u202f: " if language == "fr" else ": "
        lines.extend(f"- [{title}]({path})" + (f"{separator}{description}" if description else "") for path, title, description in entries)
    (target / "llms.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
PY
fi

if [ "$api" = yes ]; then
    # Sioul's crates, their sources' pages, and rustdoc's own files beside them
    # (its scripts and styles, the search index, the list of crates); an
    # earlier copy goes first (--api-only, over a site that had one).
    crates=(sioul_core sioul_sync sioul_learn sioul sioul_app)
    rm -rf "$here/site/api"
    mkdir -p "$here/site/api/rust/src" "$here/site/api/java"
    for crate in "${crates[@]}"; do
        cp -r "$rust_doc/$crate" "$here/site/api/rust/"
        cp -r "$rust_doc/src/$crate" "$here/site/api/rust/src/"
    done
    # target/doc/ may also hold other crates' pages, from another `cargo doc`
    # (a folder with an all.html is a crate's): they are left behind.
    others=()
    for entry in "$rust_doc"/*; do
        name="${entry##*/}"
        case " ${crates[*]} src " in
            *" $name "*) continue ;;
        esac
        if [ -f "$entry/all.html" ]; then
            others+=("$name")
        else
            cp -r "$entry" "$here/site/api/rust/"
        fi
    done
    if [ "${#others[@]}" -gt 0 ]; then
        echo "build.sh: target/doc/ also holds ${others[*]}: the copied list of crates and the search name them too (remove target/doc/ to start afresh)." >&2
    fi
    cp -r "$java/html/." "$here/site/api/java/"
    # The Rust reference lightened (sitesize.py: each page's blanket
    # implementations, and other crates' implementors' lists, left out; the
    # code's own pages replaced by links to the same lines on GitHub, at this
    # commit): rustdoc's 400 MB would take more than a third of what GitHub
    # Pages publishes. target/doc/ keeps everything for cargo doc --open.
    # Out of a git checkout, the code's pages stay.
    trim=(python3 "$here/sitesize.py" trim-rustdoc "$here/site/api/rust")
    if commit="$(git -C "$root" rev-parse --verify HEAD 2>/dev/null)"; then
        trim+=(--sources "https://github.com/aurelienpierre/sioul/blob/$commit/" --repository "$root"
            --crate sioul_core=crates/sioul-core/src --crate sioul_sync=crates/sioul-sync/src
            --crate sioul_learn=crates/sioul-learn/src --crate sioul=crates/sioul-cli/src
            --crate sioul_app=crates/sioul-app/src)
    fi
    "${trim[@]}"
fi
