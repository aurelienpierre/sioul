// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Supplies (docs/supplies.md): the page (SuppliesPage.qml) at a phone's
// width, 412 points, on a stand-in for Sioul: the calm view first, by
// category, each line its name and what is free, "low" as a quiet word; the
// full view one tab away, its stock and prices, the archived folded; nothing
// past the screen's edge; the page's sentence while nothing is kept. A
// supply's card (SupplyCard.qml): a new one made with its first count; on
// one kept, a field saved as it changes, "Received…" and "Count again…" in
// place, its planned tasks and history as links. What a task done used
// (SuppliesUsed.qml, SupplyLines.qml): a line changed, added, taken off, and
// "How many came in?" filled with what it is bought by. Products and their
// items: the items first expired first, their details, Received… with an
// expiry and a batch; "More"; a code read from the page (a known EAN opens
// its product with "Add an item", an unknown one a new product with its EAN);
// "Look it up" filling what is empty only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtTest
import "../../qml"
import "cardcheck.js" as CardCheck

Item {
    id: root

    width: 412
    height: 891

    Theme {
        id: testTheme
    }

    // Made up: invented supplies, no real shop.
    QtObject {
        id: mock

        signal suppliesChanged
        signal tasksChanged
        signal supplyFound(string ean, string found)
        property bool keeps: true
        property var calls: []
        // What the movement asked in place answers ("" for done).
        property string movedAnswer: ""

        function row(id, name, category, line, word) {
            return { id: id, name: name, category: category, area: "work", unit: "", buy: "1.39", sell: "", low_at: "10", bought_by: "50", project: "", project_title: "", archived: false, stock: 12, planned: 3, free: 9, stock_text: "12", planned_text: "3 planned", free_text: "9 left", word: word, line: line, ean: "", sku: "", packaging: "", reference: "", buy_vat: "", link: "", note: "", picture: "", fields: {}, expiry: "", expiry_text: "" }
        }
        function suppliesPage() {
            if (!mock.keeps)
                return JSON.stringify({ store: true, problem: "", keeps: false, calm: [], all: [], archived: [], elsewhere: 0, categories: [], projects: [] })
            const stamps = mock.row("stamps", "Stamps with a rather long name that wraps on a phone", "Post", "9 left · 3 planned · low", "low")
            const envelopes = Object.assign(mock.row("envelopes", "Envelopes", "Post", "40 left", ""), { counted_today: true })
            const food = Object.assign(mock.row("food", "Cat food", "Home", "2 left", ""), { area: "leisure" })
            const tape = Object.assign(mock.row("tape", "Tape", "Post", "1 left", ""), { archived: true })
            return JSON.stringify({ store: true, problem: "", keeps: true, calm: [{ category: "Post", supplies: [envelopes, stamps] }], all: [{ category: "Home", supplies: [food] }, { category: "Post", supplies: [envelopes, stamps] }], archived: [tape], elsewhere: 1, categories: ["Home", "Post"], projects: [{ id: "shop", title: "Gift cards" }] })
        }
        function supplyCard(id) {
            const card = mock.row(id, "Stamps", "Post", "9 left · 3 planned · low", "low")
            card.planned_tasks = [{ uid: "sale-1", title: "Gift card 50 €", quantity: "1", day: "" }]
            card.history = [{ id: "u1", kind: "used", when: "Tuesday 17 November", line: "Used: 1", after: "11", task: "sale-0", task_title: "Gift card 20 €" }, { id: "c1", kind: "count", when: "Monday 16 November", line: "Counted: 12", after: "12", task: "", task_title: "" }]
            card.resupplied = null
            card.resupply = null
            card.under_zero = false
            card.ean = id === "envelopes" ? "4006381333931" : ""
            card.items = [{ id: "box-b", quantity: 2, quantity_text: "2", came_in: "2026-09-02", came_in_text: "supplies-item-in", expiry: "2027-01-31", expiry_text: "supplies-expires", batch: "L0912", order: "", order_mail: "", order_mail_title: "", opening: true, line: "2 · in on 2 September · use by 31 January 2027 · batch L0912" }, { id: "box-a", quantity: 10, quantity_text: "10", came_in: "2026-12-03", came_in_text: "", expiry: "2027-06-30", expiry_text: "", batch: "", order: "", order_mail: "", order_mail_title: "", opening: false, line: "10 · in on 3 December · use by 30 June 2027" }]
            card.used_up = [{ id: "box-0", quantity: 0, quantity_text: "0", came_in: "2026-06-01", came_in_text: "", expiry: "", expiry_text: "", batch: "", order: "", order_mail: "", order_mail_title: "", opening: false, line: "0 · in on 1 June" }]
            card.field_defs = [{ id: "colour", name: "Colour", kind: "line", unit: "", choices: [] }]
            card.same_ean = null
            return JSON.stringify(card)
        }
        function saveSupply(id, change, first, item) {
            mock.calls.push({ what: "saveSupply", id: id, change: JSON.parse(change), first: first, item: JSON.parse(item) })
            return JSON.stringify({ id: id === "" ? "gift-cards" : id, error: "" })
        }
        function supplyFields() {
            return JSON.stringify([{ id: "colour", name: "Colour", kind: "line", unit: "", choices: [] }])
        }
        function supplyItemAdded(id, change, quantity) {
            mock.calls.push({ what: "supplyItemAdded", id: id, change: JSON.parse(change), quantity: quantity })
            return mock.movedAnswer
        }
        function supplyItemChanged(id, item, change) {
            mock.calls.push({ what: "supplyItemChanged", id: id, item: item, change: JSON.parse(change) })
            return ""
        }
        function supplyItemCounted(id, item, quantity) {
            mock.calls.push({ what: "supplyItemCounted", id: id, item: item, quantity: quantity })
            return ""
        }
        // A code read: the envelopes' EAN is known; any other is not; a GS1 code holds an expiry and a batch.
        function supplyCodeRead(supply, codes) {
            const text = JSON.parse(codes)[0].text
            const known = text.indexOf("4006381333931") >= 0
            const gs1 = text.startsWith("(01)")
            const reading = { kind: gs1 ? "gs1" : "product", gtin: known ? "4006381333931" : "9520123456788", expiry: gs1 ? "2027-01-31" : "", best_before: false, batch: gs1 ? "ABC1" : "", count: null, kilograms: null, link: "", text: "" }
            return JSON.stringify({ reading: reading, line: "EAN " + reading.gtin, product: known ? { id: "envelopes", title: "Envelopes" } : null, count: gs1 ? "12" : "", can_look_up: true, nothing: false })
        }
        // Each code in words: a plain EAN with Look it up, anything else without.
        function supplyCodesSaid(codes) {
            return JSON.stringify(JSON.parse(codes).map(c => ({ line: "said " + c.text, can_look_up: c.format === "EAN-13" })))
        }
        function supplyLookUp(ean) {
            mock.calls.push({ what: "supplyLookUp", ean: ean })
        }
        function supplyCompare(ean) {
            return "https://www.google.com/search?tbm=shop&q=" + ean
        }
        function supplyField(action, id, name, kind) {
            mock.calls.push({ what: "supplyField", action: action, id: id, name: name, kind: kind })
            return ""
        }
        function supplyMoved(id, kind, quantity) {
            mock.calls.push({ what: "supplyMoved", id: id, kind: kind, quantity: quantity })
            return mock.movedAnswer
        }
        function taskSupplies(uid) {
            return JSON.stringify({
                keeps: true,
                choices: [{ id: "stamps", name: "Stamps", unit: "", quantity: 0, text: "Stamps" }, { id: "envelopes", name: "Envelopes", unit: "", quantity: 0, text: "Envelopes" }, { id: "cards", name: "Gift cards", unit: "", quantity: 0, text: "Gift cards" }],
                planned: [{ id: "stamps", name: "Stamps", unit: "", quantity: 1, text: "1 Stamps" }],
                used: uid === "resupply" ? [] : uid === "shared" ? [{ id: "stamps", name: "Stamps", unit: "", quantity: 1, text: "1 Stamps" }, { id: "stamps", name: "Stamps", unit: "", quantity: 3, text: "3 Stamps", by: "bob@example.org" }] : [{ id: "stamps", name: "Stamps", unit: "", quantity: 1, text: "1 Stamps" }],
                done: true,
                turn: false,
                said: "Used 1 Stamps.",
                resupply: uid === "resupply" ? { id: "stamps", name: "Stamps", unit: "", quantity: 50, text: "50" } : null
            })
        }
        function setSuppliesUsed(uid, uses) {
            mock.calls.push({ what: "setSuppliesUsed", uid: uid, uses: JSON.parse(uses) })
            return ""
        }
        function supplyArrived(uid, quantity) {
            mock.calls.push({ what: "supplyArrived", uid: uid, quantity: quantity })
            return ""
        }
        function text(key) {
            return key === "qt-locale" ? "en_GB" : key
        }
        function textCounted(key, n) {
            return key + " " + n
        }
        function textWith(key, name, value) {
            return key + ": " + value
        }
        function textArgs(key, args) {
            return key + " " + args
        }
        function settings(view) {
            return "[]"
        }
        // The views' displays kept on this device (`view_display`), and the inventory's rows.
        property var display: ({})
        function viewDisplay(view) {
            return JSON.stringify(mock.display[view] || {})
        }
        function setViewDisplay(view, display) {
            const all = Object.assign({}, mock.display)
            all[view] = JSON.parse(display)
            mock.display = all
        }
        function changeRow(token, id, fields, count) {
            mock.calls.push({ what: "changeRow", id: id, fields: JSON.parse(fields), count: count })
        }
    }

    // The window, as the page sees it.
    QtObject {
        id: shell

        property bool compact: true
        property var opened: []
        function openTask(uid) {
            shell.opened.push(uid)
        }
        function openCard(ref) {
            shell.opened.push(ref)
        }
    }

    SuppliesPage {
        id: page

        anchors.fill: parent
        sioul: mock
        theme: testTheme
        window: shell
    }

    CodeScan {
        id: scan

        sioul: mock
        theme: testTheme
        camera: false
        property var got: null
        property bool gotLookUp: false
        onRead: (codes, lookUp) => {
            scan.got = codes
            scan.gotLookUp = lookUp
        }
    }

    SuppliesUsed {
        id: used

        sioul: mock
        theme: testTheme
    }

    TestCase {
        name: "Supplies"
        when: windowShown

        // Every item under `item` that passes `test`, its views' content too.
        function every(item, test, out) {
            if (!item)
                return out
            if (test(item))
                out.push(item)
            const kids = (item.children || []).concat(item.contentItem && item.contentItem !== item ? [item.contentItem] : [])
            for (let i = 0; i < kids.length; ++i)
                every(kids[i], test, out)
            return out
        }

        // An item by its objectName under `item`, its views' content too.
        function find(item, name) {
            if (!item)
                return null
            if (item.objectName === name)
                return item
            const kids = (item.children || []).concat(item.contentItem && item.contentItem !== item ? [item.contentItem] : [])
            for (let i = 0; i < kids.length; ++i) {
                const found = find(kids[i], name)
                if (found !== null)
                    return found
            }
            return null
        }

        // Every item shown, past the right edge of the screen: its name and its right edge.
        function past(item, found) {
            if (!item || !item.visible)
                return found
            const right = item.mapToItem(root, item.width, 0).x
            if (item.width > 0 && right > root.width + 0.5)
                found.push((item.objectName || item.text || item.toString()) + " ends at " + Math.round(right))
            // What scrolls inside its own edge (the tabs' row) is never drawn past it.
            if (item.clip === true)
                return found
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                past(kids[i], found)
            if (item.contentItem && item.contentItem !== item)
                past(item.contentItem, found)
            return found
        }

        // Every label shown under `item`, in the order drawn, each item once.
        function labels(item, found, seen) {
            seen = seen || new Set()
            if (!item || !item.visible || seen.has(item))
                return found
            seen.add(item)
            // A Label, or words that select and copy (CopyText.qml).
            if (item.text !== undefined && item.text !== "" && (item instanceof Label || item instanceof TextEdit))
                found.push(item.text)
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                labels(kids[i], found, seen)
            if (item.contentItem && item.contentItem !== item)
                labels(item.contentItem, found, seen)
            return found
        }

        function init() {
            mock.keeps = true
            mock.calls = []
            mock.movedAnswer = ""
            page.tab = "now"
            page.archivedShown = false
            page.reload()
            waitForRendering(page)
        }

        // The calm view first: what now is for, by category, each line its name and what is free;
        // "low" a quiet word in the line's own muted colour, never a colour of its own.
        function test_the_calm_view_first() {
            compare(page.tab, "now")
            const shown = labels(page, [])
            verify(shown.indexOf("Post") >= 0 && shown.indexOf("Home") < 0, shown.join(" | "))
            verify(shown.indexOf("9 left · 3 planned · low") > shown.indexOf("Stamps with a rather long name that wraps on a phone"))
            verify(shown.indexOf("Cat food") < 0, "leisure's supply waits for its time")
            verify(shown.indexOf("supplies-elsewhere 1") >= 0, "those for other times said in one line")
            const line = find(page, "supplyLine:stamps")
            compare(line.color, testTheme.muted)
        }

        function test_the_page_fits_a_phone_s_width() {
            compare(past(page, []).join("; "), "", "nothing past 412 points")
            page.tab = "all"
            page.archivedShown = true
            waitForRendering(page)
            compare(past(page, []).join("; "), "", "the full view either")
        }

        // Every supply one tab away, whatever the hour, its stock and prices; the archived folded.
        function test_the_full_view_one_tab_away() {
            const tabs = find(page, "suppliesTabs")
            verify(tabs !== null && tabs.visible)
            tabs.chosen("all")
            waitForRendering(page)
            let shown = labels(page, [])
            verify(shown.indexOf("Cat food") >= 0 && shown.indexOf("Home") >= 0, shown.join(" | "))
            verify(shown.some(t => t.indexOf("supplies-in-stock: 12") >= 0 && t.indexOf("supplies-buy-at: 1.39") >= 0), shown.join(" | "))
            verify(shown.indexOf("Tape") < 0, "the archived folded")
            verify(find(page, "supplyArchived:tape") === null, "folded")
            page.archivedShown = true
            waitForRendering(page)
            const tape = find(page, "supplyArchived:tape")
            verify(tape !== null && tape.visible, "unfolded, its card one press away")
            // The head's search and Catégorie narrow « Tout »; « Maintenant » has no tools (a door).
            page.query = "cat"
            verify(labels(page, []).indexOf("Cat food") >= 0)
            page.query = "nothing like it"
            compare(page.groups.length, 0)
            page.query = ""
            page.tab = "now"
            verify(!find(page, "viewHeadToolsLine").visible, "a door: no tools' line")
        }

        // « Inventaire », the third tab (side cards, step 10): the same supplies as a table, made
        // the first time it opens; « Colonnes » offers every field, the person's own among them, and keeps
        // what is ticked on this device; the search and Catégorie narrow it as « Tout ».
        function test_the_inventory_is_a_third_tab() {
            const tabs = find(page, "suppliesTabs")
            verify(tabs.model.some(t => t.id === "inventory"), "a third tab")
            verify(find(page, "inventoryHead") === null, "not made before it opens")
            tabs.chosen("inventory")
            compare(page.tab, "inventory")
            tryVerify(() => find(page, "inventoryRow-stamps") !== null, 2000, "a row per supply")
            verify(find(page, "inventoryRow-new") !== null, "the last row makes one")
            verify(find(page, "supplyRow:stamps") === null, "the list's rows give way to the table")
            const columns = find(page, "inventoryColumns")
            verify(columns.visible)
            verify(columns.options.some(o => o.id === "fields.colour"), "a field of the person's own is a column")
            columns.picked(["counted", "ean", "fields.colour"])
            compare(mock.display.supplies.columns, ["counted", "ean", "fields.colour"], "kept on this device")
            tryVerify(() => find(page, "inventoryCell-stamps-fields.colour") !== null, 2000)
            verify(find(page, "inventoryCell-stamps-unit") === null, "unticked: gone")
            page.query = "cat"
            tryVerify(() => find(page, "inventoryRow-stamps") === null && find(page, "inventoryRow-food") !== null, 2000, "the search narrows the table")
            page.query = ""
            // « Pas encore comptés »: what was counted today leaves the table.
            const categories = find(page, "suppliesCategories")
            verify(categories.extras.some(e => e.id === "uncounted"))
            categories.extraToggled("uncounted", true)
            tryVerify(() => find(page, "inventoryRow-envelopes") === null, 2000, "counted today: out")
            verify(find(page, "inventoryRow-stamps") !== null, "not counted yet: in")
            categories.extraToggled("uncounted", false)
            tryVerify(() => find(page, "inventoryRow-envelopes") !== null, 2000)
            page.tab = "now"
            mock.display = ({})
        }

        // Nothing kept yet: one sentence saying what the page is for; no tabs; « Nouveau » makes one.
        function test_an_empty_page_says_what_it_is_for() {
            mock.keeps = false
            page.reload()
            waitForRendering(page)
            const shown = labels(page, [])
            verify(shown.indexOf("supplies-help") >= 0, shown.join(" | "))
            verify(!find(page, "suppliesTabs").visible)
            verify(find(page, "suppliesNew") === null, "no « Nouvelle fourniture »: « Nouveau » makes one")
        }

        // A new supply: its fields, its first count, made at Save, its card then shown.
        function test_a_new_supply_with_its_first_count() {
            page.startNew()
            const card = page.card.item
            tryVerify(() => card.opened)
            verify(card.fresh)
            find(card.contentItem, "supplyName").text = "Gift cards"
            find(card.contentItem, "supplyCategory").text = "Shop"
            find(card.contentItem, "supplyLowAt").text = "5"
            find(card.contentItem, "supplyFirstCount").text = "12"
            card.make()
            const saved = mock.calls.filter(c => c.what === "saveSupply")
            compare(saved.length, 1, JSON.stringify(mock.calls))
            compare([saved[0].id, saved[0].change.name, saved[0].change.category, saved[0].change.low_at, saved[0].first].join("|"), "|Gift cards|Shop|5|12")
            compare(card.supplyId, "gift-cards", "its card shown once made")
            verify(!card.fresh)
            card.close()
        }

        // A supply's card: a field saved as it changes; Received… asked in place; its planned
        // tasks and history open their task.
        function test_a_supply_s_card() {
            page.open("stamps")
            const card = page.card.item
            tryVerify(() => card.opened)
            compare(find(card.contentItem, "supplyStock").text, "12")
            // Its fields on its side card alone (side cards, step 9): none here.
            verify(!find(card.contentItem, "supplyLowAt").visible, "no second way to change a field")
            verify(find(card.contentItem, "supplyEdit").visible)
            // Pressed (the card is taller than a phone: the button may sit below the fold).
            find(card.contentItem, "supplyReceived").clicked()
            compare(card.asking, "received")
            const field = find(card.contentItem, "supplyMovedField")
            verify(field.visible)
            field.text = "50"
            find(card.contentItem, "supplyMovedOk").clicked()
            const moved = mock.calls.filter(c => c.what === "supplyItemAdded")
            compare(moved.length, 1, JSON.stringify(mock.calls))
            compare([moved[0].id, JSON.stringify(moved[0].change), moved[0].quantity].join("|"), "stamps|{}|50", "a new item, nothing known of it but its count")
            compare(card.asking, "", "done: the field goes")
            // Count again, refused: said, the field kept.
            mock.movedAnswer = "supplies-number-unreadable"
            card.ask("count")
            field.text = "many"
            card.moved()
            compare(card.problem, "supplies-number-unreadable")
            compare(card.asking, "count")
            // « Modifier »: this card closes, its side card opens for its fields.
            shell.opened = []
            find(card.contentItem, "supplyEdit").clicked()
            tryVerify(() => !card.opened)
            compare(shell.opened.length, 1)
            compare([shell.opened[0].kind, shell.opened[0].itemId], ["supply", "stamps"])
        }

        // A supply's card closes by its ✕ at its top right (DialogHead.qml), no foot under
        // it; a new supply's form keeps Cancel and Save, and no ✕.
        function test_a_supply_s_card_closes_by_its_cross() {
            page.open("stamps")
            const card = page.card.item
            tryVerify(() => card.opened)
            verify(!card.footer.visible, "no foot")
            compare(CardCheck.problems(card.contentItem.parent, { body: card.contentItem }), [])
            CardCheck.all(card.header, c => c.visible === true && CardCheck.cross(c, "ui-close"))[0].clicked()
            tryVerify(() => !card.opened)
            page.startNew()
            const fresh = page.card.item
            tryVerify(() => fresh.opened)
            verify(fresh.footer.visible, "Cancel and Save")
            compare(CardCheck.all(fresh.header, c => c.visible === true && CardCheck.cross(c, "ui-close")).length, 0, "no ✕ on a form not made")
            fresh.close()
        }

        // Its items, first expired first, the used up folded; an item's details and its count;
        // Received… with an expiry and a batch.
        function test_a_product_s_items() {
            page.open("stamps")
            const card = page.card.item
            tryVerify(() => card.opened)
            const items = find(card.contentItem, "supplyItems")
            verify(items !== null && items.visible)
            let shown = labels(items, [])
            verify(shown.indexOf("2 · in on 2 September · use by 31 January 2027 · batch L0912") >= 0, shown.join(" | "))
            verify(shown.indexOf("2 · in on 2 September · use by 31 January 2027 · batch L0912") < shown.indexOf("10 · in on 3 December · use by 30 June 2027"), "first expired first")
            verify(shown.indexOf("0 · in on 1 June") < 0, "the used up folded")
            card.usedUpShown = true
            waitForRendering(card.contentItem)
            verify(labels(items, []).indexOf("0 · in on 1 June") >= 0)
            card.countItem("box-a", "9")
            const counted = mock.calls.filter(c => c.what === "supplyItemCounted")
            compare(counted.length, 1)
            compare([counted[0].item, counted[0].quantity].join("|"), "box-a|9")
            card.itemChange("box-b", "batch", "L0913")
            const changed = mock.calls.filter(c => c.what === "supplyItemChanged")
            compare(JSON.stringify(changed[0].change), JSON.stringify({ batch: "L0913" }))
            // Received… with its expiry and batch.
            card.ask("received")
            find(card.contentItem, "supplyMovedField").text = "24"
            find(card.contentItem, "supplyItemExpiry").date = "2027-03-31"
            find(card.contentItem, "supplyItemBatch").text = "L1"
            card.moved()
            const added = mock.calls.filter(c => c.what === "supplyItemAdded")
            compare([JSON.stringify(added[0].change), added[0].quantity].join("|"), JSON.stringify({ expiry: "2027-03-31", batch: "L1" }) + "|24")
            card.close()
        }

        // "More" shows the rest of a new product's fields, its own fields among them.
        function test_more_shows_the_rest() {
            page.startNew()
            const card = page.card.item
            tryVerify(() => card.opened)
            verify(find(card.contentItem, "supplyEan").visible, "the EAN first")
            verify(find(card.contentItem, "supplyPackaging").visible, "the packaging first")
            verify(!labels(card.contentItem, []).some(t => t === "supplies-field-buy-vat"), "prices behind More")
            // At a phone's height « More » sits below the fold: scrolled to, as a finger would.
            const more = find(card.contentItem, "supplyMore")
            const flick = card.contentItem.contentItem
            flick.contentY = Math.max(0, Math.min(more.mapToItem(flick.contentItem, 0, 0).y - 40, flick.contentHeight - flick.height))
            waitForRendering(card.contentItem)
            mouseClick(more)
            waitForRendering(card.contentItem)
            const shown = labels(card.contentItem, [])
            verify(shown.indexOf("supplies-field-buy-vat") >= 0 && shown.indexOf("supplies-field-sku") >= 0 && shown.indexOf("Colour") >= 0, shown.join(" | "))
            compare(past(card.contentItem, []).join("; "), "", "nothing past a phone's edge")
            card.fieldChanged("colour", "Kraft")
            compare(card.freshFields.colour, "Kraft", "kept until it is made")
            card.close()
        }

        // A code read from the page: a known EAN opens its product, an item offered with what a
        // GS1 code said; an unknown one starts a new product, its EAN filled, its first item's expiry kept.
        function test_a_code_read_from_the_page() {
            page.fromCode([{ text: "(01)04006381333931(17)270131(10)ABC1", format: "Data Matrix", gs1: true }])
            const card = page.card.item
            tryVerify(() => card.opened)
            compare(card.supplyId, "envelopes")
            const from = find(card.contentItem, "supplyFromCode")
            verify(from !== null && from.visible)
            find(card.contentItem, "supplyCodeItem").clicked()
            compare(card.asking, "received")
            compare(find(card.contentItem, "supplyMovedField").text, "12", "the code's count")
            compare(find(card.contentItem, "supplyItemExpiry").date, "2027-01-31")
            compare(find(card.contentItem, "supplyItemBatch").text, "ABC1")
            card.close()
            page.fromCode([{ text: "(01)09520123456788(17)270131(10)ABC1", format: "Data Matrix", gs1: true }])
            tryVerify(() => card.opened)
            verify(card.fresh)
            compare(find(card.contentItem, "supplyEan").text, "9520123456788")
            compare(find(card.contentItem, "supplyFirstCount").text, "12")
            find(card.contentItem, "supplyName").text = "Hand cream"
            card.make()
            const saved = mock.calls.filter(c => c.what === "saveSupply")
            compare(saved[0].change.ean, "9520123456788")
            compare(JSON.stringify(saved[0].item), JSON.stringify({ expiry: "2027-01-31", batch: "ABC1" }), "its first item's expiry and batch")
            card.close()
        }

        // "Look it up" only on a press, and what it found fills only what is empty.
        function test_look_it_up_fills_what_is_empty() {
            page.startNew()
            const card = page.card.item
            tryVerify(() => card.opened)
            find(card.contentItem, "supplyEan").text = "4006381333931"
            find(card.contentItem, "supplyName").text = "My envelopes"
            compare(mock.calls.filter(c => c.what === "supplyLookUp").length, 0, "nothing asked by itself")
            mouseClick(find(card.contentItem, "supplyLookUp"))
            compare(mock.calls.filter(c => c.what === "supplyLookUp").length, 1)
            mock.supplyFound("4006381333931", JSON.stringify({ name: "Kraft envelopes", packaging: "100 pieces", picture: "", source: "Open Products Facts" }))
            compare(find(card.contentItem, "supplyName").text, "My envelopes", "what was typed stays")
            compare(find(card.contentItem, "supplyPackaging").text, "100 pieces", "what was empty is filled")
            compare(card.lookedUp, "supplies-look-up-found: Open Products Facts")
            card.close()
        }

        // "Read a code" on a computer: an image with no code says so in one line, the card
        // stays. Codes found are said in words and the card waits (the person's word of 5 December
        // 2026): nothing is given before Use it; several are listed, one chosen by a tap or
        // the arrows; Enter uses it; Read again clears the list; Use it and look it up, for
        // a plain EAN alone. No camera there.
        function test_read_a_code_from_an_image() {
            scan.got = null
            scan.begin()
            tryVerify(() => scan.opened)
            verify(!find(scan.contentItem, "codeCamera").visible, "no camera on a computer")
            // A paste is read off the window's thread; its codes come back by a signal.
            scan.paste()
            tryCompare(scan, "problem", "supplies-code-none")
            verify(scan.opened)
            verify(!find(scan.contentItem, "codeReading").visible, "nothing being read any more")
            const two = [{ text: "4006381333931", raw: "4006381333931", symbology: "]E0", format: "EAN-13", gs1: false }, { text: "(01)09520123456788(17)270131", format: "DataMatrix", gs1: true }]
            scan.found(two)
            compare(scan.got, null, "nothing given by itself")
            verify(scan.opened, "the card waits")
            const lines = () => every(scan.contentItem, c => c.objectName === "codeLine" && c.visible, [])
            compare(lines().map(l => l.contentItem.text).join(" | "), "said 4006381333931 | said (01)09520123456788(17)270131")
            compare(find(scan.contentItem, "codeFound").text, "supplies-code-found 2")
            verify(find(scan.contentItem, "codeLookUp").visible, "a plain EAN: Use it and look it up")
            // The second chosen by a tap, the first again by the arrow, the second by the other.
            mouseClick(lines()[1])
            compare(scan.chosen, 1)
            verify(!find(scan.contentItem, "codeLookUp").visible, "not for a GS1 code")
            keyClick(Qt.Key_Up)
            compare(scan.chosen, 0)
            keyClick(Qt.Key_Down)
            compare(scan.chosen, 1)
            // Read again: the list gone, nothing given.
            mouseClick(find(scan.contentItem, "codeAgain"))
            compare(lines().length, 0)
            compare(scan.got, null)
            // Enter uses the chosen one, as the reader gave it.
            scan.found(two)
            keyClick(Qt.Key_Return)
            compare(scan.got.length, 1)
            compare(scan.got[0].text, "4006381333931")
            compare(scan.got[0].raw, "4006381333931")
            verify(!scan.gotLookUp)
            tryVerify(() => !scan.opened)
            // Use it and look it up.
            scan.begin()
            tryVerify(() => scan.opened)
            scan.found([two[0]])
            find(scan.contentItem, "codeLookUp").clicked()
            verify(scan.gotLookUp, "the lookup asked for, on that press")
            tryVerify(() => !scan.opened)
        }

        // What a code filled on a new product is said, with Undo putting the fields back; a
        // lookup asked with the code is asked once the EAN is in; on a product kept, its EAN
        // filled when empty, Undo empties it again; "Add an item with this expiry and batch".
        function test_a_code_s_fields_are_said_and_undone() {
            page.startNew()
            const card = page.card.item
            tryVerify(() => card.opened)
            find(card.contentItem, "supplyEan").text = "111"
            const read = JSON.parse(mock.supplyCodeRead("", JSON.stringify([{ text: "(01)09520123456788(17)270131(10)ABC1", format: "DataMatrix", gs1: true }])))
            card.fromCode(read, false)
            verify(find(card.contentItem, "supplyCodeFilled").visible)
            compare(card.codeFilled.line, "supplies-code-filled: supplies-code-filled-ean, supplies-code-filled-count, supplies-code-filled-expiry, supplies-code-filled-batch")
            compare(find(card.contentItem, "supplyEan").text, "9520123456788")
            mouseClick(find(card.contentItem, "supplyCodeUndo"))
            compare(find(card.contentItem, "supplyEan").text, "111", "put back")
            compare(find(card.contentItem, "supplyFirstCount").text, "")
            compare(JSON.stringify(card.freshItem), "{}")
            verify(!find(card.contentItem, "supplyCodeFilled").visible)
            // With the lookup asked: asked once the EAN is in.
            mock.calls = []
            const plain = JSON.parse(mock.supplyCodeRead("", JSON.stringify([{ text: "9520123456788", format: "EAN-13", gs1: false }])))
            card.fromCode(plain, true)
            compare(mock.calls.filter(c => c.what === "supplyLookUp").map(c => c.ean).join(" "), "9520123456788")
            // Nothing found: said plainly, never silent.
            mock.supplyFound("9520123456788", JSON.stringify({ none: true, line: "supplies-look-up-none" }))
            compare(card.lookedUp, "supplies-look-up-none")
            card.close()
        }

        // A code fills only what it holds: the box's plain EAN read after its medicine code keeps the
        // first item's expiry and batch; another product's code starts it afresh (review of the
        // interface batch, S1). "Use it and look it up" on a product holding another EAN looks
        // nothing up: the card's EAN is not the code's (S2).
        function test_a_plain_ean_keeps_the_lot_its_code_filled() {
            page.startNew()
            const card = page.card.item
            tryVerify(() => card.opened)
            const code = text => JSON.parse(mock.supplyCodeRead("", JSON.stringify([{ text: text, format: "DataMatrix", gs1: text.startsWith("(") }])))
            card.fromCode(code("(01)09520123456788(17)270131(10)ABC1"), false)
            card.fromCode(code("9520123456788"), false)
            compare([card.freshItem.expiry, card.freshItem.batch].join(" "), "2027-01-31 ABC1", "kept")
            card.fromCode(code("4006381333931"), false)
            compare([card.freshItem.expiry, card.freshItem.batch].join("|"), "|", "another product: afresh")
            card.close()
            page.open("envelopes")
            const kept = page.card.item
            tryVerify(() => kept.opened)
            mock.calls = []
            kept.fromCode(code("9520123456788"), true)
            compare(mock.calls.filter(c => c.what === "supplyLookUp").length, 0, "another product's EAN: nothing looked up")
            kept.close()
        }

        // What a task done used: a line changed, one added, one taken off, then saved.
        function test_what_a_task_done_used() {
            used.ask("sale")
            tryVerify(() => used.opened)
            compare(JSON.stringify(used.lines), JSON.stringify([{ id: "stamps", quantity: 1 }]))
            const quantity = find(used.contentItem, "supplyQuantity:0")
            quantity.text = "2"
            quantity.editingFinished()
            compare(JSON.stringify(used.lines), JSON.stringify([{ id: "stamps", quantity: 2 }]))
            // Each change makes the rows again: the old ones gone before the next press.
            wait(20)
            mouseClick(find(used.contentItem, "supplyAdd"))
            compare(JSON.stringify(used.lines), JSON.stringify([{ id: "stamps", quantity: 2 }, { id: "envelopes", quantity: 1 }]))
            wait(20)
            mouseClick(find(used.contentItem, "supplyRemove:0"))
            compare(JSON.stringify(used.lines), JSON.stringify([{ id: "envelopes", quantity: 1 }]))
            wait(20)
            // A quantity that is no number: put back, nothing changed.
            const again = find(used.contentItem, "supplyQuantity:0")
            again.text = "a few"
            again.editingFinished()
            compare(JSON.stringify(used.lines), JSON.stringify([{ id: "envelopes", quantity: 1 }]))
            used.save()
            const saved = mock.calls.filter(c => c.what === "setSuppliesUsed")
            compare(saved.length, 1)
            compare(JSON.stringify(saved[0].uses), JSON.stringify([{ id: "envelopes", quantity: 1 }]))
            verify(!used.opened)
        }

        // Review-2 S10: two people's lines of one supply on a shared task stay
        // theirs through a change: the line naming its owner keeps it (`by`),
        // the line naming nobody gets none, a line added names nobody.
        function test_each_line_keeps_its_owner() {
            used.ask("shared")
            tryVerify(() => used.opened)
            compare(JSON.stringify(used.lines), JSON.stringify([{ id: "stamps", quantity: 1 }, { id: "stamps", quantity: 3, by: "bob@example.org" }]))
            const quantity = find(used.contentItem, "supplyQuantity:1")
            quantity.text = "2"
            quantity.editingFinished()
            compare(JSON.stringify(used.lines), JSON.stringify([{ id: "stamps", quantity: 1 }, { id: "stamps", quantity: 2, by: "bob@example.org" }]))
            wait(20)
            mouseClick(find(used.contentItem, "supplyAdd"))
            compare(JSON.stringify(used.lines), JSON.stringify([{ id: "stamps", quantity: 1 }, { id: "stamps", quantity: 2, by: "bob@example.org" }, { id: "envelopes", quantity: 1 }]))
            used.save()
            const saved = mock.calls.filter(c => c.what === "setSuppliesUsed" && c.uid === "shared")
            compare(JSON.stringify(saved[0].uses[1]), JSON.stringify({ id: "stamps", quantity: 2, by: "bob@example.org" }))
        }

        // A task to resupply done: how many came in, filled with what it is usually bought by.
        function test_how_many_came_in() {
            used.arrive("resupply")
            tryVerify(() => used.opened)
            compare(used.mode, "arrived")
            const count = find(used.contentItem, "suppliesArrivedCount")
            compare(count.text, "50")
            count.text = "40"
            used.save()
            const arrived = mock.calls.filter(c => c.what === "supplyArrived")
            compare(arrived.length, 1)
            compare(arrived[0].uid + "|" + arrived[0].quantity, "resupply|40")
        }
    }
}
