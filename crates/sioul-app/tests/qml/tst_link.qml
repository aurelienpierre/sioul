// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The window's link (Link.qml) is followed by a mouse's click and by a
// finger, in a page that scrolls as outside one: a Text inside a Flickable
// never gave its own TapHandler a mouse's press (Qt 6.11), so that the links
// of every page that scrolls answered a finger and the keyboard only.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

TestCase {
    id: test

    name: "link"
    when: windowShown
    width: 400
    height: 300
    visible: true

    property int followed: 0
    property int held: 0

    Theme {
        id: linkTheme
    }

    Link {
        id: still

        theme: linkTheme
        text: "A task's list"
        onActivated: test.followed += 1
    }
    Flickable {
        y: 60
        width: 300
        height: 100
        contentHeight: 500

        Link {
            id: scrolled

            theme: linkTheme
            text: "The whole day"
            onActivated: test.followed += 1
            onHeld: test.held += 1
        }
    }

    function init() {
        test.followed = 0
        test.held = 0
    }

    function test_a_click_and_a_finger_follow_it_data() {
        return [{ tag: "outside", link: still }, { tag: "in a page that scrolls", link: scrolled }]
    }
    function test_a_click_and_a_finger_follow_it(row) {
        mouseClick(row.link)
        compare(test.followed, 1)
        touchEvent(row.link).press(0, row.link).commit().release(0, row.link).commit()
        compare(test.followed, 2)
        row.link.forceActiveFocus()
        keyClick(Qt.Key_Return)
        compare(test.followed, 3)
    }

    function test_a_disabled_link_is_not_followed() {
        scrolled.enabled = false
        mouseClick(scrolled)
        compare(test.followed, 0)
        scrolled.enabled = true
    }

    function test_a_long_press_is_held() {
        mousePress(scrolled)
        tryCompare(test, "held", 1, 3000)
        mouseRelease(scrolled)
        compare(test.followed, 0)
    }
}
