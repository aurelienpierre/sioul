// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The colours, spacing and reading type of every window: muted, with even
// steps of lightness, no pure white or black, no red for lateness
// (docs/design.md, "Keyboard and senses"). Light or dark follows the desktop.
//
// Each pair that is drawn together keeps its contrast: text on surfaces,
// light text on the accent, text on the hover tint and on the selection. Qt's
// Basic style draws a hovered list entry in `highlightedText` on `light`, and
// selected text in `highlightedText` on `highlight`: both are given colours
// that read on each other here (SioulWindow.qml).

import QtQuick

QtObject {
    id: theme

    // Dark or light: the desktop's, unless forced (for the window's images).
    property bool dark: false

    // Whether the window is dark: the colours chosen in Settings (`chosen`,
    // "dark" or "light"); else, with high contrast on, the system's own
    // colours, by their lightness (`lightness`, the palette's window colour);
    // else the system's colour scheme when it says one (`scheme`,
    // Qt.styleHints.colorScheme: Windows 10's style draws a light palette in
    // dark mode); else the palette's lightness again. Pure, tried by
    // tests/qml/tst_theme.qml; cpp/palette.cpp says the same for the icons
    // chosen as Sioul starts (docs/qt-quick.md).
    function darkFrom(chosen: string, scheme: int, lightness: real, highContrast: bool): bool {
        if (chosen !== "")
            return chosen === "dark"
        if (!highContrast && scheme === Qt.ColorScheme.Dark)
            return true
        if (!highContrast && scheme === Qt.ColorScheme.Light)
            return false
        return lightness < 0.5
    }

    readonly property color background: dark ? "#1e1f1c" : "#f5f2ec"
    readonly property color surface: dark ? "#272824" : "#fbfaf7"
    readonly property color text: dark ? "#e6e2da" : "#2d2a26"
    readonly property color muted: dark ? "#a8a297" : "#6b655c"
    readonly property color line: dark ? "#3b3b36" : "#e2dccf"
    readonly property color button: dark ? "#34352f" : "#ebe5d9"
    // Under the pointer, or chosen in a list: text keeps its own colour on it.
    readonly property color hover: dark ? "#3a3b35" : "#e5ded1"
    // A pressed or toggled tool button, a scroll bar's handle: one step past the line.
    readonly property color pressed: dark ? "#55574f" : "#c9bfac"
    // Selected text and keyboard focus rings: a mid tone, readable under text and around buttons.
    readonly property color selection: dark ? "#5d8471" : "#5f8572"
    readonly property color accent: dark ? "#93b5a2" : "#4c6b5c"
    readonly property color accentText: dark ? "#1e1f1c" : "#fbfaf7"
    // A button selected (one choice among several, a state that is on): a light
    // tint of the accent under its 2-point frame in the accent, the accent a
    // fifth (light) or a sixth (dark) of the way in from the cards; the text on
    // it 10.4:1 light and 8.4:1 dark, the frame 4.3:1 and 4.8:1 against it
    // (qml/style/StyleButton.qml, tests/qml/tst_style.qml).
    // Named apart from the light or dark choice `chosen`, which main.qml's Theme declares.
    readonly property color chosenTint: dark ? "#383f38" : "#d8ddd8"
    // What you type in or choose from (a text field, a text area, a combo box, a
    // box to tick): a fill of its own, a step below a card's surface (light
    // 93 L* against the cards' 98; dark 9 against 16) and away from a filled
    // button's; the text on it 12:1 light and 13.5:1 dark, the placeholders 4.9:1 and 6.9:1.
    readonly property color field: dark ? "#191a17" : "#eeece6"
    // The firmer border of what you type in, and the outline of a flat button:
    // 3:1 or more against the field, the cards, the page and a filled button,
    // in both themes (WCAG's contrast for what tells a control apart).
    readonly property color edge: dark ? "#807d73" : "#857d71"
    // The border of a field with the focus, 2 points: the accent's hue, darker
    // on light pages and lighter on dark ones, so as to stand 3:1 or more
    // against the border at rest (3.1:1 both) and 10:1 or more against the fill.
    readonly property color focusEdge: dark ? "#d4e1da" : "#27372f"
    readonly property color warm: dark ? "#d4a56c" : "#8f6330"
    readonly property color forged: dark ? "#d38e70" : "#97573a"
    readonly property color focus: dark ? "#c9d9cf" : "#2f4a3d"
    // Each address's colour (the unified mailbox's part 4; 9 December 2026), in
    // order of the addresses' priority unless chosen in Accounts
    // (`mailbox::tints`). Eight hues after Okabe and Ito's palette for colour
    // blindness: the first six stay apart (ΔE2000 7 at least) for normal
    // vision, deuteranopia, protanopia and tritanopia alike (Machado 2009 at
    // full severity); no two blues among them, light #4 a rose and dark #3 a
    // red (review of 10 December, F12). `accents`: the left edge of a message's
    // row wherever several addresses mix, 3:1 at least against the page, the
    // hover and the chosen row in both themes; `tints`: the same hues, quiet,
    // under an address's letter, the window's own text on each 10:1 light and
    // 4.5:1 at least dark (tst_mailbox.qml measures all of it).
    readonly property var accents: dark ? ["#4a9fd8", "#e69f00", "#12b583", "#f2665f", "#7cc6ef", "#d88ab5", "#e0d43c", "#a3a3a3"] : theme.tagPalette
    // The same hues as `accents` on light pages: the palette a tag's colour is
    // chosen from (TagLookEditor.qml), kept as written; drawn on a dark page as
    // the dark accent of its place (`tagColour`).
    readonly property var tagPalette: ["#0072b2", "#a86e00", "#00805d", "#9c2a00", "#d1335f", "#b0508a", "#8a7c00", "#6e6e6e"]
    // Tags' looks (docs/looks.md), as the shared settings keep them
    // (`sioul.tagLooks`, which main.qml gives): {type: {key: {icon, colour, coloured}}}.
    property var tagLooks: ({})

    // A tag's key: a topic's id as it is, any other tag's name trimmed and in lower case.
    function tagKey(kind, name) {
        const said = String(name === undefined || name === null ? "" : name).trim()
        return kind === "topic" ? said : said.toLowerCase()
    }
    // A tag's look, {icon, colour, coloured}; null for none (its name alone, in the text's colour).
    function tagLook(kind, name) {
        const set = theme.tagLooks ? theme.tagLooks[kind] : undefined
        const look = set ? set[theme.tagKey(kind, name)] : undefined
        return look && (look.icon !== "" || look.colour !== "") ? look : null
    }
    // A tag's colour as drawn: a palette's colour as this theme's accent of its place, any other as chosen.
    function tagColour(colour) {
        const at = theme.tagPalette.indexOf(String(colour).toLowerCase())
        return at >= 0 ? theme.accents[at] : colour
    }
    readonly property var tints: dark ? ["#2e4d60", "#664d12", "#1a5442", "#6a2e2c", "#405b68", "#614653", "#646028", "#4e4f4d"] : ["#c7e0ee", "#ecdfc7", "#c7e3db", "#edd5cc", "#f6d0d4", "#eed8e5", "#e5e2c7", "#dfdfdf"]
    // A phone held upright: narrower margins and spacing (main.qml says when).
    property bool compact: false
    // Fingers rather than a mouse (a phone, or the runner's phone size): what is
    // tapped is kept a fingertip wide (CostTiles.qml).
    property bool touch: false
    // The spacings, by what they part (docs/qt-quick.md, "The look of each kind
    // of thing", rule 17); a page uses these names, never a number of its own.
    // Around a page and between its sections, cards and columns.
    readonly property int gap: compact ? 10 : 16
    // Between two sections of a card or a column.
    readonly property int sectionGap: gap
    // Between the rows of a group (a section's fields, a list's lines in a card).
    readonly property int rowGap: 8
    // Between a label and the control it names, beside or above it.
    readonly property int labelGap: 6
    // Inside a card or a section's frame, on every side (Panel.qml, Section.qml).
    readonly property int cardPadding: compact ? 10 : 14
    // An object's card, one geometry for every type (card-unity, 24 December 2026; CardFrame.qml,
    // tests/qml/tst_cardunity.qml): its bar's height from the card's top, the line under it; the
    // bar's buttons this much nearer the card's edges than `cardPadding` (their own padding); the
    // room above and under its title; above a detail's heading; between two pills of a row (the
    // rows themselves touch: a pill keeps its own air); the links' bar's height at its bottom,
    // edge to edge. A card's file sets none of these by a number of its own (tests/card_frame.rs).
    readonly property int cardBar: 48
    readonly property int cardBarInset: 4
    readonly property int cardTitleGap: 5
    readonly property int cardHeadGap: 10
    readonly property int pillGap: 6
    readonly property int cardFoot: 52
    // One step of indentation: what a fold holds sits under its words, past its
    // arrow (Fold.qml); a level nested under another, one step more.
    readonly property int indent: 24
    readonly property int radius: 6
    // A button's corners, the one place that decides them (a rule of 22 December 2026,
    // docs/qt-quick.md, "Actions round, filters square"): a button that does something
    // (New, Save, Start, ⚙, « Tout montrer ») is rounded; one that chooses what a view
    // shows (a filter's drop-down, the agendas, « Afficher », « Filtres (n) », a topic in
    // the topics' list, a sortable column's head, every DropDown) is square. Such a button
    // says so with a declared `property bool chooses: true`; its role stays the honest
    // one (a Button), so that screen readers keep its press action (Orca, TalkBack). The
    // button styles (qml/style/, BareButton.qml, LineButton.qml, RailButton.qml,
    // DropDown.qml) ask this; a page never sets a button's corners by hand.
    function chooses(control): bool {
        return !!control && control.chooses === true
    }
    function corners(control): int {
        return theme.chooses(control) ? 0 : theme.radius
    }
    // One height for every object on a head's line (a view's head, the Agenda's
    // and the Tasks' lines): the search, the drop-downs, the buttons and the icon
    // buttons (a report of 17 December 2026: "Unify heights for all objects").
    // A line of the window's font and 4 points of air above and below inside a
    // frame: 32 at the usual size, taller with a larger font.
    readonly property FontMetrics controlMetrics: FontMetrics {
        font.family: theme.windowFamily !== "" ? theme.windowFamily : Application.font.family
    }
    readonly property int controlHeight: Math.max(32, Math.ceil(theme.controlMetrics.height) + 14)
    // Inside such a control: 4 above and below, 10 before words (DropDown.qml's), 8
    // around an icon alone (a square), the icon 16.
    readonly property int controlPadding: 4
    readonly property int controlSide: 10
    readonly property int controlIcon: 16

    // On a row of a card or a form, the one height drawn of what is typed in, chosen or
    // pressed there (a field, a combo box, a number, a button): 32, or a line of its own
    // font and its air where the text is larger. `line` is the height of a line in its font,
    // `words` that of what it holds: several lines (WrapButton.qml) are as high as they are;
    // one is a line, whatever font a sign in it was borrowed from. The styles of Sioul's
    // controls ask this (qml/style/, PlainComboBox.qml); a page sets no height of its own.
    function rowHeight(line, words): real {
        return Math.max(32, Math.ceil(words > line * 1.5 ? words : line) + 2 * theme.controlPadding)
    }

    // Gives a head's controls that one height and padding (ViewHead.qml calls it
    // for what a page puts in its slots; a line of its own, as the Agenda's, for
    // its children). A field (a TextField) loses a touch screen's room around
    // its frame, so that its frame is the line's height; a button its padding
    // and its icon's size; a combo box its height. A DropDown already has it
    // (`headSized`), and anything else (a label, a holder) is left as it is.
    function fitHead(items) {
        if (!items)
            return
        for (let i = 0; i < items.length; i++) {
            const item = items[i]
            if (!item || item.headSized === true)
                continue
            if (item.placeholderText !== undefined && item.echoMode !== undefined) {
                item.topInset = 0
                item.bottomInset = 0
                item.implicitHeight = Qt.binding(() => theme.controlHeight)
            } else if (item.icon !== undefined && item.display !== undefined && item.checkable !== undefined) {
                const button = item
                button.topInset = 0
                button.bottomInset = 0
                button.implicitHeight = Qt.binding(() => theme.controlHeight)
                button.topPadding = theme.controlPadding
                button.bottomPadding = theme.controlPadding
                // AbstractButton.IconOnly is 0: an icon alone, square; words, 10 before and after.
                const bare = () => button.display === 0 || button.text === ""
                button.leftPadding = Qt.binding(() => bare() ? (theme.controlHeight - theme.controlIcon) / 2 : theme.controlSide)
                button.rightPadding = Qt.binding(() => bare() ? (theme.controlHeight - theme.controlIcon) / 2 : theme.controlSide)
                // An icon alone is as wide as high: the style's least width (100) is for words.
                button.implicitWidth = Qt.binding(() => bare() ? theme.controlHeight : Math.max(button.implicitBackgroundWidth + button.leftInset + button.rightInset, button.implicitContentWidth + button.leftPadding + button.rightPadding))
                button.icon.width = theme.controlIcon
                button.icon.height = theme.controlIcon
            } else if (item.displayText !== undefined && item.indicator !== undefined) {
                item.topInset = 0
                item.bottomInset = 0
                item.implicitHeight = Qt.binding(() => theme.controlHeight)
                item.topPadding = theme.controlPadding
                item.bottomPadding = theme.controlPadding
            }
        }
    }
    // A page's column of text and forms (PageColumn.qml): a legible width, centred.
    readonly property int readable: 720

    // The menu of what you type in or select (FieldMenu.qml: Cut, Copy, Paste,
    // Select all), which Sioul's fields make at the first right click or long
    // press (qml/style/), in the words the window gives (`fieldWords`).
    readonly property Component fieldMenuMaker: Qt.createComponent("FieldMenu.qml")
    property var fieldWords: ({ cut: "Cut", copy: "Copy", paste: "Paste", selectAll: "Select all" })
    readonly property bool fieldMenu: theme.fieldMenuMaker !== null && theme.fieldMenuMaker.status === Component.Ready

    // That menu for one field.
    function fieldMenuFor(field) {
        if (!theme.fieldMenu)
            return null
        return theme.fieldMenuMaker.createObject(field, { field: field, words: theme.fieldWords })
    }

    // A side panel's width (a page's settings, Health's): all of a phone's; on
    // a computer, two fifths of the window and a little more, from 520 to 760
    // pixels, the page beside it keeping 240 at least.
    function sideWidth(available) {
        return available < 720 ? available : Math.round(Math.min(Math.max(520, available * 0.42), 760, available - 240))
    }

    // The lists' rows, as Settings ▸ Display ▸ Rows of the lists sets them on this device
    // (`config::Rows`, main.qml gives them): the pictures "colour", "grey" or "hidden",
    // their opacity (0.6 to 1), the address's colour coding, the mail marks, the category's icon.
    property var rows: ({ pictures: "grey", opacity: 0.8, colour_coding: false, marks: true, category_icon: false })

    // The whole window's font, as Settings ▸ Display ▸ « Police » names it (`reading.face`): the
    // family of one of the two fonts Sioul carries, added before the window is told (lib.rs
    // `add_face`); "" for the system's. Every window of Sioul draws its text in it
    // (SioulWindow.qml), long text too unless `readingFamily` names another.
    property string windowFamily: ""
    // Long text (notes, mail, a task's notes): the family, size and spacing chosen in Settings ▸ Display (`reading.*`).
    property string readingFamily: ""
    property int readingSize: 16
    // Line height, as a multiple of the font's (1.5 reads more easily than Qt's 1.0).
    property real readingSpacing: 1.5
    // Long text as it is read in place (a message's body, a note's or a task's notes
    // shown, not edited): the reading spacing a quarter of a line tighter (1.25 for 1.5,
    // never under 1.15), and a paragraph's space below it half a line of its type
    // (docs/looks.md, "Long text").
    readonly property real bodySpacing: Math.max(1.15, theme.readingSpacing - 0.25)
    readonly property int paragraphGap: Math.round(theme.readingSize * 0.5)

    // Each kind of thing by its icon, wherever things are listed.
    readonly property var kindIcons: ({
            "task": "view-task",
            "event": "view-calendar-day",
            "mail": "mail-message",
            "draft": "document-edit",
            "note": "view-pim-notes",
            // The Contacts page's own: « contact-new » is a plain + at this size, and read as « add ».
            "contact": "user-properties",
            "person": "user-identity",
            "budget": "view-filter",
            "movement": "view-financial-account",
            "invoice": "view-financial-account-cash",
            "contract": "document-sign",
            "paper": "view-certificate",
            "letter": "mail-read",
            "site": "sioul-web",
            "project": "folder-documents",
            "web": "insert-link",
            "file": "document-new",
            "meal": "food",
            "nap": "chronometer",
            // Time spent (« Temps passé »): its own mark, never an event's (the real profile's review).
            "time": "chronometer-start",
            "night": "weather-clear-night",
            "date": "milestone",
            "day-off": "view-calendar",
            "agenda": "view-calendar",
            "other": "insert-link",
            // Drawn as an agenda or a link until 30 December 2026, for want of a line here.
            "supply": "sioul-supplies",
            "bookmark": "bookmark-new",
            "client": "address-book-new",
            "routine": "view-refresh",
            "call": "call-start",
            "text": "sioul-texts",
            "dose": "love",
            "prescription": "love"
        })

    // The guide's section about a card, by its kind (CardFrame.qml's « ? »); a kind without one, none.
    readonly property var cardPlaces: ({
            "task": "tasks#a-task-open",
            "event": "agenda#events",
            "mail": "mail#reading",
            "note": "notes#reading-and-writing",
            "call": "calls#call-card",
            "budget": "budgets#a-budget-open",
            "movement": "budgets#movements",
            "contract": "budgets#contracts-and-subscriptions",
            "invoice": "time#an-issued-invoice",
            "paper": "papers#papers",
            "letter": "papers#the-card",
            "site": "sites#a-site-open",
            "project": "projects#a-projects-page",
            "meal": "health#meals-rest-and-sleep",
            "nap": "health#meals-rest-and-sleep",
            "night": "health#meals-rest-and-sleep",
            "text": "texts#what-you-see",
            "dose": "agenda#a-dose-s-card",
            "contact": "contacts#a-contact",
            "person": "contacts#household",
            "client": "time#your-clients",
            "time": "time#where-time-comes-from",
            "supply": "supplies#a-supply",
            "bookmark": "bookmarks#the-page",
            "routine": "tasks#routines"
        })

    // The chain of ties' families (ChainBadge.qml), each told by its shape
    // first and its colour after, never by colour alone: Paul Tol's "muted"
    // scheme (teal, indigo, rose, olive, cyan, purple), darker on light
    // pages and lighter on dark ones, each at 4:1 or more against the page and the cards.
    readonly property var familyColours: dark ? ({ "time": "#6cc5b5", "messages": "#a59be6", "people": "#e08a9a", "money": "#c9c46e", "records": "#8fc6e6", "projects": "#d48bc5" })
                                               : ({ "time": "#2f7d70", "messages": "#4a3f99", "people": "#a8485a", "money": "#76762a", "records": "#3a7799", "projects": "#8e3a80" })

    // The projects in the Time page's bars: calm, and apart from each other.
    readonly property var chartColors: dark ? ["#93b5a2", "#d4a56c", "#8fa9c9", "#c99393", "#b3a1cf", "#a8b86c", "#7fb8b8"] : ["#4c6b5c", "#b07d3f", "#4f6d8f", "#9a5a5a", "#6f5f93", "#6e7d32", "#3f7f7f"]
    // The domains in the order Sioul writes them (areas.rs, `Area::name`): what a domain's mark
    // draws, one part each (AreaMark.qml).
    readonly property var areaIds: ["work", "admin", "household", "leisure"]
    // A domain's colour, the one place that says it: work, admin and leisure the chart's first three
    // colours; « Ménage » its fifth, the farthest in hue from the three (journeys-chores B2, M4: the
    // Week's band, WeekPlanning.qml); a word it does not know, work's, as the Week drew it.
    function areaColour(id: string): color {
        return id === "household" ? theme.chartColors[4] : theme.chartColors[Math.max(0, ["work", "admin", "leisure"].indexOf(id))]
    }

    // Each kind of task by its icon.
    readonly property var taskKindIcons: ({
            "call": "call-start",
            "write": "mail-message-new",
            "online": "internet-services",
            "out": "mark-location",
            "read": "view-readermode",
            "think": "games-hint",
            "make": "run-build"
        })

    // The bundled icons that are drawn in colours of their own at a button's
    // size (Breeze's applications, places, documents, weather, the shields and
    // the lock): a tint would make each a solid shape, a white disc or a black
    // square. Buttons draw these in their own colours, and tint only the
    // symbolic ones (qml/style/StyleButton.qml). Written by tools/bundle-icons.py
    // from the bundle itself: run it again rather than changing the list by hand.
    // own-colour icons: begin
    readonly property var ownColourIcons: ["application-pdf", "audio-x-generic", "dialog-password", "dialog-warning", "folder", "folder-cloud", "folder-documents", "folder-mail", "folder-open", "folder-trash", "image-x-generic", "inode-directory", "internet-mail", "internet-web-browser", "mail-mark-junk", "notification-disabled", "package-x-generic", "security-high", "security-low", "security-medium", "tag", "text-x-generic", "user-trash", "weather-clear-night", "x-office-document"]
    // own-colour icons: end

    // Whether an icon, by its name, keeps its own colours on a button.
    function ownColours(name: string): bool {
        return name !== "" && theme.ownColourIcons.indexOf(name) >= 0
    }

    // Rich text with its lines and paragraphs spaced as long text is read (`bodySpacing`,
    // `paragraphGap`): Qt's text documents take them from a style sheet. Qt gives a
    // paragraph and a list 12 pixels above and below of its own, and draws `<div><br></div>`
    // two lines high: a message's HTML comes here with its empty blocks taken out, and a
    // paragraph break that no paragraph carries said as `class="gap"` on the next block
    // (reading.rs, `spacing`), which takes a paragraph's space above it.
    function spaced(html) {
        const height = Math.round(theme.bodySpacing * 100)
        const gap = theme.paragraphGap
        return "<style>p, li, blockquote, pre, td, h1, h2, h3, h4, div { line-height: " + height + "%; }"
            + " p, ul, ol, dl, blockquote, pre { margin-top: 0px; margin-bottom: " + gap + "px; }"
            + " li { margin-top: 0px; margin-bottom: 0px; }"
            + " .gap { margin-top: " + gap + "px; }</style>" + html
    }

    // What a setting prints under its control (docs/manual.md): the one line it says of itself
    // as things stand or of what leaves the device (`Setting::line`), else its sentence when it is
    // a short one; "" when its sentence is the manual's to say.
    readonly property int hintLength: 90
    function settingHint(setting): string {
        const words = setting.kind === "note" ? setting.label : setting.help || ""
        return setting.line ? setting.line : words.length <= theme.hintLength && !(setting.kind === "note" && setting.help) ? words : ""
    }
    // What the « ? » of a group of settings says (ManualButton.qml's `notes`): each setting by its
    // name, then its sentence, those whose sentence does not show under them.
    function settingNotes(settings): var {
        const notes = []
        for (const one of settings) {
            if (!one || theme.settingHint(one) === (one.kind === "note" ? one.label : one.help || ""))
                continue
            const lines = one.kind === "note" ? (one.help || "").split("\n").filter(line => line !== "").map(line => "•  " + line) : []
            notes.push(one.kind === "note" ? { title: "", text: [one.label].concat(lines).join("\n") } : { title: one.label, text: one.help })
        }
        return notes
    }
    // A setting that draws nothing: a sentence to read, said by its group's « ? ».
    function settingSilent(setting): bool {
        return setting.kind === "note" && theme.settingHint(setting) === ""
    }

    // Fixed-width type: "monospace" names a font on Linux only; Windows and macOS have their own.
    readonly property string mono: Qt.platform.os === "windows" ? "Consolas" : (Qt.platform.os === "osx" || Qt.platform.os === "macos") ? "Menlo" : "monospace"

    // The Menu key, or Shift+F10, pressed on a row: taken, and the window told that its menu
    // opens by the row, not under a pointer left elsewhere (main.qml's `menuAt`; a bare window has none).
    function menuKey(event, row): bool {
        if (event.key !== Qt.Key_Menu && !(event.key === Qt.Key_F10 && (event.modifiers & Qt.ShiftModifier)))
            return false
        event.accepted = true
        const window = row.Window.window
        if (window && "menuAt" in window)
            window["menuAt"] = row.mapToItem(null, 24, row.height / 2)
        return true
    }

    // Words from a message, a site or a server, where Qt guesses HTML from a
    // "<" and has no textFormat to say otherwise (buttons, menu lines,
    // tooltips, dialog titles): a word joiner after each "<" keeps them plain.
    // Else a name holding <img src=…> loads an image from the network, or
    // crashes a button. A Label takes `textFormat: Text.PlainText` instead.
    function plain(text) {
        return text === undefined || text === null ? "" : String(text).replace(/</g, "<\u2060")
    }

    // Words put into rich text on purpose (a link): escaped, so that they stay words.
    function escaped(text) {
        return text === undefined || text === null ? "" : String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;")
    }

    // A file's path as a file:// address, each part escaped: "#", "?" or "%"
    // in a name stay in it; a Windows path ("C:\…") becomes file:///C:/…, a
    // network folder ("\\server\share") file://server/share, as the backend's
    // `file_url` writes them and its `local_path` reads them back.
    function fileUrl(path) {
        const joined = String(path).replace(/\\/g, "/").split("/").map(part => encodeURIComponent(part).replace(/%3A/gi, ":")).join("/")
        return joined.startsWith("//") ? "file:" + joined : "file://" + (joined.startsWith("/") ? "" : "/") + joined
    }

    // A folder chosen in a dialog (a file:// address) as a path: on Windows
    // "file:///C:/Users" is "C:/Users", not "/C:/Users", and
    // "file://server/share" a network folder, "//server/share". On Android,
    // the phone's own storage as its documents provider names it
    // ("content://com.android.externalstorage.documents/tree/primary%3ADocuments%2FSioul":
    // "primary" the phone, "home" its Documents, else a card's volume; "raw:"
    // a path as is). "" for a folder that is no folder of this device: a
    // cloud's own provider, which Sioul does not read.
    function localPath(url) {
        const text = String(url)
        const tree = /^content:\/\/[^\/]+\/tree\/([^\/?#]+)(?:\/document\/([^\/?#]+))?/.exec(text)
        if (tree !== null) {
            const id = decodeURIComponent(tree[2] || tree[1])
            if (id.startsWith("raw:"))
                return id.slice(4)
            const colon = id.indexOf(":")
            if (colon < 0 || !text.startsWith("content://com.android.externalstorage.documents/"))
                return ""
            const volume = id.slice(0, colon)
            const rest = id.slice(colon + 1)
            const root = volume === "primary" ? "/storage/emulated/0" : volume === "home" ? "/storage/emulated/0/Documents" : "/storage/" + volume
            return rest === "" ? root : root + "/" + rest
        }
        if (text.startsWith("content:"))
            return ""
        const path = /^file:\/\/[^\/]/.test(text) ? "//" + text.slice(7) : text.replace(/^file:\/\//, "")
        return decodeURIComponent(path).replace(/^\/([A-Za-z]:)/, "$1")
    }
}
