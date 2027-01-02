// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A supply's own block on its side card (SupplyBlock.qml, card-unity step
// 14: what SupplyCard.qml held but its fields) on a stand-in for Sioul whose
// forms' thread answers a moment later: its card asked off the window's
// thread; « Reçu… » with a lot's expiry and batch, « Recompter… » refused then
// said, « Arrivé » for a task to resupply, each one act and one only for two
// presses; a lot's batch, order, order mail and own count; the used up
// folded; the planned tasks and the history as links, the whole history one
// press away; a code read from the page: its lot offered with its expiry,
// batch and count, its link kept as a field of the card, a lot of a new
// supply made from the code offered only when the code held an expiry or a
// batch; « Chercher » filling only what is empty, « Comparer », « Archiver »;
// a field for every supply added and taken off; an answer for another supply
// said in the status line; nothing past a phone's edge. A medicine's supply
// (the health list): its stock in boxes and units and its doses left, per
// box, per take, the medicine followed; a box received full or started
// (what is left, what is missing); counted again in boxes and units; a box
// read twice said, never added twice; « Lire une autre boîte »; no lookup.
// Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "formwalk.js" as FormWalk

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

        signal answered(string key, string answer)
        signal thingWritten(string token, string answer)
        signal supplyFound(string ean, string found)
        signal suppliesChanged
        property string status: ""
        // The acts asked, in order: {token, act, args}; the asks, {kind, args}.
        property var acts: []
        property var asks: []
        // What the next act answers as its problem ("" done).
        property string problem: ""
        // Answer each act at once (false: the test answers by hand).
        property bool answers: true
        property var lookedUp: []
        property var kept: ({})
        // What « code-read » answers as its reading (null: nothing read).
        property var read: null

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + ": " + value
        }
        function textArgs(key, args) {
            return key + " " + args
        }
        function textCounted(key, n) {
            return key + " " + n
        }
        function card(id) {
            const s = mock.kept[id]
            return s ? JSON.stringify(s) : "null"
        }
        function ask(kind, json) {
            const args = JSON.parse(json || "{}")
            mock.asks = mock.asks.concat([{ kind: kind, args: args }])
            if (kind !== "supply-card")
                return ""
            const answer = mock.card(args.id)
            Qt.callLater(() => mock.answered(kind + " " + json, answer))
            return ""
        }
        function askSaid(kind, json) {
            return mock.ask(kind, json)
        }
        function supplyAct(token, act, json) {
            const args = JSON.parse(json)
            mock.acts = mock.acts.concat([{ token: token, act: act, args: args }])
            if (!mock.answers)
                return
            const answer = { kind: "supply", act: act, id: args.id, problem: mock.problem }
            if (act === "compare")
                answer.address = "https://shop.example.org/?q=" + args.ean
            if (act === "code-read")
                answer.read = mock.read
            if (act === "field" || act === "compare" || act === "code-read")
                answer.id = ""
            Qt.callLater(() => mock.thingWritten(token, JSON.stringify(answer)))
        }
        function supplyLookUp(ean) {
            mock.lookedUp = mock.lookedUp.concat([ean])
        }
    }

    // The window, as the block sees it.
    QtObject {
        id: shell

        property var opened: []
        function openTask(uid) {
            shell.opened = shell.opened.concat([{ task: uid }])
        }
        function showClientRecord(client, record) {
            shell.opened = shell.opened.concat([{ client: client, record: record }])
        }
        function openThing(ref) {
            shell.opened = shell.opened.concat([ref])
        }
        function openCard(ref) {
            shell.opened = shell.opened.concat([ref])
        }
    }

    // A medicine's supply, of the health list: an invented medicine, two boxes, one started.
    function tablets() {
        const box = (id, quantity, serial, line) => ({ id: id, quantity: quantity, quantity_text: String(quantity), came_in: "2026-12-30", came_in_text: "", expiry: "2028-03-31", expiry_text: "", batch: "AB12", order: "", order_mail: "", order_mail_title: "", serial: serial, full: 30, line: line })
        return Object.assign(root.stamps(), {
            name: "Thyrolan 75", unit: "tablets", ean: "3400930000120", medicine: true, health: true, stock: 42, stock_text: "42 tablets", line: "",
            per_pack: "30", per_take: "", per_take_reckoned: "1 tablet", followed: { id: "thyro", name: "Thyrolan" }, medicines: [{ id: "thyro", name: "Thyrolan" }, { id: "ferro", name: "Ferrolin" }],
            left: { words: "1 box and 12 tablets", doses: "42 doses · until 14 February", expired: "1 box past its date", note: "" },
            planned_tasks: [], history: [], resupplied: null, used_up: [],
            items: [box("box-b", 12, "71203984512345", "12 of 30 · use by 31 March 2028 · batch AB12"), box("box-a", 30, "", "30 of 30 · use by 31 March 2028 · batch AB12")]
        })
    }
    // What a medicine's box says, read by the scan.
    function boxRead(more) {
        return Object.assign({ reading: { kind: "gs1", gtin: "3400930000120", expiry: "2028-06-30", best_before: false, batch: "CD34", serial: "99887766554433", count: null, kilograms: null, link: "", text: "" }, line: "A medicine's code: use by 30 June 2028, batch CD34", product: { id: "stamps", title: "Thyrolan 75" }, count: "", can_look_up: false, nothing: false }, more || {})
    }

    function stamps() {
        return {
            id: "stamps", name: "Stamps", category: "Post", area: "work", unit: "", buy: "1.39", sell: "", low_at: "10", bought_by: "50", project: "", project_title: "", archived: false,
            stock: 12, planned: 3, free: 9, stock_text: "12", planned_text: "3 planned", free_text: "9 left", word: "low", line: "9 left · 3 planned · low",
            ean: "4006381333931", sku: "", packaging: "", reference: "", buy_vat: "", link: "", note: "", picture: "", fields: {}, expiry: "", expiry_text: "",
            planned_tasks: [{ uid: "sale-1", title: "Gift card 50 €", quantity: "1", day: "" }],
            history: [{ id: "u1", kind: "used", when: "Tuesday 17 November", line: "Used: 1", after: "11", task: "sale-0", task_title: "Gift card 20 €" }, { id: "c1", kind: "count", when: "Monday 16 November", line: "Counted: 12", after: "12", task: "", task_title: "" }],
            resupplied: { uid: "resupply-1", title: "Buy stamps", day: "yesterday", quantity: "" }, resupply: null, under_zero: false,
            items: [{ id: "box-b", quantity: 2, quantity_text: "2", came_in: "2026-09-02", came_in_text: "", expiry: "2027-01-31", expiry_text: "", batch: "L0912", order: "", order_mail: "", order_mail_title: "", line: "2 · in on 2 September · use by 31 January 2027 · batch L0912" }, { id: "box-a", quantity: 10, quantity_text: "10", came_in: "2026-12-03", came_in_text: "", expiry: "2027-06-30", expiry_text: "", batch: "", order: "", order_mail: "", order_mail_title: "", line: "10 · in on 3 December · use by 30 June 2027" }],
            used_up: [{ id: "box-0", quantity: 0, quantity_text: "0", came_in: "2026-06-01", came_in_text: "", expiry: "", expiry_text: "", batch: "", order: "", order_mail: "", order_mail_title: "", line: "0 · in on 1 June" }],
            field_defs: [{ id: "colour", name: "Colour", kind: "line", unit: "", choices: [] }],
            same_ean: null
        }
    }

    Component {
        id: blockComponent

        SupplyBlock {
            width: 412
            sioul: mock
            theme: testTheme
            window: shell
            supplyId: "stamps"
        }
    }

    TestCase {
        name: "SupplyBlock"
        when: windowShown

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

        // Every label shown under `item`, in the order drawn.
        function labels(item, found) {
            if (!item || !item.visible)
                return found
            if (item.text !== undefined && item.text !== "" && (item instanceof Label || item instanceof TextEdit))
                found.push(item.text)
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                labels(kids[i], found)
            return found
        }

        // Every item shown past the right edge of the block.
        function past(item, found) {
            if (!item || !item.visible)
                return found
            const right = item.mapToItem(root, item.width, 0).x
            if (item.width > 0 && right > root.width + 0.5)
                found.push((item.objectName || item.text || item.toString()) + " ends at " + Math.round(right))
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                past(kids[i], found)
            return found
        }

        function made() {
            const block = createTemporaryObject(blockComponent, root)
            // Read as the stand-in holds it now (an answer an earlier test asked may come first).
            tryVerify(() => block.shown !== null && JSON.stringify(block.shown) === mock.card("stamps"), 2000, "its card read")
            return block
        }

        function acted(name) {
            return mock.acts.filter(a => a.act === name)
        }

        function init() {
            mock.kept = { stamps: root.stamps() }
            mock.acts = []
            mock.asks = []
            mock.problem = ""
            mock.answers = true
            mock.status = ""
            mock.lookedUp = []
            mock.read = null
            shell.opened = []
        }

        // Typed in key by key, no field loses the keyboard, its words or its caret (formwalk.js).
        function test_typing_keeps_every_field() {
            mock.kept = { stamps: root.tablets() }
            const block = made()
            compare(FormWalk.typingLost(this, 3, () => [block]), [])
            // Its boxes' own fields, as another device's change is read again after each key.
            block.itemsOpen = { "box-a": true, "box-b": true }
            let n = 0
            const again = () => {
                n += 1
                mock.kept = { stamps: Object.assign({}, root.tablets(), { items: root.tablets().items.map(i => Object.assign({ moved: n }, i)) }) }
                mock.suppliesChanged()
            }
            compare(FormWalk.typingLost(this, 5, () => [block], { between: again }), [])
            for (const asked of ["received", "count"]) {
                block.asking = asked
                wait(0)
                compare(FormWalk.typingLost(this, 4, () => [block]), [], asked)
            }
        }

        // A medicine's supply: its stock in boxes and units, how many doses it holds and until
        // when, what is past its date, in quiet lines; per box, per take (what Sioul reckons with
        // as its hint) and the medicine followed, each written as one field; each box's row and
        // its serial in its details; counted again in full boxes and loose units; nothing past
        // a phone's edge, at 412 and at 360 points.
        function test_a_medicine_s_card_says_boxes_units_and_doses_left() {
            mock.kept = { stamps: root.tablets() }
            const block = made()
            compare(find(block, "supplyStock").text, "1 box and 12 tablets")
            const shown = labels(block, [])
            verify(shown.indexOf("42 doses · until 14 February") >= 0 && shown.indexOf("1 box past its date") >= 0, shown.join(" | "))
            verify(shown.indexOf("12 of 30 · use by 31 March 2028 · batch AB12") >= 0, "each box's row")
            verify(find(block, "supplyMedicine").visible)
            compare(find(block, "supplyPerPack").text, "30")
            compare([find(block, "supplyPerTake").text, find(block, "supplyPerTake").placeholderText], ["", "1 tablet"], "what it reckons with, as a hint")
            const followed = find(block, "supplyFollowed")
            compare([followed.count, followed.currentIndex, followed.textAt(0)], [3, 1, "supplies-medicine-none"])
            find(block, "supplyPerPack").text = "28"
            find(block, "supplyPerPack").editingFinished()
            find(block, "supplyPerTake").text = "2"
            find(block, "supplyPerTake").editingFinished()
            followed.activated(0)
            followed.activated(2)
            compare(acted("save").map(a => JSON.stringify(a.args.change)).join(" "), [{ per_pack: "28" }, { per_take: "2" }, { medicine: "" }, { medicine: "ferro" }].map(c => JSON.stringify(c)).join(" "))
            followed.activated(1)
            compare(acted("save").length, 4, "the medicine it follows already: nothing written")
            // A box's serial only in its details, and only for a box that has one.
            verify(!find(block, "supplyLotSerial:box-b").visible)
            find(block, "supplyLotDetails:box-b").clicked()
            find(block, "supplyLotDetails:box-a").clicked()
            compare([find(block, "supplyLotSerial:box-b").visible, find(block, "supplyLotSerial:box-b").text, find(block, "supplyLotSerial:box-a").visible], [true, "71203984512345", false])
            // « Recompter… »: full boxes and loose units, both sent as typed.
            find(block, "supplyCountAgain").clicked()
            compare(find(block, "supplyMovedAsk").text, "supplies-count-boxes-ask")
            verify(find(block, "supplyLooseField").visible)
            find(block, "supplyMovedField").text = "2"
            find(block, "supplyLooseField").text = "12"
            find(block, "supplyMovedOk").clicked()
            compare(JSON.stringify(acted("count")[0].args), JSON.stringify({ id: "stamps", quantity: "", boxes: "2", loose: "12" }))
            tryCompare(block, "asking", "")
            block.ask("received")
            find(block, "supplyBoxStarted").toggled()
            waitForRendering(block)
            compare(past(block, []).join("; "), "", "nothing past 412 points")
            block.width = 360
            waitForRendering(block)
            const out = []
            const look = item => {
                if (!item || !item.visible)
                    return
                const right = item.mapToItem(block, item.width, 0).x
                if (item.width > 0 && right > block.width + 0.5)
                    out.push((item.objectName || item.text || item.toString()) + " ends at " + Math.round(right))
                for (const kid of item.children || [])
                    look(kid)
            }
            look(block)
            compare(out.join("; "), "", "nothing past 360 points")
            // No box size said: counted in units, as any supply.
            mock.kept = { stamps: Object.assign(root.tablets(), { per_pack: "" }) }
            const loose = made()
            loose.ask("count")
            verify(!find(loose, "supplyLooseField").visible)
            find(loose, "supplyMovedField").text = "40"
            loose.moved()
            compare(JSON.stringify(acted("count")[1].args), JSON.stringify({ id: "stamps", quantity: "40" }))
        }

        // « Reçu… » on a medicine's supply counts full boxes; its line « Boîte entamée », closed
        // until pressed, asks what is left in the box or what is missing from it, one number;
        // with no box size said, only what is left. A supply of another kind has no such line.
        function test_a_started_box_asks_left_or_missing() {
            mock.kept = { stamps: root.tablets() }
            const block = made()
            find(block, "supplyReceived").clicked()
            const started = find(block, "supplyBoxStarted")
            verify(started.visible && !started.checked, "there, closed")
            verify(!find(block, "supplyBoxWhich").visible)
            compare(find(block, "supplyMovedAsk").text, "supplies-received-boxes-ask")
            verify(!find(block, "supplyReadAnother").visible)
            find(block, "supplyMovedField").text = "2"
            find(block, "supplyMovedOk").clicked()
            compare(JSON.stringify(acted("received")[0].args), JSON.stringify({ id: "stamps", quantity: "", known: {}, boxes: "2" }))
            tryCompare(block, "asking", "")
            verify(find(block, "supplyReadAnother").visible, "a box added: the next one offered")
            // Started: what is left in it.
            block.ask("received")
            started.toggle(); started.toggled()
            verify(started.checked)
            const which = find(block, "supplyBoxWhich")
            verify(which.visible && !find(block, "supplyMovedAsk").visible)
            compare([which.count, which.currentIndex, which.textAt(0), which.textAt(1)], [2, 0, "supplies-box-left", "supplies-box-missing"])
            find(block, "supplyMovedField").text = "12"
            find(block, "supplyItemBatch").text = "AB12"
            block.moved()
            compare(JSON.stringify(acted("received")[1].args), JSON.stringify({ id: "stamps", quantity: "", known: { batch: "AB12" }, left: "12" }))
            tryCompare(block, "asking", "")
            // Started: what is missing from it.
            block.ask("received")
            verify(!started.checked, "closed again at each « Reçu… »")
            started.toggle(); started.toggled()
            which.activated(1)
            find(block, "supplyMovedField").text = "18"
            block.moved()
            compare(JSON.stringify(acted("received")[2].args), JSON.stringify({ id: "stamps", quantity: "", known: {}, missing: "18" }))
            // No box size said: units as any supply; a started box says what is left, nothing else.
            mock.kept = { stamps: Object.assign(root.tablets(), { per_pack: "" }) }
            const loose = made()
            loose.ask("received")
            compare(find(loose, "supplyMovedAsk").text, "supplies-received-units-ask", "units, never boxes")
            find(loose, "supplyMovedField").text = "30"
            loose.moved()
            compare(JSON.stringify(acted("received")[3].args), JSON.stringify({ id: "stamps", quantity: "30", known: {} }))
            tryCompare(loose, "asking", "")
            loose.ask("received")
            find(loose, "supplyBoxStarted").toggle(); find(loose, "supplyBoxStarted").toggled()
            verify(!find(loose, "supplyBoxWhich").visible, "what is missing is not offered")
            compare(find(loose, "supplyMovedAsk").text, "supplies-box-left")
            find(loose, "supplyMovedField").text = "7"
            loose.moved()
            compare(JSON.stringify(acted("received")[4].args), JSON.stringify({ id: "stamps", quantity: "", known: {}, left: "7" }))
            // Any other supply: as it was.
            mock.kept = { stamps: root.stamps() }
            const plain = made()
            plain.ask("received")
            verify(!find(plain, "supplyBoxStarted").visible && !find(plain, "supplyMedicine").visible && !find(plain, "supplyReadAnother").visible)
        }

        // A medicine's supply shows no price, and neither « Chercher » nor « Comparer », whatever
        // its code; told to look it up or to compare it, it asks nothing.
        function test_neither_prices_nor_lookups_on_a_medicine() {
            mock.kept = { stamps: Object.assign(root.tablets(), { ean: "4006381333931", medicine: false }) }
            const block = made()
            verify(!find(block, "supplyLookUp").visible && !find(block, "supplyCompare").visible)
            block.lookUp()
            block.compare()
            compare(mock.lookedUp.length, 0, "nothing asked of a product base")
            compare(acted("compare").length, 0, "nothing given to a search")
            compare(labels(block, []).filter(words => words.indexOf("1.39") >= 0).length, 0, "no price in its block")
            // Given a code to look up at its opening: nothing asked either.
            block.asked = { read: root.boxRead({ can_look_up: true }), lookUp: true }
            compare(mock.lookedUp.length, 0)
        }

        // A box read: « Ajouter cette boîte » fills one box with its expiry, batch and serial,
        // added only on « OK »; with no serial and the lot of a box at home, « Ajouter une autre
        // boîte de ce lot »; the same serial read again is said, its row opened, nothing offered
        // to add. « Lire une autre boîte » opens the scan, and what it reads is the next box, or
        // another medicine's, whose card opens with it.
        function test_a_box_read_is_added_once_and_another_is_read() {
            mock.kept = { stamps: root.tablets() }
            const block = made()
            block.asked = { read: root.boxRead(), lookUp: false }
            const add = find(block, "supplyCodeItem")
            verify(add.visible)
            compare(add.text, "supplies-box-add")
            compare(acted("received").length, 0, "nothing added without a press")
            add.clicked()
            compare([find(block, "supplyMovedField").text, find(block, "supplyItemExpiry").date, find(block, "supplyItemBatch").text], ["1", "2028-06-30", "CD34"])
            block.moved()
            compare(JSON.stringify(acted("received")[0].args), JSON.stringify({ id: "stamps", quantity: "", known: { expiry: "2028-06-30", batch: "CD34", serial: "99887766554433" }, boxes: "1" }))
            tryCompare(block, "asking", "")
            verify(!find(block, "supplyFromCode").visible, "used: gone")
            // A serial typed by nobody: a plain « Reçu… » after it sends none.
            block.ask("received")
            find(block, "supplyMovedField").text = "1"
            block.moved()
            compare(JSON.stringify(acted("received")[1].args.known), "{}")
            tryCompare(block, "asking", "")
            // « Lire une autre boîte »: the scan; the same box read again.
            const another = find(block, "supplyReadAnother")
            verify(another.visible)
            another.clicked()
            const scan = block.anotherScan()
            verify(scan !== null && scan.opened, "the scan's card open")
            mock.read = root.boxRead({ box_known: { item: "box-b", words: "Box already recorded on 30 December" } })
            scan.read([{ text: "0103400930000120", raw: "", symbology: "]d2", format: "DataMatrix", gs1: true }], false)
            scan.close()
            compare([acted("code-read")[0].args.id, acted("code-read")[0].args.codes[0].format], ["stamps", "DataMatrix"])
            tryVerify(() => find(block, "supplyBoxKnown").visible, 2000, "said")
            compare(find(block, "supplyBoxKnown").text, "Box already recorded on 30 December")
            verify(!find(block, "supplyCodeItem").visible, "nothing offered to add")
            verify(find(block, "supplyLotBatch:box-b").visible, "its row open")
            verify(!another.visible, "the box read is what is asked now")
            // No serial, the lot and expiry of a box at home: another box of this lot, on a press.
            mock.read = root.boxRead({ same_lot: true })
            block.anotherRead([{ text: "x", format: "DataMatrix" }])
            tryCompare(find(block, "supplyCodeItem"), "text", "supplies-box-add-same-lot")
            // Another medicine's box: its card opens with what was read.
            mock.read = root.boxRead({ product: { id: "ferrolin-80", title: "Ferrolin 80" } })
            block.anotherRead([{ text: "y", format: "DataMatrix" }])
            tryVerify(() => shell.opened.length === 1, 2000)
            compare([shell.opened[0].kind, shell.opened[0].itemId, shell.opened[0].code.read.product.title], ["supply", "ferrolin-80", "Ferrolin 80"])
            // Nothing read in it: said in the block.
            mock.read = null
            block.anotherRead([{ text: "z", format: "QRCode" }])
            tryCompare(block, "problem", "supplies-code-none")
        }

        // A client's record that used it: in words that name nobody, and opened by a press.
        function test_a_record_that_used_it_opens() {
            const line = (id, more) => Object.assign({ id: id, kind: "used", when: "Today", line: "Used: 2", after: "10", task: "", task_title: "", client: "", record: "" }, more)
            mock.kept = { stamps: Object.assign(root.stamps(), { history: [line("a", { client: "c-1", record: "treatment/r-1" }), line("b", {})] }) }
            const block = made()
            const shown = all => { const out = []; const walk = item => { for (const c of item.children || []) { if (c.visible) { if (c.objectName === "supplyHistoryRecord") out.push(c); walk(c) } } }; walk(all); return out }
            tryVerify(() => shown(block).length === 1, 2000, "the one a record made")
            compare(shown(block)[0].text, "supplies-moved-record")
            shown(block)[0].clicked()
            compare(JSON.stringify(shell.opened), JSON.stringify([{ client: "c-1", record: "treatment/r-1" }]))
        }

        // Its card is asked, never read on the window's thread; its stock, its lots, its planned
        // tasks and its history shown; the used up folded; nothing past a phone's edge.
        function test_its_card_is_asked_and_shown() {
            const block = made()
            compare(mock.asks[0].kind, "supply-card")
            compare(mock.asks[0].args.id, "stamps")
            compare(find(block, "supplyStock").text, "12")
            const shown = labels(block, [])
            verify(shown.indexOf("2 · in on 2 September · use by 31 January 2027 · batch L0912") >= 0, shown.join(" | "))
            verify(shown.indexOf("2 · in on 2 September · use by 31 January 2027 · batch L0912") < shown.indexOf("10 · in on 3 December · use by 30 June 2027"), "first expired first")
            verify(shown.indexOf("0 · in on 1 June") < 0, "the used up folded")
            find(block, "supplyUsedUp").clicked()
            verify(labels(block, []).indexOf("0 · in on 1 June") >= 0)
            verify(find(block, "supplyPlanned").visible)
            verify(find(block, "supplyHistory").visible)
            verify(!find(block, "supplyFromCode").visible, "no code read")
            waitForRendering(block)
            compare(past(block, []).join("; "), "", "nothing past 412 points")
            // Another supply's answer is never this one's.
            mock.kept = { stamps: root.stamps(), tape: Object.assign(root.stamps(), { id: "tape", stock_text: "1" }) }
            block.supplyId = "tape"
            tryCompare(find(block, "supplyStock"), "text", "1")
        }

        // In a place too narrow for them, as in a wide font on a phone, the words of a button take
        // another line: never cut, nor past the edge.
        function test_the_words_of_a_button_wrap() {
            const block = made()
            block.width = 150
            waitForRendering(block)
            for (const name of ["supplyReceived", "supplyCountAgain", "supplyUsedUp"]) {
                const button = find(block, name)
                verify(button.visible, name)
                const words = button.contentItem
                verify(button.width <= block.width + 0.5, name + " is no wider than the block")
                verify(!words.truncated && words.paintedWidth <= words.width + 0.5 && words.paintedHeight <= words.height + 0.5, name + " shows all its words")
            }
            verify(find(block, "supplyUsedUp").contentItem.lineCount > 1, "on two lines at least")
        }

        // Review 85 R85-8: at a 360-point phone's width too, with a lot's details open, the field
        // row open, « Reçu… » asked, the used up shown and a long code line, nothing ends past
        // the block's edge.
        function test_nothing_past_a_360_phone() {
            const block = made()
            block.width = 360
            find(block, "supplyUsedUp").clicked()
            find(block, "supplyLotDetails:box-b").clicked()
            find(block, "supplyFieldAdd").clicked()
            block.ask("received")
            block.asked = { read: { reading: { kind: "gs1", gtin: "4006381333931", expiry: "2027-01-31", best_before: false, batch: "L0913-ABCDEFGHIJKLMNOP", count: null, kilograms: null, link: "", text: "" }, line: "EAN 4006381333931 · à consommer avant le 31 janvier 2027 · lot L0913-ABCDEFGHIJKLMNOP · 12", product: null, count: "12", can_look_up: false, nothing: false }, lookUp: false }
            waitForRendering(block)
            verify(find(block, "supplyFromCode").visible && find(block, "supplyLotBatch:box-b").visible && find(block, "supplyFieldName").visible, "every part open")
            const out = []
            const look = item => {
                if (!item || !item.visible)
                    return
                const right = item.mapToItem(block, item.width, 0).x
                if (item.width > 0 && right > block.width + 0.5)
                    out.push((item.objectName || item.text || item.toString()) + " ends at " + Math.round(right))
                for (const kid of item.children || [])
                    look(kid)
            }
            look(block)
            compare(out.join("; "), "", "nothing past 360 points")
        }

        // A card shows what a thing has: no planned task, no history, no sections for them.
        function test_empty_sections_are_not_shown() {
            mock.kept = { stamps: Object.assign(root.stamps(), { planned_tasks: [], history: [], items: [], used_up: [], resupplied: null, ean: "" }) }
            const block = made()
            verify(!find(block, "supplyPlanned").visible)
            verify(!find(block, "supplyHistory").visible)
            verify(!find(block, "supplyItems").visible)
            verify(!find(block, "supplyArrived").visible)
            verify(!find(block, "supplyLookUp").visible && !find(block, "supplyCompare").visible, "no EAN: no « Chercher », no « Comparer »")
        }

        // « Reçu… » asked in place with its expiry and batch: one act on the forms' thread, a second
        // press meanwhile makes none; the field goes once answered, and the card is asked again.
        function test_received_with_its_expiry_and_batch() {
            const block = made()
            mock.answers = false
            find(block, "supplyReceived").clicked()
            compare(block.asking, "received")
            find(block, "supplyMovedField").text = "24"
            find(block, "supplyItemExpiry").date = "2027-03-31"
            find(block, "supplyItemBatch").text = "L1"
            find(block, "supplyMovedOk").clicked()
            find(block, "supplyMovedOk").clicked()
            compare(acted("received").length, 1, "two presses, one lot")
            const act = acted("received")[0]
            compare([act.args.id, act.args.quantity, JSON.stringify(act.args.known)].join("|"), "stamps|24|" + JSON.stringify({ expiry: "2027-03-31", batch: "L1" }))
            compare(block.asking, "received", "kept until answered")
            const asked = mock.asks.length
            mock.thingWritten(act.token, JSON.stringify({ kind: "supply", act: "received", id: "stamps", problem: "" }))
            compare(block.asking, "", "done: the field goes")
            verify(mock.asks.length > asked, "its card asked again")
            // A plain « Reçu… »: nothing known of it but its count.
            mock.answers = true
            block.ask("received")
            find(block, "supplyMovedField").text = "5"
            block.moved()
            compare(JSON.stringify(acted("received")[1].args.known), "{}")
        }

        // « Recompter… » refused: said in the block, the field kept; « Arrivé » for a task to
        // resupply done elsewhere names its task.
        function test_count_again_refused_and_arrived() {
            const block = made()
            mock.problem = "supplies-number-unreadable"
            block.ask("count")
            find(block, "supplyMovedField").text = "many"
            block.moved()
            tryCompare(block, "problem", "supplies-number-unreadable")
            compare(block.asking, "count")
            verify(find(block, "supplyProblem").visible)
            mock.problem = ""
            verify(find(block, "supplyArrived").visible)
            find(block, "supplyArrived").clicked()
            find(block, "supplyMovedField").text = "50"
            block.moved()
            tryCompare(block, "asking", "")
            const arrived = acted("arrived")[0]
            compare([arrived.args.task, arrived.args.quantity].join("|"), "resupply-1|50")
        }

        // A lot's details: its batch, its order, its own count, its order mail chosen and opened.
        function test_a_lot_s_details() {
            const block = made()
            find(block, "supplyLotDetails:box-b").clicked()
            const batch = find(block, "supplyLotBatch:box-b")
            verify(batch.visible)
            batch.text = "L0913"
            batch.editingFinished()
            compare(JSON.stringify(acted("lot")[0].args), JSON.stringify({ id: "stamps", lot: "box-b", change: { batch: "L0913" } }))
            const order = find(block, "supplyLotOrder:box-b")
            order.text = "PO-12"
            order.editingFinished()
            compare(acted("lot")[1].args.change.order, "PO-12")
            const count = find(block, "supplyLotCount:box-b")
            count.text = "1"
            count.accepted()
            compare([acted("lot-count")[0].args.lot, acted("lot-count")[0].args.quantity].join("|"), "box-b|1")
            block.itemChange("box-b", "order_mail", "mid:order@example.org")
            compare(acted("lot")[2].args.change.order_mail, "mid:order@example.org")
        }

        // Opened today in one press; its day and months are in its details, with the limit they
        // give. A lot already opened offers no press.
        function test_a_lot_opened_today() {
            const shown = root.stamps()
            Object.assign(shown.items[1], { opened: "2026-11-12", keeps_months: "", limit: "2026-12-12", limit_text: "12 December" })
            mock.kept = { stamps: Object.assign(shown, { keeps_months: "1 month" }) }
            const block = made()
            find(block, "supplyLotOpenToday:box-b").clicked()
            compare(JSON.stringify(acted("lot")[0].args), JSON.stringify({ id: "stamps", lot: "box-b", change: { opened: Qt.formatDate(new Date(), "yyyy-MM-dd") } }))
            verify(!find(block, "supplyLotOpenToday:box-a").visible)
            find(block, "supplyLotDetails:box-a").clicked()
            compare(find(block, "supplyLotKeeps:box-a").placeholderText, "1 month")
            verify(find(block, "supplyLotLimit:box-a").visible)
            verify(!find(block, "supplyLotLimit:box-b").visible)
        }

        // The planned tasks and the history open their task; the whole history one press away.
        function test_tasks_open_and_the_whole_history() {
            const many = []
            for (let i = 0; i < 12; ++i)
                many.push({ id: "u" + i, kind: "used", when: "day " + i, line: "Used: 1", after: String(12 - i), task: "", task_title: "" })
            mock.kept = { stamps: Object.assign(root.stamps(), { history: many }) }
            const block = made()
            verify(labels(block, []).indexOf("day 10 · Used: 1 → 2") < 0, "ten lines at first")
            find(block, "supplyHistoryAll").clicked()
            verify(labels(block, []).indexOf("day 10 · Used: 1 → 2") >= 0)
            const planned = find(block, "supplyPlanned")
            const button = planned.children.find(c => c instanceof Button && c.visible && c.text.indexOf("Gift card 50 €") === 0)
            button.clicked()
            compare(JSON.stringify(shell.opened.pop()), JSON.stringify({ task: "sale-1" }))
        }

        // A code read from the page, its product this one: what it says, a lot offered with its
        // count, expiry and batch; its link kept as a field of the card (written there, with
        // « Annuler »); « Laisser » leaves it. The lookup it asked for is made once its EAN is known.
        function test_a_code_read_from_the_page() {
            const block = made()
            const reading = { kind: "gs1", gtin: "4006381333931", expiry: "2027-01-31", best_before: false, batch: "ABC1", count: null, kilograms: null, link: "https://example.org/stamps", text: "" }
            block.asked = { read: { reading: reading, line: "EAN 4006381333931 · use by 31 January 2027", product: { id: "stamps", title: "Stamps" }, count: "12", can_look_up: true, nothing: false }, lookUp: true }
            verify(find(block, "supplyFromCode").visible)
            compare(mock.lookedUp.join(" "), "4006381333931", "looked up, the card's EAN the code's")
            find(block, "supplyCodeItem").clicked()
            compare(block.asking, "received")
            compare(find(block, "supplyMovedField").text, "12", "the code's count")
            compare(find(block, "supplyItemExpiry").date, "2027-01-31")
            compare(find(block, "supplyItemBatch").text, "ABC1")
            let asked = null
            block.fieldAsked.connect((field, value) => asked = { field: field, value: value })
            find(block, "supplyCodeLink").clicked()
            compare(JSON.stringify(asked), JSON.stringify({ field: "link", value: "https://example.org/stamps" }), "a field of the card")
            verify(!find(block, "supplyFromCode").visible, "used: gone")
            // The same code given again at the next opening: taken again.
            block.asked = null
            block.asked = { read: { reading: Object.assign({}, reading, { link: "" }), line: "EAN", product: null, count: "12", can_look_up: false, nothing: false }, lookUp: false }
            verify(find(block, "supplyFromCode").visible)
            find(block, "supplyCodeLeave").clicked()
            verify(!find(block, "supplyFromCode").visible)
        }

        // A new supply made from a code: its count, expiry and batch were its first lot, written
        // at its making, so the code offers no lot again, with or without them (never counted
        // twice: review 85 R85-1); the same code on a supply it did not make offers its lot.
        function test_a_supply_made_from_a_code_offers_no_lot_again() {
            const block = made()
            const plain = { kind: "product", gtin: "4006381333931", expiry: "", best_before: false, batch: "", count: null, kilograms: null, link: "", text: "" }
            block.asked = { read: { reading: plain, line: "EAN", product: null, count: "", can_look_up: true, nothing: false }, lookUp: false, made: true }
            verify(!find(block, "supplyFromCode").visible, "nothing left to fill")
            block.asked = null
            const lot = { read: { reading: Object.assign({}, plain, { expiry: "2027-01-31", batch: "ABC1" }), line: "EAN", product: null, count: "12", can_look_up: false, nothing: false }, lookUp: false, made: true }
            block.asked = lot
            verify(!find(block, "supplyFromCode").visible && !find(block, "supplyCodeItem").visible, "its lot was made with it")
            block.asked = null
            block.asked = Object.assign({}, lot, { made: false })
            verify(find(block, "supplyFromCode").visible && find(block, "supplyCodeItem").visible, "a code read on a supply it did not make")
        }

        // « Chercher » only on a press, filling only what is empty; « Comparer » opens what the forms'
        // thread gives; « Archiver » is one act.
        function test_look_up_compare_and_archive() {
            const block = made()
            compare(mock.lookedUp.length, 0, "nothing asked by itself")
            find(block, "supplyLookUp").clicked()
            compare(mock.lookedUp.join(" "), "4006381333931")
            mock.supplyFound("4006381333931", JSON.stringify({ name: "Kraft stamps", packaging: "100 pieces", picture: "", source: "Open Products Facts" }))
            compare(block.lookedUp, "supplies-look-up-found: Open Products Facts")
            const saved = acted("save")[0]
            compare(JSON.stringify(saved.args.change), JSON.stringify({ packaging: "100 pieces" }), "the name typed stays, the packaging was empty")
            find(block, "supplyCompare").clicked()
            compare(acted("compare")[0].args.ean, "4006381333931")
            find(block, "supplyArchive").clicked()
            compare(JSON.stringify(acted("save")[1].args.change), JSON.stringify({ archived: true }))
        }

        // Nothing found: « No public base knows this product. », and its name asked for, its field
        // ready to type in.
        function test_nothing_found_asks_for_its_name() {
            mock.kept = { stamps: Object.assign(root.stamps(), { name: "" }) }
            const block = made()
            const spy = createTemporaryQmlObject("import QtTest; SignalSpy { signalName: \"nameWanted\" }", root)
            spy.target = block
            find(block, "supplyLookUp").clicked()
            mock.supplyFound("4006381333931", JSON.stringify({ none: true, line: "supplies-look-up-none" }))
            compare(block.lookedUp, "supplies-look-up-none")
            compare(spy.count, 1, "the name's field asked for")
            compare(acted("save").length, 0, "nothing written")
            // A product that has its name: « Chercher » finding nothing leaves its title alone.
            mock.kept = { stamps: root.stamps() }
            const named = made()
            spy.target = named
            spy.clear()
            find(named, "supplyLookUp").clicked()
            mock.supplyFound("4006381333931", JSON.stringify({ none: true, line: "supplies-look-up-none" }))
            compare(named.lookedUp, "supplies-look-up-none")
            compare(spy.count, 0, "its title not opened")
        }

        // A medicine's code never leaves: no « Chercher », no « Comparer », and nothing asked
        // even when the card is told to look it up.
        function test_a_medicine_is_never_looked_up_nor_compared() {
            mock.kept = { stamps: Object.assign(root.stamps(), { ean: "3400930000120", medicine: true }) }
            const block = made()
            verify(!find(block, "supplyLookUp").visible && !find(block, "supplyCompare").visible, "a medicine: no « Chercher », no « Comparer »")
            block.lookUp()
            block.compare()
            compare(mock.lookedUp.length, 0, "nothing asked of a product base")
            compare(acted("compare").length, 0, "nothing given to a search")
        }

        // A field for every supply added by its name and type, taken off by its ✕; the card told.
        function test_a_field_for_every_supply() {
            const block = made()
            let told = 0
            block.changed.connect(() => told += 1)
            verify(!find(block, "supplyFieldName").visible, "folded until asked")
            find(block, "supplyFieldAdd").clicked()
            verify(find(block, "supplyFieldName").visible)
            find(block, "supplyFieldName").text = "Weight"
            find(block, "supplyFieldOk").clicked()
            const added = acted("field")[0].args
            compare([added.action, added.name, added.type].join("|"), "add|Weight|line")
            tryCompare(block, "addingField", false)
            compare(told, 1)
            find(block, "supplyFieldAdd").clicked()
            find(block, "supplyFieldRemove:colour").clicked()
            compare([acted("field")[1].args.action, acted("field")[1].args.field].join("|"), "remove|colour")
            tryVerify(() => told === 2, 2000)
            // A second « OK » while the first waits for its answer adds nothing (review 85 R85-4:
            // two fields « Weight » made, `weight-2`, without the guard).
            mock.answers = false
            find(block, "supplyFieldAdd").clicked()
            find(block, "supplyFieldName").text = "Width"
            find(block, "supplyFieldOk").clicked()
            find(block, "supplyFieldOk").clicked()
            compare(acted("field").filter(a => a.args.action === "add" && a.args.name === "Width").length, 1, "one field asked")
        }

        // The card shows another supply when an answer comes: its problem in the status line, the
        // block's own line left alone.
        function test_an_answer_for_another_supply_is_said_in_the_status_line() {
            mock.kept = { stamps: root.stamps(), tape: Object.assign(root.stamps(), { id: "tape" }) }
            const block = made()
            mock.answers = false
            block.ask("count")
            find(block, "supplyMovedField").text = "3"
            block.moved()
            const act = acted("count")[0]
            block.supplyId = "tape"
            mock.thingWritten(act.token, JSON.stringify({ kind: "supply", act: "count", id: "stamps", problem: "supplies-gone" }))
            compare(mock.status, "supplies-gone")
            compare(block.problem, "")
        }
    }
}
