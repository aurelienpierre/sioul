// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The selection of a view's list, without a mode (docs/qt-quick.md, rule 14,
// "Selection"): Ctrl+click adds or takes a row, Shift+click takes the rows
// between the last one clicked and this one, Ctrl+A every row shown, Escape
// lets go; on a touch screen a long press starts it, then a press adds a
// row. Modifier keys only: no letter, no digit (BÉPO). While `ids` holds
// one row at least, the head shows the selection's bar in place of its
// tools (ViewHead.qml `selecting`).
//
// The list gives the rows' ids in the order shown (`order`); a row's own
// click asks `click(id, modifiers)` first, and opens the row only when it
// answers false.

import QtQuick

QtObject {
    id: selection

    // The rows' ids, in the order the list shows them.
    property var order: []
    // The rows selected, by id.
    property var ids: []
    // The last row clicked, where a Shift+click starts.
    property string anchor: ""
    readonly property int count: selection.ids.length
    readonly property bool active: selection.ids.length > 0

    function has(id) {
        return selection.ids.indexOf(id) >= 0
    }

    function clear() {
        selection.ids = []
        selection.anchor = ""
    }

    function all() {
        selection.ids = selection.order.slice()
    }

    // One row in or out.
    function flip(id) {
        selection.ids = selection.has(id) ? selection.ids.filter(x => x !== id) : selection.ids.concat([id])
        selection.anchor = id
    }

    // The rows from the last one clicked to `id`, added.
    function span(id) {
        const from = selection.order.indexOf(selection.anchor !== "" ? selection.anchor : id)
        const to = selection.order.indexOf(id)
        if (to < 0)
            return
        const first = Math.min(from < 0 ? to : from, to), last = Math.max(from < 0 ? to : from, to)
        const added = selection.order.slice(first, last + 1)
        selection.ids = selection.ids.concat(added.filter(x => !selection.has(x)))
    }

    // A row clicked with `modifiers`: true when the selection took the click
    // (Ctrl, Shift, or a selection already started by a long press on a touch screen).
    function click(id, modifiers, touch) {
        if (modifiers & Qt.ControlModifier) {
            selection.flip(id)
            return true
        }
        if (modifiers & Qt.ShiftModifier) {
            selection.span(id)
            selection.anchor = id
            return true
        }
        if (touch === true && selection.active) {
            selection.flip(id)
            return true
        }
        return false
    }

    // A long press on a row: the selection starts with it.
    function longPress(id) {
        if (!selection.has(id))
            selection.flip(id)
    }

    // Ctrl+A and Escape, given by the list's own Keys handler; true when taken.
    function key(event) {
        if (event.key === Qt.Key_A && (event.modifiers & Qt.ControlModifier)) {
            selection.all()
            return true
        }
        if (event.key === Qt.Key_Escape && selection.active) {
            selection.clear()
            return true
        }
        return false
    }

    // Rows no longer shown leave the selection.
    onOrderChanged: {
        const kept = selection.ids.filter(id => selection.order.indexOf(id) >= 0)
        if (kept.length !== selection.ids.length)
            selection.ids = kept
    }
}
