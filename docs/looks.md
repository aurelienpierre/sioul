# Tags' looks: an icon, and a colour if you want one

Every type of thing you sort has tags of its own: mail has topics, tasks and events have categories (iCalendar's `CATEGORIES`, one set for both), notes have tags, bookmarks have categories, contacts have categories (vCard's `CATEGORIES`), supplies have a category each, papers and letters have tags. Each set stays its type's own; no list is shared between types: a note's tag "car" and a paper's tag "car" each have their own look. What they share is how a tag looks and how you change it.

## The look

A tag's look is its name, an icon, and a colour.

- **The name** is the tag's own: a topic's name, a category as `CATEGORIES` carries it. Renaming a topic keeps its mail and its look (the look is kept under the topic's id). Categories are compared without case: "Admin" and "admin" are one category, with one look.
- **The icon** is optional and none by default. Any icon of KDE's Breeze set may be chosen (below).
- **The colour** is optional and off by default. A tag with no colour is drawn in the text's colour: monochrome by default. Turned on, the colour offers the theme's accessible palette first (`Theme.qml`'s `palette`, the colours the window's accents are checked with for contrast and colour blindness: `tools/check-colour.py`), then any colour.

The icon goes before the name, wherever the tag shows: a topic in the mailbox's rows (on a phone's row, its bare icon before the topic's word, so the row keeps to its budget of objects), the search's and the folders' rows, the reader and the Topic filter; a category on a task's card (its pill, `Pill.qml` in `TaskPanel.qml`, with the `tag` icon while it has no look of its own, and the same look in `CategoryPicker.qml`'s lines), on an event's card (`EventCard.qml`) and in the agenda's rows (What comes, a phone's Month: `ItemRow.qml`, quiet and without an edge, after the row's line); a note's tags under its path, in the open note's header (`NotesPage.qml`); a bookmark's categories in its row (`BookmarksPage.qml`); a contact's categories on its side card (`ThingCard.qml`'s category pill, card-unity step 13e); a supply's category as the heading of its group (`SuppliesPage.qml`, in the heading's colour until a colour is chosen); a paper's tags in its row and on its card (`PapersPage.qml`, `ThingCard.qml`); a letter's tags on its card and in the filed letters' rows (`LettersSection.qml`, `LettersPage.qml`); and in the settings' blocks. The colour, when chosen, tints the chip's edge, its icon and its name. A colour of the palette is kept as its light-page value and drawn as the dark page's accent of the same place (`Theme.tagColour`), so it passes the same contrast checks in both themes; a colour of your own is drawn as chosen, and the editing block says when it reads poorly against the page (under 3:1). An event's categories are read with its times (`agenda::Occurrence::categories`, every `CATEGORIES` line, each category once without case; none for a busy time of an agenda shared for its availability only) and given to its card and to its rows (`Detail::categories`). Not shown yet: categories in the task lists' rows (the lists show none today) and on the Day's and the Week's timeline blocks, which keep to their title and time.

### Why it works this way

