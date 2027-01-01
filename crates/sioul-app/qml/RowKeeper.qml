// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A JavaScript list given again whole at each change, made into a model whose
// rows stay: what KeptRows.qml is made of, and what a ListView with a field in
// its rows is given (docs/qt-quick.md, "A list of rows with fields"):
//
//     RowKeeper { id: lines; list: page.rows; keyOf: row => row.key }
//     ListView {
//         model: lines.model
//         delegate: Loader {
//             required property int index
//             required property int rowKey
//             readonly property var modelData: lines.entry(rowKey)
//         }
//     }
//
// Each entry has its row, known by a number of its own (`rowKey`), by which the
// row reads it. An entry changed changes what its own row reads, and nothing of
// the others; one added, taken out or moved does so to its row alone. An entry is
// known by what `keyOf` gives of it (its id); without `keyOf`, by its place, what
// is the same before and after a change left aside. An entry is plain data, as
// JSON holds it.

import QtQuick

QtObject {
    id: keeper

    // The entries, plain data; given again whole at each change.
    property var list: []
    // What an entry is known by (`(entry, index) => entry.id`), when it has a name of its own.
    property var keyOf: null
    // What a Repeater or a ListView is given.
    readonly property ListModel model: ListModel {}

    // The rows as they stand: {key, said (the entry as JSON), id (what `keyOf` gave)}, in order.
    property var standing: []
    // Each row's entry, by the row's key. A row on its way out still reads its own.
    property var entries: ({})
    property int made: 0
    property bool keeping: false
    property bool again: false

    // The entry of a row, by its `rowKey`.
    function entry(key) {
        return keeper.entries[key]
    }

    // The old row of each new entry, -1 for none.
    function matched(said, ids) {
        const old = keeper.standing
        if (keeper.keyOf !== null) {
            const at = new Map()
            old.forEach((row, i) => at.set(row.id, (at.get(row.id) || []).concat([i])))
            return ids.map(id => at.has(id) && at.get(id).length > 0 ? at.get(id).shift() : -1)
        }
        let first = 0
        while (first < old.length && first < said.length && old[first].said === said[first])
            ++first
        let last = 0
        while (last < old.length - first && last < said.length - first && old[old.length - 1 - last].said === said[said.length - 1 - last])
            ++last
        return said.map((one, i) => i >= said.length - last ? old.length - (said.length - i) : i < old.length - last ? i : -1)
    }

    function keep() {
        // A row going away says what was typed in it (`editingFinished`), which may give the list again.
        if (keeper.keeping) {
            keeper.again = true
            return
        }
        keeper.keeping = true
        try {
            do {
                keeper.again = false
                keeper.follow(Array.from(keeper.list || []))
            } while (keeper.again)
        } finally {
            keeper.keeping = false
        }
        Qt.callLater(keeper.forget)
    }

    function follow(list) {
        const said = list.map(one => JSON.stringify(one))
        const ids = list.map((one, i) => keeper.keyOf !== null ? String(keeper.keyOf(one, i)) : "")
        const from = keeper.matched(said, ids)
        const entries = Object.assign({}, keeper.entries)
        const next = list.map((one, i) => {
            const was = from[i] >= 0 ? keeper.standing[from[i]] : null
            const key = was !== null ? was.key : ++keeper.made
            // The same entry stays the same object: nothing its row reads changes.
            // A copy of its own: what the owner changes in place in its list reaches the row once given.
            if (was === null || was.said !== said[i])
                entries[key] = JSON.parse(said[i])
            return { key: key, said: said[i], id: ids[i] }
        })
        const staying = new Set(next.map(row => row.key))
        keeper.standing = next
        for (let i = keeper.model.count - 1; i >= 0; --i) {
            if (!staying.has(keeper.model.get(i).rowKey))
                keeper.model.remove(i)
        }
        keeper.entries = entries
        next.forEach((row, i) => {
            for (let at = i; at < keeper.model.count; ++at) {
                if (keeper.model.get(at).rowKey === row.key) {
                    if (at !== i)
                        keeper.model.move(at, i, 1)
                    return
                }
            }
            keeper.model.insert(i, { rowKey: row.key })
        })
    }

    // The entries of the rows gone, once those rows are.
    function forget() {
        const staying = new Set(keeper.standing.map(row => String(row.key)))
        for (const key of Object.keys(keeper.entries)) {
            if (!staying.has(key))
                delete keeper.entries[key]
        }
    }

    onListChanged: keeper.keep()
    onKeyOfChanged: keeper.keep()
}
