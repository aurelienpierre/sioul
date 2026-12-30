# Translating the website: gettext catalogs

The user guide is written in English, in `website/docs/`. Every other language is a set of gettext catalogs, one per page: `website/po/fr/guide/rules.po` translates `website/docs/guide/rules.md`. The translated pages are made from the English page and its catalog at each build (`website/build.sh`, and the command line's build for `sioul docs`), into `website/fr/docs/`, which git ignores. Nobody writes a translated page by hand any more: a translation lives in its catalog, or nowhere.

The window's own words are another system, Fluent ([fluent.md](fluent.md)); the guide uses them (the French guide says **Porche**, **Maintenant**, « type »), and its glossary checks a few of them.

## Why catalogs, and not a copy of each page
Until December 2026 each French page was a full copy of its English page, kept by hand. From 11 November to 11 December 2026, 432 of the 436 commits that touched the English guide had to touch the French one too, and the French still drifted: a section in an old order, paragraphs the English had removed, "noui" for "oui" in a table. With catalogs:

- **Only the text is translated.** `website/i18n.py` cuts each English page into a skeleton (markup, heading ids, pictures' paths, indentation, tables' pipes) and messages: each paragraph, list item, heading's text, table cell (with its column's heading as context, so that French can agree each cell with its column), admonition title, caption, code block, and the front matter's title and description. The skeleton never reaches a translator, so a translation cannot break a table, an admonition, an anchor or a picture.
- **An English edit shows where the translation is behind, and nothing stale is shown.** gettext's `msgmerge` marks a changed message *fuzzy*, keeping its old English beside the old translation; a new message is untranslated. Until someone translates it, the page shows that passage in English and opens with a notice (« Traduction en cours ») saying how many passages are in English; a page less than half translated shows whole in English. An English change never blocks anything.
- **The translator sees only what changed**, the old English beside the new, never a whole page to compare.
- **Links and anchors are the English page's.** A translated heading keeps its English anchor (`rules.md#on-the-server` works in every language); links to the developers' notes, which exist in English only, go to the English site; a screenshot under `assets/screens/` is the language's own (`assets/screens/fr/…`) when that file exists.

What it costs: a translation cannot merge or reorder paragraphs, and an English sentence written twice on a page has one translation (a context, as for table cells, tells them apart where grammar needs it).

## The files
| What | Where |
|---|---|
| The English pages, the only source | `website/docs/*.md`, `website/docs/guide/*.md` |
| One catalog per page and language | `website/po/fr/<page>.po` |
| The glossary, Sioul's own words | `website/po/glossary-fr.tsv`, written by `python3 website/i18n.py glossary fr` from the glossary page's catalog and the rules in `i18n.py` (`GLOSSARY_RULES`: « genre » is never used for a kind of thing) |
| The tool | `website/i18n.py`; its tests `website/test_i18n.py` |
| The pages made (never edit them) | `website/fr/docs/` (git-ignored, but `llms.txt`) |
| The sentence the legal pages carry in translations only ("the English version prevails") | `NOTES` in `website/i18n.py`, a message of their catalog like any other |

What it needs: Python 3.11 or newer; for the commands that write catalogs, polib (`pip install polib==1.2.0`) and gettext (`msgmerge`, `msgcat`, `msgfmt`: the package `gettext` on Fedora, Debian and Ubuntu).

## Changing a page, and its translation
1. **Edit the English page only**, in `website/docs/`. Never `website/fr/docs/`: those pages are made at each build, and git ignores them.
2. **Update the catalogs**: `python3 website/i18n.py update`. Each catalog takes the English as it is now: changed English turns fuzzy (its old English kept), new English is untranslated, a new page gets a new catalog. It ends with what is left to do, page by page.
3. **Translate** what is left, in one of two ways:
    - in any gettext editor (Poedit, Lokalize, GNOME Translation Editor), or in a text editor: write the `msgstr`, then remove the `#, fuzzy` line and the `#|` lines of the old English;
    - or as JSON lines, the way an agent does: `python3 website/i18n.py todo website/po/fr/guide/rules.po website/po/glossary-fr.tsv` lists each message to do, with the old English and the old translation for a fuzzy one, and the glossary's terms it holds. Write one line per answer, `{"context": …, "english": …, "translation": …}` (`context` and `english` as `todo` gave them), then `python3 website/i18n.py fill website/po/fr/guide/rules.po answers.jsonl`, which takes them in and clears their marks.
