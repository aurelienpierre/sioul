// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A dose's card where you are (DoseCard.qml in CardHost.qml, 14 December
// 2026), on a stand-in for Sioul that records what the card asks: one press
// on a dose opens it, the dose pressed alone, named and said as Health's list
// says it (its amount, its time, its medicine in full); "Taken" marks it in
// one press through Health's own writer (`setDoseTaken`), the same button
// then "Undo", the keyboard's focus kept on it; past its half hour the time
// is asked (`askDose`); answers that differ chosen (`doseChoose`); the doubt
// said, never "not taken", its devices said off; today's doses wait for the
// Health job's reading before anything is offered; a day to come read plainly
// (`doseDay`), nothing to press; several doses at one minute, each its own
// button; "Open in Health"; the phone's Recents kept from it while open; the
// card within a phone's 412 px and a computer's 900 px, its ✕ where every
// card has it. Made-up medicines, days far ahead. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "cardcheck.js" as CardCheck

Item {
    id: root

    width: 1000
    height: 800

    readonly property string today: "2096-10-05"

    Theme {
        id: testTheme
    }

    // A dose's row as the Health job publishes it (`health::DoseCardRow`).
    function row(key, more) {
        return Object.assign({ key: key, date: root.today, kind: "dose", name: "Thyrolan", dose: "1 tablet", from: "08:00", to: "", at: "08:00", detail: "", note: "", changed: false, added: false, quiet: false, off: false, past: true, minutes: 0, before: 0, after: 0, taken: "", late: false, doubt: "", doubt_off: [], choose: false, alarm: "", alarm_skipped: false, alarm_open: false, waking: "", rings: false, due: 4000000000, precise: "Thyrolan — levothyroxine 75 µg", schedule: "08:00 · 20:00", ends: "until Monday 26 October", paused: false }, more || {})
    }

    // A day's doses for their card (`health::DoseCards`).
    function day(rows, date, more) {
        return JSON.stringify(Object.assign({ date: date || root.today, title: "Today, Friday 5 October", today: true, past: false, unreadable: "", rows: rows }, more || {}))
    }

    QtObject {
        id: mock

        property var calls: []
        property string status: ""
        property string doseCards: ""
        // What a writer answers: "" when it wrote.
        property string problem: ""
        // Another day's doses, as `doseDay` reads them.
        property string otherDay: "{}"
        signal healthViewChanged()
        // The task's card's choices follow the tasks (CardHost.qml): none here.
        signal tasksChanged()

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function textArgs(key, args) { return key }
        function copyText(words) { return true }
        function isErrand(uid) { return false }
        function refreshHealth() { mock.calls.push({ what: "refreshHealth" }) }
        function doseDay(date) {
            mock.calls.push({ what: "doseDay", date: date })
            return mock.otherDay
        }
        function setDoseTaken(key, taken) {
            mock.calls.push({ what: "setDoseTaken", key: key, taken: taken })
            return mock.problem
        }
        function doseChoose(key, taken) {
            mock.calls.push({ what: "doseChoose", key: key, taken: taken })
            return ""
        }
        function deviceOff(id, off) {
            mock.calls.push({ what: "deviceOff", id: id, off: off })
            return ""
        }
    }

    // The window, as the card sees it.
    QtObject {
        id: shell

        property bool compact: false
        property string today: root.today
        property real now: 0
        property var asked: []
        property var health: []
        function askDose(key) { shell.asked = shell.asked.concat([key]) }
        function openHealthDay(date, key) { shell.health = shell.health.concat([date + " " + key]) }
        function openCard(ref) {}
    }

    Component {
        id: hostComponent

        CardHost {
            sioul: mock
            theme: testTheme
            window: shell
        }
    }

    function find(item, name) {
        if (!item)
            return null
        if (item.objectName === name)
            return item
        const kids = item.children || []
        for (let i = 0; i < kids.length; ++i) {
            const found = root.find(kids[i], name)
            if (found)
                return found
        }
        if (item.contentItem && item.contentItem !== item)
            return root.find(item.contentItem, name)
        return null
    }

    // Every object under `item` that `test` takes, a Loader's item searched too.
    function all(item, test, out) {
        out = out || []
        if (!item)
            return out
        const kids = (item.children || []).concat(item.data || [])
        const seen = []
        for (let i = 0; i < kids.length; ++i) {
            const kid = kids[i]
            if (!kid || seen.indexOf(kid) >= 0)
                continue
            seen.push(kid)
            if (test(kid))
                out.push(kid)
            if (kid.children !== undefined || kid.data !== undefined)
                root.all(kid, test, out)
        }
        return out
    }

    // The shown ones named `name`, really on the screen (their parents shown too).
    function shown(item, name) {
        return root.all(item, k => k.objectName === name && k.visible === true)
    }

    // A dose's reference as the agenda's views give it.
    function ref(keys, date, when) {
        return { kind: "dose", date: date || root.today, srcDate: date || root.today, srcKey: keys[0], keys: keys, when: when || "08:00" }
    }

    function last(what) {
        const found = mock.calls.filter(c => c.what === what)
        return found.length > 0 ? found[found.length - 1] : null
    }

    TestCase {
        id: test

        name: "DoseCard"
        when: windowShown

        function init() {
            mock.calls = []
            mock.status = ""
            mock.problem = ""
            mock.doseCards = ""
            mock.otherDay = "{}"
            shell.compact = false
            shell.asked = []
            shell.health = []
        }

        function makeHost(width, height) {
            const host = createTemporaryObject(hostComponent, root, { width: width || 520, height: height || 760 })
            waitForRendering(host)
            return host
        }

        function open(host, keys, date, when) {
            verify(host.show(root.ref(keys, date, when)))
            wait(20)
            const card = host.doseCard
            verify(card !== null && card.visible, "the dose's card shown")
            return card
        }

        // One press opens its own card: the dose pressed alone, named, its amount, its
        // time, its medicine in full; today's reading asked; Health a link away.
        function test_a_dose_opens_its_own_card() {
            mock.doseCards = root.day([root.row("thyro@1"), root.row("iron@1", { name: "Iron", dose: "", precise: "", ends: "" })])
            const host = makeHost()
            compare(host.cardOf(root.ref(["thyro@1"])), "dose")
            const card = open(host, ["thyro@1"])
            compare(card.title, "Thyrolan")
            compare(card.when, "Today, Friday 5 October · 08:00")
            verify(root.last("refreshHealth") !== null, "today's reading asked of the Health job")
            compare(root.shown(card, "doseSection").length, 1, "the dose pressed alone, not every dose of the day")
            compare(root.find(card, "doseAmount").text, "1 tablet")
            compare(root.find(card, "dosePrecise").text, "Thyrolan — levothyroxine 75 µg")
            compare(root.find(card, "doseSchedule").text, "08:00 · 20:00")
            compare(root.find(card, "doseEnds").text, "until Monday 26 October")
            const take = root.find(card, "doseTake")
            verify(take.visible && take.enabled)
            compare(take.text, "health-taken")
            compare(take.Accessible.name, "health-taken, Thyrolan", "a screen reader hears which medicine")
            verify(!root.find(card, "doseTakenAt").visible)
            verify(!root.find(card, "doseNotTaken").visible)
            verify(root.find(card, "doseOpenHealth").visible)
            compare(card.why, "")
            // Its name for the card it may open next: Back's "‹ Thyrolan".
            tryVerify(() => host.ref !== null && host.ref.title === "Thyrolan", 2000, "named in its reference")
        }

        // Under its amount: the meal it goes with, in Health's words; when it was first reminded,
        // while it is open (« pas encore noté », never « manqué »), gone once taken; how many its
        // stock holds. A dose that says none of them shows none, as before.
        function test_its_meal_its_reminder_and_what_is_left() {
            mock.doseCards = root.day([root.row("thyro@1", { meal: "30 min before breakfast", reminded_at: "08:00", left: "41 tablets" }), root.row("iron@1", { name: "Iron" })])
            const host = makeHost()
            const card = open(host, ["thyro@1"])
            compare([root.find(card, "doseMeal").visible, root.find(card, "doseMeal").text], [true, "30 min before breakfast"])
            compare([root.find(card, "doseRemindedAt").visible, root.find(card, "doseRemindedAt").text], [true, "dose-repeat-first:08:00"])
            compare([root.find(card, "doseLeft").visible, root.find(card, "doseLeft").text], [true, "dose-card-left:41 tablets"])
            // A stock reckoned at nothing: to count again, no amount.
            mock.doseCards = root.day([root.row("thyro@1", { meal: "30 min before breakfast", reminded_at: "08:00", recount: true })])
            tryVerify(() => root.find(card, "doseLeft") !== null && root.find(card, "doseLeft").text === "dose-card-recount")
            verify(root.find(card, "doseLeft").visible)
            verify(root.find(card, "doseAmount").y < root.find(card, "doseMeal").y && root.find(card, "doseMeal").y < root.find(card, "doseTake").parent.y, "under its amount, above its button")
            compare(root.all(card, k => typeof k.clicked === "function" && k.visible === true && String(k.objectName).indexOf("dose") === 0).map(k => k.objectName).join(" "), "doseTake", "no new button")
            // Taken: no reminder said any more; its meal and its stock stay.
            mock.doseCards = root.day([root.row("thyro@1", { meal: "30 min before breakfast", reminded_at: "08:00", left: "40 tablets", taken: "08:20" })])
            tryVerify(() => !root.find(card, "doseRemindedAt").visible, 2000)
            compare([root.find(card, "doseMeal").visible, root.find(card, "doseLeft").text], [true, "dose-card-left:40 tablets"])
            host.visible = false
            // None of them said: the card as it was.
            const plain = open(makeHost(), ["iron@1"])
            mock.doseCards = root.day([root.row("iron@1", { name: "Iron" })])
            compare([root.find(plain, "doseMeal").visible, root.find(plain, "doseRemindedAt").visible, root.find(plain, "doseLeft").visible], [false, false, false])
        }

        // "Taken" in one press, by the keyboard: Health's own writer; a second press
        // before the reading after it writes nothing; then it says Undo, the focus
        // still on it, and takes the mark back the same way.
        function test_taken_in_one_press_then_undone() {
            mock.doseCards = root.day([root.row("thyro@1")])
            const host = makeHost()
            const card = open(host, ["thyro@1"])
            const take = root.find(card, "doseTake")
            take.forceActiveFocus()
            keyClick(Qt.Key_Space)
            const marked = root.last("setDoseTaken")
            verify(marked !== null, "marked")
            compare([marked.key, marked.taken].join(" "), "thyro@1 true")
            compare(card.pending, "thyro@1", "Sioul's answer awaited")
            keyClick(Qt.Key_Space)
            compare(mock.calls.filter(c => c.what === "setDoseTaken").length, 1, "a second press meanwhile writes nothing")
            verify(take.activeFocus, "the keyboard's focus stays on it while it waits")
            mock.doseCards = root.day([root.row("thyro@1", { taken: "08:03" })])
            wait(20)
            compare(card.pending, "")
            verify(root.find(card, "doseTake") === take, "the same button: the sections stay as readings come")
            verify(take.activeFocus, "the keyboard's focus stays on it")
            compare(take.text, "ui-undo")
            compare(take.Accessible.name, "dose-card-undo:Thyrolan")
            const at = root.find(card, "doseTakenAt")
            verify(at.visible)
            compare(at.text, "health-taken-at:08:03")
            keyClick(Qt.Key_Space)
            const back = root.last("setDoseTaken")
            compare([back.key, back.taken].join(" "), "thyro@1 false", "the mark taken back as Health's \"Taken at\" does")
            // No new reading after a press (nothing changed): the button answers again by itself.
            tryVerify(() => card.pending === "", 5000)
            // A writer's refusal: said in the status line, the button answering again at once.
            mock.problem = "dose-not-known"
            take.clicked()
            compare(mock.status, "dose-not-known")
            compare(card.pending, "")
        }

        // Past its half hour, not marked: when it was taken is asked first, as Health does.
        function test_a_late_dose_asks_when() {
            mock.doseCards = root.day([root.row("thyro@1", { late: true })])
            const host = makeHost()
            const card = open(host, ["thyro@1"])
            const take = root.find(card, "doseTake")
            compare(take.text, "health-taken-when")
            take.clicked()
            compare(shell.asked.join(" "), "thyro@1")
            compare(root.last("setDoseTaken"), null, "nothing written before the time is said")
        }

        // Answers that differ on your devices: both said, you choose; "not taken" only then.
        function test_answers_that_differ_are_chosen() {
            mock.doseCards = root.day([root.row("thyro@1", { choose: true, late: true, doubt: "Your phone says taken at 08:05; this computer says not taken." })])
            const host = makeHost()
            const card = open(host, ["thyro@1"])
            verify(root.all(card, k => k.visible === true && k.text === "Your phone says taken at 08:05; this computer says not taken.").length === 1, "both answers said")
            const take = root.find(card, "doseTake")
            compare(take.text, "health-taken", "never asked when: the answers say it")
            const not = root.find(card, "doseNotTaken")
            verify(not.visible)
            not.clicked()
            compare([root.last("doseChoose").key, root.last("doseChoose").taken].join(" "), "thyro@1 false")
            // The next reading came (the answer still differing here): the other answer chosen.
            mock.calls = []
            mock.doseCards = root.day([root.row("thyro@1", { choose: true, late: true, doubt: "Your phone says taken at 08:05; this computer says not taken." })], root.today, { title: "Today, Friday 5 October, read again" })
            wait(20)
            compare(card.pending, "", "answered")
            take.clicked()
            compare([root.last("doseChoose").key, root.last("doseChoose").taken].join(" "), "thyro@1 true")
            compare(root.last("setDoseTaken"), null)
        }

        // Not known whether it was taken on another device: the doubt said, warm, never
        // "not taken"; a device it names said off from the card.
        function test_the_doubt_is_said_never_not_taken() {
            mock.doseCards = root.day([root.row("thyro@1", { doubt: "Your phone may have marked it: it was not heard since 07:00.", doubt_off: [{ id: "phone-1", label: "This device is off" }] })])
            const host = makeHost()
            const card = open(host, ["thyro@1"])
            verify(root.all(card, k => k.visible === true && k.text === "Your phone may have marked it: it was not heard since 07:00.").length === 1)
            verify(root.all(card, k => k.visible === true && typeof k.text === "string" && k.text.indexOf("not-taken") >= 0).length === 0, "never \"not taken\"")
            const off = root.all(card, k => k.visible === true && k.text === "This device is off" && typeof k.clicked === "function")
            compare(off.length, 1)
            mock.calls = []
            off[0].clicked()
            compare([root.last("deviceOff").id, root.last("deviceOff").off].join(" "), "phone-1 true")
            verify(root.last("refreshHealth") !== null, "read again")
        }

        // Today waits for the Health job's reading of today: nothing offered before it (a
        // dose taken would look open), a reading of yesterday none either.
        function test_today_waits_for_its_reading() {
            const host = makeHost()
            const card = open(host, ["thyro@1"])
            compare(card.title, "agenda-dose-at:08:00")
            compare(card.why, "dose-reading")
            compare(root.shown(card, "doseSection").length, 0)
            compare(root.shown(card, "doseTake").length, 0)
            verify(root.find(card, "doseOpenHealth").visible, "Health a link away all the same")
            mock.doseCards = root.day([root.row("thyro@1")], "2096-10-04")
            wait(20)
            compare(card.why, "dose-reading", "yesterday's reading is none of today")
            compare(root.shown(card, "doseTake").length, 0)
            mock.doseCards = root.day([root.row("thyro@1")])
            wait(20)
            compare(card.why, "")
            compare(root.shown(card, "doseTake").length, 1)
            compare(root.last("doseDay"), null, "today never read plainly")
        }

        // A day to come: read plainly from the health file, said, nothing to press.
        function test_a_day_to_come_is_read_plainly() {
            mock.otherDay = root.day([root.row("thyro@2", { date: "2096-10-06", past: false })], "2096-10-06", { title: "Tomorrow, Saturday 6 October", today: false })
            const host = makeHost()
            const card = open(host, ["thyro@2"], "2096-10-06")
            compare(root.last("doseDay").date, "2096-10-06")
            compare(card.title, "Thyrolan")
            compare(card.when, "Tomorrow, Saturday 6 October · 08:00")
            compare(card.why, "dose-day-to-come")
            compare(root.shown(card, "doseSection").length, 1)
            compare(root.shown(card, "doseTake").length, 0, "nothing to mark ahead")
        }

        // Several medicines due at one minute share a mark: the card holds each, its own button.
        function test_several_doses_at_one_minute() {
            mock.doseCards = root.day([root.row("thyro@1"), root.row("iron@1", { name: "Iron", dose: "2 tablets", precise: "", ends: "" }), root.row("zinc@1", { name: "Zinc" })])
            const host = makeHost()
            const card = open(host, ["thyro@1", "iron@1"])
            compare(card.title, "dose-card-doses-at:08:00")
            compare(card.when, "Today, Friday 5 October")
            const sections = root.shown(card, "doseSection")
            compare(sections.map(s => s.title).join(" | "), "Thyrolan | Iron")
            const takes = root.shown(card, "doseTake")
            compare(takes.length, 2)
            takes[1].clicked()
            compare(root.last("setDoseTaken").key, "iron@1")
            takes[1].clicked()
            compare(mock.calls.filter(c => c.what === "setDoseTaken").length, 1, "Iron waits for Sioul's answer")
            takes[0].clicked()
            compare(root.last("setDoseTaken").key, "thyro@1", "the other dose's button answers")
        }

        // "Open in Health": its day there, the dose lit.
        function test_open_in_health() {
            mock.doseCards = root.day([root.row("thyro@1")])
            const host = makeHost()
            const card = open(host, ["thyro@1"])
            const link = root.find(card, "doseOpenHealth")
            compare(link.text, "dose-card-open-health")
            link.forceActiveFocus()
            keyClick(Qt.Key_Return)
            compare(shell.health.join(" | "), root.today + " thyro@1")
        }

        // The health file not read here: said first, warm, as Health's page says it.
        function test_an_unreadable_health_file_is_said() {
            mock.doseCards = root.day([root.row("thyro@1")], root.today, { unreadable: "health-last-known" })
            const host = makeHost()
            const card = open(host, ["thyro@1"])
            const said = root.find(card, "doseUnreadable")
            verify(said.visible)
            compare(said.text, "health-last-known")
            compare(card.title, "Thyrolan", "as last known: named, to check")
            // Nothing read at all, nothing kept: said, the dose by its time, never "no longer there".
            mock.doseCards = root.day([], root.today, { unreadable: "health-unreadable" })
            wait(20)
            compare(said.text, "health-unreadable")
            compare(card.title, "agenda-dose-at:08:00")
            compare(root.shown(card, "doseTake").length, 0)
        }

        // While a dose's card is open, the phone's Recents keep Sioul's picture out; a phone
        // keeps the card shown alone, and none once closed.
        function test_the_phone_s_recents_keep_it_out() {
            mock.doseCards = root.day([root.row("thyro@1")])
            shell.compact = true
            const host = makeHost(412, 800)
            verify(!host.healthShown)
            open(host, ["thyro@1"])
            verify(host.healthShown)
            host.close()
            verify(!host.healthShown)
            verify(host.made.dose !== true, "a phone keeps no card once closed")
        }

        // Within a phone's 412 px and a computer's 900 px: one ✕ at its top right, its body to
        // its bottom, nothing shown past its right edge; long names wrap.
        function test_fits_a_phone_and_a_computer() {
            const long = "Thyrolan prolonged release with a name as long as a box can print"
            mock.doseCards = root.day([root.row("thyro@1", { name: long, precise: long + " — levothyroxine sodium 75 micrograms", taken: "08:03", meal: "30 minutes before a breakfast with a name as long as a person may type one", left: "41 prolonged release tablets in their boxes, one of them started" }), root.row("iron@1", { name: "Iron", late: true, reminded_at: "08:00", doubt: "Your phone may have marked it: it was not heard since 07:00, and your laptop since yesterday evening.", doubt_off: [{ id: "phone-1", label: "This device is off" }] })])
            for (const size of [{ width: 412, compact: true }, { width: 900, compact: false }]) {
                shell.compact = size.compact
                const host = makeHost(size.width, 800)
                const card = open(host, ["thyro@1", "iron@1"])
                compare(CardCheck.problems(card, { body: root.find(card, "cardBody"), windowBack: size.compact }), [], "at " + size.width + " px")
                const past = root.all(card, k => k.visible === true && k.width > 0 && typeof k.mapToItem === "function" && (k.text !== undefined || typeof k.clicked === "function") && k.mapToItem(host, k.width, 0).x > host.width + 0.5)
                compare(past.map(k => k.objectName + ": " + k.text).join(" | "), "", "nothing past the card's edge at " + size.width + " px")
                host.visible = false
            }
        }
    }
}
