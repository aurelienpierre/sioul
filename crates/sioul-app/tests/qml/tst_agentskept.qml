// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What AI agents still reach on a profile from before 15 December 2026
// (AgentsKept.qml): shown only while the backend says so; each answer is
// saved once and puts the card away; the settings' door opens; nothing past
// a phone's 412 points.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 400

    Theme {
        id: phoneTheme

        compact: true
        touch: true
    }

    QtObject {
        id: mock

        property string features: ""
        property var saved: []

        function text(key) { return key }
        function setSetting(key, value) {
            mock.saved = mock.saved.concat([key + "=" + value])
            return ""
        }
    }

    QtObject {
        id: mockWindow

        property var opened: []

        function showParameters(section) { mockWindow.opened = mockWindow.opened.concat([section]) }
    }

    Component {
        id: cardComponent

        AgentsKept {
            width: root.width
            sioul: mock
            theme: phoneTheme
            window: mockWindow
        }
    }

    TestCase {
        name: "AgentsKept"
        when: windowShown

        function init() {
            mock.saved = []
            mock.features = ""
            mockWindow.opened = []
        }

        function child(item, name) {
            if (item.objectName === name)
                return item
            for (const kid of item.children) {
                const found = child(kid, name)
                if (found)
                    return found
            }
            return null
        }

        function test_nothing_to_say_no_card() {
            const card = createTemporaryObject(cardComponent, root)
            verify(!card.visible)
            mock.features = JSON.stringify({ hidden: {}, features: [], offer: null, agents_kept: false })
            verify(!card.visible)
            mock.features = "{not json"
            verify(!card.visible)
        }

        function test_see_opens_the_settings_and_answers() {
            mock.features = JSON.stringify({ agents_kept: true })
            const card = createTemporaryObject(cardComponent, root)
            verify(card.visible)
            const see = child(card, "agentsKeptSee")
            const leave = child(card, "agentsKeptLeave")
            verify(leave.mapToItem(root, 0, 0).x + leave.width <= root.width + 0.5, "within 412 points")
            mouseClick(see)
            compare(mockWindow.opened, ["ai"])
            compare(mock.saved, ["mcp.earlier_said=true"])
            verify(!card.visible)
        }

        function test_left_so_it_is_answered() {
            mock.features = JSON.stringify({ agents_kept: true })
            const card = createTemporaryObject(cardComponent, root)
            mouseClick(child(card, "agentsKeptLeave"))
            compare(mock.saved, ["mcp.earlier_said=true"])
            compare(mockWindow.opened, [])
            verify(!card.visible)
        }
    }
}
