#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
#
# The switch of the French guide from pages written by hand
# (website/fr/docs/*.md) to gettext catalogs (website/po/fr/*.po,
# docs/translating.md), done once and safe to run again until it is committed:
#
#   1. each French page seeds its page's catalog: its blocks are paired with
#      the English page's, a doubtful pair marked fuzzy (shown in English until
#      reviewed); a translation a reviewer settled in the catalog before is kept
#      while the French page still holds it word for word;
#   2. every catalog takes the English as it is now (i18n.py update);
#   3. the catalogs are checked: a translation that would break its page stops
#      the switch;
#   4. the French pages leave git (git rm): website/build.sh makes them from
#      the catalogs from now on, into the same place, which git ignores.
#
# Run it from a clean checkout of the branch, the French pages still tracked:
#   bash website/switch-to-po.sh
# then read what it says (French blocks left out, doubtful pairs) and commit:
#   git add website/po && git commit
# Needs Python 3.11 or newer with polib (pip install polib==1.2.0) and gettext
# (msgmerge, msgcat, msgfmt).
set -uo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo" || exit 1
python="${PYTHON:-python3}"
tool=website/i18n.py

fail() {
    echo "switch-to-po.sh: $*" >&2
    exit 1
}

echo "== 0. What the switch needs"
french=$(git ls-files -- 'website/fr/docs/*.md')
[ -n "$french" ] || fail "no French page is tracked by git: the switch is made already; the French guide is website/po/fr/ (docs/translating.md)."
git diff --quiet HEAD -- website/fr/docs website/po website/docs \
    || fail "website/docs, website/fr/docs or website/po hold changes not committed: commit or stash them first, so that the seed reads what git holds."
"$python" -c 'import polib' 2> /dev/null || fail "$python has no polib: pip install polib==1.2.0 (PYTHON=<another python> to use another)."
for tool_name in msgmerge msgcat msgfmt; do
    command -v "$tool_name" > /dev/null || fail "$tool_name is missing: install gettext (Fedora, Debian, Ubuntu: the package gettext)."
done
echo "$(echo "$french" | wc -l) French pages tracked; $("$python" "$tool" list | wc -l) English pages."

echo "== 1. Each French page seeds its catalog"
for page in $("$python" "$tool" list); do
    if [ -f "website/fr/docs/$page" ]; then
        "$python" "$tool" seed "website/docs/$page" "website/fr/docs/$page" "website/po/fr/${page%.md}.po" \
            || fail "seeding website/po/fr/${page%.md}.po failed (above)."
    else
        echo "$page: no French page; its catalog starts empty (the page shows in English)."
    fi
done
for page in $french; do
    [ -f "website/docs/${page#website/fr/docs/}" ] \
        || echo "$page: no English page; its text is not kept (git log keeps it)."
done

echo "== 2. Every catalog takes the English as it is now"
"$python" "$tool" update fr || fail "i18n.py update failed (above)."

echo "== 3. Nothing in the catalogs breaks a page"
report="$(mktemp)"
"$python" "$tool" check website/po/glossary-fr.tsv $(find website/po/fr -name '*.po' | sort) > "$report" 2>&1
status=$?
grep -E '^  error|^all|does not parse' "$report"
rm -f "$report"
[ "$status" -eq 0 ] || fail "some translations would break their page (the errors above): fix them in the French pages, run git checkout -- website/po, and run this again."

echo "== 4. The French pages leave git; build.sh makes them from the catalogs"
git rm -q -- $french || fail "git rm of the French pages failed (above)."
"$python" "$tool" pages fr || fail "the French pages could not be made back from the catalogs (above)."
git add -- website/po

echo "Done. Read the lines above (French blocks left out, doubtful pairs), then commit:"
echo "    git commit"
