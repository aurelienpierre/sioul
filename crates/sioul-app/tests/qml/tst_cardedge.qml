// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The card's edge (CardEdge.qml, as main.qml's page area lays it beside the
// card): the card's width set by a drag of the edge or by the arrow keys on the
// edge once focused, never by a letter; kept for the window's size class, once
// the drag ends, and read again by a new window; back to the card's own width
// with a double press or Enter; never narrower than a phone's card nor wider
// than the page keeps a strip of; a phone's card over the whole page, with no
// edge. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml" as App

Item {
    id: root

    width: 1800
    height: 700

    App.Theme {
        id: theme
    }

    // The window's own state on this device, stood in for (`viewNumber`, `setViewNumber`).
    QtObject {
        id: mock

        property var numbers: ({})
        property int writes: 0

        function text(key) { return key }
        function viewNumber(name) { return mock.numbers[name] || 0 }
        function setViewNumber(name, value) {
            const next = Object.assign({}, mock.numbers)
            if (value > 0)
                next[name] = value
            else
                delete next[name]
            mock.numbers = next
            mock.writes += 1
        }
    }

    // The window: its width, and whether it is a phone's.
    QtObject {
        id: shell

        property real width: 1400
        property bool compact: false
    }

    Component {
        id: areaComponent

        // The page area as main.qml lays it: the card on the right, as wide as its edge says.
        Item {
            id: area

            property alias edge: edge
            property alias card: card

            width: shell.width
            height: 600

            Rectangle {
                id: card

                anchors.right: parent.right
                height: parent.height
                width: edge.cardWidth
                color: "white"
            }
            App.CardEdge {
                id: edge

                x: card.x - 2
                height: parent.height
                visible: !shell.compact
                sioul: mock
                theme: theme
                areaWidth: area.width
                windowWidth: shell.width
                compact: shell.compact
                naturalWidth: 560
            }
        }
    }

    function find(item, name) {
        if (item.objectName === name)
            return item
        for (let i = 0; i < item.children.length; ++i) {
            const found = root.find(item.children[i], name)
            if (found)
                return found
        }
        return null
    }

    TestCase {
        name: "CardEdge"
        when: windowShown

        function init() {
            mock.numbers = {}
            mock.writes = 0
            shell.width = 1400
            shell.compact = false
        }

        function make() {
            const area = createTemporaryObject(areaComponent, root)
            waitForRendering(area)
            return area
        }

        // Its own width first, a grip in view; dragged 100 points to the left, the card
        // follows the pointer, 100 points wider, and the width is written once, when released.
        function test_dragging_the_edge_sets_the_width_kept_once() {
            const area = make()
            const edge = area.edge
            compare(edge.cardWidth, 560, "the card's own width")
            compare(edge.sizeClass, "large")
            verify(root.find(edge, "cardEdgeGrip").visible, "a grip shows")
            const x = edge.x + 5
            mousePress(area, x, 300)
            for (let i = 1; i <= 5; i++)
                mouseMove(area, x - 20 * i, 300, -1, Qt.LeftButton)
            verify(edge.dragging)
            compare(edge.cardWidth, 660, "it follows the pointer")
            compare(area.card.width, 660)
            compare(mock.writes, 0, "nothing written while it moves")
            mouseRelease(area, x - 100, 300)
            verify(!edge.dragging)
            compare(edge.cardWidth, 660)
            compare(mock.numbers["card-width.large"], 660, "kept for windows of this size")
            compare(mock.writes, 1, "written once")
        }

        // Never wider than the page keeps a strip of, never narrower than a phone's card.
        function test_the_width_stays_within_its_bounds() {
            const area = make()
            const edge = area.edge
            const x = edge.x + 5
            mousePress(area, x, 300)
            mouseMove(area, x - 400, 300, -1, Qt.LeftButton)
            mouseMove(area, 10, 300, -1, Qt.LeftButton)
            mouseRelease(area, 10, 300)
            compare(edge.cardWidth, 1400 - 240, "the widest: a strip of the page in view")
            edge.setWidth(100)
            compare(edge.cardWidth, 360, "the narrowest: a phone's card")
        }

        // Focused (Tab reaches it), ← widens the card and → narrows it, Shift four times as far;
        // a letter does nothing; written after a pause, not at each key; Enter gives its own width back.
        function test_the_arrow_keys_move_the_focused_edge() {
            const area = make()
            const edge = area.edge
            verify(edge.activeFocusOnTab, "reached by Tab")
            compare(edge.Accessible.role, Accessible.Separator)
            compare(edge.Accessible.name, "card-width")
            edge.forceActiveFocus()
            verify(edge.activeFocus)
            keyClick(Qt.Key_Left)
            compare(edge.cardWidth, 584)
            keyClick(Qt.Key_Right, Qt.ShiftModifier)
            compare(edge.cardWidth, 584 - 96)
            keyClick(Qt.Key_A)
            keyClick(Qt.Key_D)
            compare(edge.cardWidth, 488, "no letter moves it")
            compare(mock.writes, 0, "nothing written at each key")
            tryVerify(() => mock.numbers["card-width.large"] === 488, 3000, "written after a pause")
            compare(mock.writes, 1)
            keyClick(Qt.Key_Return)
            compare(edge.cardWidth, 560, "its own width again")
            verify(mock.numbers["card-width.large"] === undefined, "the width set forgotten")
        }

        // A double press on the edge gives the card its own width back, the width set forgotten.
        function test_a_double_press_gives_the_card_its_own_width() {
            mock.numbers = { "card-width.large": 800 }
            const area = make()
            const edge = area.edge
            compare(edge.cardWidth, 800)
            mouseDoubleClickSequence(area, edge.x + 5, 300)
            compare(edge.cardWidth, 560)
            verify(mock.numbers["card-width.large"] === undefined)
        }

        // Kept between sessions: a new window reads its size class's width back; each size
        // class keeps its own, and one with none gives the card its own (at most half the page).
        function test_the_width_kept_is_read_again_after_a_reload() {
            const first = make()
            first.edge.setWidth(700)
            first.edge.keep()
            first.destroy()
            wait(0)
            mock.numbers = Object.assign({}, mock.numbers, { "card-width.wide": 900 })
            const area = make()
            compare(area.edge.cardWidth, 700, "read again")
            shell.width = 1700
            compare(area.edge.sizeClass, "wide")
            compare(area.edge.cardWidth, 900, "the wide windows' own")
            shell.width = 1000
            compare(area.edge.sizeClass, "medium")
            compare(area.edge.cardWidth, 500, "none kept: its own, half the page at most")
        }

        // A phone: the card over the whole page, no edge to drag or to reach by Tab.
        function test_a_phone_s_card_takes_the_whole_page() {
            shell.width = 400
            shell.compact = true
            mock.numbers = { "card-width.medium": 700 }
            const area = make()
            compare(area.edge.cardWidth, 400)
            compare(area.card.width, 400)
            verify(!area.edge.visible)
            verify(!area.edge.activeFocusOnTab)
        }
    }
}
