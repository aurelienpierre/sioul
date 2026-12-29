# Qt Quick and QML, as Sioul uses them

This page is for a developer who has not written QML. It shows how Sioul's window is written, with excerpts from its pages, and names the pitfalls the code's comments point at. Qt's own documentation teaches the language: [the QML reference](https://doc.qt.io/qt-6/qmlreference.html). How QML reaches Rust is the next guide, [the bridge](cxx-qt.md).

## What Qt, Qt Quick and QML are
- **Qt** is a C++ framework for programs with windows, on Linux, Windows, macOS and Android. Sioul uses Qt 6 (6.9 or newer, [building.md](building.md)).
- **QML** is Qt's language for interfaces. A `.qml` file describes a tree of objects, each with *properties* (its values), *signals* (what it says happened) and *functions*, written in JavaScript.
- **Qt Quick** is the library of visual objects QML is drawn with (`Item`, `Rectangle`, `Text`, `Image`, `ListView`…); **Qt Quick Controls** adds buttons, fields, menus and dialogs; **Qt Quick Layouts** places them in rows, columns and grids.

The window's QML is in `crates/sioul-app/qml/`. It holds no rule about your data: Rust gives it text and lists, already decided and worded, and QML lays them out ([start-here.md](start-here.md#the-rule-of-the-layers)).

## A QML file is a type
Each file defines one type, named after the file. `crates/sioul-app/qml/StoppedCard.qml`, the card "Where you stopped", begins:

```qml
pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Panel {
    id: card

    required property var sioul
    required property var window
    property var stopped: null

    function reload() {
        card.stopped = JSON.parse(card.sioul.stopped() || "null")
    }

    visible: card.stopped !== null
    Component.onCompleted: card.reload()
```

- **The imports**: Qt Quick, its controls in the *Basic* style (below), its layouts. A file that names Sioul's own types written in Rust (`Sioul`, `Desktop`) also imports Sioul's module, `import com.aurelienpierre.sioul`, as `main.qml` does.
- **`Panel { … }`**: the card is a `Panel`, Sioul's own type from `Panel.qml` in the same folder: a soft surface with a thin border, itself a Qt `Pane`. Another file uses the card the same way, as `StoppedCard { … }` (`PorchPage.qml`, `TasksPage.qml`).
- **`id: card`** names the object inside this file. Ids are not properties: other files cannot see them.
- **`property var stopped: null`** declares a property. `var` holds any JavaScript value; the code also uses `string`, `bool`, `int`, `real` and `color`.
- **`function reload()`** is JavaScript. Here it asks the bridge object for "where you stopped" (`card.sioul.stopped()`, a JSON text) and keeps it parsed.
- **`Component.onCompleted`** runs once the object is made.

Each object in the file is written the same way: its type, then its properties, its handlers and its children between braces.

## Properties and bindings
`visible: card.stopped !== null` is not assigned once: it is a *binding*. QML notes which properties the expression read (`card.stopped`) and computes it again whenever one of them changes. Most of a page is bindings: a label's `text`, a button's `enabled`, a row's `visible`, all follow the data they read. This is what makes a page show new data without code that updates it.

- **A binding reads properties, never the disk.** When a property of the bridge object changes (Rust sets `porch`, `tasks`…), every binding that reads it runs again ([cxx-qt.md](cxx-qt.md)).
- **`readonly property`** can only be bound, never assigned: `readonly property var rows: JSON.parse(page.sioul.overlaps || "[]").filter(o => o.today)` in `PorchPage.qml`.
- **Assigning breaks a binding.** `card.stopped = …` in `reload` is an assignment, which is fine for a property that had none. But assigning to a property that had a binding replaces the binding for good. Checkable buttons meet this: a click on a checked button unchecks it, and its `checked: …` binding is gone. `BudgetDetail.qml` binds it again with `Qt.binding`:

    ```qml
    // A click on the step shown unticks it: its binding ticks it again.
    onClicked: {
        detail.step = stepButton.modelData
        stepButton.checked = Qt.binding(() => detail.step === stepButton.modelData)
    }
    ```

- **A `var` holding an object or an array tells nobody when its inside changes**, only when the property itself is given a new value. `main.qml` keeps which pages are made in `made`, an object; to mark one, it copies it, changes the copy, and assigns it, so that `onMadeChanged` runs:

    ```qml
    const made = Object.assign({}, window.made)
    made[window.page] = true
    window.made = made
    ```

Qt's documentation: [property binding](https://doc.qt.io/qt-6/qtqml-syntax-propertybinding.html).

## Signals and handlers
A *signal* says that something happened; a *handler* is the code that runs then. Each property has its own: `stopped` changing emits `stoppedChanged`, handled by `onStoppedChanged`. Controls have theirs: a `Button` emits `clicked`, handled by `onClicked`. A file declares its own with `signal changed` (`Interruption.qml`) and emits it by calling it, `dialog.changed()`.

To handle the signals of another object, such as the bridge object every page shares, a page uses `Connections`. `StoppedCard.qml` reads itself again when the tasks or the Porch change, since the line may have been left or cleared elsewhere (the focus window, another page, another device):

```qml
Connections {
    target: card.sioul

    function onTasksChanged() {
        card.reload()
    }

    function onPorchChanged() {
        card.reload()
    }
}
```

