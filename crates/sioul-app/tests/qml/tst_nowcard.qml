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
        function letPhoneThrough() {}
        function reachTalk(verb, key) { return "" }
        function setRealtimeMode(on) {}
        function callsThrough(on, minutes) {}
        function dndChange(verb, json) { return "{}" }
        function reachCard() { return JSON.stringify({ now: ["Work until 12:30."], held: "", talks: [], realtime: false, screening: "", calls: { shown: false, through: false, line: "" } }) }
        function calmSounds() { return "[]" }
        function undo() { mock.said = mock.said.concat(["undo"]) }
    }

    // What the core offers at 11:30 in work hours, As usual: « Je mange », Free time, Work done for today.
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
        }

        // A line on a computer's title bar (`atTop`) or a phone's bottom line, `width` wide.
        function made(width, phone) {
            shell.compact = phone
            const line = createTemporaryObject(lineComponent, root, { width: width, atTop: !phone })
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
            verify(named(line.nowDoor.cardLoader, "now-say") === null, "never inside the card")
        }

        // The card: each row with its end; « Je travaille » only as offered; Work done for today opens the review.
        function test_the_card_says_each_statement_with_its_end() {
            shell.moment = root.leisure()
            const line = made(1400, false)
            const card = cardOf(line)
            const eat = named(card.contentItem, "now-eat")
            verify(eat.visible)
            compare(eat.end, "meal-say-until {\"name\":\"lunch\",\"until\":\"20:00\"}")
            mouseClick(eat)
            compare(mock.said, ["eat "])
            for (const length of ["this-time", "60", "120"])
                verify(named(card.contentItem, "now-work-" + length) !== null, length)
            compare(named(card.contentItem, "now-work-this-time").text, "work-len-until: 22:00")
            compare(named(card.contentItem, "now-work-60").Accessible.name, "work-len-name: 20:00", "its end said before the press")
            mouseClick(named(card.contentItem, "now-work-60"))
            compare(mock.said[mock.said.length - 1], "work 60")
            const free = named(card.contentItem, "now-free")
            compare(free.end, "free-until-back")
            mouseClick(free)
            compare(shell.asked, ["free true"])
            verify(!named(card.contentItem, "now-done").visible, "no work to close in the evening")
            card.close()
            shell.moment = root.workHours()
            const work = cardOf(line)
            verify(!named(work.contentItem, "now-work").parent.visible, "no « Je travaille » in work's hours")
            mouseClick(named(work.contentItem, "now-done"))
            compare(shell.asked[shell.asked.length - 1], "review work")
            verify(!work.opened, "the card gives way to the review")
            // « Où j'en suis… », global to the app (16s): always in the card, its one line asked.
            const again = cardOf(line)
            const stopped = named(again.contentItem, "now-stopped")
            verify(stopped !== null && stopped.visible && named(again.contentItem, "now-say").visible, "always offered")
            compare(stopped.text, "new-stopped")
            mouseClick(stopped)
            compare(shell.asked[shell.asked.length - 1], "need ")
            verify(!again.opened, "the card gives way to the line")
        }

        // While a meal you started goes on: no « Je travaille »; « J'ai fini » and the other meal in the
        // first row; Free time says it begins after the meal.
        function test_no_work_while_you_eat_a_meal_you_started() {
            shell.moment = root.eating()
            const line = made(1400, false)
            const card = cardOf(line)
            compare(named(card.contentItem, "now-line").text, "now-head {\"line\":\"Meal until 10:42\",\"who\":\"now-by-you\"}")
            compare(named(card.contentItem, "now-next").text, "now-next: work until 12:30, then lunch")
            verify(!named(card.contentItem, "now-work").parent.visible, "« Je travaille » not offered")
            verify(!named(card.contentItem, "now-eat").visible, "eating already")
            compare(named(card.contentItem, "now-free").end, "free-after-meal")
            mouseClick(named(card.contentItem, "now-meal-instead"))
            mouseClick(named(card.contentItem, "now-meal-done"))
            compare(mock.said, ["eat meal:1", "done eating"])
        }

        // ⇕ beside « Je mange »: today's meals, the one chosen started now; what went wrong said on the line.
        function test_another_meal_and_what_went_wrong() {
            const line = made(1400, false)
            const card = cardOf(line)
            const other = named(card.contentItem, "now-eat-other")
            verify(other.visible)
            compare(other.Accessible.name, "meal-say-other")
            mouseClick(other)
            const menu = card.mealMenu
            tryVerify(() => menu.opened)
            const names = []
            let dinner = null
            for (let i = 0; i < menu.count; ++i) {
                names.push(menu.itemAt(i).text)
                if (menu.itemAt(i).text === "meal-now-which: Dinner")
                    dinner = menu.itemAt(i)
            }
            compare(names, ["meal-now-which: Breakfast", "meal-now-which: Lunch", "meal-now-which: Dinner"])
            dinner.triggered()
            compare(mock.said, ["eat meal:2"])
            menu.close()
            // A refusal from the backend: said on the line, nothing else.
            mock.problem = "No meal is set."
            mouseClick(named(card.contentItem, "now-eat"))
            compare(mock.status, "No meal is set.")
            mock.problem = ""
        }

        // Health in the plan: the moment's statements in the first row, as the core words them,
        // each pressed says its action and its block; « Je dors » in « Vous pouvez dire » from its own list.
        function test_the_moment_s_statements_come_first() {
            const lunch = root.workHours()
            lunch.need = { key: "meal:1", kind: "meal", name: "Lunch", state: "time", said: false, line: "Lunch: it's time",
                first: [{ action: "eat", text: "I'm eating" }, { action: "later", text: "Later" }, { action: "not-today", text: "Not today" }],
                rest: [{ action: "nap", text: "I'm having a nap" }], sleep: [{ action: "nap", text: "I'm having a nap" }] }
            shell.moment = lunch
            const line = made(1400, false)
            const card = cardOf(line)
            compare(named(card.contentItem, "now-need-eat").text, "I'm eating")
            mouseClick(named(card.contentItem, "now-need-later"))
            mouseClick(named(card.contentItem, "now-need-not-today"))
            mouseClick(named(card.contentItem, "now-rest"))
            compare(mock.said, ["need later meal:1", "need not-today meal:1", "need nap "])
            verify(!named(card.contentItem, "now-rest-other").visible, "one rest only: no ⇕")
            card.close()
            // A night said: only « Je me lève » and « Annuler », nothing besides.
            const night = root.workHours()
            night.need = { key: "sleep", kind: "sleep", name: "Night", state: "going-on", said: true, line: "Night since 01:30",
                first: [{ action: "up", text: "I'm getting up" }, { action: "take-back", text: "Undo" }], rest: [], sleep: [] }
            shell.moment = night
            mock.said = []
            const again = cardOf(line)
            mouseClick(named(again.contentItem, "now-need-up"))
            mouseClick(named(again.contentItem, "now-need-take-back"))
            compare(mock.said, ["need up sleep", "need take-back sleep"])
            verify(!named(again.contentItem, "now-rest").visible)
            again.close()
            // The bar: a meal at its time says so in the door's place, its icon in the accent colour.
            compare(line.nowDoor.timeWords, "Night since 01:30")
            shell.moment = lunch
            compare(line.nowDoor.timeWords, "Lunch: it's time")
            verify(line.nowDoor.needCalls)
            shell.moment = root.workHours()
            verify(!line.nowDoor.needCalls)
            compare(line.nowDoor.timeWords, "Work until 12:30, then lunch")
            mock.said = []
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
            const other = named(card.contentItem, "now-rest-other")
            verify(other.visible, "one rest, and the waking: ⇕ shows")
            mouseClick(other)
            const menu = card.restMenu
            tryVerify(() => menu.opened)
            let wake = null
            for (let i = 0; i < menu.count; ++i)
                if (menu.itemAt(i).objectName === "now-wake-at")
                    wake = menu.itemAt(i)
            verify(wake !== null && wake.visible, "« Réveil à… » in the menu")
            compare(wake.text, "need-wake-menu")
            wake.triggered()
            menu.close()
            tryVerify(() => card.wakePopup.opened)
            const field = named(card.wakePopup.contentItem, "now-wake-field")
            compare(field.text, "09:00", "the waking as planned")
            field.text = "08:15"
            mouseClick(named(card.wakePopup.contentItem, "now-wake-set"))
            compare(mock.said, ["change " + JSON.stringify({ date: "", key: "sleep", action: "wake", to: "08:15" })])
            card.close()
            // No night set: the waking is not offered, and one rest alone has no ⇕.
            evening.need = Object.assign({}, evening.need, { wake: "" })
            shell.moment = Object.assign({}, evening)
            const again = cardOf(line)
            verify(!named(again.contentItem, "now-rest-other").visible)
            again.close()
            mock.said = []
        }

        // « Je dors » is there whenever « Je mange » is, with no moment at all (`need.sleep`, never
        // `rest`): by day the nap first, the night at ⇕; in the evening the night first; nothing
        // while asleep; the night alone without any nap.
        function test_je_dors_is_there_whenever_je_mange_is() {
            const day = root.workHours()
            day.need = { sleep: [{ action: "nap", text: "I'm having a nap", end: "nap, until 14:30" }, { action: "to-bed", text: "I'm going to bed", end: "night, until 7:00" }], wake: "07:00" }
            shell.moment = day
            const line = made(1400, false)
            const card = cardOf(line)
            verify(named(card.contentItem, "now-eat").visible, "« Je mange »")
            const sleep = named(card.contentItem, "now-rest")
            verify(sleep.visible, "« Je dors » beside it")
            compare(sleep.text, "sleep-say", "« Je dors »")
            compare(sleep.end, "nap, until 14:30")
            verify(named(card.contentItem, "now-rest-other").visible, "the night at ⇕")
            mouseClick(sleep)
            compare(mock.said, ["need nap "])
            card.close()
            mock.said = []
            // In the evening: the night first.
            const evening = root.leisure()
            evening.need = { sleep: [{ action: "to-bed", text: "I'm going to bed", end: "night, until 7:00" }, { action: "nap", text: "I'm having a nap", end: "nap, until 22:50" }], wake: "07:00" }
            shell.moment = evening
            const night = cardOf(line)
            compare(named(night.contentItem, "now-rest").end, "night, until 7:00")
            mouseClick(named(night.contentItem, "now-rest"))
            compare(mock.said, ["need to-bed "])
            mock.said = []
            night.close()
            // No nap in the settings, no night's waking: the night alone, no ⇕.
            const alone = root.workHours()
            alone.need = { sleep: [{ action: "to-bed", text: "I'm going to bed" }], wake: "" }
            shell.moment = alone
            const one = cardOf(line)
            verify(named(one.contentItem, "now-rest").visible)
            verify(!named(one.contentItem, "now-rest-other").visible)
            one.close()
            // Asleep: nothing of sleep to say.
            const asleep = root.workHours()
            asleep.need = { key: "nap:0", kind: "nap", name: "Nap", state: "going-on", said: true, line: "", first: [{ action: "up", text: "I'm getting up" }], rest: [], sleep: [] }
            shell.moment = asleep
            const resting = cardOf(line)
            verify(!named(resting.contentItem, "now-rest").visible)
            resting.close()
            mock.said = []
        }

        // The way back, always in the first row: Free time's three, « Je travaille »'s and the day's.
        function test_the_way_back_is_in_the_first_row() {
            const free = root.leisure()
            free.reason = "free-time"
            free.now = Object.assign({}, free.now, { kind: "free", short: "Free time", then: "Free time", by_you: true, back: "free-time", free: false, work: [] })
            shell.moment = free
            shell.pauses = { nothing: false, usual_end: "17:00", moved_end: "", can_keep: true }
            const line = made(1400, false)
            const card = cardOf(line)
            mouseClick(named(card.contentItem, "now-back-free"))
            mouseClick(named(card.contentItem, "now-keep-end"))
            mouseClick(named(card.contentItem, "now-nothing"))
            compare(shell.asked, ["free false"])
            compare(mock.said, ["keep end", "nothing true"])
            verify(!named(card.contentItem, "now-back-usual").visible)
            card.close()
            const late = root.leisure()
            late.now = Object.assign({}, late.now, { back: "usual-hours", by_you: true })
            shell.moment = late
            const back = cardOf(line)
            compare(named(back.contentItem, "now-back-usual").text, "mode-usual-hours")
            mouseClick(named(back.contentItem, "now-back-usual"))
            compare(mock.said[mock.said.length - 1], "back to the plan")
            back.close()
            late.now = Object.assign({}, late.now, { back: "todays-plan" })
            shell.moment = Object.assign({}, late)
            compare(named(cardOf(line).contentItem, "now-back-usual").text, "mode-back-to-plan")
        }

        // The scope said once, at the card's foot; the rule of what comes first behind "?".
        function test_the_scope_is_said_once() {
            const line = made(1400, false)
            const card = cardOf(line)
            compare(named(card.contentItem, "now-scope").text, "now-scope-all")
            verify(!named(card.contentItem, "now-order-help").visible)
            mouseClick(named(card.contentItem, "now-order"))
            verify(named(card.contentItem, "now-order-help").visible)
            compare(named(card.contentItem, "now-order-help").text, "now-order-help")
            card.close()
            const alone = root.workHours()
            alone.now.everywhere = false
            shell.moment = alone
            compare(named(cardOf(line).contentItem, "now-scope").text, "now-scope-here")
        }

        // What reaches you is in the card: the three states, their lengths, Let everything through.
        function test_what_reaches_you_is_in_the_card() {
            const line = made(1400, false)
            const card = cardOf(line)
            verify(named(card.contentItem, "state-usual").highlighted, "as usual now")
            mouseClick(named(card.contentItem, "state-dnd"))
            tryVerify(() => named(card.contentItem, "length-dnd-30") !== null)
            // Laid out in the frame after the one that made it.
            waitForRendering(card.contentItem)
            wait(50)
            mouseClick(named(card.contentItem, "length-dnd-30"))
            mouseClick(named(card.contentItem, "through-quarter"))
            compare(mock.said, ["dnd true 30", "through true 15"])
            card.close()
            // The devices' own words, folded.
            shell.moment = root.eating()
            const on = cardOf(line)
            verify(named(on.contentItem, "reach-devices").visible)
            // The right click's short menu of the three states stays on the door.
            on.close()
            line.nowDoor.openMenu()
            const menu = line.nowDoor.menuLoader.item
            tryVerify(() => menu.opened)
            menu.close()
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
            verify(named(card.contentItem, "now-sounds").visible)
            mouseClick(named(card.contentItem, "now-sounds"))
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
            named(card.contentItem, "now-order").forceActiveFocus()
            keyClick(Qt.Key_Escape)
            tryVerify(() => !card.opened)
            verify(line.nowDoor.activeFocus, "the focus back to the door")
        }
    }
}
