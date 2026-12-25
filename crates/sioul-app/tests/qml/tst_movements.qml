// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Budgets page's Movements tab (MovementsTab.qml, MovementActions.qml,
// docs/accounting.md, "Movements tab"), on a stand-in for Sioul: the rows
// by day, fees inside their row, no sum until the filters ask a question
// that has one; the filters in use as words, each ×'d; a row opened in its
// pane with Back; its menu by what it is made from (Change…, Tie to…, Leave
// out at once, Delete asked once); Change… and « New movement » open the
// movement's side card (ThingCard.qml, card-unity step 11, whose own tests
// are in tst_thingcard.qml); the declaration's sentences and the receipts book, each
// declaration whose period is over said "Declared" with a tap; the page's
// five tabs, Overview first, Invoices opened on a draft; at a phone's 412
// points nothing passes the edge, nor past 360 a movement's pane.
// Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1000
    height: 760

    Theme {
        id: testTheme
    }

    // Made up: fiction names and amounts.
    readonly property var rows: [
        { address: "sioul:movement/bank%3Amain%2FP1", key: "bank:main/P1", section: "Thursday 12 November", who: "PayPal → My bank", amount: "+€1,184.10", cents: 118410, way: "in", budget: "Work", standing: "has come in", second: "paid €1,220 · fees €35.90 · carries 3 payments", note: "" },
        { address: "sioul:movement/line%3Ah1", key: "line:h1", section: "Tuesday 10 November", who: "Bakery", amount: "−€12.50", cents: -1250, way: "out", budget: "Home", standing: "has left the account", second: "", note: "Bread for Sunday" }
    ]
    readonly property var bankRow: ({ address: "sioul:movement/bank%3Amain%2FX1", key: "bank:main/X1", gone: false, who: "Shop", amount: "−€45", cents: -4500, budget_id: "home", lines: ["Tue 10 Nov · Shop · −€45 · Home · has left the account", "Told on 10 November."], sources: [{ kind: "bank", words: "the bank's line", address: "", probable: false, key: "bank:main/X1" }], probable: false, carried: [], carried_by: "", allowed: { made: "bank", fields: ["label", "gross", "fees", "paid_on", "note", "budget"], removal: "leave-out" }, says: "Its amount and its day are the bank's.", data: { who: "Shop", amount: -45, gross: null, fees: [], day: "2026-11-10", paid_on: null, note: "", account: "main", state: "done", budgets: [{ id: "home" }] } })
    readonly property var lineRow: ({ address: "sioul:movement/line%3Ah1", key: "line:h1", gone: false, who: "Bakery", amount: "−€12.50", cents: -1250, budget_id: "home", lines: ["Tue 10 Nov · Bakery · −€12.50 · Home"], sources: [], probable: false, carried: [], carried_by: "", allowed: { made: "line", fields: ["label", "gross", "fees", "net", "day", "paid_on", "note", "budget", "planned", "account"], removal: "delete" }, says: "", data: { who: "Bakery", amount: -12.5, gross: null, fees: [], day: "2026-11-10", paid_on: null, note: "Bread for Sunday", account: null, state: "done", budgets: [{ id: "home" }] } })

    QtObject {
        id: mock

        signal moneyChanged

        property var asked: []
        property var changes: []
        property var removed: []
        property var declared: []
        property string budgets: JSON.stringify({ title: "Budgets, November 2026", accounts: [], charts: [], left_out: [], budgets: [], groups: [], coming: [], reserves: [], mail: [], choices: [{ id: "home", title: "Home" }], incomes: [] })
        property string moneyMail: ""

        function text(key) {
            return key
        }
        function textCounted(key, n) {
            return key + ":" + n
        }
        function viewDisplay(view) {
            return "{}"
        }
        function setViewDisplay(view, json) {}
        function textWith(key, name, value) {
            return key + ":" + value
        }
        function textArgs(key, args) {
            return key
        }
        function movements(asked) {
            const q = JSON.parse(asked)
            mock.asked = mock.asked.concat([q])
            const chips = q.way === "in" ? [{ id: "way", words: "Money in" }] : []
            return JSON.stringify({ rows: root.rows, page: 0, more: false, total: q.way === "in" && q.from !== "" ? "Money in: €1,220 paid, €1,184.10 arrived." : "", chips: chips, filter: null, accounts: [{ id: "main", title: "My bank" }, { id: "savings", title: "Savings" }], budgets: [{ id: "home", title: "Home" }, { id: "work", title: "Work" }], declares: [{ id: "work", title: "Work" }] })
        }
        function movementDetail(address) {
            return JSON.stringify(address === root.lineRow.address ? root.lineRow : root.bankRow)
        }
        function changeMovement(address, edit) {
            mock.changes = mock.changes.concat([{ address: address, edit: JSON.parse(edit) }])
            return JSON.stringify({ said: "Work holds €45 more for November 2026." })
        }
        function removeMovement(address) {
            mock.removed = mock.removed.concat([address])
            return JSON.stringify({ said: "Home holds €45 more for November 2026." })
        }
        function makeMovement(edit) {
            return JSON.stringify({ said: "" })
        }
        function putBackMovement(address) {
            return JSON.stringify({ said: "" })
        }
        function declaration(budget, anchor) {
            return JSON.stringify({ budget: "work", title: "Fourth quarter 2026", anchor: "2026-11-05", previous: "2026-09-30", next: "", sentences: ["From 1 October 2026 to 31 December 2026: €6,940 received excluding VAT, to declare by 1 February 2027.", "Fourth quarter 2026: €7,140 received with VAT, €6,940 excluding it."], marks: [{ key: "des:2026-10", what: "DES: October 2026", on: mock.declared.length > 0 ? "4 November 2026" : "", due: "13 November 2026" }], rows: [{ day: "Fri 2 Oct", client: "Client A", invoice: "2026-014", nature: "Services", means: "PayPal", gross: "€520", without: "€433.33 excluding VAT", known: true, address: "sioul:movement/line%3Aw1" }, { day: "Mon 5 Oct", client: "Workshop seats", invoice: "", nature: "", means: "written by hand", gross: "€120", without: "", known: true, address: "sioul:movement/line%3Aw2" }], declares: [{ id: "work", title: "The books" }] })
        }
        function linkTarget(source, href) {
            return "null"
        }
        function searchThings(query, kind, from) {
            return "[]"
        }
        function sameCandidates(key) {
            return "[]"
        }
        function bank() {
            return JSON.stringify({ store: true, any: false, balance: "", findings: [], coming: [], problem: "", accounts: [], budgets: [], reserves: [] })
        }
        function contracts() {
            return JSON.stringify({ store: true, problem: "", kinds: [], contracts: [], suggestions: [], presets: [] })
        }
        function tickBudgetAreas(areas) {
        }
        function setDeclared(key, on) {
            mock.declared = mock.declared.concat([{ key: key, on: on }])
            return ""
        }
        function invoices(asked) {
            return JSON.stringify({ rows: [], clients: [], years: [], statuses: [], said: [], declares: false })
        }
        function invoiceDraft(id) {
            return JSON.stringify({ error: "This draft is no longer there." })
        }
        function budgetAreasAsHours() {
        }
    }

    QtObject {
        id: fakeWindow

        property bool compact: false
        property var menuAt: null
        // The cards asked (`openCard`), and the window's card host (none here).
        property var cards: []
        property var cardHost: null

        function openThing(item) {
        }
        function openCard(ref) {
            fakeWindow.cards = fakeWindow.cards.concat([ref])
        }
    }

    Component {
        id: tabComponent

        MovementsTab {
            sioul: mock
            theme: testTheme
            window: fakeWindow
        }
    }

    Component {
        id: pageComponent

        BudgetsPage {
            anchors.fill: parent
            sioul: mock
            theme: testTheme
            window: fakeWindow
        }
    }

    TestCase {
        name: "Movements"
        when: windowShown

        function all(item, test, into) {
            const found = into || []
            if (!item)
                return found
            if (test(item))
                found.push(item)
            for (let i = 0; i < (item.children || []).length; ++i)
                all(item.children[i], test, found)
            if (item.contentItem && item.contentItem !== item && (item.children || []).indexOf(item.contentItem) < 0)
                all(item.contentItem, test, found)
            return found
        }

        function named(item, name) {
            return all(item, i => i.objectName === name)
        }

        function texts(item) {
            return all(item, i => i.text !== undefined && typeof i.text === "string" && i.visible).map(i => i.text)
        }

        function overlayTexts(item) {
            return all(item.Overlay.overlay, i => i.text !== undefined && typeof i.text === "string" && i.visible && i.height > 0).map(i => i.text)
        }

        function cleanup() {
            fakeWindow.compact = false
            mock.asked = []
            mock.changes = []
            mock.removed = []
            mock.declared = []
        }

        // The rows by day, newest first, fees inside their row; no sum until
        // a question has one; the filters set counted in the head, « Tout montrer » forgets them.
        function test_the_ledger_by_day_with_its_filters_as_words() {
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tryVerify(() => named(tab, "movementRow").length === 2, 5000)
            const said = texts(tab)
            verify(said.indexOf("Thursday 12 November") >= 0 && said.indexOf("Tuesday 10 November") >= 0, said)
            verify(said.indexOf("paid €1,220 · fees €35.90 · carries 3 payments") >= 0, said)
            verify(said.indexOf("+€1,184.10") >= 0, said)
            verify(!named(tab, "movementsTotal")[0].visible, "no running total")
            tab.ask({ way: "in", from: "2026-10-01" })
            tryVerify(() => named(tab, "movementsTotal")[0].visible, 2000)
            compare(named(tab, "movementsTotal")[0].text, "Money in: €1,220 paid, €1,184.10 arrived.")
            // No chip: « Plus de critères » says how many it holds; « Tout montrer » forgets them.
            const head = named(tab, "movementsHead")[0]
            compare(named(tab, "movementsFilters")[0].setCount, tab.shown.chips.length)
            verify(head.filtersSet > 0 && head.offersShowAll)
            head.showAll()
            compare(mock.asked[mock.asked.length - 1].way, "", "« Tout montrer » forgets every filter")
            compare(named(tab, "movementsChip").length, 0, "no chips under the head")
            compare(head.moreActions.length, 1, "a work budget declares: in ⋮")
            compare(head.moreActions[0].objectName, "movementsDeclaration")
            // Comptes: checkboxes, several ticked asked together, any of them shows (22 December 2026);
            // the account is the head's filter alone, never a second time in « Plus de critères ».
            const accounts = named(tab, "movementsAccounts")[0]
            verify(accounts.visible && accounts.multi)
            accounts.picked(["main", "savings"])
            compare(JSON.stringify(mock.asked[mock.asked.length - 1].account), JSON.stringify(["main", "savings"]))
            compare(head.filtersSet, 1)
            head.showAll()
            compare(JSON.stringify(mock.asked[mock.asked.length - 1].account), "[]")
        }

        // A row opens its pane, every field said; Back gives the list again.
        function test_a_row_opens_in_its_pane() {
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tryVerify(() => named(tab, "movementRow").length === 2, 5000)
            named(tab, "movementRow").find(r => r.who === "Bakery").clicked()
            tryVerify(() => named(tab, "movementDetail")[0].visible, 2000)
            verify(texts(tab).indexOf("Tue 10 Nov · Bakery · −€12.50 · Home") >= 0, texts(tab))
            named(tab, "movementBack")[0].clicked()
            verify(!named(tab, "movementDetail")[0].visible && named(tab, "movementsList")[0].visible)
        }

        // Its menu by what it is made from: a bank line Changes, Ties, and is
        // Left out at once; your own line is Deleted, asked once.
        function test_the_menu_by_what_it_is_made_from() {
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tryVerify(() => named(tab, "movementRow").length === 2, 5000)
            tab.menuOf(root.bankRow.address)
            tryVerify(() => all(tab.Overlay.overlay, i => i.objectName === "movementRemove" && i.visible).length === 1, 3000)
            const items = overlayTexts(tab)
            verify(items.indexOf("movement-change") >= 0 && items.indexOf("movement-tie") >= 0 && items.indexOf("movement-removal-leave-out") >= 0, items)
            all(tab.Overlay.overlay, i => i.objectName === "movementRemove")[0].triggered()
            compare(mock.removed, [root.bankRow.address], "Leave out at once, with Undo after")
            tab.menuOf(root.lineRow.address)
            tryVerify(() => overlayTexts(tab).indexOf("movement-removal-delete") >= 0, 3000)
            all(tab.Overlay.overlay, i => i.objectName === "movementRemove" && i.text === "movement-removal-delete")[0].triggered()
            tryVerify(() => overlayTexts(tab).indexOf("movement-delete-ask") >= 0, 3000, "asked once")
            compare(mock.removed.length, 1, "nothing deleted before the answer")
        }

        // Change… on a bank line, from its menu and from its pane: the movement's side card by
        // its key (card-unity step 11), never a form of its own; « New movement » opens a new
        // one's card, on the account the tab shows when it shows one.
        function test_change_opens_the_movement_s_side_card() {
            fakeWindow.cards = []
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tryVerify(() => named(tab, "movementRow").length === 2, 5000)
            tab.openMovement(root.bankRow.address)
            actionsOf(tab).changeNow(root.bankRow)
            compare(fakeWindow.cards.length, 1)
            compare([fakeWindow.cards[0].kind, fakeWindow.cards[0].itemId], ["movement", root.bankRow.key])
            verify(all(tab.Overlay.overlay, i => i.objectName === "movementAmount").length === 0, "no form of its own")
            tab.menuOf(root.bankRow.address)
            tryVerify(() => all(tab.Overlay.overlay, i => i.objectName === "movementChange" && i.visible).length === 1, 3000)
            all(tab.Overlay.overlay, i => i.objectName === "movementChange")[0].triggered()
            compare(fakeWindow.cards.length, 2)
            compare(fakeWindow.cards[1].itemId, root.bankRow.key)
            actionsOf(tab).closeAll()
            tab.asked = Object.assign({}, tab.asked, { account: ["main"] })
            tab.startNew()
            compare(fakeWindow.cards[2], { kind: "movement", making: true, fill: { account: "main" } })
            tab.asked = Object.assign({}, tab.asked, { account: [] })
            tab.startNew()
            compare(fakeWindow.cards[3].fill, {})
        }

        // For the declaration: its sentences, the receipts book, Save; a row's
        // second line its invoice, the nature sold, the means and, under VAT,
        // what is without it; a receipt no invoice describes, its means alone.
        function test_the_declaration_and_its_register() {
            const tab = createTemporaryObject(tabComponent, root, { width: 900, height: 700 })
            tryVerify(() => named(tab, "movementRow").length === 2, 5000)
            named(tab, "movementsHead")[0].moreActions[0].trigger()
            tryVerify(() => named(tab, "declarationView")[0].visible, 2000)
            compare(named(tab, "declarationSentence").length, 2)
            compare(named(tab, "receiptRow").length, 2)
            verify(named(tab, "receiptsSave")[0].visible)
            const said = texts(named(tab, "declarationView")[0])
            verify(said.indexOf("2026-014  ·  Services  ·  PayPal  ·  €433.33 excluding VAT") >= 0, said)
            verify(said.indexOf("written by hand") >= 0, said)
            // Declared: a tap, kept on every device; said once it is, with its day.
            compare(named(tab, "declarationMark").length, 1)
            const declared = named(tab, "declaredButton")[0]
            compare(declared.text, "books-declared")
            declared.clicked()
            compare(JSON.stringify(mock.declared), JSON.stringify([{ key: "des:2026-10", on: true }]))
            tryVerify(() => named(tab, "declaredButton")[0].text === "books-not-declared", 2000, "read again: declared")
            verify(texts(named(tab, "declarationView")[0]).indexOf("books-declared-on:DES: October 2026 4 November 2026") >= 0, texts(named(tab, "declarationView")[0]))
        }

        // The page: five tabs, Overview first, and Overview again when it comes back;
        // Invoices made when a draft is opened there.
        function test_the_page_opens_on_overview() {
            const page = createTemporaryObject(pageComponent, root)
            tryVerify(() => named(page, "moneyTabs:invoices").length === 1, 5000)
            compare(page.tab, 0)
            named(page, "moneyTabs:movements")[0].clicked()
            compare(page.tab, 2)
            tryVerify(() => named(page, "movementRow").length === 2, 5000, "made at first show")
            page.visible = false
            compare(page.tab, 0, "hidden, it opens on Overview next time")
            page.visible = true
            page.openMovement(root.bankRow.address)
            compare(page.tab, 2, "a link opens the tab it names")
            page.openInvoiceDraft("20261117-090000-abcdef")
            compare(page.tab, 4, "a draft opens in Invoices")
            tryVerify(() => page.invoices !== null && page.invoices.draftId === "20261117-090000-abcdef", 3000)
            // The declaration from Invoices: its Back gives Invoices again.
            page.openDeclaration("", 4)
            compare(page.tab, 2)
            tryVerify(() => named(page, "declarationView").length === 1 && named(page, "declarationView")[0].visible, 3000)
            named(page, "declarationBack")[0].clicked()
            compare(page.tab, 4, "Back: the tab it came from")
        }

        // At a phone's 412 points: nothing past the edge.
        function test_a_phone_keeps_every_row_within_its_width() {
            fakeWindow.compact = true
            const tab = createTemporaryObject(tabComponent, root, { width: 412 - 32, height: 700 })
            tryVerify(() => named(tab, "movementRow").length === 2, 5000)
            for (const row of named(tab, "movementRow")) {
                const right = row.mapToItem(root, row.width, 0).x
                verify(right <= 412, "a row within the phone's width: " + right)
            }
        }

        // A bank line's pane at 360 points (10 November 2026: its buttons were past the
        // edge, its words cut with them): Back, Change… and ⋮ on one line within it; its ties
        // on the links toolbar fixed under it (the light cards).
        function test_a_movement_s_pane_fits_a_small_phone() {
            fakeWindow.compact = true
            const tab = createTemporaryObject(tabComponent, root, { width: 360 - 16, height: 700 })
            tryVerify(() => named(tab, "movementRow").length === 2, 5000)
            tab.openMovement(root.bankRow.address)
            tryVerify(() => named(tab, "movementDetail")[0].visible, 2000)
            waitForRendering(tab)
            const row = named(tab, "movementBack")[0].parent
            verify(row.implicitWidth <= 360 - 16, "its buttons' row: " + row.implicitWidth)
            const buttons = Array.from(row.children).filter(c => c.visible && c.text !== undefined)
            compare(buttons.length, 3, "Back, Change… and ⋮")
            const toolbar = named(tab, "movementToolbar")[0]
            verify(toolbar.visible && toolbar.item !== null, "the links toolbar under the pane")
            verify(toolbar.mapToItem(tab, toolbar.width, toolbar.height).x <= 360 - 16 + 0.5, "within the screen")
            for (const button of buttons)
                verify(button.mapToItem(tab, button.width, 0).x <= 360 - 16 + 0.5, button.text + " within the screen: " + button.mapToItem(tab, button.width, 0).x)
        }

        function actionsOf(tab) {
            return all(tab, i => i.changeNow !== undefined)[0]
        }
    }
}
