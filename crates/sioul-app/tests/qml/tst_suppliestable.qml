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
        function textCounted(key, n) { return n + " " + key }
        function textArgs(key, args) { return key + " " + args }
        function textWith(key, name, value) { return key + ": " + value }
        property string status: ""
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
            mock.status = ""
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
            for (const field of ["name", "category", "area", "low_at", "packaging", "unit", "ean", "buy", "buy_vat", "sell", "bought_by", "reference", "sku", "link", "project", "note", "counted", "batch", "expiry", "in", "order", "opened", "keeps_months", "limit", "place", "per_pack", "fields.colour"])
                verify(fields.indexOf(field) >= 0, field + " is a column")
            compare(table.shownColumns.map(c => c.field), ["name", "category", "area", "counted", "batch", "expiry", "opened", "keeps_months", "limit", "low_at", "unit", "packaging", "ean", "buy", "buy_vat"], "the usual columns, in a supply's order")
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

        // Enter pressed twice on the last row makes one supply: what was sent goes on in a row of its
        // own until its answer, and the last one is empty at once.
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
            const sent = "inventoryCell-new:" + mock.rows[0].token + "-name"
            compare(find(table, sent).text, "t", "another row's answer changes nothing here")
            compare(find(table, "inventoryCell-new-name").text, "")
            mock.thingWritten(mock.rows[0].token, JSON.stringify({ kind: "supply", id: "t", row: true, problem: "" }))
            tryVerify(() => find(table, sent) === null, 2000, "made: its row is the supply's own")
        }

        // Two new supplies typed without waiting: each is sent with its own words, the caret in an empty
        // last row between them. One refused stays in its row, and Enter there sends it again.
        function test_new_rows_typed_one_after_another() {
            const table = made()
            const name = () => find(table, "inventoryCell-new-name")
            name().forceActiveFocus()
            keyClick(Qt.Key_T)
            keyClick(Qt.Key_Return)
            verify(name().activeFocus)
            compare(name().text, "")
            keyClick(Qt.Key_U)
            keyClick(Qt.Key_Return)
            compare(mock.rows.map(r => [r.id, r.fields.name]), [["", "t"], ["", "u"]])
            compare(name().text, "")
            keyClick(Qt.Key_V)
            const sent = n => "inventoryCell-new:" + mock.rows[n].token + "-name"
            mock.thingWritten(mock.rows[0].token, JSON.stringify({ kind: "supply", id: "", row: true, problem: "Not taken." }))
            mock.thingWritten(mock.rows[1].token, JSON.stringify({ kind: "supply", id: "u", row: true, problem: "", done: { id: "u", token: mock.rows[1].token } }))
            tryVerify(() => find(table, sent(1)) === null)
            compare(name().text, "v", "what is typed in the last row stays")
            verify(name().activeFocus)
            const refused = find(table, sent(0))
            compare(refused.text, "t")
            refused.forceActiveFocus()
            keyClick(Qt.Key_Return)
            compare([mock.rows.length, mock.rows[2].fields.name], [3, "t"])
            // Typed on in it before its answer: that is the supply's, once made.
            refused.forceActiveFocus()
            keyClick(Qt.Key_X)
            mock.thingWritten(mock.rows[2].token, JSON.stringify({ kind: "supply", id: "stamps", row: true, problem: "", done: { id: "stamps", token: mock.rows[2].token } }))
            tryVerify(() => find(table, "inventoryCell-stamps-name").text === "tx")
            tryVerify(() => find(table, "inventoryCell-stamps-name").activeFocus)
            compare(table.sentNew.length, 0)
        }

        // A new supply refused, then emptied: its row goes when the caret leaves it.
        function test_a_refused_new_row_emptied_goes() {
            const table = made()
            find(table, "inventoryCell-new-name").forceActiveFocus()
            keyClick(Qt.Key_T)
            keyClick(Qt.Key_Return)
            const key = "inventoryCell-new:" + mock.rows[0].token + "-name"
            mock.thingWritten(mock.rows[0].token, JSON.stringify({ kind: "supply", id: "", row: true, problem: "Not taken." }))
            find(table, key).forceActiveFocus()
            keyClick(Qt.Key_Escape)
            verify(find(table, key) !== null, "the caret is in it")
            find(table, "inventoryCell-new-name").forceActiveFocus()
            tryVerify(() => find(table, key) === null)
        }

        // The code of a new supply sent leads to its row, never to a second one.
        function test_the_code_of_a_supply_on_its_way_makes_no_second_one() {
            const table = made()
            const at = () => table.rows.length - 1
            table.type(table.rows[at()], "name", "Tea")
            table.type(table.rows[at()], "ean", "9520123456801")
            table.sendRow("new")
            compare(mock.rows.length, 1)
            table.toCode("9520123456801")
            compare(table.shownOf(table.rows[at()], "ean"), "")
            table.type(table.rows[at()], "name", "Tea again")
            table.type(table.rows[at()], "ean", "9520123456801")
            table.sendRow("new")
            compare(mock.rows.length, 1)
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

        // The supplies of the page with lots: the stamps in two, the envelopes in one.
        function withLots() {
            const table = made()
            const groups = JSON.parse(JSON.stringify(table.groups))
            const lot = (id, batch, expiry, quantity) => ({ id: id, batch: batch, expiry: expiry, "in": "", order: "", quantity_text: quantity })
            groups[0].supplies[0].expiry = "2027-01-31"
            groups[0].supplies[0].lots = [lot("one", "A1", "2027-01-31", "5"), lot("two", "B2", "2027-09-30", "7")]
            groups[0].supplies[1].lots = [lot("only", "", "", "40")]
            table.groups = groups
            waitForRendering(table)
            return table
        }
        function typed(table, cell, words) {
            const field = find(table, cell)
            verify(field !== null, cell)
            field.forceActiveFocus()
            field.selectAll()
            for (const key of words)
                keyClick(key)
        }

        // One lot, or none: its number and its date are on the supply's line, sent as typed with the
        // lot they belong to.
        function test_a_lot_is_typed_on_its_supply_s_line() {
            const table = withLots()
            verify(find(table, "inventoryRow-envelopes/only") === null, "one line")
            typed(table, "inventoryCell-envelopes-batch", "l9")
            typed(table, "inventoryCell-envelopes-expiry", "10/26")
            keyClick(Qt.Key_Return)
            compare(mock.rows.length, 1, "one row, one change")
            compare(mock.rows[0].id, "envelopes")
            compare(mock.rows[0].fields, { lot: { item: "only", own_line: false, batch: "l9", expiry: "10/26" } })
            compare(mock.rows[0].count, "")
        }

        // Several lots: a line for each, whose count is its own; the supply's line says how many
        // and the nearest date, and has no cell for them.
        function test_several_lots_have_a_line_each() {
            const table = withLots()
            compare(find(table, "inventoryRead-stamps-batch").text, "2 supplies-lots")
            compare(find(table, "inventoryRead-stamps-expiry").text, "31/01/2027")
            verify(find(table, "inventoryCell-stamps-batch") === null)
            compare(find(table, "inventoryCell-stamps/one-expiry").text, "31/01/2027")
            verify(find(table, "inventoryCell-stamps/one-unit") === null, "a lot's line says its lot alone")
            typed(table, "inventoryCell-stamps/two-counted", "6")
            keyClick(Qt.Key_Return)
            compare(mock.rows[0].id, "stamps")
            compare(mock.rows[0].fields, { lot: { item: "two", own_line: true } })
            compare(mock.rows[0].count, "6")
            verify(find(table, "inventoryCell-envelopes-counted").activeFocus)
            // Written: its own line offers to put it back, not its supply's.
            mock.thingWritten(mock.rows[0].token, JSON.stringify({ kind: "supply", id: "stamps", row: true, problem: "", done: { id: "stamps", token: mock.rows[0].token } }))
            verify(find(table, "inventoryBack-stamps/two").enabled)
            verify(!find(table, "inventoryBack-stamps").enabled)
            // No column of a lot shown: one line a supply.
            table.columns = ["counted", "unit"]
            waitForRendering(table)
            verify(find(table, "inventoryRow-stamps/one") === null)
        }

        // ↑ ↓ pass over the lines that have no such cell.
        function test_the_arrows_pass_over_the_lots() {
            const table = withLots()
            find(table, "inventoryCell-stamps-unit").forceActiveFocus()
            keyClick(Qt.Key_Down)
            verify(find(table, "inventoryCell-envelopes-unit").activeFocus)
            keyClick(Qt.Key_Up)
            verify(find(table, "inventoryCell-stamps-unit").activeFocus)
        }

        // A lot number that reads as a code no supply has is a lot number.
        function test_a_lot_number_may_look_like_a_code() {
            const table = withLots()
            typed(table, "inventoryCell-envelopes-batch", "4006381333931")
            keyClick(Qt.Key_Return)
            compare(mock.rows.length, 1)
            compare(mock.rows[0].fields.lot.batch, "4006381333931")
        }

        // An order's number that ends as a code does, typed by hand or read: the order's, whole.
        function test_an_order_number_is_never_cut() {
            const table = made()
            table.columns = ["counted", "order"]
            waitForRendering(table)
            typed(table, "inventoryCell-stamps-order", "2026000001234507")
            keyClick(Qt.Key_Return)
            compare(mock.rows.length, 1)
            compare(mock.rows[0].fields.lot.order, "2026000001234507")
            // By hand in another field, no supply having such a code.
            mock.rows = []
            const name = find(table, "inventoryCell-envelopes-name")
            name.forceActiveFocus()
            name.cursorPosition = name.text.length
            for (const digit of "2026000001234507") {
                keyClick(digit)
                wait(100)
            }
            keyClick(Qt.Key_Return)
            compare(mock.rows.length, 1)
            verify(mock.rows[0].fields.name.endsWith("2026000001234507"))
            table.destroy()
            // One that is a whole code's length, its last digit the right one.
            const other = made()
            other.columns = ["counted", "order"]
            waitForRendering(other)
            mock.rows = []
            typed(other, "inventoryCell-stamps-order", "9520123456801")
            keyClick(Qt.Key_Return)
            compare(mock.rows.map(r => r.fields.lot.order), ["9520123456801"])
        }

        // A hand scanner types at the caret, wherever it is: after the words of a cell, the code
        // goes to its supply's row and the words stay; after digits typed by hand too.
        function test_a_code_typed_after_words_leaves_them() {
            for (const field of ["name", "buy", "low_at", "link"]) {
                const table = made()
                table.columns = ["counted", "low_at", "buy", "link"]
                waitForRendering(table)
                mock.rows = []
                const cell = find(table, "inventoryCell-stamps-" + field)
                const was = cell.text
                cell.forceActiveFocus()
                cell.cursorPosition = cell.text.length
                for (const key of "3017620422003")
                    keyClick(key)
                keyClick(Qt.Key_Return)
                compare(mock.rows.length, 0, field)
                compare(cell.text, was)
                verify(find(table, "inventoryCell-envelopes-counted").activeFocus, field)
                table.destroy()
            }
            // Unknown: the last row begins with it. In a link, a number no supply has is the link's.
            const table = made()
            table.columns = ["counted", "ean", "link"]
            waitForRendering(table)
            const name = find(table, "inventoryCell-stamps-name")
            name.forceActiveFocus()
            name.cursorPosition = 0
            for (const key of "174006381333931")
                keyClick(key)
            keyClick(Qt.Key_Return)
            compare(mock.rows.length, 0)
            compare(name.text, "Stamps")
            compare(find(table, "inventoryCell-new-ean").text, "4006381333931")
            const link = find(table, "inventoryCell-stamps-link")
            link.forceActiveFocus()
            for (const key of "p4006381333931")
                keyClick(key)
            keyClick(Qt.Key_Return)
            compare(mock.rows[0].fields, { link: "p4006381333931" })
            // A plain number typed after another is a number.
            typed(table, "inventoryCell-stamps-counted", "120")
            keyClick(Qt.Key_Return)
            compare(mock.rows[1] ? mock.rows[1].count : table.pending.stamps.typed.counted, "120")
        }

        // A lot counted to nothing has no line any more: ↶ is on its supply's.
        function test_what_a_line_gone_wrote_is_put_back_from_its_supply_s() {
            const table = withLots()
            typed(table, "inventoryCell-stamps/one-counted", "0")
            keyClick(Qt.Key_Return)
            const done = { id: "stamps", token: mock.rows[0].token }
            mock.thingWritten(mock.rows[0].token, JSON.stringify({ kind: "supply", id: "stamps", row: true, problem: "", done: done }))
            const groups = JSON.parse(JSON.stringify(table.groups))
            groups[0].supplies[0].lots.shift()
            table.groups = groups
            waitForRendering(table)
            const back = find(table, "inventoryBack-stamps")
            verify(back.enabled)
            mouseClick(back)
            compare(mock.backs, [done])
        }

        // A date typed while the lot of the same row is being begun is that lot's.
        function test_a_date_typed_while_its_lot_begins_is_that_lot_s() {
            const table = made()
            typed(table, "inventoryCell-stamps-counted", "3")
            typed(table, "inventoryCell-stamps-batch", "l1")
            keyClick(Qt.Key_Return)
            compare(mock.rows[0].fields.lot, { item: "", own_line: false, begins: true, batch: "l1" })
            typed(table, "inventoryCell-stamps-expiry", "10/27")
            mock.thingWritten(mock.rows[0].token, JSON.stringify({ kind: "supply", id: "stamps", row: true, problem: "", done: { id: "stamps", token: mock.rows[0].token, lot: { item: "begun" } } }))
            const groups = JSON.parse(JSON.stringify(table.groups))
            groups[0].supplies[0].lots = [{ id: "begun", batch: "l1", expiry: "", "in": "", order: "", quantity_text: "3" }]
            table.groups = groups
            waitForRendering(table)
            compare(table.lost, [])
            compare(find(table, "inventoryCell-stamps-expiry").text, "10/27")
            keyClick(Qt.Key_Return)
            compare(mock.rows[1].fields.lot, { item: "begun", own_line: false, expiry: "10/27" })
        }

        // A lot is opened in one press, its row written at once; its day is then a date to change or
        // empty. Its months are its own on its line, the supply's on the supply's; its limit is read.
        function test_a_lot_is_opened_in_one_press() {
            const table = withLots()
            table.columns = ["batch", "opened", "keeps_months", "limit"]
            const groups = JSON.parse(JSON.stringify(table.groups))
            groups[0].supplies[0].keeps_months = "12 months"
            groups[0].supplies[0].expiry = "2026-12-31"
            Object.assign(groups[0].supplies[0].lots[0], { opened: "2026-06-30", keeps_months: "6 months", limit: "2026-12-31" })
            Object.assign(groups[0].supplies[0].lots[1], { limit: "2027-09-30" })
            Object.assign(groups[0].supplies[1].lots[0], { keeps_months: "3 months" })
            table.groups = groups
            waitForRendering(table)
            compare(find(table, "inventoryRead-stamps-limit").text, "31/12/2026")
            compare(find(table, "inventoryRead-stamps/two-limit").text, "30/09/2027")
            compare(find(table, "inventoryCell-stamps/one-opened").text, "30/06/2026")
            verify(find(table, "inventoryOpenToday-stamps/one") === null)
            compare(find(table, "inventoryCell-stamps-keeps_months").text, "12 months")
            compare(find(table, "inventoryCell-stamps/two-keeps_months").placeholderText, "12 months")
            compare(find(table, "inventoryRead-envelopes-keeps_months").text, "supplies-keeps-of-lot: 3 months")
            const today = find(table, "inventoryOpenToday-stamps/two")
            verify(today.visible)
            mouseClick(today)
            compare(mock.rows.length, 1, "one press")
            compare(mock.rows[0].fields, { lot: { item: "two", own_line: true, opened: Qt.formatDate(new Date(), "dd/MM/yyyy") } })
            typed(table, "inventoryCell-stamps/one-keeps_months", "9m")
            keyClick(Qt.Key_Return)
            compare(mock.rows[1].fields, { lot: { item: "one", own_line: true, keeps_months: "9m" } })
            typed(table, "inventoryCell-stamps-keeps_months", "24m")
            keyClick(Qt.Key_Return)
            compare(mock.rows[2].fields, { keeps_months: "24m" })
            // Emptied: the opening day taken off.
            const day = find(table, "inventoryCell-stamps/one-opened")
            day.forceActiveFocus()
            day.selectAll()
            keyClick(Qt.Key_Backspace)
            compare(table.pending["stamps/one"].typed, { opened: "" })
        }

        // A domain is ticked, never typed: the row is written at once; then the same for the
        // others of its category that say none.
        function test_a_domain_is_chosen_and_given_to_the_others() {
            const table = made()
            const groups = JSON.parse(JSON.stringify(table.groups))
            groups[0].supplies[1].area = ""
            table.groups = groups
            waitForRendering(table)
            const cell = find(table, "inventoryCell-envelopes-area")
            compare(cell.text, "", "unsaid: nothing")
            compare(find(table, "inventoryCell-stamps-area").text, "area-filter-admin")
            table.choose("envelopes", "area", "work+admin")
            compare(mock.rows.length, 1)
            compare(mock.rows[0].fields, { area: "work+admin" })
            const menu = table.openChoices(find(table, "inventoryCell-stamps-area"), "stamps", "area")
            compare(menu.unsaid, ["envelopes"])
            table.sendRow("stamps", menu.unsaid)
            compare(mock.rows.length, 2)
            compare(mock.rows[1].id, "stamps")
            compare(mock.rows[1].fields, { area: "admin", also: ["envelopes"] })
            menu.close()
        }

        // ✓ at a row's end writes what was typed, and ↶ takes its place once written.
        function test_the_end_writes_the_row() {
            const table = made()
            const write = find(table, "inventoryWrite-stamps")
            verify(!write.visible)
            typed(table, "inventoryCell-stamps-counted", "9")
            verify(write.visible)
            mouseClick(write)
            compare(mock.rows.length, 1)
            compare(mock.rows[0].count, "9")
            verify(!write.visible, "on its way")
        }

        // The last row takes the domain the page is filtered on.
        function test_the_last_row_takes_the_domain_shown() {
            const table = made()
            table.freshArea = "household"
            typed(table, "inventoryCell-new-name", "t")
            keyClick(Qt.Key_Return)
            compare(mock.rows[0].fields.area, "household")
        }

        // Hundreds of supplies: the first rows and the last at once, the others after; a code read
        // goes to its row, made or not yet.
        function test_many_supplies_come_a_few_at_a_time() {
            const table = made()
            const many = []
            for (let i = 0; i < 120; ++i)
                many.push(Object.assign(root.row("s" + i, "Supply " + i, "Post", "box", "1"), { ean: i === 110 ? "4006381333931" : "" }))
            table.groups = [{ category: "Post", supplies: many }]
            verify(find(table, "inventoryRow-s5") !== null && find(table, "inventoryRow-new") !== null)
            verify(find(table, "inventoryRow-s110") === null, "not yet")
            table.toCode("4006381333931")
            verify(find(table, "inventoryCell-s110-counted").activeFocus, "its row")
            keyClick(Qt.Key_Up)
            verify(find(table, "inventoryCell-s109-counted").activeFocus)
            verify(find(table, "inventoryRow-s60") === null, "those between at their turn")
            const other = made()
            other.groups = table.groups
            tryVerify(() => find(other, "inventoryRow-s119") !== null, 5000, "all of them, by themselves")
        }

        // A letter typed changes the words of its own cell, and no other row reads anything again.
        function test_a_letter_touches_its_own_row_alone() {
            const table = made()
            const many = []
            for (let i = 0; i < 20; ++i)
                many.push(root.row("s" + i, "Supply " + i, "Post", "box", "1"))
            table.groups = [{ category: "Post", supplies: many }]
            waitForRendering(table)
            const others = many.map(s => table.lines[s.id]).filter(l => l.key !== "s3")
            compare(others.length, 19)
            let told = 0
            for (const line of others)
                line.keptChanged.connect(() => ++told)
            const before = table.turns
            typed(table, "inventoryCell-s3-counted", "12")
            compare(table.turns, before + 2)
            compare(table.lines.s3.kept.typed, { counted: "12" })
            compare(told, 0, "no other row told")
            compare(table.typedRows, 1)
            keyClick(Qt.Key_Escape)
            compare(table.typedRows, 0)
            compare(find(table, "inventoryCell-s3-counted").text, "")
        }

        function given(table, change) {
            const groups = JSON.parse(JSON.stringify(table.groups))
            change(groups[0].supplies)
            table.groups = groups
            waitForRendering(table)
        }
        function lotOf(id, expiry, quantity) {
            return { id: id, batch: id.toUpperCase(), expiry: expiry, "in": "", order: "", quantity_text: quantity }
        }

        // A date typed for a lot that is used up before Enter is never written for the lot that
        // took its place: said above the rows, until put away; what is typed next goes nowhere.
        function test_words_of_a_lot_gone_are_never_another_s() {
            const table = withLots()
            typed(table, "inventoryCell-envelopes-expiry", "10/")
            given(table, supplies => supplies[1].lots = [lotOf("next", "2028-01-31", "3")])
            const cell = find(table, "inventoryCell-envelopes-expiry")
            compare(cell.text, "31/01/2028", "the lot there now")
            verify(!cell.activeFocus)
            const note = find(table, "inventoryLost")
            verify(note !== null)
            compare(table.lost, [{ name: "Envelopes", words: "supplies-col-expiry 10/" }])
            compare(table.typedRows, 0)
            table.sendRow("envelopes")
            compare(mock.rows.length, 0)
            find(table, "inventoryLostAway").clicked()
            compare(table.lost.length, 0)
        }

        // One lot becomes two as its date is typed: the words and the caret go to its own line, and
        // what was typed of the supply stays on the supply's; then two become one: they come back.
        function test_words_of_a_lot_follow_its_line() {
            const table = withLots()
            typed(table, "inventoryCell-envelopes-counted", "9")
            typed(table, "inventoryCell-envelopes-expiry", "10/26")
            given(table, supplies => supplies[1].lots = [lotOf("only", "", "3"), lotOf("next", "2028-01-31", "3")])
            const cell = find(table, "inventoryCell-envelopes/only-expiry")
            compare(cell.text, "10/26")
            tryVerify(() => cell.activeFocus)
            compare(find(table, "inventoryCell-envelopes-counted").text, "9")
            keyClick(Qt.Key_Return)
            compare(mock.rows.length, 1)
            compare(mock.rows[0].fields, { lot: { item: "only", own_line: true, expiry: "10/26" } })
            compare(mock.rows[0].count, "")
            // Refused: the words are there again, and go with the lot as it is left alone.
            mock.thingWritten(mock.rows[0].token, JSON.stringify({ kind: "supply", row: true, problem: "Not now." }))
            table.forget(table.rows.find(r => table.keyOf(r) === "envelopes"), "counted")
            typed(table, "inventoryCell-envelopes/only-counted", "2")
            given(table, supplies => supplies[1].lots = [lotOf("only", "", "3")])
            verify(find(table, "inventoryRow-envelopes/only") === null)
            compare(find(table, "inventoryCell-envelopes-expiry").text, "10/26")
            compare(find(table, "inventoryCell-envelopes-counted").text, "2")
            compare(table.lost.length, 0)
            table.sendRow("envelopes")
            compare(mock.rows[1].fields, { lot: { item: "only", own_line: false, expiry: "10/26" } })
            compare(mock.rows[1].count, "2")
        }

        // Nothing in stock: the words begin a lot, and say so, so that one come in since keeps its own.
        function test_words_with_nothing_in_stock_begin_a_lot() {
            const table = withLots()
            given(table, supplies => supplies[1].lots = [])
            typed(table, "inventoryCell-envelopes-batch", "n")
            typed(table, "inventoryCell-envelopes-counted", "3")
            keyClick(Qt.Key_Return)
            compare(mock.rows[0].fields, { lot: { item: "", own_line: false, begins: true, batch: "n" } })
            mock.thingWritten(mock.rows[0].token, JSON.stringify({ kind: "supply", row: true, problem: "A lot came." }))
            given(table, supplies => supplies[1].lots = [lotOf("came", "", "3")])
            compare(table.lost.length, 1)
            compare(find(table, "inventoryCell-envelopes-batch").text, "CAME")
        }

        // A domain ticked while the one before is being written is written too, at its answer; one
        // ticked and taken back meanwhile goes back.
        function test_two_choices_before_an_answer_are_both_written() {
            const table = made()
            table.choose("stamps", "area", "admin+work")
            table.choose("stamps", "area", "admin+work+leisure")
            compare(mock.rows.length, 1, "its order on its way")
            compare(find(table, "inventoryCell-stamps-area").text, "area-filter-work · area-filter-admin · area-filter-leisure")
            mock.thingWritten(mock.rows[0].token, JSON.stringify({ kind: "supply", row: true, problem: "", done: { id: "stamps" } }))
            compare(mock.rows.length, 2)
            compare(mock.rows[1].fields, { area: "admin+work+leisure" })
            table.choose("stamps", "area", "admin")
            mock.thingWritten(mock.rows[1].token, JSON.stringify({ kind: "supply", row: true, problem: "", done: { id: "stamps" } }))
            compare(mock.rows.length, 3)
            compare(mock.rows[2].fields, { area: "admin" }, "back to what the row said before both")
            mock.thingWritten(mock.rows[2].token, JSON.stringify({ kind: "supply", row: true, problem: "", done: { id: "stamps" } }))
            compare(mock.rows.length, 3)
        }

        // What a row sent is not sent again with what was typed in it since.
        function test_what_was_written_is_not_sent_twice() {
            const table = made()
            typed(table, "inventoryCell-stamps-counted", "7")
            keyClick(Qt.Key_Return)
            typed(table, "inventoryCell-stamps-unit", "p")
            mock.thingWritten(mock.rows[0].token, JSON.stringify({ kind: "supply", row: true, problem: "", done: { id: "stamps" } }))
            compare(find(table, "inventoryCell-stamps-unit").text, "p")
            compare(mock.rows.length, 1, "words wait for Enter")
            keyClick(Qt.Key_Return)
            compare(mock.rows[1].fields, { unit: "p" })
            compare(mock.rows[1].count, "")
        }

        // The code of a supply the page's filters leave out never begins another one: the page is
        // asked to show it; typed as the last row's own EAN, nothing is made either.
        function test_a_code_of_a_supply_not_shown_makes_no_second_one() {
            const table = made()
            table.known = [{ id: "powder", name: "Powder", ean: "4006381333931", archived: false }]
            const asked = []
            table.hiddenAsked.connect(supply => asked.push(supply.id))
            typed(table, "inventoryCell-stamps-counted", "4006381333931")
            keyClick(Qt.Key_Return)
            compare(asked, ["powder"])
            compare(table.typedRows, 0, "the last row is not begun")
            typed(table, "inventoryCell-new-name", "t")
            typed(table, "inventoryCell-new-ean", "04006381333931")
            table.sendRow("new")
            compare(mock.rows.length, 0)
            compare(asked, ["powder", "powder"])
            compare(mock.status, "supplies-code-taken: Powder")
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
