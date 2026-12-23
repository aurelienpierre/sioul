// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Sioul's icon in the tray (qml-desktop/Tray.qml): its menu holds Close the
// work day (Work done for today) and the whole day (Day done, before sleep), each opening its sheet in the window, in
// a short menu (the window, the two closings, "I'm eating now", « C'est trop », Quit); a click on one of its
// messages goes to the window, which opens what the notice offered (on
// Windows, the end of work's and the night's notices: main.qml's
// `trayMessageClicked`). On a stand-in for the window and for Sioul, which
// record what they are asked. Run by tools/qml-test.sh.

import QtQuick
import QtTest
import "../../qml-desktop"

TestCase {
    id: root

    name: "Tray"

    QtObject {
        id: shownWindow

        property bool visible: true
        property var asked: []
        // The status line's moment, its `dnd` part (everywhere.rs's `moment`).
        property var moment: ({ dnd: { on: false, state: "usual", paused: false } })

        function reviewFromTray(kind) {
            shownWindow.asked = shownWindow.asked.concat(["review " + kind])
        }
        function toggleShown() {
            shownWindow.asked = shownWindow.asked.concat(["toggle"])
        }
        function quitSioul() {
            shownWindow.asked = shownWindow.asked.concat(["quit"])
        }
        function trayMessageClicked() {
            shownWindow.asked = shownWindow.asked.concat(["message"])
        }
    }

    // Sioul's words by their ids, as `sioul.text` gives them.
    QtObject {
        id: words

        property var pressed: []

        function text(id) {
            return id
        }
        function reachChoose(state, length) {
            words.pressed = words.pressed.concat([state + " " + length])
        }
        function letEverythingThrough(on, minutes) {
            words.pressed = words.pressed.concat(["through " + on + " " + minutes])
        }
        function dndToggle(on, minutes) {
            words.pressed = words.pressed.concat(["dnd " + on + " " + minutes])
        }
        function eatNow(key) {
            words.pressed = words.pressed.concat(["eat " + key])
            return ""
        }
        function doneEating() {
            words.pressed = words.pressed.concat(["done eating"])
            return ""
        }
        function sayNeed(action, key) {
            words.pressed = words.pressed.concat(["need " + action + " " + key])
        }
        function pauseNow() {
            words.pressed = words.pressed.concat(["too much"])
        }
    }

    Tray {
        id: tray

        window: shownWindow
        sioul: words
    }

    function entry(name) {
        for (const item of tray.menu.items) {
            if (item.objectName === name)
                return item
        }
        return null
    }

    function test_the_menu_closes_the_work_day_or_the_whole_day() {
        shownWindow.asked = []
        const work = root.entry("closeWorkDay")
        const night = root.entry("closeWholeDay")
        verify(work !== null && night !== null)
        compare(work.text, "review-close-work")
        compare(night.text, "review-close-night")
        // As a click in the menu does (the item's activate, a private slot, emits it).
        work.triggered()
        night.triggered()
        compare(shownWindow.asked, ["review work", "review night"])
    }

    function test_the_menu_stays_short() {
        // The window, the three states, letting everything through, the two closings, "I'm eating
        // now", « C'est trop », Quit: twelve entries (two of the three "let everything through"
        // shown at a time, the meal's while a meal is set), five separators.
        const entries = tray.menu.items.filter(item => !item.separator)
        compare(entries.map(item => item.text), ["tray-hide", "reach-for-60", "reach-usual", "reach-menu-dnd", "through-quarter", "through-open", "through-stop", "review-close-work", "review-close-night", "meal-now", "too-much", "tray-quit"])
        compare(tray.menu.items.length, 17)
    }

    // « C'est trop » (the redesign of « now », choice 18): the tray gains it, apart, before
    // Quit; a press holds everything and brings the window back on its screen.
    function test_the_menu_offers_too_much() {
        words.pressed = []
        shownWindow.asked = []
        const tooMuch = root.entry("trayTooMuch")
        verify(tooMuch !== null && tooMuch.visible)
        const items = tray.menu.items
        const at = items.indexOf(tooMuch)
        verify(items[at - 1].separator && items[at + 1].separator, "apart from the rest")
        tooMuch.triggered()
        compare(words.pressed, ["too much"])
        compare(shownWindow.asked, [], "shown already: the window stays as it is")
        shownWindow.visible = false
        tooMuch.triggered()
        compare(shownWindow.asked, ["toggle"], "hidden: brought back")
        shownWindow.visible = true
    }

    // "I'm eating now" (docs/health.md), as the status line's button: shown while a meal is set,
    // the nearest meal started at a press; while one goes on, "I've finished" ends it.
    function test_the_menu_starts_and_ends_a_meal() {
        words.pressed = []
        const meal = root.entry("trayMealNow")
        verify(meal !== null && !meal.visible, "no meal set")
        shownWindow.moment = { dnd: { on: false, state: "usual", paused: false }, meal: { offered: true, eating: false } }
        verify(meal.visible)
        compare(meal.text, "meal-now")
        meal.triggered()
        shownWindow.moment = { dnd: { on: false, state: "usual", paused: false }, meal: { offered: true, eating: true } }
        compare(meal.text, "meal-done")
        meal.triggered()
        compare(words.pressed, ["eat ", "done eating"])
        shownWindow.moment = { dnd: { on: false, state: "usual", paused: false } }
    }

    // Health in the plan: the line is the moment's first statement when there is one,
    // « I'm getting up » while the night said goes on, said as the card « Now » says it.
    function test_the_menu_says_the_moment_s_first_statement() {
        words.pressed = []
        const line = root.entry("trayMealNow")
        shownWindow.moment = { dnd: { on: false, state: "usual", paused: false }, meal: { offered: true, eating: false },
            need: { key: "sleep", kind: "sleep", state: "going-on", first: [{ action: "up", text: "I'm getting up" }, { action: "take-back", text: "Undo" }] } }
        verify(line.visible)
        compare(line.text, "I'm getting up")
        line.triggered()
        compare(words.pressed, ["need up sleep"])
        shownWindow.moment = { dnd: { on: false, state: "usual", paused: false } }
    }

    // "Let everything through" (docs/do-not-disturb.md): a quarter of an hour or until stopped while off;
    // Stop alone while on, and Reachable not ticked for it.
    function test_the_menu_lets_everything_through() {
        words.pressed = []
        verify(root.entry("trayThroughQuarter").visible && root.entry("trayThroughOpen").visible && !root.entry("trayThroughStop").visible)
        root.entry("trayThroughQuarter").triggered()
        root.entry("trayThroughOpen").triggered()
        compare(words.pressed, ["through true 15", "through true 0"])
        shownWindow.moment = { dnd: { on: false, state: "reachable", paused: false, through: { line: "until 14:32", until: "14:32", until_at: 1 } } }
        verify(!root.entry("trayThroughQuarter").visible && !root.entry("trayThroughOpen").visible && root.entry("trayThroughStop").visible)
        verify(!root.entry("trayReachable").checked, "letting everything through is not Reachable ticked")
        root.entry("trayThroughStop").triggered()
        compare(words.pressed[words.pressed.length - 1], "through false 0")
        shownWindow.moment = { dnd: { on: false, state: "usual", paused: false } }
    }

    // The three states (part 5 of "What reaches you"): the one now ticked, each pressed; no Reachable in a pause.
    function test_the_menu_offers_the_three_states() {
        words.pressed = []
        verify(root.entry("trayUsual").checked && !root.entry("trayReachable").checked && !root.entry("trayDnd").checked)
        root.entry("trayReachable").triggered()
        root.entry("trayDnd").triggered()
        compare(words.pressed, ["reachable 60", "dnd true 60"])
        shownWindow.moment = { dnd: { on: true, state: "dnd", paused: true } }
        verify(root.entry("trayDnd").checked && !root.entry("trayUsual").checked)
        verify(!root.entry("trayReachable").visible, "never during a pause")
        root.entry("trayUsual").triggered()
        compare(words.pressed[words.pressed.length - 1], "dnd false 0", "as usual: do-not-disturb off")
        shownWindow.moment = { dnd: { on: false, state: "reachable", paused: false } }
        verify(root.entry("trayReachable").checked)
        root.entry("trayUsual").triggered()
        compare(words.pressed[words.pressed.length - 1], "usual ", "as usual: Reachable ended")
        shownWindow.moment = { dnd: { on: false, state: "usual", paused: false } }
    }

    function test_a_message_clicked_goes_to_the_window() {
        shownWindow.asked = []
        tray.messageClicked()
        compare(shownWindow.asked, ["message"])
    }
}
