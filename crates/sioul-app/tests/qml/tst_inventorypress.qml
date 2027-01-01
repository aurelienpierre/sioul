// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Stocks ▸ « Inventaire » under a finger (SuppliesTable.qml): the first long press on a cell
// nobody types in has its menu, Paste with it, as on one typed in already. Fiction only.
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

        property string status: ""
        signal thingWritten(string token, string answer)
        function text(key) { return key }
        function textCounted(key, n) { return n + " " + key }
        function textArgs(key, args) { return key + " " + args }
        function textWith(key, name, value) { return key + ": " + value }
        function changeRow(token, id, fields, count) {}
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

            property alias table: table
            property alias copied: copied

            function openCard(ref) {}

            TextField {
                id: copied

                y: 700
                text: "Hand cream"
            }
            SuppliesTable {
                id: table

                width: 400
                sioul: mock
                theme: shell.theme
                window: shell
                groups: [{ category: "Care", supplies: [{ id: "gloss", name: "Gloss", category: "Care", area: "admin", unit: "tube", buy: "", sell: "", low_at: "", bought_by: "", project: "", ean: "", sku: "", packaging: "", reference: "", buy_vat: "", link: "", note: "", fields: {}, stock_text: "4" }] }]
            }
        }
    }

    TestCase {
        name: "InventoryPress"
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

        function test_the_first_long_press_has_paste() {
            const window = createTemporaryObject(windowMade, root)
            waitForRendering(window.contentItem)
            tryVerify(() => window.theme.fieldMenu, 3000)
            window.copied.selectAll()
            window.copied.copy()
            let cell = null
            tryVerify(() => (cell = find(window.table, "inventoryCell-gloss-name")) !== null)
            tryVerify(() => cell.width > 0 && cell.canPaste, 2000, "words to paste")
            verify(!cell.activeFocus)
            const finger = touchEvent(cell)
            finger.press(0, cell, 30, cell.height / 2).commit()
            tryVerify(() => cell.T.ContextMenu.menu !== null && cell.T.ContextMenu.menu.visible, 3000, "its menu, at the first long press")
            const menu = cell.T.ContextMenu.menu
            finger.release(0, cell, 30, cell.height / 2).commit()
            wait(50)
            verify(menu.visible, "letting go chooses nothing and closes nothing")
            compare(cell.text, "Gloss")
            const paste = menu.itemAt(2)
            compare(paste.text, window.theme.fieldWords.paste)
            verify(paste.enabled)
            const tap = touchEvent(paste)
            tap.press(0, paste).commit()
            tap.release(0, paste).commit()
            tryVerify(() => cell.text.includes("Hand cream"), 1000, cell.text)
            tryVerify(() => !menu.visible)
            tryCompare(cell, "activeFocus", true, 1000, "then typed in")
        }
    }
}
