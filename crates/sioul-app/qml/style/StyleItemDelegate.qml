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
// keeps its own). Up and Down go to the row above or below, Home and End to
// the first and the last, Page Up and Page Down a screen up or down, never
// round from the last to the first, never to a row hidden (a message folded
// in its conversation) or disabled, and the focus follows: in a ListView by
// its `currentIndex`, the view keeping the row in view; elsewhere (the
// Porch's sections, what is coming, rows laid by a Repeater inside a list's
// days) among the rows shown in the nearest Flickable around, the row's own
// buttons skipped (the recheck of 11 December 2026: on the Porch, Down
// stopped on a row's first button and went nowhere; on the Agenda the list
// took the key and lost the focus). At either end the focus stays where it
// is, so that the page never takes the key and loses it. Ctrl+Up and
// Ctrl+Down go to the first row of the group before and after (`startsGroup`),
// from inside a group to its own first row before. Space activates the
// row (`clicked`), as every button. Enter and the menu key stay the page's
// (`Keys.onReturnPressed` on its rows).

import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T

T.ItemDelegate {
    id: control

    // Sioul's row: what Up and Down move among (`rowsIn`).
    readonly property bool keyedRow: true
    // The first row of its group (a Porch section's title, the first task of a project, of a
    // day): where Ctrl+Up and Ctrl+Down stop. The row's own file may declare it too.
    property bool startsGroup: false
    // Its ListView's rows are in groups now (Mail's, by conversation): else Ctrl with an arrow is
    // not the row's there, rather than a walk through the whole list for a group it has not.
    property bool inGroups: false
    // The ListView the row is a row of: its delegate's own root only; null in a
    // Repeater, a column, or a row laid inside a delegate (the Agenda's days).
    readonly property var listedIn: control.ListView.view && control.parent === control.ListView.view.contentItem ? control.ListView.view : null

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
    // The keys that move between rows, with no modifier (the keypad's arrows included), or with
    // Ctrl, between groups.
    Keys.onUpPressed: event => control.moveTo(event, control.byGroup(event) ? "groupBefore" : "previous")
    Keys.onDownPressed: event => control.moveTo(event, control.byGroup(event) ? "groupAfter" : "next")
    Keys.onPressed: event => {
        const to = ({ [Qt.Key_Home]: "first", [Qt.Key_End]: "last", [Qt.Key_PageUp]: "pageUp", [Qt.Key_PageDown]: "pageDown" })[event.key]
        if (to !== undefined)
            control.moveTo(event, to)
    }

    function byGroup(event): bool {
        return (event.modifiers & ~Qt.KeypadModifier) === Qt.ControlModifier
    }

    // The focus to the row `to` names ("previous", "next", "first", "last",
    // "pageUp", "pageDown", "groupBefore", "groupAfter"); none there, it stays. A key with a modifier, a key
    // a field or a button inside the row left (a reply's box under a Porch row),
    // and a list laid sideways are not the row's.
    function moveTo(event, to) {
        const sideways = control.listedIn !== null && control.listedIn.orientation !== ListView.Vertical
        const grouped = to === "groupBefore" || to === "groupAfter"
        // Groups are of rows in a column; a ListView's own rows say when they have some.
        if ((grouped && control.listedIn !== null && !control.inGroups) || (!grouped && (event.modifiers & ~Qt.KeypadModifier) !== Qt.NoModifier) || control.Window.activeFocusItem !== control || sideways) {
            event.accepted = false
            return
        }
        event.accepted = true
        const next = control.listedIn ? control.inList(control.listedIn, to) : control.inColumn(to)
        if (next !== null && next !== control)
            next.forceActiveFocus(to === "previous" || to === "first" || to === "pageUp" || to === "groupBefore" ? Qt.BacktabFocusReason : Qt.TabFocusReason)
    }

    // A row one can go to: shown, enabled, taking the focus.
    function reachable(row) {
        return row !== null && row.visible && row.enabled && row.height > 0
    }

    // In a ListView: by index, from this row's, the view making a row not made yet.
    function inList(view, to) {
        let here = view.indexAt(control.x + control.width / 2, control.y + control.height / 2)
        if (here < 0)
            here = view.currentIndex
        const count = view.count
        if (here < 0 || count === 0)
            return null
        const grouped = to === "groupBefore" || to === "groupAfter"
        const back = to === "previous" || to === "first" || to === "pageUp" || to === "groupBefore"
        const step = back ? -1 : 1
        const from = to === "first" ? 0 : to === "last" ? count - 1 : here + step
        const along = to === "first" || to === "last" ? -step : step
        // The room a page covers: the view's height, less this row's.
        let room = view.height - control.height
        let found = -1
        for (let i = from; i >= 0 && i < count && i !== here; i += along) {
            let row = view.itemAtIndex(i)
            if (row === null) {
                view.currentIndex = i
                row = view.currentItem
            }
            if (!control.reachable(row) || (grouped && row.startsGroup !== true))
                continue
            found = i
            if (to !== "pageUp" && to !== "pageDown")
                break
            room -= row.height + view.spacing
            if (room <= 0)
                break
        }
        if (found < 0) {
            view.currentIndex = here
            return null
        }
        view.currentIndex = found
        return view.itemAtIndex(found)
    }

    // Whether an item is a Flickable (a ScrollView's, a ListView): a list of its own.
    function scrolls(item) {
        return typeof item.contentY === "number" && typeof item.flick === "function" && !!item.contentItem
    }

    // Elsewhere: the rows shown in the nearest Flickable around this one (a
    // ScrollView's, a list of days), else in the window, beside it (each
    // overlapping its width: a column of rows, not the one beside), by where
    // they are.
    function inColumn(to) {
        let found = control.parent
        while (found !== null && !control.scrolls(found))
            found = found.parent
        const scope = found as Flickable
        let root = scope !== null ? scope.contentItem : control.parent
        while (scope === null && root.parent !== null)
            root = root.parent
        const here = control.mapToItem(root, 0, 0)
        const beside = control.rowsIn(root, []).filter(row => row !== control).map(row => ({ row: row, at: row.mapToItem(root, 0, 0) }))
            .filter(r => r.at.x < here.x + control.width && r.at.x + r.row.width > here.x)
        const below = beside.filter(r => r.at.y > here.y + 0.5).sort((a, b) => a.at.y - b.at.y)
        const above = beside.filter(r => r.at.y < here.y - 0.5).sort((a, b) => b.at.y - a.at.y)
        const page = Math.max(control.height, (scope !== null ? scope.height : root.height) - control.height)
        let target = null
        // The group's first row may not be made yet (a long day of a list of days): a screen on then.
        if (to === "groupAfter" || to === "groupBefore") {
            const rows = to === "groupAfter" ? below : above
            target = rows.find(r => r.row.startsGroup === true)
            if (target === undefined && (control.startsGroup || beside.some(r => r.row.startsGroup === true)))
                to = to === "groupAfter" ? "pageDown" : "pageUp"
        }
        if (to === "next")
            target = below[0]
        else if (to === "previous")
            target = above[0]
        else if (to === "last")
            target = below[below.length - 1]
        else if (to === "first")
            target = above[above.length - 1]
        else if (to === "pageDown")
            target = below.filter(r => r.at.y - here.y <= page).pop() || below[0]
        else if (to === "pageUp")
            target = above.filter(r => here.y - r.at.y <= page).pop() || above[0]
        return target ? target.row : null
    }

    // Sioul's rows that can take the focus under `item`, a row's own content and
    // the lists inside it (another Flickable's rows) left out.
    function rowsIn(item, into) {
        const kids = item.children
        for (let i = 0; i < kids.length; i++) {
            const kid = kids[i]
            if (!kid.visible || control.scrolls(kid))
                continue
            if (kid.keyedRow === true) {
                if (control.reachable(kid) && (kid.focusPolicy & Qt.TabFocus))
                    into.push(kid)
                continue
            }
            control.rowsIn(kid, into)
        }
        return into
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
