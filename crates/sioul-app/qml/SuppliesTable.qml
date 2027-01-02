// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Stocks ▸ « Inventaire » (the side cards' design of 23 December 2026, §3;
// docs/supplies.md): one row per supply, one cell per field, grouped by
// category as the page is; every cell changed in place, every field of a
// supply offered as a column (« Colonnes », the owner's precision of 23
// December 2026: no « + » to press per field per item). « Compté » shows in
// pale what Sioul expects; a number typed is a count, as « Recompter… »
// writes it; nothing typed writes nothing. The last row makes a supply, its
// « Compté » its first count, its category and unit those of the row above
// until others are typed. One row is one change, written by the cards' own
// thread (`changeRow`), said in the status line with « Annuler » (Ctrl+Z),
// which takes the row back; past its seconds, ↶ at the row's end does, for as
// long as the table is shown. ✓ in its place writes what was typed, as Enter
// does. On a phone the cells are stacked, two by two.
//
// Its lot: a supply with one lot, or none, says its lot number and its
// expiry on its own line; one with several has a line for each under it, whose
// count is that lot's. What is typed of a lot goes with its row
// (`supplies::write_lot_row` says which lot, and makes it). A domain and a
// project are chosen, never typed: chosen, the row is written at once.
// A lot not opened yet offers « Aujourd'hui » under « Entamé le »: pressed, its
// row is written at once. « Une fois ouvert » is the supply's usual months on its
// own line, and a lot's on a lot's line, the usual one in pale. « Limite » is
// read only: the earlier of the expiry and of the opening day with its months.
//
// One set of widths (`places`), worked out once for the head and every
// row, by what each column holds; what is left over goes to the columns of words.
// When the columns ask for more than the width, the table goes sideways under
// the name and the row's end, which stay. The head stays in sight as the page
// scrolls (`above`).
//
// Keys, no letter among them: Tab and Shift+Tab the next cell and the one
// before; ↑ ↓ the row above or under in the same column; Enter writes the
// row and goes down in the column where the row was begun; Escape gives the
// cell back its value. A code typed in any cell (a hand scanner types it,
// then Enter) is never a count: it goes to its supply's row, the caret in «
// Compté »; unknown, the last row begins with it as its EAN; the words the cell
// held before it stay as they were. Every supply is
// known here by its code (`known`), shown or not: one the page's filters leave
// out is asked of the page (`hiddenAsked`), and never begun again.
//
// A letter typed changes its own row alone: what is typed is kept by the table
// (`pending`), and the row typed in is told (`keep`); no cell is bound to the
// whole of it.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: table

    required property var sioul
    required property var theme
    required property var window
    // The page's groups of supplies, by category (`supplies::page`'s rows).
    property var groups: []
    // The columns shown, by field, in their order; none kept: the usual ones.
    property var columns: []
    // The fields a person made for every supply (`supplyFields`): [{id, name}].
    property var ownFields: []
    // A phone: the cells stacked, two by two.
    property bool narrow: false
    // The domain and the category a new supply takes: those the page is filtered on.
    property string freshArea: ""
    property string freshCategory: ""
    // The projects a supply may name: [{id, title}].
    property var projects: []
    // Every supply with a code, shown by the page's filters or not: [{id, name, ean, archived}].
    property var known: []
    // How far the page has scrolled past the table's top: the head stays in sight.
    property real above: 0

    // How high the head stands over the rows; 0 on a phone.
    readonly property real headHeight: heads.visible ? heads.height : 0

    // « Colonnes » asked from the table itself, under `item`.
    signal columnsAsked(Item item)
    // A cell reached by a key, to bring into the page's view.
    signal reached(Item item)
    // The code of a supply that is not shown was read (an entry of `known`): the page shows it.
    signal hiddenAsked(var supply)
    // A medicine's code no supply has: the page asks which medicine it is (its own list, with
    // Health on), or gives it back (`beginWith`).
    signal medicineCode(string code)

    // The columns as they open (design §3.1).
    readonly property var usualColumns: ["name", "category", "area", "counted", "batch", "expiry", "opened", "keeps_months", "limit", "low_at", "unit", "packaging", "ean", "buy", "buy_vat"]
    // What a lot says (`[[supply.item]]`), not its supply.
    readonly property var lotFields: ["batch", "expiry", "in", "order", "opened", "limit"]
    // Every field of a supply a column may show: each one agents write (`sheets`' SUPPLY),
    // « Compté » for the count, its lot's, and the person's own fields. `head`: its name over
    // the column, when shorter. `least`, `most`: its room in digits, by what it holds; `grow`: its
    // part of what is left over. A number stands at the right, a code and words at the left.
    readonly property var fixedColumns: [
        { field: "name", word: "supplies-field-name", kind: "text", least: 20, most: 36, grow: 3 },
        { field: "category", word: "supplies-field-category", kind: "text", least: 10, most: 20, grow: 1 },
        { field: "area", word: "view-filter-areas", kind: "choice", least: 11, most: 20, grow: 0.5 },
        { field: "counted", word: "supplies-counted", kind: "number", least: 7, most: 16, grow: 0 },
        { field: "batch", word: "supplies-col-batch", kind: "text", least: 10, most: 16, grow: 0.5 },
        { field: "expiry", word: "supplies-col-expiry", kind: "day", least: 10, most: 10, grow: 0 },
        { field: "opened", word: "supplies-col-opened", kind: "day", least: 12, most: 12, grow: 0 },
        { field: "keeps_months", word: "supplies-col-keeps", kind: "text", least: 8, most: 16, grow: 0 },
        { field: "limit", word: "supplies-col-limit", kind: "day", least: 10, most: 10, grow: 0 },
        { field: "place", word: "supplies-field-place", kind: "text", least: 10, most: 20, grow: 0.5 },
        { field: "low_at", word: "supplies-field-low-at", kind: "number", least: 5, most: 8, grow: 0 },
        { field: "unit", word: "supplies-field-unit", kind: "text", least: 7, most: 12, grow: 0 },
        { field: "packaging", word: "supplies-field-packaging", kind: "text", least: 10, most: 22, grow: 1 },
        { field: "per_pack", word: "supplies-field-per-pack", kind: "number", least: 5, most: 8, grow: 0 },
        { field: "ean", word: "supplies-field-ean", kind: "code", least: 14, most: 14, grow: 0 },
        { field: "buy", word: "supplies-field-buy-before-vat", head: "supplies-col-buy", kind: "number", least: 7, most: 10, grow: 0 },
        { field: "buy_vat", word: "supplies-field-buy-vat", head: "supplies-col-buy-vat", kind: "number", least: 7, most: 10, grow: 0 },
        { field: "sell", word: "supplies-field-sell", head: "supplies-col-sell", kind: "number", least: 7, most: 10, grow: 0 },
        { field: "bought_by", word: "supplies-field-bought-by", head: "supplies-col-bought-by", kind: "number", least: 7, most: 10, grow: 0 },
        { field: "reference", word: "supplies-field-reference", head: "supplies-col-reference", kind: "text", least: 10, most: 18, grow: 0.5 },
        { field: "sku", word: "supplies-field-sku", head: "supplies-col-sku", kind: "text", least: 10, most: 18, grow: 0.5 },
        { field: "link", word: "supplies-field-link", kind: "text", least: 14, most: 24, grow: 1 },
        { field: "project", word: "thing-supply-project", kind: "choice", least: 12, most: 24, grow: 0.5 },
        { field: "in", word: "supplies-item-in-label", kind: "day", least: 10, most: 10, grow: 0 },
        { field: "order", word: "supplies-item-order", kind: "text", least: 10, most: 20, grow: 0.5 },
        { field: "note", word: "supplies-field-note", kind: "text", least: 16, most: 30, grow: 2 }
    ]
    readonly property var allColumns: table.fixedColumns.map(c => Object.assign({}, c, { word: table.sioul.text(c.word), head: table.sioul.text(c.head || c.word) })).concat((table.ownFields || []).map(f => {
        const number = f.kind === "number" || f.kind === "amount"
        return { field: "fields." + f.id, word: f.name, head: f.name, kind: number ? "number" : "text", least: number ? 7 : 10, most: 20, grow: number ? 0 : 0.5 }
    }))
    readonly property var shownColumns: {
        // Its name always first: a row is read by it.
        const wanted = ["name"].concat((table.columns || []).length > 0 ? table.columns : table.usualColumns)
        return table.allColumns.filter(c => wanted.indexOf(c.field) >= 0)
    }
    // Whether a lot has a cell here: without one, a supply keeps one line.
    readonly property bool lotsShown: table.shownColumns.some(c => table.lotFields.indexOf(c.field) >= 0)
    // The rows in the order shown, the last one new: each supply's, then one a lot when it has
    // several that hold something (`lot`, and the rank `at`).
    readonly property var rows: {
        const out = []
        let last = null
        for (const group of table.groups || []) {
            for (const supply of group.supplies || []) {
                last = supply
                const lots = supply.lots || []
                out.push(Object.assign({}, supply, { group: group.category }))
                if (table.lotsShown && lots.length > 1)
                    lots.forEach((lot, at) => out.push({ id: supply.id, name: supply.name, unit: supply.unit, usual: supply.keeps_months || "", lot: lot, at: at + 1, of: lots.length }))
            }
        }
        for (const row of table.sentNew)
            out.push(row)
        out.push({ id: "", name: "", category: last ? last.category : table.freshCategory, unit: last ? last.unit : "", area: table.freshArea, lots: [], fresh: true })
        return out
    }

    // Every row has its place from the start, as high as the first one; its cells are made a
    // screenful at once, then a few rows at a time, those in sight first, so that hundreds of
    // supplies never hold the window. `near`: the rows asked for before their turn, from and to.
    // The last row is there from the start.
    property int made: 30
    property var near: ({ from: 0, to: 0 })
    // How high a row stands: the first made.
    readonly property real rowHeight: supplyRows.count > 0 && supplyRows.itemAt(0) && supplyRows.itemAt(0).item ? supplyRows.itemAt(0).item.implicitHeight : 36
    function isMade(index) {
        const shell = supplyRows.itemAt(index)
        return !!shell && shell.item !== null
    }
    function makeMore() {
        const first = Math.max(0, Math.floor(table.above / (table.rowHeight + body.spacing)) - 2)
        for (let at = first; at < Math.min(first + 14, table.rows.length); ++at) {
            if (!table.isMade(at)) {
                table.near = { from: at, to: at + 10 }
                return
            }
        }
        table.made += 10
    }
    Timer {
        interval: 30
        repeat: true
        running: table.visible && table.made < table.rows.length
        onTriggered: table.makeMore()
    }

    // ---------------------------------------------------------------- the widths

    // Between two columns, and the row's end: room for its two buttons, kept on every row.
    readonly property int between: 4
    readonly property int endWidth: 76
    Label {
        id: probe

        visible: false
    }
    FontMetrics {
        id: letters

        font: probe.font
    }

    // How high a field of a row stands, the room around it for a finger included.
    readonly property real cellHeight: table.theme.rowHeight(letters.height, 0) + (table.theme.touch === true ? 12 : 0)
    // A head's words stand over its cells' words, as far in as a field's.
    readonly property int headSide: 8

    // The least width that shows a column's head whole on two lines.
    function headRoom(words) {
        const parts = String(words).split(" ")
        let best = letters.advanceWidth(words)
        for (let cut = 1; cut < parts.length; ++cut)
            best = Math.min(best, Math.max(letters.advanceWidth(parts.slice(0, cut).join(" ")), letters.advanceWidth(parts.slice(cut).join(" "))))
        return Math.ceil(best) + 2 + 2 * table.headSide
    }
    // What each column asks: what its cells hold, between its least and its most, and its head whole.
    // Read from the rows as they are kept, never from what is being typed: no column moves under it.
    readonly property var asked: {
        if (table.narrow)
            return []
        const digit = letters.advanceWidth("0")
        return table.shownColumns.map(column => {
            // A field's 8 points each side and its frame; a choice's arrow beside its words.
            const around = column.kind === "choice" ? 38 : 20
            let widest = 0
            const most = column.most * digit
            for (const row of table.rows) {
                const words = column.kind === "choice" ? (row.lot ? "" : table.choiceText(row, column.field, table.valueOf(row, column.field))) : table.valueOf(row, column.field) || table.paleOf(row, column.field)
                if (words !== "" && widest < most)
                    widest = Math.max(widest, letters.advanceWidth(words))
            }
            const head = table.headRoom(column.head)
            return {
                least: Math.ceil(Math.max(head, around + column.least * digit)),
                whole: Math.ceil(Math.max(head, around + Math.max(column.least * digit, Math.min(widest, most))))
            }
        })
    }
    // The widths of the columns. Room left over goes to those of words; a little too much is taken
    // from the longest, down to their least; far too much, the table goes sideways, its name on
    // no more than a third of the page.
    readonly property var widths: {
        const sum = list => list.reduce((a, b) => a + b, 0)
        const whole = table.asked.map(a => a.whole)
        const least = table.asked.map(a => a.least)
        if (whole.length === 0 || table.narrow)
            return whole
        const room = table.width - table.endWidth - whole.length * table.between
        const over = sum(whole) - room
        if (over <= 0) {
            const parts = sum(table.shownColumns.map(c => c.grow))
            const grown = whole.map((w, i) => w + Math.floor(-over * table.shownColumns[i].grow / parts))
            grown[0] += Math.floor(room - sum(grown))
            return grown
        }
        const spare = sum(whole) - sum(least)
        if (over <= spare) {
            const less = whole.map((w, i) => w - Math.ceil(over * (w - least[i]) / spare))
            less[0] += Math.floor(room - sum(less))
            return less
        }
        whole[0] = Math.max(least[0], Math.min(whole[0], Math.floor(table.width / 3)))
        return whole
    }
    readonly property real wanted: table.narrow ? table.width : table.widths.reduce((a, b) => a + b, 0) + table.widths.length * table.between + table.endWidth
    readonly property bool sideways: !table.narrow && table.wanted > table.width + 1
    // Where a column begins, before the table goes sideways.
    function leftOf(at) {
        return table.widths.slice(0, at).reduce((a, b) => a + b, 0) + at * table.between
    }

    // Each cell by "key:field" (its row's key, `keyOf`), to move the caret (↑ ↓, Enter).
    property var cells: ({})
    // Each row made, by its key, to tell it what it holds (`keep`).
    readonly property var lines: ({})
    // What each row was begun with (its first cell typed in), by the row's key: Enter goes down
    // there; forgotten once the row is written.
    readonly property var begun: ({})
    property int tokens: 0
    // What was typed in each row, by the row's key (`keyOf`): {typed:
    // {field: text}, « Compté » among them; sent: what its order took, {field: text}, and its
    // `token`, until its own answer; lot: the lot its words are about; chosen, also: a choice
    // made meanwhile; awaited: a lot just begun, until the rows show it}. Changed in place, by `keep` alone, which tells the row. Kept here, never in the rows:
    // each row written says the supplies changed, the page reads them again, and what was typed in the next one
    // stays. A row sent shows what it sent until its own answer (`thingWritten`): Enter on it does nothing
    // meanwhile, never a second supply (review 36 R36-3); refused, Enter sends it again (R34-9);
    // written, it is the row's own, and what was typed since waits for Enter. A reload
    // drops nothing (R36-4).
    readonly property var pending: ({})
    // New supplies sent and not answered yet, or refused, each a row of its own above the last one,
    // which is empty again at once (`sentAs`: its key). Its supply made, the row goes, and what was
    // typed in it meanwhile is that supply's.
    property var sentNew: []
    // The cell to take the caret once the page shows its supply: {key, field}; null for none.
    property var toTake: null
    // How many rows hold words not written yet; raised at each change of them: `turns`.
    property int typedRows: 0
    property int turns: 0
    // Words typed for a lot that is no longer there, never written for another: [{name, words}].
    property var lost: []
    // What each row written since the table is shown did, by its supply's id, the latest last:
    // {id: [done]} (`thingWritten`'s `done`). ↶ at its end puts the latest back.
    property var written: ({})
    // The cell with the caret, {key, field, at}: given back to it when the cells are made anew,
    // forgotten once the caret leaves the table.
    property var caret: ({})

    spacing: 4

    // A row's key: its supply's id, with its lot's on a lot's line; "new" for the last row, and
    // "new:…" for one sent.
    function keyOf(row) {
        return !row || row.fresh ? row && row.sentAs || "new" : row.lot ? row.id + "/" + row.lot.id : row.id
    }

    function isNew(key) {
        return key === "new" || key.startsWith("new:")
    }

    // Where a row is in the table, by its key.
    function placeOf(key) {
        return table.rows.findIndex(r => table.keyOf(r) === key)
    }

    // The lot a row's cells say: its own line's, or its supply's only one.
    function lotOf(row) {
        return row.lot || ((row.lots || []).length === 1 ? row.lots[0] : null)
    }

    // What a cell is: typed in, chosen in, or only read: a lot's line says its lot alone, and its
    // supply's line leaves its lots to theirs.
    function wayOf(row, column) {
        if (column.field === "limit")
            return "read"
        if (column.field === "keeps_months")
            return !row.lot && table.ownKeeps(row) !== "" ? "read" : "type"
        const ofLot = table.lotFields.indexOf(column.field) >= 0
        if (row.lot ? !ofLot && column.field !== "counted" : ofLot && (row.lots || []).length > 1)
            return "read"
        return column.kind === "choice" ? "choose" : "type"
    }

    // The months a supply's only lot says for itself, which are not its supply's; "" for none.
    function ownKeeps(row) {
        return (row.lots || []).length === 1 ? row.lots[0].keeps_months || "" : ""
    }

    // What a cell only read says: a lot's line its supply's name; its supply's, how many lots and the nearest date.
    function readOf(row, field) {
        if (field === "limit")
            return table.shownDay(row.lot ? row.lot.limit : row.expiry)
        if (row.lot)
            return field === "name" ? "↳ " + row.name : ""
        if (field === "keeps_months")
            return table.sioul.textWith("supplies-keeps-of-lot", "months", table.ownKeeps(row))
        if (field === "batch")
            return table.sioul.textCounted("supplies-lots", row.lots.length)
        if (field === "expiry")
            return table.shownDay(row.lots.map(l => l.expiry || "").filter(d => d !== "").sort()[0])
        return ""
    }

    // A day as the table shows it, and as it is typed back: 31/10/2026.
    function shownDay(iso) {
        const parts = String(iso || "").split("-")
        return parts.length === 3 ? parts[2] + "/" + parts[1] + "/" + parts[0] : ""
    }

    // What a row holds that is not written yet (`pending`), null for nothing.
    function keptOf(row) {
        return table.pending[table.keyOf(row)] || null
    }

    // What a cell shows: what was typed in it, else what its order took, else its value.
    function wordsIn(kept, field, value) {
        if (kept !== null && kept.typed[field] !== undefined)
            return kept.typed[field]
        return kept !== null && kept.sent && kept.sent[field] !== undefined ? kept.sent[field] : value
    }
    function shownOf(row, field) {
        return table.wordsIn(table.keptOf(row), field, table.valueOf(row, field))
    }

    function ofLot(words) {
        return Object.keys(words || {}).filter(f => table.lotFields.indexOf(f) >= 0)
    }

    // What a row holds kept until it is written, and the row told; nothing typed and no order on
    // its way, nothing kept.
    function keep(key, kept) {
        if (kept !== null && Object.keys(kept.typed).length === 0 && !kept.token)
            kept = null
        if (kept === null)
            delete table.pending[key]
        else
            table.pending[key] = kept
        table.typedRows = Object.keys(table.pending).length
        table.turns += 1
        if (table.lines[key])
            table.lines[key].kept = kept
    }

    // Words typed in a cell, or a choice made there: kept, but those the row holds already.
    // The first typed of a lot say which one they are about: the lot the row shows then.
    function type(row, field, words) {
        const was = table.keptOf(row) || { typed: ({}) }
        const typed = Object.assign({}, was.typed)
        if (words === (was.sent && was.sent[field] !== undefined ? was.sent[field] : table.valueOf(row, field)))
            delete typed[field]
        else
            typed[field] = words
        const about = table.ofLot(typed).length > 0 || table.ofLot(was.sent).length > 0
        table.keep(table.keyOf(row), Object.assign({}, was, { typed: typed, lot: !about ? undefined : was.lot !== undefined ? was.lot : table.lotAsked(row) }))
    }

    // A cell given back its value: what was typed in it forgotten.
    function forget(row, field) {
        const was = table.keptOf(row)
        if (was === null)
            return
        const typed = Object.assign({}, was.typed)
        delete typed[field]
        table.keep(table.keyOf(row), Object.assign({}, was, { typed: typed }))
    }

    // Whether a row's order is on its way: sent, its answer not come yet.
    function waiting(row) {
        const kept = table.keptOf(row)
        return kept !== null && !!kept.token
    }

    // The lots changed under words typed of one (a count on another device, a task's use): the
    // words go to the line that shows that lot now, the caret with them; its lot gone, they are
    // said above the rows, never written for the lot that took its place.
    function follow() {
        // What a lot's line wrote is put back from its supply's once that line is gone.
        for (const key of Object.keys(table.written)) {
            const id = key.split("/")[0]
            if (id !== key && table.placeOf(key) < 0 && table.placeOf(id) >= 0) {
                const all = (table.written[id] || []).concat(table.written[key])
                table.keepWritten(key, [])
                table.keepWritten(id, all.sort((a, b) => table.turnOf(a) - table.turnOf(b)))
            }
        }
        for (const key of Object.keys(table.pending)) {
            const kept = table.pending[key]
            const at = key.indexOf("/")
            const id = at < 0 ? key : key.slice(0, at)
            // On its way: looked at again at its answer. Left out by the filters: as it was once back.
            const own = table.isNew(key) || kept.token ? undefined : table.rows.find(r => r.id === id && !r.lot)
            if (!own || !table.lotsShown)
                continue
            const lots = own.lots || []
            const lot = at < 0 ? kept.lot : key.slice(at + 1)
            const fields = at < 0 ? table.ofLot(kept.typed) : Object.keys(kept.typed)
            // Just begun: the rows that show it are not read yet.
            if (kept.awaited && kept.awaited === lot) {
                if (!lots.some(l => l.id === lot))
                    continue
                kept.awaited = ""
            }
            const there = lots.some(l => l.id === lot)
            // A lot's own months have no cell on its supply's line, where they would be its usual ones.
            const placed = field => field !== "keeps_months" || at < 0 || lots.length > 1
            const to = lots.length > 1 ? id + "/" + lot : id
            if (fields.length === 0 || (at < 0 && lot === "" && lots.length === 0) || (there && to === key))
                continue
            const typed = Object.assign({}, kept.typed)
            const other = table.pending[to] || { typed: ({}) }
            const moved = Object.assign({}, other.typed)
            const gone = []
            for (const field of fields) {
                if (there && placed(field) && moved[field] === undefined)
                    moved[field] = typed[field]
                else
                    gone.push(field)
                delete typed[field]
            }
            const caret = table.caret.key === key && fields.indexOf(table.caret.field) >= 0 ? table.caret.field : ""
            table.keep(key, Object.assign({}, kept, { typed: typed, lot: undefined }))
            if (there)
                table.keep(to, Object.assign({}, other, { typed: moved, lot: lot }))
            if (gone.length > 0)
                table.lost = table.lost.concat([{ name: own.name, words: gone.map(f => (table.allColumns.find(c => c.field === f) || { word: f }).word + " " + kept.typed[f]).join(" · ") }])
            if (caret === "")
                continue
            if (there && gone.indexOf(caret) < 0) {
                Qt.callLater(() => table.focusCell(table.placeOf(to), caret))
            } else if (table.cells[key + ":" + caret]) {
                // What is typed next would go to the other lot.
                table.cells[key + ":" + caret].focus = false
            }
        }
    }
    onRowsChanged: {
        table.follow()
        // The caret went elsewhere meanwhile: it stays there.
        if (table.toTake !== null && (table.caret.key || "") !== "" && table.caret.key !== table.toTake.from)
            table.toTake = null
        if (table.toTake !== null && table.placeOf(table.toTake.key) >= 0) {
            const to = table.toTake
            table.toTake = null
            Qt.callLater(() => table.focusCell(table.placeOf(to.key), to.field))
        }
    }

    // A new supply sent is made, `id`: its row goes, the words typed in it since and the caret to
    // that supply's. `begun`: the lot its order began.
    function newMade(key, id, begun) {
        const was = table.pending[key]
        const caret = table.caret.key === key ? table.caret.field : ""
        table.keep(key, null)
        if (id !== "" && Object.keys(was.typed).length > 0) {
            const other = table.pending[id] || { typed: ({}) }
            const typed = Object.assign({}, was.typed, other.typed)
            table.keep(id, Object.assign({}, other, { typed: typed }, table.ofLot(typed).length > 0 && other.lot === undefined ? { lot: begun, awaited: begun } : {}))
        }
        if (caret !== "")
            table.toTake = { key: id, field: caret, from: key }
        table.sentNew = table.sentNew.filter(r => r.sentAs !== key)
    }
    // A new supply refused, then emptied: its row goes once the caret left it.
    function dropEmptied() {
        const staying = table.sentNew.filter(r => table.pending[r.sentAs] !== undefined || table.caret.key === r.sentAs)
        if (staying.length < table.sentNew.length)
            table.sentNew = staying
    }

    // A row's own answer (`thingWritten`, by its token): refused, its typing stays to send again;
    // written, it is the row's now, unless typed again since, which waits for Enter.
    function answered(token, answer) {
        let said = {}
        try {
            said = JSON.parse(answer || "{}")
        } catch (e) {
            said = {}
        }
        // A row put back, by ↶ or by « Annuler »: no longer offered.
        if (!token && said.taken && (said.problem || "") === "") {
            for (const key of Object.keys(table.written))
                if (table.written[key].some(d => d.token === said.taken))
                    table.keepWritten(key, table.written[key].filter(d => d.token !== said.taken))
        }
        if (!token)
            return
        const key = Object.keys(table.pending).find(k => table.pending[k].token === token)
        if (key === undefined)
            return
        if ((said.problem || "") === "" && said.done && said.done.id) {
            const its = table.isNew(key) ? said.done.id : key
            table.keepWritten(its, (table.written[its] || []).concat([said.done]))
        }
        const was = table.pending[key]
        if ((said.problem || "") !== "") {
            table.keep(key, { typed: Object.assign({}, was.sent, was.typed), lot: was.lot })
        } else if (table.isNew(key)) {
            table.newMade(key, said.done && said.done.id || said.id || "", said.done && said.done.lot ? said.done.lot.item || "" : "")
        } else {
            // Words typed meanwhile of a lot this order began are about that lot, known by its id now.
            const begun = was.lot === "" && said.done && said.done.lot ? said.done.lot.item || "" : ""
            table.keep(key, { typed: was.typed, lot: table.ofLot(was.typed).length > 0 ? begun || was.lot : undefined, awaited: begun })
            // A choice is written at once: one made meanwhile, now.
            if (was.chosen || was.also)
                table.sendRow(key, was.also)
        }
        table.follow()
    }

    Connections {
        target: table.sioul
        ignoreUnknownSignals: true
        function onThingWritten(token, answer) {
            table.answered(token, answer)
        }
    }

    // The turn of an order among those this table sent, by its token ("row-12-…").
    function turnOf(done) {
        return Number(String(done.token || "").split("-")[1]) || 0
    }

    function keepWritten(id, list) {
        const written = Object.assign({}, table.written)
        if (list.length > 0)
            written[id] = list
        else
            delete written[id]
        table.written = written
    }

    // ↶ at a row's end: the latest it wrote put back as it was.
    function takeBack(row) {
        const list = table.written[table.keyOf(row)] || []
        if (list.length > 0)
            table.sioul.takeRowBack(JSON.stringify(list[list.length - 1]))
    }

    // The caret left the table (another control, another page): no cell takes it back.
    function forgetCaret() {
        for (const key of Object.keys(table.cells))
            if (table.cells[key] && table.cells[key].activeFocus)
                return
        table.caret = ({})
        table.dropEmptied()
    }

    // A cell's value as the row holds it: its own field (`fields.<id>`); « Compté » and a new row's empty.
    function valueOf(row, field) {
        if (row.fresh)
            return field === "area" ? row.area || "" : ""
        if (field === "counted" || field === "limit")
            return ""
        if (field === "keeps_months")
            return (row.lot ? row.lot.keeps_months : row.keeps_months) || ""
        if (table.lotFields.indexOf(field) >= 0) {
            const lot = table.lotOf(row)
            const said = lot ? lot[field] || "" : ""
            return field === "expiry" || field === "in" || field === "opened" ? table.shownDay(said) : said
        }
        if (field.startsWith("fields."))
            return row.fields && row.fields[field.slice(7)] !== undefined && row.fields[field.slice(7)] !== null ? String(row.fields[field.slice(7)]) : ""
        const value = row[field]
        return value === undefined || value === null ? "" : String(value)
    }

    // What a cell shows in pale: what Sioul expects to count; a new row's category and unit, the row above's.
    function paleOf(row, field) {
        if (field === "counted")
            return row.fresh ? "" : row.lot ? row.lot.quantity_text || "" : row.stock_text || ""
        if (row.fresh && (field === "category" || field === "unit"))
            return row[field] || ""
        if (row.lot && field === "keeps_months")
            return row.usual || ""
        return ""
    }

    // Whether a row offers « Aujourd'hui » for its lot, not opened yet and nothing typed there.
    function opens(row, shown) {
        return shown === "" && table.lotOf(row) !== null
    }
    // One press: its lot opened today, its row written at once, as a choice is.
    function openToday(key) {
        table.choose(key, "opened", Qt.formatDate(new Date(), "dd/MM/yyyy"))
    }

    // Whether a cell's words may be a number that reads as a code, and is none.
    function mayHold(field) {
        return ["batch", "ean", "note", "link", "reference", "sku", "order", "place"].indexOf(field) >= 0 || field.startsWith("fields.")
    }
    // The code typed last in a cell that held words (ScannedCode.qml); "" for none. In words
    // that may hold such a number, only a code a supply has.
    function codeTyped(typing, field) {
        return scanned.last(typing, table.mayHold(field), code => table.ownerOf(code) !== null)
    }
    ScannedCode {
        id: scanned
    }
    function isCode(text) {
        return scanned.isCode(text)
    }

    // The row of the supply that has a code; -1 for none.
    function rowOfCode(code) {
        return table.rows.findIndex(r => !r.fresh && !r.lot && scanned.same(r.ean, code))
    }
    // The supply that has a code, shown or not; null for none.
    function ownerOf(code) {
        const at = table.rowOfCode(code)
        return at >= 0 ? table.rows[at] : (table.known || []).find(s => scanned.same(s.ean, code)) || null
    }

    // The row of a new supply sent that has a code, `but` aside; null for none.
    function sentWith(code, but) {
        return table.sentNew.find(r => r.sentAs !== but && scanned.same(table.shownOf(r, "ean"), code)) || null
    }

    // A code typed in a cell: the caret to its supply's « Compté » (its name when « Compté »
    // is not shown), the page asked to show it first when its filters leave it out; unknown, the
    // last row begins with it as its EAN.
    function toCode(code) {
        const owner = table.ownerOf(code)
        if (owner !== null) {
            if (table.rowOfCode(code) < 0)
                table.hiddenAsked(owner)
            const at = table.rowOfCode(code)
            if (at >= 0)
                table.focusCell(at, table.shownColumns.some(c => c.field === "counted") ? "counted" : "name")
            return
        }
        // A new supply sent or refused has it: that row, never a second one.
        const sent = table.sentWith(code, "")
        if (sent !== null) {
            table.focusCell(table.placeOf(sent.sentAs), "name")
            return
        }
        const digits = String(code).replace(/\s/g, "")
        if (scanned.isMedicine(digits))
            table.medicineCode(digits)
        else
            table.beginWith(digits)
    }
    // The last row begun with a code.
    function beginWith(code) {
        const last = table.rows.length - 1
        table.type(table.rows[last], "ean", code)
        table.focusCell(last, "name")
    }

    function cellAt(index, field) {
        return table.cells[table.keyOf(table.rows[index]) + ":" + field] || null
    }

    // The caret to the cell of `field` in row `index`; when that row has none there (a lot's
    // line, a supply whose lots have theirs), to the next row that has, going by `step`.
    function focusCell(index, field, step) {
        let at = Math.max(0, Math.min(table.rows.length - 1, index))
        // A row not made yet: made now, with a screenful about it; the others at their turn.
        const made = () => {
            if (!table.isMade(at))
                table.near = { from: at - 25, to: at + 25 }
        }
        made()
        let cell = table.cellAt(at, field)
        while (!cell && step && at + step >= 0 && at + step < table.rows.length) {
            at += step
            made()
            cell = table.cellAt(at, field)
        }
        if (cell)
            cell.forceActiveFocus()
    }

    // A cell reached by a key brought into view: sideways here, up and down by the page.
    function showCell(cell, column) {
        if (table.sideways && column > 0) {
            const start = table.leftOf(column) - table.leftOf(1)
            const room = table.width - table.leftOf(1) - table.endWidth - table.between
            if (start < side.contentX)
                side.contentX = start
            else if (start + table.widths[column] > side.contentX + room)
                side.contentX = Math.min(start, start + table.widths[column] - room)
        }
        table.reached(cell)
    }

    // One row written: the cells changed and the count typed, one order (`changeRow`); a row
    // with nothing typed writes nothing. A new row needs its name: its category and unit,
    // when not typed, are those shown in pale.
    // `lot`: the lot its words are about. `also`: the supplies, by id, that take its domain with it.
    // The order's token, "" when nothing was written.
    function writeRow(row, typed, lot, also) {
        const count = (typed.counted || "").trim()
        const fields = Object.assign({}, typed)
        delete fields.counted
        if (row.fresh) {
            if ((fields.name || "").trim() === "")
                return ""
            for (const field of ["category", "unit"])
                if (fields[field] === undefined && (row[field] || "") !== "")
                    fields[field] = row[field]
            if (fields.area === undefined && (row.area || "") !== "")
                fields.area = row.area
        }
        if (Object.keys(fields).length === 0 && count === "")
            return ""
        // None in stock as they were typed: they begin one, or are refused if one came in since.
        const item = lot === undefined ? table.lotAsked(row) : lot
        const about = { item: item, own_line: !!row.lot }
        if (item === "" && !row.fresh)
            about.begins = true
        // A field of the person's own goes in « fields » as {id: value}, the others kept.
        const sent = {}
        for (const field of Object.keys(fields)) {
            if (table.lotFields.indexOf(field) >= 0 || (row.lot && field === "keeps_months")) {
                sent.lot = sent.lot || about
                sent.lot[field] = fields[field]
            } else if (field.startsWith("fields.")) {
                sent.fields = Object.assign({}, row.fields || {}, sent.fields || {})
                sent.fields[field.slice(7)] = fields[field]
            } else {
                sent[field] = fields[field]
            }
        }
        // On a lot's own line, a count is that lot's.
        if (row.lot && !sent.lot)
            sent.lot = about
        if (also && also.length > 0)
            sent.also = also
        table.tokens += 1
        const token = "row-" + table.tokens + "-" + Date.now()
        table.sioul.changeRow(token, row.id || "", JSON.stringify(sent), count)
        return token
    }

    // Which lot a row shows, by id; "" for none.
    function lotAsked(row) {
        const lot = table.lotOf(row)
        return lot ? lot.id : ""
    }

    // A row sent, by its key: what was typed in it then belongs to the list. Whether the caret
    // went elsewhere: the last row's code is a supply's already, which is shown in its place.
    function sendRow(key, also) {
        const row = table.rows.find(r => table.keyOf(r) === key)
        if (!row)
            return false
        const kept = table.keptOf(row) || { typed: ({}) }
        const asked = also && also.length > 0
        const typed = Object.assign({}, kept.typed)
        if (asked && typed.area === undefined)
            typed.area = table.shownOf(row, "area")
        // Its order on its way: nothing again until its answer.
        if (kept.token) {
            if (asked)
                table.keep(key, Object.assign({}, kept, { typed: typed, also: also }))
            return false
        }
        if (row.fresh && (typed.name || "").trim() !== "" && (typed.ean || "") !== "") {
            const owner = table.ownerOf(typed.ean)
            if (owner !== null) {
                table.toCode(typed.ean)
                table.sioul.status = table.sioul.textWith("supplies-code-taken", "what", owner.name)
                return true
            }
            const sent = table.sentWith(typed.ean, key)
            if (sent !== null) {
                table.toCode(typed.ean)
                table.sioul.status = table.sioul.textWith("supplies-code-taken", "what", table.shownOf(sent, "name"))
                return true
            }
        }
        const token = table.writeRow(row, typed, kept.lot, also)
        if (token === "")
            return false
        delete table.begun[key]
        const now = { typed: ({}), sent: typed, token: token, lot: kept.lot }
        if (key !== "new") {
            table.keep(key, now)
            return false
        }
        // Its words go on in a row of its own, and the last one is ready for the next supply.
        const own = "new:" + token
        table.keep(own, now)
        table.sentNew = table.sentNew.concat([Object.assign({}, row, { sentAs: own })])
        table.keep("new", null)
        return false
    }

    // ---------------------------------------------------------------- what is chosen

    readonly property var areaIds: ["work", "admin", "household", "leisure"]
    // What a cell that is chosen in says: its domains, or its project's title.
    function choiceText(row, field, value) {
        if (field === "area")
            return table.areaIds.filter(a => value.split("+").indexOf(a) >= 0).map(a => table.sioul.text("area-filter-" + a)).join(" · ")
        const named = (table.projects || []).find(p => p.id === value)
        return named ? named.title : value === row.project ? row.project_title || value : value
    }
    // The supplies shown with this one, of its category, that say no domain: those its own can be given to.
    function unsaidBeside(row) {
        const group = row && !row.fresh && !row.lot ? (table.groups || []).find(g => g.category === row.group) : null
        return group ? group.supplies.filter(s => s.id !== row.id && (s.area || "") === "").map(s => s.id) : []
    }
    // A choice made in a row: kept as what is typed in it, and the row written at once; the last
    // row waits for its name.
    function choose(key, field, value) {
        const row = table.rows.find(r => table.keyOf(r) === key)
        if (!row)
            return
        table.type(row, field, value)
        if (row.fresh)
            return
        if (table.waiting(row))
            table.keep(key, Object.assign({}, table.keptOf(row), { chosen: true }))
        else
            table.sendRow(key)
    }
    function openChoices(cell, key, field) {
        const menu = choices.now()
        menu.key = key
        menu.field = field
        menu.popup(cell, 0, cell.height)
        return menu
    }
    Later {
        id: choices

        sourceComponent: Component {
            SioulMenu {
                id: menu

                objectName: "inventoryChoices"
                property string key: ""
                property string field: ""
                readonly property var row: table.rows.find(r => table.keyOf(r) === menu.key) || null
                readonly property var ticked: menu.row && table.turns >= 0 ? table.shownOf(menu.row, menu.field).split("+") : []
                readonly property var unsaid: menu.field === "area" ? table.unsaidBeside(menu.row) : []

                Repeater {
                    model: menu.field === "area" ? table.areaIds.map(a => ({ id: a, title: table.sioul.text("area-" + a) })) : [{ id: "", title: table.sioul.text("supplies-choice-none") }].concat(table.projects || [])

                    delegate: MenuItem {
                        id: line

                        required property var modelData

                        objectName: "inventoryChoice:" + line.modelData.id
                        text: table.theme.plain(line.modelData.title)
                        checkable: true
                        checked: menu.field === "area" ? menu.ticked.indexOf(line.modelData.id) >= 0 : menu.ticked.join("+") === line.modelData.id
                        onTriggered: {
                            const on = line.checked
                            line.checked = Qt.binding(() => menu.field === "area" ? menu.ticked.indexOf(line.modelData.id) >= 0 : menu.ticked.join("+") === line.modelData.id)
                            if (menu.field === "area")
                                table.choose(menu.key, "area", table.areaIds.filter(a => a === line.modelData.id ? on : menu.ticked.indexOf(a) >= 0).join("+"))
                            else
                                table.choose(menu.key, menu.field, line.modelData.id)
                        }
                    }
                }
                // The same domain for those of its category that say none, in one change.
                MenuItem {
                    objectName: "inventoryAreaAlso"
                    visible: menu.unsaid.length > 0 && !!menu.row && (menu.row.area || "") !== ""
                    height: visible ? implicitHeight : 0
                    text: visible ? table.theme.plain(table.sioul.textArgs("supplies-area-also", JSON.stringify({ n: menu.unsaid.length, category: menu.row.group }))) : ""
                    onTriggered: table.sendRow(menu.key, menu.unsaid)
                }
            }
        }
    }

    // A supply's card beside the page, every field ready (the owner's precision of 23 December 2026).
    function openCard(row) {
        if (row && row.id)
            table.window.openCard({ kind: "supply", itemId: row.id, title: row.name || "", details: true })
    }

    // A phone has no head to choose the columns from.
    Button {
        objectName: "inventoryColumnsHere"
        visible: table.narrow
        text: table.sioul.text("supplies-columns")
        icon.name: "view-list-details"
        icon.color: table.theme.text
        onClicked: table.columnsAsked(this)
    }

    // The heads of the columns, on a computer: in sight while the page scrolls under them.
    Rectangle {
        id: heads

        objectName: "inventoryHead"
        visible: !table.narrow
        Layout.fillWidth: true
        implicitHeight: names.height + (table.sideways ? sideBar.height : 0) + 4
        z: 3
        color: table.theme.background
        transform: Translate {
            y: Math.max(0, Math.min(table.above - heads.y, table.height - heads.height))
        }

        // A finger on the heads moves the table sideways, as on its rows.
        DragHandler {
            property real from: 0

            target: null
            enabled: table.sideways
            acceptedDevices: PointerDevice.TouchScreen
            yAxis.enabled: false
            onActiveChanged: {
                if (active)
                    from = side.contentX + activeTranslation.x
            }
            onActiveTranslationChanged: {
                if (active)
                    side.contentX = Math.max(0, Math.min(from - activeTranslation.x, table.wanted - table.width))
            }
        }

        Item {
            id: names

            clip: true
            width: parent.width
            // Two lines as soon as one head needs them.
            height: Math.max(columnsButton.implicitHeight, Math.ceil(letters.lineSpacing) * (table.shownColumns.some((c, i) => letters.advanceWidth(c.head) + 2 * table.headSide > (table.widths[i] || 0)) ? 2 : 1)) + 2

            KeptRows {
                id: headRows

                list: table.narrow ? [] : table.shownColumns
                keyOf: column => column.field

                delegate: Label {
                    id: head

                    required property int rowKey
                    required property int index
                    readonly property var column: headRows.entry(head.rowKey)

                    objectName: "inventoryHead-" + head.column.field
                    z: head.index === 0 ? 1 : 0
                    x: table.leftOf(head.index) - (head.index === 0 ? 0 : side.contentX)
                    width: table.widths[head.index] || 0
                    height: names.height
                    leftPadding: table.headSide
                    rightPadding: table.headSide
                    text: head.column.head
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                    elide: Text.ElideRight
                    verticalAlignment: Text.AlignBottom
                    horizontalAlignment: head.column.kind === "number" ? Text.AlignRight : Text.AlignLeft
                    color: table.theme.muted
                    Accessible.name: head.column.word
                    // What goes sideways passes under the name.
                    background: Rectangle {
                        color: table.theme.background
                    }
                }
            }
            Rectangle {
                z: 1
                x: parent.width - table.endWidth - table.between
                width: table.endWidth + table.between
                height: parent.height
                color: table.theme.background

                // « Colonnes » where the columns are, as well as on the line of filters.
                Button {
                    id: columnsButton

                    objectName: "inventoryColumnsHead"
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    width: 36
                    icon.name: "view-list-details"
                    icon.color: table.theme.text
                    display: AbstractButton.IconOnly
                    Accessible.name: table.sioul.text("supplies-columns-choose")
                    ToolTip.visible: hovered
                    ToolTip.text: table.theme.plain(table.sioul.text("supplies-columns-choose"))
                    onClicked: table.columnsAsked(columnsButton)
                }
            }
        }
        ScrollBar {
            id: sideBar

            objectName: "inventorySideways"
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: names.bottom
            orientation: Qt.Horizontal
            policy: ScrollBar.AlwaysOn
            visible: table.sideways
        }
    }

    // Words typed for a lot that went before they were written: in sight until put away.
    Repeater {
        // Rows that stay: each only read, until put away.
        model: table.lost

        delegate: RowLayout {
            id: note

            required property var modelData
            required property int index

            objectName: "inventoryLost"
            Layout.fillWidth: true
            spacing: 4

            Label {
                Layout.fillWidth: true
                text: table.sioul.textArgs("supplies-lot-words", JSON.stringify({ name: note.modelData.name, words: note.modelData.words }))
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: table.theme.text
            }
            RemoveButton {
                objectName: "inventoryLostAway"
                what: table.sioul.text("notice-dismiss")
                onClicked: table.lost = table.lost.filter((one, at) => at !== note.index)
            }
        }
    }

    Flickable {
        id: side

        objectName: "inventorySide"
        Layout.fillWidth: true
        implicitHeight: body.implicitHeight
        contentWidth: table.wanted
        contentHeight: body.implicitHeight
        flickableDirection: Flickable.HorizontalFlick
        boundsBehavior: Flickable.StopAtBounds
        interactive: table.sideways
        clip: table.sideways
        ScrollBar.horizontal: sideBar
        onContentWidthChanged: side.contentX = Math.max(0, Math.min(side.contentX, table.wanted - table.width))
        onWidthChanged: side.contentX = Math.max(0, Math.min(side.contentX, table.wanted - table.width))

        ColumnLayout {
            id: body

            width: table.wanted
            spacing: table.narrow ? 12 : 4

            KeptRows {
                id: supplyRows

                keyOf: row => table.keyOf(row)
                list: table.rows

                delegate: Loader {
                    id: shell

                    required property int rowKey
                    required property int index
                    readonly property var row: supplyRows.entry(shell.rowKey)
                    // Its turn came; its cells then stay.
                    readonly property bool due: shell.index < table.made || (shell.index >= table.near.from && shell.index < table.near.to) || shell.row.fresh === true

                    Layout.fillWidth: true
                    Layout.leftMargin: table.narrow && shell.row.lot ? 16 : 0
                    Layout.preferredHeight: shell.item ? shell.item.implicitHeight : table.rowHeight
                    active: false
                    sourceComponent: lineMade
                    onDueChanged: {
                        if (shell.due)
                            shell.active = true
                    }
                    Component.onCompleted: {
                        if (shell.due)
                            shell.active = true
                    }

                    Component {
                        id: lineMade

                        GridLayout {
                            id: line

                            readonly property var row: shell.row
                            readonly property string key: table.keyOf(line.row)
                            // What was typed in this row until it is written (`pending`), so that a reload of the
                            // page loses none of it; given anew by the table at each change of it alone.
                            property var kept: table.pending[line.key] || null
                            // Something typed waits to be written.
                            readonly property bool begun: line.kept !== null && !line.kept.token && Object.keys(line.kept.typed).some(f => f !== "counted" || line.kept.typed.counted.trim() !== "") && (!line.row.fresh || (line.kept.typed.name || "").trim() !== "")

                            Component.onCompleted: table.lines[line.key] = line
                            // Its page going whole (PageKeeper.qml), the table may be gone first.
                            Component.onDestruction: {
                                if (table && table.lines && table.lines[line.key] === line)
                                    delete table.lines[line.key]
                            }

                            objectName: "inventoryRow-" + line.key
                            columns: table.narrow ? 2 : table.shownColumns.length + 1
                            columnSpacing: table.between
                            rowSpacing: 2

                            // Enter in a cell: a code goes to its row and writes nothing; else the row is written
                            // and the caret goes down in the column the row was begun in. A lot number or
                            // an order's that could be a code is one only when a supply has it.
                            function entered(cell, field) {
                                // The last row's EAN is a code to go to only when a supply has it.
                                if ((field !== "ean" || line.row.fresh) && scanned.isCode(cell.text) && (!table.mayHold(field) || table.ownerOf(cell.text) !== null)) {
                                    const code = cell.text
                                    table.forget(line.row, field)
                                    table.toCode(code)
                                    return
                                }
                                // After words the cell held: they stay, and the code goes to its row.
                                const read = table.codeTyped(cell.typing, field)
                                if (read !== "") {
                                    table.type(line.row, field, cell.typing.before)
                                    cell.typing = null
                                    table.toCode(read)
                                    return
                                }
                                const column = table.begun[line.key] || field
                                if (!table.sendRow(line.key))
                                    table.focusCell(table.placeOf(line.key) + 1, column, 1)
                            }

                            KeptRows {
                                id: slots

                                list: table.shownColumns
                                keyOf: column => column.field

                                delegate: ColumnLayout {
                                    id: slot

                                    required property int rowKey
                                    required property int index
                                    readonly property var modelData: slots.entry(slot.rowKey)
                                    readonly property string field: slot.modelData.field
                                    readonly property string way: table.wayOf(line.row, slot.modelData)
                                    // Its value, and what it shows: read again for its own row's words alone.
                                    readonly property string value: table.valueOf(line.row, slot.field)
                                    readonly property string shown: table.wordsIn(line.kept, slot.field, slot.value)
                                    readonly property string pale: table.paleOf(line.row, slot.field)
                                    readonly property real room: table.narrow ? -1 : table.widths[slot.index] || 0
                                    readonly property string named: slot.modelData.word + (line.row.name ? ", " + line.row.name : "") + (line.row.lot && line.row.lot.batch ? ", " + line.row.lot.batch : "")

                                    // On a phone, the limit has its place before there is one: nothing moves as it comes.
                                    visible: !table.narrow || slot.way !== "read" || slot.field === "name" || slot.field === "keeps_months" || (slot.field === "limit" && !line.row.fresh)
                                    z: slot.index === 0 ? 1 : 0
                                    // Two halves on a phone, whatever they hold: the same room asked by every cell.
                                    Layout.alignment: table.narrow ? Qt.AlignTop : Qt.AlignVCenter
                                    Layout.fillWidth: table.narrow
                                    Layout.minimumWidth: table.narrow ? 40 : slot.room
                                    Layout.preferredWidth: table.narrow ? 60 : slot.room
                                    Layout.maximumWidth: table.narrow ? Number.POSITIVE_INFINITY : slot.room
                                    Layout.columnSpan: table.narrow && slot.field === "name" ? 2 : 1
                                    spacing: 0
                                    // The name stays at the left as the table goes sideways.
                                    transform: Translate {
                                        x: slot.index === 0 && table.sideways ? side.contentX : 0
                                    }

                                    Label {
                                        visible: table.narrow && slot.field !== "name"
                                        Layout.fillWidth: true
                                        text: slot.modelData.head
                                        textFormat: Text.PlainText
                                        elide: Text.ElideRight
                                        color: table.theme.muted
                                    }
                                    Item {
                                        Layout.fillWidth: true
                                        implicitHeight: held.implicitHeight

                                        // What goes sideways passes under the name. Never in the field itself:
                                        // Qt draws a field's words under its box when it holds a hidden item of z -1.
                                        Rectangle {
                                            visible: slot.index === 0 && table.sideways
                                            width: parent.width + table.between
                                            height: parent.height
                                            color: table.theme.background
                                        }
                                        Loader {
                                            id: held

                                            width: parent.width
                                            sourceComponent: slot.way === "type" ? typedCell : slot.way === "choose" ? chosenCell : readCell
                                        }
                                    }

                                    Component {
                                        id: readCell

                                        Label {
                                            objectName: "inventoryRead-" + line.key + "-" + slot.field
                                            text: table.readOf(line.row, slot.field)
                                            textFormat: Text.PlainText
                                            elide: Text.ElideRight
                                            leftPadding: 8
                                            rightPadding: 8
                                            // As high as a field on a phone, its words level with the ones beside it.
                                            topPadding: table.narrow ? Math.max(0, (table.cellHeight - letters.height) / 2) : 0
                                            bottomPadding: topPadding
                                            height: table.narrow ? implicitHeight : letters.height + 12
                                            verticalAlignment: Text.AlignVCenter
                                            color: table.theme.muted
                                        }
                                    }
                                    // A domain or a project: chosen in a menu, never typed.
                                    Component {
                                        id: chosenCell

                                        DropDown {
                                            id: chosen

                                            objectName: "inventoryCell-" + line.key + "-" + slot.field
                                            theme: table.theme
                                            leftPadding: table.headSide
                                            topInset: table.theme.touch === true ? 6 : 0
                                            bottomInset: chosen.topInset
                                            topPadding: chosen.topInset
                                            bottomPadding: chosen.topInset
                                            implicitHeight: table.theme.rowHeight(letters.height, 0) + 2 * chosen.topInset
                                            text: table.theme.plain(table.choiceText(line.row, slot.field, slot.shown))
                                            Accessible.name: slot.named + (chosen.text !== "" ? " : " + chosen.text : "")
                                            ToolTip.visible: chosen.hovered && chosen.text !== "" && letters.advanceWidth(chosen.text) > chosen.width - 38
                                            ToolTip.text: table.theme.plain(chosen.text)
                                            Component.onCompleted: table.cells[line.key + ":" + slot.field] = chosen
                                            Component.onDestruction: {
                                                if (table && table.cells && table.cells[line.key + ":" + slot.field] === chosen)
                                                    delete table.cells[line.key + ":" + slot.field]
                                            }
                                            onActiveFocusChanged: {
                                                if (chosen.activeFocus && chosen.focusReason !== Qt.MouseFocusReason && chosen.focusReason !== Qt.PopupFocusReason)
                                                    table.showCell(chosen, slot.index)
                                            }
                                            onClicked: table.openChoices(chosen, line.key, slot.field)
                                            // The table's keys before the box's own: Space and Alt+Down open it.
                                            Keys.onReturnPressed: {
                                                if (!table.sendRow(line.key))
                                                    table.focusCell(table.placeOf(line.key) + 1, slot.field, 1)
                                            }
                                            Keys.onEnterPressed: {
                                                if (!table.sendRow(line.key))
                                                    table.focusCell(table.placeOf(line.key) + 1, slot.field, 1)
                                            }
                                            Keys.onUpPressed: table.focusCell(table.placeOf(line.key) - 1, slot.field, -1)
                                            Keys.onDownPressed: event => {
                                                if (event.modifiers & Qt.AltModifier)
                                                    chosen.clicked()
                                                else
                                                    table.focusCell(table.placeOf(line.key) + 1, slot.field, 1)
                                            }
                                        }
                                    }
                                    Component {
                                        id: typedCell

                                        TextField {
                                            id: cell

                                            // The digits being typed in it (`typedAfter`), null for none.
                                            property var typing: null

                                            objectName: "inventoryCell-" + line.key + "-" + slot.field
                                            // Never set by hand: what was typed lives in the table's `pending`.
                                            text: slot.shown
                                            placeholderText: table.theme.plain(slot.pale !== "" ? slot.pale : line.row.fresh && slot.field === "name" ? table.sioul.text("thing-new-supply") : "")
                                            horizontalAlignment: slot.modelData.kind === "number" ? TextInput.AlignRight : TextInput.AlignLeft
                                            // A date's keys: digits and what separates them.
                                            inputMethodHints: slot.modelData.kind === "number" || slot.modelData.kind === "code" ? Qt.ImhFormattedNumbersOnly : slot.modelData.kind === "day" ? Qt.ImhDate : Qt.ImhNone
                                            Accessible.name: slot.named
                                            // The start of its words in sight while no one types there, never their end.
                                            onTextChanged: {
                                                if (!cell.activeFocus)
                                                    cell.cursorPosition = 0
                                            }
                                            Component.onCompleted: {
                                                const cells = table.cells
                                                cells[line.key + ":" + slot.field] = cell
                                                // Made anew while the caret was here (other columns shown): it comes back, where it was.
                                                if (table.caret.key === line.key && table.caret.field === slot.field && !cell.activeFocus) {
                                                    const at = table.caret.at
                                                    cell.forceActiveFocus()
                                                    cell.cursorPosition = Math.min(at === undefined ? cell.text.length : at, cell.text.length)
                                                } else {
                                                    cell.cursorPosition = 0
                                                }
                                            }
                                            onActiveFocusChanged: {
                                                cell.typing = null
                                                if (table.sentNew.length > 0)
                                                    Qt.callLater(table.dropEmptied)
                                                if (cell.activeFocus) {
                                                    // By a key, the caret after the words; a press puts it where it fell.
                                                    if (cell.focusReason !== Qt.MouseFocusReason && cell.focusReason !== Qt.PopupFocusReason && cell.focusReason !== Qt.ActiveWindowFocusReason) {
                                                        cell.cursorPosition = cell.text.length
                                                        table.showCell(cell, slot.index)
                                                    }
                                                    table.caret = { key: line.key, field: slot.field, at: cell.cursorPosition }
                                                } else {
                                                    if (cell.focusReason !== Qt.PopupFocusReason && cell.focusReason !== Qt.ActiveWindowFocusReason)
                                                        cell.cursorPosition = 0
                                                    Qt.callLater(table.forgetCaret)
                                                }
                                            }
                                            onCursorPositionChanged: {
                                                if (cell.activeFocus && table.caret.key === line.key && table.caret.field === slot.field)
                                                    table.caret.at = cell.cursorPosition
                                            }
                                            // Its page going whole (PageKeeper.qml), the table may be gone first.
                                            Component.onDestruction: {
                                                if (table && table.cells && table.cells[line.key + ":" + slot.field] === cell)
                                                    delete table.cells[line.key + ":" + slot.field]
                                            }
                                            onTextEdited: {
                                                if (table.begun[line.key] === undefined)
                                                    table.begun[line.key] = slot.field
                                                // What it held is still `shown`: what is typed is kept after.
                                                cell.typing = scanned.after(cell.typing, slot.shown, cell.text, cell.cursorPosition)
                                                table.type(line.row, slot.field, cell.text)
                                            }
                                            Keys.onReturnPressed: line.entered(cell, slot.field)
                                            Keys.onEnterPressed: line.entered(cell, slot.field)
                                            Keys.onUpPressed: table.focusCell(table.placeOf(line.key) - 1, slot.field, -1)
                                            Keys.onDownPressed: table.focusCell(table.placeOf(line.key) + 1, slot.field, 1)
                                            // This Escape is the field's, before the card's or the page's beside it.
                                            Keys.onShortcutOverride: event => {
                                                if (event.key === Qt.Key_Escape && line.kept !== null && line.kept.typed[slot.field] !== undefined)
                                                    event.accepted = true
                                            }
                                            Keys.onEscapePressed: table.forget(line.row, slot.field)

                                            // On a touch screen, a tap alone types in it: a press gave it the caret and
                                            // the keyboard at once, and a drag begun on it never moved the table.
                                            MouseArea {
                                                objectName: "inventoryTap-" + line.key + "-" + slot.field
                                                anchors.fill: parent
                                                enabled: table.theme.touch === true && !cell.activeFocus
                                                visible: enabled
                                                // The caret and the keyboard, where the finger is.
                                                function take(mouse) {
                                                    const at = cell.positionAt(mouse.x - cell.leftPadding, mouse.y - cell.topPadding)
                                                    cell.forceActiveFocus(Qt.MouseFocusReason)
                                                    cell.cursorPosition = at
                                                    Qt.inputMethod.show()
                                                }
                                                onClicked: mouse => take(mouse)
                                                // The first long press too has its menu: Paste.
                                                onPressAndHold: mouse => {
                                                    const at = Qt.point(mouse.x, mouse.y)
                                                    take(mouse)
                                                    cell.showMenu(at.x, at.y)
                                                }
                                            }
                                            // The lot opened today, in one press; any other day is typed beside it.
                                            Loader {
                                                active: slot.field === "opened" && !cell.activeFocus && table.opens(line.row, slot.shown)
                                                anchors.right: parent.right
                                                height: parent.height
                                                sourceComponent: Button {
                                                    id: today

                                                    objectName: "inventoryOpenToday-" + line.key
                                                    width: Math.min(implicitWidth, cell.width)
                                                    leftPadding: 6
                                                    rightPadding: 6
                                                    flat: true
                                                    focusPolicy: Qt.NoFocus
                                                    text: table.sioul.text("note-when-today")
                                                    Accessible.name: table.sioul.text("supplies-open-today") + (line.row.name ? ", " + line.row.name : "")
                                                    ToolTip.visible: today.hovered
                                                    ToolTip.text: table.theme.plain(table.sioul.text("supplies-open-today"))
                                                    onClicked: table.openToday(line.key)
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            // Its two round actions, their room kept on every row when one has nothing to do: ✓
                            // writes what was typed, as Enter does, else ↶ what the row wrote put back; then its
                            // card beside the page, every field ready.
                            Item {
                                id: end

                                objectName: "inventoryEnd-" + line.key
                                // A phone's last row has no end while there is nothing to write.
                                visible: !table.narrow || !line.row.fresh || line.begun
                                z: 1
                                implicitHeight: acts.implicitHeight
                                // On a phone, a line of its own, always the last: in one of the two columns, its
                                // width was asked of that column, and its place went with the number of cells.
                                Layout.columnSpan: table.narrow ? 2 : 1
                                Layout.fillWidth: table.narrow
                                Layout.minimumWidth: table.narrow ? 40 : table.endWidth
                                Layout.preferredWidth: table.narrow ? 60 : table.endWidth
                                Layout.maximumWidth: table.narrow ? Number.POSITIVE_INFINITY : table.endWidth
                                Layout.alignment: Qt.AlignBottom
                                transform: Translate {
                                    x: table.sideways ? side.contentX + table.width - table.wanted : 0
                                }

                                Rectangle {
                                    anchors.fill: parent
                                    anchors.leftMargin: -table.between
                                    visible: table.sideways
                                    color: table.theme.background
                                }
                                Row {
                                    id: acts

                                    spacing: 4

                                    Item {
                                        width: 36
                                        height: open.implicitHeight

                                        Button {
                                            id: back

                                            objectName: "inventoryBack-" + line.key
                                            readonly property bool offered: (table.written[line.key] || []).length > 0

                                            anchors.fill: parent
                                            visible: !write.visible
                                            opacity: back.offered ? 1 : 0
                                            enabled: back.offered
                                            icon.name: "edit-undo"
                                            icon.color: table.theme.text
                                            display: AbstractButton.IconOnly
                                            Accessible.name: table.sioul.text("supplies-row-take-back") + (line.row.name ? ", " + line.row.name : "")
                                            ToolTip.visible: back.hovered
                                            ToolTip.text: table.theme.plain(table.sioul.text("supplies-row-take-back"))
                                            onClicked: table.takeBack(line.row)
                                        }
                                        Button {
                                            id: write

                                            objectName: "inventoryWrite-" + line.key
                                            anchors.fill: parent
                                            visible: line.begun
                                            // By Tab, Enter in the cells does it: the way on to the next row stays as short.
                                            focusPolicy: Qt.NoFocus
                                            icon.name: "dialog-ok-apply"
                                            icon.color: table.theme.text
                                            display: AbstractButton.IconOnly
                                            Accessible.name: table.sioul.text("supplies-row-write") + (line.row.name ? ", " + line.row.name : "")
                                            ToolTip.visible: write.hovered
                                            ToolTip.text: table.theme.plain(table.sioul.text("supplies-row-write"))
                                            onClicked: table.sendRow(line.key)
                                        }
                                    }
                                    Button {
                                        id: open

                                        objectName: "inventoryOpen-" + line.key
                                        visible: !line.row.fresh
                                        width: 36
                                        icon.name: "go-next"
                                        icon.color: table.theme.text
                                        display: AbstractButton.IconOnly
                                        Accessible.name: table.sioul.text("thing-all-details") + (line.row.name ? ", " + line.row.name : "")
                                        onClicked: table.openCard(line.row)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
