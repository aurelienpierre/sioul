// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The palette (CommandPalette.qml) on a stand-in for the window: what it
// offers with nothing typed, and by words: a place by another name, a setting
// by its name, a thing by its words; the arrows while typing; Enter does it
// once the palette is closed and the keyboard is back in its place; Escape
// does nothing. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 900
    height: 600

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        signal answered(string key, string answer)

        property string features: ""
        property string undoLine: ""
        property string kept: ""
        property string settings: JSON.stringify([
            { key: "theme", label: "Colours", help: "Light or dark.", group: "Display", view: "settings" },
            { key: "calmer_colours", label: "Calmer colours", help: "Sites less bright.", group: "", view: "sites" },
            { key: "mail.signature", label: "Signature", help: "Under your messages.", group: "Writing", view: "mail" }
        ])
        readonly property var words: ({
            "ui-porch": "Porch", "ui-mail": "Mail", "ui-letters": "Letters", "ui-tasks": "Tasks", "ui-sites": "Sites", "ui-parameters": "Settings", "ui-accounts": "Accounts",
            "palette-also-porch": "home inbox", "palette-also-mail": "inbox e-mail", "ui-new": "New", "new-task": "A task", "new-note": "A note",
            "ui-refresh-short": "Refresh everything", "ui-undo": "Undo", "ui-notes": "Notes", "texts-page-title": "Textes reçus"
        })

        function text(key) {
            return mock.words[key] || key
        }
        function textWith(key, name, value) {
            return key + " " + value
        }
        function viewFlag(name) {
            return false
        }
        function viewText(name) {
            return name === "palette-recent" ? mock.kept : ""
        }
        function setViewText(name, value) {
            if (name === "palette-recent")
                mock.kept = value
        }
        function ask(kind, json) {
            return kind === "named-settings" ? mock.settings : ""
        }
        function searchThings(words, kind, from) {
            return "garden fence".indexOf(words) >= 0 ? JSON.stringify([{ kind: "task", uri: "sioul:task/a", key: "a", title: "<b>Garden</b> fence", detail: "Home", when: "", linked: false }]) : "[]"
        }
        function undo() {
        }
        function syncNow() {
            host.done = host.done.concat(["refresh"])
        }
    }

    QtObject {
        id: host

        property int page: 1
        property Item shownPage: page
        property var thingShown: null
        property var done: []

        function pageTypes() {
            return ["task"]
        }
        function newThing(kind) {
            host.done = host.done.concat(["new " + kind])
        }
        function openThing(thing) {
            host.done = host.done.concat(["open " + thing.uri])
        }
        function openPalette(words) {
            palette.show(words)
        }
        function showNewMenu() {
        }
        function togglePlaces(byKeys) {
        }
    }
    QtObject {
        id: door

        function go(key, view) {
            host.done = host.done.concat(["setting " + key + " in " + view])
        }
    }

    PlaceOrder {
        id: order

        android: false
        features: mock.features
    }
    Item {
        id: page

        width: 500
        height: 400

        function openSettings(open, key) {
            host.done = host.done.concat(["page settings"])
        }

        Tabs {
            id: tabs

            width: 300
            theme: testTheme
            model: [{ id: "now", text: "Now" }, { id: "board", text: "Board" }]
            current: "now"
            onChosen: id => tabs.current = id
        }
        TextField {
            id: field

            y: 60
        }
    }
    WindowKeys {
        id: keys

        host: host
        order: order
    }
    Commands {
        id: commands

        host: host
        sioul: mock
        go: keys
        android: false
    }
    CommandPalette {
        id: palette

        sioul: mock
        theme: testTheme
        host: host
        commands: commands
        order: order
        door: door
    }

    TestCase {
        name: "Palette"
        when: windowShown

        function init() {
            host.page = 1
            host.done = []
            mock.kept = ""
            mock.features = ""
            tabs.current = "now"
            palette.lastThings = []
            field.forceActiveFocus()
        }
        function cleanup() {
            palette.close()
            tryCompare(palette, "visible", false)
        }

        function type(words) {
            for (const letter of words)
                keyClick(letter)
        }
        function texts(section) {
            return palette.lines.filter(line => line.section === section).map(line => line.text)
        }
        function open() {
            keyClick(Qt.Key_K, Qt.ControlModifier)
            tryCompare(palette, "opened", true)
        }

        function test_with_nothing_typed() {
            open()
            compare(texts("page"), ["New ▸ A task", "Board", "ui-settings"], "its own new, its other tab, its settings; no search here")
            verify(texts("command").indexOf("Refresh everything") >= 0)
            verify(texts("command").indexOf("Undo") < 0, "nothing to undo")
            verify(texts("place").indexOf("Porch") >= 0)
            verify(texts("place").indexOf("Tasks") < 0, "the place shown")
            compare(palette.lines.filter(line => line.text === "New ▸ A task").length, 1, "never twice")
            compare(texts("setting"), [])
            compare(palette.lines.find(line => line.text === "Mail").keys, "Ctrl+4")
            compare(palette.lines.find(line => line.text === "Settings").keys, "Ctrl+0")
        }

        function test_a_place_by_another_name() {
            open()
            type("inbox")
            compare(texts("place"), ["Porch", "Mail"])
            keyClick(Qt.Key_Down)
            compare(palette.current, 1)
            keyClick(Qt.Key_Down)
            compare(palette.current, 1, "nothing under the last")
            keyClick(Qt.Key_Return)
            tryCompare(host, "page", 2)
            compare(palette.opened, false)
            verify(field.activeFocus, "the keyboard back where it was")
            compare(field.text, "")
            compare(mock.kept, "page:2")
        }

        // Accents and capitals count for nothing; the words in any order.
        function test_words_without_accents() {
            open()
            type("recus TEXTES")
            compare(texts("place"), ["Textes reçus"])
            palette.show("")
            type("b")
            compare(texts("page"), ["Board"], "from the first letter")
        }

        function test_a_setting_by_its_name() {
            open()
            type("colours")
            compare(texts("setting"), ["Colours", "Calmer colours"])
            compare(palette.lines.map(line => line.detail), ["Settings ▸ Display", "Sites"])
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Return)
            tryCompare(host, "done", ["setting calmer_colours in sites"])
            compare(mock.kept, "", "a setting is not one of the last commands")
        }

        // By its sentence, when few names have the word.
        function test_a_setting_by_its_sentence() {
            open()
            type("bright")
            compare(texts("setting"), ["Calmer colours"])
        }

        function test_a_thing_by_its_words() {
            open()
            type("garden")
            tryVerify(() => texts("thing").length === 1)
            compare(texts("thing"), ["<b>Garden</b> fence"], "its words as they are")
            keyClick(Qt.Key_Return)
            tryCompare(host, "done", ["open sioul:task/a"])
            compare(mock.kept, "", "no thing's name is kept on disk")
            open()
            compare(texts("recent"), ["<b>Garden</b> fence"])
        }

        // The things found come under the line chosen, which stays chosen.
        function test_the_line_chosen_stays() {
            open()
            type("ga")
            tryVerify(() => texts("thing").length === 1)
            palette.show("")
            type("s")
            keyClick(Qt.Key_Down)
            const before = palette.lines[palette.current].text
            wait(300)
            compare(palette.lines[palette.current].text, before)
        }

        function test_the_last_commands_come_first() {
            open()
            type("refresh")
            keyClick(Qt.Key_Return)
            tryCompare(host, "done", ["refresh"])
            open()
            type("a task")
            keyClick(Qt.Key_Return)
            tryCompare(host, "done", ["refresh", "new task"])
            open()
            compare(texts("recent"), ["New ▸ A task", "Refresh everything"])
            compare(palette.current, 0)
        }

        function test_the_pages_tab() {
            open()
            type("board")
            keyClick(Qt.Key_Return)
            tryCompare(tabs, "current", "board")
        }

        function test_escape_does_nothing() {
            field.text = "a word"
            open()
            type("refresh")
            keyClick(Qt.Key_Escape)
            tryCompare(palette, "visible", false)
            compare(host.done, [])
            verify(field.activeFocus)
            compare(field.text, "a word")
        }

        function test_nothing_found() {
            open()
            type("zzz")
            compare(palette.lines.length, 0)
            compare(palette.current, -1)
            keyClick(Qt.Key_Return)
            compare(palette.opened, true)
        }

        // A feature that is off: neither its place nor its new thing (docs/features.md).
        function test_a_feature_that_is_off() {
            mock.features = JSON.stringify({ hidden: { places: ["ui-letters"], kinds: ["letter"] } })
            open()
            verify(texts("place").indexOf("Letters") < 0)
            verify(!palette.lines.some(line => line.id === "new:letter-write"))
        }

        function test_a_click() {
            open()
            type("refresh")
            const line = findChild(palette.contentItem, "paletteLine")
            mouseClick(line)
            tryCompare(host, "done", ["refresh"])
        }
    }
}
