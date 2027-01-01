// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre
// qml-test: styled

// No tip stays on a touch screen (StyleToolTip.qml): one that a pointer or the focus asks for,
// attached to a button or a ToolTip of its own, never shows there, and the next tap reaches what it
// would have covered; what a long press says shows for its time. On a computer every tip shows. In Sioul's own style.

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

    ApplicationWindow {
        id: window

        readonly property var theme: testTheme
        property int taps: 0

        width: 412
        height: 400
        visible: true

        Button {
            id: under

            x: 60
            y: 100
            width: 200
            height: 40
            text: "Under"
            onClicked: window.taps += 1
        }
        RailButton {
            id: rail

            y: 100
            theme: testTheme
            name: "New"
            keys: "Ctrl+N"
            iconName: "list-add"
        }
        Button {
            id: named

            property bool asked: false

            y: 200
            text: "+"
            ToolTip.visible: named.asked
            ToolTip.text: "A name"
        }
        // As the window says its places' tips (main.qml's `sayRailTip`).
        ToolTip {
            id: own

            parent: rail
            x: rail.width + 8
            y: 0
            text: "New (Ctrl+N), over the next button"
        }
    }

    TestCase {
        name: "TouchTips"
        when: windowShown

        function cleanup() {
            rail.showTip(false, -1)
            named.asked = false
            own.close()
            testTheme.touch = false
            window.taps = 0
        }

        // Whether a tip is seen at any time of `ms` milliseconds.
        function seen(tip, ms): bool {
            for (let passed = 0; passed < ms; passed += 20) {
                if (tip.visible && tip.opacity > 0)
                    return true
                wait(20)
            }
            return false
        }

        function test_a_computer_shows_its_tips() {
            rail.showTip(true, -1)
            tryVerify(() => rail.ToolTip.toolTip.opened, 2000, "a button's tip")
            compare(rail.ToolTip.toolTip.opacity, 1)
            rail.showTip(false, -1)
            named.asked = true
            tryVerify(() => named.ToolTip.toolTip.opened && named.ToolTip.toolTip.text === "A name", 2000, "a tip bound to what hovers")
            own.open()
            tryVerify(() => own.opened, 2000, "a tip of its own")
        }

        function test_no_tip_of_a_pointer_on_a_touch_screen() {
            testTheme.touch = true
            rail.showTip(true, -1)
            verify(!seen(rail.ToolTip.toolTip, 900), "a button's tip")
            verify(!rail.ToolTip.toolTip.visible)
            named.asked = true
            verify(!seen(named.ToolTip.toolTip, 300), "a tip bound to what hovers")
            own.delay = 0
            own.timeout = -1
            own.open()
            verify(!seen(own, 300), "a tip of its own")
            verify(!own.visible, "closed, not only unseen")
            const touch = touchEvent(under)
            touch.press(0, under, 20, 20).commit()
            touch.release(0, under, 20, 20).commit()
            compare(window.taps, 1, "the next tap reaches the button the tip would have covered")
        }

        function test_a_long_press_says_a_name_for_its_time() {
            testTheme.touch = true
            own.delay = 0
            own.timeout = 600
            own.open()
            tryVerify(() => own.opened && own.opacity === 1, 500, "said")
            tryVerify(() => !own.visible, 2000, "gone by itself")
        }

        function test_a_said_name_followed_by_a_pointer_s_tip_goes() {
            testTheme.touch = true
            own.delay = 0
            own.timeout = 5000
            own.open()
            tryVerify(() => own.opened, 500)
            own.timeout = -1
            tryVerify(() => !own.visible, 500, "no longer with an end: closed")
        }
    }
}
