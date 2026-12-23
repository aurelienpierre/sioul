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
// which takes the row back. On a phone the cells are stacked, two by two.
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

    // Each cell by "row:field", to move the caret (↑ ↓, Enter).
    property var cells: ({})
    // A code no supply has, given to the last row as its EAN.
    property string freshEan: ""
    // What each row was begun with (its first cell typed in), by row: Enter goes down there.
    property var begun: ({})
    property int tokens: 0

    spacing: 4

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
        return table.cells[index + ":" + field] || null
    }

    function focusCell(index, field) {
        const cell = table.cellAt(Math.max(0, Math.min(table.rows.length - 1, index)), field)
        if (cell)
            cell.forceActiveFocus()
    }

    // One row written: the cells changed and the count typed, one order (`changeRow`); a row
    // with nothing typed writes nothing. A new row needs its name: its category and unit,
    // when not typed, are those shown in pale.
    function writeRow(index, typed, count) {
        const row = table.rows[index]
        if (!row)
            return false
        const fields = Object.assign({}, typed)
        if (row.fresh) {
            if ((fields.name || "").trim() === "")
                return false
            for (const field of ["category", "unit"])
                if (fields[field] === undefined && (row[field] || "") !== "")
                    fields[field] = row[field]
        }
        if (Object.keys(fields).length === 0 && count.trim() === "")
            return false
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
        table.sioul.changeRow("row-" + table.tokens + "-" + Date.now(), row.id || "", JSON.stringify(sent), count.trim())
        return true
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
            Layout.preferredWidth: 36
        }
    }

    Repeater {
        model: table.rows

        delegate: GridLayout {
            id: line

            required property var modelData
            required property int index
            readonly property var row: line.modelData
            // What was typed in this row, by field, and its count, until the row is written; the
            // last row begun by a code holds it as its EAN.
            property var typed: line.row.fresh && table.freshEan !== "" ? ({ ean: table.freshEan }) : ({})
            property string count: ""

            objectName: "inventoryRow-" + (line.row.id || "new")
            Layout.fillWidth: true
            columns: table.narrow ? 2 : table.shownColumns.length + 1
            columnSpacing: 4
            rowSpacing: 2

            // The row written; what was typed then belongs to the list.
            function written() {
                if (table.writeRow(line.index, line.typed, line.count)) {
                    if (line.row.fresh)
                        table.freshEan = ""
                    line.typed = ({})
                    line.count = ""
                }
            }

            // Enter in a cell: a code goes to its row and writes nothing; else the row is written
            // and the caret goes down in the column the row was begun in.
            function entered(cell, field) {
                if (field !== "ean" && table.isCode(cell.text)) {
                    const code = cell.text
                    cell.text = table.valueOf(line.row, field)
                    if (field === "counted") {
                        line.count = ""
                    } else {
                        const typed = Object.assign({}, line.typed)
                        delete typed[field]
                        line.typed = typed
                    }
                    table.toCode(code)
                    return
                }
                const column = table.begun[line.index] || field
                line.written()
                table.focusCell(line.index + 1, column)
            }

            Repeater {
                model: table.shownColumns

                delegate: ColumnLayout {
                    id: slot

                    required property var modelData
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
                        text: table.valueOf(line.row, slot.field)
                        placeholderText: table.paleOf(line.row, slot.field) !== "" ? table.paleOf(line.row, slot.field) : line.row.fresh && slot.field === "name" ? table.sioul.text("thing-new-supply") : ""
                        inputMethodHints: slot.modelData.kind === "number" ? Qt.ImhFormattedNumbersOnly : Qt.ImhNone
                        Accessible.name: slot.modelData.word + (line.row.name ? ", " + line.row.name : "")
                        Component.onCompleted: {
                            const cells = table.cells
                            cells[line.index + ":" + slot.field] = cell
                        }
                        Component.onDestruction: {
                            if (table.cells[line.index + ":" + slot.field] === cell)
                                delete table.cells[line.index + ":" + slot.field]
                        }
                        onTextEdited: {
                            if (table.begun[line.index] === undefined) {
                                const begun = Object.assign({}, table.begun)
                                begun[line.index] = slot.field
                                table.begun = begun
                            }
                            if (slot.field === "counted") {
                                line.count = cell.text
                                return
                            }
                            const typed = Object.assign({}, line.typed)
                            if (cell.text === table.valueOf(line.row, slot.field))
                                delete typed[slot.field]
                            else
                                typed[slot.field] = cell.text
                            line.typed = typed
                        }
                        Keys.onReturnPressed: line.entered(cell, slot.field)
                        Keys.onEnterPressed: line.entered(cell, slot.field)
                        Keys.onUpPressed: table.focusCell(line.index - 1, slot.field)
                        Keys.onDownPressed: table.focusCell(line.index + 1, slot.field)
                        Keys.onEscapePressed: {
                            cell.text = table.valueOf(line.row, slot.field)
                            if (slot.field === "counted") {
                                line.count = ""
                            } else {
                                const typed = Object.assign({}, line.typed)
                                delete typed[slot.field]
                                line.typed = typed
                            }
                        }
                    }
                }
            }
            // Its card beside the page, every field ready: a round action.
            Button {
                objectName: "inventoryOpen-" + (line.row.id || "new")
                visible: !line.row.fresh
                Layout.preferredWidth: 36
                Layout.alignment: Qt.AlignBottom
                icon.name: "go-next"
                icon.color: table.theme.text
                display: AbstractButton.IconOnly
                Accessible.name: table.sioul.text("thing-all-details") + (line.row.name ? ", " + line.row.name : "")
                onClicked: table.openCard(line.row)
            }
        }
    }
}
