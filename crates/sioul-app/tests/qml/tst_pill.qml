// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A card's pill (Pill.qml; the event card's design, step 1): its looks (a
// frame and an arrow where it edits, none where it does not, faint while
// nothing is said), never the focus, its icon, and the name a screen reader
// hears. Fiction only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 400

    Theme {
        id: testTheme
    }

    Component {
        id: pillComponent

        Pill {
            theme: testTheme
        }
    }

    function find(item, name) {
        if (!item)
            return null
        if (item.objectName === name)
            return item
        for (let i = 0; i < item.children.length; ++i) {
            const found = find(item.children[i], name)
            if (found)
                return found
        }
        return null
    }

    TestCase {
        name: "pill"
        when: windowShown

        function test_an_editing_pill_is_framed_with_its_arrow() {
            const pill = createTemporaryObject(pillComponent, root, { word: "Admin" })
            compare(pill.background.border.width, 1, "framed")
            verify(pill.focusPolicy === Qt.NoFocus, "never the focus")
            compare(pill.Accessible.name, "Admin")
            verify(!find(pill.contentItem, "pillIcon").visible, "no icon unless given")
        }

        function test_a_read_only_pill_has_no_frame_nor_arrow() {
            const pill = createTemporaryObject(pillComponent, root, { word: "Kim's agenda", readOnly: true })
            compare(pill.background.border.width, 0, "no frame")
            compare(pill.background.color, Qt.rgba(0, 0, 0, 0), "nothing behind it")
            const arrow = pill.contentItem.children[pill.contentItem.children.length - 1]
            verify(!arrow.visible, "no arrow")
            verify(pill.focusPolicy === Qt.NoFocus)
        }

        function test_its_icon_and_its_faint_word() {
            const pill = createTemporaryObject(pillComponent, root, { word: "Category", faint: true, iconName: "tag" })
            verify(find(pill.contentItem, "pillIcon").visible, "its icon")
            compare(pill.contentItem.children[1].color, testTheme.muted, "faint while nothing is said")
            pill.chosen = true
            compare(pill.background.border.width, 2, "its editor open under it")
        }
    }
}
