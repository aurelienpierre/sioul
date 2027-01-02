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
// known by what `keyOf` gives of it (its id), never by its place there: another
// device's line added above would give each row its neighbour's entry. Without
// `keyOf`, by what it holds: an entry that stays the same keeps its row wherever
// it goes, and those that changed keep theirs in their order. An entry is plain
// data, as JSON holds it.
//
// The row typed in (`FormField`, `FormArea`) is held tighter (`view` says where the
// rows are): it goes on with its own entry, the same or the one changed between the
// same two others, or the one that is what its owner last sent of it (`sent`), written otherwise;
// else with none. Its entry gone, the row goes and `typedGone` gives
// its words, for its owner to keep in sight: never saved over a neighbour.

import QtQuick

QtObject {
    id: keeper

    // The entries, plain data; given again whole at each change.
    property var list: []
    // What an entry is known by (`(entry, index) => entry.id`), when it has a name of its own.
    property var keyOf: null
    // Whose entries they are: another one's are all other rows, whatever they hold.
    property var whose: undefined
    // The Repeater or the ListView that shows the rows.
    property Item view: null
    // What a Repeater or a ListView is given.
    readonly property ListModel model: ListModel {}

    // The rows as they stand: {key, said (the entry as JSON), like (the same, whatever the order
    // of its fields; "" with `keyOf`), id (what `keyOf` gave)}, in order.
    property var standing: []
    // Each row's entry, by the row's key. A row on its way out still reads its own.
    property var entries: ({})
    property int made: 0
    property bool keeping: false
    property bool again: false
    // What a row's owner sent last, {key, words}: its words come back tidied ("2milk", "2 milk"), and
    // typing may have gone on in it since.
    property var sent: null
    // The words of rows gone, not told yet.
    property var untold: []

    // The entry of the row typed in is gone: its words, and the entry as it was.
    signal typedGone(string words, var entry)

    // The entry of a row, by its `rowKey`.
    function entry(key) {
        return keeper.entries[key]
    }

    // An entry with its fields in one order.
    function sorted(value) {
        if (Array.isArray(value))
            return value.map(keeper.sorted)
        if (value === null || typeof value !== "object")
            return value
        const out = {}
        for (const name of Object.keys(value).sort())
            out[name] = keeper.sorted(value[name])
        return out
    }

    // The row that has the keyboard: {at, key, field}; null for none.
    function focused() {
        if (keeper.view === null)
            return null
        const list = typeof keeper.view.itemAtIndex === "function"
        const holder = list ? keeper.view.contentItem : keeper.view.parent
        const field = keeper.view.Window.activeFocusItem
        let row = field
        while (row !== null && row !== undefined && row.parent !== holder)
            row = row.parent
        if (row === null || row === undefined)
            return null
        for (let i = 0; i < keeper.model.count; ++i) {
            if ((list ? keeper.view.itemAtIndex(i) : keeper.view.itemAt(i)) === row)
                return { at: i, key: keeper.model.get(i).rowKey, field: field }
        }
        return null
    }

    // An entry that is a text without its spaces, points nor capitals; "" for any other.
    function bare(words) {
        return typeof words === "string" ? words.toLowerCase().replace(/[\s.,;:]+/g, "") : ""
    }

    // The old row of each new entry, -1 for none; `typed`: the old row typed in, -1 for none.
    function matched(like, ids, typed) {
        const old = keeper.standing
        if (keeper.keyOf !== null) {
            const at = new Map()
            old.forEach((row, i) => at.set(row.id, (at.get(row.id) || []).concat([i])))
            return ids.map(id => at.has(id) && at.get(id).length > 0 ? at.get(id).shift() : -1)
        }
        const from = like.map(() => -1)
        const taken = old.map(() => false)
        const take = (i, j) => {
            from[j] = i
            taken[i] = true
        }
        let first = 0
        while (first < old.length && first < like.length && old[first].like === like[first])
            take(first, first++)
        for (let last = 1; last <= old.length - first && last <= like.length - first && old[old.length - last].like === like[like.length - last]; ++last)
            take(old.length - last, like.length - last)
        // The same entry elsewhere.
        const same = new Map()
        old.forEach((row, i) => {
            if (!taken[i])
                same.set(row.like, (same.get(row.like) || []).concat([i]))
        })
        like.forEach((one, j) => {
            if (from[j] < 0 && same.has(one) && same.get(one).length > 0)
                take(same.get(one).shift(), j)
        })
        // The row typed in: the one entry changed between the same two others, the one that is what
        // was sent of it, or none.
        if (typed >= 0 && !taken[typed]) {
            const before = typed === 0 ? -1 : from.indexOf(typed - 1)
            const after = typed === old.length - 1 ? like.length : from.indexOf(typed + 1)
            if ((typed === 0 || before >= 0) && after === before + 2)
                take(typed, before + 1)
            else if (keeper.sent !== null && keeper.sent.key === old[typed].key && keeper.bare(keeper.sent.words) !== "") {
                const its = like.map((one, j) => j).filter(j => from[j] < 0 && keeper.bare(JSON.parse(like[j])) === keeper.bare(keeper.sent.words))
                if (its.length === 1)
                    take(typed, its[0])
            }
            taken[typed] = true
        }
        // Those changed, in their order.
        let next = 0
        for (let j = 0; j < like.length; ++j) {
            while (next < old.length && taken[next])
                ++next
            if (from[j] < 0 && next < old.length)
                take(next, j)
        }
        return from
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
                keeper.untold = keeper.untold.concat(keeper.follow(Array.from(keeper.list || [])))
            } while (keeper.again)
        } finally {
            keeper.keeping = false
        }
        Qt.callLater(keeper.forget)
        // Once the list is given: what takes the words may give it again, which a binding being
        // worked out would not see.
        if (keeper.untold.length > 0)
            Qt.callLater(keeper.tell)
    }

    function tell() {
        const gone = keeper.untold
        keeper.untold = []
        for (const one of gone)
            keeper.typedGone(one.words, one.entry)
    }

    // Another one's entries: no row of the earlier one's is kept.
    function restart() {
        keeper.standing = []
        keeper.model.clear()
        keeper.keep()
    }

    // The rows made those of `list`; gives the words typed in a row whose entry is gone.
    function follow(list) {
        const at = keeper.focused()
        const kept = at !== null && at.field.kept !== undefined ? at.field.kept : null
        const typing = kept !== null && kept.typing === true && kept.ending !== true
        const said = list.map(one => JSON.stringify(one))
        const like = list.map(one => keeper.keyOf !== null ? "" : JSON.stringify(keeper.sorted(one)))
        const ids = list.map((one, i) => keeper.keyOf !== null ? String(keeper.keyOf(one, i)) : "")
        const from = keeper.matched(like, ids, typing ? at.at : -1)
        const entries = Object.assign({}, keeper.entries)
        const next = list.map((one, i) => {
            const was = from[i] >= 0 ? keeper.standing[from[i]] : null
            const key = was !== null ? was.key : ++keeper.made
            // Given anew even when it is the same: a box ticked and refused, which changes nothing in the
            // list, shows again what the list holds. But not under the caret of a field that does not keep
            // its own words (an hour half typed). A copy of its own: what the owner changes in place in
            // its list reaches the row once given.
            const half = at !== null && at.key === key && kept === null && at.field.cursorPosition !== undefined
            if (was === null || was.said !== said[i] || !half)
                entries[key] = JSON.parse(said[i])
            return { key: key, said: said[i], like: like[i], id: ids[i] }
        })
        const staying = new Set(next.map(row => row.key))
        const gone = typing && !staying.has(at.key) && at.field.text.trim() !== "" ? [{ words: at.field.text, entry: keeper.entries[at.key] }] : []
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
        return gone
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
    onWhoseChanged: keeper.restart()
}
