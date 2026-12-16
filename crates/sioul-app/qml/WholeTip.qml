// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The whole of a label that a list cuts with « … », and what a row's sign or
// mark means: one tooltip for a whole list, shown under the label the pointer
// or the keyboard rests on (the mail rows' design, accepted 16 December
// 2026). As wide as its words, 420 points at most and never wider than the
// window less 32, wrapped, twelve lines at most; after 400 ms; it stays
// while the pointer is on the label or on the tooltip itself, and Escape
// closes it (WCAG 2.2, SC 1.4.13). A list asks it (`ask`) and lets it go
// (`leave`); nothing is drawn per row.

import QtQuick
import QtQuick.Controls.Basic

ToolTip {
    id: tip

    // The label it speaks of, and what it says of it.
    property Item over: null
    property string said: ""
    // At most this wide: 420 points, or the window less 32.
    readonly property real widest: Math.max(120, Math.min(420, (tip.over && tip.over.Window.window ? tip.over.Window.window.width : 452) - 32))
    // The pointer on the tooltip: it stays.
    readonly property bool held: own.hovered

    // Shown after 400 ms under `item`, saying `text` (plain text); nothing for an empty text.
    function ask(item, text) {
        if (!item || text === "") {
            tip.leave(item)
            return
        }
        tip.over = item
        tip.said = text
        wait.restart()
    }

    // The pointer or the focus left `item`: closed a moment later, unless it came onto the tooltip.
    function leave(item) {
        if (item !== null && item !== undefined && item !== tip.over)
            return
        wait.stop()
        away.restart()
    }

    objectName: "wholeTip"
    parent: tip.over ? tip.over : null
    x: 0
    y: tip.over ? tip.over.height + 4 : 0
    delay: 0
    timeout: -1
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent
    // As wide as its words, wrapped past the widest.
    width: Math.min(tip.implicitWidth, tip.widest + tip.leftPadding + tip.rightPadding)
    text: tip.said

    contentItem: Label {
        text: tip.said
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        maximumLineCount: 12
        elide: Text.ElideRight
        color: tip.palette.toolTipText

        HoverHandler {
            id: own

            onHoveredChanged: {
                if (!hovered)
                    away.restart()
            }
        }
    }

    Timer {
        id: wait

        interval: 400
        onTriggered: {
            if (tip.over !== null)
                tip.open()
        }
    }
    Timer {
        id: away

        interval: 250
        onTriggered: {
            if (!tip.held)
                tip.close()
        }
    }
}