The bridge's own signals arrive the same way: `main.qml` handles `onCopyRequested(text)`, `onTaskDone(uid)` and others in a `Connections` whose target is `sioul`. Qt's documentation: [signal and handler event system](https://doc.qt.io/qt-6/qtqml-syntax-signals.html).

## Required properties, and how a page gets `sioul`
`required property var sioul` says that whoever makes the card must give it `sioul`; QML refuses to make it otherwise. This is how every page and every part of a page reaches the one bridge object:

1. **`main.qml` makes it once**, with the theme:

    ```qml
    Theme {
        id: theme
        …
    }

    Sioul {
        id: sioul
    }
    ```

2. **Each page receives it** when it is made, among its required properties: `loaders[i].setSource(window.pageFiles[i], given)` (`makePages` in `main.qml`), where `given` holds `sioul`, `theme` and, for most pages, `window`.
3. **Each part of a page receives it from the page**. `PorchPage.qml` makes the card so:

    ```qml
    StoppedCard {
        Layout.fillWidth: true
        sioul: page.sioul
        theme: page.theme
        window: page.window
    }
    ```

Three objects travel this way everywhere: `sioul` (the bridge to Rust), `theme` (colours and sizes) and `window` (the main window, which opens things: `card.window.openTask(card.stopped.task)`). Qt's documentation: [required properties](https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#required-properties).

## `pragma ComponentBehavior: Bound`
Most of the window's files start with this line. A *component* is a piece of QML written inside a file to be made later, perhaps many times: a list's `delegate`, a `Loader`'s `sourceComponent`. With the pragma, each component of the file stays bound to the file it is written in: it may use the file's ids, and Qt's tools can check those uses. Its delegates then take their data as required properties, never as names the model would put in their scope:

```qml
Repeater {
    model: overlapsCard.rows

    delegate: ColumnLayout {
        id: overlap

        required property var modelData
        …
    }
}
```

Qt's documentation: [QML document structure, pragmas](https://doc.qt.io/qt-6/qtqml-documents-structure.html).

## Lists from JSON
Rust hands most lists to QML as JSON text. QML parses them, and a `Repeater` or a `ListView` makes one *delegate* (one copy of a component) per entry, given the entry as `modelData`. The Porch's card of overlapping events (`PorchPage.qml`):

```qml
Panel {
    id: overlapsCard

    // Made with the agenda, off the window's thread.
    readonly property var rows: JSON.parse(page.sioul.overlaps || "[]").filter(o => o.today)

    visible: overlapsCard.rows.length > 0
    …
        Repeater {
            model: overlapsCard.rows

            delegate: ColumnLayout {
                id: overlap

                required property var modelData
                …
                Label {
                    text: page.sioul.textArgs("moved-ask", JSON.stringify({ payee: …, budget: … }))
                }
```

- **`Repeater`** makes every delegate at once: for short lists (a card's lines, a menu's entries).
- **`ListView`** makes only the rows in sight, and with `reuseItems: true` reuses rows that scroll away (`ContactsPage.qml`): for long lists.
- **The `|| "[]"`** covers the first moment, before Rust has set the property.

Qt's documentation: [Repeater](https://doc.qt.io/qt-6/qml-qtquick-repeater.html), [ListView](https://doc.qt.io/qt-6/qml-qtquick-listview.html).

## A list keeps its place
**The rule.** When an item of a list is added, changed or deleted, here or on another device, the list does not move under the eye: the row at the top of its view stays where it was, to the pixel; when that row is the one deleted, the next one takes its place there, and the rows above it do not move. A list goes to its top only when the person changes what it lists (another filter, search, folder, day) or asks for it. A row the person has just made from the list comes into view by the smallest move, and only when it would be out of sight. At its very top, a list stays at its top, so that what comes first shows (as a browser keeps a page). While the person drags or flicks a list, nothing moves under the finger: new rows wait until the movement ends.

**One field for Markdown written in place** (`MarkdownField.qml`, 28 December 2026, the keyboard's design §6, its first step): the text as typed in a `TextArea` (never Qt's Markdown), the reading font and spacing (`TextSpacing`), every field's border; **Ctrl+Enter**, the keypad's Enter too, emits `finished`, which its owner takes as its « Lire » or its Escape: a card's notes save and show read (`CardNotes.qml`), the Notes page saves and reads the note again (`NotesPage.qml`, `finishWriting`). Enter alone starts a line. Test: `tst_markdownfield.qml`.

**Why Qt does not do it alone.** A list from JSON is a new array each time Rust says something changed, and Qt treats a new array as a new model: a `ListView` given one goes back to its top at once (Contacts, scrolled to its 22nd card, went to 0 when one card above was deleted), unless the array is equal to the last one, entry for entry. A `Repeater` keeps its `ScrollView`'s position, but makes its rows anew, and every row under a change moves by the change's height (the Health page's day moved by one row of 52 points for a meal deleted above; the Porch, by one row of 46). A model changed in place row by row (Mail's mailbox, Movements) keeps its rows, but each row then shows the next one's words.

**One mechanism**, `ListPlace.qml`, beside each list that scrolls. It notes the place before the rows change (the row at the top of the view by its key, with how far the view's top is into it, and the rows around it), lets the view take the new rows, and puts the place back: that row where it was; gone, the first row under it still there, in its place; none, the nearest row above it, where it was. This is what Qt itself does for a `ListModel` changed row by row by key (the Week's list, `WeekPlanning.qml`'s `diff`), and what the mechanism does for every other list. It puts it back once the window has laid the new rows out (`Window.afterAnimating`, which Qt sends after its polish and before the frame is drawn): a row whose words wrap learns its height only in that layout, and a place put back before it is off by every such row above. A `ListView`, which Qt has sent to its top at once, is also put back at once: the rows it makes there are laid out on the spot (`ensurePolished` on each, then on the view), so that nothing under them moves a frame later. `tst_listplace.qml` checks every case on each kind of list, and shows the place put back only once, before the layout, off by several points.

**How a list joins it.** Three shapes, one component:

- A `ListView` given an array: the `ListPlace` holds the array, the view reads its `rows`; `key` names the field that tells a row (`"key"` by default, or a function of the row); `scope` is what the list lists. Contacts:

    ```qml
    ListPlace {
        id: listPlace

        view: list
        source: page.shown.contacts
        scope: [page.shown.filter, page.shown.category]
    }
    ListView {
        id: list

        model: listPlace.rows
        …
    }
    ```

- Rows that are a `Repeater`'s in a `ScrollView` or a `Flickable`, and the rows inside a `ListView`'s own rows (a group's tasks, a day's events): each such row's delegate says its key, `readonly property string placeKey: modelData.uid`, and the `ListPlace`'s `view` is the `ScrollView` (or the `ListView`). Several `Repeater`s may share one view: each row is found by its `placeKey`, wherever it is, and a key is read within the keys of the rows that hold it (a lane's, then a message's).
- A `ListModel` the page changes in place: `rows: theModel`, and the change runs inside `place.keep(() => …)`, which holds it while the person drags.
- A page whose whole answer feeds a scrolling view with many parts (Tasks ▸ Now): the `ListPlace`'s `view` is that view, its rows say their `placeKey`, and the page takes its answer inside `place.keep(() => …)`.
- A `Repeater` given an array equal to the last, entry for entry, does not make its rows anew. The Tasks board gives its columns without their cards (`{ id, title }`), so that a card moved leaves the columns, and each column's own scroll and `ListPlace`, as they are.
- A tab of settings whose few sections hold combo boxes and fields, refreshed whole by each choice (Settings ▸ Extensions, `ExtensionsTab.qml`): its `Repeater`s are given the count of the list, not the list, and each section reads its entry by its `index` (an empty entry, every field said, for the moment a shorter list takes one away). A count that stays the same changes nothing, so a choice keeps every section, its open combo box and the page's scroll (reported on 3 December 2026: the page went back to its top at each choice). Tested by `tst_extensions.qml`'s `test_a_choice_keeps_the_page_where_it_was`. The same shape is open to Accounts' per-service settings and the invoices' forms, which a choice reads again whole.

A row made here: `place.reveal(key)` before or after asking Rust to make it; the row comes into view when a later reading holds it. The view's own resets stay as they were: a page that goes to its top on purpose (a new search in Mail) still does, and `place.toTop()` does it for the person's own ask. A page that brings a row into view itself right after its rows change (Health's row chosen in the agenda, Notes' folder unfolded, the letter just read) calls `place.leave()` first, so that the place is not put back over it. A view at its top stays there; `fresh()` says that another scope's rows are shown, for a page that opens such a list elsewhere than its top (the Agenda's What comes on today).

**What changes for code and tests.** The view takes its rows once the change's bindings have settled (`Qt.callLater`): a scope that comes from the same answer as the rows is read settled. Code that reads the view's rows right after changing the data reads the view's model (`place.rows`), or waits a turn; a test does the same (`tryVerify`, `tryCompare`). Rows held while the person drags come when the movement ends.

**What does not need it**: a list that never scrolls on its own (a card's lines, a menu, chips), a form's rows the person is typing in (they change only as typed), a list read once when its dialog opens.

## Made when first needed
Making QML objects costs time. On a 2019 phone, the Accounts page took five seconds to open while it made every form it holds; with its parts made when first needed, each page now opens in 0.1 to 0.55 seconds the first time ([android.md](android.md#pages-and-scrolling)). So the window makes little at first, and the rest when it is first shown.
- **Pages**: `main.qml` holds one empty `Loader` per page. `made` lists the pages asked made; the page shown last is the only one at the start. Showing a page marks it, and the keeper (`PageKeeper.qml`, `makeAll`) gives its `Loader` the page's file with `setSource(file, { sioul: …, theme: …, window: … })`. A page not shown for a while is let go, and made again when it is shown or asked: [How pages live](#how-pages-live).
- **Forms, dialogs and menus**: `Later.qml`, a `Loader` not active until `now()` is called:

    ```qml
    Loader {
        // Out of the layouts it sits in: a form opens over the window.
        visible: false
        active: false

        function now() {
            active = true
            return item
        }

        function close() {
            if (item)
                item.close()
        }
    }
    ```

    A page writes `form.now().open()`, never `form.open()`.

- **Windows that open with a session**: a `Loader` whose `active` is bound to the state, such as the focus window's (`active: sioul.focusSession !== ""` in `main.qml`).
- **What follows from it**: an object made later does not exist before. A `Loader`'s `item` is `null` until then, so code that reads it checks first (`titleBar.item ? … : null` in `main.qml`); and an id inside a `Later` or a `Loader` is not seen outside it: the page reaches the object through `now()` or `item`.

Qt's documentation: [Loader](https://doc.qt.io/qt-6/qml-qtquick-loader.html).

## How pages live
A page is made the first time it shows, and let go once it has not shown for a while: two minutes on a phone (Android), fifteen on a computer (`PageKeeper.qml`'s `phoneDelay` and `computerDelay`, the one place for both; no setting). On a phone each page made held about 55 MB of native memory, and a tour of six places took the window from 316 to 599 MB (28 December 2026); a page is made again in 0.2 to 0.35 s.

- **Always kept**: the page shown and the one shown before it, so that going back and forth between two never makes either again. Kept too, whatever the time, a page that holds something it would lose:
    - words typed in it (`typed`): a field of the page (a `TextInput` or a `TextEdit` not read only) whose text changed while it had the keyboard, as long as the field exists and holds other words than when it took the keyboard; a field of a popup over the page, while the popup shows. A search's words count: they keep the page, which shows them when you come back.
    - one of its popups open: a `Popup` among the objects the page holds, at any depth, those its `Later` forms made included.
    - its own reason, `keepMade` (a property, or a function asked each time for a map changed in place): Notes while a memo records, a note is being made or holds words not saved; the Sites page on a computer, always (its sites' pages, their calls and the logins some keep only in the open page live there: `cpp/webengine.cpp`); Accounts while a security key is set up or a key imported, looked for or sent; Settings while this device joins the others or the sharing asks something; Health while what a doctor is shown or the record of sleep is open; and every page whose acts asked wait for their answer (the Porch's, Tasks', Papers', Projects', Health's, Supplies', Letters', Bookmarks').
- **Let go**: the page's `leaving()` first (Money writes what an invoice's editor holds), then its `keptState()`, held by the keeper in memory (never written: a page let go is not a restart), then its `Loader` emptied (`source = ""`). Its pictures go with its items: QML's picture cache keeps at most 2 MB of pictures no item shows, dropping the rest at once, and that much a quarter every 30 seconds (`qquickpixmapcache.cpp`, Qt 6.11); its script memory is collected a second later (`gc()`). The log says `sioul-perf: <page> let go`, or `… kept: <why>` when its delay passed while it held something; it is asked again a delay later.
- **Made again** as at its first making, from Sioul's views and the lines kept of how it was left (Tasks' tab `tasks-mode`, the Agenda's way `agenda-mode`, the scroll of `KeptScroll.qml`, a folder tree's `keptAs`), then given back its `keptState()` by its `restoreState(state)`, before any other call reaches it: the message open on the Porch or in Mail's list, Mail's folder, the contact or the person's page open, the note, the project, the conversation, the days shown in the Agenda, Health and Time, Settings' section, Accounts' tab, Supplies' tab. A page that forgets on purpose as it hides keeps forgetting (Money opens on Overview again, Settings on a phone on its list).
- **Reaching a page**: code that shows a page sets `window.page` first and calls the page on the next line, as before: the page shown is made then, synchronously. Code that reaches a page without showing it asks `window.withPage(index, page => …)`: the call comes at once when the page is made, else once the keeper made it (unseen; it goes again after its delay); calls asked while a page loads asynchronously (Sites on a computer) come in their order. `window.<name>Page` is `null` while its page is not made: read it only for what the page shows now (`if (window.healthPage) window.healthPage.reload()`: a page let go reads afresh when it is made), and never keep a page's object in a property of the window.
- **The documentation's pictures** keep every page (`releasing: sioul.grabFolder() === ""`): their steps reach any page at any time.
- Tested in `tst_pagerelease.qml`, on stand-in pages (`PageStandIn.qml`) with a delay of a fifth of a second.

## The Basic style and the theme
- **One style, Basic.** Qt Quick Controls come in several *styles* (Material, Fusion, the system's…). Every file that uses controls imports `QtQuick.Controls.Basic`, and `crates/sioul-app/src/lib.rs` sets `QT_QUICK_CONTROLS_STYLE=Basic` unless you chose another, so that even Qt's own tooltips are drawn in it; read once as the window's first file imports its controls, it is then taken out of Sioul's environment (`forget_own_environment`), so that a Qt program Sioul starts keeps its own style. Qt's documentation: [styles](https://doc.qt.io/qt-6/qtquickcontrols-styles.html).
- **`Theme.qml`** is a `QtObject` (an object that draws nothing) with Sioul's colours, light or dark (`background`, `surface`, `text`, `muted`, `accent`…), its spacing (`gap`, narrower on a phone) and radius, and the reading settings (`readingFamily`, `readingSize`, `readingSpacing`). `main.qml` makes it once, and it travels as `theme`. Pages take their colours from it (`color: card.theme.text`); the one exception is the map's credit, drawn over the map's own colours (`ContactMap.qml`).
- **Light or dark** (`Theme.darkFrom`, tried by `crates/sioul-app/tests/qml/tst_theme.qml`): the colours chosen in Settings; else, with high contrast on (`Qt.styleHints.accessibility.contrastPreference`), the system's own colours by their lightness (`SystemPalette`'s window colour); else the system's colour scheme (`Qt.styleHints.colorScheme`) when it says one; else that lightness again. `main.qml` binds the Theme to them, so a change made while Sioul runs is followed at once. The scheme comes before the palette since 14 October 2026: Qt 6.11's Windows Vista style (Windows 10; Windows 11 has a style of its own) draws a light palette while the system is dark (`QWindowsVistaStyle::polish`), and the window stayed light. In high contrast Sioul still draws its own colours: the system's decide light or dark, not the colours themselves.
- **`SioulWindow.qml`**, the type of every window of Sioul, gives the theme's colours to Qt's controls through the window's `palette`. Its `base`, Qt's colour for what you type in, is the theme's `field`: text fields, spin boxes and boxes to tick have a fill of their own.
- **`Panel.qml`**, the card; **`Icon.qml`**, an icon; **`SioulMenu.qml`**, every menu (as wide as its widest line, kept inside the window; a menu never sets its own `contentItem`, since two lists on one `contentModel` take the lines from each other, hide them and lose their clicks: its own keys go through `onKeyPressed`); **`Tabs.qml`**, every row of tabs; **`PageColumn.qml`**, a page's column; **`Section.qml`**, a heading and a frame around a group of fields (below). Use them rather than Qt's types directly, so that every page looks the same.

## Sioul's overrides of the Basic style {#basic-style-overrides}
Fields and buttons stand out from the words around them, and from each other: a text field, a text area, a combo box, a number box and the boxes to tick have a fill of their own, the theme's `field`, and a firmer border, its `edge`, which turns to 2 points of its `focusEdge` with the focus; a button that holds words is outlined in the `edge` on the page's own surface, never filled, so that no action is drawn as plain words and none looks like a field ([the look of each kind of thing](#the-look-of-each-kind-of-thing)). Basic draws none of it: a flat button has no background until it is pressed or checked, any other is filled grey, a text area is bare words, a field has the cards' own colour with a faint border, and its focused border is as light as the firmer one at rest.

- **Where it is done**: once, for the whole program. Every page imports `QtQuick.Controls.Basic`, chosen as the program is built (`qmlcachegen` compiles the pages against it), so a style of Sioul's own would need each page to import it, and every new page to remember to. Instead `cpp/style.cpp` gives the QML engine an interceptor (`QQmlAbstractUrlInterceptor`) before the window's first file is read: wherever the engine would load the Basic style's own `Button.qml`, `ToolButton.qml`, `TextField.qml`, `TextArea.qml`, `CheckBox.qml`, `RadioButton.qml`, `SpinBox.qml` or `ItemDelegate.qml`, it loads Sioul's from `qml/style/` (`StyleButton.qml`…). Every window and dialog gets them, Qt's own included. The other controls stay Basic's.
- **Which Qt they are written for**: every Qt the build accepts, 6.9 and newer. Each file is Basic's as Qt 6.9 and 6.10 write it, which Qt 6.11 loads too, under the licences Qt gives it (`NOTICES.md`), with nothing newer than 6.9: a button's icon tinted by `icon.color`, not by 6.11's `IconLabel.defaultIconColor`; the system's high contrast (`Qt.styleHints.accessibility`, 6.10) read only where Qt has it. A property a Qt does not know stops the file, and with it every window: Qt 6.11's `Button.qml` copied as it was left the Flatpak (Qt 6.10) with no window (review of 18 November 2026). The release's Flatpak job starts the built program once on that Qt, offscreen, through the `shell` picture steps, and stops when its window does not load or when the log's `style:` line says the overrides are not in place (`.github/workflows/release.yml`).
- **What they change**, each its background or its border alone; every size is Basic's:
  - `StyleButton`: four looks, whatever the page sets `flat` to. The main action (`highlighted`, and not `checked`) is filled with the accent, its words in the `accentText`. Selected (`checked`, even when the page also says `highlighted`: a state, never the main action) has a 2-point frame in the accent, a light tint of it (the theme's `chosenTint`), bold words, and a ✓ before them when the page says it is one choice among several (`autoExclusive: true`, or a `ButtonGroup`); a toggle on its own (Filters, Select) has no ✓; it is as wide selected as not (its words measured bold, with the ✓), so that a choice made never moves its row. Any other button that holds words (a letter or a digit; "×" and "÷" are signs, not letters), or a lone arrow to go back and forth (◂ ▸ ‹ › « »), has no fill and a 1-point outline in the `edge`, a light ground under the pointer and the `pressed` tone while pressed. A button of an icon alone, or of a cross or a sign alone, stays bare, as Basic draws it, with a light ground under the pointer and a ring while the keyboard's focus is on it. Disabled, none is filled, its words are `muted` and its outline fainter: a main action that cannot be taken now does not look like one. A colour icon keeps its own colours (`Theme.ownColours`, below); a symbolic one is tinted as the words, and on the selected tint, the accent's fill or a disabled button it takes the words' colour whatever the page's `icon.color` says.
  - `StyleToolButton`: the same four looks as `StyleButton`, at Basic's tool button's size (40 by 40 points at least): Basic draws every tool button on a grey square, which reads as a field, and a checked one in the pressed tone. An icon alone (⚙, "?", a folder to make) is bare, with a light ground under the pointer; words ("Aa") are outlined; checked has the selected look.
  - `StyleTextField`: its border in the `edge`; with the focus, 2 points of the `focusEdge`. Slimmer than Basic's since 16 December 2026 ("the text entries have quite a lot of internal padding and appear way too big"): 4 points above and below its words, 8 at the sides, 32 points drawn, under a button's 40; `StyleTextArea` takes the same padding, and `DropDown.qml` the same 32 points, so that a head's search and its drop-downs stand alike. On a touch screen (`Theme.touch`) a field stays 44 points to the finger: its drawing keeps 32 and the 12 points left are `topInset` and `bottomInset`, room around it, never padding inside it. One place for every field of every page and card; no page sets its own.
  - `StyleTextArea`: a text area you can type in is a field, the `field`, the `edge` and the `focusEdge`; a read-only one (a text to select and copy) stays bare.
  - `StyleCheckBox`, `StyleRadioButton`: the box's or the circle's border in the `edge`, the `focusEdge` with the keyboard's focus; `StyleSpinBox`: a number box's border in the `edge`, its focused frame in the `focusEdge`.
  - `StyleItemDelegate`: a row of a list (a message, an event, a contact, a note, a task, a Porch row) takes the keyboard's focus, which Basic's never does (`Qt.NoFocus`: no list could be reached without a mouse, and a screen reader never heard a row; accessibility pass 1, December 2026). Tab reaches each row (`Qt.TabFocus`: a click leaves the focus where it was, as Qt's rows do, so that a combo box's list keeps its own); Space activates the row (`clicked`). Enter, and the menu key, stay each page's (`Keys.onReturnPressed` on its rows). Its look is Basic's.
    - **Moving between rows**, with no modifier: Up and Down go to the row above or below, Home and End to the first and the last, Page Up and Page Down to the farthest row within the view's height less the row's; a hidden row (a message folded in its conversation) or a disabled one is skipped, and at either end the focus stays where it is, so that the page never takes the key and loses it. In a `ListView` whose delegate is the row itself, the move goes by index (`currentIndex`, the view making a row not made yet and keeping it in view). Elsewhere (the Porch's sections, rows laid by a `Repeater` inside a list's own delegates as What comes lays each day's), it goes among the rows that show in the nearest `Flickable` around, by their place, each overlapping the row's width (a column, never the one beside), the rows' own buttons and the lists nested inside left out: the AT-SPI recheck of 11 December 2026 found Down stopping on a Porch row's first button with the focus going nowhere, and the Agenda's list taking Down from a row laid in its day and losing the focus. A key that a field or a button inside a row leaves (a reply's box under a Porch row) is not the row's. `tst_style.qml` checks each case; `tst_place_porch.qml`, `tst_place_agenda.qml` and `tst_mailbox.qml` check the Porch's, What comes' and Mail's rows on a computer's width and a phone's.
    - **Named in the files that the tests drive**: `NoticeRow.qml`, the Porch's section header (`PorchSection.qml`) and `ItemRow.qml` name `StyleItemDelegate` themselves (`import "style"`) rather than Basic's `ItemDelegate`: the QML tests run on `qmltestrunner`, which has no interceptor, so a row that relied on it would be Basic's there, without the keys. In the window both are the same file.
  - A control that brings its own `background:` keeps it; the pages that draw their own field (a note, a task's title and notes, a contact's, an event's, a paper's, a contract's, the message being written, the day's review…) draw it in the `field`, the `edge` and, with the focus, 2 points of the `focusEdge` too. Every combo box is a `PlainComboBox`, drawn as a field there.
- **What is not an action of the page**: `BareButton.qml`, Basic's flat button with a focus ring and a light ground under the pointer, never outlined, for a row of a list or a panel (Mail's addresses among their folders), a fold's line (`Fold.qml` is made of one), a line of a menu made of buttons (topics, the people of do-not-disturb, the pause's numbers), a dose already taken. Chosen (`checked` or `highlighted`: the topic shown), it takes the selected look above. A button inside a field (a password's eye) shows its icon alone, and stays bare by the rule above.
- **Icons in their own colours**: Qt tints a button's icon with one colour, which turns a colour icon into a solid shape (a browser's globe into a white disc, the password's lock into a black square, the night's moon into a black disc). `Theme.ownColourIcons` lists the bundled icons drawn in colours of their own at a button's size (Breeze's applications, places, documents, weather, the security shields and the lock: any size from 22 points up whose drawing holds a colour beside `currentColor`, or a gradient); buttons draw these untinted, whatever the page asks. `tools/bundle-icons.py` writes the list from the bundle each time it runs.
- **Their colours**: the overrides read the window's theme (`Window.window.theme`, as `Icon.qml` does: every window of Sioul's is a `SioulWindow`); a window of Qt's own has none, and gets the palette's `mid` and `highlight` instead. In both themes (WCAG's contrasts):

  | | light | dark |
  |---|---|---|
  | text on the `field` | 12.1:1 | 13.5:1 |
  | a placeholder (`muted`) on the `field` | 4.9:1 | 6.9:1 |
  | the `edge` against the field / the cards / the page / a filled button | 3.4 / 3.9 / 3.6 / 3.2 | 4.2 / 3.6 / 4.0 / 3.0 |
  | the `focusEdge` (the accent's hue) against the `edge` / the `field` | 3.1 / 10.6 | 3.1 / 13.0 |
  | the `field` against the cards (`surface`) | 1.13 | 1.18 |
  | text on a selected button (`chosenTint`) | 10.4:1 | 8.4:1 |
  | the selected frame (`accent`) against `chosenTint` / the page | 4.3 / 5.3 | 4.8 / 7.4 |
  | the main action's words (`accentText`) on the `accent` | 5.6:1 | 7.4:1 |

  `tst_style.qml` checks them, the four looks of a button, the colour icons left untinted, and the overrides' drawing and sizes against Basic's.
- **The fields' menu** (Cut, Copy, Paste, Select all on a right click or a long press): one part of Sioul's, `FieldMenu.qml`, in Sioul's words (`Theme.fieldWords`, set by each window from `ui-cut`, `ui-copy`, `ui-paste`, `ui-select-all`), on every Qt version since 0.2.6 (before, Qt 6.11's own `TextEditingContextMenu`, in Qt's words, and none with Qt 6.10, the Flatpak's runtime). Each field of the style (TextField, TextArea, SpinBox's input) makes it at its first right click from its window's theme (`Theme.fieldMenuFor`); a window must name its theme (`theme`), as SioulWindow.qml and the screen before the window do: the screen had none until the field report of 8 December 2026, and its passphrase and code fields had no menu. A password's text is never cut or copied.
- **A card's values** (12 December 2026): read-only words in a card are a `CopyText` (`CopyText.qml`), a read-only `TextEdit` that selects with the mouse and with a long press, copies with the copy keys (the selection, else the whole value) and opens a menu of copies by its `kind` at a right click, a long press, the Menu key or Shift+F10: a phone number as written and in the international format (`international()`, E.164, read as `region`'s, the system's country unless the card names one), a postal address on one line and as a block (`addressLine()`, `addressBlock()`), a person's name, address and `Name <address>` (`PersonText.qml` is `CopyText { kind: "person" }`), an account number only as shown (its `value` is never read). A copy says "Copied." in the status line (`sioul.status`). It weighs one object, as the `Label` it replaces: its menu and its copy button (shown on hover or focus where the words leave room, never on a touch screen) are made with `createObject` the first time they are asked for, so the cards' object budgets (`tst_cards.qml`) do not move. A value that a tap opens (an event's guest with a contact card) keeps `selectByMouse: false` and is copied by its menu; list rows are left as they are and copy from their row menu. `tests/qml/tst_copytext.qml` covers the kinds.
- **Checking**: `qmltestrunner` does not run `cpp/style.cpp`, so the QML tests draw Basic's own controls, except `tst_style.qml`, which makes the overrides directly. The window's pictures show them (`tools/demo/run.sh`), and the `shell` steps' log says whether they are in place.

## The keyboard's focus {#the-keyboards-focus}
Every window of Sioul's is a `SioulWindow`, which keeps the keyboard's focus in sight and never loses it (accessibility pass 1, December 2026):
- **In sight**: the item that takes the focus is scrolled into view in each `Flickable` around it (a page, a card's body, a list), with a few points of room; nothing moves when it shows already, and an item taller than its view is left to its own scrolling (a text being written). Before, Tab went to a Porch section or a setting far below the window's edge, and the page stayed where it was.
- **Never lost**: the window remembers the last items that held the focus (`focusTrail`). When the item that holds it is hidden or goes (a card or a contact's pane closed by Escape, a page left), the focus goes back to the last of them that still shows, with a ring (`Qt.ShortcutFocusReason`): the row that opened the card, where it was opened by the keyboard. Before, it stayed on the hidden card, which a screen reader says as an empty panel, and the next Tab started again from the rail. A popup's own giving back comes first: the window looks only once the events of the moment are done (`Qt.callLater`).
- **A row of a list** takes the focus by Tab, and Up, Down, Home, End, Page Up and Page Down move it from row to row (`StyleItemDelegate`, [above](#basic-style-overrides)).

## A row of actions

An action's button carries its icon and its word (`ActionButton.qml`): an icon alone only for the signs that need no word, ⚙, ✕, ⋮, + and ◂ ▸ (`compact`), named on hover and to screen readers. A row of them (a message's in the reader, the contacts' list's head) gives each an `ActionFolds.qml`, which knows the room the row has for them (`room`, measured on what its column is given, never on the row's own width, which its minimums would hold wide), each action's width with its word (`wideWidth`), whether it applies now (`offered`) and its rank (`rank`, the lowest staying the longest). On a phone (`folding`, the theme's `touch`) the actions show in their rank while their words fit, and the others wait in the row's ⋮ menu with their words (`folded`, listed first in the menu by an Instantiator whose items press the action itself: `clicked()`); a dimmed action that still says why when pressed (Unsubscribe while nothing may be contacted) stays pressable there, dimmed. On a computer nothing folds, so that what took one press still takes one: a row too narrow for its actions (`wraps`) lays them out on a second line, with their words (the reader's row is a `Flow`, the space between its two groups taking the rest of a line they fit on; the contacts' actions move under the search). `tst_actionrow.qml` checks both.

## The look of each kind of thing
Three families must never look alike: what you type or choose in, what you press, and what you read. Each kind of thing has one look in the whole window, drawn by one part; a page uses the part, and never draws the look again by hand. The rules, with the part beside each:

**What you type or choose in, what you press, what you read.**

1. **A field** (text, a date, a number, a drop-down's value) is the filled box with its frame: the theme's `field` and `edge` (`StyleTextField`, `StyleTextArea`, `StyleSpinBox`, `PlainComboBox`, `DateField`, `ClockField`). Only what the person changes looks like this; a value that cannot be changed is plain text, never in a box.
2. **A drop-down** is a field: the field's box with the ⇕, everywhere. `PlainComboBox` is Qt's ComboBox drawn so; `DropDown.qml` is a button that opens a list of the page's own (the filter by area, by topic) drawn the same way: a screen reader hears a combo box, and Space, Return, Enter, Down or Alt+Down opens it, as they open a combo box. "▾" after words is kept for a button that opens a menu of actions ("New ▾", "Add ▾"), never for choosing a value.
3. **A button with words** is outlined on the page's surface: one look for every button that is not the main action, whatever its `flat` (`StyleButton`). No button is filled grey: a fill is what a field has.
4. **The main action** of a card or a dialog is filled with the accent (`highlighted: true`); one per card or dialog, never two side by side.
   **Actions round, filters square** (a rule of 22 December 2026): a button that does something (New, Save, Start, ⚙, « Tout montrer ») has rounded corners; one that chooses what a view shows (a filter's drop-down, « Agendas », « Afficher », « Filtres (n) », a choice in a filter's or the sort's list, a sortable column's head) is square, like every drop-down. One place decides: `Theme.corners(control)`, which every button style asks (`StyleButton`, `StyleToolButton`, `BareButton`, `DropDown`, `LineButton`, `RailButton`). A filter says so with a declared `property bool chooses: true`; `DropDown` declares it already. The shape never comes from `Accessible.role`: a filter stays a `Button` for screen readers, since Qt offers the press action to a push button and not to a `ButtonDropDown`, a `ListItem` or a `ColumnHeader` (Orca would show no click, TalkBack would read the node as not clickable). A page never sets a button's corners by hand. `tst_style.qml` and `tst_agendafilter.qml` check it. Inside a filter's drop-down the choices are boxes to tick, radio buttons where they exclude each other, never a menu of buttons (a rule of 22 December 2026): `FilterDrop.qml` is the one shared list (`multi`: boxes and « Tout »; one at a time: radio buttons), `SortDrop.qml`'s orders are radio buttons, the Agenda's « Afficher » is a `FilterDrop`, its agendas' list (`AgendaFilter.qml`) has boxes and its sets radio buttons, the area filter's « Tout » and « Selon vos heures » are boxes. Categories and topics never exclude each other: several ticked keep what has any one of them (`taskview::Filter`, `thingsearch::EventFilter::keeps`, MCP's `categories`). `tst_taskshead.qml` checks it.
5. **Selected** (one choice among several: a state, a preset, an answer) has the accent's frame, a light tint of it, bold words and a ✓ (`checked`, drawn by `StyleButton` and `BareButton`), never the main action's fill: "chosen" and "press me" differ. A choice among several says so to the part with `autoExclusive: true` (or a `ButtonGroup`); a page gives the bindings of its `checked` back after a click (`Qt.binding`), since `autoExclusive` unticks the others by hand. A state the page shows on a button (shown, on, chosen) is `checkable` and `checked`, never `highlighted`.
6. **A switch** is for what is on or off at once; a box to tick only in a list of several things to tick, never where a switch stands elsewhere for the same kind of setting.
7. **A link** (it takes you to another thing or place) is in the accent and underlined, always, since a phone has no pointer to hover with: `Link.qml`, with its pressed and focused looks, Enter and Space, and a screen reader's link. Nothing else in running text is underlined or in the accent.
8. **A fold** has its arrow ▸ / ▾ before its words, and its whole line reacts: `Fold.qml`, which makes what it holds the first time it unfolds. An arrow or a chevron is never used for anything that does not fold or open (◂ ▸ to go back and forth are rule 10's).
9. **A tab** is `Tabs.qml`. A choice between views of the same data is tabs; a choice of a value is a drop-down, or the selected look.
10. **An icon alone** only for ⚙, ✕, ⋮, +, ◂ ▸ and the title bar; every other action has its words. On a phone, actions that do not fit go into ⋮ with their words; nothing is reachable only by a long press, or named only under the pointer.
11. **Plain text** is what you read. A heading, a label, a value, a help sentence never has a frame, a fill, an underline or the accent's colour, but a section's heading, whose colour is its own and which never reacts (`Section.qml`).

**Sections.**

12. Controls sit under a heading that says what they are for (`Section.qml`); no control stands between two sections; headings of one level look the same. In a card, the most useful first, its settings last and folded (`Fold.qml`).
13. Help is one sentence under what it explains, lighter than it. Longer than two lines, it goes behind a "?" beside the heading, and never repeats the heading.

**Places.**

14. **One head for every view** (16 December 2026): `ViewHead.qml`; on the left what you look at, on the right what you do. The line of tabs, where the page has views, carries the actions' group at its right end, always in this order: one action in words at most (« Pas à pas », « Lire un code »), ⋮ (the rarer acts in words, « Sélectionner »), ⚙ last; a page without tabs ends its tools' line with it. No title row (the rail names the place) and no "new" button in a page: « Nouveau » (`NewMenu.qml`) holds one entry for each type, a submenu for a type made in several ways, the page's own type hoisted first with its ways and not repeated below. Then one line of display tools, in this order, a page skipping what it lacks: the period's navigation, the search, État, Domaine (`AreaDrop.qml`), Catégorie, Projet, the source (Adresses, Agendas, Listes, Carnets, Comptes), one filter of the type's own, « Plus de critères… », the sort a little apart (`SortDrop.qml`), and « Tout montrer » while a filter departs from the page's usual state. A filter is a drop-down (`FilterDrop.qml`) with the filter's icon before its words, the same icon for the same thing everywhere (`FilterIcons.js`): at rest it says its name, set it says its value in the selected look; several values that show together are checkboxes under a first line « Tout », one value alone a plain list. A selection (`ListSelection.qml`: Ctrl+click, Shift+click, Ctrl+A, Escape, a long press) or a voice memo recording takes the tools' line's place at the same height, so the list never moves. On a phone, and wherever the line is wider than its room, the tools fold to the search, « Filtres (n) », « + » and ⋮; « Filtres » opens one sheet with the sort, every filter and « Tout montrer », and ⚙ becomes ⋮'s « Réglages de cette page ». What a view's head shows is kept per view and per device (`viewdisplay`, `view-display.toml`, MCP `view_display`). A door (Porche, Maintenant, Ce qui vient) has no tools' line. `PageHead.qml` remains for the pages not moved yet (Tasks, the Agenda's list, Notes). **A phone's page may put its tabs in the window's bar** (agenda-views design B, 23 December 2026): a page that gives `barTabs` ({model, current, choose}) has main.qml's bar draw them (`Tabs`, `rule: false`, the surface as its ground) in place of the page's name, which stays their accessible name; the page then draws none of its own. The Agenda does so on a phone; on a computer its tabs and its tools share one row.
15. **One frame for every dialog** (card-unity step 15, 28 December 2026): a dialog (`SafeDialog.qml`, or a plain `Dialog` laid in a page) has its title in `DialogHead.qml` (`header:`, bold, a long title wrapping onto a next line; its ✕ only on a card shown as a dialog, `closes: false` wherever the foot has Cancel), a body that scrolls (`contentItem: ScrollView`, the body as wide as the view; a body that scrolls already, or a list that fills a fixed height, kept as it is), and its buttons in **one foot**, `DialogFoot.qml` (`footer:`): what removes or sets aside at the left; Cancel, then the main action, at the right, in that order on every system (Qt's `DialogButtonBox` orders them as each system does). Too narrow for one line, what is at the left goes on a line above; too narrow for Cancel and the main action side by side (a main action that names someone, a phone at 360 points), Cancel goes on a line above the main action, both at the right, never past the foot's edges; on a touch screen its buttons are 48 points high. The main action says what it does (Save, Send, Add a calendar), never "OK", and carries the accent; a question asked once before what cannot be undone puts it on Cancel instead (`cautious`, `ConfirmDialog.qml`). The foot never closes the dialog by itself: a save that fails keeps the form, and says why, open (in the body, or above the buttons: `problem`). Its other options: `mainEnabled`, `cancelEnabled` (Cancel greyed while what it would leave is under way), `cancelText` ("Close" once nothing is left to cancel), `cancels`, `mainAccent` (off where the body holds the act to take first), `mainName` and `cancelName` (a dialog's own tests find its buttons by their names); Enter presses a focused button. No button of a dialog stands at its body's end. `tests/dialog_frame.rs` refuses a `SafeDialog` or `Dialog` without `footer: DialogFoot`, or one that sets its `title` without `header: DialogHead`, unless `tests/dialogs-unframed.txt` names it with its reason (the dose dialogs, frozen until the doses' sync is redesigned; the letter's editor, a whole window; a PDF form's card; cards shown as a dialog with no act of their own), a list that only shrinks; `tests/qml/tst_formwidths.qml` opens the forms and the remaining dialogs in French and in English at 412 and 1280 points, in French at 360, with a phone's theme under 720 points, and fails on anything past either of a dialog's edges; the dialogs written inside pages are measured where their pages' tests open them.
16. **One frame for every card** (card-unity, 24 to 26 December 2026): every object's card stands on `CardFrame.qml`, one anatomy and one geometry, whatever its kind and wherever it is shown (in `CardHost`, in a page's place, beside a list). From the top: its bar (`CardBar.qml`: « ‹ » only when opened from another card, else the type's mark, its word on a computer and its icon alone on a phone; the kind's actions, wrapping where they are many; ✕ last), 48 points high, with one line under it edge to edge; its title (`CardTitle.qml`: 19 points semi-bold on every card, selectable, two lines at most once the body scrolls, written in place where the card allows); its pills (`CardPills.qml`); its body; its first three ties (`tiesUri`); the kind's own row when it has one (`foot`: « Laisser entrer » on a message); and the links' bar (`ThingActions.qml`, made by the frame alone: Add, Link to…, Ties with their count, Delete set apart) at the very bottom, edge to edge, never scrolled nor wrapped, icons alone on a phone (their words to screen readers and at a long press, an exception to rule 10 decided by the owner) and wherever the four words would not fit. What is done with the thing goes in the bar, what ties it in the links' bar, never mixed. ✕ closes the card (`CardClose.qml`, named "Close" on hover and to screen readers; a card shown as a dialog has it in its head, `DialogHead.qml`), Escape and a phone's Back too; no card has a Close in words. On a phone the window's bar holds « ‹ » while a card is open in the card's place, which closes it as a phone's Back does: the card's bar then shows no ✕ (one way back; `cardcheck.js`'s `windowBack`). Delete is never red, offers Undo, and where the thing cannot be deleted keeps its place greyed, a press saying why on the status line. A card's pills are `Pill.qml` (its icon, or a list's or an agenda's colour dot; a category's colour tinting frame, icon and word; `readOnly` without frame nor arrow: a press says its whole value and why it is not changed here), each with its editor under it; the pills two cards share are one part each: the domain's (`AreaPill.qml`, its disc in the domains' colours), self-care or chore (`MeaningPill.qml`), the categories with their one picker (`CategoryPills.qml`, `CategoryPicker.qml`), a detail's heading (`DetailHead.qml`); each writes nothing, the card keeps its own write. Each change is one field, shown at once, written off the window's thread (`changeEvent` → `eventwrites.rs`, `changeThing` → `things::change`), said with Undo; while one is on its way, nothing read replaces what was asked. No notice row and no help sentence on a card: a sentence that must be said goes in the editor of the pill it is about (a task's date the plan cannot keep, an event's conflicts), in a tooltip, or into an existing control as a word or a count.
    - **The names.** The frame names its parts for a kind's tests (`barName`, `lineName`, `titleName`, `bodyName`, `closeName`, `toolbarName`) and gives the measure its items (`barItem`, `lineItem`, `titleItem`, `bodyItem`, `tiesItem`, `toolbarItem`, `scrollItem`), so that a moved card's tests find their `objectName`s where they were (`taskTopBar`, `readerSubject`, `noteTitle`…). Its options say what differs without changing the geometry: `pilled` (pills in the place of Edit and of lines under the title), `light` (the kind's actions in the bar's room), `scrolls` (false for a note: its text and its ties scroll each on its own), `making` (a new thing: the links' bar holds its ties, Delete greyed), `head` and `barParts` (the task's own title block and its actions at their width), `closeShown` (no ✕ while the window's bar holds « ‹ »). Its `host` is the window's `CardHost`, or for a card in its page (the note in `NotesPage`, the message in `MailPage`, a contact and a person in `ContactsPage`'s place) a stand-in for the window's card place giving it its window and its way back.
    - **No margin around a card.** A card's file sets no side margin, no padding and no title's size of its own: the frame gives `cardPadding` on each side, and nothing else does. Around a card its place keeps no margin either: the card's ground and its one line on its left are the place's, as `CardHost` draws them; a page that shows a card in its place (Mail, Notes, Contacts, a person's page) leaves its `gap` off the card's top, right and bottom while the card shows (on a phone, its left too). `tests/card_frame.rs` refuses a literal margin, padding or title size in a card's file (a file whose root is `CardFrame`, and those named in `tests/cards.txt` while they move), a `CardBar {`, `CardTitle {` or `ThingActions {` outside the frame, a second `component DetailHead` or `iconName: "sioul-areas"`, and the note or the contact as a boxed `Panel`; what is kept for a reason (an indent of a line under the one it belongs to) is listed in `tests/card-margins-allowed.txt` with its count, a list that only shrinks. `tests/qml/tst_cardunity.qml` (`cardunity.js`) opens every card where it stands, a task, an event and each `thingKinds` type in a `CardHost`, a message in `MailPage`, a note in `NotesPage`, a call, a text, a date asked, a dose and a meal, at 412 and 1280 points, in English and in French, and measures each against the task's and the theme's names: the bar's top and height, ✕'s place, the title's and the pills' x, the body's x and width, the links' bar edge to edge at the card's bottom, nothing past the right edge.
17. **Spacing** has names, in `Theme.qml`, and a page uses them rather than numbers of its own: `indent`, one step of indentation per level (what a fold holds sits one step in, under its words); `labelGap`, between a label and its control; `rowGap`, between the rows of a group and the blocks of a card's body; `sectionGap` (the `gap`), between sections, and around a page; `cardPadding`, inside a card (14 points, 10 on a phone) or a section's frame (`Panel.qml`, `Section.qml`). A card's own: `cardBar` (48, its bar's height), `cardBarInset` (4, the bar's buttons from the card's edges), `cardTitleGap` (5, above and under the title), `cardHeadGap` (10, a heading under what precedes it), `pillGap` (6, between pills; rows of pills touch), `cardFoot` (52, the links' bar's height), and `areaColour(id)` (work, admin, leisure and household in the Week's colours, the domain's disc on its pill). Nothing nested is indented by another amount; nothing touches a frame; nothing is cut, overlaps or runs out of its box at a phone's width.

**Calm.**

18. A screen says the usual rule once and lists only what differs, with one way to add a difference: no control per possible thing when nearly all sit at their usual value (a box per project, all ticked; a drop-down per group, all on "no list").
19. Something not used yet shows as one line that invites, not as its empty controls.
20. One name per thing in the whole window, in both languages (the filter by area says "All areas" when the three are ticked, wherever it stands); a button's words say what it does; words are cut only when they cannot fit, and never the word that tells two things apart.

**Making a thing.**

21. **One way to make anything** (creation design §2, 22 December 2026): what opens to make a thing is what shows it afterwards. A task and an event open as their own card, where you are (beside the page, the whole page on a phone: `CardHost.startNewTask`, `CardHost.startNewEvent`), the title a field with the caret in it, every pill and every line of « + » working, the links' bar there from the first second (« Lier à… » holds its ties, « Liens » counts them, « Ajouter » waits for a title, « Supprimer » greyed: `CardFrame.making`, `ThingActions.holding`). Enter in the title, or the card left with a title, makes it with everything set on the card in one change and one Undo (`makeTask`; `makeEvent` → `eventwrites::make`, off the window's thread); a card closed with nothing typed makes nothing. The form over the window stays for an event with guests (« Invités… » hands it what was typed).
    - **The one side card of every other type** (side cards, 23 December 2026): every type `thingKinds` names (a project, a contract, a supply, a paper, a budget, time spent, a sequence, a movement, a site, a bookmark, a client, a person and a contact: the table below) opens on `ThingCard.qml` in the same host, drawn from their type's table (`sioul_core::sheets`: the field asked, the pills, the lines of « + Détail », the blocks, each field's editor), never written by hand for one type. Read whole off the window's thread (`ask("thing-card")`, `ask("new-thing")`, `things::card`, `things::new_card`); each change is one field, written by the forms' own thread (`things::change`), said with « Annuler »; a new one is made at Enter from what its card showed (its presets, what came from now, what it was made from) and what was touched (`things::make`); Delete takes it out on the same thread, its « Annuler » putting back the same thing under the same id (`things::remove`). A type whose writer takes one key at a time (a supply) is written field by field (`things::write_field`), never as a whole record. A type without an address `links` reads (time spent, a sequence) offers no ties. « Tous les détails » shows every field at once; a supply's card opened from the inventory opens so. Labelled lines (a spot whose table names a list of labels, `Spot::from`: a contact's e-mails and numbers, `contact-labels`) are entries `{label, value, …}`: what each is for is chosen before it, its value typed; every other key of an entry, and its label until another is chosen, are written back as the entry holds them (« work,pref » stays whole); an entry whose value is emptied goes. A label may also be typed (the chooser is editable): words that are one of the list's, case aside, are that label; any other words are a label of the person's own. Structured entries (card-unity step 13b) name their parts (`Spot::parts`): one address (`address`: a client's billing address and its delivery, `{lines, postcode, city, country, …}`; one saying nothing is none), labelled places (`places`: a person's places with their name and state, a contact's postal addresses as their one text on lines) and identifiers (`ids`: `{kind, value, printed}`, the kind from its list, one the list lacks shown as itself). Each part is a field, the street on several lines; a text of several lines (a street, a contact's address, a note) is written only once its words changed from what the field first showed, so that one nobody touched keeps every character (a no-break space), and Tab leaves it for the next field, never typed into it; the rows are made by count, so a write keeps the focus where Tab put it; a part changed writes the entry with every other key it holds (an id, an order, what a later version wrote); an entry whose parts say nothing goes; on the card's line each is said on one line, its country by its name (`things::entry_words`). A person's signature (`signature`, card-unity step 13d) is a block of its own editor: its picture, « Draw… », « From a scan or a photo… » (made a picture by the window's `pdfForms`, then written as any field) and « Take out ». A field a thing keeps as it is (`record.fixed`) and that says nothing is no pill and no line of « + Détail » (your own card's relation); a thing that is never removed (`record.stays`) has Delete greyed. The card may stand in a page's place rather than the window's card host (a person's page in Contacts: `PersonPage.qml` gives it a host of its own, `inPage`), where its type's own block is the page's (`PersonBlock.qml`) and « Sa page » is not offered; a new thing asked for by a form that waits for it (an agenda's « New person… ») begins its make's token with `fill.asker`. A day whose table allows it (`year-optional`: a contact's birthday) takes a day and a month alone, « --05-12 », by « Sans l’année » in its editor (`DateField.yearless`); the editor follows the day held each time it opens or the day changes (an Undo), its tick and its field bound to it again. `MOVED` in `things.rs` and `thingKinds` in `CardHost.qml` list the types moved; a test keeps them equal.
    - **A contact** is on the side card since card-unity step 13e, in the Contacts page's place (a host of the page's own, as a person's page) and in the window's card host alike: its fields through `contactcard.rs` (`contacts::with_field`: one field written alone, every line it does not show back as read, a value written back as read writing nothing; each e-mail, number and address entry carries the value it was read with, its place, how many lines said something and its label, `was`, `at`, `of` and `was_label`, so a value changed rewrites its own line's value alone, its TYPE words, PREF, group and parameters kept, and a list read before another device changed those lines is refused, `contact-changed-since`, never written over that change; `ThingCard.change` keeps the entries as its write leaves them (`asWritten`), so a second change before the card is read again pairs with its line; the card reads its contact again on `itemsChanged("contacts")` wherever it is open; while words are typed in a line or an address, every read of the card waits (`typing`, `parked`), so no row is made again nor refilled under them, and their write is refused when that read changed their field (`typedEnds`: nothing written, the field shown as read, `card-changed-since`; the words stay in their row only when Enter ended them and it still holds the same line, else they go and the card waits on no row, never given to another line; review 70 R70-1, review 72 R72-1; every other write of the card, `change`, is refused the same way while a read held back changed its field; a label typed in a line's label box and an identifier typed are words typed too, review 72 R72-S1; while that read held back is shown, `showing`, the rows it makes again end the editing of a field that kept the caret, one in a `Loader` (a label box, a place's part), and nothing is written from them, review 73 R73-1; a line whose words did not change writes nothing when its editing ends, and a row that read made again writes nothing from the old row's index, review 74 R74-1; a label or an identifier's kind chosen from a list goes to the line the list was opened on: nothing typed, a read is shown under the open list, and when it put another line in that row the choice writes nothing, `card-changed-since`, whatever was chosen, even that other line's own label or kind, the box then showing that line as read, review 75 R75-1, review 76 R76-1; each write of the card is answered with the field as its file holds it after that write (`things::change`'s `written`, read as the card reads it, `written_as_read`), which the card takes as its own write (`ownWrites`, `ownAnswered`, `takeWritten`): a read is the card's own write only when every write of that field was answered and it says what the last answer says, a read made before the write is never taken for it, and while the card shows such a read nothing is written from it until the read of that write comes (Enter refused, the words waiting, `card-changed-since-kept`; a choice refused, `card-changed-since`); a list opened on a line the card wrote, which then comes back laid out the writer's way, has not moved (`laid`), review 70 R70-N1, review 72 R72-N5, review 75 R75-2, review 76 R76-5; an answer is the card's own by its token alone, whatever id it names (a write sent before an earlier one moved the card's file), a refusal while the card shows a read older than its answered write asks that read again, and a contact's answer is read from the text its writer wrote (`contactcard::field_written`), never a second read of the file, review 78 R78-1, R78-2, R78-N2; a change sent with the card's old id before it heard that an earlier change moved it (a contact's book, a time stretch's start or minutes) is written where that change put it, as the forms' thread keeps each id it moved (`things::Moved`, `moved_since`), its answer the id it was written to (where the earlier answers took the card) and `now` the new one, which the card reads back, an Undo's too, reviews 79 R79-1, 81 R81-2; the card left, by another thing shown, a new one begun, Back or its closing (`leave()`), first commits a word a phone's keyboard still composes (`Qt.inputMethod.commit()`: underlined, not yet in the line, it set no `typing`), then ends the words typed by giving the caret to `caretAway`, while the card still shows their thing: written, or refused and said, never dropped unsaid, review 75 R75-N2, review 76 R76-2), for every type's card alike; a card of a book you only read shown with every field kept, never written), its « Annuler » the card's text put back byte for byte while the file still holds what the change wrote (`contactcard::put_back`, else refused and said), its book a move asked first (`ask("contact-move")`, `ThingCard.change`'s question; its « Annuler » a move back, whose new file the card follows), Delete the mail queue's ten-second removal (`things::removed` hands a contact to `contactcard::remove`), its own block `ContactBlock.qml` (picture, an office's hours, agendas, the person it is, how they reach you, its client and « Facturer » made on the forms' thread, its place; « Écrire » and « Appeler » in the bar; each postal address's « Itinéraire » and two copies from a button by the addresses' heading, `addressActs`).


**The cards** (card-unity step 15, 26 December 2026). Every card below stands on `CardFrame.qml` (rule 16); the side card's types are `thingKinds` in `CardHost.qml` and `MOVED` in `things.rs`, kept equal by a test.

| Card | Its file | Where it shows | What its type adds to the frame | Its Delete |
|---|---|---|---|---|
| Task | `TaskPanel.qml` | `CardHost` (`startNewTask`) | its own title block (`head`: the time spent, a new task's line read as typed), its actions at their width (`barParts`), its column in the body | with Undo |
| Event | `EventCard.qml` | `CardHost` (`startNewEvent`) | its pills' editors (`EventWhenEditor.qml`, `EventPlaceEditor.qml`, `EventGuests.qml`); writes by `eventwrites.rs`; the form over the window for an event with guests | with Undo; a repeating one asks |
| Message | `Reader.qml` | its place in `MailPage` | its acts in the bar (`light`, wrapping), its subject the title, « Laisser entrer » in `foot` | the mail's own acts |
| Note | `NotesPage.qml` (`noteFrame`) | its place in `NotesPage` | `scrolls: false`: its text and its ties each scroll | — |
| Call, text, date asked, dose, meal / nap / night | `CallCard.qml`, `TextCard.qml`, `DatedCard.qml`, `DoseCard.qml`, `NeedCard.qml` | `CardHost` | their own sections; a call is read only | — |
| Project, contract, supply, paper, budget, time spent, sequence | `ThingCard.qml` | `CardHost`; a supply from the Stocks page, its inventory and a code read there | their table; a supply's `SupplyBlock.qml` (what a code says, its stock, lots, planned tasks, history, « Chercher », « Comparer », « Archiver »; read by `ask("supply-card")`, acts by `supply_act`) | `things::remove`, with Undo |
| Movement | `ThingCard.qml` | `CardHost`: « Nouveau ▸ Un mouvement de budget », a budget's « Ajouter un mouvement », « Modifier… » on a row, a message's or a letter's payment (`paymentFill`) | its line read (`ledger::line_of`: who, the amount, the day), a bank's fields `fixed` with why; written by `ledger::card_make`, `card_change`, `card_remove`; « Se répète » makes a recurring payment, which has no card | its removal by what it is made from (Laisser de côté, Pas cette fois, Supprimer), at once with Undo |
| Site | `ThingCard.qml` | `CardHost`: « Épingler un site », a site's « Nom et adresse… » | « Ouvrir » in its bar; a new one from a known site's word or an https address (`sites::made_from`) | `sites::card_take`, put back whole by Undo (`put_back`); on a phone its sign-in forgotten |
| Bookmark | `ThingCard.qml` | `CardHost`: « Nouveau ▸ Un signet vers le web », a row of the Bookmarks page | `BookmarkBlock.qml` (its page or its file, its captures); « Ouvrir »; captured once made when « La capturer maintenant » is ticked; a file's bookmark on the same card, its `file` spot's chooser first (`Sheet::stand_in`) | taken whole with its captures, put back by Undo |
| Client | `ThingCard.qml` | `CardHost`: « Fiche client… » on a contact's card and a project's page, « Ajouter ▸ Client » | written by `clientcard.rs` (a store's client, or `profile:` a profile alone) | refused while an invoice bills it or it holds a file of its own; an extension's client declined, never made again |
| Person | `ThingCard.qml` | its page in `ContactsPage`'s place (`PersonPage.qml`, `inPage`); a new one in `CardHost` | `PersonBlock.qml` (papers, agendas, letters, money, cards, the foot); the signature's editor; written by `personcard.rs` | the record alone (`personcard::remove_now`); yours greyed; the household's « Retirer… » is the whole removal |
| Contact | `ThingCard.qml` (`contactCard`) | its place in `ContactsPage`, and `CardHost` | `ContactBlock.qml` (above); « Écrire » and « Appeler » in the bar; its line read (`contactcard::line_of`: e-mail addresses and numbers) | the mail queue's ten-second removal |

What is still a form: an event with guests (« Invités… »), a supply's own page, and the dialogs that remain, each on the one frame of a dialog (rule 15).

A part's own comment says how a page uses it, with an example. `tst_style.qml` checks the buttons' looks and their contrasts in both themes; `tst_areafilter.qml` the drop-down's; the pages' tests, the parts in their places.

## Tabs
A page that has several views switches between them with `Tabs.qml`, one row of tabs: Settings' sections on a computer, Tasks' six views, Accounts, Money, the Agenda's views (What comes, Day, Week, Month, Search) and Time's period (Week, Month, Year).

```qml
Tabs {
    objectName: "moneyTabs"
    Layout.fillWidth: true
    theme: page.theme
    model: [{ id: "overview", text: page.sioul.text("money-tab-overview") }, …]
    current: page.tabId
    onChosen: id => page.tabId = id
}
```

- **What it shows**: a thin rule under the whole row; the tab shown marked by a thick line in the accent and strong words; the others in muted words, darker with a fine line under the pointer; no fill. Qt's own `TabButton` is not used: under Sioul's palette its Basic look fills the tabs not chosen with the accent.
- **How wide**: it spans the width it is given (`Layout.fillWidth`). Each tab takes an equal share while every name fits in one; else each takes its name's width (measured bold, so that the row never moves as you choose, and measured again when the font changes) and the room left is shared among them. A tab's words are never shortened with "…".
- **When the names are wider than the row**, it scrolls sideways, by a finger or the wheel, and says so: the side that has more fades into the page (`ground`); the tab at that edge shows cut, never whole (the tabs are widened alike so that the row's edge falls in a tab's middle, and a tab brought into view keeps part of its neighbour beside it); on a computer, a chevron at that end brings the next tab into view. The tab shown is kept in sight. Settings at a window of 1100 points scrolls (11 sections), so does Tasks on a phone in French.
- **Keys and screen readers**: the keyboard's focus is on the tab shown: Tab reaches it (or a click), then leaves the row; Left and Right choose the tab before or after, around the ends, Home and End the first and the last, and the focus follows. A screen reader hears a list of page tabs named after the page (`name`), each tab by its words, checkable, the one shown checked and selected: the tabs are checkable buttons, whose state Qt itself tells an assistive tool. `tst_tabs.qml` runs with one listening (`qml-test: accessibility`: `tools/qml-test.sh` starts it on a headless Weston, where Qt's AT-SPI bridge works; offscreen has none).
- **The page decides**: `model` holds `{ id, text }`, `text` fixed words (a translation) or made plain; `current` is the id shown; `chosen(id)` says which was chosen, and the page shows it.
- **Tests find a tab** by its name, `<objectName>:<id>` (`moneyTabs:movements`, `agendaModes:week`, `settingsTabs:devices`, `taskModes:list`, `accountTabs:add`, `timePeriods:month`). `tst_tabs.qml` checks the shares, the scrolling and what says it, the chevrons, the tab kept in sight, a font changed later, the focus and the keys, and what a screen reader is told.
- **What stays as it is**: filters are not views, and keep their own look: Mail's chips, Contacts' category, a budget's Days, Weeks, Months and Years, Notes' List and Folders, the two- and three-way choices inside forms.
- **On Tasks**, the tabs, Step by step, ⋮ and ⚙ are on one row, and the search, the filters and the order on the row under them (`ViewHead.qml`, rule 14); Now and The day have the first alone. On the Agenda and Time, the tabs are above the row of Today, ◂ ▸ and the title, and stay as the page scrolls.

## A column's width, set by its edge

Every boundary between two columns is the same edge as the card's (`CardEdge.qml`), with no grip at rest: a 1-point border in the theme's `line` over the whole height where the edge is `lined` (between a tree of folders and its list), and under the pointer, pressed or focused, a 2-point line in the accent over the whole height (a short coloured grip read as a row's address mark). A tree's scroll bar is 3 points, grey, 4 points from the border, shown while it scrolls (`TreeScrollBar.qml`). `side` says where the column lies ("left" for the card, "right" for a column at the edge's left, the rail or a tree), `keyBase` where its width is kept (`card-width`, or `pane-width.<page>.<column>`, per size class of the window, on this device, never shared), `least` and `most` its bounds. The rail's edge drags between 160 and 320 points and folds the rail to its icons under 120 (`foldBelow`, the `places_named` setting). Tab reaches an edge; ← and → move it by 24 points, Shift four times as far; Enter or a double press gives the column its own width again. No edge on a phone.

## A page's column
Text and forms keep a legible width, centred in the page; tables, grids and cards in several columns take the whole width. `PageColumn.qml` is that column: a `ColumnLayout` given the room the page has (its `ScrollView`'s `availableWidth`), as wide as the theme's `readable` (720 points) at most, centred, or as wide as the room with `wide`.

```qml
ScrollView {
    id: scroll

    contentWidth: availableWidth

    PageColumn {
        theme: page.theme
        room: scroll.availableWidth
        wide: page.section === "devices"
        …
    }
}
```

Settings' sections (What reaches you and Devices `wide`), Papers, Letters and Tasks ▸ Now lay their content in one. The title and the tabs of a page stay outside it, across the page.

## The folder tree
Folders show through one implementation. `FolderNodes.qml` makes the lines of a tree from paths written `a/b`: each folder by name, case aside, before what lies in it; a folder named only by what lies in it is a folder too; `all` adds a first line for everything (path `""`); `tops` are lines kept in their own order with their own words and icon (the Letters page's states), with the folders under their path; each line counts what it holds, its folders' included; with `withItems`, what lies in a folder comes after its folders; with `open`, a folder is folded until opened. The Notes page's list is made of it (`NotesPage.qml`, `tree()`: its notes inside their folders, folded until opened), and so is the sidebar.

`FolderTree.qml` is the one tree (the views' redesign of 16 December 2026, questions 17 to 30), at the left of the Mail, Notes, Bookmarks and Letters pages: lines and nothing else, no heading, no toolbar, no number. A virtual first line (`all`, no menu) sits above a filet; sources (`tops`, Letters' states) come in their order, in bold, open at first; folders follow by name, indented 16 points a level, 36 points high, shut at first. A chevron folds a line that holds folders; what is open is kept on the device (`keepsLine: false` keeps that alone, the page saying its line with `show`: Mail's) (`sioul.viewText("tree-open.<keptAs>")`: the folders opened, and `-` before a source shut), and the way to the line chosen never folds. The line chosen has the rail's selected look (a tint of the accent, a 3-point bar, the name in bold), narrows the page's list (`selected`, `chosen`), is kept on the device (`keptAs`) and, once gone, clears to `fallback` after the page's data is read (`ready`). A line's menu opens by a right click, a long press, the Menu key or Shift+F10, and ⋮ on the line under the pointer and on the line chosen: « Nouveau dossier dedans… » where the tree `makes` folders, then on a folder of the person's own (`own`) « Renommer… », « Déplacer vers… », « Supprimer… », the same words in every tree (`tree-*`). The last line, « Nouveau dossier… », makes a folder at `newPlace` (the first level, or the source where you are); a right click on the room under the lines does the same. Keys, none a letter: ↑ ↓ Home End, → opens or goes in, ← folds or goes up, Enter chooses (on the last line, a new folder), F2 renames, Delete asks to delete; the tree is one stop of Tab. The page does each act (`asked(act, path)`), asking names and places in `TreeDialog.qml`, the one dialog: a name for a new folder and a rename, « Dans » for a new folder and a move, among the tree's `places` (« Premier niveau » first where the tree has one, never the folder moved nor its own); no path is typed with « / ». Bookmarks delete an empty folder at once and ask once before a folder holding bookmarks; Letters keep a deleted folder's letters at the state's own level (`Letters::delete_folder`). On a phone (`folds`) the tree folds behind one button that says where you are. More views than one stand above the filet with `virtuals` (Notes' « Changed lately » and « No folder »), their paths starting with `/`; `look(path)` says more of a line (a name, an icon, a source's colour, something unread, a folder kept on its server only, a line that only folds), `ordered` keeps the order given, `extras(path)` adds the page's own lines to a menu. Where a page's columns do not fit, and on a phone, `TreeDrop.qml` holds the one tree behind a drop-down saying where you are: a list under it on a computer, a sheet from the bottom on a phone; the page lays the tree in its column or in the drop-down's `room`.

Deleting a folder (question 22, 22 December 2026): Notes asks Rust what it holds off the window's thread (`ask("note-folder-holds", {path, n})`), deletes an empty one at once, and asks once for one that holds something (`tree-delete-ask`, with counts); `removeFolder` then moves each file to the vault's `.trash` on a thread of its own (`notes::trash_folder`), with one Undo (`notes::untrash_folder`); all or nothing: a file that cannot move, or a folder that will not go (a file a sync wrote into it meanwhile), puts every file back and the folder stays, said (`tree-folder-kept`). Mail asks once, then `mailbox::delete_folder_with_all` reads the folders inside it from the server's list at that moment (levels without messages of their own, `\Noselect`, included), moves the messages of each (the UIDs read once after SELECT, sent as one span `first:last` of what was found, never `1:*`: review-3 M7) to the server's own trash folder (none: nothing done, `sync-said-no-trash`; one inside the folder, found by a name in another language, refused: M9), checks with `STATUS` that nothing arrived in each folder (a message left, on a server that moves; on one that copies and keeps its copies marked deleted, a `UIDNEXT` that moved since SELECT: `arrived_since`, M6; then `sync-said-arrived`), and deletes the folders, the deepest first; a level without messages that went by itself with its last folder (Dovecot's Maildir++) is passed over, the folder above it saying whether it still stands (M8). On Gmail (`X-GM-EXT-1`) a folder is a label: the labels alone are deleted and no message moves, since a message moved to Gmail's bin leaves the Inbox too; the question says so (`folder-delete-ask-labels`, from the address's `labels`). A run that stops says what is already done (`folder-delete-moved`, `folder-delete-gone`), and the folder list kept here and the sync states follow what the server holds whatever happened. Bookmarks and Letters keep their own ways (a bookmark's removal; a folder's letters go up to their state's level). Every other act of the three trees on a folder has its Undo in the status line too (the owner's decision of 28 December 2026, never « the inverse act undoes »; `mail::offer_back`): Notes' folder made (`work::make_folder`: taken out again while empty, else too late), renamed (`rename_folder`, `renamed_folder` back), moved with a note moved (`move_in_notes`: moved back where it was); Letters' folder made (`letters::new_folder`, `unmake_folder_now` while no letter is in it), renamed or moved (`move_folder`: the reverse move), deleted (`delete_folder`, `delete_folder_placed` keeps where each letter was, `undelete_folder_now` makes the folder again and files back each letter still at its state's level); Bookmarks' folder made, renamed or moved, removed while it holds no bookmark (`bookmarks::folder_undone_by` on the bookmarks' thread: removed again, renamed back, made again with the folders that were inside; the page read again by `thing_written` of kind `bookmark`). A bookmarks' folder removed with its bookmarks keeps its question and has no Undo. Tests: `letters::tests::a_folder_of_letters_act_is_undone`, `bookmarks::tests::every_folder_act_offers_its_undo`.

On a phone the folders are never a page of their own (22 December 2026; gui-redesign mockup 18): a page of folders (Mail, Notes) exposes `barTree`, its `TreeDrop.qml` folded with `ownButton: false`, and `barWhere` ({title, icon}); the window's bar (`main.qml`, `barTree`) draws a drop-down with them in place of the page's name, which opens the tree as a sheet from the bottom. Mail makes the tree's lines only while the sheet is open, and its mailbox filter (areas, addresses) sits under them there (FolderTree's `below`, counted in the sheet's height by `wholeHeight`). Back on a phone goes from a message to the list, and from the list out of the page.

Drag and drop (17 December 2026): a folder of the person's own, dragged by its line, goes inside the line it is dropped on (`moved(path, into)`; onto a source, its first level), never into itself, a folder it holds, where it already is, or the virtual line, and only where the page's `movesTo` allows (Letters: inside its state). Each page does the drop as its « Déplacer vers… » does (Letters `folderDialog.acted`, Bookmarks `folderAsk.acted`), so every drop has its menu line. A thing of the page whose drag carries one of the tree's `takes` keys goes into the line too (`took(into, source)`; no page offers one yet). The line under the drag takes the accent's frame of 2 points; a folded line under a drag that stays 700 ms opens. A drag's key is the tree's own (`sioul-folder-tree:<keptAs>`), so nothing goes from one tree to another; no drag on a phone. The drag is started by the line's `DragHandler` and followed and let go by a `PointHandler` over the lines, which outlives the lines made anew when a folded line opens.

## Settings on a phone
On a computer, Settings' sections are tabs across the page. On a phone (`compact`), the page opens on the list of its sections, each with its name and one line saying what it holds (`settings-about-<section>`); nothing of a section is made behind the list, nor the computer's tabs. A tap opens a section, with its name as the page's title, and Back (the system's, or the arrow in the page's bar: `canGoBack` and `back()`, as other pages) returns to the list. A link to a setting from elsewhere (`window.showParameters(key)`, `sioul:settings/<key>`, `settings:<key>`, a notice, the Porch) opens its section there as on a computer, and Back then leaves Settings, as from any page; so does setting `section` (the pictures' steps), with Back to the list. Settings left, the next visit opens on the list. `tst_settingstabs.qml` checks both widths, every kind of link, and that each line of the list says what it holds within its row.

## Sections
`Section.qml` is a heading and a frame around a group of fields, for cards and dialogs: the heading in strong words in the accent, said as a heading to screen readers; under it the group on a card's surface with its thin border, so that the fields on it stand out. What it holds goes in its column. Without its frame (`framed: false`), the group lies flat on what holds it. A section that folds is a `Fold` with `framed: true`: its line, with its arrow, is the section's heading (each section of a phone's card in Settings ▸ Devices, at every width, what it holds made once opened); a device's Details fold flat on its card.

```qml
Section {
    Layout.fillWidth: true
    theme: page.theme
    title: page.sioul.text("…")

    TextField {
        Layout.fillWidth: true
    }
}
```

Settings' rows are shown this way, one frame per heading (`group` in `settings::for_view`).

## Icons, fonts and resources
A *resource file* (`.qrc`) lists files that the build compiles into the program; QML and C++ reach them by addresses that begin with `qrc:/` or `:/`.
- **The pages themselves** are resources of Sioul's QML module: `crates/sioul-app/src/lib.rs` loads `qrc:/qt/qml/com/aurelienpierre/sioul/qml/main.qml`.
- **Icons** are named as the desktop's icon themes name them (`view-task`, `mail-message`: `Theme.qml`'s `kindIcons`), and drawn by `Icon.qml`, an `IconImage` read on a thread. The Breeze icons Sioul uses are bundled, light and dark, in `crates/sioul-app/icons/`; `crates/sioul-app/src/desktop.rs` (`icons`) makes them stand in for whatever the desktop's icon theme lacks, and is the theme itself where the desktop names none (Windows, macOS, a phone). A new icon: name it in the QML or the Rust, then run `tools/bundle-icons.py` again (it needs the Breeze icon theme installed), which copies every Breeze icon the sources name and writes `icons.qrc`. It never empties the folder: Sioul's own icons there (`sioul-web.svg` for Sites, `sioul-texts.svg` for Texts: its `OWN` list) are kept and listed, a Breeze icon no longer named goes, and nothing else is touched.
- **The light or dark set follows the window's colours**, not the system's setting: as Sioul starts, the colours chosen in Settings, else the system's as `main.qml` decides them (`cpp/palette.cpp`, as `Theme.darkFrom`); then `main.qml`'s Theme calls `followIcons` whenever its colours change (the system turning dark at night, a choice in Settings), and `Icon.qml` reads its name again from the set now in use. Buttons and menus tint their icons with the palette's colour, so only `Icon.qml`, which draws an icon in its own colours, needs it. Until 13 October 2026 the set was chosen once, by the system's setting (Windows' registry, macOS's appearance, light elsewhere). On Windows 10 in dark mode, Qt's Windows Vista style draws a light palette, so the window was light and its icons light too; a phone in night mode drew dark icons on its dark window; and neither followed a change while Sioul ran.
- **Where a calendar, a list or an address book is kept** (28 November 2026): `PlaceMark.qml`, a 16-point icon beside its name, `drive-harddisk` for one on this device only, `folder-cloud` for one on a server, from Rust's `vdir::Kept` (`{here, words}`), its words its tip and what `Icon.qml` gives a screen reader; in a drop-down, `PlainComboBox.qml`'s `whereKept` (one `Kept` or null per choice, by index): the icon before each line (`icon.name`, `Accessible.description`) and before the one shown, with room made for it. A list of its own delegate (TaskPanel's lists, an extension's calendars) draws the same from the same array. The property is not called after a role: a choice's own field (an address book's `kept`, its words) would stand in for a delegate property of that name.
- **The test of the bundled icons** (`cargo test --release -p sioul-app --test icons`, on the three systems of the CI): every name the window gives (`icon.name`, `iconName`, an object's `icon`, an `IconImage`'s `name`, the tables and functions named for icons, the weather's and the mail folders' from Rust) is read by Qt in both sets with no theme of the system's, and every bundled SVG draws something. A name given any other way is not seen: give it one of these ways.
- **Sioul's own icon** (`app.qrc`) and **Sioul Symbols**, a small font of the symbols system fonts may lack (`fonts/fonts.qrc`, made by `tools/make-symbols-font.py`).

`build.rs` names the three `.qrc` files ([cxx-qt.md](cxx-qt.md#buildrs-what-the-module-holds)). Qt's documentation: [the Qt resource system](https://doc.qt.io/qt-6/resources.html).

## Words
A page holds no sentence of its own (proper names and credits aside, such as `© OpenStreetMap`): every text is asked of Rust by its message's name, `sioul.text("stopped-done")`, `sioul.textWith("stopped-at", "when", card.stopped.when)`, `sioul.textArgs(…)`. The Qt way, `qsTr()`, is not used. How the messages are written: [fluent.md](fluent.md).

## Words from outside, as plain text
Qt guesses rich text. A `Text` or a `Label` left at `Text.AutoText`, the default, draws as HTML any string whose first tag looks like one; the controls (`Button`, `MenuItem`, `CheckBox`, `RadioButton`, `ItemDelegate`, `TabButton`, an `Action`, a `ToolTip`), the title of a `Dialog` or a `Menu`, a text field's `placeholderText` and a `ComboBox`'s list draw their words through such an item, with no `textFormat` to say otherwise. A name, a subject or an event's title holding `<img src="http://…">` then loads that picture from the network, which tells whoever chose the address that it was seen, when and from where; and a button holding it crashed the window (Qt 6.11). Words from outside are everywhere: a sender's name, a contact's or a list's, an event's title from a shared calendar, a folder's name from a server, a site's, a caller's. So every binding that draws words shows one of:
- **fixed words**: a string, a number, a translation (`sioul.text(…)`), or `sioul.textWith(…)`/`sioul.textArgs(…)` whose values are fixed words themselves;
- **words made plain**: `theme.plain(…)` (`Theme.qml`) puts a word joiner, U+2060, after each "<", so that Qt never takes one for a tag, and nothing shows of it; where a file has no theme, the same replacement is written out (`Icon.qml`, the menus of usual sites). In rich text on purpose (a link), words are escaped instead: `theme.escaped(…)`;
- **a `Text` or a `Label` told `textFormat: Text.PlainText`**, the simplest for them, whatever its binding.

Examples, as the pages write them:

```qml
Label {
    text: row.modelData.name
    textFormat: Text.PlainText
}
Button {
    text: page.theme.plain(page.sioul.textWith("overlap-open", "title", openOne.modelData.title))
}
PlainComboBox {
    textRole: "label"
    valueRole: "id"
    model: column.words.fields.map(f => Object.assign({}, f, { label: column.theme.plain(f.label) }))
}
```

What a person types (a `TextField`, a `TextArea`) is plain text already, and kept as typed. Code that saves or sends reads the data, never the words a control draws (a `ComboBox`'s `currentText`): the word joiner would go with them (the form that makes a task list takes its account by its place in the list, `TasksPage.qml`). The few views that are rich on purpose (a message's HTML, made safe in Rust by `reading::safe_html`; Markdown made HTML by `compose::markdown_html`, which shows HTML written in it as words and a picture from elsewhere as a link) say why in a comment holding "rich on purpose:", on their line or the line above. `tools/check-plain-text.py` holds every page to this ("Checking QML", below), and `tst_plaintext.qml` shows Sioul's components such words while a stand-in web server notes what is asked of it: nothing is fetched, nothing crashes.

**"&" in a list or a menu.** A button and a menu line read "&" as the mark of their shortcut key and leave it out ("R&D" drew "RD"), and a `ComboBox`'s list is made of such lines. Menus double each "&" of words from outside (`.replace(/&/g, "&&")`, "&&" being one). Every ComboBox of the window is a `PlainComboBox` (`PlainComboBox.qml`), whose list does it, its closed box being a text field, which shows the text as it is; a ComboBox with a list of its own doubles the "&" itself (the task lists' in `TaskPanel.qml`). `tst_plaincombobox.qml` measures what a line draws against the same words in a plain `Text`, Qt's own list included, which leaves the "&" out.

## A computer, a tablet and a phone
The same files serve all three, and three questions decide what differs, never "is it Android?" alone ([android.md](android.md#tablets)):
- **The width**: `main.qml`'s `compact` is true below 720 pixels (a phone, a tablet in split screen, or any narrow window): the room decides the layout, on every system. The places then come over the pages from the left (☰), and each page shows one pane at a time; a page that opened something (a message, a task) says so with `canGoBack`, and its `back()` closes it, which Android's Back calls (`backTaken`). A popup or a dialog takes the keyboard's focus as it opens (`SafePopup.qml`, `SafeDialog.qml`: `focus: true`), so that Escape and Android's Back close it first: Qt's popups take Back only while they hold the focus, and while one that closes on Escape is open Qt holds the window's shortcuts back. A popup beside a field still being typed into keeps `focus: false`; a Back that nothing took reaches the frame's keys, which go back as the shortcut does. `theme.compact` narrows the margins.
- **The system**: `Qt.platform.os === "android"` only where Android's own ways differ (the window has no title bar of its own there, nor a tray, nor a minimum size; a site opens in a screen of Sioul's own, PDFs in other apps); `sioul.telephony` where calls and texts need a SIM (the Texts place, an `sms:` link, the call screening's settings).
- **The device's kind**: `sioul.deviceKind`, "phone", "tablet" or "computer" (`devicekind.rs`), for what follows the person: the Settings tab's name, where Mail's topics look for groups. Never the layout.
- **An editing card's width** (the task panel, the event form, "How was it?"): no cap of its own. Its natural width is its fields at about 70 characters of the body font (a readable line: Bringhurst's 45 to 75 characters), or its tiles side by side (`CostTiles.naturalWidth`), whichever is wider, measured with a `FontMetrics` of the card's own font. The task panel takes it while the list beside it keeps 480 pixels, or half the room in a narrower window (`TasksPage.panelWidth`); the event form and "How was it?" take it up to the window less the usual margins (`theme.gap`). On a phone, a card takes the whole width less those margins. Over the whole window, it keeps to the window's safe area (`SafeDialog.qml`: never under a phone's system bars; [android.md](android.md#pages-and-scrolling)).
- **A card's width, set by its edge** (`CardEdge.qml`, 12 December 2026): every object's card opens in the window's one card host (`CardHost.qml`), from every view, so one edge serves them all. On a computer the card is as wide as its edge says (`main.qml`'s `pageArea.cardWidth` reads `cardEdge.cardWidth`): its own width (`CardHost.naturalWidth`, at most half the page) until you drag the edge (a `MouseArea` over its left side, a grip drawn in its middle, the pointer's split shape) or focus it with Tab and press ← or → (Shift: four steps). No letter is a shortcut (keyboard layouts differ: BÉPO, AZERTY, QWERTY); Enter or a double press gives the card its own width again. The width is kept with the window's own state on this device, never shared (`viewNumber("card-width.<class>")`, per size class: under 1200 points, under 1600, wider), written when a drag ends or after a pause in the keys, never at each step. It stays between 360 points (a phone's card) and the page area less 240 (a strip of the page in view); when the page can no longer keep its room beside it (`cardRoom`), the card goes over the page's right part, as before. A phone's card takes the whole page, and the edge is neither shown nor reachable. `Description.qml` gives the notes a measure of about 75 characters of their font (`measure`, a `FontMetrics`), so a wide card keeps them readable. Tests: `tst_cardedge.qml`, `tst_cards.qml` (`test_the_notes_keep_a_readable_measure_in_a_wide_card`).
- **A tick shown at once**: a box ticked in a card is drawn from the card's own copy of the data, changed in the same turn of the event loop (no wait for the write, the plan or a read), and the write goes off the window's thread; once written, only the cards that show the item read it again (a targeted signal, `items_changed`, which names the items written), and a write that fails reads the item again, which puts the box back. `TaskPanel.tick`, `EventCard.tick`, docs/tasks.md ("Checklists").
- **Fingers**: `theme.touch` (Android, a phone's or a tablet's, and the runner's phone and tablet sizes) keeps what is tapped a fingertip wide: the tiles' cells are 30 pixels at least, and the tiles stand in one column wherever two would make them narrower.
- **Files of their own**: Android has no Qt WebEngine and no Qt PDF, so `qml/android/SitesPage.qml` and `qml/android/PdfView.qml` replace the computer's (`build.rs` lists one or the other, and `main.qml`'s `pageFiles` picks the Sites page). Both Sites pages share their list and menu (`SitesList.qml`, `SiteRow.qml`, `SiteMenu.qml`; a site's fields are on its side card); Android's imports the window's folder (`import ".."`) to find them. **A file of `qml/android/` declares every property of its namesake**, used or not: QML refuses a whole page that gives a component a property it lacks, so a page that gives one only the computer's file has loads on a computer and is never made on the phone, with nothing drawn in its place (the Notes page from 3 to 26 November 2026: it gave the PDF view `sioul`, `theme` and `window`, which the phone's did not declare). `tst_pdf.qml` holds the two PDF views to the same properties, and `tst_androidset.qml` makes every file of the phone's set (`tools/qml-test.sh`'s `qml-test: android`: `qml/android/` over `qml/`, without `build.rs`'s `desktop_only`), and the Notes page from it at a phone's size in each of its states. The tray, `qml-desktop/Tray.qml`, is loaded on computers only, in a folder apart so that the phone's build does not carry it.
- **Touch**: a right click opens a menu with a mouse; a finger has no buttons. Each such place has two handlers, one for the mouse and the touchpad, one for the touch screen's long press (`NowDoor.qml`):

    ```qml
    TapHandler {
        acceptedButtons: Qt.RightButton
        // A touch has no buttons: on a touch screen, the long press below.
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onTapped: applet.openMenu()
    }
    TapHandler {
        id: hold

        acceptedDevices: PointerDevice.TouchScreen
        onLongPressed: {
            …
            applet.openMenu()
        }
    }
    ```

- **Checking a phone's layout on a computer**: `SIOUL_GRAB_PHONE` lays the window out at a phone's size (412 × 891) when it saves images of the pages ([android.md](android.md#what-differs-on-android)). A tablet's: `tools/demo/run.sh --release OUT en tablet`, each page at 1280 × 800, the kind a tablet, no title bar of Sioul's and touch, as on Android ([android.md](android.md#tablets)).

## Pitfalls the code's comments name
- **Binding loops.** A binding that, through others, changes what it reads, runs again and again; Qt stops it and warns ("Binding loop detected"). `TaskPanel.qml` gives the title field a fixed `implicitWidth: 120`, since "the text's width would follow the width it sets, a binding loop". `MailPage.qml` opens the first folder in `Qt.callLater(…)`, after the bindings reading the accounts are done, because opening it at once "changes what they read (a binding loop when done at once)". `Qt.callLater` runs a function once the current changes are over.
- **Assigning over a binding** ends it (above): bind it again with `Qt.binding`.
- **What is made later is `null` before** (above): check a `Loader`'s `item`, reach a form through `now()`.
- **Changing an object inside a `var`** tells nobody (above): assign a new one.
- **A page out of sight** keeps what it showed: `PorchPage.qml` copies `sioul.porch` into its own `porchText` only while it is visible, and again when it comes back, so that results landing meanwhile cost nothing.
- **A window shown too early**: `main.qml` sets `visible: true` and maximizes the window in `Component.onCompleted`; its comment says that a `visibility` set in the declaration "left a phone's window unshown: a black screen".
- **A tray menu shown by itself**: `Qt.labs.platform`'s `Menu` is visible by default, and a visible menu is a menu on the screen: Plasma's tray menu, and the widgets' fallback, then opened it at the screen's top left corner, unasked, as Sioul started. `qml-desktop/Tray.qml` sets `visible: false` on it; a right click on the tray icon still opens it.
- **A field with an input mask, half typed**: Qt says neither `accepted` nor `editingFinished` while the mask is not filled, and a Tab into it leaves the cursor at the end of the mask, where digits go nowhere. `ClockField.qml` selects the whole text on the way in, starts over on a digit when the mask is full, reads what was typed on the way out, and says `editingFinished` itself when that changed the text.
- **Esc and a popup without the focus**: a popup hears Esc only while it holds the focus, so a form's dialog behind it closes instead. A field that keeps the focus beside its popup takes Esc with `Keys.onShortcutOverride` (`ClockField.qml`, `DateField.qml`).
- **The editing keys** (Copy, Cut, Paste, Select all): no `Shortcut` of a window or a page holds them; a shortcut of Sioul's own on one is an `EditingShortcut` (`EditingShortcut.qml`: a card's paste of a picture in `CodeScan.qml`, a PDF's copy of its selection in `PdfView.qml`), which acts only while it is shown and no field or text area has the keyboard. Qt's fields keep these keys from a window's shortcuts while they can be typed in, but a read-only one lets them through: a PDF's Copy, enabled whenever a selection was left on a page, took Ctrl+C from a read-only field. `tests/qml/tst_clipboard.qml` presses the keys in the window, a modal card and a popover, with such shortcuts enabled; CI runs it on the three systems.
- **The focus and a phone's keyboard**: a `TextInput` given the focus raises the soft keyboard, and it gets the focus back from its dialog when a sheet over it closes. `ClockField.qml` sets `focus: false` on the field before it opens its sheet.
- **A press on a popup's opener**: with `CloseOnPressOutside`, the press closes the popup and the click opens it again. `Popup.CloseOnPressOutsideParent`, with the opener inside the popup's parent, lets the button close what it opened.
- **Every object made costs something later**: with Qt 6.11, each item shown, hidden or restacked makes Qt walk the window's whole tree at the next frame ([android.md](android.md#pages-and-scrolling)). Make as little as the page needs.

## Checking QML
- **qmllint**, Qt's linter: `tools/lint-qml.sh`, after `cargo build --release -p sioul-app`. It lints the pages as one module, with the `qmldir` and the type description (`plugin.qmltypes`) the build wrote, so that qmllint knows Sioul's own types. Qt's documentation: [qmllint](https://doc.qt.io/qt-6/qtqml-tooling-qmllint.html).
- **Words from outside drawn as plain text**: `tools/check-plain-text.py`, which `tools/lint-qml.sh` and `tools/final-pass.sh` run, needs no build. It reads each binding that draws words (`text:`, `title:`, `ToolTip.text:`, `placeholderText:`, a `ComboBox`'s `model:` by its `textRole`, `ToolTip.show(…)`, and words given in JavaScript, `label.text = …`, to an item named by its id) with a small parser of the JavaScript the pages use: a ternary is safe when both its branches are, `a + b` when both are, `x.map(v => …)` when what it maps to is, a comparison always; any other name or call is someone's words until made plain. A custom component is followed to its root type: a `Button` with a `contentItem` of its own draws its words itself, and is checked inside. It prints each binding that fails, `file:line: Type.property: expression`, and exits with 1 when there is one ("Words from outside, as plain text", above).
- **A line that starts with a parenthesis**: JavaScript inserts no semicolon before it, so `f(x)` followed by a line `(a as B).go()` calls what `f` gave back, and qmllint says nothing (the folder chooser of the Notes page's prompt did nothing on Android that way). `tools/lint-qml.sh` refuses such a line unless a condition (`if`, `while`, `for`) or a comment comes before it: put each step in braces, and name what a cast gives (`const own = loader.item as FolderBrowser`) before calling it.
- **Tests**: `tools/qml-test.sh` runs the QML tests of `crates/sioul-app/tests/qml/`, each component on a stand-in for Sioul, with Qt's QtTest; no build needed ([building.md](building.md#the-checks-before-a-commit)).
- **Images of every page**: `tools/demo/run.sh <folder> en pages` starts the window on the demo profile, in a sandbox, shows each page in turn, saves it and quits (`SIOUL_GRAB`); another step list in place of `pages` acts in the window. It is the one way to start the window for a check ([building.md](building.md#running-the-window-for-a-check)).
- **Qt's messages** (QML errors, warnings, `console.info`): Fedora's Qt sends them to the system journal; `QT_FORCE_STDERR_LOGGING=1` brings them back to the terminal. Each page's making time is logged as `sioul-perf: … made in … ms`.
