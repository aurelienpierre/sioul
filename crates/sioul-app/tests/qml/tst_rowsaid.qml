// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What a screen reader hears as Up and Down move through rows, with an
// assistive tool listening (qml-test: accessibility; tools/qml-test.sh starts
// it so): a Porch section's header (PorchSection.qml) and its notices
// (NoticeRow.qml), then appointments (ItemRow.qml), each a list item named in
// words, the focus on the row itself and never on one of its buttons, the
// header saying whether it is folded. The AT-SPI recheck of 11 December 2026
// found Down stopping on a Porch row's first button and the Agenda's list
// losing the focus. Fiction only.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtTest
import "../../qml"

Item {
    id: root

    width: 900
    height: 700

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property var flags: ({})

        function text(key) {
            return ({ "notice-dismiss": "Dismiss", "notice-read": "Mark read", "ui-more": "More", "ui-section-folded": "folded", "ui-section-unfolded": "unfolded", "ui-section-help": "What this section holds" })[key] || key
        }
        function viewFlag(name) {
            return mock.flags[name] === true
        }
        function setViewFlag(name, value) {
            const next = Object.assign({}, mock.flags)
            next[name] = value
            mock.flags = next
        }
    }

    // A probe of the assistive tool: Qt writes a button's own state over what QML said of it
    // once a tool listens. Not checkable, said checkable: told so only while no tool listens.
    AbstractButton {
        id: probe

        x: 800
        text: "probe"
        Accessible.checkable: true
    }

    ScrollView {
        id: porch

        width: 420
        height: 300

        ColumnLayout {
            width: 400
            spacing: 0

            PorchSection {
                id: section

                sioul: mock
                theme: testTheme
                key: "people"
                title: "From people you know"
                help: "Anyone in your address books comes here."
                count: 3

                Repeater {
                    model: ["Ana", "Iris", "Tom"]

                    delegate: NoticeRow {
                        required property string modelData

                        objectName: "notice:" + modelData
                        sioul: mock
                        theme: testTheme
                        notice: ({ id: "mail:" + modelData, kind: "mail", who: modelData, what: "About the plan", when: "Wed 4 Nov 09:10", readable: true, state: { mark: "new", at: 0, device: "" } })
                        mainText: "Open"
                    }
                }
            }
        }
    }

    ListView {
        id: days

        y: 320
        width: 420
        height: 300
        spacing: 8
        model: ["Today", "Tomorrow"]

        delegate: ColumnLayout {
            id: day

            required property string modelData

            width: 400
            spacing: 2

            Label {
                text: day.modelData
            }
            Repeater {
                model: ["Choir", "Dentist"]

                delegate: ItemRow {
                    required property string modelData

                    objectName: "event:" + day.modelData + ":" + modelData
                    Layout.fillWidth: true
                    theme: testTheme
                    when: "10:00 – 11:00"
                    title: modelData + " " + day.modelData
                }
            }
        }
    }

    TestCase {
        name: "RowSaid"
        when: windowShown

        function find(item, name) {
            if (!item)
                return null
            if (item.objectName === name)
                return item
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i) {
                const found = find(kids[i], name)
                if (found)
                    return found
            }
            if (item.contentItem && item.contentItem !== item)
                return find(item.contentItem, name)
            return null
        }

        // The item with the keyboard's focus after `key`.
        function after(key) {
            keyClick(key)
            return root.Window.activeFocusItem
        }

        function test_the_porch_s_rows_are_said_as_the_focus_moves() {
            // Run with an assistive tool listening (tools/qml-test.sh), or this test proves nothing.
            verify(!probe.Accessible.checkable, "an assistive tool listens: Qt said the probe as it is")
            const ana = find(porch, "notice:Ana")
            ana.forceActiveFocus(Qt.TabFocusReason)
            tryVerify(() => ana.activeFocus, 2000, "the first notice has the focus")
            compare(ana.Accessible.role, Accessible.ListItem, "a row is said as a list item")
            let now = after(Qt.Key_Down)
            compare(now.objectName, "notice:Iris", "Down: the next notice, not the first one's buttons")
            compare(now.Accessible.role, Accessible.ListItem)
            compare(now.Accessible.name, "Iris, About the plan, Wed 4 Nov 09:10")
            now = after(Qt.Key_Up)
            compare(now, ana)
            now = after(Qt.Key_Up)
            compare(now.objectName, "sectionHeader", "Up: the section's header")
            compare(now.Accessible.role, Accessible.ListItem)
            compare(now.Accessible.name, "From people you know")
            compare(now.Accessible.description, "unfolded")
            // Space folds it, and says so.
            keyClick(Qt.Key_Space)
            verify(section.folded)
            compare(root.Window.activeFocusItem.Accessible.description, "folded")
            keyClick(Qt.Key_Space)
            verify(!section.folded)
        }

        function test_appointments_are_said_across_the_days() {
            verify(!probe.Accessible.checkable, "an assistive tool listens")
            const first = find(days, "event:Today:Choir")
            first.forceActiveFocus(Qt.TabFocusReason)
            tryVerify(() => first.activeFocus, 2000, "the first appointment has the focus")
            let now = after(Qt.Key_Down)
            compare(now.objectName, "event:Today:Dentist")
            now = after(Qt.Key_Down)
            compare(now.objectName, "event:Tomorrow:Choir", "the next day's first")
            compare(now.Accessible.role, Accessible.ListItem)
            compare(now.Accessible.name, "Choir Tomorrow, 10:00 – 11:00")
            now = after(Qt.Key_Up)
            compare(now.objectName, "event:Today:Dentist", "back to the day before")
            compare(days.currentIndex, 0, "the list's own day did not move")
        }
    }
}
