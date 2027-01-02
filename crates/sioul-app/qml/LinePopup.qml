// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A pop-up opened from the status line (StatusLine.qml): the weather's, the
// sounds'. Always inside the window, whatever its anchor's place in the line
// (a phone's report of 15 December 2026: the weather's pop-up, opened from
// the bottom line, was drawn shifted left, half off the screen, and ran down
// to the line). On a narrow window (a phone's) it is a sheet across the
// window, less the margins; on a wide one, under or over its anchor, moved
// in from the window's edges. Above a bottom line, never over it; under a
// title bar, never past the window's bottom; above a phone's keyboard, both.
// Taller than the room left, it scrolls inside. What it holds goes in its
// column, one under the other.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Popup {
    id: popup

    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The button that opens it, which it is placed by.
    required property Item anchor
    // Under the anchor (a computer's title bar), else above it (a phone's line at the bottom).
    property bool below: false
    // Its width where there is room.
    property real wanted: 360
    // Between the things it holds.
    property real gap: 6
    // What it holds, in a column.
    default property alias content: column.data
    readonly property alias column: column
    readonly property Item overlay: Overlay.overlay
    readonly property real room: popup.overlay ? popup.overlay.width : 412
    readonly property real roomHeight: popup.overlay ? popup.overlay.height : 891
    // A narrow window: a sheet across it.
    readonly property bool sheet: popup.room < 600
    readonly property real edge: popup.theme.gap
    // The anchor's place in the window, read again whenever the pop-up is placed, and as the anchor moves.
    readonly property point at: popup.opened || popup.visible || popup.room > 0 ? popup.placeOf(popup.anchor) : Qt.point(0, 0)
    // What it keeps clear of, above or under: the whole status line when its button says it
    // (StatusLine.qml), else the anchor.
    property Item edgeItem: null
    readonly property Item edge2: popup.edgeItem ? popup.edgeItem : popup.anchor
    // None for a moment when what it was opened from is made again.
    readonly property real edge2Height: popup.edge2 ? popup.edge2.height : 0
    readonly property point edgeAt: popup.opened || popup.visible || popup.room > 0 ? popup.placeOf(popup.edge2) : Qt.point(0, 0)

    // An item's place in the window. mapToItem tells no change: each place read on the way up does
    // (a phone's line goes up with its keyboard, the pop-up already open).
    function placeOf(item) {
        let moves = 0
        for (let on = item; on; on = on.parent)
            moves += on.x + on.y
        return !item || isNaN(moves) ? Qt.point(0, 0) : item.mapToItem(popup.overlay, 0, 0)
    }
    // The window's safe area (its system bars, a notch), as SioulMenu.qml keeps to it.
    readonly property var safe: popup.overlay ? popup.overlay.SafeArea.margins : null
    // The room under the anchor (a title bar) and above it (a bottom line).
    readonly property real spaceUnder: popup.roomHeight - (popup.edgeAt.y + popup.edge2Height + 6) - popup.edge - (popup.safe ? popup.safe.bottom : 0)
    readonly property real spaceOver: popup.floorOver - popup.edge - (popup.safe ? popup.safe.top : 0)
    // Where it ends above its anchor: never behind what covers the window's bottom (a phone's keyboard).
    readonly property real floorOver: Math.min(popup.edgeAt.y - 6, popup.roomHeight - popup.edge - (popup.safe ? popup.safe.bottom : 0))
    // What it would take whole.
    readonly property real needed: column.implicitHeight + popup.topPadding + popup.bottomPadding
    // Its side: the one asked, unless the other has more room and this one is too short.
    readonly property bool under: popup.below ? (popup.spaceUnder >= popup.needed || popup.spaceUnder >= popup.spaceOver) : !(popup.spaceOver >= popup.needed || popup.spaceOver >= popup.spaceUnder)
    readonly property real space: popup.under ? popup.spaceUnder : popup.spaceOver

    parent: popup.overlay
    // Qt's own guard as well: nothing of it past the window's edges.
    margins: popup.edge
    width: popup.sheet ? popup.room - 2 * popup.edge : Math.min(popup.wanted, popup.room - 2 * popup.edge)
    x: popup.sheet ? popup.edge : Math.max(popup.edge, Math.min(popup.at.x, popup.room - popup.width - popup.edge))
    height: Math.max(0, Math.min(popup.needed, popup.space))
    y: popup.under ? popup.edgeAt.y + popup.edge2Height + 6 : popup.floorOver - popup.height
    padding: 12
    modal: false
    // Escape, and a phone's Back, close it first (SafePopup.qml); Back also when the focus went
    // elsewhere (`back`, below), where Qt would leave it to the page behind.
    focus: true
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
    // What held the focus in it lets it go as it closes: kept, a field would raise a phone's
    // keyboard the next time it opens (docs/qt-quick.md, "The focus and a phone's keyboard").
    onAboutToShow: flick.contentY = 0
    onOpened: flick.settle()
    onClosed: {
        if (popup.background) {
            popup.background.focus = true
            popup.background.focus = false
        }
    }

    background: PopupGround {
        theme: popup.theme
    }

    contentItem: Flickable {
        id: flick

        implicitWidth: column.implicitWidth
        implicitHeight: column.implicitHeight
        contentWidth: width
        contentHeight: column.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        // What has the keyboard is always in view; what stands above it too, where both fit.
        readonly property Item held: flick.Window.activeFocusItem
        // Scrolled by hand since, it stays where it was put while what it holds changes.
        property bool scrolled: false
        onMovementStarted: flick.scrolled = true
        onHeldChanged: {
            flick.scrolled = false
            flick.reveal()
        }
        onHeightChanged: flick.settle()
        onContentHeightChanged: flick.settle()
        function settle() {
            if (!flick.scrolled)
                Qt.callLater(flick.reveal)
        }
        function reveal() {
            let on = flick.held
            while (on && on !== column)
                on = on.parent
            if (!on || flick.held === column)
                return
            const top = flick.held.mapToItem(column, 0, 0).y
            const bottom = top + flick.held.height
            // In view already: nothing moves under the finger that presses it.
            if (top >= flick.contentY && bottom <= flick.contentY + flick.height)
                return
            if (bottom <= flick.height)
                flick.contentY = 0
            else if (bottom > flick.contentY + flick.height)
                flick.contentY = bottom - flick.height
            else if (top < flick.contentY)
                flick.contentY = top
        }

        Shortcut {
            id: back

            sequences: ["Back"]
            enabled: popup.opened
            onActivated: popup.close()
        }

        ColumnLayout {
            id: column

            width: flick.width
            spacing: popup.gap
        }

        ScrollIndicator.vertical: ScrollIndicator {}
    }
}
