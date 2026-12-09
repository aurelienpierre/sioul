// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Agenda ⚙ ▸ Copies of removed agendas (RemovedCopies.qml, 9 December 2026)
// on a stand-in for Sioul, at a computer's and a phone's width: hidden with
// no copy; each copy said with what it held; put back only into a place that
// takes every kind it holds; removed for good on the second press alone,
// Keep putting the question away; nothing passes the edge. Made-up copies.
// Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1344
    height: 900

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        signal agendasChanged

        property var calls: []
        property var view: ({ copies: [], into: [] })

        function text(key) { return key }
        function removedCopies() { return JSON.stringify(mock.view) }
        function putBackCopy(file, into) { mock.calls = mock.calls.concat([["put", file, into]]); return "" }
        function saveRemovedCopy(file, url) { mock.calls = mock.calls.concat([["save", file, url]]); return "" }
        function forgetRemovedCopy(file) { mock.calls = mock.calls.concat([["forget", file]]); return "" }
    }

    readonly property var full: ({
        copies: [
            { file: "cloud-family.ics", name: "Family", when: "9 December 2026", line: "30 events, 4 tasks", events: 30, tasks: 4 },
            { file: "local-chores.ics", name: "Chores", when: "8 December 2026", line: "12 tasks", events: 0, tasks: 12 }
        ],
        into: [
            { id: "cloud/home", label: "Home", events: true, tasks: true },
            { id: "cloud/errands", label: "Errands", events: false, tasks: true },
            { id: "cloud/club", label: "Club", events: true, tasks: false }
        ]
    })

    Component {
        id: copiesComponent

        RemovedCopies {
            width: root.width
            sioul: mock
            theme: testTheme
        }
    }

    function all(item, test, out) {
        out = out || []
        for (let i = 0; i < item.children.length; i++) {
            const child = item.children[i]
            if (test(child))
                out.push(child)
            root.all(child, test, out)
        }
        return out
    }

    function named(item, name) {
        return root.all(item, c => c.objectName === name)
    }

    TestCase {
        id: test

        name: "RemovedCopies"
        when: windowShown

        function init() {
            mock.calls = []
            mock.view = root.full
        }

        function make(width) {
            root.width = width
            const copies = test.createTemporaryObject(copiesComponent, root)
            test.waitForRendering(copies)
            return copies
        }

        function test_none_hidden() {
            mock.view = { copies: [], into: [] }
            verify(!make(1344).visible)
        }

        function test_put_back_and_removed_data() {
            return [{ tag: "computer", width: 1344 }, { tag: "phone", width: 412 }]
        }

        function test_put_back_and_removed(data) {
            const copies = make(data.width)
            verify(copies.visible)
            const lines = root.named(copies, "removedCopy")
            compare(lines.length, 2)
            compare(root.named(lines[0], "removedCopyLine")[0].text, "30 events, 4 tasks · 9 December 2026")
            compare(root.named(lines[0], "removedCopyInto")[0].count, 1, "events and tasks: only a place that takes both")
            compare(root.named(lines[1], "removedCopyInto")[0].count, 2, "tasks alone: any place that takes tasks")
            root.named(lines[1], "removedCopyInto")[0].currentIndex = 1
            test.waitForRendering(copies)
            mouseClick(root.named(lines[1], "removedCopyPutBack")[0])
            compare(JSON.stringify(mock.calls), JSON.stringify([["put", "local-chores.ics", "cloud/errands"]]))

            // Read again after it: the lines drawn afresh.
            test.waitForRendering(copies)
            const family = root.named(copies, "removedCopy")[0]
            const forget = root.named(family, "removedCopyForget")[0]
            mouseClick(forget)
            verify(!forget.visible)
            compare(mock.calls.length, 1, "asked first, nothing removed")
            test.waitForRendering(copies)
            mouseClick(root.all(family, c => c.visible && c.text === "agenda-keep")[0])
            verify(forget.visible, "kept")
            test.waitForRendering(copies)
            wait(Qt.styleHints.mouseDoubleClickInterval + 50)
            mouseClick(forget)
            test.waitForRendering(copies)
            const sure = root.named(family, "removedCopyForgetConfirm")[0]
            mouseClick(sure)
            compare(JSON.stringify(mock.calls[1]), JSON.stringify(["forget", "cloud-family.ics"]))

            const wide = root.all(copies, c => c.visible && c.width > 0 && c.mapToItem(copies, 0, 0).x + c.width > copies.width + 1)
            compare(wide.length, 0, "nothing past the page's edge")
        }
    }
}
