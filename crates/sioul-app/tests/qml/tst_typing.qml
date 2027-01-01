// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Typing keeps the keyboard, the words and the caret in every field a card or a form's part shows:
// a letter typed, a choice made or a field left saves, the part is given what it holds again, and
// a field made anew then would have lost the keyboard (a phone hides it at each letter). The
// details cards, each with the editors its pills open: a task's and an event's (CardHost.qml),
// every type of the one side card (ThingCard.qml), the answers of another device's change read
// again after each key. Then the parts the cards, the settings and the dialogs share, in a form
// that gives them back what they say. The other forms are typed in by the same measure
// (formwalk.js) in their own tests. Run by tools/qml-test.sh.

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

        compact: true
        touch: true
    }
    CardsStandIn {
        id: mock
    }
    ThingsStandIn {
        id: thingMock
    }

    // The window's part a card's host reads.
    QtObject {
        id: shell

        readonly property bool compact: true
        readonly property var theme: testTheme
        property var thingShown: null
        readonly property var sioulLocale: Qt.locale("en_GB")
    }

    // Sioul as the parts see it.
    QtObject {
        id: plain

        signal settingWritten(string key, string problem)

        function text(key) { return key === "qt-locale" ? "en_GB" : key }
        function textWith(key, name, value) { return key + ":" + value }
        function textArgs(key, args) { return key }
        function viewFlag(name) { return false }
        function completions(kind, typed) { return "[]" }
        function payText(pay) { return JSON.parse(pay).words }
        function payTyped(words) { return JSON.stringify({ amount: 2, about: false, means: "", words: words, currency: "EUR" }) }
        property var rules: [{ id: "r1", words: ["rent"], direction: "debit", to: "budget:home", account: "a" }, { id: "r2", words: ["shop"], direction: "", to: "budget:food", account: "" }]
        function saveBankRule(rule, edit) {
            const was = JSON.parse(rule)
            plain.rules = plain.rules.map(r => r.id === was.id ? Object.assign({}, r, JSON.parse(edit)) : r)
            return ""
        }
    }

    Component {
        id: hostMade

        CardHost {
            width: 412
            height: 891
            sioul: mock
            theme: testTheme
            window: shell
        }
    }
    Component {
        id: thingHostMade

        CardHost {
            width: 412
            height: 891
            sioul: thingMock
            theme: testTheme
            window: shell
        }
    }

    // Each part as its form holds it: what it says is its value at once, as new objects.
    Component {
        id: needsMade

        NeedLines {
            id: part

            width: 380
            sioul: plain
            theme: testTheme
            value: ["250 g Butter", "6 Eggs", "1 Loaf"]
            onEdited: value => part.value = JSON.parse(JSON.stringify(value))
        }
    }
    Component {
        id: payMade

        PayLines {
            id: part

            width: 380
            sioul: plain
            theme: testTheme
            value: [{ amount: 2, about: false, means: "cash", words: "bus", currency: "EUR" }, { amount: 3, about: false, means: "", words: "coffee", currency: "EUR" }]
            onEdited: value => part.value = JSON.parse(JSON.stringify(value))
        }
    }
    Component {
        id: suppliesMade

        SupplyLines {
            id: part

            width: 380
            sioul: plain
            theme: testTheme
            choices: [{ id: "s", name: "Stamps", unit: "" }, { id: "e", name: "Envelopes", unit: "" }, { id: "p", name: "Paper", unit: "sheet" }]
            value: [{ id: "s", quantity: 1 }, { id: "e", quantity: 2 }]
            onEdited: value => part.value = JSON.parse(JSON.stringify(value))
        }
    }
    Component {
        id: namesMade

        SettingRow {
            id: part

            width: 380
            sioul: plain
            theme: testTheme
            heldUntilWritten: false
            setting: ({ key: "task.categories", kind: "categories", label: "Categories", help: "", value: [{ id: "a", label: "Home" }, { id: "b", label: "Work" }, { id: "c", label: "Garden" }], choices: [] })
            onSave: (key, value, shown) => {
                part.setting = Object.assign({}, part.setting, { value: part.setting.value.map(v => v.id === value.from ? { id: v.id, label: value.to } : Object.assign({}, v)) })
            }
        }
    }
    Component {
        id: rulesMade

        BankRulesDialog {
            id: part

            sioul: plain
            theme: testTheme
            budgets: [{ id: "home", title: "Home" }, { id: "food", title: "Food" }]
            accounts: [{ id: "a", title: "Everyday", rules: plain.rules }]
            onChanged: part.refresh([{ id: "a", title: "Everyday", rules: plain.rules }])
        }
    }

    TestCase {
        name: "Typing"
        when: windowShown

        // The card, and what its pills open over it.
        function tops(host) {
            return [host].concat(Array.from(root.Overlay.overlay.children))
        }
        // Each pill's menu or editor opened in its turn, typed in, and put away.
        function inEachPill(host, what, between) {
            const lost = []
            // A task's kind given up (« none ») takes its own line off the card: no fault.
            const leaves = item => FormWalk.isCombo(item) && FormWalk.named(item).indexOf("taskKindDetail") > 0
            const typed = () => FormWalk.typeInAll(this, () => tops(host), { between: between, skip: leaves }).lost
            const names = FormWalk.shown(host, i => FormWalk.isPill(i) && !i.readOnly).map(p => p.objectName)
            for (const name of [""].concat(names)) {
                if (name !== "") {
                    const pill = FormWalk.shown(host, i => i.objectName === name)[0]
                    if (!pill)
                        continue
                    pill.clicked()
                    wait(30)
                }
                for (const said of typed())
                    lost.push(what + (name === "" ? "" : ", " + name) + ": " + said)
                for (const opened of Array.from(root.Overlay.overlay.children))
                    opened.visible = false
            }
            return lost
        }

        function test_a_task_s_card_data() {
            return ["t60", "t61", "t3", "t10", "t11", "t14", "t40", "t50", "t7"].map(uid => ({ tag: uid }))
        }
        function test_a_task_s_card(data) {
            const host = createTemporaryObject(hostMade, root)
            verify(host.show({ kind: "step", owner: data.tag }))
            wait(30)
            compare(inEachPill(host, data.tag, () => {
                mock.tasksChanged()
                mock.tiesRead()
            }), [])
            host.close()
        }

        function test_a_new_task_s_card() {
            const host = createTemporaryObject(hostMade, root)
            compare(host.startNewTask(null), "")
            wait(30)
            compare(inEachPill(host, "a new task", () => mock.tasksChanged()), [])
            host.close()
        }

        function test_an_event_s_card() {
            const host = createTemporaryObject(hostMade, root)
            verify(host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 }))
            wait(30)
            compare(inEachPill(host, "an event", () => mock.agendaChanged()), [])
            host.close()
        }

        function test_every_side_card() {
            const host = createTemporaryObject(thingHostMade, root)
            const lost = []
            for (const kind of host.thingKinds) {
                verify(host.show({ kind: kind, itemId: "x" }), kind)
                tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.kind === kind && host.thingCard.toolbarItem !== null, 5000, kind + ": its card")
                wait(30)
                lost.push(...inEachPill(host, kind, null))
                host.close()
            }
            compare(lost, [])
        }

        function test_the_parts_that_forms_share_data() {
            return [{ tag: "what one needs", made: needsMade, least: 4 }, { tag: "what one pays", made: payMade, least: 5 }, { tag: "supplies", made: suppliesMade, least: 4 }, { tag: "a setting's names", made: namesMade, least: 3 }]
        }
        function test_the_parts_that_forms_share(data) {
            const part = createTemporaryObject(data.made, root)
            waitForRendering(part)
            compare(FormWalk.typingLost(this, data.least, () => [part]), [])
        }

        function test_a_bank_account_s_rules() {
            const dialog = createTemporaryObject(rulesMade, root, {})
            dialog.show(dialog.accounts[0])
            tryCompare(dialog, "opened", true)
            compare(FormWalk.typingLost(this, 6, () => [dialog.contentItem]), [])
            dialog.close()
        }
    }
}
