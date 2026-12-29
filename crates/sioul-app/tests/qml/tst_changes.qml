// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Every view that reads its kind itself reads it again when that kind
// changed elsewhere (docs/client.md, "Every view shows a change at once"):
// the contracts' and the bank's sections on money, the Papers page on
// papers and persons, the Time page on projects; each while it shows, and
// never while it is hidden. A stand-in for Sioul says the change, as the
// window's listener does; fiction only. Run by tools/qml-test.sh.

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

    QtObject {
        id: mock

        signal moneyChanged
        signal papersChanged
        signal thingWritten(string token, string answer)
        // A paper's renewal (`datedAct("plan-renewal")`), answered late by a test; the old door counted.
        property var dated: []
        function datedAct(token, act, json) {
            mock.dated = mock.dated.concat([{ token: token, act: act, args: JSON.parse(json) }])
        }
        property int doors: 0
        function planRenewal(id) {
            mock.doors += 1
            return ""
        }
        signal personsChanged
        signal projectsChanged
        signal linksChanged
        signal sharedIn(string stores)

        // How often each view was read.
        property var reads: ({})
        // The bank's accounts (none unless a test gives some), and the clipboard.
        property var accounts: []
        property var copied: []
        property string status: ""

        function copyText(words) {
            mock.copied = mock.copied.concat([words])
            return true
        }

        function read(what) {
            const next = Object.assign({}, mock.reads)
            next[what] = (next[what] || 0) + 1
            mock.reads = next
        }
        function count(what) {
            return mock.reads[what] || 0
        }

        function text(key) { return key }
        function textWith(key, name, value) { return key + ": " + value }
        function textArgs(key, args) { return key }
        function textCounted(key, n) { return key }
        function zoneOffset(seconds) { return 0 }
        function contracts() {
            mock.read("contracts")
            return JSON.stringify({ store: true, problem: "", contracts: [], kinds: [], presets: [], suggestions: [] })
        }
        function bank() {
            mock.read("bank")
            return JSON.stringify({ store: true, problem: "", accounts: mock.accounts, balance: "", budgets: [], findings: [], reserves: [] })
        }
        function papers() {
            mock.read("papers")
            return JSON.stringify({ store: true, problem: "", kinds: [], families: [], choices: [], chips: [] })
        }
        function projectRows() {
            mock.read("projects")
            return "[]"
        }
        // The Time page asks; its view comes as the window's job gives it (`timeView`).
        property string timeView: ""
        function showTimePage(period, anchor, project) {
            mock.timeView = JSON.stringify({ title: period + " " + anchor, sentence: "", total: "", most: "", bars: [], entries: [], projects: [] })
        }
        function viewFlag(key) { return false }
        // Sioul's acts made off the window's thread (`actOff`, answered by `actedOff`): set
        // by a test to a function that keeps what was asked; unset, the old doors answer at once.
        property var actOff: undefined
        signal actedOff(string token, string answer)
        property int imports: 0
        function importBank(file) {
            mock.imports += 1
            return JSON.stringify({ ok: true, said: "imported at once" })
        }
    }

    QtObject {
        id: shell

        property var moment: ({ quiet: false, line: "" })
        property string today: "2099-01-05"
        property string sioulLocale: "en_GB"
        function openCard(ref) {}
        function openTask(uid) {}
        function openDraft(id) {}
        function openProject(id) {}
    }

    Component {
        id: contractsComponent

        ContractsSection {
            width: root.width
            sioul: mock
            theme: testTheme
            window: shell
        }
    }

    Component {
        id: bankComponent

        BankSection {
            width: root.width
            sioul: mock
            theme: testTheme
        }
    }

    // A Sioul that answers off the window's thread (`ask`, `answered`), its old door counted.
    QtObject {
        id: asker

        signal moneyChanged
        signal papersChanged
        signal personsChanged
        signal sharedIn(string stores)
        signal thingWritten(string token, string answer)
        signal answered(string key, string answer)
        property var asks: []
        property int doors: 0
        function ask(kind, json) {
            asker.asks = asker.asks.concat([kind + " " + json])
            return ""
        }
        function papers() {
            asker.doors += 1
            return JSON.stringify({ store: true, problem: "", kinds: [], families: [], choices: [], chips: [] })
        }
        function datedAct(token, act, json) {
        }
        function text(key) { return key }
        function textWith(key, name, value) { return key + ": " + value }
        function textArgs(key, args) { return key }
        function textCounted(key, n) { return key }
        function zoneOffset(seconds) { return 0 }
        function viewFlag(key) { return false }
    }

    Component {
        id: papersAskedComponent

        PapersPage {
            width: root.width
            height: root.height
            sioul: asker
            theme: testTheme
            window: shell
        }
    }

    Component {
        id: papersComponent

        PapersPage {
            width: root.width
            height: root.height
            sioul: mock
            theme: testTheme
            window: shell
        }
    }

    Component {
        id: timeComponent

        TimePage {
            width: root.width
            height: root.height
            sioul: mock
            theme: testTheme
            window: shell
        }
    }

    TestCase {
        id: test

        name: "Changes"
        when: windowShown

        function init() {
            mock.reads = {}
        }

        // Said once, a view reads again while it shows; hidden, it waits for
        // its return, which reads it (its own onVisibleChanged).
        function heard(component, what, say) {
            const view = test.createTemporaryObject(component, root)
            test.waitForRendering(view)
            const first = mock.count(what)
            verify(first >= 1, what + " read as it opens")
            say()
            compare(mock.count(what), first + 1, what + ": read again at once")
            view.visible = false
            say()
            compare(mock.count(what), first + 1, what + ": nothing read while hidden")
            view.visible = true
            compare(mock.count(what), first + 2, what + ": read on its return")
            view.destroy()
            wait(0)
        }

        // A paper's renewal is planned by the forms' thread (`datedAct("plan-renewal")`,
        // `dated::act`): nothing on the window's thread, a second press while it is asked makes
        // nothing more, the papers read again on its answer alone and its problem said there;
        // another asker's answer is not the page's.
        // Let go after a while unseen (PageKeeper.qml), Papers made again gives back the persons
        // ticked and its words searched; a paper matched then by what it gave back.
        function test_papers_made_again_give_back_their_persons_and_words() {
            const first = createTemporaryObject(papersComponent, root)
            first.forIds = ["p1", "p2"]
            first.query = "passport"
            const state = JSON.parse(JSON.stringify(first.keptState()))
            const again = createTemporaryObject(papersComponent, root)
            again.restoreState(state)
            compare([JSON.stringify(again.forIds), again.query], [JSON.stringify(["p1", "p2"]), "passport"])
            verify(again.matches({ title: "Passport", holder: "", kind: "" }), "asked a paper: matched by the words given back")
            verify(!again.matches({ title: "Rent", holder: "", kind: "" }))
        }

        function test_a_paper_s_renewal_waits_for_its_answer_once() {
            const view = test.createTemporaryObject(papersComponent, root)
            test.waitForRendering(view)
            mock.dated = []
            mock.doors = 0
            const first = mock.count("papers")
            view.planRenewal("pa-1")
            view.planRenewal("pa-1")
            compare(mock.dated.length, 1, "one while it is asked")
            compare([mock.dated[0].act, mock.dated[0].args.id], ["plan-renewal", "pa-1"])
            compare(mock.count("papers"), first, "nothing read again before its answer")
            mock.thingWritten("another", JSON.stringify({ kind: "dated", act: "plan-renewal", key: "pa-1", problem: "elsewhere" }))
            compare(view.problem, "", "another asker's answer")
            mock.thingWritten(mock.dated[0].token, JSON.stringify({ kind: "dated", act: "plan-renewal", key: "pa-1", problem: "papers-no-date" }))
            compare(view.problem, "papers-no-date", "its problem said")
            compare(mock.count("papers"), first + 1, "the papers read again")
            mock.thingWritten(mock.dated[0].token, JSON.stringify({ kind: "dated", act: "plan-renewal", key: "pa-1", problem: "" }))
            compare(view.problem, "papers-no-date", "an answer heard once")
            view.planRenewal("pa-1")
            compare(mock.dated.length, 2, "asked again once answered")
            compare(mock.doors, 0, "nothing on the window's thread")
        }

        // The wallet is read off the window's thread as the page opens (`ask("papers-view")`):
        // nothing read on the window's thread, the page as it was until the answer, then what
        // it says; asked again when the papers change; another question's answer not taken.
        function test_the_wallet_is_read_off_the_window_s_thread() {
            asker.asks = []
            asker.doors = 0
            const view = test.createTemporaryObject(papersAskedComponent, root)
            test.waitForRendering(view)
            verify(asker.asks.indexOf("papers-view ") >= 0, "asked as it opens: " + JSON.stringify(asker.asks))
            compare(view.shown.store, false, "nothing shown before its answer")
            asker.answered("letters-view ", JSON.stringify({ store: true, problem: "another page's", kinds: [], families: [], choices: [], chips: [] }))
            compare(view.shown.store, false, "another question's answer")
            asker.answered("papers-view ", JSON.stringify({ store: true, problem: "papers-no-date", kinds: [], families: [], choices: [], chips: [] }))
            compare([view.shown.store, view.shown.problem], [true, "papers-no-date"], "filled in on its answer")
            const before = asker.asks.length
            asker.papersChanged()
            verify(asker.asks.length > before, "asked again when the papers change")
            compare(view.shown.problem, "papers-no-date", "what it has kept meanwhile")
            compare(asker.doors, 0, "the old door never called")
        }

        function test_money_reaches_the_contracts_and_the_bank() {
            heard(contractsComponent, "contracts", () => mock.moneyChanged())
            heard(bankComponent, "bank", () => mock.moneyChanged())
        }

        function test_papers_and_persons_reach_the_papers_page() {
            heard(papersComponent, "papers", () => mock.papersChanged())
            heard(papersComponent, "papers", () => mock.personsChanged())
        }

        // An account's name copies as it shows, its number masked as it is; its balance as an
        // amount (CopyText.qml, 12 December 2026). Invented account.
        function test_an_account_copies_as_it_shows() {
            mock.copied = []
            mock.accounts = [{ id: "acc-1", kind: "current", title: "Everyday account ••• 0189", balance: "€1,204.50", fresh: [], payout: "", fills: [], floor_text: "", topped_up_by: [], top_ups: [], two_accounts: false, unplaced: 0, movements: [] }]
            try {
                const view = test.createTemporaryObject(bankComponent, root)
                test.waitForRendering(view)
                const all = (item, name, out) => {
                    out = out || []
                    for (const kid of item.children || []) {
                        if (kid.objectName === name)
                            out.push(kid)
                        all(kid, name, out)
                    }
                    return out
                }
                const name = all(view, "bankAccountName")[0]
                verify(name !== undefined)
                compare([name.kind, name.copied], ["account", "Everyday account ••• 0189"])
                name.value = "FR7630006000011234567890189"
                compare(name.copied, "Everyday account ••• 0189", "never the whole number, whatever it is given")
                name.copy(name.copied)
                compare(mock.copied, ["Everyday account ••• 0189"])
                compare(all(view, "bankBalance")[0].kind, "amount")
            } finally {
                mock.accounts = []
            }
        }

        // A bank's export chosen on a phone is taken in off the window's thread (`actOff`
        // "bank-import"): the reading said meanwhile, nothing taken in by the window itself, the
        // answer said, the section read again.
        function test_a_bank_export_is_taken_in_off_the_window_s_thread() {
            const asked = []
            mock.actOff = (token, act, json) => asked.push({ token: token, act: act, json: JSON.parse(json) })
            try {
                const view = test.createTemporaryObject(bankComponent, root)
                test.waitForRendering(view)
                const doc = "content://org.example.cloud.documents/document/export.ofx"
                view.importFile(doc, "")
                compare(asked.length, 1)
                compare(asked[0].act, "bank-import")
                compare(asked[0].json, { file: doc, account: "" })
                compare(view.said, "import-reading", "the reading said")
                compare(mock.imports, 0, "nothing taken in on the window's thread")
                const reads = mock.count("bank")
                mock.actedOff(asked[0].token, JSON.stringify({ ok: false, said: "Not an export this Sioul reads." }))
                compare([view.said, view.saidWell], ["Not an export this Sioul reads.", false])
                verify(mock.count("bank") > reads, "read again")
            } finally {
                mock.actOff = undefined
            }
        }

        function test_projects_reach_the_time_page() {
            heard(timeComponent, "projects", () => mock.projectsChanged())
        }
    }
}
