// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Money keeps its place (ListPlace.qml; docs/qt-quick.md, "A list keeps its place"), on a
// stand-in for Sioul: the overview's accounts and budgets, a budget's movements, and the bank's
// accounts and the contracts under the list of budgets. Each scrolled to its middle; a row above
// deleted, one added above, the one at the top deleted: the row at the top of the view stays at
// its pixel, or the next takes its place. Fiction only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtTest
import "../../qml"

Item {
    id: root

    width: 900
    height: 500

    Theme {
        id: testTheme
    }

    // `count` rows made by `make(n)`, those of `without` left out, those of `more` first.
    function some(count, make, without, more) {
        const out = (more || []).map(make)
        for (let n = 0; n < count; ++n)
            if ((without || []).indexOf(n) < 0)
                out.push(make(n))
        return out
    }

    QtObject {
        id: mock

        property string status: ""
        property var movements: []
        property var accounts: []
        property var contractRows: []

        signal budgetsChanged()
        signal contractsChanged()
        signal moneyChanged()

        function text(key) { return key }
        function textWith(key, name, value) { return key + ": " + value }
        function textArgs(key, args) { return key }
        function textCounted(key, n) { return key }
        function viewDisplay(view) { return "{}" }
        function zoneOffset(seconds) { return 0 }
        function budgetDetail(id, anchor, step) {
            return JSON.stringify({
                card: { id: id, title: "Budget " + id, verdict: "", sentences: [], figures: [], mood: "as-planned" }, period_title: "November", from: "2026-11-01", step: step,
                movements: mock.movements, money_in: "10", money_out: "5", points: [], low_cents: 0, high_cents: 0, target_cents: 0,
                personal: false, area: "", period_kind: "month", starts_with: ""
            })
        }
        function bank() {
            return JSON.stringify({ store: true, problem: "", accounts: mock.accounts, balance: "", budgets: [], findings: [], reserves: [] })
        }
        function contracts() {
            return JSON.stringify({ store: true, problem: "", contracts: mock.contractRows, kinds: [], presets: [], suggestions: [] })
        }
    }
    QtObject {
        id: shell

        property bool compact: false

        function openCard(card) {
        }
    }

    Component {
        id: overviewMade

        MoneyOverview {
            anchors.fill: parent
            sioul: mock
            theme: testTheme
            window: shell
        }
    }
    Component {
        id: detailMade

        ScrollView {
            id: opened

            property alias detail: detail

            anchors.fill: parent
            contentWidth: availableWidth

            ListPlace {
                id: detailPlace

                view: opened
            }
            BudgetDetail {
                id: detail

                width: opened.availableWidth
                sioul: mock
                theme: testTheme
                window: shell
                budget: "one"
                place: detailPlace
            }
        }
    }
    Component {
        id: budgetsMade

        MoneyBudgets {
            anchors.fill: parent
            sioul: mock
            theme: testTheme
            window: shell
        }
    }

    TestCase {
        id: test

        name: "PlaceMoney"
        when: windowShown

        property var flick: null

        function frame() {
            root.Window.window.update()
            waitForRendering(root)
        }

        // The keyed rows, top first; those in view.
        function every() {
            const found = []
            const walk = item => {
                for (const kid of item.children) {
                    if (!kid.visible)
                        continue
                    if (kid.placeKey !== undefined)
                        found.push({ key: kid.placeKey, y: kid.mapToItem(test.flick, 0, 0).y, height: kid.height })
                    walk(kid)
                }
            }
            walk(test.flick.contentItem)
            return found.sort((a, b) => a.y - b.y)
        }
        function rows() {
            return every().filter(r => r.y + r.height > 0 && r.y < test.flick.height)
        }

        // `kept(without, more)` gives the rows again; `n` the number in a row's key. The row
        // `from` is put at the view's top, seven points into it.
        function check(from, n, kept) {
            tryVerify(() => every().some(r => r.key === from && r.height > 0), 5000, "the row " + from + " made")
            for (let turn = 0; turn < 3; ++turn) {
                test.flick.contentY += every().find(r => r.key === from).y + 7
                frame()
            }
            const top = rows()[0]
            compare(top.key, from)
            compare(top.y, -7)
            const at = n(top.key)
            for (const change of [[[at - 2], []], [[at - 2], [90, 91]], [[], []]]) {
                kept(change[0], change[1])
                wait(0)
                frame()
                compare(rows()[0].key, top.key, JSON.stringify(change) + ": the same row at the top")
                fuzzyCompare(rows()[0].y, top.y, 0.51, "at the same pixel")
            }
            const next = rows()[1]
            kept([at], [])
            wait(0)
            frame()
            compare(rows()[0].key, next.key, "the next one at the top")
            fuzzyCompare(rows()[0].y, top.y, 0.51, "in its place")
        }

        function number(key) {
            return parseInt(key.replace(/^.*[^0-9]/, ""), 10)
        }

        function test_the_overview() {
            const view = createTemporaryObject(overviewMade, root)
            const kept = (without, more) => view.view = {
                title: "Money", accounts: [{ id: "a", title: "Account", sentences: ["It holds."], short: false, fresh: [] }], left_out: [], charts: [], chart: null, coming: [], filter: null, reserves: [], groups: [],
                budgets: root.some(30, n => ({ id: "b" + n, title: "Budget " + n, period: "November", verdict: "As planned", sentences: ["A sentence."], figures: [], mood: "as-planned" }), without, more)
            }
            kept()
            wait(0)
            frame()
            test.flick = view.contentItem
            verify(test.flick.contentHeight > view.height, "it scrolls: its height is known")
            check("budget:b9", number, kept)
        }

        function test_a_budget_s_movements() {
            const kept = (without, more) => {
                mock.movements = root.some(60, n => ({ uri: "m" + n, date: "4 November", label: "Movement " + n, amount: "1", cents: 100, planned: false, recurring: false }), without, more)
                mock.budgetsChanged()
            }
            const view = createTemporaryObject(detailMade, root)
            kept()
            wait(0)
            frame()
            test.flick = view.contentItem
            check("m20", number, kept)
            // Another budget opens at its top.
            view.detail.budget = "two"
            wait(0)
            frame()
            compare(test.flick.contentY, 0)
        }

        function budgets() {
            const view = createTemporaryObject(budgetsMade, root)
            view.view = { title: "Money", reserves: [], groups: [{ title: "Home", budgets: root.some(12, n => ({ id: "b" + n, title: "Budget " + n, period: "November", verdict: "As planned", mood: "as-planned" })) }] }
            verify(view.bankNow() !== null && view.contractsNow() !== null)
            wait(0)
            frame()
            test.flick = view
            return view
        }
        function bankRows(without, more) {
            mock.accounts = root.some(12, n => ({ id: "k" + n, title: "Account " + n, kind: "bank", balance: "1", fresh: [], floor_text: "", two_accounts: "", topped_up_by: [], fills: [], top_ups: [], sources: [], unplaced: 0, movements: [] }), without, more)
        }
        function contractRows(without, more) {
            mock.contractRows = root.some(40, n => ({ id: "c" + n, title: "Contract " + n, party: "Someone", kind_label: "Other", cost: "", covers: "", line: "Renews", ended: "", cancel: "", cancel_is_page: false }), without, more)
        }

        function test_the_bank_s_accounts_under_the_budgets() {
            bankRows()
            contractRows()
            const view = budgets()
            check("bank:k5", number, (without, more) => {
                bankRows(without, more)
                view.bank.reload()
            })
        }

        function test_the_contracts_under_the_budgets() {
            bankRows()
            contractRows()
            const view = budgets()
            check("contract:c5", number, (without, more) => {
                contractRows(without, more)
                view.contracts.reload()
            })
        }

        // The budgets in view, the bank read again under them: nothing moves.
        function test_the_budgets_stay_when_the_bank_is_read() {
            bankRows()
            contractRows()
            const view = budgets()
            view.contentY = view.originY + 60
            frame()
            const at = view.contentY
            bankRows([2, 3])
            view.bank.reload()
            wait(0)
            frame()
            compare(view.contentY, at)
        }
    }
}
