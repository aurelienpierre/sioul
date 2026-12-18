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
            compare(find(pill.contentItem, "pillWord").color, testTheme.muted, "faint while nothing is said")
            pill.chosen = true
            compare(pill.background.border.width, 2, "its editor open under it")
        }

        // A category with a colour of its own tints its frame, icon and word; faint, it does not.
        function test_a_tint_colours_its_frame_icon_and_word() {
            const pill = createTemporaryObject(pillComponent, root, { word: "Choir", iconName: "tag", tint: "#d1335f" })
            compare(pill.background.border.color, Qt.color("#d1335f"), "its frame")
            compare(find(pill.contentItem, "pillWord").color, Qt.color("#d1335f"), "its word")
            compare(find(pill.contentItem, "pillIcon").color, Qt.color("#d1335f"), "its icon")
            pill.faint = true
            compare(find(pill.contentItem, "pillWord").color, testTheme.muted, "faint: muted")
        }

        // A list's or an agenda's colour dot stands in the icon's place.
        function test_a_dot_in_the_icons_place() {
            const pill = createTemporaryObject(pillComponent, root, { word: "Home", dot: "#00805d" })
            verify(find(pill.contentItem, "pillDot").visible, "its dot")
            verify(!find(pill.contentItem, "pillIcon").visible)
            pill.iconName = "view-calendar-tasks"
            verify(!find(pill.contentItem, "pillDot").visible, "an icon wins")
            pill.iconName = ""
            pill.tagIcon = "tag"
            verify(find(pill.contentItem, "pillIcon").visible, "a tag's own icon")
            verify(!find(pill.contentItem, "pillDot").visible)
        }

        // A read-only pill opens nothing of its own and never takes the focus.
        function test_a_read_only_pill_takes_no_focus() {
            const pill = createTemporaryObject(pillComponent, root, { word: "Kim", readOnly: true })
            pill.forceActiveFocus()
            verify(pill.focusPolicy === Qt.NoFocus)
            compare(pill.Accessible.name, "Kim", "the name a screen reader hears")
        }
    }
}
