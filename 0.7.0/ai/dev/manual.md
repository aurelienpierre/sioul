# The manual in the window

A page is for doing, the manual is for reading. The window keeps labels, states and warnings; what a thing is for, how it works and why is one press away, behind a « ? », in a sheet that opens beside the page. There is one manual: the user guide (`website/docs/guide/`, and its French pages). The window, `sioul docs` and the MCP server's `docs` tool give the same section, through the same functions.

## What the window prints

Rule 13 of [Qt Quick and QML](qt-quick.md) ("The look of each kind of thing"):

- **A label says what its control does, alone.** With every other sentence hidden, each control can still be used.
- **Nothing under a control, as a rule.** A sentence shows there only when it is short (`Theme.qml`'s `hintLength`, 90 characters) or when it must be read first.
- **What protects stays in the window, short**: what is lost, what is sent and to whom, what cannot be undone, what is wrong now and what to do. Two sentences at most, about 200 characters. When there is more to know, the « ? » beside it has the whole. A confirmation before an act that cannot be undone stays where it is.
- **An empty state is one short line.**
- **A tooltip is a name**, never a paragraph: a phone has no pointer.
- **Everything else is behind a « ? ».**

## The parts

- **`ManualButton.qml`**, the « ? ». It takes a `place` (an address in the guide, `settings#extensions`), `notes` (what is said of this very place, as `[{ title, text }]`, sentences of the catalogs) and `about` (the heading it explains, which a screen reader hears). With neither place nor notes it does not show: a « ? » never opens an empty sheet.
- **`ManualHeading.qml`**, a heading with its « ? » at the end of its line.
- **The heads carry it**: `ViewHead` (`manual`, `manualAbout`, `notes`), `CardFrame` and `CardBar` (`manual`, by default the section of the card's kind: `Theme.qml`'s `cardPlaces`), `DialogHead`, `Section` and `Fold` (`manual`, `notes`). A page writes the address or the notes, and the head draws the button. On a phone the window's bar holds the page's and the card's (`main.qml`: `barManual`, `pagePlaces`; a page may say its own with `barManual`).
- **`ManualSheet.qml`**, the sheet, made at its first use by the window (`SioulWindow.qml`: `openManual`, `openManualAt`). On a computer it docks at the right, 400 points wide, and does not hold the page; over a dialog it is modal, as the dialog is. On a phone it comes from the bottom, at most 85 % of the height. It shows the place's own notes first, then the guide's section, then the sections under it, then the page on the website. A link to another section opens in the sheet, and « ‹ » comes back. The field at its foot searches every section.
- **F1** presses the « ? » nearest what holds the focus, by what holds it (`manualHere`); where none shows, the page's section opens.
- **The screen before the window** (`StoreGateWindow.qml`) has the same « ? » and the same sheet, with its notes alone: the guide waits for the window.

## A setting's sentence

`Setting::help` (`sioul-core`, `settings.rs`) says what a setting changes, whole. Where it goes is decided once, in `Theme.qml`:

- `settingHint` gives what is printed under the control: `Setting::line` when there is one, else the help when it is short, else nothing.
- `Setting::line` is for what must be read there: a state (what the desktop says of the screen, when an agent was last seen), or what leaves the device. A message `set-<id>-printed` gives it by itself.
- `settingNotes` gives the group's « ? » the settings whose sentence does not show, each by its name.

A long text of a page has two messages: `<id>`, whole, for the « ? », and `<id>-short`, printed.

## An address

`page#anchor`: the page's name in the guide, and a heading's `{#anchor}` (else the one the website makes of its words). The same address serves both languages. A page's summary is its `#in-short`; the sheet names it by the page's title and lists the page's other sections under it.

`PLACES` (`crates/sioul-manual/src/sections.rs`) lists the addresses the window opens. `sioul docs --places` prints them, and an agent reads them at `sioul:documentation/places`, so that it can send a person to the very « ? » that explains a thing. A heading whose anchor is there keeps it when its words change.

## Where it is built in

`crates/sioul-manual` depends on nothing. Its `build.rs` takes the guide's pages in both languages and the developers' notes, and the crate cuts them into sections (`Page::cut`), finds a place (`place`), searches (`search_sections`) and prepares a section for the sheet (`sheet`): a picture leaves, since the person looks at the real thing, a boxed note becomes a quote, a link to another section becomes one the sheet follows, any other opens the website. The window carries the guide alone (`GUIDE`); the command line, the developers' notes too (`NOTES`). The text is part of the program: nothing is fetched.

A French page is made from its catalog by Python as the crate is built ([translating.md](translating.md)); without Python, the sheet shows the English one.

## What holds it

- `crates/sioul-app/tests/long_texts.rs`: no QML file prints a message over 220 characters in English or 280 in French, but those of `tests/long-texts-allowed.txt`, each with its reason, a list that only shrinks.
- `crates/sioul-app/src/manual.rs`: every address in the QML is a section of the guide in both languages, and `PLACES` holds those addresses and no other.
- `crates/sioul-manual`: every section reads in the sheet without the website's markup, and each link inside the guide lands on a section.
- `crates/sioul-app/tests/qml/tst_manual.qml`: the button, the sheet, its links, its search, the focus given back. `tests/qml/manualnotes.js` lets a page's test read what its « ? » say.