Monochrome by default, so that colour stays a choice: the colours that already mean something (an address's, a calendar's, a warning's) keep their meaning, and a list of tags does not turn into a rainbow nobody asked for. The icon helps whoever reads shapes faster than words; it is never a tag's only sign, the name always shows.

## One editing block

The same block (`TagLookEditor.qml`) edits every tag's look, from its type's own settings: Mail ⚙ ▸ Topics, Tasks ⚙ ▸ Categories, Agenda ⚙ ▸ Categories, and, last in their page's ⚙, Notes ⚙ (the notes' tags), Contacts ⚙ (the contacts' categories), Bookmarks ⚙, Supplies ⚙, Papers ⚙ and Letters ⚙ (`settings::for_view`, `looks.<type>`). Each block lists its type's tags in use (`work::tags_in_use`: the notes' and the contacts' from the last read, the others from their files when the ⚙ opens; the categories, those of the open tasks and of the events the agenda has read, its days from today, `TagLooksSettings.eventCategories`: until 12 December 2026 only the tasks', so an event's own category could not be given a look) and those given a look already. It holds the name (where the type lets a tag be renamed there), the icon picker (a search field, the results as a grid, the chosen icon shown, "No icon"), and the colour (a switch, off by default; the palette, then a custom colour). The chip (`TagChip.qml`) shows a tag the same way everywhere.

A paper's and a letter's tags are written in one field (`TagField.qml`): the tags as chips, × taking one off, and a line where more are typed, separated by commas, added on Enter. A paper's form holds it; a letter, whose card has no form, opens it with **Tags…** (`TagsDialog.qml`). Each tag is kept once, compared without case, as first spelt (`looks::tags_written`).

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

- The types: `topic`, `category`, `note`, `bookmark`, `group` (contacts' categories), `supply`, `paper`, `letter` (`looks::KINDS`).
- `icon`: a Breeze icon's name. An icon this device does not bundle (a newer Breeze's) is not shown, and stays written.
- `colour`: `#rrggbb`.
- A look with neither is not written; the table goes with its last look.
- **On a phone**: another device's looks arrive most often through the background step (`:steps`), a process of its own; since 12 December 2026 the step says what it wrote and the open window reads the looks again at once (`changes::brought`, docs/android.md, "In the background"). Before, the phone's file held them but its open window kept the looks of its start until Android ended it.
- **Older devices**: the keys are new and additive, so the settings' format does not change. A Sioul before them reads the file and passes over `[looks]`; when it writes the file, it edits it in place and keeps the table as it is. The sharing carries each key apart (`looks.topic.bank.icon` is one entry, its `colour` another), so two devices changing one each in the same exchange keep both (`share::tests::tags_looks_travel_a_key_at_a_time`).

A paper's and a letter's tags are kept with it: `tags = ["car", "home"]` in its entry of the wallet (`papers::Paper::tags`) and of the letters' file (`letters::Letter::tags`), written only when given. A line of words separated by commas, as a hand may write it, reads as the same tags; a value of another shape reads as none, never as a file that fails to read. A Sioul before them reads both files without the key and, when it writes one again (a paper changed, a letter filed), leaves its tags out: those tags are lost, as a paper's newer kind is (`measure`). The sharing carries a paper's entry by its id, its tags with it, and the letters' file whole.

The code: `crates/sioul-core/src/looks.rs` (`look`, `set`, `rename`, `search_icons`), the window's `tag_looks` property and `set_tag_look`, `icon_search` (`crates/sioul-app/src/backend.rs`).

## The icons: Breeze's whole set

Sioul ships KDE's Breeze icons (`breeze-icons` 6.32.0, the icons of KDE Plasma) whole, on every system: Linux, Windows, macOS and Android.

- **Licence**: LGPL-3.0-or-later, which a GPL-3.0-or-later program may carry. Its text goes along (`crates/sioul-app/tag-icons/COPYING-ICONS`) and `NOTICES.md` names it.
- **Bundled**: `tools/bundle-tag-icons.py` copies every icon once, at one size (22 pixels where Breeze draws it; else 16, 32, then the nearest), from the light theme, into one flat folder, `crates/sioul-app/tag-icons/`, compiled into the program as Qt resources (`qrc:/tags/<name>.svg`). They are read by their path, never through Qt's icon themes, so seven thousand files cost a phone's start nothing. An icon drawn in one colour is tinted with the theme's text colour (or the tag's colour), light or dark alike, so Breeze's dark copy is not needed; an icon drawn in colours of its own (an application's, a document type's) is shown as drawn.
- **Weight**: 7,035 icons, 15.9 MB as files, 5.9 MB compressed as Qt's resources keep them (zlib, measured by the tool on each run). Each package grows by about that much: the program's binary on Linux, Windows and macOS, the `.so` inside the Android package (whose zip compresses it again, little, as it is already compressed).
- **The search**: the index is made at build time (`crates/sioul-core/build.rs`, from `crates/sioul-core/data/breeze-icons.tsv`): each icon's name, the words of its name, and its Breeze folder (actions, places, status, apps…). A search matches icons whose words begin with every word typed; the exact name comes first, then icons in one colour, shorter names first. French words go through a small file of synonyms (`crates/sioul-core/data/icon-words-fr.tsv`: "facture" finds the financial icons, "colis" the package), searched without accents. Seven thousand short entries: a search is a scan of a static table, instant on a phone.

## The lists' rows: five settings and two presets

