// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The edge of a column on a computer: the left edge of every object's card
// (CardHost.qml, main.qml's page area), the rail's right edge, and every
// boundary between two columns of a page (a tree of folders, a list beside
// what it opens): how wide the column is, yours to set (docs/qt-quick.md, "A
// column's width, set by its edge"). `side` says where the column lies: "left"
// of the edge for the card (the edge is the column's left side), "right"
// for a column at the edge's left (the rail, a tree). A grip shows in its middle. Pressed and dragged, the edge follows
// the pointer; focused (Tab), ← widens the card and → narrows it, with Shift
// four times as far; a double press, or Enter, gives the card its own width
// again. No letter is a shortcut here. The width is kept on this device for
// the window's size class (`viewNumber("card-width.<class>")`, the window's
// own state, never shared), between the narrowest a card is made for (a
// phone's) and the room the page keeps beside it. Nothing shows at rest but
// the 1-point border of an edge `lined`; under the pointer, pressed or
// focused, a 2-point line in the accent over the whole height. A page's own column keeps
// its own width (`keyBase`: "pane-width.<page>.<column>"), within its own
// bounds (`least`, `most`). The rail folds to its icons when dragged under
// `foldBelow`, and comes back with its names dragged past it again
// (`folded`, `fold`, `unfold`). A phone shows the card over the whole page:
// no edge there.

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

    // Where the column lies: "left" (the card: the edge is its left side, dragged left it
    // widens) or "right" (a column at the edge's left: dragged right it widens).
    property string side: "left"
    // What the width is kept under, before the size class: the card's, or a page's column's.
    property string keyBase: "card-width"
    // What a screen reader hears: the card's width, or a column's.
    property string name: edge.sioul.text("card-width")
    property string help: edge.sioul.text("card-width-help")
    // Dragged under this width the column folds (the rail to its icons); 0: never.
    property real foldBelow: 0
    // Folded now (the rail's icons alone): a drag past `foldBelow` unfolds it.
    property bool folded: false
    // The folded column's width (the rail's icons), where a drag out of it starts.
    property real foldedWidth: 56
    // A 1-point border in the theme's line colour down its middle: the edge between a tree of
    // folders and its list, which is also where it drags (16 December 2026).
    property bool lined: false
    // The column folded by a drag, and unfolded again.
    signal fold
    signal unfold

    // The narrowest a card is made for (a phone's width), and the widest: a strip of the page kept in view.
    property real least: 360
    property real most: Math.max(edge.least, edge.areaWidth - 240)
    // The window's size class, each with its own width kept: under 1200 points, under 1600, wider.
    readonly property string sizeClass: edge.windowWidth < 1200 ? "medium" : edge.windowWidth < 1600 ? "large" : "wide"
    readonly property string key: edge.keyBase + "." + edge.sizeClass
    // Which way a move widens the column: leftwards for the card, rightwards for a column at the left.
    readonly property int widens: edge.side === "left" ? 1 : -1
    // The width you gave the card for this size class; 0 for its own.
    property real kept: 0
    // Where a drag would put it, while the edge is pressed.
    property real dragged: 0
    readonly property bool dragging: grip.pressed && edge.dragged > 0
    // How wide the card is now: a phone's whole page; else what you set, or its own, within bounds.
    readonly property real cardWidth: edge.compact ? edge.areaWidth : edge.bounded(edge.dragging ? edge.dragged : edge.kept > 0 ? edge.kept : edge.side === "left" ? Math.min(edge.naturalWidth, edge.areaWidth / 2) : edge.naturalWidth)
    // The same, for a page's column: the name says what it is.
    readonly property real columnWidth: edge.cardWidth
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
    Accessible.name: edge.name
    Accessible.description: edge.help
    Accessible.focusable: true

    Keys.onPressed: event => {
        const far = (event.modifiers & Qt.ShiftModifier) ? 4 : 1
        if (event.key === Qt.Key_Left) {
            edge.setWidth(edge.cardWidth + edge.widens * far * edge.step)
            event.accepted = true
        } else if (event.key === Qt.Key_Right) {
            edge.setWidth(edge.cardWidth - edge.widens * far * edge.step)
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
    // The border, where `lined`: the column's edge seen at rest.
    Rectangle {
        objectName: "columnBorder"
        visible: edge.lined
        anchors.horizontalCenter: parent.horizontalCenter
        width: 1
        height: parent.height
        color: edge.theme.line
    }
    // No grip at rest (the mail rows' design, 16 December 2026: a short coloured bar read as a
    // row's address mark): under the pointer, pressed or focused, a 2-point line in the accent
    // over the whole height says the edge moves.
    Rectangle {
        objectName: "cardEdgeGrip"
        visible: grip.containsMouse || grip.pressed || edge.activeFocus
        anchors.horizontalCenter: parent.horizontalCenter
        width: 2
        height: parent.height
        color: edge.theme.accent
    }

    MouseArea {
        id: grip

        // Where the press was, in the window, and the card's width then.
        property real fromX: 0
        property real fromWidth: 0
        // Where the pointer would put the edge, before the bounds (the rail's fold reads it).
        property real wanted: 0

        anchors.fill: parent
        hoverEnabled: true
        preventStealing: true
        cursorShape: Qt.SplitHCursor
        onPressed: mouse => {
            grip.fromX = grip.mapToItem(null, mouse.x, 0).x
            grip.fromWidth = edge.folded ? edge.foldedWidth : edge.cardWidth
            grip.wanted = 0
            edge.dragged = 0
        }
        onPositionChanged: mouse => {
            if (!grip.pressed)
                return
            const moved = edge.widens * (grip.fromX - grip.mapToItem(null, mouse.x, 0).x)
            // A press that does not move is no drag (a double press resets).
            if (edge.dragged > 0 || Math.abs(moved) >= 3) {
                grip.wanted = grip.fromWidth + moved
                edge.dragged = edge.bounded(grip.wanted)
            }
        }
        onReleased: {
            // The rail dragged under its fold: its icons alone; a folded rail dragged out: its names.
            if (edge.foldBelow > 0 && edge.dragged > 0 && grip.wanted < edge.foldBelow) {
                if (!edge.folded)
                    edge.fold()
            } else if (edge.dragged > 0) {
                if (edge.folded)
                    edge.unfold()
                edge.kept = edge.dragged
                edge.keep()
            }
            edge.dragged = 0
        }
        onCanceled: edge.dragged = 0
        onDoubleClicked: edge.reset()
    }
}
