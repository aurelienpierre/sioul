// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A field's menu under a finger (qml/style/, FieldMenu.qml): the first long press on a field nobody
// types in has it, a box waiting to be written (BoxesRead.qml), a line or a longer text; and it opens
// above a phone's keyboard, stood in for by the window's safe area. Fiction only.
// qml-test: styled. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Templates as T
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 800

    QtObject {
        id: mock

        signal thingWritten(string token, string answer)
        property var tokens: []
        function text(key) { return key }
        function textCounted(key, n) { return n + " " + key }
        function textWith(key, name, value) { return key + ": " + value }
        function supplyAct(token, act, json) { mock.tokens = mock.tokens.concat([token]) }
    }

    Component {
        id: windowMade

        SioulWindow {
            id: shell

            theme: Theme {
                touch: true
            }
            width: 412
            height: 800
            visible: true

            property alias boxes: boxes
            property alias line: line
            property alias longer: longer
            property alias low: low
            property alias lowText: lowText
            property alias fixed: fixed
            property alias number: number

            BoxesRead {
                id: boxes

                width: 400
                sioul: mock
                theme: shell.theme
            }
            TextField {
                id: line

                y: 520
                text: "Hand cream"
            }
            TextField {
                id: fixed

                x: 210
                y: 520
                readOnly: true
                text: "Read alone"
            }
            TextArea {
                id: longer

                y: 570
                width: 200
                height: 60
                text: "A note"
            }
            TextField {
                id: low

                y: 750
                text: "Low"
            }
            TextArea {
                id: lowText

                x: 210
                y: 750
                width: 90
                text: "Low"
            }
            SpinBox {
                id: number

                x: 300
                y: 740
                width: 110
                editable: true
            }
        }
    }

    TestCase {
        name: "FieldPress"
        when: windowShown

        function find(item, name) {
            if (!item)
                return null
            if (item.objectName === name)
                return item
            for (const kid of item.children || []) {
                const found = find(kid, name)
                if (found)
                    return found
            }
            return null
        }
        function opened() {
            const window = createTemporaryObject(windowMade, root)
            waitForRendering(window.contentItem)
            tryVerify(() => window.theme.fieldMenu, 3000)
            window.line.selectAll()
            window.line.copy()
            window.line.deselect()
            mock.thingWritten(mock.tokens[mock.tokens.length - 1], JSON.stringify({ kind: "supply", act: "boxes", id: "", problem: "", boxes: [{ id: "b1", code: "9520123456795", quantity: "1", supply: "", known: "", archived: false, usual_area: "", usual_place: "", usual_category: "", usual_keeps: "" }] }))
            return window
        }
        // Held for its menu, which is given; let go, it stays.
        function held(field) {
            verify(!field.activeFocus)
            const finger = touchEvent(field)
            finger.press(0, field, 30, field.height / 2).commit()
            tryVerify(() => field.T.ContextMenu.menu !== null && field.T.ContextMenu.menu.visible, 3000, "its menu, at the first long press")
            finger.release(0, field, 30, field.height / 2).commit()
            wait(50)
            verify(field.T.ContextMenu.menu.visible, "letting go closes nothing")
            return field.T.ContextMenu.menu
        }
        function paste(menu) {
            const line = menu.itemAt(2)
            tryCompare(line, "enabled", true)
            const tap = touchEvent(line)
            tap.press(0, line).commit()
            tap.release(0, line).commit()
            tryVerify(() => !menu.visible)
        }

        function test_a_box_waiting_takes_a_paste_at_the_first_long_press() {
            const window = opened()
            let cell = null
            tryVerify(() => (cell = find(window.boxes, "boxField-b1-batch")) !== null && cell.width > 0)
            paste(held(cell))
            tryVerify(() => cell.text.includes("Hand cream"), 1000, cell.text)
            tryCompare(cell, "activeFocus", true, 1000, "then typed in")
        }

        function test_a_long_text_too() {
            const window = opened()
            paste(held(window.longer))
            tryVerify(() => window.longer.text.includes("Hand cream"), 1000, window.longer.text)
        }

        // A tap, a finger that goes by, a field that only reads: no menu of its own.
        function test_no_menu_but_at_a_long_press() {
            const window = opened()
            const finger = touchEvent(window.low)
            finger.press(0, window.low, 30, 20).commit()
            finger.release(0, window.low, 30, 20).commit()
            finger.press(0, window.fixed, 30, 20).commit()
            wait(1200)
            finger.release(0, window.fixed, 30, 20).commit()
            finger.press(0, window.longer, 30, 20).commit()
            finger.move(0, window.longer, 30, -60).commit()
            wait(1200)
            finger.release(0, window.longer, 30, -60).commit()
            for (const field of [window.low, window.fixed, window.longer])
                verify(field.T.ContextMenu.menu === null || !field.T.ContextMenu.menu.visible)
        }

        // Low on the page: above the keyboard that is up, and as it comes while the menu is open.
        function test_the_menu_is_above_the_keyboard_data() {
            return [{ tag: "a line", of: "low" }, { tag: "a longer text", of: "lowText" }, { tag: "a number", of: "number" }]
        }
        function test_the_menu_is_above_the_keyboard(row) {
            const window = opened()
            const field = row.of === "number" ? window.number.contentItem : window[row.of]
            const ends = menu => menu.contentItem.mapToItem(null, 0, menu.contentItem.height).y
            for (const up of [350, 0]) {
                window.Overlay.overlay.parent.SafeArea.additionalMargins.bottom = up
                field.forceActiveFocus()
                field.T.ContextMenu.requested(Qt.point(20, 10))
                const menu = field.T.ContextMenu.menu
                verify(menu !== null)
                menu.popup(field, 20, 10)
                tryVerify(() => menu.opened)
                window.Overlay.overlay.parent.SafeArea.additionalMargins.bottom = 350
                tryVerify(() => ends(menu) <= window.height - 350, 1000, ends(menu) + " of " + (window.height - 350))
                verify(menu.contentItem.mapToItem(null, 0, 0).y >= 0)
                verify(menu.contentItem.height >= menu.itemAt(0).height * 4, "its four lines")
                menu.close()
                tryVerify(() => !menu.visible)
            }
        }
    }
}
