// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The left edge of every object's card on a computer (CardHost.qml, main.qml's
// page area): how wide the card is, yours to set (docs/qt-quick.md, "A card's
// width"). A grip shows in its middle. Pressed and dragged, the edge follows
// the pointer; focused (Tab), ← widens the card and → narrows it, with Shift
// four times as far; a double press, or Enter, gives the card its own width
// again. No letter is a shortcut here. The width is kept on this device for
// the window's size class (`viewNumber("card-width.<class>")`, the window's
// own state, never shared), between the narrowest a card is made for (a
// phone's) and the room the page keeps beside it. A phone shows the card
// over the whole page: no edge there.

pragma ComponentBehavior: Bound

import QtQuick

Item {
    id: edge

    required property var sioul
    required property var theme
    // The room the page and the card share (main.qml's page area), and the window's width.
    property real areaWidth: 0
    property real windowWidth: 0
    // A phone (`window.compact`): the card takes the whole page, and no edge shows.
    property bool compact: false
    // The card's own width (`CardHost.naturalWidth`): what it takes until you set another.
    property real naturalWidth: 520

    // The narrowest a card is made for (a phone's width), and the widest: a strip of the page kept in view.
    readonly property real least: 360
    readonly property real most: Math.max(edge.least, edge.areaWidth - 240)
    // The window's size class, each with its own width kept: under 1200 points, under 1600, wider.
    readonly property string sizeClass: edge.windowWidth < 1200 ? "medium" : edge.windowWidth < 1600 ? "large" : "wide"
    readonly property string key: "card-width." + edge.sizeClass
    // The width you gave the card for this size class; 0 for its own.
    property real kept: 0
    // Where a drag would put it, while the edge is pressed.
    property real dragged: 0
    readonly property bool dragging: grip.pressed && edge.dragged > 0
    // How wide the card is now: a phone's whole page; else what you set, or its own, within bounds.
    readonly property real cardWidth: edge.compact ? edge.areaWidth : edge.bounded(edge.dragging ? edge.dragged : edge.kept > 0 ? edge.kept : Math.min(edge.naturalWidth, edge.areaWidth / 2))
    // One press of an arrow key moves the edge this far.
    readonly property real step: 24

    function bounded(width) {
        return Math.round(Math.max(edge.least, Math.min(edge.most, width)))
    }

    // The width kept for this size class, read again (as the window starts, and when its class changes).
    function readKept() {
        edge.kept = typeof edge.sioul.viewNumber === "function" ? Math.max(0, edge.sioul.viewNumber(edge.key)) : 0
    }

    // The card set `width` wide (within bounds), kept once you stop (`keepLater`).
    function setWidth(width) {
        edge.kept = edge.bounded(width)
        keepLater.restart()
    }

    // The card's own width again: the one you set forgotten for this size class.
    function reset() {
        keepLater.stop()
        edge.dragged = 0
        edge.kept = 0
        if (typeof edge.sioul.setViewNumber === "function")
            edge.sioul.setViewNumber(edge.key, 0)
    }

    // The width you set, written in the window's state (one small write, never at each step of a drag).
    function keep() {
        keepLater.stop()
        if (edge.kept > 0 && typeof edge.sioul.setViewNumber === "function")
            edge.sioul.setViewNumber(edge.key, edge.kept)
    }

    onKeyChanged: edge.readKept()
    Component.onCompleted: edge.readKept()

    width: 10
    activeFocusOnTab: edge.visible
    Accessible.role: Accessible.Separator
    Accessible.name: edge.sioul.text("card-width")
    Accessible.description: edge.sioul.text("card-width-help")
    Accessible.focusable: true

    Keys.onPressed: event => {
        const far = (event.modifiers & Qt.ShiftModifier) ? 4 : 1
        if (event.key === Qt.Key_Left) {
            edge.setWidth(edge.cardWidth + far * edge.step)
            event.accepted = true
        } else if (event.key === Qt.Key_Right) {
            edge.setWidth(edge.cardWidth - far * edge.step)
            event.accepted = true
        } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            edge.reset()
            event.accepted = true
        }
    }

    // A pause after the last key pressed, then written.
    Timer {
        id: keepLater

        interval: 600
        onTriggered: edge.keep()
    }

    // The keyboard's focus on the edge, ringed as a field's is.
    Rectangle {
        anchors.fill: parent
        visible: edge.activeFocus
        color: "transparent"
        border.width: 2
        border.color: edge.theme.focus
        radius: 3
    }
    // The grip: a short bar in the edge's middle, darker while pointed at, pressed or focused.
    Rectangle {
        objectName: "cardEdgeGrip"
        anchors.centerIn: parent
        width: 4
        height: 40
        radius: 2
        color: grip.containsMouse || grip.pressed || edge.activeFocus ? edge.theme.accent : edge.theme.line
    }

    MouseArea {
        id: grip

        // Where the press was, in the window, and the card's width then.
        property real fromX: 0
        property real fromWidth: 0

        anchors.fill: parent
        hoverEnabled: true
        preventStealing: true
        cursorShape: Qt.SplitHCursor
        onPressed: mouse => {
            grip.fromX = grip.mapToItem(null, mouse.x, 0).x
            grip.fromWidth = edge.cardWidth
            edge.dragged = 0
        }
        onPositionChanged: mouse => {
            if (!grip.pressed)
                return
            const moved = grip.fromX - grip.mapToItem(null, mouse.x, 0).x
            // A press that does not move is no drag (a double press resets).
            if (edge.dragged > 0 || Math.abs(moved) >= 3)
                edge.dragged = edge.bounded(grip.fromWidth + moved)
        }
        onReleased: {
            if (edge.dragged > 0) {
                edge.kept = edge.dragged
                edge.keep()
            }
            edge.dragged = 0
        }
        onCanceled: edge.dragged = 0
        onDoubleClicked: edge.reset()
    }
}
