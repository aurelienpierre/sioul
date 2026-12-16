// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A tree of folders' scroll bar (Courriels, Notes, Signets, Lettres): thin and
// in a neutral grey, kept off the column's border, so that it never reads
// as an address's coloured mark at the left of a message's row (the
// owner's word, 16 December 2026): 3 points, grey, 4 points from the border,
// shown while it scrolls (the mail rows' design).

import QtQuick
import QtQuick.Controls.Basic

ScrollBar {
    id: bar

    // The window's colours (Theme.qml).
    property var theme: null

    objectName: "treeScrollBar"
    // Kept off the border, which the column's edge draws (CardEdge.qml, `lined`).
    rightPadding: 4
    leftPadding: 0
    topPadding: 2
    bottomPadding: 2

    contentItem: Rectangle {
        objectName: "treeScrollHandle"
        implicitWidth: 3
        implicitHeight: 24
        radius: width / 2
        color: bar.theme ? bar.theme.muted : bar.palette.mid
        opacity: bar.policy === ScrollBar.AlwaysOn || bar.active ? (bar.pressed ? 0.7 : 0.45) : 0
        Behavior on opacity {
            NumberAnimation {
                duration: 150
            }
        }
    }
    background: Item {}
}