Settings ▸ Display ▸ « Lignes des listes » (`config::Rows`, `settings::rows`; the mail rows' design, accepted 16 December 2026), this device's own (`CONFIG_LOCAL`), read by Courriels' rows, the Porch's mail rows and the open message's sender line:

| Setting | Values | « Sobre », the default | « Détaillé » |
|---|---|---|---|
| `rows.pictures`, « Portraits et icônes de sites » | `colour`, `grey`, `hidden` | `grey` | `colour` |
| `rows.opacity`, « Opacité des portraits » | 0.6 to 1.0 by 0.1 (a written value brought into it) | 0.8 | 1.0 |
| `rows.colour_coding`, « Codage couleur » | on, off | off | on |
| `rows.marks`, « Marques des courriels » | on, off | on | on |
| `rows.category_icon`, « Icône de la catégorie » | on, off | off | on |

With `rows.category_icon` on, a wide row keeps the icon's room before its subject, empty when its message has no topic icon (`MailPage.qml`, `rowTopicSlot`), so that every subject starts at the same place (15ee, 29 December 2026; test `tst_mailbox.qml` `test_every_subject_starts_at_the_same_place`); off, no room; a phone's row puts the icon at its right end and needs none.

« Sobre » and « Détaillé » (`rows.preset`, a `Kind::Segments` row: two buttons) write the five at once; nothing stores which, and a button is lit while the five equal its bundle (`Rows::preset`). In black and white every initials' disc takes the theme's one neutral tint and a picture loses its colours (`Face.qml` `grey`, a `MultiEffect` only on a picture shown grey); the opacity is the face's. No setting takes away the dot, the faded ink, the row's word, the hour, nor the signs of usurped and unwanted mail (`RowSign.qml`), which keep their full strength; with the pictures hidden, those two are said by a struck sender (usurped) or a struck subject (spam) instead. « Codage couleur » tells which address received a message in the unified mailbox. At 60 % the initials keep a contrast of 3:1 on their disc in both themes; at 80 %, 5.0:1 dark and 6.1:1 light (the design's own figures).

Two settings about emoji follow them in the same group, outside the presets (17 December 2026), this device's own too:

- `reading.emoji`, « Émojis » (`Reading::emoji`): `colour`, the default, leaves Qt's choice (the system's colour font); `mono` draws every emoji of the window, in every row, card and field, with the bundled **Noto Emoji** (`crates/sioul-app/fonts/NotoEmoji-Regular.ttf`, OFL 1.1, `LICENSE-NotoEmoji`, NOTICES.md), in the text's own colour. How: Qt 6.9 and later find emoji sequences in a text and draw them with a colour font only (`qfontdatabase.cpp` passes over any emoji font that is not a colour one), so naming Noto Emoji as the emoji font (`setApplicationEmojiFontFamilies`, the first way, 17 December 2026) changed nothing and the system's colour font still drew them. In black and white, `sioul_app::emoji_before_application` sets `QT_DISABLE_EMOJI_SEGMENTER=1` before Qt's application is made (`lib.rs`, `run`: Qt reads it once, at the first text it lays out), and `sioul_app::emoji_font` (`cpp/warmup.cpp`, `sioul_emoji_font`) puts the bundled font last, after Sioul Symbols, among the fonts Qt asks for a character the text's own font lacks (`setApplicationFallbackFontFamilies`, `QChar::Script_Common`: Qt's own `addApplicationFallbackFontFamily` would put it first, and its look of → ▸ ✓ would replace Sioul Symbols'), before the window's first text and the warm-up's thread; it lays out one text there, so that Qt has read the variable, which `sioul_app::forget_own_environment` then takes out of Sioul's environment: the programs Sioul starts (xdg-open and the viewer it opens, a browser) never inherit it (checked against Qt 6.11.2: a text laid out after the removal still has no sequence). Sequences keep their one picture through the font's own ligatures (families, flags, keycaps, skin tones). Read once at start, so the help line says « au prochain démarrage ». `tests/icons.rs` draws emoji so, the variable removed, and fails on a text that drew nothing or on any pixel in colour. One place for the whole window: no row or card has a path of its own.
- `rows.no_emoji`, « Retirer les émojis des lignes »: the mailbox's rows (`mailbox::World::no_emoji`) lose the emoji of their subject and sender's name (`emoji::strip`, by grapheme: a character of `Emoji_Presentation`, one followed by U+FE0F, keycaps, flags, skin tones, tag sequences and every sequence joined by U+200D; a character that is an emoji only in text presentation, ©, ™, a digit, stays; the spaces left behind made one, the ends trimmed). The message, its card and the search keep them.

Both are read and written by MCP's `edit_config` (`reading.emoji` held to `colour` or `mono`, `sections::RANGES`).

## The window's font

`reading.face`, « Police » in Settings ▸ Display's first group, after « Couleurs » (15cc, the person's ask of 17 December 2026), this device's own (`[reading]` is local: share.rs `CONFIG_LOCAL`): `system` (the default, the system's font as before), `atkinson` (Atkinson Hyperlegible Next 2.001) or `opendyslexic` (OpenDyslexic 0.990), both under the SIL Open Font License 1.1, carried in the window's resources (`crates/sioul-app/fonts/`, fonts.qrc: regular, bold and italic; bold italic is made by Qt from them; NOTICES.md, each licence file beside them and in every package). `Reading::face` reads anything else as `system`; `settings::apply` and MCP's `edit_config` (`sections::RANGES`) refuse it.

