// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// "I'm eating now" in the status line (StatusLine.qml; docs/health.md, "I'm
// eating now"), on a stand-in for Sioul, on a computer's width and a phone's:
// offered while a meal is set, one press starting the meal nearest in time,
// whatever the hour; a switch while a meal's eating goes on, whose press ends
// it; "Dinner instead" in one press while a meal started by hand goes on; the
// menu of today's meals starting the one named; not offered when no meal is
// set. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1000
    height: 200

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string status: ""
        property string undoLine: ""
        property var eaten: []
        property int done: 0
        property string problem: ""
        function text(key) { return key }
        function textWith(key, name, value) { return key + ": " + value }
        function textArgs(key, args) { return key }
        function textCounted(key, n) { return key }
        function eatNow(key) { mock.eaten = mock.eaten.concat([key]); return mock.problem }
        function doneEating() { mock.done += 1; return mock.problem }
        function workNow() {}
        function weather() { return "{}" }
        function reach() { return "{}" }
    }

    // Today's three meals, as the backend says them (health.rs, `meal_moment`).
    readonly property var choices: [{ key: "meal:0", name: "Breakfast" }, { key: "meal:1", name: "Lunch" }, { key: "meal:2", name: "Dinner" }]

    // A late afternoon, lunch long past: nothing going on, lunch the nearest.
    function waiting() {
        return { offered: true, eating: false, key: "", name: "", taken: false, until: "", next: { key: "meal:1", name: "Lunch" }, instead: null, choices: root.choices }
    }

    // Lunch started by hand at 15:10, until 15:40: dinner the nearest other one.
    function eating() {
        return { offered: true, eating: true, key: "meal:1", name: "Lunch", taken: true, until: "15:40", next: { key: "meal:2", name: "Dinner" }, instead: { key: "meal:2", name: "Dinner" }, choices: root.choices }
    }

    QtObject {
        id: shell

        property bool compact: false
        property var moment: ({ quiet: false, sleep: false, time: "work", reason: "working", line: "", work_now_until: "", meal: root.waiting() })
        property var offer: ({ kind: "", line: "", button: "" })
        property var pauses: ({ nothing: false, usual_end: "", moved_end: "", can_keep: false })
        property var undoMore: null
        property var everyDay: null
        property string lastDone: ""
        property string lastDoneSaid: ""
        property var lastDoneSupplies: null
        property string freeSaid: ""
        property var menuAt: null
    }

    Component {
        id: lineComponent

        StatusLine {
            width: root.width
            height: 36
            window: shell
            sioul: mock
            theme: testTheme
        }
    }

    TestCase {
        name: "MealNow"
        when: windowShown

        function all(item, test, into) {
            const found = into || []
            if (!item)
                return found
            if (test(item))
                found.push(item)
            for (let i = 0; i < (item.children || []).length; ++i)
                all(item.children[i], test, found)
            return found
        }

        function named(line, name) {
            return all(line, i => i.objectName === name)[0]
        }

        function init() {
            mock.eaten = []
            mock.done = 0
            mock.problem = ""
            mock.status = ""
            shell.compact = false
        }

        function made(meal) {
            shell.moment = { quiet: false, sleep: false, time: "work", reason: "working", line: "", work_now_until: "", meal: meal }
            const line = createTemporaryObject(lineComponent, root)
            waitForRendering(line)
            return line
        }

        function test_one_press_starts_the_nearest_meal_on_a_computer_and_a_phone() {
            for (const compact of [false, true]) {
                shell.compact = compact
                mock.eaten = []
                const line = made(root.waiting())
                const press = named(line, "mealNow")
                const where = compact ? "phone" : "computer"
                verify(press !== undefined && press.visible, where + ": offered")
                compare(press.text, "meal-now", where)
                verify(!press.checked, where + ": nothing going on")
                compare(press.tip, "meal-now-tip: Lunch", where + ": says which meal")
                press.chosen()
                compare(mock.eaten, [""], where + ": the nearest, in one press")
                verify(!named(line, "mealInstead").visible, where + ": no other meal to offer yet")
                line.destroy()
            }
        }

        function test_a_second_press_ends_the_meal_going_on() {
            for (const compact of [false, true]) {
                shell.compact = compact
                mock.done = 0
                const line = made(root.eating())
                const press = named(line, "mealNow")
                verify(press.checked, "a switch, on")
                compare(press.text, "meal-done")
                press.chosen()
                compare(mock.done, 1, "I've finished")
                compare(mock.eaten, [], "no meal started")
                line.destroy()
            }
        }

        function test_dinner_instead_in_one_press() {
            for (const compact of [false, true]) {
                shell.compact = compact
                mock.eaten = []
                const line = made(root.eating())
                const instead = named(line, "mealInstead")
                verify(instead !== undefined && instead.visible, "offered while a meal started by hand goes on")
                compare(instead.text, "meal-instead: Dinner")
                instead.chosen()
                compare(mock.eaten, ["meal:2"])
                line.destroy()
            }
            // A usual meal at its time, not started by hand: nothing to replace.
            const usual = root.eating()
            usual.taken = false
            usual.instead = null
            const line = made(usual)
            verify(!named(line, "mealInstead").visible)
            verify(named(line, "mealNow").checked, "its eating goes on: the switch is on")
        }

        function test_the_menu_starts_the_meal_named() {
            const line = made(root.waiting())
            line.openMealMenu()
            const menu = line.mealMenu.item
            verify(menu !== null && menu.opened, "opened")
            const names = []
            let dinner = null
            for (let i = 0; i < menu.count; ++i) {
                const item = menu.itemAt(i)
                if (item.visible)
                    names.push(item.text)
                if (item.text === "meal-now-which: Dinner")
                    dinner = item
            }
            compare(names, ["meal-now-which: Breakfast", "meal-now-which: Lunch", "meal-now-which: Dinner"], "today's meals, nothing to end")
            dinner.triggered()
            compare(mock.eaten, ["meal:2"])
            menu.close()
        }

        function test_what_went_wrong_is_said_on_the_line() {
            mock.problem = "No meal is going on."
            const line = made(root.eating())
            named(line, "mealNow").chosen()
            compare(mock.status, "No meal is going on.")
        }

        function test_not_offered_without_a_meal_set() {
            for (const meal of [{ offered: false, eating: false, choices: [] }, undefined]) {
                const line = made(meal)
                verify(!named(line, "mealNow").visible)
                verify(!named(line, "mealInstead").visible)
                line.destroy()
            }
        }
    }
}
