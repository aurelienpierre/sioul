// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Stocks ▸ « Inventaire » (SuppliesTable.qml, the side cards' design of 23
// December 2026, §3), on a stand-in for Sioul that keeps what each row
// writes (`changeRow`): Enter writes the row and goes down in the column the
// row was begun in; a count left pale writes nothing; the last row makes a
// supply with its first count, its category and unit those of the row
// above; every field of a supply agents write is a column; a supply's card
// opened from the table shows every field. Fiction only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "formwalk.js" as FormWalk

Item {
    id: root

    width: 900
    height: 700

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property var rows: []
        property var backs: []
        function takeRowBack(done) {
            mock.backs = mock.backs.concat([JSON.parse(done)])
        }
        // The forms' thread's answer to a row's order (`thing_written`), sent by the tests.
        signal thingWritten(string token, string answer)
        function text(key) { return key }
        function changeRow(token, id, fields, count) {
            mock.rows = mock.rows.concat([{ token: token, id: id, fields: JSON.parse(fields), count: count }])
        }
    }

    // The window, as the table sees it.
    QtObject {
        id: shell

        property var opened: []
        function openCard(ref) {
            shell.opened = shell.opened.concat([ref])
        }
    }

    function row(id, name, category, unit, stock) {
        return { id: id, name: name, category: category, area: "admin", unit: unit, buy: "1.39", sell: "", low_at: "10", bought_by: "", project: "", ean: "", sku: "", packaging: "", reference: "", buy_vat: "", link: "", note: "", fields: { colour: "red" }, stock_text: stock }
    }

    Component {
        id: tableMade

        SuppliesTable {
            width: 860
            sioul: mock
            theme: testTheme
            window: shell
            groups: [{ category: "Post", supplies: [root.row("stamps", "Stamps", "Post", "sheet", "12"), Object.assign(root.row("envelopes", "Envelopes", "Post", "box", "40"), { ean: "3017620422003" })] }]
            ownFields: [{ id: "colour", name: "Colour" }]
        }
    }

    TestCase {
        name: "SuppliesTable"
        when: windowShown

        function init() {
            mock.rows = []
            mock.backs = []
            shell.opened = []
        }

        function find(item, name) {
            if (!item)
                return null
            if (item.objectName === name)
                return item
            for (const kid of item.children || []) {
                const found = find(kid, name)
                if (found)
                    return found
            }
            return null
        }

        function made() {
            const table = createTemporaryObject(tableMade, root)
            verify(table !== null)
            waitForRendering(table)
            return table
        }

        // Typed in key by key, no field loses the keyboard, its words or its caret (formwalk.js).
        function test_typing_keeps_every_field() {
            const table = made()
            compare(FormWalk.typingLost(this, 6, () => [table]), [])
        }

        // Counting: a number typed in « Compté », Enter, the count written alone; the caret goes
        // down in « Compté », where the row was begun, as a spreadsheet does.
        function test_enter_goes_down_in_the_column_begun() {
            const table = made()
            const count = find(table, "inventoryCell-stamps-counted")
            verify(count !== null)
            compare(count.placeholderText, "12", "what Sioul expects, in pale")
            count.forceActiveFocus()
            keyClick(Qt.Key_1)
            keyClick(Qt.Key_1)
            keyClick(Qt.Key_Return)
            compare(mock.rows.length, 1)
            compare(mock.rows[0].id, "stamps")
            compare(mock.rows[0].count, "11")
            compare(mock.rows[0].fields, {}, "a count alone")
            const below = find(table, "inventoryCell-envelopes-counted")
            verify(below.activeFocus, "down, in « Compté »")
        }

        // A count left pale writes nothing; ↑ ↓ move in the same column.
        function test_a_pale_count_writes_nothing() {
            const table = made()
            const count = find(table, "inventoryCell-stamps-counted")
            count.forceActiveFocus()
            keyClick(Qt.Key_Return)
            compare(mock.rows.length, 0, "nothing typed, nothing written")
            const unit = find(table, "inventoryCell-envelopes-unit")
            unit.forceActiveFocus()
            keyClick(Qt.Key_Up)
            verify(find(table, "inventoryCell-stamps-unit").activeFocus)
        }

        // Entering: a field typed is written with its row; Escape gives a cell back its value.
        function test_a_field_typed_is_written_with_its_row() {
            const table = made()
            const unit = find(table, "inventoryCell-stamps-unit")
            unit.forceActiveFocus()
            unit.selectAll()
            keyClick(Qt.Key_B)
            keyClick(Qt.Key_Escape)
            compare(unit.text, "sheet", "given back")
            unit.selectAll()
            keyClick(Qt.Key_P)
            keyClick(Qt.Key_Return)
            compare(mock.rows.length, 1)
            compare(mock.rows[0].fields, { unit: "p" })
            compare(mock.rows[0].count, "")
        }

        // The last row makes a supply: its name, its first count; its category and unit those
        // of the row above, in pale, until others are typed.
        function test_the_last_row_makes_a_supply_with_its_first_count() {
            const table = made()
            const name = find(table, "inventoryCell-new-name")
            verify(name !== null, "the last row")
            compare(find(table, "inventoryCell-new-category").placeholderText, "Post")
            compare(find(table, "inventoryCell-new-unit").placeholderText, "box")
            name.forceActiveFocus()
            keyClick(Qt.Key_T)
            keyClick(Qt.Key_Tab)
            keyClick(Qt.Key_Tab)
            verify(find(table, "inventoryCell-new-counted").activeFocus, "Tab across to « Compté »")
            keyClick(Qt.Key_3)
            keyClick(Qt.Key_Return)
            compare(mock.rows.length, 1)
            compare(mock.rows[0].id, "", "a new one")
            compare(mock.rows[0].fields, { name: "t", category: "Post", unit: "box" }, "a key without Shift types a small letter")
            compare(mock.rows[0].count, "3", "its first count")
        }

        // The owner's precision of 23 December 2026: every field of a supply that agents write is
        // a column to tick, the person's own fields among them; a supply's card opened from the table
        // shows every field at once.
        function test_every_field_is_a_column_and_the_card_shows_all() {
            const table = made()
            const fields = table.allColumns.map(c => c.field)
            for (const field of ["name", "category", "area", "low_at", "packaging", "unit", "ean", "buy", "buy_vat", "sell", "bought_by", "reference", "sku", "link", "project", "note", "counted", "fields.colour"])
                verify(fields.indexOf(field) >= 0, field + " is a column")
            compare(table.shownColumns.map(c => c.field), ["name", "category", "counted", "low_at", "packaging", "unit", "ean", "buy", "buy_vat"], "the usual columns, in a supply's order")
            table.columns = ["counted", "fields.colour"]
            waitForRendering(table)
            verify(find(table, "inventoryCell-stamps-fields.colour") !== null, "a field of the person's own as a cell")
            compare(find(table, "inventoryCell-stamps-fields.colour").text, "red")
            verify(find(table, "inventoryCell-stamps-name") !== null, "its name always")
            find(table, "inventoryOpen-stamps").clicked()
            compare(shell.opened.length, 1)
            compare(shell.opened[0].kind, "supply")
            compare(shell.opened[0].itemId, "stamps")
            verify(shell.opened[0].details === true, "every field ready on its card")
        }

        // A code typed in a cell by a hand scanner is never a count: it goes to its supply's row,
        // the caret in « Compté », nothing written; an unknown one begins the last row as its EAN;
        // a number whose check digit is wrong is a count as any.
        function test_a_code_goes_to_its_row() {
            const table = made()
            verify(table.isCode("3017620422003") && table.isCode("03017620422003") && !table.isCode("3017620422004") && !table.isCode("12"))
            const count = find(table, "inventoryCell-stamps-counted")
            count.forceActiveFocus()
            for (const digit of "3017620422003")
                keyClick(Qt.Key_0 + Number(digit))
            keyClick(Qt.Key_Return)
            compare(mock.rows.length, 0, "a code writes nothing")
            compare(count.text, "", "nor stays as a count")
            verify(find(table, "inventoryCell-envelopes-counted").activeFocus, "its row's « Compté »")
            count.forceActiveFocus()
            for (const digit of "4006381333931")
                keyClick(Qt.Key_0 + Number(digit))
            keyClick(Qt.Key_Return)
            compare(mock.rows.length, 0)
            verify(find(table, "inventoryCell-new-name").activeFocus, "unknown: the last row")
            keyClick(Qt.Key_I)
            keyClick(Qt.Key_Return)
            compare(mock.rows.length, 1)
            compare(mock.rows[0].fields.ean, "4006381333931", "begun with its code")
        }

        // Review 34 R34-5: each row written makes the page read the supplies again, and the rows
        // are made anew. What was typed in the next row, and the caret, stay; the row sent shows
        // what it sent until then, and is theirs after.
        function test_a_reload_keeps_what_is_typed_and_the_caret() {
            const table = made()
            find(table, "inventoryCell-stamps-counted").forceActiveFocus()
            keyClick(Qt.Key_1)
            keyClick(Qt.Key_1)
            keyClick(Qt.Key_Return)
            compare(mock.rows.length, 1)
            const below = find(table, "inventoryCell-envelopes-counted")
            verify(below.activeFocus)
            keyClick(Qt.Key_4)
            keyClick(Qt.Key_0)
            compare(find(table, "inventoryCell-stamps-counted").text, "11", "the row sent shows what it sent")
            // The page reads the supplies again: new rows, the stamps counted at 11.
            const groups = JSON.parse(JSON.stringify(table.groups))
            groups[0].supplies[0].stock_text = "11"
            table.groups = groups
            waitForRendering(table)
            const again = find(table, "inventoryCell-envelopes-counted")
            verify(again === below, "the field typed in stays, and a phone's keyboard with it")
            compare(again.text, "40", "what was typed stays")
            verify(again.activeFocus, "the caret is still there")
            compare(again.cursorPosition, 2, "where it was")
            compare(find(table, "inventoryCell-stamps-counted").text, "11", "a reload drops nothing sent before its answer (review 36 R36-4)")
            // Its own answer: written; what was sent is the row's now.
            mock.thingWritten(mock.rows[0].token, JSON.stringify({ kind: "supply", id: "stamps", row: true, problem: "" }))
            compare(find(table, "inventoryCell-stamps-counted").text, "", "what was sent is the row's now")
            compare(find(table, "inventoryCell-stamps-counted").placeholderText, "11")
            keyClick(Qt.Key_Return)
            compare(mock.rows.length, 2)
            compare(mock.rows[1].id, "envelopes")
            compare(mock.rows[1].count, "40", "the next row's count written whole")
        }

        // Review 34 R34-9: a row its writer refused (nothing read again) still holds what was
        // typed, and Enter sends it again.
        function test_a_row_not_taken_is_sent_again() {
            const table = made()
            const unit = find(table, "inventoryCell-stamps-unit")
            unit.forceActiveFocus()
            unit.selectAll()
            keyClick(Qt.Key_P)
            keyClick(Qt.Key_Return)
            compare(mock.rows.length, 1)
            compare(unit.text, "p", "shown as sent")
            unit.forceActiveFocus()
            keyClick(Qt.Key_Return)
            compare(mock.rows.length, 1, "on its way: Enter sends nothing until its answer (review 36 R36-3)")
            // Refused: its typing stays, and Enter sends it again.
            mock.thingWritten(mock.rows[0].token, JSON.stringify({ kind: "supply", id: "stamps", row: true, problem: "A unit does not read." }))
            compare(unit.text, "p", "still there")
            unit.forceActiveFocus()
            keyClick(Qt.Key_Return)
            compare(mock.rows.length, 2, "sent again")
            compare(mock.rows[1].fields, { unit: "p" })
        }

        // Review 36 R36-3: Enter pressed twice on the last row makes one supply; once written,
        // the last row is empty again.
        function test_the_last_row_is_made_once() {
            const table = made()
            const name = find(table, "inventoryCell-new-name")
            name.forceActiveFocus()
            keyClick(Qt.Key_T)
            keyClick(Qt.Key_Return)
            compare(mock.rows.length, 1)
            find(table, "inventoryCell-new-name").forceActiveFocus()
            keyClick(Qt.Key_Return)
            compare(mock.rows.length, 1, "one supply, never two")
            mock.thingWritten("another-token", JSON.stringify({ kind: "supply", row: true, problem: "" }))
            compare(find(table, "inventoryCell-new-name").text, "t", "another row's answer changes nothing here")
            mock.thingWritten(mock.rows[0].token, JSON.stringify({ kind: "supply", id: "t", row: true, problem: "" }))
            compare(find(table, "inventoryCell-new-name").text, "", "made: the last row empty again")
        }

        // ↶ at a row's end: offered once the row is written, for the latest it wrote first; gone
        // once put back, by it or by « Annuler »; still there when putting back was refused.
        function test_a_row_written_is_put_back_from_its_end() {
            const table = made()
            const back = () => find(table, "inventoryBack-stamps")
            verify(!back().enabled, "nothing written, nothing to put back")
            const written = (n, problem) => {
                find(table, "inventoryCell-stamps-counted").forceActiveFocus()
                keyClick(Qt.Key_5)
                keyClick(Qt.Key_Return)
                const token = mock.rows[n].token
                mock.thingWritten(token, JSON.stringify({ kind: "supply", id: "stamps", row: true, problem: problem, done: problem ? null : { id: "stamps", token: token } }))
                return token
            }
            written(0, "Not taken.")
            verify(!back().enabled, "refused: nothing written")
            find(table, "inventoryCell-stamps-counted").clear()
            const first = written(1, "")
            const second = written(2, "")
            verify(back().enabled)
            verify(!find(table, "inventoryBack-envelopes").enabled, "the other row wrote nothing")
            mouseClick(back())
            compare(mock.backs.length, 1)
            compare(mock.backs[0].token, second, "the latest first")
            mock.thingWritten("", JSON.stringify({ kind: "supply", id: "stamps", row: true, taken: second, problem: "Not now." }))
            compare(table.written.stamps.length, 2, "refused: still offered")
            mock.thingWritten("", JSON.stringify({ kind: "supply", id: "stamps", row: true, taken: second, problem: "" }))
            mouseClick(back())
            compare(mock.backs[1].token, first)
            mock.thingWritten("", JSON.stringify({ kind: "supply", id: "stamps", row: true, taken: first, problem: "" }))
            verify(!back().enabled, "all put back")
        }

        // A phone: the cells stacked two by two, each under its name; nothing wider than 412 points.
        function test_a_phone_stacks_the_cells() {
            const table = made()
            table.narrow = true
            table.width = 392
            waitForRendering(table)
            const cell = find(table, "inventoryCell-stamps-ean")
            verify(cell.mapToItem(table, cell.width, 0).x <= table.width + 0.5, "inside the page")
        }
    }
}