- **Added before the window draws in it, never on the window's thread:** at the start, `sioul_app::add_face(face, false)` (`cpp/warmup.cpp`, `sioul_add_face`) adds the face's files before `warm_up`'s thread reads the font list, as Sioul Symbols; when the setting changes, `backend::face_ready` runs on the settings' writer (`write_setting`) and on the configuration's listener (`changes.rs`, an agent's change) before `reading_json` tells the window: it adds the files only when the family is not known yet, then reads the font list there (QFontDatabase's functions are thread-safe). Only the face chosen is ever added.
- **One place for the whole window:** `reading_json` gives `face_family` (lib.rs `FACES`), Theme.qml's `windowFamily`; SioulWindow.qml sets the window's `font.family`, which every control, popup and dialog takes; SignInWindow.qml (an extension's sign-in page, an `ApplicationWindow` of its own) sets it the same way. The store's gate (StoreGateWindow.qml) keeps the system's font: it runs in a process of its own before the profile is open, where `[reading]` is not read and no face is added. What inherits no font from the window takes it by hand, `windowFamily || Qt.application.font.family`: a plain `Text` (RailButton.qml), a `TextEdit` (CopyText.qml, the selectable value of every card: names, addresses, numbers, dates, amounts; CrashCard.qml; the day review's notes), a canvas's labels (BalanceChart.qml, AheadChart.qml, painted again when the font changes) and the measures that size labels (AgendaPage.qml's times, WeekPlanning.qml's). Theme's `controlMetrics` measures in it, so the heads' controls grow with a taller font. Long text follows it unless « Police » under « Lecture du texte » (`reading.family`) names another (`readingFamily || windowFamily || Qt.application.font.family`; never `|| font.family`, a fallback on itself that kept the chosen font once the system's was chosen again). Two texts keep a font of their own on purpose: an invoice's preview (the page's sans-serif, as it is printed) and a refused request's small print (monospace).
- **Tests:** settings.rs `the_window_s_font`; backend.rs `the_window_s_font_is_carried_and_added_before_the_window_draws_in_it`; tests/icons.rs adds each face through Qt and finds its family; tst_face.qml (every text of a window in the chosen font and back: its labels by `fontInfo`, its TextEdits, CopyText among them, by `font.family`, a chart's labels by its canvas's font); tst_phonewidths.qml (the Settings parts in each font at 412 and 360 points).

The confidence shield of an open message (`TrustShield.qml`) is drawn in the window's two icon themes as `sioul-trust-0` to `sioul-trust-3` and `sioul-trust-failed`, at 16, 22 and 32 points, in the theme's text and muted inks (`tools/make-trust-shields.py`): a shield that fills from its foot, never green, never a tick.

## Long text: line height and paragraphs

Long text read in place (a message's body and its quoted history, a note's preview, a task's or an event's notes as shown, the day review) follows the reading settings of Settings ▸ Display (`reading.family`, `reading.size`, `reading.spacing`), tightened for reading through `Theme.qml`:

- **`bodySpacing`**: the reading spacing less a quarter of a line (1.25 for the default 1.5), never under 1.15. A field you type in keeps the full `readingSpacing`.
- **`paragraphGap`**: half a line of the reading size (8 pixels at 16), below each paragraph, list, quote and preformatted block, nothing above. Qt's own 12 pixels above and below are replaced.
- **`spaced(html)`** writes both as the document's style sheet, and gives the class `gap` a paragraph's space above it.

A message's HTML reaches the window with its spacing made calm (`reading::spacing`, in the same pass that keeps the sender's words): its empty paragraphs, spacer blocks and `<div><br></div>` lines go; a run of them between blocks becomes one paragraph break, carried by the paragraph before it or by `class="gap"` on the next block; three line breaks or more in a line become two, one that ends a block goes; nothing empty stays above the first words or below the last. Outlook's paragraphs (`<p class="MsoNormal">`) are its lines and become plain blocks, its empty ones the breaks. The sender's own line heights and margins never reach the window: styles are dropped when the HTML is made safe. A plain text message reads in paragraphs too (`reading::paragraphs`), its blank lines the breaks.

### Why it works this way

Mail written by other programs carries its own spacing: Outlook's empty paragraphs, a newsletter's spacer rows, Gmail's empty lines, each drawn by Qt larger than a browser draws them (an empty line is two lines high in Qt). Read with the app's own spacing, a bank's notice and a friend's message look alike and fit the screen: nothing of the text is lost, only the room around it. Qt measured on 11 December 2026 (Qt 6.11, a 16-pixel font): `<div><br></div>` 38 pixels high where a line is 19; an empty `<p></p>` nothing; `-qt-paragraph-type:empty` one line; a class's `margin-top` exactly its pixels.
