// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The redesign of « now » (StatusLine.qml, NowDoor.qml, NowCard.qml;
// docs/design.md, "The status line"), on a stand-in for Sioul and for the
// window, on a computer's title bar and a phone's bottom line: the one door
// says what now is for and the need that follows, what reaches you only when
// it is not As usual, whole at 412 points and at 1400 with every state on, in
// English and French; it opens the card « Maintenant », whose rows say each
// statement with its end, offer « Je travaille » only as the core offers it
// (never while a meal you started goes on), keep the way back in the first
// row, say the scope once and the rule of what comes first behind "?";
// « C'est trop » is apart at the line's end, one press, 44 points on a phone;
// on a phone, Undo shows above the line, never in the door's place; Tab
// reaches the door before « C'est trop », and Escape in the card gives the
// focus back to the door. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1400
    height: 900

    Theme {
        id: testTheme
    }

    // The words the widths are measured with, as the catalogs say them (en, fr).
    readonly property var english: ({ "too-much": "Too much", "too-much-name": "Too much: hold everything, on all your devices", "now-door-help": "What you can say now, and what reaches you" })
    readonly property var french: ({ "too-much": "C’est trop", "too-much-name": "C’est trop : tout mettre en attente, sur tous vos appareils", "now-door-help": "Ce que vous pouvez dire maintenant, et ce qui vous joint" })

    QtObject {
        id: mock

        property string status: ""
        property string undoLine: ""
        property bool realtime: false
        property bool keyboard: false
        property string forecast: ""
        property string placesFound: ""
        property var words: ({})
        property var said: []
        function text(key) { return mock.words[key] !== undefined ? mock.words[key] : key }
        function textWith(key, name, value) { return key + ": " + value }
        function textArgs(key, args) { return key + " " + args }
        function textCounted(key, n) { return key }
        function sayWork(length) { mock.said = mock.said.concat(["work " + length]); return "" }
        property string problem: ""
        function eatNow(key) { mock.said = mock.said.concat(["eat " + key]); return mock.problem }
        function doneEating() { mock.said = mock.said.concat(["done eating"]); return "" }
        function sayNeed(action, key) { mock.said = mock.said.concat(["need " + action + " " + key]) }
        function changeNeed(edit) { mock.said = mock.said.concat(["change " + edit]); return "" }
        function pauseNow() { mock.said = mock.said.concat(["too much"]) }
        function usualHours() { mock.said = mock.said.concat(["back to the plan"]) }
        function keepUsualEnd() { mock.said = mock.said.concat(["keep end"]) }
        function setFreeNothing(on) { mock.said = mock.said.concat(["nothing " + on]) }
        function dndToggle(on, minutes) { mock.said = mock.said.concat(["dnd " + on + " " + minutes]) }
        function reachChoose(state, length) { mock.said = mock.said.concat(["reach " + state + " " + length]) }
        function letEverythingThrough(on, minutes) { mock.said = mock.said.concat(["through " + on + " " + minutes]) }
        function letPhoneThrough() { mock.said = mock.said.concat(["held shown"]) }
        function comeBack() { mock.said = mock.said.concat(["come back"]); return "null" }
        function reachTalk(verb, key) { return "" }
        function setRealtimeMode(on) {}
        function callsThrough(on, minutes) { mock.said = mock.said.concat(["calls " + on + " " + minutes]) }
        function dndChange(verb, json) { mock.said = mock.said.concat(["change dnd " + verb]); return "{}" }
        property var calls: ({ shown: false, through: false, line: "", until: "" })
        property bool phoneHolds: false
        property int heldCount: 0
        function reachCard() { return JSON.stringify({ now: ["Work until 12:30.", "The people you know reach you at once."], held: "", held_count: mock.heldCount, phone_holds: mock.phoneHolds, talks: [], calls: mock.calls }) }
        function calmSounds() { return "[]" }
        function undo() { mock.said = mock.said.concat(["undo"]) }
    }

    // What the core offers at 11:30 in work hours, As usual: « Je mange », Free time, Work done.
    function workHours() {
        return {
            quiet: false, sleep: false, time: "work", reason: "working", line: "",
            meal: { offered: true, eating: false, key: "", name: "", taken: false, until: "", next: { key: "meal:1", name: "Lunch" }, instead: null, choices: [{ key: "meal:0", name: "Breakfast" }, { key: "meal:1", name: "Lunch" }, { key: "meal:2", name: "Dinner" }] },
            dnd: { on: false, state: "usual", reachable: null, paused: false, line: "", details: [] },
            dnd_short: "",
            now: { short: "Work until 12:30", then: "Work until 12:30, then lunch", kind: "work", by_you: false, next: "Meal until 13:15", work: [], lengths: false, over_for_you: false, free: true, free_after: "", done: true, back: "", eat_until: "12:15", everywhere: true }
        }
    }

    // At 10:15, a breakfast started by hand, do-not-disturb on: no « Je travaille », Free time after the meal.
    function eating() {
        return {
            quiet: true, sleep: false, time: "meals", reason: "meal", line: "Meal until 10:42.",
            meal: { offered: true, eating: true, key: "meal:0", name: "Breakfast", taken: true, until: "10:42", next: { key: "meal:1", name: "Lunch" }, instead: { key: "meal:1", name: "Lunch" }, choices: [{ key: "meal:0", name: "Breakfast" }, { key: "meal:1", name: "Lunch" }] },
            dnd: { on: true, state: "dnd", reachable: null, paused: false, manual: true, until: "11:00", line: "Do not disturb here; news from your other devices arrives.", details: ["On your phone: silenced."] },
            dnd_short: "Do not disturb until 11:00",
            now: { short: "Meal until 10:42", then: "Meal until 10:42", kind: "meal", by_you: true, next: "Work until 12:30, then lunch", work: [], lengths: false, over_for_you: false, free: true, free_after: "10:42", done: false, back: "", eat_until: "", everywhere: true }
        }
    }

    // At 19:00 in leisure: « Je travaille » with its lengths.
    function leisure() {
        const m = root.workHours()
        m.quiet = true
        m.time = "leisure"
        m.reason = "evening"
        m.now = { short: "Leisure until 22:00", then: "Leisure until 22:00, then the night", kind: "leisure", by_you: false, next: "Night until 7:00", work: [{ length: "this-time", end: "22:00", end_at: 1 }, { length: "60", end: "20:00", end_at: 2 }, { length: "120", end: "21:00", end_at: 3 }], lengths: true, over_for_you: false, free: true, free_after: "", done: false, back: "", eat_until: "20:00", everywhere: true }
        return m
    }

    QtObject {
        id: shell

        property bool compact: false
        property var moment: root.workHours()
        readonly property var offer: ({ kind: "", line: "", button: "" })
        property var pauses: ({ nothing: false, usual_end: "17:00", moved_end: "", can_keep: false })
        property var undoMore: null
        property var everyDay: null
        property var undoShow: null
        property string lastDone: ""
        property string lastDoneSaid: ""
        property var lastDoneSupplies: null
        property string freeSaid: ""
        property var menuAt: null
        property var asked: []
        function setFreeTime(on) { shell.asked = shell.asked.concat(["free " + on]) }
        function reviewDay(kind) { shell.asked = shell.asked.concat(["review " + kind]) }
        function askNeed(key) { shell.asked = shell.asked.concat(["need " + key]) }
        function showParameters(tab) { shell.asked = shell.asked.concat(["settings " + tab]) }
    }

    Component {
        id: lineComponent

        StatusLine {
            width: root.width
            height: implicitHeight
            window: shell
            sioul: mock
            theme: testTheme
        }
    }

    // The window's keys (Commands.qml): F8 on the line made last, and the Pause key.
    Commands {
        sioul: mock
        go: null
        host: QtObject {
            function toggleNow() {
                root.lineMade.toggleNow()
            }
        }
    }
    property var lineMade: null

    TestCase {
        name: "NowCard"
        when: windowShown

        function all(item, test, into) {
            const found = into || []
            if (!item)
                return found
            if (test(item))
                found.push(item)
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                all(kids[i], test, found)
            if (item.contentItem && item.contentItem !== item && kids.indexOf(item.contentItem) < 0)
                all(item.contentItem, test, found)
            return found
        }

        function named(item, name) {
            return all(item, i => i.objectName === name)[0] || null
        }

        function init() {
            mock.said = []
            mock.status = ""
            mock.undoLine = ""
            mock.words = root.english
            shell.asked = []
            shell.compact = false
            shell.moment = root.workHours()
            shell.pauses = { nothing: false, usual_end: "17:00", moved_end: "", can_keep: false }
            mock.calls = { shown: false, through: false, line: "", until: "" }
            mock.phoneHolds = false
            mock.heldCount = 0
            mock.problem = ""
        }

        // The lines drawn, by their name, in their order.
        function lines(card) {
            return ["hold", "eat", "sleep", "work", "free", "done", "stopped", "dnd", "through", "call", "notes", "sounds"].filter(id => card.lineOf(id).visible)
        }

        // Every word drawn in the card.
        function words(card) {
            return all(card.contentItem, i => i.visible && typeof i.text === "string" && i.text !== "").map(i => i.text)
        }

        // What « ⇕ » of a line holds, by key.
        function choices(card, id) {
            return card.lineOf(id).choices.map(c => c.key)
        }

        // A choice of a line's « ⇕ », pressed in its menu.
        function pick(card, id, key) {
            const line = card.lineOf(id)
            mouseClick(line.othersButton)
            tryVerify(() => line.menu.opened)
            for (let i = 0; i < line.menu.count; ++i) {
                const item = line.menu.itemAt(i)
                if (item && item.objectName === "choice-" + key) {
                    item.triggered()
                    line.menu.close()
                    return
                }
            }
            fail("no choice " + key)
        }

        function last() {
            return mock.said[mock.said.length - 1]
        }

        // A line on a computer's title bar (`atTop`) or a phone's bottom line, `width` wide.
        function made(width, phone) {
            shell.compact = phone
            const line = createTemporaryObject(lineComponent, root, { width: width, atTop: !phone })
            root.lineMade = line
            waitForRendering(line)
            return line
        }

        function cardOf(line) {
            line.nowDoor.openCard()
            const card = line.nowDoor.cardLoader.item
            tryVerify(() => card.opened)
            waitForRendering(card.contentItem)
            wait(50)
            return card
        }

        // Whole: as wide as it asks, inside the line, left of « C'est trop ».
        function whole(line, what) {
            const door = line.nowDoor
            const tooMuch = line.tooMuch
            verify(door.visible && door.width >= door.implicitWidth - 0.5, what + ": the door whole, " + door.width + " of " + door.implicitWidth)
            const doorEnd = door.mapToItem(line, door.width, 0).x
            const tooStart = tooMuch.mapToItem(line, 0, 0).x
            verify(doorEnd <= tooStart, what + ": the door ends at " + doorEnd + ", before « C'est trop » at " + tooStart)
            verify(tooStart + tooMuch.width <= line.width + 0.5, what + ": « C'est trop » inside the line")
            verify(tooMuch.width >= tooMuch.implicitWidth - 0.5, what + ": « C'est trop » whole")
        }

        // A gesture of the day whose moment came: its line last of what you do, one press puts it
        // away; none before its moment, none while everything is held.
        function test_a_gesture_of_the_day_has_its_line() {
            const line = made(1400, false)
            const card = cardOf(line)
            compare(card.lineOf("gesture:t"), null)
            const moment = root.workHours()
            moment.need = { first: [], rest: [], sleep: [], gestures: [{ key: "gesture:t", name: "Teeth" }] }
            shell.moment = moment
            waitForRendering(card.contentItem)
            const teeth = card.lineOf("gesture:t")
            verify(teeth !== null && teeth.visible && !teeth.lit)
            compare(teeth.text, "Teeth")
            verify(teeth.y > card.lineOf("stopped").y)
            teeth.row.clicked()
            compare(last(), "need gesture-done gesture:t")
        }

        // The door says what now is for and the need that follows; nothing about reach while As usual.
        function test_the_door_says_the_time_and_the_need_that_follows() {
            const line = made(1400, false)
            compare(line.nowDoor.text, "Work until 12:30, then lunch")
            compare(line.nowDoor.icon.name, "chronometer")
            compare(line.nowDoor.Accessible.role, Accessible.ButtonMenu)
            verify(line.nowDoor.Accessible.name.indexOf(line.nowDoor.text) === 0, "its name starts with what it shows")
            compare(line.nowDoor.tip, "What you can say now, and what reaches you")
            shell.moment = root.eating()
            compare(line.nowDoor.text, "Meal until 10:42 · Do not disturb until 11:00", "the reach state and its end alone, not the devices")
            verify(line.nowDoor.text.indexOf("news from your other devices") < 0)
            compare(line.nowDoor.icon.name, "food")
        }

        // A phone: the time's few words, the bell for reach; the line 44 points high.
        function test_the_phone_keeps_the_few_words_and_44_points() {
            shell.moment = root.eating()
            const line = made(412, true)
            compare(line.implicitHeight, 44)
            compare(line.nowDoor.text, "Meal until 10:42")
            verify(line.nowDoor.Accessible.name.indexOf("Do not disturb until 11:00") > 0, "the reach state said to screen readers")
            compare(line.tooMuch.height, 44, "« C'est trop » a 44-point target")
            compare(line.tooMuch.text, "Too much", "its words on a phone too")
        }

        // Whole at 412 points and at 1400 with every state on, in English and French.
        function test_whole_on_a_phone_and_a_computer_in_both_languages() {
            const forYou = { short: "Du temps pour vous jusqu’à 19:30", then: "Du temps pour vous jusqu’à 19:30, puis dîner", kind: "for-you" }
            for (const [language, words] of [["en", root.english], ["fr", root.french]]) {
                mock.words = words
                for (const phone of [true, false]) {
                    const moment = root.eating()
                    moment.dnd_short = language === "fr" ? "Ne pas déranger jusqu’à 11:00" : "Do not disturb until 11:00"
                    moment.now = Object.assign({}, moment.now, phone ? { short: language === "fr" ? "Repas jusqu’à 10:42" : "Meal until 10:42" } : forYou)
                    shell.moment = moment
                    const line = made(phone ? 412 : 1400, phone)
                    whole(line, language + (phone ? ", 412" : ", 1400"))
                    line.destroy()
                }
            }
        }

        // « C'est trop »: apart at the end, a thin line on each side on a computer, one press, its own icon.
        function test_too_much_is_apart_and_one_press() {
            const line = made(1400, false)
            const tooMuch = line.tooMuch
            compare(tooMuch.text, "Too much")
            compare(tooMuch.icon.name, "sioul-too-much")
            compare(tooMuch.Accessible.name, "Too much: hold everything, on all your devices")
            const row = tooMuch.parent
            const at = row.children.indexOf(tooMuch)
            verify(row.children[at - 1].width === 1 && row.children[at + 1].width === 1 && row.children[at + 1].visible, "a thin line before and after")
            tooMuch.chosen()
            compare(mock.said, ["too much"])
            // The keyboard's Pause key, layout-free; a letter key does nothing.
            line.nowDoor.forceActiveFocus()
            keyClick(Qt.Key_Pause)
            compare(mock.said, ["too much", "too much"], "the Pause key")
            keyClick(Qt.Key_P)
            compare(mock.said.length, 2, "no letter key")
            verify(!cardOf(line).lineOf("hold").visible, "never inside the card")
        }

        // The card draws lines, thin lines and ⚙ alone: no heading, no sentence, no switch; and never the door's words.
        function test_only_lines_and_never_the_door_s_words() {
            const free = root.leisure()
            free.now = Object.assign({}, free.now, { kind: "free", short: "Free time", then: "Free time", back: "free-time", free: false, work: [] })
            const passing = root.workHours()
            passing.dnd = { on: false, state: "reachable", reachable: null, paused: false, through: { until: "11:45", line: "Everything comes through until 11:45." } }
            passing.dnd_short = "Everything through until 11:45"
            for (const phone of [true, false]) {
                for (const moment of [root.workHours(), root.eating(), root.leisure(), free, passing]) {
                    shell.moment = moment
                    const line = made(phone ? 412 : 1400, phone)
                    const card = cardOf(line)
                    const said = words(card)
                    for (const door of [moment.now.short, moment.now.then, moment.now.next, "Work until 12:30."].filter(w => w !== "" && w !== "Free time"))
                        verify(said.every(w => w.indexOf(door) < 0), door + " said again: " + said.join(" | "))
                    if (!phone && moment.dnd_short !== "")
                        verify(said.every(w => w.indexOf(moment.dnd_short) < 0), "nor what reaches you: " + said.join(" | "))
                    compare(all(card.contentItem, i => i.visible && i.checkable === true).length, 0, "no switch")
                    compare(all(card.contentItem, i => i.visible && i.Accessible.role === Accessible.Heading).length, 0, "no heading")
                    card.close()
                    line.destroy()
                }
            }
        }

        // The lines of each moment, in their order: they never move.
        function test_the_lines_of_each_moment() {
            mock.calls = { shown: true, through: false, line: "", until: "" }
            const day = root.workHours()
            day.need = { sleep: [{ action: "nap", text: "I'm having a nap", end: "nap, until 14:30" }] }
            shell.moment = day
            const phone = made(412, true)
            let card = cardOf(phone)
            compare(lines(card), ["eat", "sleep", "free", "done", "stopped", "dnd", "through", "call", "sounds"])
            card.close()
            phone.destroy()
            const line = made(1400, false)
            shell.moment = root.eating()
            card = cardOf(line)
            compare(lines(card), ["eat", "free", "stopped", "dnd", "through", "call"])
            card.close()
            shell.moment = root.leisure()
            card = cardOf(line)
            compare(lines(card), ["eat", "work", "free", "stopped", "dnd", "through", "call"])
            card.close()
        }

        // Each statement with its end, said by one press, which closes the card.
        function test_the_card_says_each_statement_with_its_end() {
            shell.moment = root.leisure()
            const line = made(1400, false)
            const card = cardOf(line)
            compare(card.lineOf("eat").end, "meal-say-until {\"name\":\"lunch\",\"until\":\"20:00\"}")
            mouseClick(card.lineOf("eat").row)
            compare(mock.said, ["eat "])
            verify(!card.opened, "a press closes the card")
            cardOf(line)
            compare(card.lineOf("work").end, "work-len-until: 22:00")
            compare(choices(card, "work"), ["work:60", "work:120"], "the other lengths")
            mouseClick(card.lineOf("work").row)
            compare(last(), "work this-time")
            cardOf(line)
            pick(card, "work", "work:60")
            compare(last(), "work 60")
            cardOf(line)
            compare(card.lineOf("free").end, "free-until-back")
            mouseClick(card.lineOf("free").row)
            compare(shell.asked, ["free true"])
            shell.moment = root.workHours()
            cardOf(line)
            verify(!card.lineOf("work").visible, "no « Je travaille » in work's hours")
            mouseClick(card.lineOf("done").row)
            compare(shell.asked[shell.asked.length - 1], "review work")
            verify(!card.opened, "the card gives way to the review")
            // « Où j'en suis… », global to the app (16s): always in the card, its one line asked.
            cardOf(line)
            mouseClick(card.lineOf("stopped").row)
            compare(shell.asked[shell.asked.length - 1], "need ")
            verify(!card.opened, "the card gives way to the line")
        }

        // While a meal you started goes on: its line is lit and ends with « J'ai fini »; the other
        // meal behind « ⇕ »; Free time begins after it.
        function test_no_work_while_you_eat_a_meal_you_started() {
            shell.moment = root.eating()
            const line = made(1400, false)
            const card = cardOf(line)
            const eat = card.lineOf("eat")
            verify(eat.lit)
            compare(eat.back, "meal-done")
            compare(eat.backButton.Accessible.name, "meal-done meal-say", "the button named with its line")
            verify(eat.row.Accessible.checked, "said checked")
            verify(!card.lineOf("work").visible, "« Je travaille » not offered")
            compare(card.lineOf("free").end, "free-after-meal")
            pick(card, "eat", "eat:meal:1")
            compare(last(), "eat meal:1")
            cardOf(line)
            mouseClick(eat.backButton)
            compare(last(), "done eating")
            verify(!card.opened)
        }

        // ⇕ beside « Je mange »: today's other meals; what went wrong said on the status line.
        function test_another_meal_and_what_went_wrong() {
            const line = made(1400, false)
            const card = cardOf(line)
            compare(card.lineOf("eat").choices.map(c => c.text), ["meal-now-which: Breakfast", "meal-now-which: Dinner"])
            pick(card, "eat", "eat:meal:2")
            compare(mock.said, ["eat meal:2"])
            mock.problem = "No meal is set."
            cardOf(line)
            mouseClick(card.lineOf("eat").row)
            compare(mock.status, "No meal is set.")
        }

        // Health in the plan: at a meal's time, the line says it with its own block, « Plus tard »
        // and « Pas aujourd'hui » behind « ⇕ »; a night said is lit, « Je me lève » ends it.
        function test_the_moment_s_statements() {
            const lunch = root.workHours()
            lunch.need = { key: "meal:1", kind: "meal", name: "Lunch", state: "time", said: false, line: "Lunch: it's time",
                first: [{ action: "eat", text: "I'm eating" }, { action: "later", text: "Later" }, { action: "not-today", text: "Not today" }],
                rest: [{ action: "nap", text: "I'm having a nap" }], sleep: [{ action: "nap", text: "I'm having a nap" }] }
            shell.moment = lunch
            const line = made(1400, false)
            const card = cardOf(line)
            mouseClick(card.lineOf("eat").row)
            for (const key of ["later", "not-today"]) {
                cardOf(line)
                pick(card, "eat", key)
            }
            cardOf(line)
            verify(!card.lineOf("sleep").othersButton.visible, "one rest only: no ⇕")
            mouseClick(card.lineOf("sleep").row)
            compare(mock.said, ["need eat meal:1", "need later meal:1", "need not-today meal:1", "need nap "])
            const night = root.workHours()
            night.need = { key: "sleep", kind: "sleep", name: "Night", state: "going-on", said: true, line: "Night since 01:30",
                first: [{ action: "up", text: "I'm getting up" }, { action: "take-back", text: "Undo" }], rest: [], sleep: [] }
            night.now = Object.assign({}, night.now, { kind: "night" })
            shell.moment = night
            mock.said = []
            cardOf(line)
            verify(!card.lineOf("eat").visible, "no meal offered in the night")
            compare(card.lineOf("sleep").back, "I'm getting up")
            pick(card, "sleep", "take-back")
            cardOf(line)
            mouseClick(card.lineOf("sleep").backButton)
            compare(mock.said, ["need take-back sleep", "need up sleep"])
            // The bar: a meal at its time says so in the door's place, its icon in the accent colour.
            compare(line.nowDoor.timeWords, "Night since 01:30")
            shell.moment = lunch
            compare(line.nowDoor.timeWords, "Lunch: it's time")
            verify(line.nowDoor.needCalls)
            shell.moment = root.workHours()
            verify(!line.nowDoor.needCalls)
            compare(line.nowDoor.timeWords, "Work until 12:30, then lunch")
        }

        // B12: tonight's waking, behind ⇕ beside the rest (« Réveil à… »), even with one rest only:
        // the field holds the waking as planned; a time typed and « Régler le réveil » write the
        // night's waking, that night alone, through the day's one change. No night set: not offered.
        function test_tonight_s_waking_behind_the_rest() {
            const evening = root.leisure()
            evening.need = { key: "meal:2", kind: "meal", name: "Dinner", state: "coming", said: false, line: "",
                first: [], rest: [{ action: "to-bed", text: "I'm going to bed" }], sleep: [{ action: "to-bed", text: "I'm going to bed" }], wake: "09:00" }
            shell.moment = evening
            const line = made(1400, false)
            const card = cardOf(line)
            compare(card.lineOf("sleep").choices, [{ key: "wake", text: "need-wake-menu" }])
            pick(card, "sleep", "wake")
            tryVerify(() => card.wakePopup.opened)
            verify(card.opened, "the card stays behind its field")
            const field = named(card.wakePopup.contentItem, "now-wake-field")
            compare(field.text, "09:00", "the waking as planned")
            // No hour: refused in words, the field open still.
            field.text = "25:00"
            mouseClick(named(card.wakePopup.contentItem, "now-wake-set"))
            compare(mock.said, [])
            verify(card.wakePopup.opened)
            compare(mock.status, "health-take-unreadable: 25:00")
            // By keys, half typed or emptied, then Enter: said, never another hour.
            for (const typed of ["204", ""]) {
                mock.status = ""
                field.forceActiveFocus()
                field.selectAll()
                keyClick(Qt.Key_Delete)
                for (const key of typed)
                    keyClick(key)
                keyClick(Qt.Key_Return)
                compare(mock.said, [], typed)
                verify(card.wakePopup.opened)
                verify(mock.status !== "", typed)
            }
            field.text = "08:15"
            mouseClick(named(card.wakePopup.contentItem, "now-wake-set"))
            compare(mock.said, ["change " + JSON.stringify({ date: "", key: "sleep", action: "wake", to: "08:15" })])
            evening.need = Object.assign({}, evening.need, { wake: "" })
            shell.moment = Object.assign({}, evening)
            cardOf(line)
            verify(!card.lineOf("sleep").othersButton.visible)
        }

        // « Je dors » is always offered: by day the nap first, the night at ⇕; in the evening the
        // night first; the night alone without any nap.
        function test_i_sleep_is_always_offered() {
            const day = root.workHours()
            day.need = { sleep: [{ action: "nap", text: "I'm having a nap", end: "nap, until 14:30" }, { action: "to-bed", text: "I'm going to bed", end: "night, until 7:00" }], wake: "07:00" }
            shell.moment = day
            const line = made(1400, false)
            const card = cardOf(line)
            compare(card.lineOf("sleep").text, "sleep-say")
            compare(card.lineOf("sleep").end, "nap, until 14:30")
            compare(choices(card, "sleep"), ["rest:to-bed", "wake"])
            mouseClick(card.lineOf("sleep").row)
            compare(mock.said, ["need nap "])
            cardOf(line)
            pick(card, "sleep", "rest:to-bed")
            compare(last(), "need to-bed ")
            const evening = root.leisure()
            evening.need = { sleep: [{ action: "to-bed", text: "I'm going to bed", end: "night, until 7:00" }], wake: "" }
            shell.moment = evening
            cardOf(line)
            compare(card.lineOf("sleep").end, "night, until 7:00")
            mouseClick(card.lineOf("sleep").row)
            compare(last(), "need to-bed ")
        }

        // What you said of the time is dropped with the same words, each by its own function.
        function test_a_lit_line_ends_with_its_own_word() {
            const free = root.leisure()
            free.now = Object.assign({}, free.now, { kind: "free", back: "free-time", free: false, work: [] })
            shell.moment = free
            shell.pauses = { nothing: false, usual_end: "17:00", moved_end: "", can_keep: true }
            const line = made(1400, false)
            const card = cardOf(line)
            compare(card.lineOf("free").back, "now-back-plan")
            pick(card, "free", "keep-end")
            compare(last(), "keep end")
            cardOf(line)
            mouseClick(card.lineOf("free").backButton)
            compare(shell.asked, ["free false"])
            for (const [back, id] of [["usual-hours", "work"], ["todays-plan", "done"]]) {
                const said = root.leisure()
                said.now = Object.assign({}, said.now, { back: back, by_you: true })
                shell.moment = said
                mock.said = []
                cardOf(line)
                verify(card.lineOf(id).lit, id)
                compare(card.lineOf(id).back, "now-back-plan")
                mouseClick(card.lineOf(id).row)
                compare(mock.said, ["back to the plan"], "a press of the lit line does what its button says")
            }
        }

        // One press says the end shown; « ⇕ » of the three lines holds the same four, the end of
        // these hours left out when there is none.
        function test_one_press_says_the_end_shown_and_the_same_four_ends() {
            mock.calls = { shown: true, through: false, line: "", until: "" }
            const day = root.workHours()
            day.dnd = Object.assign({}, day.dnd, { end_time: "12:30", end_at: Date.now() / 1000 + 1800 })
            shell.moment = day
            const line = made(1400, false)
            const card = cardOf(line)
            const ends = { dnd: "reach-len-60", through: "reach-len-15", call: "reach-len-60" }
            for (const id of ["dnd", "through", "call"]) {
                cardOf(line)
                compare(card.lineOf(id).end, ends[id])
                compare(choices(card, id), ["15", "60", "end", "0"])
                mouseClick(card.lineOf(id).row)
                verify(!card.opened)
            }
            compare(mock.said, ["dnd true 60", "through true 15", "calls true 60"])
            mock.said = []
            for (const id of ["dnd", "through", "call"]) {
                for (const key of ["end", "0"]) {
                    cardOf(line)
                    pick(card, id, key)
                }
            }
            compare(mock.said, ["dnd true -1", "dnd true 0", "through true 30", "through true 0", "calls true 30", "calls true 0"])
            shell.moment = root.workHours()
            cardOf(line)
            compare(choices(card, "dnd"), ["15", "60", "0"], "no end known: three")
        }

        // Closed or open, never both lit; « Joignable », which an older Sioul may still say, lights
        // the open one and is never written here.
        function test_never_both_ways_and_reachable_never_written() {
            const line = made(1400, false)
            const over = root.eating()
            over.dnd = Object.assign({}, over.dnd, { through: { until: "11:45", line: "Everything comes through until 11:45." } })
            shell.moment = over
            const card = cardOf(line)
            verify(card.lineOf("through").lit && !card.lineOf("dnd").lit)
            compare(card.lineOf("through").back, "through-stop-short")
            mouseClick(card.lineOf("through").backButton)
            compare(mock.said, ["through false 0"])
            shell.moment = root.eating()
            cardOf(line)
            verify(!card.lineOf("through").lit && card.lineOf("dnd").lit)
            mouseClick(card.lineOf("dnd").backButton)
            compare(last(), "dnd false 0")
            const older = root.workHours()
            older.dnd = { on: false, state: "reachable", reachable: { until: "17:00", line: "Reachable until 17:00." }, paused: false }
            shell.moment = older
            cardOf(line)
            verify(card.lineOf("through").lit)
            mouseClick(card.lineOf("through").backButton)
            compare(last(), "reach usual ")
            verify(mock.said.every(w => w.indexOf("reach reachable") < 0))
        }

        // The end a phone's door cannot say is under the line's name there, never on a computer;
        // « J'attends un appel », in no door, says its own on both; why it holds when not pressed here.
        function test_the_phone_says_the_end_the_door_cannot() {
            mock.calls = { shown: true, through: true, line: "Expecting a call until 15:00.", until: "15:00" }
            for (const phone of [true, false]) {
                shell.moment = root.eating()
                const line = made(phone ? 412 : 1400, phone)
                const card = cardOf(line)
                compare(card.lineOf("dnd").note, phone ? "work-len-until: 11:00" : "")
                compare(card.lineOf("call").note, "work-len-until: 15:00")
                mouseClick(card.lineOf("call").backButton)
                compare(last(), "calls false 0")
                const busy = root.eating()
                busy.dnd = Object.assign({}, busy.dnd, { manual: false, why: "busy", here_off: true })
                shell.moment = busy
                cardOf(line)
                compare(card.lineOf("dnd").note, phone ? "now-why-busy, work-len-until: 11:00" : "now-why-busy")
                pick(card, "dnd", "again")
                compare(last(), "change dnd again")
                card.close()
                line.destroy()
            }
        }

        // The held notifications, shown once: on a phone while it holds some, on a computer while a
        // phone gives Sioul its own; never while everything passes.
        function test_the_held_notifications() {
            const line = made(1400, false)
            const card = cardOf(line)
            verify(!card.lineOf("notes").visible, "no phone gives its notifications")
            card.close()
            mock.phoneHolds = true
            cardOf(line)
            compare(card.lineOf("notes").text, "reach-let-through")
            mouseClick(card.lineOf("notes").row)
            compare(mock.said, ["held shown"])
            const passing = root.workHours()
            passing.dnd = Object.assign({}, passing.dnd, { through: { until: "", line: "" } })
            shell.moment = passing
            cardOf(line)
            verify(!card.lineOf("notes").visible)
            card.close()
            shell.moment = root.workHours()
            card.android = true
            cardOf(line)
            verify(!card.lineOf("notes").visible, "a phone that holds nothing")
            card.close()
            mock.heldCount = 3
            cardOf(line)
            compare(card.lineOf("notes").text, "now-held-show")
        }

        // Everything held: one line, lit, « Revenir ».
        function test_everything_held() {
            const held = root.workHours()
            held.now = Object.assign({}, held.now, { kind: "hold" })
            held.dnd = Object.assign({}, held.dnd, { on: true, paused: true })
            shell.moment = held
            const line = made(412, true)
            const card = cardOf(line)
            compare(lines(card), ["hold"])
            verify(!named(card.contentItem, "now-settings").visible)
            mouseClick(card.lineOf("hold").backButton)
            compare(mock.said, ["come back"])
        }

        // Said only when what you say here holds on this device alone; ⚙ opens what reaches you.
        function test_this_device_only_and_the_settings() {
            const line = made(1400, false)
            const card = cardOf(line)
            verify(!named(card.contentItem, "now-scope").visible)
            const alone = root.workHours()
            alone.now.everywhere = false
            shell.moment = alone
            verify(named(card.contentItem, "now-scope").visible)
            compare(named(card.contentItem, "now-scope").text, "now-here-only")
            mouseClick(named(card.contentItem, "now-settings"))
            compare(shell.asked, ["settings attention"])
            verify(!card.opened)
        }

        // Whole on a phone and a computer, in Sioul's own French, every line at once: nothing wider
        // than the card, a finger's height on a phone.
        function test_whole_at_392_and_440() {
            mock.words = Object.assign({}, root.french, { "sleep-say": "Je dors", "meal-say": "Je mange", "meal-done": "J’ai fini", "work-say-for-you": "Je travaille, sur ce temps pour vous", "free-time": "Temps libre",
                "through-say": "Tout laisser passer", "dnd-switch": "Ne pas déranger", "calls-switch": "J’attends un appel", "through-stop-short": "Arrêter", "reach-let-through": "Afficher les notifications retenues du téléphone", "now-here-only": "Sur cet appareil seulement" })
            mock.calls = { shown: true, through: true, line: "", until: "15:00" }
            mock.phoneHolds = true
            for (const phone of [true, false]) {
                const moment = root.leisure()
                moment.now = Object.assign({}, moment.now, { over_for_you: true, everywhere: false })
                moment.dnd = Object.assign({}, root.eating().dnd, { end_time: "22:00" })
                moment.need = { sleep: [{ action: "nap", text: "Je fais la sieste", end: "sieste, jusqu’à 19:30" }, { action: "to-bed", text: "Je vais me coucher", end: "" }] }
                shell.moment = moment
                const line = made(phone ? 412 : 1400, phone)
                const card = cardOf(line)
                // The window here is wide: a phone's card is 392 of its 412 points.
                if (phone)
                    card.width = 392
                waitForRendering(card.contentItem)
                wait(50)
                for (const id of lines(card)) {
                    const say = card.lineOf(id)
                    verify(say.row.height >= (phone ? 44 : 32), id + ": " + say.row.height)
                    verify(say.width <= card.contentItem.width + 0.5, id + " wider than the card")
                    for (const part of [say.row, say.backButton, say.othersButton].filter(p => p.visible))
                        verify(part.x + part.width <= say.width + 0.5, id + ": a part past its line")
                    for (const label of all(say.row, i => i.visible && i.wrapMode !== undefined && typeof i.text === "string"))
                        verify(!label.truncated && label.width >= Math.min(label.implicitWidth, 40), id + ": " + label.text)
                    if (phone && say.othersButton.visible)
                        verify(say.othersButton.width >= 44 && say.othersButton.height >= 44, id + ": « ⇕ » for a finger")
                }
                card.close()
                line.destroy()
            }
        }

        // The keyboard: F8 opens on the first line and closes; ↑ ↓ move; Enter says; → opens « ⇕ »,
        // ← or Escape closes it, then the card, and the door has the focus; no letter key.
        function test_keys() {
            const line = made(1400, false)
            keyClick(Qt.Key_F8)
            const card = line.nowDoor.cardLoader.item
            tryVerify(() => card.opened, 2000, "F8 opens the card")
            const eat = card.lineOf("eat")
            tryVerify(() => eat.row.activeFocus, 2000, "on its first line")
            verify(eat.row.visualFocus, "its ring drawn")
            // ↑ ↓ from line to line are the window's own row's (style/StyleItemDelegate.qml,
            // tst_style.qml), which a test without the window's style does not have.
            if (eat.row.keyedRow === true) {
                keyClick(Qt.Key_Down)
                verify(card.lineOf("free").row.activeFocus, "on " + root.Window.activeFocusItem)
                keyClick(Qt.Key_Up)
                verify(eat.row.activeFocus)
            }
            keyClick(Qt.Key_E)
            compare(mock.said, [], "no letter key")
            for (const close of [Qt.Key_Escape, Qt.Key_Left]) {
                keyClick(Qt.Key_Right)
                tryVerify(() => eat.menu.opened, 2000, "→ opens ⇕")
                keyClick(close)
                tryVerify(() => !eat.menu.visible, 2000, "closed by " + close + ", the keyboard on " + root.Window.activeFocusItem)
                verify(card.opened, "the card stays")
                verify(eat.row.activeFocus, "the keyboard back on the line")
            }
            keyClick(Qt.Key_Return)
            compare(mock.said, ["eat "])
            tryVerify(() => !card.visible)
            keyClick(Qt.Key_F8)
            tryVerify(() => card.opened)
            keyClick(Qt.Key_F8)
            tryVerify(() => !card.visible, 2000, "F8 again closes it")
            line.nowDoor.openCard()
            tryVerify(() => card.opened)
            keyClick(Qt.Key_Pause)
            compare(last(), "too much", "the Pause key, from the card too")
            tryVerify(() => !card.visible)
        }

        // The door's tip says what comes at once now, read when the pointer rests on it; no menu of its own.
        function test_the_door_s_tip_says_what_comes_at_once() {
            const line = made(1400, false)
            line.nowDoor.readArrives()
            compare(line.nowDoor.tip, "The people you know reach you at once.")
            mouseClick(line.nowDoor, 5, 5, Qt.RightButton)
            verify(!line.nowDoor.menuOpen, "a right click opens nothing")
        }

        // A phone: Undo above the line for its ten seconds, never in the door's place; the sounds in the card.
        function test_a_phone_shows_undo_above_the_line() {
            const line = made(412, true)
            const above = named(line, "lineAbove")
            verify(!above.visible)
            const door = line.nowDoor.text
            mock.undoLine = "Breakfast now, until 10:42."
            verify(above.visible)
            verify(above.mapToItem(line, 0, 0).y + above.height <= 0.5, "above the line, never over it")
            compare(named(above, "lineAboveSentence").text, "Breakfast now, until 10:42.")
            compare(line.nowDoor.text, door, "the door unchanged")
            verify(named(above, "lineUndo").visible)
            mouseClick(named(above, "lineUndo"))
            compare(mock.said, ["undo"])
            mock.undoLine = ""
            verify(!above.visible)
            // A problem said: above the line too, for ten seconds.
            mock.status = "No meal is going on."
            verify(above.visible)
            mock.status = ""
            verify(!line.soundsApplet.visible, "no room for the sounds in a phone's line")
            const card = cardOf(line)
            verify(card.lineOf("sounds").visible)
            mouseClick(card.lineOf("sounds").row)
            tryVerify(() => !card.opened && line.soundsApplet.menuOpen, 2000, "the card gives way to the sounds")
        }

        // Tab reaches the door before « C'est trop »; Escape in the card gives the focus back to the door.
        function test_tab_and_escape() {
            const line = made(1400, false)
            let item = line.nowDoor
            let steps = 0
            while (item !== line.tooMuch && steps < 40) {
                item = item.nextItemInFocusChain(true)
                steps += 1
            }
            compare(item, line.tooMuch, "« C'est trop » after the door")
            line.nowDoor.forceActiveFocus()
            keyClick(Qt.Key_Down)
            const card = line.nowDoor.cardLoader.item
            tryVerify(() => card.opened, 2000, "Down opens the card")
            named(card.contentItem, "now-settings").forceActiveFocus()
            keyClick(Qt.Key_Escape)
            tryVerify(() => !card.opened)
            verify(line.nowDoor.activeFocus, "the focus back to the door")
        }
    }
}