4. **Check**: `python3 website/i18n.py check website/po/glossary-fr.tsv website/po/fr/guide/rules.po` must say 0 errors. Read its glossary notes and looks too.
5. **Look at the page**: `website/build.sh serve`, then the page under http://localhost:8000/fr/.
6. **Commit the English page and the catalogs together.**

A change of the English alone is fine: the French site then shows the new English passages, with the notice, until someone translates them. CI says, page by page, what is left (below).

### Rules for a translation
- **Keep the markup the message has**: the same `` ` `` code spans (their words may be translated, as in a placeholder), the same `**` bold marks where they mark the same button or label, the same inline HTML (`<kbd>`…).
- **Keep each link's target as the English writes it** inside the site (`rules.md#on-the-server`); the build adapts them. A link out of the site may point to a page in the reader's language.
- **Never write a heading id** (`{#…}`): the anchors are the English page's.
- **Use the window's words**: a button or a place in bold is named as `crates/sioul-core/locales/fr/sioul.ftl` names it; the glossary checks Sioul's own words. A kind of thing is « type », never « genre ».
- **French typography**: a narrow no-break space (U+202F) before `;`, `:`, `!` and `?`, and « » for quotations.

## What CI checks
The workflow `pages.yml`, before it builds the site, runs `python3 website/test_i18n.py` and `python3 website/i18n.py ci fr`:

- **It fails the job** (the site is not published) when an English page does not come back byte for byte from its cut (a construct the cutter does not know yet: `python3 website/i18n.py roundtrip website/docs/<page>.md` shows where), when a catalog does not parse (`msgfmt --check`, then the tool's own reader), or when a translation in use would break its page: a heading id inside it, links inside the site that differ from the English, a different number of code marks, different inline HTML. A fuzzy translation is never checked: it is not shown.
- **It reports, never fails**: page by page, what is translated, to review (fuzzy) and untranslated, after merging each catalog with the English as it is, in the run's summary and as warnings on the catalogs; and the glossary notes (a term of the glossary the translation does not use, a word it never uses), in the log. Then `website/build.sh --strict` builds the made pages, and stops at a link to nothing.

## For AI agents
Agents follow the same steps, with `todo` and `fill`. For a fuzzy message, change only what the English changed (`english_before` against `english`), keeping the rest of `translation_before`; read the glossary terms `todo` lists; never edit `website/fr/docs/` or a heading id. An agent that edits a guide page updates its catalogs in the same commit, and translates what it changed when it can; what it leaves shows in English with the notice until done.

## Adding a page, removing one
A new English page gets its catalog from `update` (the page shows in English until translated), and its line in the navigation of `website/zensical.toml` and `website/zensical-fr.toml`. A page removed in English: `update` says its catalog is left; `git rm` it.

## A new construct in the pages
The cutter knows what the guide uses: front matter, headings with or without `{#id}`, paragraphs (with their lazy lines), list items nested by four spaces, tables, admonitions (`!!!`, `???`) and their indented bodies, fenced code, `<figure>`, `<figcaption>`, `<span id>` anchors, lines of markup alone. A new construct (content tabs `=== "…"`, definition lists) would be cut as a plain paragraph, its markup inside the message, until the cutter learns it; the round trip and CI catch a page it loses, not a clumsy cut. Teach it in `cut_block`, and add the construct to `SAMPLE` in `website/test_i18n.py`.

## How French moved to catalogs
`website/switch-to-po.sh`, run once in December 2026: each French page seeded its catalog (`i18n.py seed`, pairing the French blocks with the English ones section by section, by their anchors, then block by block), the doubtful pairs and the drift were reviewed, and the French pages left git. The script refuses to run once no French page is tracked.
