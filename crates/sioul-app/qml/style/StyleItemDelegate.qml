// SPDX-License-Identifier: LGPL-3.0-only OR GPL-2.0-only OR GPL-3.0-only
// Copyright (C) 2017 The Qt Company Ltd.: Qt's Basic ItemDelegate.qml, which this file changes, under the licences Qt gives it.
// Copyright © 2026 Aurélien Pierre

// Every ItemDelegate of Sioul's windows (a row of a list: a message, an
// event, a contact, a note, a task, a Porch row): cpp/style.cpp gives this
// file wherever Qt would load the Basic style's own ItemDelegate.qml
// (docs/qt-quick.md, "Sioul's overrides of the Basic style"). Basic's row as
// Qt 6.9 to 6.11 write it, with nothing newer than 6.9, but for its focus.
//
// Qt gives a row no focus at all (Qt.NoFocus): no list could be reached with
// the keyboard, and a screen reader never heard a row (accessibility pass 1,
// December 2026). Here Tab reaches each row (Qt.TabFocus: a click still
// leaves the focus where it was, as Qt's rows do, so that a combo box's list
// keeps its own); in a ListView, Up and Down go to the row above or below,
// the view following it (its `currentIndex`, which Qt moves on those keys);
// Space activates the row (`clicked`), as every button. Enter and the menu
// key stay the page's (`Keys.onReturnPressed` on its rows).

import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T

T.ItemDelegate {
    id: control

    // The ListView the row is a row of; null in a Repeater, a Column or a popup's list.
    readonly property var listedIn: control.ListView.view

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    padding: 12
    spacing: 8

    icon.width: 24
    icon.height: 24
    icon.color: control.palette.text

    focusPolicy: Qt.TabFocus

    // The row that takes the focus becomes its list's current one: the list then keeps it in
    // view, and Up and Down start from it.
    onActiveFocusChanged: {
        const view = control.listedIn
        if (!control.activeFocus || !view || control.ListView.isCurrentItem)
            return
        const at = view.indexAt(control.x + control.width / 2, control.y + control.height / 2)
        if (at >= 0)
            view.currentIndex = at
    }
    // Up and Down moved the list's current row while a row held the focus: the focus follows it.
    // Rows outside a ListView (a column of rows: what is coming, the Porch) move
    // by Up and Down too: to the row before or after in the focus chain, never
    // to a control that is not a row, never round from the last to the first;
    // at either end the focus stays where it is, so the page cannot take the
    // key and lose it. In a ListView, the view moves them.
    Keys.onUpPressed: event => control.stepRow(event, false)
    Keys.onDownPressed: event => control.stepRow(event, true)

    function stepRow(event, forward) {
        if (control.listedIn) {
            event.accepted = false
            return
        }
        const next = control.nextItemInFocusChain(forward)
        if (next && next !== control && next.listedIn !== undefined && next.visible) {
            const at = next.mapToItem(null, 0, 0).y
            const here = control.mapToItem(null, 0, 0).y
            if (forward ? at > here : at < here)
                next.forceActiveFocus(forward ? Qt.TabFocusReason : Qt.BacktabFocusReason)
        }
        event.accepted = true
    }

    ListView.onIsCurrentItemChanged: {
        const view = control.listedIn
        if (control.ListView.isCurrentItem && view && view.activeFocus && !control.activeFocus && control.visible)
            control.forceActiveFocus(Qt.TabFocusReason)
    }

    contentItem: IconLabel {
        spacing: control.spacing
        mirrored: control.mirrored
        display: control.display
        alignment: control.display === IconLabel.IconOnly || control.display === IconLabel.TextUnderIcon ? Qt.AlignCenter : Qt.AlignLeft

        icon: control.icon
        text: control.text
        font: control.font
        color: control.highlighted ? control.palette.highlightedText : control.palette.text
    }

    background: Rectangle {
        implicitWidth: 100
        implicitHeight: 40
        visible: control.down || control.highlighted || control.visualFocus
        color: Color.blend(control.down ? control.palette.midlight : control.palette.light,
                                          control.palette.highlight, control.visualFocus ? 0.15 : 0.0)
    }
}
