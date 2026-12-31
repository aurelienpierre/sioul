// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ Keys (KeysTab.qml) with the window's commands (Commands.qml):
// a key changed by pressing another, one refused, one another command has
// given only once accepted, one taken away, one given back; Escape changes
// nothing, and while a key is waited for the window does nothing with it.
// Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 900
    height: 1400

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property var keys: ({})
        readonly property string reading: JSON.stringify({ keys: mock.keys })
        property string undoLine: "x"
        property int refreshed: 0

        function undo() {
        }
        function pauseNow() {
        }
        function syncNow() {
            mock.refreshed += 1
        }
        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + " " + value
        }
        function textArgs(key, args) {
            const a = JSON.parse(args)
            return key + " " + a.key + " " + a.command
        }
    }

    QtObject {
        id: host

        property var thingShown: null
        property int palettes: 0

        function openPalette(words) {
            host.palettes += 1
        }
    }

    Commands {
        id: commands

        host: host
        sioul: mock
        go: null
        android: false
    }

    KeysTab {
        id: tab

        width: root.width
        sioul: mock
        theme: testTheme
        commands: commands
        // As the settings do: "" is the usual key, not written.
        onWanted: (key, value) => {
            written.push([key, value])
            const keys = Object.assign({}, mock.keys)
            if (value === "")
                delete keys[key.slice(5)]
            else
                keys[key.slice(5)] = value
            mock.keys = keys
        }

        property var written: []
    }

    TestCase {
        name: "KeysTab"
        when: windowShown

        function part(id, name) {
            const row = findChild(tab, "keysRow:" + id)
            verify(row, id)
            const found = findChild(row, name)
            verify(found, name)
            return found
        }
        function press(id) {
            const button = part(id, "keysChange")
            button.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Space)
            compare(tab.waiting, id)
            return button
        }

        function init() {
            tab.rest()
            tab.written = []
            mock.keys = {}
            mock.refreshed = 0
            host.palettes = 0
        }

        function test_a_key_changed_by_pressing_it() {
            const button = press("refresh")
            compare(button.text, "keys-press")
            keyClick(Qt.Key_J, Qt.ControlModifier | Qt.ShiftModifier)
            compare(tab.written, [["keys.refresh", "Ctrl+Shift+J"]])
            compare(tab.waiting, "")
            compare(part("refresh", "keysKey").text, "Ctrl+key-shift+J")
            verify(button.activeFocus)
            keyClick(Qt.Key_F5)
            compare(mock.refreshed, 0)
            keyClick(Qt.Key_J, Qt.ControlModifier | Qt.ShiftModifier)
            compare(mock.refreshed, 1)
        }

        // The window's own keys rest while one is waited for; its own key again changes nothing written.
        function test_a_key_read_is_not_done() {
            press("refresh")
            keyClick(Qt.Key_F5)
            compare(mock.refreshed, 0)
            compare(tab.written, [["keys.refresh", ""]])
        }

        function test_escape_and_leaving_change_nothing() {
            press("refresh")
            keyClick(Qt.Key_Escape)
            compare(tab.waiting, "")
            press("refresh")
            part("names", "keysChange").forceActiveFocus()
            compare(tab.waiting, "", "the keyboard went elsewhere")
            compare(tab.written, [])
        }

        function test_a_key_refused() {
            press("refresh")
            keyClick(Qt.Key_J)
            compare(part("refresh", "keysSaid").text, "keys-refused-form", "a letter alone writes")
            compare(tab.waiting, "refresh", "another can be pressed")
            keyClick(Qt.Key_C, Qt.ControlModifier)
            compare(part("refresh", "keysSaid").text, "keys-refused-kept")
            keyClick(Qt.Key_3, Qt.ControlModifier)
            compare(part("refresh", "keysSaid").text, "keys-refused-kept", "a place's")
            compare(tab.written, [])
            keyClick(Qt.Key_F7)
            compare(tab.written, [["keys.refresh", "F7"]])
        }

        // One that has it by a change of its own gives it up for good; a usual key asked back
        // from such a one is asked first.
        function test_a_key_another_command_was_given() {
            mock.keys = { "refresh": "F7" }
            const other = tab.rows.filter(c => c.id !== "refresh" && c.usual !== "")
            const last = other[other.length - 1]
            press(last.id)
            keyClick(Qt.Key_F7)
            keyClick(Qt.Key_Space)
            compare(tab.written, [["keys.refresh", "none"], ["keys." + last.id, "F7"]])
            compare(commands.holder("F7"), last.id)
            const usual = commands.find("refresh").usual
            tab.written = []
            mock.keys = { "refresh": "none", [last.id]: usual }
            const back = part("refresh", "keysUsual")
            back.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Space)
            compare(tab.written, [], "asked first")
            keyClick(Qt.Key_Space)
            compare(tab.written, [["keys." + last.id, "none"], ["keys.refresh", ""]])
            compare(commands.holder(usual), "refresh")
        }

        function test_a_key_another_command_has() {
            const button = press("refresh")
            keyClick(Qt.Key_K, Qt.ControlModifier)
            compare(host.palettes, 0)
            compare(tab.written, [], "asked first")
            compare(part("refresh", "keysSaid").text, "keys-had Ctrl+K command-palette")
            verify(part("refresh", "keysGive").activeFocus)
            keyClick(Qt.Key_Escape)
            compare(tab.waiting, "")
            compare(tab.written, [])
            verify(button.activeFocus)
            press("refresh")
            keyClick(Qt.Key_K, Qt.ControlModifier)
            keyClick(Qt.Key_Space)
            compare(tab.written, [["keys.refresh", "Ctrl+K"]])
            verify(button.activeFocus)
            compare(part("palette", "keysKey").text, "keys-none")
            verify(!part("palette", "keysNone").visible)
            keyClick(Qt.Key_K, Qt.ControlModifier)
            compare(mock.refreshed, 1)
            compare(host.palettes, 0)
        }

        function test_taken_away_and_given_back() {
            verify(!part("quit", "keysUsual").visible)
            const none = part("quit", "keysNone")
            // Its row's places are given at the next polish: until then a click there meets nothing.
            if (isPolishScheduled(none.parent))
                verify(waitForItemPolished(none.parent))
            mouseClick(none)
            compare(tab.written, [["keys.quit", "none"]])
            compare(part("quit", "keysKey").text, "keys-none")
            const back = part("quit", "keysUsual")
            compare(back.text, "keys-usual Ctrl+Q")
            tryVerify(() => back.visible)
            verify(waitForItemPolished(back.parent))
            mouseClick(back)
            compare(tab.written[1], ["keys.quit", ""])
            compare(part("quit", "keysKey").text, "Ctrl+Q")
        }

        function test_the_places_digits_are_not_listed() {
            compare(findChild(tab, "keysRow:place-1"), null)
            verify(findChild(tab, "keysRow:place-above"))
        }
    }
}
