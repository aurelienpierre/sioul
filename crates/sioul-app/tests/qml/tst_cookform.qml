// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Cuisiner… » in a meal's menu (NeedMenu.qml) and the line it asks
// (CookForm.qml; docs/tasks.md, « A cooking and its meal »): offered on a
// meal to come, never on a nap, the night, a meal taken out or a day past;
// the line typed goes to `cookFor` with the meal's day, key and name, once,
// never empty; the menu shows no count of cookings (safety test 10). On a
// stand-in for Sioul. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 800

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property var cooked: []

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function cookFor(day, key, name, line) {
            mock.cooked = mock.cooked.concat([[day, key, name, line]])
        }
    }

    NeedMenu {
        id: menu

        sioul: mock
        theme: testTheme
    }

    CookForm {
        id: form

        sioul: mock
        theme: testTheme
    }

    SignalSpy {
        id: asked

        target: menu
        signalName: "cookAsked"
    }

    TestCase {
        name: "CookForm"
        when: windowShown

        function find(name) {
            for (let i = 0; i < menu.count; i++) {
                const item = menu.itemAt(i)
                if (item && item.objectName === name)
                    return item
            }
            return null
        }

        function cleanup() {
            menu.close()
            form.close()
            mock.cooked = []
            asked.clear()
        }

        function test_offered_on_a_meal_to_come_alone() {
            const today = { date: "2099-01-05", today: true, past: false, ahead: true }
            const dinner = { kind: "meal", key: "meal:2", name: "Dinner", off: false, past: false, added: false, changed: false }
            menu.show(today, dinner, null, false)
            const cook = find("needCook")
            verify(cook !== null, "the entry is there")
            verify(cook.visible, "on a meal to come")
            compare(cook.text, "meal-cook")
            verify(!/[0-9]/.test(cook.text), "no count of cookings")
            cook.triggered()
            compare(asked.count, 1)
            menu.close()
            for (const [day, item, why] of [[today, { kind: "nap", key: "nap:0", off: false, added: false, changed: false }, "a nap"], [today, { kind: "sleep", key: "sleep", off: false, added: false, changed: false }, "the night"], [today, Object.assign({}, dinner, { off: true }), "a meal taken out"], [{ date: "2099-01-04", today: false, past: true }, dinner, "a day past"], [today, Object.assign({}, dinner, { past: true }), "a meal over"]]) {
                menu.show(day, item, null, false)
                verify(!find("needCook").visible, why)
                menu.close()
            }
            menu.show(today, dinner, null, true)
            verify(!find("needCook").visible, "a night's alarm alone")
        }

        function test_the_line_typed_is_made_once_for_that_meal() {
            form.ask("2099-01-05", "meal:2", "Dinner")
            tryCompare(form, "opened", true)
            const what = findChild(form.contentItem, "cookWhat")
            const make = findChild(form.contentItem, "cookMake")
            verify(what !== null && make !== null)
            verify(!make.enabled, "nothing typed, nothing made")
            what.text = "   "
            verify(!make.enabled, "blank is nothing")
            form.make()
            compare(mock.cooked.length, 0)
            what.text = "Gratin"
            verify(make.enabled)
            make.clicked()
            compare(mock.cooked, [["2099-01-05", "meal:2", "Dinner", "Gratin"]])
            tryCompare(form, "opened", false)
            // Asked again: the line is empty again.
            form.ask("2099-01-06", "meal:0", "")
            compare(findChild(form.contentItem, "cookWhat").text, "")
        }
    }
}
