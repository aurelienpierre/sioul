// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The first seconds of a start (io-threads/audit.md #1): before the first
// reading lands, the window's thread reads nothing of the stores
// (`work::loaded`), so "Link to…" opened then finds nothing; it looks again by
// itself once the reading is in place (`tiesRead`, said with each plan), never
// leaving an empty list that reads as "nothing there". Made up: a stand-in
// whose search answers nothing until its reading lands.
// Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 800
    height: 700

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        // Whether the first reading landed.
        property bool read: false
        property int searched: 0

        signal tiesRead()

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + ":" + value
        }
        function thingKinds() {
            return JSON.stringify(["task", "note"])
        }
        function searchThings(query, kind, from) {
            mock.searched += 1
            return JSON.stringify(mock.read ? [{ uri: "sioul:task/rentreceipt", kind: "task", title: "Send the rent receipt", detail: "", when: "", key: "", linked: false }] : [])
        }
    }

    LinkPicker {
        id: picker

        sioul: mock
        theme: testTheme
    }

    TestCase {
        name: "FirstReading"
        when: windowShown

        function test_link_to_looks_again_once_the_first_reading_lands() {
            mock.read = false
            picker.show({ uri: "sioul:note/receipts.md", kind: "note" }, "")
            tryVerify(() => picker.opened)
            compare(picker.found.length, 0, "nothing read yet: nothing found")
            const before = mock.searched
            mock.read = true
            mock.tiesRead()
            verify(mock.searched > before, "looked again by itself")
            compare(picker.found.length, 1, "filled once the reading landed")
            compare(picker.found[0].title, "Send the rent receipt")
            picker.close()
            tryVerify(() => !picker.opened)
            // Closed, it asks nothing.
            const closed = mock.searched
            mock.tiesRead()
            compare(mock.searched, closed, "a closed picker looks for nothing")
        }
    }
}
