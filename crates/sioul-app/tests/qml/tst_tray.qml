// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Sioul's icon in the tray (qml-desktop/Tray.qml): its menu holds Close the
// work day (Work done) and the whole day (Day done, before sleep), each opening its sheet in the window, in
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
        function textWith(id, name, value) {
            return id + " " + value
        }
        function textArgs(id, json) {
            const said = JSON.parse(json)
            return said.name + ", " + said.end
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
        // The window, the card's two lines, the two closings, "I'm eating now", « C'est trop »,
        // Quit: eight entries (the meal's while a meal is set), four separators.
        const entries = tray.menu.items.filter(item => !item.separator)
        compare(entries.map(item => item.text), ["tray-hide", "dnd-switch, reach-len-60", "through-say, reach-len-15", "review-close-work", "review-close-night", "meal-now", "too-much", "tray-quit"])
        compare(tray.menu.items.length, 12)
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

    // The card « Maintenant »'s two lines, with the same ends; the one that holds is ended by
    // its name, and nothing else is offered while everything is on hold.
    function test_the_menu_closes_or_opens_the_door() {
        const dnd = root.entry("trayDnd")
        const through = root.entry("trayThrough")
        words.pressed = []
        dnd.triggered()
        through.triggered()
        compare(words.pressed, ["dnd true 60", "through true 15"])
        shownWindow.moment = { dnd: { on: true, state: "dnd", paused: false } }
        compare([dnd.text, through.text], ["now-stop-one dnd-switch", "through-say, reach-len-15"])
        dnd.triggered()
        compare(words.pressed[2], "dnd false 0")
        shownWindow.moment = { dnd: { on: false, state: "reachable", paused: false, through: { line: "until 14:32", until: "14:32", until_at: 1 } } }
        compare([dnd.text, through.text], ["dnd-switch, reach-len-60", "now-stop-one through-say"])
        through.triggered()
        compare(words.pressed[3], "through false 0")
        // « Joignable », said by an older Sioul on another device.
        shownWindow.moment = { dnd: { on: false, state: "reachable", paused: false } }
        compare(through.text, "now-stop-one through-say")
        through.triggered()
        compare(words.pressed[4], "usual ")
        shownWindow.moment = { dnd: { on: true, state: "dnd", paused: true }, now: { kind: "hold" } }
        verify(!dnd.visible && !through.visible)
        shownWindow.moment = { dnd: { on: false, state: "usual", paused: false } }
        verify(dnd.visible && through.visible)
    }

    function test_a_message_clicked_goes_to_the_window() {
        shownWindow.asked = []
        tray.messageClicked()
        compare(shownWindow.asked, ["message"])
    }
}
