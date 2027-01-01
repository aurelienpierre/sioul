// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre
// qml-test: styled

// Stocks ▸ « Inventaire » as it is drawn: each column's head stands exactly over its cells, on
// every row (a supply's, a lot's, the last one), on windows of 700 to 1900 points, with
// text of 15 and of 22, in French and with every column shown; the heads are whole, the thirteen
// digits of an EAN too, the numbers at the right; the table takes the page's whole width, or
// goes sideways under its name. Made-up supplies. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "formwalk.js" as FormWalk

Item {
    id: root

    width: 300
    height: 300

    ThingsStandIn {
        id: words
    }

    QtObject {
        id: mock

        signal suppliesChanged
        signal viewDisplaysChanged
        signal tasksChanged
        signal thingWritten(string token, string answer)
        property var catalog: words.french
        property var display: ({})
        property var rows: []
        property string status: ""

        function row(id, name, category, area, more) {
            return Object.assign({ id: id, name: name, category: category, area: area, unit: "pièce", buy: "", sell: "", low_at: "", bought_by: "", per_pack: "", project: "", project_title: "", archived: false, stock_text: "4", free_text: "4", planned_text: "", word: "", line: "", ean: "", sku: "", packaging: "", reference: "", buy_vat: "", link: "", note: "", picture: "", expiry: "", counted_today: false, fields: {}, lots: [] }, more)
        }
        function lot(id, batch, expiry, quantity) {
            return { id: id, batch: batch, expiry: expiry, "in": "2026-11-03", order: "", quantity_text: quantity }
        }
        function suppliesPage() {
            const care = [
                mock.row("cream", "Crème de jour à la mauve, peau sensible, sans parfum", "Soins du visage", "leisure", { ean: "3017620422003", packaging: "tube de 50 ml", buy: "12.50", buy_vat: "15.00", low_at: "1", lots: [mock.lot("a", "L24B07", "2027-10-31", "4")] }),
                mock.row("powder", "Poudre libre", "Soins du visage", "", { ean: "4006381333931", stock_text: "7", expiry: "2027-02-28", lots: [mock.lot("b", "P0031", "2027-02-28", "2"), mock.lot("c", "P0044", "2028-06-30", "5")] }),
                mock.row("gloss", "Baume à lèvres", "Soins du visage", "", {})
            ]
            const post = [mock.row("stamps", "Timbres", "Envois", "work+admin", { unit: "carnet", stock_text: "1240", low_at: "100", buy: "1.39", project: "shop", project_title: "Cartes à offrir" })]
            const groups = [{ category: "Envois", supplies: post }, { category: "Soins du visage", supplies: care }]
            return JSON.stringify({ store: true, problem: "", keeps: true, calm: groups, all: groups, archived: [], elsewhere: 0, now_areas: "work", categories: ["Envois", "Soins du visage"], projects: [{ id: "shop", title: "Cartes à offrir" }] })
        }
        function supplyFields() {
            return JSON.stringify([{ id: "shade", name: "Teinte", kind: "line", unit: "", choices: [] }])
        }
        function viewDisplay(view) {
            return JSON.stringify(mock.display[view] || {})
        }
        function setViewDisplay(view, display) {
            const all = Object.assign({}, mock.display)
            all[view] = JSON.parse(display)
            mock.display = all
        }
        function changeRow(token, id, fields, count) {
            mock.rows = mock.rows.concat([{ token: token, id: id, fields: JSON.parse(fields), count: count }])
        }
        function settings(view) {
            return "[]"
        }
        function text(key) {
            return key === "qt-locale" ? "fr_FR" : mock.catalog[key] || key
        }
        function textCounted(key, n) {
            return key === "supplies-lots" ? n + " lots" : key + " " + n
        }
        function textWith(key, name, value) {
            return mock.text(key).replace("{ $" + name + " }", value)
        }
        function textArgs(key, args) {
            return key + " " + args
        }
    }

    Component {
        id: windowMade

        SioulWindow {
            id: window

            theme: Theme {
                compact: window.width < 600
                touch: window.width < 600 || window.turned
            }
            // A phone held sideways.
            property bool turned: false
            readonly property bool compact: window.width < 600
            readonly property alias page: supplies
            readonly property alias drawn: ground

            width: 1200
            height: 800
            visible: true

            Rectangle {
                id: ground

                anchors.fill: parent
                color: window.theme.background

                SuppliesPage {
                    id: supplies

                    anchors.fill: parent
                    sioul: mock
                    theme: window.theme
                    window: window
                }
            }
        }
    }

    TestCase {
        id: test

        name: "InventoryColumns"
        when: windowShown

        function find(item, name) {
            if (!item)
                return null
            if (item.objectName === name)
                return item
            const kids = (item.children || []).concat(item.contentItem && item.contentItem !== item ? [item.contentItem] : [])
            for (const kid of kids) {
                const found = find(kid, name)
                if (found)
                    return found
            }
            return null
        }

        function init() {
            mock.display = ({})
            mock.rows = []
            mock.catalog = words.french
        }

        // The inventory open in a window of its own.
        function shown(width, size) {
            const window = createTemporaryObject(windowMade, root, { width: width })
            verify(window !== null)
            window.font.pixelSize = size
            window.page.tab = "inventory"
            tryVerify(() => find(window.contentItem, "inventoryRow-new") !== null, 3000)
            waitForRendering(window.contentItem)
            return window
        }
        function tableOf(window) {
            return find(window.contentItem, "suppliesInventory").item
        }
        function leftAt(item, over) {
            return item.mapToItem(over, 0, 0).x
        }

        function test_heads_stand_over_their_cells_data() {
            const out = []
            for (const width of [700, 1200, 1350, 1900])
                for (const size of [15, 22])
                    for (const every of [false, true])
                        out.push({ tag: width + " points, text " + size + (every ? ", every column" : ""), width: width, size: size, every: every })
            return out
        }
        function test_heads_stand_over_their_cells(data) {
            if (data.every)
                mock.display = { supplies: { columns: ["category", "area", "counted", "batch", "expiry", "opened", "keeps_months", "limit", "place", "low_at", "unit", "packaging", "per_pack", "ean", "buy", "buy_vat", "sell", "bought_by", "reference", "sku", "link", "project", "in", "order", "note", "fields.shade"] } }
            const window = shown(data.width, data.size)
            const table = tableOf(window)
            verify(table !== null)
            compare(table.shownColumns.length, data.every ? 27 : 15)
            verify(table.width > window.width - 60, "the page's whole width: " + table.width)
            const wrong = []
            for (const key of ["stamps", "cream", "powder", "powder/b", "powder/c", "gloss", "new"]) {
                const row = find(table, "inventoryRow-" + key)
                verify(row !== null, key)
                for (const column of table.shownColumns) {
                    const head = find(table, "inventoryHead-" + column.field)
                    const cell = find(row, "inventoryCell-" + key + "-" + column.field) || find(row, "inventoryRead-" + key + "-" + column.field)
                    if (!head || !cell) {
                        wrong.push(key + " " + column.field + " has no " + (head ? "cell" : "head"))
                        continue
                    }
                    if (Math.abs(leftAt(head, table) - leftAt(cell, table)) > 0.5 || Math.abs(head.width - cell.width) > 0.5)
                        wrong.push(key + " " + column.field + ": head " + leftAt(head, table) + "+" + head.width + ", cell " + leftAt(cell, table) + "+" + cell.width)
                    if (head.truncated)
                        wrong.push(column.field + ": its head is cut, « " + head.text + " »")
                    if (column.kind === "number" && cell.horizontalAlignment !== undefined && find(row, "inventoryCell-" + key + "-" + column.field) && cell.horizontalAlignment !== TextInput.AlignRight)
                        wrong.push(column.field + " is no number at the right")
                }
                const end = find(row, "inventoryEnd-" + key)
                if (!end || Math.abs(leftAt(end, table) + end.width - table.width) > 1)
                    wrong.push(key + ": its end is at " + (end ? leftAt(end, table) + end.width : "none") + " of " + table.width)
            }
            const ean = find(table, "inventoryCell-cream-ean")
            if (ean.contentWidth > ean.width - ean.leftPadding - ean.rightPadding)
                wrong.push("the EAN is cut")
            compare(wrong, [])
        }

        // Wider than the page: it goes sideways, heads and cells as one; the name and the row's
        // end stay; a cell reached by Tab comes into sight.
        function test_sideways_the_name_stays() {
            const window = shown(700, 15)
            const table = tableOf(window)
            verify(table.sideways)
            const name = find(table, "inventoryCell-cream-name")
            const at = leftAt(name, table)
            const last = find(table, "inventoryCell-cream-buy_vat")
            verify(leftAt(last, table) > table.width, "out of sight at first")
            last.forceActiveFocus(Qt.TabFocusReason)
            verify(leftAt(last, table) + last.width <= table.width - table.endWidth + 0.5, "brought into sight")
            fuzzyCompare(leftAt(name, table), at, 0.5, "the name where it was")
            fuzzyCompare(leftAt(find(table, "inventoryHead-buy_vat"), table), leftAt(last, table), 0.5)
            fuzzyCompare(leftAt(find(table, "inventoryHead-name"), table), at, 0.5)
        }

        // A name longer than its column shows its start while no one types there.
        function test_a_cell_keeps_its_start_in_sight() {
            const window = shown(700, 22)
            const name = find(window.contentItem, "inventoryCell-cream-name")
            verify(name.contentWidth > name.width, "longer than its column")
            compare(name.cursorPosition, 0)
            verify(name.positionToRectangle(0).x >= 0, "its start")
            name.forceActiveFocus(Qt.TabFocusReason)
            compare(name.cursorPosition, name.text.length, "typed in: after its words")
            find(window.contentItem, "inventoryCell-gloss-name").forceActiveFocus(Qt.TabFocusReason)
            compare(name.cursorPosition, 0)
        }

        // What a cell holds is drawn, not only set: some of its points are as dark as its words.
        function test_the_words_of_a_cell_are_drawn() {
            const window = shown(1900, 15)
            const drawn = grabImage(window.drawn)
            for (const name of ["inventoryCell-stamps-name", "inventoryCell-cream-batch", "inventoryCell-cream-ean", "inventoryCell-stamps-buy"]) {
                const cell = find(window.contentItem, name)
                const at = cell.mapToItem(window.drawn, 0, 0)
                let dark = 0
                for (let x = 3; x < cell.width - 3; ++x)
                    for (let y = 4; y < cell.height - 4; ++y)
                        if (drawn.red(Math.round(at.x + x), Math.round(at.y + y)) < 110)
                            dark += 1
                verify(dark > 5, name + " « " + cell.text + " »: " + dark)
            }
        }

        // The head stays over the rows as the page scrolls.
        function test_the_head_stays_as_the_page_scrolls() {
            const window = shown(1200, 22)
            window.height = 300
            waitForRendering(window.contentItem)
            const scroll = find(window.contentItem, "suppliesScroll")
            const flick = scroll.contentItem
            const head = find(window.contentItem, "inventoryHead")
            flick.contentY = flick.contentHeight - flick.height
            verify(flick.contentY > 60)
            const top = head.mapToItem(scroll, 0, 0).y
            verify(top >= -0.5 && top < 40, "in sight: " + top)
            // A cell reached by a key comes from under it.
            const first = find(window.contentItem, "inventoryCell-stamps-counted")
            first.forceActiveFocus(Qt.TabFocusReason)
            verify(first.mapToItem(scroll, 0, 0).y >= head.mapToItem(scroll, 0, 0).y + head.height - 0.5, "under the head, not behind it")
        }

        // Typed in key by key, no field loses the keyboard; no column moves meanwhile.
        function test_typing_keeps_the_field_and_the_columns() {
            const window = shown(1200, 15)
            const table = tableOf(window)
            const batch = find(table, "inventoryCell-gloss-batch")
            const before = JSON.stringify(table.widths)
            batch.forceActiveFocus(Qt.TabFocusReason)
            for (let i = 0; i < 30; ++i) {
                keyClick(Qt.Key_W)
                verify(batch.activeFocus && find(table, "inventoryCell-gloss-batch") === batch)
            }
            compare(batch.text.length, 30)
            compare(JSON.stringify(table.widths), before)
        }

        // The page scrolled, the columns chosen anew: « Colonnes » opens from the head too.
        function test_columns_open_from_the_head_and_on_a_phone() {
            const window = shown(1200, 15)
            const drop = find(window.contentItem, "inventoryColumns")
            mouseClick(find(window.contentItem, "inventoryColumnsHead"))
            tryVerify(() => drop.unfolded, 1000)
            drop.fold()
            const phone = shown(412, 15)
            const here = find(phone.contentItem, "inventoryColumnsHere")
            verify(here.visible)
            mouseClick(here)
            tryVerify(() => find(phone.contentItem, "inventoryColumns").unfolded, 1000, "on a phone, over the rows")
        }

        // A phone: each row's cells stacked, a lot's under its supply, nothing past the screen.
        function test_large_words_stack_them() {
            const window = shown(600, 30)
            const table = tableOf(window)
            verify(table.narrow, "no column would hold whole beside the name")
            compare(table.sideways, false)
            const cell = find(window.contentItem, "inventoryCell-cream-expiry")
            verify(cell.width - 16 >= cell.contentWidth && cell.contentWidth > 0, "a whole date")
            verify(!tableOf(shown(700, 15)).narrow)
        }

        // A code read whose supply the domain ticked leaves out: that supply is shown beside the
        // others, the caret in its « Compté », until another choice in the head; an archived one
        // opens on its card.
        function test_a_code_outside_the_filters_shows_its_supply() {
            mock.display = { supplies: { areas: ["work"] } }
            const window = shown(1200, 15)
            const table = tableOf(window)
            verify(find(window.contentItem, "inventoryRow-cream") === null, "left out")
            table.toCode("3017620422003")
            tryVerify(() => {
                const cell = find(window.contentItem, "inventoryCell-cream-counted")
                return cell !== null && cell.activeFocus
            })
            compare(table.typedRows, 0, "no second one begun")
            compare(mock.status, mock.text("supplies-code-outside").replace("{ $name }", "Crème de jour à la mauve, peau sensible, sans parfum"))
            window.page.choose({ areas: ["work", "admin"] })
            verify(find(window.contentItem, "inventoryRow-cream") === null)
        }

        // Hundreds of supplies: a code whose row is far down and not made yet brings it into view,
        // and it stays there as the rows between are made.
        function test_a_code_far_down_comes_into_view() {
            const window = shown(1200, 15)
            const many = []
            for (let i = 0; i < 300; ++i)
                many.push(mock.row("s" + i, "Article " + i, "Envois", "work", { ean: i === 250 ? "4006381333931" : "" }))
            window.page.shown = Object.assign({}, window.page.shown, { all: [{ category: "Envois", supplies: many }] })
            waitForRendering(window.contentItem)
            const table = tableOf(window)
            verify(!table.isMade(250))
            table.toCode("4006381333931")
            const cell = find(window.contentItem, "inventoryCell-s250-counted")
            const inView = () => {
                const y = cell.mapToItem(window.contentItem, 0, 0).y
                return cell.activeFocus && y > 0 && y + cell.height < window.height
            }
            verify(inView())
            verify(!table.isMade(150), "those between at their turn")
            tryVerify(() => table.made >= table.rows.length, 20000)
            waitForRendering(window.contentItem)
            verify(inView())
        }

        function test_a_phone_stacks_them() {
            const window = shown(412, 15)
            const table = tableOf(window)
            verify(table.narrow)
            const wrong = []
            for (const key of ["cream", "powder", "powder/b", "new"])
                for (const column of table.shownColumns) {
                    const cell = find(table, "inventoryCell-" + key + "-" + column.field)
                    if (cell && leftAt(cell, window.contentItem) + cell.width > 412.5)
                        wrong.push(key + " " + column.field)
                }
            compare(wrong, [])
            verify(find(table, "inventoryCell-powder/b-expiry") !== null)
        }

        // Each card of a phone in two columns of one width, whatever they hold, from one supply to
        // the next; nothing moves as a limit comes, as ✓ shows, nor as ↶ takes its place.
        function test_a_phone_s_cells_line_up_and_stay() {
            const window = shown(412, 15)
            const table = tableOf(window)
            const places = key => {
                const row = find(table, "inventoryRow-" + key)
                const out = {}
                for (const column of table.shownColumns) {
                    const cell = find(row, "inventoryCell-" + key + "-" + column.field) || find(row, "inventoryRead-" + key + "-" + column.field)
                    if (cell && cell.visible)
                        out[column.field] = [leftAt(cell, row), cell.width, cell.mapToItem(row, 0, 0).y].map(n => Math.round(n)).join(" ")
                }
                const end = find(row, "inventoryBack-" + key).parent
                out.end = Math.round(leftAt(end, row)) + " " + Math.round(end.mapToItem(row, 0, 0).y)
                return out
            }
            const cream = places("cream")
            const widths = Object.keys(cream).filter(f => f !== "name" && f !== "end").map(f => cream[f].split(" ")[1])
            verify(widths.length >= 14, widths.join())
            verify(widths.every(w => Math.abs(w - widths[0]) <= 1), "one width: " + widths)
            compare(Object.keys(cream).filter(f => f !== "name" && f !== "end").map(f => cream[f].split(" ")[0]).filter((x, i, all) => all.indexOf(x) === i).length, 2, "two places")
            verify(cream.limit !== undefined, "its place kept with no limit")
            compare(places("stamps"), cream, "the same on the next supply")
            compare(places("gloss"), cream, "and on one that says nothing")
            // Typed by a tap: ✓ comes in the place of ↶.
            const cell = find(table, "inventoryCell-gloss-expiry")
            verify((cell.inputMethodHints & Qt.ImhDate) !== 0, "a date's keys")
            cell.forceActiveFocus()
            for (const digit of "31102028")
                keyClick(digit)
            tryVerify(() => find(table, "inventoryWrite-gloss").visible, 1000)
            compare(places("gloss"), cream, "typed")
            // Written: its limit there, and ↶.
            const page = window.page
            const all = page.shown.all.map(g => Object.assign({}, g, { supplies: g.supplies.map(s => s.id === "gloss" ? Object.assign({}, s, { expiry: "2028-10-31", lots: [mock.lot("g", "", "2028-10-31", "4")] }) : s) }))
            table.forget(table.rows[table.placeOf("gloss")], "expiry")
            page.shown = Object.assign({}, page.shown, { all: all, calm: all })
            table.written = { gloss: [{}] }
            tryCompare(find(table, "inventoryRead-gloss-limit"), "text", "31/10/2028")
            waitForRendering(window.contentItem)
            verify(find(table, "inventoryBack-gloss").visible)
            compare(places("gloss"), cream, "written")
        }

        // A phone held sideways: a finger that drags from a field, or from the heads, moves the
        // table and brings no keyboard; a tap types where it fell.
        function test_a_drag_goes_sideways_and_a_tap_types() {
            const window = shown(900, 15)
            window.turned = true
            window.height = 412
            waitForRendering(window.contentItem)
            const table = tableOf(window)
            tryVerify(() => table.sideways)
            const side = find(table, "inventorySide")
            const drag = item => {
                const touch = touchEvent(item)
                const x = item.width - 8
                const y = item.height / 2
                touch.press(0, item, x, y).commit()
                for (let i = 1; i <= 10; ++i) {
                    touch.move(0, item, x - 12 * i, y).commit()
                    wait(10)
                }
                touch.release(0, item, x - 120, y).commit()
            }
            const cell = find(table, "inventoryCell-cream-category")
            for (const from of [cell, find(table, "inventoryCell-cream-name"), find(table, "inventoryHead-category"), find(table, "inventoryHead-name")]) {
                side.contentX = 0
                drag(from)
                tryVerify(() => side.contentX > 40, 1000, from.objectName + " moves the table")
                verify(!window.activeFocusItem || window.activeFocusItem.cursorPosition === undefined, from.objectName + ": no caret, no keyboard")
                tryVerify(() => !side.moving)
            }
            side.contentX = 0
            const tap = touchEvent(cell)
            tap.press(0, cell, 30, cell.height / 2).commit()
            verify(!cell.activeFocus, "not before it is a tap")
            tap.release(0, cell, 30, cell.height / 2).commit()
            tryCompare(cell, "activeFocus", true)
            verify(cell.cursorPosition > 0 && cell.cursorPosition < cell.text.length, "where it fell: " + cell.cursorPosition)
            // Typed in, its field still lets a drag go by.
            drag(cell)
            tryVerify(() => side.contentX > 40, 1000, "from the field typed in")
        }

        // Domaine on the three tabs, kept on this device; a supply without a domain always shows.
        function test_the_domain_narrows_the_three_tabs() {
            const window = shown(1200, 15)
            const page = window.page
            const drop = find(window.contentItem, "suppliesAreas")
            verify(drop.visible)
            const ids = () => page.groups.map(g => g.supplies.map(s => s.id)).reduce((a, b) => a.concat(b), [])
            drop.ticked("leisure")
            compare(mock.display.supplies.areas, ["leisure"])
            compare(ids(), ["cream", "powder", "gloss"])
            compare(tableOf(window).freshArea, "leisure", "what the last row takes")
            for (const tab of ["now", "all"]) {
                page.tab = tab
                compare(ids(), ["cream", "powder", "gloss"], tab)
                verify(drop.visible, tab)
            }
            drop.hoursTicked(true)
            compare(ids(), ["stamps", "powder", "gloss"], "the hours'")
            drop.hoursTicked(false)
            drop.ticked("work+admin+household+leisure")
            compare(ids().length, 4)
            compare(mock.display.supplies.areas, null)
        }
    }
}
