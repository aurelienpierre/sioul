# Tags' looks: an icon, and a colour if you want one

Every type of thing you sort has tags of its own: mail has topics, tasks and events have categories (iCalendar's `CATEGORIES`, one set for both), notes have tags, bookmarks have categories. Each set stays its type's own; no list is shared between types. What they share is how a tag looks and how you change it.

## The look

A tag's look is its name, an icon, and a colour.

- **The name** is the tag's own: a topic's name, a category as `CATEGORIES` carries it. Renaming a topic keeps its mail and its look (the look is kept under the topic's id). Categories are compared without case: "Admin" and "admin" are one category, with one look.
- **The icon** is optional and none by default. Any icon of KDE's Breeze set may be chosen (below).
- **The colour** is optional and off by default. A tag with no colour is drawn in the text's colour: monochrome by default. Turned on, the colour offers the theme's accessible palette first (`Theme.qml`'s `palette`, the colours the window's accents are checked with for contrast and colour blindness: `tools/check-colour.py`), then any colour.

The icon goes before the name, wherever the tag shows: a topic in a computer's mailbox rows (a phone's rows show its colour alone, as each keeps to twelve objects), the search's and the folders' rows, the reader and the Topic filter; a category on a task's card (`TagChip.qml` in `TaskPanel.qml`), on an event's card (`EventCard.qml`) and in the agenda's rows (What comes, a phone's Month: `ItemRow.qml`, quiet and without an edge, after the row's line), and in the settings' blocks. The colour, when chosen, tints the chip's edge, its icon and its name. A colour of the palette is kept as its light-page value and drawn as the dark page's accent of the same place (`Theme.tagColour`), so it passes the same contrast checks in both themes; a colour of your own is drawn as chosen, and the editing block says when it reads poorly against the page (under 3:1). An event's categories are read with its times (`agenda::Occurrence::categories`, every `CATEGORIES` line, each category once without case; none for a busy time of an agenda shared for its availability only) and given to its card and to its rows (`Detail::categories`). Not shown yet: categories in the task lists' rows (the lists show none today) and on the Day's and the Week's timeline blocks, which keep to their title and time.

### Why it works this way

Monochrome by default, so that colour stays a choice: the colours that already mean something (an address's, a calendar's, a warning's) keep their meaning, and a list of tags does not turn into a rainbow nobody asked for. The icon helps whoever reads shapes faster than words; it is never a tag's only sign, the name always shows.

## One editing block

The same block (`TagLookEditor.qml`) edits every tag's look, from its type's own settings: Mail ⚙ ▸ Topics, Tasks ⚙ ▸ Categories, Agenda ⚙ ▸ Categories. It holds the name (where the type lets a tag be renamed there), the icon picker (a search field, the results as a grid, the chosen icon shown, "No icon"), and the colour (a switch, off by default; the palette, then a custom colour). The chip (`TagChip.qml`) shows a tag the same way everywhere.

### Suggested icons

A topic started from a preset shows a suggested icon until you change it, still in the text's colour; nothing is written until you do. Taking it away writes `icon = ""`, so it stays away.

| Preset topic | Suggested icon |
|---|---|
| Bank | `view-bank` |
| Taxes | `taxes-finances` |
| Health | `love` |
| Insurance | `view-certificate` |
| Housing | `go-home` |
| Phone and internet | `smartphone` |
| School and childcare | `applications-education-symbolic` |
| Administration | `document-sign` |
| Sign-in and security | `lock` |
| Orders and deliveries | `package` |
| Travel and transport | `transport-mode-flight` |
| Online services | `globe` |
| Social networks | `social` |
| Newsletters | `view-pim-news` |

The list is `looks::SUGGESTED`; its test checks that every preset of `presets/topics.json` has one, that each is bundled, and that each is drawn in one colour (so it takes the text's).

## Kept in the shared settings

Looks are kept in `config.toml`, which every device shares, so every Sioul (computers, tablets, phones) shows the same:

```toml
[looks.topic.bank]          # a topic, by its id
icon = "view-bank"

[looks.category.admin]      # a category, by its name in lower case
icon = "document-sign"
colour = "#27ae60"
```

- The types: `topic`, `category`, `note`, `bookmark`.
- `icon`: a Breeze icon's name. An icon this device does not bundle (a newer Breeze's) is not shown, and stays written.
- `colour`: `#rrggbb`.
- A look with neither is not written; the table goes with its last look.
- **Older devices**: the keys are new and additive, so the settings' format does not change. A Sioul before them reads the file and passes over `[looks]`; when it writes the file, it edits it in place and keeps the table as it is. The sharing carries each key apart (`looks.topic.bank.icon` is one entry, its `colour` another), so two devices changing one each in the same exchange keep both (`share::tests::tags_looks_travel_a_key_at_a_time`).

The code: `crates/sioul-core/src/looks.rs` (`look`, `set`, `rename`, `search_icons`), the window's `tag_looks` property and `set_tag_look`, `icon_search` (`crates/sioul-app/src/backend.rs`).

## The icons: Breeze's whole set

Sioul ships KDE's Breeze icons (`breeze-icons` 6.32.0, the icons of KDE Plasma) whole, on every system: Linux, Windows, macOS and Android.

- **Licence**: LGPL-3.0-or-later, which a GPL-3.0-or-later program may carry. Its text goes along (`crates/sioul-app/tag-icons/COPYING-ICONS`) and `NOTICES.md` names it.
- **Bundled**: `tools/bundle-tag-icons.py` copies every icon once, at one size (22 pixels where Breeze draws it; else 16, 32, then the nearest), from the light theme, into one flat folder, `crates/sioul-app/tag-icons/`, compiled into the program as Qt resources (`qrc:/tags/<name>.svg`). They are read by their path, never through Qt's icon themes, so seven thousand files cost a phone's start nothing. An icon drawn in one colour is tinted with the theme's text colour (or the tag's colour), light or dark alike, so Breeze's dark copy is not needed; an icon drawn in colours of its own (an application's, a document type's) is shown as drawn.
- **Weight**: 7,035 icons, 15.9 MB as files, 5.9 MB compressed as Qt's resources keep them (zlib, measured by the tool on each run). Each package grows by about that much: the program's binary on Linux, Windows and macOS, the `.so` inside the Android package (whose zip compresses it again, little, as it is already compressed).
- **The search**: the index is made at build time (`crates/sioul-core/build.rs`, from `crates/sioul-core/data/breeze-icons.tsv`): each icon's name, the words of its name, and its Breeze folder (actions, places, status, apps…). A search matches icons whose words begin with every word typed; the exact name comes first, then icons in one colour, shorter names first. French words go through a small file of synonyms (`crates/sioul-core/data/icon-words-fr.tsv`: "facture" finds the financial icons, "colis" the package), searched without accents. Seven thousand short entries: a search is a scan of a static table, instant on a phone.
