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
// long as the table is shown. On a phone the cells are stacked, two by two.
//
// Keys, no letter among them: Tab and Shift+Tab the next cell and the one
// before; ↑ ↓ the row above or under in the same column; Enter writes the
// row and goes down in the column where the row was begun; Escape gives the
// cell back its value. A code typed in any cell (a hand scanner types it,
// then Enter) is never a count: it goes to its supply's row, the caret in «
// Compté »; unknown, the last row begins with it as its EAN.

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

    // The columns as they open (design §3.1).
    readonly property var usualColumns: ["name", "category", "counted", "unit", "packaging", "low_at", "buy", "buy_vat", "ean"]
    // Every field of a supply a column may show: each one agents write (`sheets`' SUPPLY),
    // « Compté » for the count, and the person's own fields.
    readonly property var fixedColumns: [
        { field: "name", word: "supplies-field-name", kind: "text" },
        { field: "category", word: "supplies-field-category", kind: "text" },
        { field: "counted", word: "supplies-counted", kind: "number" },
        { field: "area", word: "supplies-field-for", kind: "text" },
        { field: "low_at", word: "supplies-field-low-at", kind: "number" },
        { field: "packaging", word: "supplies-field-packaging", kind: "text" },
        { field: "unit", word: "supplies-field-unit", kind: "text" },
        { field: "ean", word: "supplies-field-ean", kind: "number" },
        { field: "buy", word: "supplies-field-buy-before-vat", kind: "number" },
        { field: "buy_vat", word: "supplies-field-buy-vat", kind: "number" },
        { field: "sell", word: "supplies-field-sell", kind: "number" },
        { field: "bought_by", word: "supplies-field-bought-by", kind: "number" },
        { field: "reference", word: "supplies-field-reference", kind: "text" },
        { field: "sku", word: "supplies-field-sku", kind: "text" },
        { field: "link", word: "supplies-field-link", kind: "text" },
        { field: "project", word: "thing-supply-project", kind: "text" },
        { field: "note", word: "supplies-field-note", kind: "text" }
    ]
    readonly property var allColumns: table.fixedColumns.map(c => ({ field: c.field, word: table.sioul.text(c.word), kind: c.kind })).concat((table.ownFields || []).map(f => ({ field: "fields." + f.id, word: f.name, kind: "text" })))
    readonly property var shownColumns: {
        // Its name always first: a row is read by it.
        const wanted = ["name"].concat((table.columns || []).length > 0 ? table.columns : table.usualColumns)
        return table.allColumns.filter(c => wanted.indexOf(c.field) >= 0)
    }
    // The rows in the order shown, the last one new: [{supply row, group}].
    readonly property var rows: {
        const out = []
        for (const group of table.groups || [])
            for (const supply of group.supplies || [])
                out.push(supply)
        out.push({ id: "", name: "", category: out.length > 0 ? out[out.length - 1].category : "", unit: out.length > 0 ? out[out.length - 1].unit : "", fresh: true })
        return out
    }

    // Each cell by "key:field" (its row's key, `keyOf`), to move the caret (↑ ↓, Enter).
    property var cells: ({})
    // A code no supply has, given to the last row as its EAN.
    property string freshEan: ""
    // What each row was begun with (its first cell typed in), by the row's key: Enter goes down
    // there; forgotten once the row is written.
    property var begun: ({})
    property int tokens: 0
    // What was typed in each row, by the row's key (its id, "new" for the last one): {typed:
    // {field: text}, count: text, token, edited}. Kept here, never in the rows: each row written
    // says the supplies changed, the page reads them again, and what was typed in the next one
    // stays. A row sent keeps its order's `token`
    // and shows what it sent until its own answer (`thingWritten`): Enter on it does nothing
    // meanwhile, never a second supply (review 36 R36-3); refused, Enter sends it again (R34-9);
    // written, it is the row's own (typed again since, `edited`, it waits for Enter). A reload
    // drops nothing (R36-4).
    property var pending: ({})
    // What each row written since the table is shown did, by its supply's id, the latest last:
    // {id: [done]} (`thingWritten`'s `done`). ↶ at its end puts the latest back.
    property var written: ({})
    // The cell with the caret, {key, field, at}: given back to it when the cells are made anew,
    // forgotten once the caret leaves the table.
    property var caret: ({})

    spacing: 4

    // A row's key: its supply's id, "new" for the last row.
    function keyOf(row) {
        return row && !row.fresh ? row.id : "new"
    }

    // What was typed in a row and not yet written, by field; the last row begun by a code holds
    // it as its EAN.
    function typedOf(row) {
        const kept = table.pending[table.keyOf(row)]
        if (kept)
            return kept.typed
        return row && row.fresh && table.freshEan !== "" ? ({ ean: table.freshEan }) : ({})
    }

    // The count typed in a row and not yet written.
    function countOf(row) {
        const kept = table.pending[table.keyOf(row)]
        return kept ? kept.count : ""
    }

    // What was typed in a row kept until it is written; nothing typed, nothing kept, unless its
    // order is still on its way.
    function keep(row, typed, count) {
        const pending = Object.assign({}, table.pending)
        const key = table.keyOf(row)
        const token = pending[key] ? pending[key].token || "" : ""
        if (row.fresh && typed.ean === undefined)
            table.freshEan = ""
        if (Object.keys(typed).length === 0 && count === "" && token === "")
            delete pending[key]
        else
            pending[key] = { typed: typed, count: count, token: token, edited: token !== "" }
        table.pending = pending
    }

    // Whether a row's order is on its way: sent, its answer not come yet.
    function waiting(row) {
        const kept = table.pending[table.keyOf(row)]
        return !!kept && (kept.token || "") !== ""
    }

    // What a cell shows: what was typed in it and not yet written, else its value.
    function shownOf(row, field) {
        if (field === "counted")
            return table.countOf(row)
        const typed = table.typedOf(row)
        return typed[field] !== undefined ? typed[field] : table.valueOf(row, field)
    }

    // A row's typing sent with its order's token: shown until its own answer.
    function sent(row, typed, count, token) {
        const pending = Object.assign({}, table.pending)
        pending[table.keyOf(row)] = { typed: typed, count: count, token: token, edited: false }
        table.pending = pending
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
        if (!token && said.taken)
            table.keepWritten(said.id, (table.written[said.id] || []).filter(d => d.token !== said.taken || (said.problem || "") !== ""))
        if (!token)
            return
        const key = Object.keys(table.pending).find(k => table.pending[k].token === token)
        if (key === undefined)
            return
        if ((said.problem || "") === "" && said.done && said.done.id)
            table.keepWritten(said.done.id, (table.written[said.done.id] || []).concat([said.done]))
        const pending = Object.assign({}, table.pending)
        const was = pending[key]
        if ((said.problem || "") !== "" || was.edited)
            pending[key] = { typed: was.typed, count: was.count, token: "", edited: false }
        else
            delete pending[key]
        table.pending = pending
    }

    Connections {
        target: table.sioul
        ignoreUnknownSignals: true
        function onThingWritten(token, answer) {
            table.answered(token, answer)
        }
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
        const list = table.written[row.id] || []
        if (list.length > 0)
            table.sioul.takeRowBack(JSON.stringify(list[list.length - 1]))
    }

    // The caret left the table (another control, another page): no cell takes it back.
    function forgetCaret() {
        for (const key of Object.keys(table.cells))
            if (table.cells[key] && table.cells[key].activeFocus)
                return
        table.caret = ({})
    }

    // A cell's value as the row holds it: its own field (`fields.<id>`); « Compté » and a new row's empty.
    function valueOf(row, field) {
        if (field === "counted" || row.fresh)
            return ""
        if (field.startsWith("fields."))
            return row.fields && row.fields[field.slice(7)] !== undefined && row.fields[field.slice(7)] !== null ? String(row.fields[field.slice(7)]) : ""
        const value = row[field]
        return value === undefined || value === null ? "" : String(value)
    }

    // What a cell shows in pale: what Sioul expects to count; a new row's category and unit, the row above's.
    function paleOf(row, field) {
        if (field === "counted")
            return row.fresh ? "" : row.stock_text || ""
        if (row.fresh && (field === "category" || field === "unit"))
            return row[field] || ""
        return ""
    }

    // Whether words typed are a product's code: 12 to 14 digits whose last is their check
    // digit (GTIN), never a count.
    function isCode(text) {
        const digits = String(text || "").replace(/\s/g, "")
        if (!/^\d{12,14}$/.test(digits))
            return false
        let sum = 0
        for (let i = digits.length - 2, weight = 3; i >= 0; i--, weight = 4 - weight)
            sum += Number(digits[i]) * weight
        return (10 - sum % 10) % 10 === Number(digits[digits.length - 1])
    }

    // The same product's code, an EAN-13 and its GTIN-14 with a 0 before it alike.
    function sameCode(a, b) {
        const bare = t => String(t || "").replace(/\s/g, "").replace(/^0+/, "")
        return bare(a) !== "" && bare(a) === bare(b)
    }

    // A code typed in a cell: the caret to its supply's « Compté » (its name when « Compté »
    // is not shown); unknown, the last row begins with it as its EAN.
    function toCode(code) {
        const at = table.rows.findIndex(r => !r.fresh && table.sameCode(r.ean, code))
        const counted = table.shownColumns.some(c => c.field === "counted")
        if (at >= 0) {
            table.focusCell(at, counted ? "counted" : "name")
            return
        }
        table.freshEan = String(code).replace(/\s/g, "")
        table.focusCell(table.rows.length - 1, "name")
    }

    function cellAt(index, field) {
        return table.cells[table.keyOf(table.rows[index]) + ":" + field] || null
    }

    function focusCell(index, field) {
        const cell = table.cellAt(Math.max(0, Math.min(table.rows.length - 1, index)), field)
        if (cell)
            cell.forceActiveFocus()
    }

    // One row written: the cells changed and the count typed, one order (`changeRow`); a row
    // with nothing typed writes nothing. A new row needs its name: its category and unit,
    // when not typed, are those shown in pale.
    // The order's token, "" when nothing was written.
    function writeRow(index, typed, count) {
        const row = table.rows[index]
        if (!row)
            return ""
        const fields = Object.assign({}, typed)
        if (row.fresh) {
            if ((fields.name || "").trim() === "")
                return ""
            for (const field of ["category", "unit"])
                if (fields[field] === undefined && (row[field] || "") !== "")
                    fields[field] = row[field]
        }
        if (Object.keys(fields).length === 0 && count.trim() === "")
            return ""
        // A field of the person's own goes in « fields » as {id: value}, the others kept.
        const sent = {}
        for (const field of Object.keys(fields)) {
            if (field.startsWith("fields.")) {
                sent.fields = Object.assign({}, row.fields || {}, sent.fields || {})
                sent.fields[field.slice(7)] = fields[field]
            } else {
                sent[field] = fields[field]
            }
        }
        table.tokens += 1
        const token = "row-" + table.tokens + "-" + Date.now()
        table.sioul.changeRow(token, row.id || "", JSON.stringify(sent), count.trim())
        return token
    }

    // A supply's card beside the page, every field ready (the owner's precision of 23 December 2026).
    function openCard(row) {
        if (row && row.id)
            table.window.openCard({ kind: "supply", itemId: row.id, title: row.name || "", details: true })
    }

    // The heads of the columns, on a computer.
    RowLayout {
        objectName: "inventoryHead"
        visible: !table.narrow
        Layout.fillWidth: true
        spacing: 4

        Repeater {
            model: table.shownColumns

            delegate: Label {
                id: head

                required property var modelData

                Layout.fillWidth: true
                Layout.minimumWidth: 40
                Layout.preferredWidth: head.modelData.field === "name" ? 120 : 60
                text: head.modelData.word
                textFormat: Text.PlainText
                elide: Text.ElideRight
                color: table.theme.muted
            }
        }
        Item {
            Layout.preferredWidth: 76
        }
    }

    KeptRows {
        id: supplyRows

        keyOf: row => table.keyOf(row)
        list: table.rows

        delegate: GridLayout {
            id: line

            required property int rowKey
            readonly property var modelData: supplyRows.entry(line.rowKey)
            required property int index
            readonly property var row: line.modelData
            readonly property string key: table.keyOf(line.row)
            // What was typed in this row, by field, and its count, until the row is written: kept
            // by the table (`pending`), so that a reload of the page loses none of it.
            readonly property var typed: table.typedOf(line.row)
            readonly property string count: table.countOf(line.row)

            objectName: "inventoryRow-" + (line.row.id || "new")
            Layout.fillWidth: true
            columns: table.narrow ? 2 : table.shownColumns.length + 1
            columnSpacing: 4
            rowSpacing: 2

            // The row written; what was typed then belongs to the list.
            function written() {
                // Its order on its way: nothing again until its answer (review 36 R36-3).
                if (table.waiting(line.row))
                    return
                const typed = line.typed
                const count = line.count
                const token = table.writeRow(line.index, typed, count)
                if (token !== "") {
                    table.sent(line.row, typed, count, token)
                    if (line.row.fresh)
                        table.freshEan = ""
                    const begun = Object.assign({}, table.begun)
                    delete begun[line.key]
                    table.begun = begun
                }
            }

            // Enter in a cell: a code goes to its row and writes nothing; else the row is written
            // and the caret goes down in the column the row was begun in.
            function entered(cell, field) {
                if (field !== "ean" && table.isCode(cell.text)) {
                    const code = cell.text
                    line.forget(field)
                    table.toCode(code)
                    return
                }
                const column = table.begun[line.key] || field
                line.written()
                table.focusCell(line.index + 1, column)
            }

            // A cell given back its value: what was typed in it forgotten.
            function forget(field) {
                if (field === "counted") {
                    table.keep(line.row, line.typed, "")
                } else {
                    const typed = Object.assign({}, line.typed)
                    delete typed[field]
                    table.keep(line.row, typed, line.count)
                }
            }

            KeptRows {
                id: slots

                list: table.shownColumns
                keyOf: column => column.field

                delegate: ColumnLayout {
                    id: slot

                    required property int rowKey
                    readonly property var modelData: slots.entry(slot.rowKey)
                    readonly property string field: slot.modelData.field

                    Layout.fillWidth: true
                    Layout.minimumWidth: 40
                    Layout.preferredWidth: slot.field === "name" && !table.narrow ? 120 : 60
                    Layout.columnSpan: table.narrow && slot.field === "name" ? 2 : 1
                    spacing: 0

                    Label {
                        visible: table.narrow && slot.field !== "name"
                        Layout.fillWidth: true
                        text: slot.modelData.word
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        color: table.theme.muted
                    }
                    TextField {
                        id: cell

                        objectName: "inventoryCell-" + (line.row.id || "new") + "-" + slot.field
                        Layout.fillWidth: true
                        // Never set by hand: what was typed lives in the table's `pending`.
                        text: table.shownOf(line.row, slot.field)
                        placeholderText: table.theme.plain(table.paleOf(line.row, slot.field) !== "" ? table.paleOf(line.row, slot.field) : line.row.fresh && slot.field === "name" ? table.sioul.text("thing-new-supply") : "")
                        inputMethodHints: slot.modelData.kind === "number" ? Qt.ImhFormattedNumbersOnly : Qt.ImhNone
                        Accessible.name: slot.modelData.word + (line.row.name ? ", " + line.row.name : "")
                        Component.onCompleted: {
                            const cells = table.cells
                            cells[line.key + ":" + slot.field] = cell
                            // Made anew while the caret was here (other columns shown): it comes back, where it was.
                            if (table.caret.key === line.key && table.caret.field === slot.field && !cell.activeFocus) {
                                const at = table.caret.at
                                cell.forceActiveFocus()
                                cell.cursorPosition = Math.min(at === undefined ? cell.text.length : at, cell.text.length)
                            }
                        }
                        onActiveFocusChanged: {
                            if (cell.activeFocus)
                                table.caret = { key: line.key, field: slot.field, at: cell.cursorPosition }
                            else
                                Qt.callLater(table.forgetCaret)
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
                            if (table.begun[line.key] === undefined) {
                                const begun = Object.assign({}, table.begun)
                                begun[line.key] = slot.field
                                table.begun = begun
                            }
                            if (slot.field === "counted") {
                                table.keep(line.row, line.typed, cell.text)
                                return
                            }
                            const typed = Object.assign({}, line.typed)
                            if (cell.text === table.valueOf(line.row, slot.field))
                                delete typed[slot.field]
                            else
                                typed[slot.field] = cell.text
                            table.keep(line.row, typed, line.count)
                        }
                        Keys.onReturnPressed: line.entered(cell, slot.field)
                        Keys.onEnterPressed: line.entered(cell, slot.field)
                        Keys.onUpPressed: table.focusCell(line.index - 1, slot.field)
                        Keys.onDownPressed: table.focusCell(line.index + 1, slot.field)
                        // This Escape is the field's, before the card's or the page's beside it.
                        Keys.onShortcutOverride: event => {
                            if (event.key === Qt.Key_Escape && cell.text !== table.valueOf(line.row, slot.field))
                                event.accepted = true
                        }
                        Keys.onEscapePressed: line.forget(slot.field)
                    }
                }
            }
            // Its two round actions, their room kept when one has nothing to do: ↶ what the row
            // wrote put back, then its card beside the page, every field ready.
            RowLayout {
                visible: !line.row.fresh
                Layout.fillWidth: false
                Layout.preferredWidth: 76
                Layout.alignment: Qt.AlignBottom
                spacing: 4

                Button {
                    id: back

                    objectName: "inventoryBack-" + (line.row.id || "new")
                    readonly property bool offered: (table.written[line.row.id] || []).length > 0

                    opacity: back.offered ? 1 : 0
                    enabled: back.offered
                    Layout.preferredWidth: 36
                    icon.name: "edit-undo"
                    icon.color: table.theme.text
                    display: AbstractButton.IconOnly
                    Accessible.name: table.sioul.text("supplies-row-take-back") + (line.row.name ? ", " + line.row.name : "")
                    ToolTip.visible: back.hovered
                    ToolTip.text: table.theme.plain(table.sioul.text("supplies-row-take-back"))
                    onClicked: table.takeBack(line.row)
                }
                Button {
                    objectName: "inventoryOpen-" + (line.row.id || "new")
                    Layout.preferredWidth: 36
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
