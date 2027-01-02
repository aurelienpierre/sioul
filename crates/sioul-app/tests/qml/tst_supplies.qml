// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Supplies (docs/supplies.md): the page (SuppliesPage.qml) at a phone's
// width, 412 points, on a stand-in for Sioul: the calm view first, by
// category, each line its name and what is free, "low" as a quiet word; the
// full view one tab away, its stock and prices, the archived folded; nothing
// past the screen's edge; the page's sentence while nothing is kept. A
// press on a supply opens its side card (its block: tst_supplyblock.qml).
// What a task done used (SuppliesUsed.qml, SupplyLines.qml): a line changed,
// added, taken off, and "How many came in?" filled with what it is bought
// by. A code read from the page, read by the forms' thread: a known EAN
// opens its product's side card with what the code says, an unknown one a
// new supply's card filled with its EAN and its count, with that first lot's
// expiry and batch when the code holds them. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtTest
import "../../qml"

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
        signal viewDisplaysChanged
        signal tasksChanged
        property bool keeps: true
        property var calls: []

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
        // The fields a person made for every supply (`supplies::fields`), for the inventory's columns.
        function supplyFields() {
            return JSON.stringify([{ id: "colour", name: "Colour", kind: "line", unit: "", choices: [] }])
        }
        // A code read: the envelopes' EAN is known; any other is not; a GS1 code holds an expiry and a batch.
        function codeRead(codes) {
            if (codes.length === 0)
                return { nothing: true }
            const text = codes[0].text
            const known = text.indexOf("4006381333931") >= 0
            const gs1 = text.startsWith("(01)")
            const reading = { kind: gs1 ? "gs1" : "product", gtin: known ? "4006381333931" : "9520123456788", expiry: gs1 ? "2027-01-31" : "", best_before: false, batch: gs1 ? "ABC1" : "", count: null, kilograms: null, link: "", text: "" }
            // A medicine's code no supply has: Health's medicines come with it.
            if (text === "3400930000137")
                return { reading: Object.assign(reading, { gtin: text }), line: "EAN " + text, product: null, count: "", can_look_up: false, nothing: false }
            if (text.indexOf("3400930000120") >= 0)
                return { reading: Object.assign(reading, { gtin: "3400930000120" }), line: "use by 31 January 2027", product: null, count: "", can_look_up: false, nothing: false, which: [{ id: "thyro", name: "Thyrolan" }, { id: "ferro", name: "Ferrolin" }] }
            return { reading: reading, line: "EAN " + reading.gtin, product: known ? { id: "envelopes", title: "Envelopes" } : null, count: gs1 ? "12" : "", can_look_up: true, nothing: false }
        }
        // The forms' thread: a code read answered a moment later, by `thingWritten`.
        signal thingWritten(string token, string answer)
        function supplyAct(token, act, json) {
            const args = JSON.parse(json)
            mock.calls.push({ what: "supplyAct", act: act, args: args })
            const answer = { kind: "supply", act: act, id: act === "box-new" ? "ferrolin-80" : "", title: act === "box-new" ? "Ferrolin" : "", problem: "", read: act === "code-read" ? mock.codeRead(args.codes) : null }
            Qt.callLater(() => mock.thingWritten(token, JSON.stringify(answer)))
        }
        property string status: ""
        // Each code in words: a plain EAN with Look it up, anything else without.
        function supplyCodesSaid(codes) {
            return JSON.stringify(JSON.parse(codes).map(c => ({ line: "said " + c.text, can_look_up: c.format === "EAN-13" })))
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

    // The window, as the page sees it: its card host records what it is asked to make.
    QtObject {
        id: shell

        property bool compact: true
        property var opened: []
        property var made: []
        readonly property QtObject cardHost: QtObject {
            function startNew(kind, fill, details, code) {
                shell.made.push({ kind: kind, fill: fill, details: details, code: code })
                return true
            }
        }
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

    function found(item, test) {
        const out = root.all(item, test, [])
        return out.filter((c, i) => out.indexOf(c) === i)
    }

    function all(item, test, out) {
        out = out || []
        if (!item)
            return out
        const kids = (item.children || []).concat(item.data || [])
        const seen = []
        for (let i = 0; i < kids.length; ++i) {
            const kid = kids[i]
            if (!kid || seen.indexOf(kid) >= 0)
                continue
            seen.push(kid)
            if (test(kid))
                out.push(kid)
            if (kid.children !== undefined || kid.data !== undefined)
                root.all(kid, test, out)
            if (kid.contentItem !== undefined && kid.contentItem !== null && kid.contentItem !== kid && seen.indexOf(kid.contentItem) < 0)
                root.all(kid.contentItem, test, out)
            if (kid.item !== undefined && kid.item !== null && typeof kid.item === "object" && kid.status !== undefined) {
                if (test(kid.item))
                    out.push(kid.item)
                root.all(kid.item, test, out)
            }
        }
        return out
    }

    SignalSpy {
        id: allSpy

        target: scan
        signalName: "all"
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
            mock.status = ""
            shell.opened = []
            shell.made = []
            page.tab = "now"
            page.archivedShown = false
            page.reload()
            waitForRendering(page)
        }

        // Let go after a while unseen (PageKeeper.qml), Supplies made again gives back its tab, its
        // words searched and its categories ticked; asked another tab then, it shows it.
        function test_supplies_made_again_give_back_their_filters() {
            page.tab = "all"
            page.query = "rice"
            page.categories = ["food"]
            const state = JSON.parse(JSON.stringify(page.keptState()))
            page.tab = "now"
            page.query = ""
            page.categories = []
            page.restoreState(state)
            compare([page.tab, page.query, JSON.stringify(page.categories)], ["all", "rice", JSON.stringify(["food"])])
            page.tab = "now"
            compare(page.tab, "now", "asked another tab: shown")
            page.query = ""
            page.categories = []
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
            // The head's search and Catégorie narrow « Tout »; « Pour maintenant » has them too.
            page.query = "cat"
            verify(labels(page, []).indexOf("Cat food") >= 0)
            page.query = "nothing like it"
            compare(page.groups.length, 0)
            page.query = ""
            page.tab = "now"
            verify(find(page, "suppliesAreas") !== null, "the same filters for what now is for")
            page.query = "stamps"
            compare(page.groups.map(g => g.supplies.length), [1])
            page.query = ""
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
            verify(shown.indexOf("supplies-help-short") >= 0, shown.join(" | "))
            verify(!find(page, "suppliesTabs").visible)
            verify(find(page, "suppliesNew") === null, "no « Nouvelle fourniture »: « Nouveau » makes one")
        }

        // A press on a supply, in the calm view or an archived one, opens its side card (card-unity
        // step 14): no dialog of the page's own any more.
        function test_a_press_opens_its_side_card() {
            mouseClick(find(page, "supplyRow:stamps"))
            compare(JSON.stringify(shell.opened.pop()), JSON.stringify({ kind: "supply", itemId: "stamps" }))
            page.tab = "all"
            page.archivedShown = true
            waitForRendering(page)
            find(page, "supplyArchived:tape").clicked()
            compare(shell.opened.pop().itemId, "tape")
            verify(page.card === undefined, "no supply dialog on the page")
        }

        // A code read from the page goes to the forms' thread, never read on the window's: a known
        // EAN opens its product's side card with what the code says (nothing looked up: Sioul knows
        // it); an unknown one opens a new supply's card where you are, its EAN filled and its count
        // as its first count; a code with an expiry or a batch fills that first lot's expiry and batch
        // beside its count, all written once at its making, its block offering no lot of it
        // again (review 85 R85-1); a code that says nothing is said in the status line.
        function test_a_code_read_opens_the_side_card_filled() {
            page.fromCode([{ text: "(01)04006381333931(17)270131(10)ABC1", format: "Data Matrix", gs1: true }], true)
            const act = mock.calls.filter(c => c.what === "supplyAct")[0]
            compare([act.act, act.args.id, act.args.codes[0].text].join("|"), "code-read||(01)04006381333931(17)270131(10)ABC1")
            compare(shell.opened.length, 0, "nothing opened before the answer")
            tryVerify(() => shell.opened.length === 1, 2000)
            const opened = shell.opened[0]
            compare([opened.kind, opened.itemId, opened.code.lookUp, opened.code.read.reading.batch].join("|"), "supply|envelopes|false|ABC1")
            // Unknown, a plain EAN: a new supply's card, its EAN and its count.
            page.fromCode([{ text: "9520123456788", format: "EAN-13", gs1: false }], false)
            tryVerify(() => shell.made.length === 1, 2000)
            compare(shell.made[0].kind, "supply")
            compare(JSON.stringify(shell.made[0].fill), JSON.stringify({ ean: "9520123456788" }))
            compare(shell.made[0].code, null, "nothing left for its block")
            // Unknown, with a count, an expiry and a batch: the first count and its lot, filled once.
            page.fromCode([{ text: "(01)09520123456788(17)270131(10)ABC1", format: "Data Matrix", gs1: true }], false)
            tryVerify(() => shell.made.length === 2, 2000)
            compare(JSON.stringify(shell.made[1].fill), JSON.stringify({ ean: "9520123456788", stock: "12", expiry: "2027-01-31", batch: "ABC1" }), "the count with its lot")
            compare(shell.made[1].code, null, "nothing left for its block: no lot offered again")
            // The lookup asked: the code goes to its block, marked made, which offers no lot of it.
            page.fromCode([{ text: "(01)09520123456788(17)270131(10)ABC1", format: "Data Matrix", gs1: true }], true)
            tryVerify(() => shell.made.length === 3, 2000)
            compare([shell.made[2].code.made, shell.made[2].code.lookUp, shell.made[2].fill.stock].join("|"), "true|true|12")
            // Nothing read: said.
            page.fromCode([], false)
            tryCompare(mock, "status", "supplies-code-none")
            compare(shell.opened.length + shell.made.length, 4, "nothing opened")
        }

        // A medicine's code no supply has is no new product: which medicine it is, asked once,
        // then its own supply's card, with what the box said.
        function test_a_medicine_s_code_unknown_asks_which_medicine() {
            const code = { text: "(01)03400930000120(17)270131(10)ABC1", format: "Data Matrix", gs1: true }
            page.fromCode([code], true)
            const boxes = () => root.found(page, c => c.objectName === "healthBoxWhich")
            tryVerify(() => boxes().length === 1 && boxes()[0].opened, 2000, "« Cette boîte est : »")
            compare(shell.made.length, 0, "no new product")
            const which = boxes()[0]
            root.found(which.contentItem, c => c.objectName === "healthBoxIs:ferro")[0].clicked()
            root.found(which.footer, c => c.objectName === "dialogMain")[0].clicked()
            const act = mock.calls.filter(c => c.act === "box-new")[0]
            compare([act.args.medicine, act.args.name, act.args.codes[0].text].join("|"), "ferro||" + code.text)
            tryVerify(() => shell.opened.length === 1, 2000)
            compare([shell.opened[0].itemId, shell.opened[0].title, shell.opened[0].code.read.reading.batch, shell.opened[0].code.lookUp].join("|"), "ferrolin-80|Ferrolin|ABC1|false")
            compare(shell.made.length, 0)
            verify(!page.keepMade)
        }

        // The same code typed in the inventory asks the same; with Health off (no medicines given),
        // the last row begins with it, as with any product's.
        function test_a_medicine_s_code_typed_in_the_inventory() {
            find(page, "suppliesTabs").chosen("inventory")
            tryVerify(() => find(page, "inventoryRow-new") !== null, 2000)
            const table = find(page, "suppliesInventory").made
            table.toCode("3400930000120")
            const boxes = () => root.found(page, c => c.objectName === "healthBoxWhich")
            tryVerify(() => boxes().length === 1 && boxes()[0].opened, 2000)
            compare(table.shownOf(table.rows[table.rows.length - 1], "ean"), "", "no new product")
            boxes()[0].close()
            table.toCode("3400930000137")
            tryVerify(() => table.shownOf(table.rows[table.rows.length - 1], "ean") === "3400930000137", 2000)
            compare(shell.made.length + shell.opened.length, 0)
            table.forget(table.rows[table.rows.length - 1], "ean")
            verify(!page.keepMade)
        }

        // "Read a code" on a computer: an image with no code says so in one line, the card
        // stays. Codes found are said in words and the card waits (the person's word of 5 December
        // 2026): nothing is given before Use it; several are listed, one chosen by a tap or
        // the arrows; Enter uses it, a plain EAN to be looked up when Sioul does not know it,
        // with no second button (28 December 2026); Read again clears the list. No camera there.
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
            compare(find(scan.footer, "codeLookUp"), null, "one button uses it, and looks it up")
            // The second chosen by a tap, the first again by the arrow, the second by the other.
            mouseClick(lines()[1])
            compare(scan.chosen, 1)
            keyClick(Qt.Key_Up)
            compare(scan.chosen, 0)
            keyClick(Qt.Key_Down)
            compare(scan.chosen, 1)
            // Read again: the list gone, nothing given.
            // The foot's row places its buttons at its next frame (DialogFoot.qml).
            waitForRendering(scan.footer)
            mouseClick(find(scan.footer, "codeAgain"))
            compare(lines().length, 0)
            compare(scan.got, null)
            // Enter uses the chosen one, as the reader gave it.
            scan.found(two)
            keyClick(Qt.Key_Return)
            compare(scan.got.length, 1)
            compare(scan.got[0].text, "4006381333931")
            compare(scan.got[0].raw, "4006381333931")
            verify(scan.gotLookUp, "a plain EAN: looked up on that press, when Sioul does not know it")
            tryVerify(() => !scan.opened)
            // A code that may not be looked up (here, a GS1 one): used, nothing asked.
            scan.begin()
            tryVerify(() => scan.opened)
            scan.found([two[1]])
            keyClick(Qt.Key_Return)
            verify(!scan.gotLookUp, "nothing asked for it")
            tryVerify(() => !scan.opened)
        }

        // Several codes in one image: all of them in one press; asked for several boxes, all of them
        // at once, and the card closes on a computer.
        function test_every_code_of_an_image() {
            allSpy.clear()
            const two = [{ text: "4006381333931", raw: "4006381333931", symbology: "]E0", format: "EAN-13", gs1: false, near: ["AAAA"] }, { text: "9520123456788", format: "EAN-13", gs1: false }]
            scan.takesAll = false
            scan.begin()
            tryVerify(() => scan.opened)
            scan.found(two)
            verify(!find(scan.footer, "codeAll").visible, "what takes one alone is offered no more")
            scan.takesAll = true
            scan.found([two[0]])
            verify(!find(scan.footer, "codeAll").visible, "one code: nothing else to take")
            scan.found(two)
            waitForRendering(scan.footer)
            mouseClick(find(scan.footer, "codeAll"))
            compare(allSpy.count, 1)
            compare(allSpy.signalArguments[0][0].map(c => c.text), ["4006381333931", "9520123456788"])
            compare(allSpy.signalArguments[0][0][0].near, ["AAAA"], "the picture beside its code goes with it")
            tryVerify(() => !scan.opened)
            scan.begin(true)
            tryVerify(() => scan.opened)
            const reader = scan.images
            reader.codes = []
            scan.readImages(["a.png"])
            compare(scan.problem, "supplies-code-none", "no code in it: said")
            verify(scan.opened, "the card stays")
            reader.codes = two
            scan.readImages(["b.png"])
            compare(allSpy.count, 2)
            reader.codes = []
            tryVerify(() => !scan.opened)
            scan.several = false
        }

        // Several images at once: one without a code is counted and said after the last, the card
        // left open; the card closed before the last, its codes are given all the same.
        function test_images_read_together_are_none_lost() {
            allSpy.clear()
            const reader = scan.images
            const one = text => [{ text: text, format: "EAN-13", gs1: false }]
            reader.later = true
            scan.begin(true)
            tryVerify(() => scan.opened)
            scan.readImages(["a.png", "b.png", "c.png"])
            reader.imageRead(one("9520123456788"))
            reader.imageRead([])
            verify(scan.opened, "one is still to read")
            reader.imageRead(one("9520123456795"))
            compare(allSpy.count, 2)
            verify(scan.opened, "one had no code")
            compare(scan.problem, "boxes-images-none 1")
            scan.readImages(["a.png", "b.png"])
            compare(scan.problem, "")
            reader.imageRead(one("9520123456788"))
            scan.close()
            tryVerify(() => !scan.opened)
            reader.imageRead(one("9520123456795"))
            compare(allSpy.count, 4, "chosen for boxes, given though the card is closed")
            // Chosen for one code, then closed: it fills nothing of a card opened since.
            scan.begin()
            tryVerify(() => scan.opened)
            scan.readImages(["a.png"])
            scan.close()
            tryVerify(() => !scan.opened)
            scan.begin()
            tryVerify(() => scan.opened)
            reader.imageRead(one("9520123456788"))
            compare(scan.codes.length, 0)
            compare(allSpy.count, 4)
            reader.later = false
            scan.close()
            scan.several = false
        }

        // The boxes read: from any tab, over the inventory; on the others, one line leads to them.
        function test_boxes_read_wait_over_the_inventory() {
            const pile = find(page, "suppliesBoxes")
            page.tab = "now"
            verify(!pile.visible)
            page.boxesFrom([{ text: "9520123456788" }])
            compare(page.tab, "inventory")
            verify(pile.visible)
            const call = mock.calls.filter(c => c.what === "supplyAct" && c.act === "boxes" && c.args.do === "add").pop()
            compare(call.args.codes, [{ text: "9520123456788" }])
            mock.thingWritten("boxes", JSON.stringify({ kind: "supply", act: "boxes", problem: "", boxes: [{ id: "b1", code: "9520123456788", quantity: "1", supply: "", known: "" }] }))
            page.tab = "all"
            verify(!pile.visible)
            const wait = find(page, "suppliesBoxesWait")
            verify(wait.visible)
            wait.clicked()
            compare(page.tab, "inventory")
            mock.thingWritten("boxes", JSON.stringify({ kind: "supply", act: "boxes", problem: "", boxes: [] }))
            pile.opened = false
            page.tab = "now"
            page.inventoryMade = false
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
