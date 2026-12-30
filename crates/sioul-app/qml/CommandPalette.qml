// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The palette (Ctrl+K; docs/qt-quick.md, "The palette"): a field over the
// page, and under it what the words typed find: what this page can do, what
// the window can do (Commands.qml, each with its key), what can be made new,
// the places, the settings by their names, then your own things by their
// words. ↑ and ↓ choose while you type, Enter does, Escape closes and the
// keyboard goes back where it was.
//
// It offers nothing that cannot be done now, never sends nor deletes, and is
// never the only way to anything. What it finds is read on this device and
// goes nowhere; it remembers the names of the last commands only
// (`palette-recent`), and the last things opened until Sioul ends.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafePopup {
    id: finder

    required property var sioul
    required property var theme
    // The window: `page`, `shownPage`, `pageTypes()`, `newThing(kind)`, `openThing(item)`.
    required property var host
    required property var commands
    // The places, in the column's order (PlaceOrder.qml).
    required property var order
    // Opens a setting in its page (SettingDoor.qml's `go(key, view)`).
    required property var door

    // How many lines a section shows at most.
    readonly property int mostSettings: 8
    readonly property int mostThings: 20
    readonly property int mostRecent: 5

    // What is typed; the lines found, and the one Enter does.
    readonly property alias typed: query.text
    property var lines: []
    readonly property alias current: list.currentIndex
    // Every setting by its names (`settings::index`), and the things the words find.
    property var settings: []
    property var things: []
    // The last things opened from here, the newest first, until Sioul ends.
    property var lastThings: []
    // What Enter chose, done once the palette is closed and the keyboard back in its place.
    property var chosen: null

    readonly property NewTypes newTypes: NewTypes {
        features: finder.sioul.features || ""
    }

    // Other words for a place, beside its name: "inbox" finds the Porch and Mail.
    readonly property var otherNames: ({
        "ui-porch": finder.sioul.text("palette-also-porch"),
        "ui-health": finder.sioul.text("palette-also-health"),
        "ui-projects": finder.sioul.text("palette-also-projects"),
        "ui-mail": finder.sioul.text("palette-also-mail"),
        "texts-page-title": finder.sioul.text("palette-also-texts"),
        "ui-agenda": finder.sioul.text("palette-also-agenda"),
        "ui-tasks": finder.sioul.text("palette-also-tasks"),
        "ui-contacts": finder.sioul.text("palette-also-contacts"),
        "ui-papers": finder.sioul.text("palette-also-papers"),
        "ui-sites": finder.sioul.text("palette-also-sites"),
        "ui-bookmarks": finder.sioul.text("palette-also-bookmarks"),
        "ui-letters": finder.sioul.text("palette-also-letters"),
        "ui-time": finder.sioul.text("palette-also-time"),
        "ui-budgets": finder.sioul.text("palette-also-budgets"),
        "ui-supplies": finder.sioul.text("palette-also-supplies"),
        "ui-parameters": finder.sioul.text("palette-also-parameters")
    })

    function show(words) {
        query.text = words || ""
        finder.things = []
        finder.chosen = null
        finder.readSettings(finder.sioul.ask("named-settings", ""))
        finder.look()
        finder.open()
        query.forceActiveFocus(Qt.ShortcutFocusReason)
    }

    function readSettings(answer) {
        if (answer !== "")
            finder.settings = JSON.parse(answer).map(s => Object.assign(s, { inLabel: finder.fold(s.label), inHelp: finder.fold(s.help + " " + s.group) }))
    }

    readonly property Connections heard: Connections {
        target: finder.sioul
        ignoreUnknownSignals: true

        function onAnswered(key, answer) {
            if (key.trim() !== "named-settings")
                return
            finder.readSettings(answer)
            if (finder.opened)
                finder.look()
        }
    }

    // Lower case, without accents, every sign a space: words compared by their letters.
    function fold(text) {
        return " " + String(text || "").toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/œ/g, "oe").replace(/æ/g, "ae").replace(/[\s\u00a0\u202f\-_'’"«»“”.,:;!?…()\[\]▸·\/&+]+/g, " ").trim() + " "
    }
    // The words typed, read by `look` (the field says it was edited before a binding on its text is made again).
    property var wanted: []
    // Whether every word typed starts a word of `folded`.
    function holds(folded) {
        return finder.wanted.every(w => folded.indexOf(" " + w) >= 0)
    }

    // ---- What can be done, as lines: { section, id, icon, text, detail, keys, also, run }.

    function pageLines() {
        const out = []
        const section = "page"
        for (const kind of finder.host.pageTypes())
            for (const line of finder.newOf(finder.newTypes.typeOf(kind), section))
                out.push(line)
        const go = finder.commands.go
        const row = go.tabsRow()
        if (row)
            for (const tab of row.model)
                if (tab.id !== row.current)
                    out.push({ section: section, id: "", icon: "go-next", text: String(tab.text), run: () => row.chosen(tab.id) })
        if (go.searchField())
            out.push({ section: section, id: "search", icon: "edit-find", text: finder.sioul.text("palette-search-page"), keys: finder.commands.keyOf("search"), run: () => go.search() })
        const page = finder.host.shownPage
        if (page && typeof page.openSettings === "function")
            out.push({ section: section, id: "page-settings", icon: "settings-configure", text: finder.sioul.text("ui-settings"), run: () => page.openSettings(true, "") })
        return out
    }

    // The lines that make a type new: one, or one for each of its ways.
    function newOf(type, section) {
        if (!type || finder.newTypes.offered.indexOf(type) < 0)
            return []
        const name = [finder.sioul.text("ui-new"), finder.sioul.text(type.words)].join(" ▸ ")
        return (type.ways || [type]).map(way => ({
            section: section,
            id: "new:" + way.kind,
            icon: way.icon,
            text: type.ways ? name + " ▸ " + finder.sioul.text(way.words) : name,
            run: () => finder.host.newThing(way.kind)
        }))
    }

    function newLines() {
        const here = finder.host.pageTypes()
        const out = []
        for (const type of finder.newTypes.offered)
            if (here.indexOf(type.kind) < 0)
                out.push(...finder.newOf(type, "new"))
        return out
    }

    function commandLines() {
        return finder.commands.all.filter(c => c.offered !== false && finder.commands.can(c.id)).map(c => ({
            section: "command",
            id: c.id,
            icon: c.icon,
            text: finder.sioul.text(c.words),
            keys: finder.commands.keyOf(c.id),
            run: () => finder.commands.run(c.id)
        }))
    }

    function placeLines() {
        const foot = [
            { page: 11, name: "ui-accounts", iconName: "user-identity" },
            { page: 19, name: "ui-rules", iconName: "run-build" },
            { page: 12, name: "ui-parameters", iconName: "settings-configure" }
        ]
        return finder.order.shown.concat(foot).map((place, i) => ({
            section: "place",
            id: "page:" + place.page,
            icon: place.iconName,
            text: finder.order.said(place.name, finder.sioul),
            also: finder.otherNames[place.name] || "",
            keys: finder.commands.keyOf(place.page === 12 ? "place-0" : i < 9 ? "place-" + (i + 1) : ""),
            here: place.page === finder.host.page,
            run: () => finder.host.page = place.page
        })).filter(line => !line.here)
    }

    // The settings whose name holds the words, then those whose sentence does, when few names do.
    function settingLines() {
        const named = finder.settings.filter(s => finder.holds(s.inLabel))
        const told = named.length >= 3 ? [] : finder.settings.filter(s => named.indexOf(s) < 0 && finder.holds(s.inLabel + s.inHelp))
        return named.concat(told).slice(0, finder.mostSettings).map(s => ({
            section: "setting",
            id: "setting:" + s.key,
            icon: "settings-configure",
            text: s.label,
            detail: [finder.settingPlace(s.view), s.group].filter(t => t !== "").join(" ▸ "),
            run: () => finder.door.go(s.key, s.view)
        }))
    }

    // The place whose ⚙ holds a setting, by its name in the core (`settings::index`).
    function settingPlace(view) {
        const pages = { "notes": 6, "sites": 3, "agenda": 4, "tasks": 1, "money": 9, "texts": 14, "porch": 0, "mail": 2, "contacts": 5, "letters": 15, "papers": 13, "supplies": 17, "clients": 20, "bookmarks": 18 }
        const place = finder.order.all.find(p => p.page === pages[view])
        return place ? finder.order.said(place.name, finder.sioul) : finder.sioul.text(view === "settings" ? "ui-parameters" : "ui-accounts")
    }

    function thingLine(thing, section) {
        return {
            section: section,
            id: "",
            icon: finder.theme.kindIcons[thing.kind] || "insert-link",
            text: thing.title,
            detail: [finder.sioul.text("link-kind-" + thing.kind), thing.detail, thing.when].filter(t => t).join("  ·  "),
            thing: thing,
            run: () => finder.host.openThing(thing)
        }
    }

    // The last commands, by their names in the code, kept on this device.
    function lastCommands() {
        return String(finder.sioul.viewText("palette-recent") || "").split(" ").filter(id => id !== "")
    }

    // ---- The lines for the words typed; with none, the last ones, then all there is to do.

    function look() {
        finder.wanted = finder.fold(query.text).trim().split(" ").filter(w => w !== "")
        const kept = finder.lines[list.currentIndex]
        const doable = finder.pageLines().concat(finder.commandLines(), finder.newLines(), finder.placeLines())
        let out = []
        if (finder.wanted.length === 0) {
            const last = finder.lastCommands().map(id => doable.find(line => line.id === id)).filter(line => line !== undefined)
            const recent = finder.lastThings.map(thing => finder.thingLine(thing, "recent")).concat(last.map(line => Object.assign({}, line, { section: "recent" }))).slice(0, finder.mostRecent)
            out = recent.concat(doable)
        } else {
            // Those whose words begin with what is typed first, in each section.
            const starts = line => finder.fold(line.text).startsWith(" " + finder.wanted.join(" "))
            const found = doable.filter(line => finder.holds(finder.fold(line.text) + finder.fold(line.also)))
            for (const section of ["page", "command", "new", "place"]) {
                const some = found.filter(line => line.section === section)
                out = out.concat(some.filter(line => starts(line)), some.filter(line => !starts(line)))
            }
            out = out.concat(finder.settingLines(), finder.things.map(thing => finder.thingLine(thing, "thing")))
        }
        finder.lines = out
        // The line chosen by the arrows stays under them when the things found come in; else the first.
        const at = kept && finder.moved ? out.findIndex(line => line.section === kept.section && line.text === kept.text) : -1
        list.currentIndex = out.length === 0 ? -1 : Math.max(0, at)
    }
    // An arrow chose a line since the words last changed.
    property bool moved: false

    function step(by) {
        if (finder.lines.length === 0)
            return
        finder.moved = true
        list.currentIndex = Math.max(0, Math.min(finder.lines.length - 1, list.currentIndex + by))
        finder.say()
    }

    // The keyboard stays in the field: a screen reader is told the line the arrows chose.
    function say() {
        const line = finder.lines[list.currentIndex]
        if (line && typeof query.Accessible.announce === "function")
            query.Accessible.announce([line.text, line.detail, line.keys].filter(t => t).join(", "))
    }

    function choose(line) {
        if (!line)
            return
        finder.chosen = line
        finder.close()
    }

    onClosed: {
        const line = finder.chosen
        finder.chosen = null
        if (!line)
            return
        if (line.thing)
            finder.lastThings = [line.thing].concat(finder.lastThings.filter(t => t.uri !== line.thing.uri)).slice(0, finder.mostRecent)
        else if (line.id !== "" && line.id.indexOf("setting:") !== 0)
            finder.sioul.setViewText("palette-recent", [line.id].concat(finder.lastCommands().filter(id => id !== line.id)).slice(0, finder.mostRecent).join(" "))
        line.run()
    }

    parent: Overlay.overlay
    modal: true
    dim: false
    padding: finder.theme.gap / 2
    x: Math.round(((parent ? parent.width : 640) - width) / 2)
    y: Math.round((parent ? parent.height : 600) * 0.08)
    width: Math.min(640, finder.roomWidth - 2 * finder.safeGap)
    height: Math.min(column.implicitHeight + 2 * padding, finder.roomHeight * 0.8)

    background: Rectangle {
        radius: 8
        color: finder.theme.surface
        border.color: finder.theme.edge
    }

    // Things are read a moment after the last letter, as "Link to…" reads them.
    Timer {
        id: reading

        interval: 200
        onTriggered: finder.readThings()
    }

    function readThings() {
        const words = query.text.trim()
        finder.things = words.length < 2 ? [] : JSON.parse(finder.sioul.searchThings(words, "", "") || "[]").slice(0, finder.mostThings)
        finder.look()
    }

    contentItem: ColumnLayout {
        id: column

        spacing: 6

        TextField {
            id: query

            objectName: "paletteField"
            Layout.fillWidth: true
            placeholderText: finder.sioul.text("palette-field")
            Accessible.name: finder.sioul.text("palette-field")
            onTextEdited: {
                finder.moved = false
                finder.things = []
                finder.look()
                reading.restart()
            }
            onAccepted: finder.choose(finder.lines[list.currentIndex])
            Keys.onDownPressed: finder.step(1)
            Keys.onUpPressed: finder.step(-1)
            Keys.onPressed: event => {
                if (event.key === Qt.Key_PageDown || event.key === Qt.Key_PageUp) {
                    finder.step(event.key === Qt.Key_PageDown ? 8 : -8)
                    event.accepted = true
                }
            }
        }

        ListView {
            id: list

            objectName: "paletteLines"
            Layout.fillWidth: true
            Layout.fillHeight: true
            // A stable height while you type: the field never moves, the list never jumps under the eyes.
            implicitHeight: 440
            clip: true
            model: finder.lines
            boundsBehavior: Flickable.StopAtBounds
            highlightMoveDuration: 0
            ScrollBar.vertical: ScrollBar {}
            Accessible.role: Accessible.List
            Accessible.name: finder.sioul.text("palette-found")

            delegate: Column {
                id: row

                required property var modelData
                required property int index
                readonly property bool heads: row.index === 0 || finder.lines[row.index - 1] === undefined || finder.lines[row.index - 1].section !== row.modelData.section

                width: list.width

                Label {
                    visible: row.heads
                    width: parent.width
                    topPadding: row.index === 0 ? 2 : 10
                    bottomPadding: 4
                    leftPadding: 8
                    text: finder.sectionName(row.modelData.section)
                    textFormat: Text.PlainText
                    font.pixelSize: 12
                    color: finder.theme.muted
                    Accessible.role: Accessible.Heading
                }
                ItemDelegate {
                    id: line

                    objectName: "paletteLine"
                    width: list.width - 10
                    height: finder.theme.touch ? 44 : 32
                    padding: 8
                    topPadding: 0
                    bottomPadding: 0
                    focusPolicy: Qt.NoFocus
                    highlighted: row.index === list.currentIndex
                    Accessible.role: Accessible.ListItem
                    Accessible.name: [row.modelData.text, row.modelData.detail, row.modelData.keys].filter(t => t).join(", ")
                    Accessible.selected: line.highlighted
                    onClicked: finder.choose(row.modelData)

                    background: Rectangle {
                        radius: 4
                        color: line.highlighted ? finder.theme.chosenTint : line.hovered ? finder.theme.hover : "transparent"
                    }
                    contentItem: RowLayout {
                        spacing: 8

                        Icon {
                            iconName: row.modelData.icon
                            size: 16
                        }
                        Label {
                            Layout.fillWidth: !detail.visible
                            Layout.maximumWidth: detail.visible ? line.width * 0.6 : -1
                            text: row.modelData.text
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: finder.theme.text
                        }
                        Label {
                            id: detail

                            visible: text !== ""
                            Layout.fillWidth: true
                            text: row.modelData.detail || ""
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            font.pixelSize: 12
                            color: finder.theme.muted
                        }
                        Label {
                            visible: text !== ""
                            text: row.modelData.keys || ""
                            textFormat: Text.PlainText
                            font.pixelSize: 12
                            color: finder.theme.muted
                        }
                    }
                }
            }
        }
        Label {
            visible: finder.lines.length === 0
            Layout.fillWidth: true
            Layout.leftMargin: 8
            text: finder.sioul.text("palette-nothing")
            wrapMode: Text.Wrap
            color: finder.theme.muted
        }
    }

    function sectionName(section) {
        switch (section) {
        case "recent":
            return finder.sioul.text("palette-recent")
        case "page":
            return finder.sioul.text("palette-page")
        case "command":
            return finder.sioul.text("palette-command")
        case "new":
            return finder.sioul.text("ui-new")
        case "place":
            return finder.sioul.text("ui-places")
        case "setting":
            return finder.sioul.text("palette-setting")
        }
        return finder.sioul.text("palette-thing")
    }
}
