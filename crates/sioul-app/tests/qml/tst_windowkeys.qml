// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The window's keys that go somewhere (WindowKeys.qml), on a stand-in for the
// window: Ctrl with a digit, by what it writes and by its place on the
// keyboard; the place above and below; the page's tabs; its search, and Down
// from it into the list; the regions, in the order they are read. Run by
// tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 900
    height: 500

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string features: ""
        property string undoLine: ""
        property string reading: "{}"

        function undo() {
            host.ask("undo")
        }
        function pauseNow() {
            host.ask("too much")
        }
        function syncNow() {
            host.ask("refresh")
        }
        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + " " + value
        }
        function textCounted(key, name, count) {
            return key + " " + count
        }
        function textArgs(key, args) {
            return key
        }
        function viewFlag(name) {
            return false
        }
    }

    QtObject {
        id: host

        property int page: 0
        property Item shownPage: page

        property var thingShown: null
        property var asked: []

        function backTaken() {
            return false
        }
        function ask(what) {
            host.asked = host.asked.concat([what])
        }
        function openPalette(words) {
            host.ask("palette")
        }
        function showNewMenu() {
            host.ask("new")
        }
        function togglePlaces(byKeys) {
            host.ask("names")
        }
        function toggleNow() {
            host.ask("now")
        }
        function toggleFullScreen() {
            host.ask("full")
        }
        function quitSioul() {
            host.ask("quit")
        }
        function openChain(uri) {
            host.ask("chain " + uri)
        }
    }

    PlaceOrder {
        id: order

        android: false
    }

    BackFrame {
        id: frame

        host: host
        keys: commands
        anchors.fill: parent

        Rectangle {
            id: places

            width: 60
            height: 400

            Column {
                Button {
                    id: placeOne

                    text: "1"
                }
                Button {
                    id: placeTwo

                    text: "2"
                }
            }
        }
        Item {
            id: page

            x: 60
            width: 540
            height: 400

            Column {
                width: parent.width

                Tabs {
                    id: hiddenTabs

                    visible: false
                    width: 300
                    theme: testTheme
                    model: [{ id: "x", text: "X" }, { id: "y", text: "Y" }]
                    current: "x"
                    onChosen: id => hiddenTabs.current = id
                }
                ViewHead {
                    id: head

                    width: parent.width
                    sioul: mock
                    theme: testTheme
                    tabs: Tabs {
                        id: tabs

                        theme: testTheme
                        name: "Views"
                        model: [{ id: "a", text: "A" }, { id: "b", text: "B" }, { id: "c", text: "C" }]
                        current: "a"
                        onChosen: id => tabs.current = id
                    }
                }
                Button {
                    id: rowOne

                    text: "Row one"
                }
                Button {
                    id: rowTwo

                    text: "Row two"
                }
            }
        }
        // A page with nothing to reach, no tab, no search.
        Item {
            id: bare

            visible: host.shownPage === bare
            width: 100
            height: 100
        }
        Rectangle {
            id: card

            x: 600
            width: 300
            height: 400
            visible: false

            TextField {
                id: cardField
            }
            TextArea {
                id: words

                y: 60
                text: "a note"
            }
        }
        Item {
            id: status

            y: 440
            width: 900
            height: 40

            Button {
                id: undo

                text: "Undo"
            }
        }
        WindowKeys {
            id: keys

            host: host
            order: order
            placesRegion: places
            cardRegion: card
            statusRegion: status
        }
        Commands {
            id: commands

            host: host
            sioul: mock
            go: keys
            android: false
        }
    }

    TestCase {
        name: "WindowKeys"
        when: windowShown

        function init() {
            host.page = 0
            host.asked = []
            host.thingShown = null
            mock.undoLine = ""
            mock.reading = "{}"
            host.shownPage = page
            tabs.current = "a"
            hiddenTabs.current = "x"
            head.searchText = ""
            card.visible = false
            keys.covered = false
            keys.lastIn = ({})
            frame.forceActiveFocus()
        }

        function test_ctrl_and_a_digit() {
            keyClick(Qt.Key_4, Qt.ControlModifier)
            compare(host.page, 2, "Mail, the fourth")
            keyClick(Qt.Key_9, Qt.ControlModifier)
            compare(host.page, 6, "Notes, the ninth")
            keyClick(Qt.Key_0, Qt.ControlModifier)
            compare(host.page, 12, "Settings")
        }

        // The digits' keys by their place: evdev's codes, 8 more on X11 and Wayland.
        function test_the_digits_by_their_place() {
            compare(keys.digitAt(10, "linux"), 1)
            compare(keys.digitAt(18, "linux"), 9)
            compare(keys.digitAt(19, "linux"), 0)
            compare(keys.digitAt(9, "linux"), -1, "Escape")
            compare(keys.digitAt(20, "linux"), -1, "the key after 0")
            compare(keys.digitAt(2, "windows"), 1)
            compare(keys.digitAt(11, "android"), 0)
            compare(keys.digitAt(10, "osx"), -1, "a Mac's codes are not known here")
            if (Qt.platform.os !== "linux")
                return
            // BÉPO's « on the 2's key.
            verify(commands.byPlace({ modifiers: Qt.ControlModifier, nativeScanCode: 11 }))
            compare(host.page, 10, "Health, the second")
            verify(commands.byPlace({ modifiers: Qt.ControlModifier, nativeScanCode: 19 }))
            compare(host.page, 12)
            verify(!commands.byPlace({ modifiers: Qt.ControlModifier | Qt.AltModifier, nativeScanCode: 11 }), "AltGr writes a character")
            verify(!commands.byPlace({ modifiers: Qt.NoModifier, nativeScanCode: 11 }))
            compare(host.page, 12)
        }

        function test_the_place_above_and_below() {
            keyClick(Qt.Key_PageDown, Qt.ControlModifier)
            compare(host.page, 10)
            keyClick(Qt.Key_PageUp, Qt.ControlModifier)
            keyClick(Qt.Key_PageUp, Qt.ControlModifier)
            compare(host.page, 0, "nothing above the first")
            host.page = 20
            keyClick(Qt.Key_PageDown, Qt.ControlModifier)
            compare(host.page, 11, "Accounts, after the last place")
            host.page = 12
            keyClick(Qt.Key_PageDown, Qt.ControlModifier)
            compare(host.page, 12, "nothing below Settings")
            host.page = 16
            keyClick(Qt.Key_PageDown, Qt.ControlModifier)
            compare(host.page, 0, "from a page that is no place, the first")
        }

        function test_the_pages_tabs() {
            keyClick(Qt.Key_Tab, Qt.ControlModifier)
            compare(tabs.current, "b")
            keyClick(Qt.Key_Backtab, Qt.ControlModifier | Qt.ShiftModifier)
            keyClick(Qt.Key_Backtab, Qt.ControlModifier | Qt.ShiftModifier)
            compare(tabs.current, "c", "around the end")
            compare(hiddenTabs.current, "x", "a row not shown is left alone")
            host.shownPage = bare
            keyClick(Qt.Key_Tab, Qt.ControlModifier)
            compare(tabs.current, "c", "a page without tabs")
        }

        function test_the_pages_search() {
            head.searchText = "words"
            keyClick(Qt.Key_F, Qt.ControlModifier)
            verify(head.searchField.activeFocus)
            compare(head.searchField.selectedText, "words")
            keyClick(Qt.Key_Down)
            verify(rowOne.activeFocus, "into the list, past the rest of the head")
            host.shownPage = bare
            keyClick(Qt.Key_F, Qt.ControlModifier)
            verify(rowOne.activeFocus, "a page without a search")
            compare(host.asked, ["palette"], "the palette searches everything")
        }

        // The window's own commands, each by its key; one that cannot be done now does nothing.
        function test_the_windows_commands() {
            keyClick(Qt.Key_K, Qt.ControlModifier)
            keyClick(Qt.Key_N, Qt.ControlModifier)
            keyClick(Qt.Key_F5)
            keyClick(Qt.Key_F8)
            keyClick(Qt.Key_Pause)
            keyClick(Qt.Key_F9)
            keyClick(Qt.Key_F11)
            compare(host.asked, ["palette", "new", "refresh", "now", "too much", "names", "full"])
            host.asked = []
            keyClick(Qt.Key_Z, Qt.ControlModifier)
            keyClick(Qt.Key_G, Qt.ControlModifier)
            compare(host.asked, [], "nothing to undo, nothing open")
            mock.undoLine = "Archived"
            host.thingShown = { uri: "sioul:task/a" }
            keyClick(Qt.Key_Z, Qt.ControlModifier)
            keyClick(Qt.Key_G, Qt.ControlModifier)
            compare(host.asked, ["undo", "chain sioul:task/a"])
        }

        // From a field being typed into too: its text is left as it was.
        function test_the_palette_from_a_field() {
            card.visible = true
            cardField.text = "some words"
            cardField.forceActiveFocus()
            cardField.cursorPosition = 4
            keyClick(Qt.Key_K, Qt.ControlModifier)
            compare(host.asked, ["palette"])
            compare(cardField.text, "some words")
            words.forceActiveFocus()
            words.cursorPosition = 0
            keyClick(Qt.Key_K, Qt.ControlModifier)
            compare(host.asked, ["palette", "palette"])
            compare(words.text, "a note")
        }

        // No key twice, and each command with words says its key.
        function test_the_commands_are_whole() {
            const seen = {}
            for (const command of commands.all) {
                verify(!seen[command.usual], command.usual)
                seen[command.usual] = true
                compare(commands.held[command.id], command.usual)
                verify(/^[a-z0-9-]+$/.test(command.id), "a name of the configuration: " + command.id)
                verify(command.fixed === true || command.words, command.id)
                verify(command.offered === false || command.icon, command.id)
            }
            compare(commands.keyOf("tab-before"), "Ctrl+key-shift+Tab")
            compare(commands.keyOf("no such"), "")
        }

        // A key given to a command leaves the one that had it, and comes back by itself.
        function test_keys_changed() {
            mock.reading = JSON.stringify({ keys: { "refresh": "Ctrl+J", "names": "F8", "too-much": "none", "gone": "F7" } })
            compare(commands.keyOf("names"), "F8")
            compare(commands.keyOf("now"), "")
            compare(commands.keyOf("too-much"), "")
            keyClick(Qt.Key_F5)
            keyClick(Qt.Key_F9)
            keyClick(Qt.Key_Pause)
            keyClick(Qt.Key_F7)
            compare(host.asked, [], "their former keys do nothing")
            keyClick(Qt.Key_J, Qt.ControlModifier)
            keyClick(Qt.Key_F8)
            compare(host.asked, ["refresh", "names"])
            mock.reading = "{}"
            keyClick(Qt.Key_F8)
            keyClick(Qt.Key_F5)
            compare(host.asked, ["refresh", "names", "now", "refresh"])
            mock.reading = "not JSON"
            compare(commands.keyOf("now"), "F8")
        }

        function test_the_regions() {
            card.visible = true
            keyClick(Qt.Key_F6)
            verify(placeOne.activeFocus, "the first region, from nothing")
            verify(placeOne.visualFocus, "with its ring")
            placeTwo.forceActiveFocus()
            keyClick(Qt.Key_F6)
            verify(keys.inside(root.Window.activeFocusItem, head), "the page's head")
            keyClick(Qt.Key_F6)
            verify(rowOne.activeFocus, "the page, its head apart")
            rowTwo.forceActiveFocus()
            keyClick(Qt.Key_F6)
            verify(cardField.activeFocus, "the card")
            keyClick(Qt.Key_F6, Qt.ShiftModifier)
            verify(rowTwo.activeFocus, "back where the keyboard was")
            keyClick(Qt.Key_F6)
            keyClick(Qt.Key_F6)
            verify(undo.activeFocus, "the status line")
            keyClick(Qt.Key_F6)
            verify(placeTwo.activeFocus, "around, where it was")
        }

        function test_a_region_with_nothing_is_passed_over() {
            host.shownPage = bare
            placeOne.forceActiveFocus()
            keyClick(Qt.Key_F6)
            verify(undo.activeFocus, "neither the bare page nor the card not shown")
            host.shownPage = page
            card.visible = true
            keys.covered = true
            placeOne.forceActiveFocus()
            keyClick(Qt.Key_F6)
            verify(cardField.activeFocus, "a phone's card covers the page")
        }
    }
}
