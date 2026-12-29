// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The manual in the window (docs/manual.md): the « ? » of a place opens the
// sheet at its section, its notes first; a link is followed there, « ‹ »
// goes back; the search gives sections; Escape, ✕ and the « ? » itself close
// it, and the focus goes back to the « ? »; F1 presses the nearest one. On a
// phone the sheet comes from the bottom; on a computer it stands at the
// right and the page under it stays in use.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

TestCase {
    id: test

    name: "manual"
    when: windowShown
    width: 400
    height: 400
    visible: true

    readonly property var sections: ({
            "tasks#list": { address: "tasks#list", title: "The list", page: "Tasks", html: '<p>What the list holds, and <a href="manual:tasks#drag">how a task moves</a>.</p>', links: [{ title: "Drag a task", address: "tasks#drag" }], web: "https://example.org/guide/tasks.html#list" },
            "tasks#drag": { address: "tasks#drag", title: "Drag a task", page: "Tasks", html: "<p>Take it by its handle.</p>", links: [], web: "https://example.org/guide/tasks.html#drag" }
        })

    QtObject {
        id: backend

        function text(id) {
            return ({ "manual-title": "Manual", "manual-contents": "Contents", "manual-search": "Search", "manual-none": "Nothing", "manual-site": "On the website", "ui-close": "Close", "ui-back": "Back" })[id] || id
        }
        function manualSection(address) {
            const found = test.sections[address]
            return found ? JSON.stringify(found) : ""
        }
        function manualFind(words) {
            const all = Object.values(test.sections).map(s => ({ address: s.address, title: s.title, page: s.page }))
            return JSON.stringify(all.filter(s => words === "" || s.title.toLowerCase().indexOf(words.toLowerCase()) >= 0))
        }
    }

    Theme {
        id: windowTheme

        dark: false
        compact: false
    }

    Component {
        id: windows

        SioulWindow {
            id: shown

            property alias list: listHelp
            property alias pane: paneHelp
            property alias field: typed
            property alias under: pressed
            property int presses: 0
            property alias bare: silent

            width: 1000
            height: 700
            visible: true
            theme: windowTheme

            Column {
                Row {
                    TextField {
                        id: typed
                    }
                    ManualButton {
                        id: listHelp

                        sioul: backend
                        theme: windowTheme
                        about: "The list"
                        place: "tasks#list"
                    }
                }
                Row {
                    ManualButton {
                        id: paneHelp

                        sioul: backend
                        theme: windowTheme
                        about: "Hours"
                        notes: [{ title: "Working hours", text: "On these days, work can reach you." }, { title: "Nothing", text: "" }]
                    }
                    ManualButton {
                        id: silent

                        sioul: backend
                        theme: windowTheme
                    }
                }
                Button {
                    id: pressed

                    text: "Under"
                    onClicked: shown.presses += 1
                }
            }
        }
    }

    function made(compact) {
        windowTheme.compact = compact
        const shown = windows.createObject(test, compact ? { width: 412, height: 891 } : {})
        shown.requestActivate()
        verify(waitForRendering(shown.contentItem))
        return shown
    }

    function test_a_mark_opens_its_section_and_closes_it() {
        const shown = made(false)
        compare(shown.manualSheet, null, "nothing made before it is asked")
        verify(!shown.bare.visible, "no mark where there is nothing to say")
        mouseClick(shown.list)
        const sheet = shown.manualSheet
        tryVerify(() => sheet.opened)
        compare(sheet.shown.title, "The list")
        compare(sheet.width, 400)
        compare(Math.round(sheet.x + sheet.width), 1000 - 8, "at the window's right edge")
        // The page stays in use beside it.
        mouseClick(shown.under)
        compare(shown.presses, 1)
        verify(sheet.opened)
        mouseClick(shown.list)
        tryVerify(() => !sheet.opened)
        shown.destroy()
    }

    function test_a_link_is_followed_and_back() {
        const shown = made(false)
        shown.list.open()
        const sheet = shown.manualSheet
        tryVerify(() => sheet.opened)
        const under = findChild(sheet.contentItem, "manualUnder")
        verify(waitForRendering(sheet.contentItem))
        mouseClick(under)
        compare(sheet.shown.title, "Drag a task")
        const back = findChild(sheet.contentItem, "manualBack")
        verify(back.visible)
        mouseClick(back)
        compare(sheet.shown.title, "The list")
        verify(!back.visible)
        shown.destroy()
    }

    function test_notes_are_said_by_their_names() {
        const shown = made(false)
        shown.pane.open()
        const sheet = shown.manualSheet
        tryVerify(() => sheet.opened)
        compare(findChild(sheet.contentItem, "manualTitle").text, "Hours")
        compare(sheet.notes.length, 1, "a note with nothing to say is left out")
        compare(sheet.shown, null)
        shown.destroy()
    }

    function test_the_search_gives_sections_and_escape_leaves_it_first() {
        const shown = made(false)
        shown.list.open()
        const sheet = shown.manualSheet
        tryVerify(() => sheet.opened)
        const search = findChild(sheet.contentItem, "manualSearch")
        mouseClick(search)
        tryVerify(() => sheet.rows !== null)
        compare(sheet.rows.length, 2, "empty, it gives the contents")
        keyClick("d")
        keyClick("r")
        compare(sheet.rows.length, 1)
        keyClick(Qt.Key_Escape)
        verify(sheet.opened)
        compare(sheet.rows, null)
        keyClick(Qt.Key_Escape)
        tryVerify(() => !sheet.opened)
        tryVerify(() => shown.list.activeFocus, 1000, "the focus goes back to its mark")
        shown.destroy()
    }

    function test_f1_presses_the_nearest_mark() {
        const shown = made(false)
        shown.field.forceActiveFocus()
        tryVerify(() => shown.field.activeFocus)
        keyClick(Qt.Key_F1)
        tryVerify(() => shown.manualSheet !== null && shown.manualSheet.opened)
        compare(shown.manualSheet.asker, shown.list)
        shown.destroy()
    }

    function test_on_a_phone_the_sheet_comes_from_the_bottom() {
        const shown = made(true)
        shown.list.open()
        const sheet = shown.manualSheet
        tryVerify(() => sheet.opened)
        compare(sheet.width, 412)
        compare(Math.round(sheet.y + sheet.height), 891)
        verify(sheet.height <= 891 * 0.85 + 1)
        verify(sheet.height < 500, "as tall as what it says: " + sheet.height)
        verify(sheet.modal)
        // A press outside closes it.
        mouseClick(shown.contentItem, 200, 100)
        tryVerify(() => !sheet.opened)
        shown.destroy()
    }
}
