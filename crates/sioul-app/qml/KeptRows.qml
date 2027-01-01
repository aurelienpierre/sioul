// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The rows of a list one edits, or that holds a field: a Repeater whose rows
// are never made again while their list changes (docs/qt-quick.md, "A list of
// rows with fields"). Given a JavaScript list as its `model`, Qt's Repeater
// destroys every row at each change of one of them: the field typed in goes
// with its row, and a phone's keyboard with it, at each letter.
//
// `list` is the list, given again whole as often as its owner wants. Each of
// its entries has its row, known by a number of its own (`rowKey`), and the row
// reads its entry by it:
//
//     KeptRows {
//         id: streams
//         list: form.streams
//
//         delegate: RowLayout {
//             required property int index
//             required property int rowKey
//             readonly property var modelData: streams.entry(rowKey)
//         }
//     }
//
// RowKeeper.qml says how an entry keeps its row, and what becomes of words typed
// in the row of an entry another device took out (`typedGone`).

import QtQuick

Repeater {
    id: rows

    // The entries, plain data; given again whole at each change.
    property var list: []
    // What an entry is known by (`(entry, index) => entry.id`), when it has a name of its own.
    property var keyOf: null
    // Whose entries they are, where the same rows show one thing after another.
    property var whose: undefined

    // The entry of the row typed in is gone: its words, and the entry as it was.
    signal typedGone(string words, var entry)

    readonly property RowKeeper keeper: RowKeeper {
        list: rows.list
        keyOf: rows.keyOf
        whose: rows.whose
        view: rows
        onTypedGone: (words, entry) => rows.typedGone(words, entry)
    }

    // The entry of a row, by its `rowKey`.
    function entry(key) {
        return rows.keeper.entry(key)
    }

    model: rows.keeper.model
}
