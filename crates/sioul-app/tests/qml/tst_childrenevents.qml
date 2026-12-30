// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Agenda ⚙ ▸ Children's events (ChildrenEvents.qml), on a stand-in for Sioul:
// shown once an agenda is a child's and read again when one becomes it; where
// your stand-in of each kind goes, chosen and written at once. Made-up kinds.
// Run by tools/qml-test.sh.

import QtQuick
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 700

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        signal agendasChanged

        property bool any: false
        property var calls: []

        function text(key) { return key }
        function agendasSetup() {
            return JSON.stringify({ agendas: [], children: { any: mock.any, follow_ups: true, yours: [{ id: "cloud/mine", name: "Mine" }], kinds: [{ id: "school", label: "School", stand_in: "", months: 0, usual_months: 0 }] } })
        }
        function setStandInAgenda(kind, place) { mock.calls = mock.calls.concat([[kind, place]]); return "" }
    }

    Component {
        id: blockComponent

        ChildrenEvents {
            width: root.width
            sioul: mock
            theme: testTheme
        }
    }

    function named(item, name, out) {
        out = out || []
        for (let i = 0; i < item.children.length; i++) {
            if (item.children[i].objectName === name)
                out.push(item.children[i])
            root.named(item.children[i], name, out)
        }
        return out
    }

    TestCase {
        name: "ChildrenEvents"
        when: windowShown

        function test_shown_once_an_agenda_is_a_child_s() {
            const block = createTemporaryObject(blockComponent, root)
            verify(!block.visible, "no child's agenda: nothing")
            mock.any = true
            mock.agendasChanged()
            tryCompare(block, "visible", true)
            const stand = root.named(block, "childrenStandIn")[0]
            verify(stand.visible)
            stand.activated(1)
            compare(mock.calls, [["school", "cloud/mine"]])
        }
    }
}
