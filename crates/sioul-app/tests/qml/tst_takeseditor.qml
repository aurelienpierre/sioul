// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A take tied to a meal (TakesEditor.qml), when the form gives the settings'
// meals: each take's choice between a set time and before, with or after a
// meal, then the meal and the minutes; its time kept, filled with where the
// tie puts it on a usual day when the tie is chosen by hand, never when the
// form opens; two takes tied the same way to one meal refused; a tie to a
// meal gone from the settings said, tied again or untied; a tie whose take is
// gone said. Without the meals, the rows as they were (tst_takes.qml). On a
// phone's width and a form's. Invented meals. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml" as App
import "formwalk.js" as FormWalk

Item {
    id: root
    width: 520
    height: 700

    QtObject {
        id: words
        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
    }
    QtObject {
        id: theme
        property color line: "#e2dccf"
        property color muted: "#6b655c"
        property color text: "#2d2a26"
        property color warm: "#8f6330"
        property string mono: "monospace"
        // As Theme.qml's: words from outside drawn as words.
        function plain(text) { return text === undefined || text === null ? "" : String(text).replace(/</g, "<\u2060") }
    }

    readonly property var meals: [{ id: "0", name: "Breakfast", at: "07:30", end: "08:00" }, { id: "1", name: "Lunch", at: "12:30", end: "13:15" }, { id: "2", name: "Dinner", at: "19:30", end: "20:15" }]

    App.TakesEditor {
        id: takes
        width: 412
        sioul: words
        theme: theme
        usual: "1 tablet"
        onEdited: spy.edits += 1
    }
    QtObject { id: spy; property int edits: 0 }

    TestCase {
        name: "TakesEditor"
        when: windowShown

        // Every item under `item` that `match` accepts, depth first.
        function found(item, match) {
            let out = []
            for (let i = 0; i < item.children.length; ++i) {
                const child = item.children[i]
                if (match(child))
                    out.push(child)
                out = out.concat(found(child, match))
            }
            return out
        }
        function named(name) {
            return found(takes, c => c.objectName === name)
        }
        // Everything shown that ends past the editor's right edge.
        function past() {
            return found(takes, c => c.visible && c.width > 0 && c.mapToItem(takes, c.width, 0).x > takes.width + 0.5 && !found(takes, p => !p.visible).some(p => found(p, k => k === c).length > 0)).map(c => (c.objectName || c.text || c.toString()) + " ends at " + Math.round(c.mapToItem(takes, c.width, 0).x))
        }

        function init() {
            takes.width = 412
            takes.meals = root.meals
            takes.load([])
            spy.edits = 0
            wait(20)
        }

        // Typed in key by key, no field loses the keyboard, its words or its caret (formwalk.js).
        function test_typing_keeps_every_field() {
            takes.load([{ time: "08:00", amount: "" }, { time: "12:45", amount: "2 tablets", meal: "1", when: "before", minutes: 30 }])
            wait(20)
            compare(FormWalk.typingLost(this, 6, () => [takes]), [])
        }

        // A take tied to a meal says how (before, with, after), which meal and, before and
        // after, how many minutes; it keeps a time, said « sinon à »: as it was saved when the
        // form opens, where the tie puts it on a usual day once the tie is chosen by hand. A
        // time picked by hand stays. Untied, the take keeps the time it had.
        function test_a_take_tied_to_a_meal_says_it_and_keeps_a_time() {
            takes.load([{ time: "08:00", amount: "" }, { time: "12:45", amount: "2 tablets", meal: "1", when: "with", minutes: 0 }])
            wait(20)
            compare(named("takeTie").map(c => c.visible), [true, true], "each take has its choice")
            compare(named("takeWhen").map(c => [c.count, c.currentIndex, c.textAt(0), c.textAt(1), c.textAt(2), c.textAt(3)].join(" ")), ["4 0 take-meal-none take-meal-before take-meal-with take-meal-after", "4 2 take-meal-none take-meal-before take-meal-with take-meal-after"])
            compare(named("takeMeal").map(c => [c.visible, c.currentIndex].join(" ")), ["false -1", "true 1"])
            compare(named("takeMeal")[1].textAt(1), "Lunch", "the settings' meals by name")
            compare(named("takeMinutes").map(c => c.visible), [false, false], "with a meal: no minutes")
            compare(named("takeElse").map(c => c.visible), [false, true], "« sinon à » before a tied take's time")
            compare(takes.takes(), [{ time: "08:00", amount: "", meal: "", when: "", minutes: 0 }, { time: "12:45", amount: "2 tablets", meal: "1", when: "with", minutes: 0 }], "a time as saved is kept when the form opens")
            compare(spy.edits, 0, "nothing edited by loading")
            // Before a meal: the first meal, 30 minutes, and where that puts it on a usual day.
            named("takeWhen")[0].activated(1)
            compare(takes.takes()[0], { time: "07:00", amount: "", meal: "0", when: "before", minutes: 30 })
            compare([named("takeMeal")[0].visible, named("takeMeal")[0].currentIndex, named("takeMinutes")[0].visible, named("takeMinutes")[0].value, named("takeElse")[0].visible], [true, 0, true, 30, true])
            const minutes = named("takeMinutes")[0]
            minutes.value = 60
            minutes.valueModified()
            compare(takes.takes()[0], { time: "06:30", amount: "", meal: "0", when: "before", minutes: 60 })
            named("takeMeal")[0].activated(2)
            compare(takes.takes()[0], { time: "18:30", amount: "", meal: "2", when: "before", minutes: 60 })
            // After a meal: from its end, no minutes until said.
            named("takeWhen")[0].activated(3)
            compare(takes.takes()[0], { time: "20:15", amount: "", meal: "2", when: "after", minutes: 0 })
            minutes.value = 120
            minutes.valueModified()
            compare(takes.takes()[0].time, "22:15")
            // With a meal: when eating starts, the minutes gone.
            named("takeWhen")[0].activated(2)
            compare(takes.takes()[0], { time: "19:30", amount: "", meal: "2", when: "with", minutes: 0 })
            verify(!named("takeMinutes")[0].visible)
            compare(spy.edits, 6)
            // Its time picked by hand: kept, the tie too.
            const hour = found(takes, c => c instanceof ComboBox && c.objectName === "")[0]
            hour.forceActiveFocus()
            keyClick(Qt.Key_Down)
            compare(takes.takes()[0], { time: "20:30", amount: "", meal: "2", when: "with", minutes: 0 })
            // At a set time again: untied, its time as it was.
            named("takeWhen")[0].activated(0)
            compare(takes.takes()[0], { time: "20:30", amount: "", meal: "", when: "", minutes: 0 })
            compare([named("takeMeal")[0].visible, named("takeElse")[0].visible], [false, false])
            // A take added is at a set time.
            takes.add()
            compare(takes.takes()[2], { time: "08:00", amount: "", meal: "", when: "", minutes: 0 })
            // A day's wrap: 30 minutes before a meal at 00:10.
            takes.meals = [{ id: "9", name: "Night meal", at: "00:10", end: "00:40" }]
            named("takeWhen")[2].activated(1)
            compare(takes.takes()[2].time, "23:40")
        }

        // Five hours after a meal, as an agent may tie it: shown and kept.
        function test_the_most_minutes_are_the_core_s() {
            takes.load([{ time: "17:15", amount: "", meal: "1", when: "after", minutes: 300 }])
            compare(named("takeMinutes")[0].value, 300)
            compare(named("takeMinutes")[0].to, 360)
            compare(takes.takes()[0].minutes, 300)
        }

        // On a phone's width and a narrow form's, every take tied before a meal with a long
        // name: nothing ends past the editor's edge.
        function test_nothing_past_a_phone_s_edge() {
            takes.meals = [{ id: "0", name: "A breakfast with a name as long as a person may type one", at: "07:30", end: "08:00" }]
            takes.load([{ time: "07:00", amount: "", meal: "0", when: "before", minutes: 30 }, { time: "09:00", amount: "2 tablets", meal: "0", when: "after", minutes: 60 }, { time: "20:00", amount: "", meal: "5", when: "with", minutes: 0 }], ["06:15"])
            for (const width of [520, 412, 320]) {
                takes.width = width
                waitForRendering(takes)
                wait(20)
                compare(past().join("; "), "", "nothing past " + width + " points")
                compare([named("takeElse")[0].visible, named("takeElseAbove")[0].visible], [width >= 400, width < 400], "« sinon à » beside the time, above it on a phone")
            }
        }

        // Two takes of one medicine tied to the same meal the same way: refused, said under
        // the takes, until one is changed or taken out. The same meal another way is fine.
        function test_two_takes_on_one_meal_the_same_way_are_refused() {
            takes.load([{ time: "12:00", amount: "", meal: "1", when: "before", minutes: 30 }, { time: "13:15", amount: "", meal: "1", when: "after", minutes: 0 }])
            wait(20)
            compare(takes.refused, "", "before and after one meal: two ways")
            verify(!named("takesRefused")[0].visible)
            named("takeWhen")[1].activated(1)
            compare(takes.refused, "take-meal-twice:Lunch")
            compare([named("takesRefused")[0].visible, named("takesRefused")[0].text], [true, "take-meal-twice:Lunch"])
            // Whatever the minutes: the same way.
            const minutes = named("takeMinutes")[1]
            minutes.value = 60
            minutes.valueModified()
            compare(takes.refused, "take-meal-twice:Lunch")
            named("takeMeal")[1].activated(2)
            compare(takes.refused, "", "another meal")
            named("takeMeal")[1].activated(1)
            compare(takes.refused, "take-meal-twice:Lunch")
            mouseClick(found(takes, c => c instanceof ToolButton)[1])
            compare([takes.takes().length, takes.refused], [1, ""], "one taken out")
            // Refused as the form opens, too.
            takes.load([{ time: "12:30", amount: "", meal: "1", when: "with", minutes: 0 }, { time: "12:35", amount: "", meal: "1", when: "with", minutes: 0 }])
            compare(takes.refused, "take-meal-twice:Lunch")
        }

        // A take tied to a meal that is no longer in the settings: said in its row, the tie
        // kept as it is until tied to a meal there or untied. Meals switched off: the same,
        // with nothing to tie to. A tie whose take is gone is said by its time.
        function test_a_tie_to_a_meal_gone_is_said() {
            takes.load([{ time: "16:00", amount: "", meal: "7", when: "after", minutes: 120 }, { time: "08:00", amount: "" }], ["07:30"])
            wait(20)
            compare(named("takeGone").map(c => c.visible), [true, false])
            compare(named("takeGone")[0].text, "take-meal-gone")
            compare([named("takeWhen")[0].currentIndex, named("takeMeal")[0].visible, named("takeMeal")[0].currentIndex, named("takeMinutes")[0].value], [3, true, -1, 120], "how it was tied, no meal shown as chosen")
            compare(takes.takes()[0], { time: "16:00", amount: "", meal: "7", when: "after", minutes: 120 }, "kept as it is")
            compare(named("takeLost").map(c => c.text), ["take-tie-lost:07:30"])
            // Tied again, to a meal that is there.
            named("takeMeal")[0].activated(1)
            compare(takes.takes()[0], { time: "15:15", amount: "", meal: "1", when: "after", minutes: 120 })
            compare(named("takeGone").map(c => c.visible), [false, false])
            // Meals switched off, or none left: the tie still said, and untied in one choice.
            takes.meals = []
            takes.load([{ time: "16:00", amount: "", meal: "7", when: "after", minutes: 120 }])
            wait(20)
            compare([named("takeTie")[0].visible, named("takeGone")[0].visible, named("takeMeal")[0].visible], [true, true, false])
            named("takeWhen")[0].activated(2)
            compare(takes.takes()[0], { time: "16:00", amount: "", meal: "7", when: "with", minutes: 0 }, "another way, the same meal gone: its time stays")
            named("takeWhen")[0].activated(0)
            compare(takes.takes()[0], { time: "16:00", amount: "", meal: "", when: "", minutes: 0 })
            verify(!named("takeTie")[0].visible, "no meal, no tie left: no choice shown")
        }

        // The form does not give the meals: no choice shown, the takes given back as {time,
        // amount}; a take that came with a tie is given back with it, untouched.
        function test_without_the_meals_the_rows_are_as_they_were() {
            takes.meals = null
            takes.load([{ time: "08:00", amount: "" }, { time: "20:00", amount: "2 tablets" }], ["07:30"])
            wait(20)
            compare(named("takeTie").map(c => c.visible), [false, false])
            compare(named("takeElse").map(c => c.visible).concat(named("takeGone").map(c => c.visible)), [false, false, false, false])
            compare(named("takeLost").length, 0)
            compare(takes.takes(), [{ time: "08:00", amount: "" }, { time: "20:00", amount: "2 tablets" }])
            takes.load([{ time: "12:30", amount: "", meal: "1", when: "with", minutes: 0 }])
            compare(takes.takes(), [{ time: "12:30", amount: "", meal: "1", when: "with", minutes: 0 }])
        }
    }
}
