// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The record of sleep's view (SleepNoted.qml), on a stand-in for Sioul: its
// rows asked off the window's thread (`ask("sleep-noted")` with its period);
// an empty period draws nothing and says nothing; a line's words are times
// and lengths only (no score, no count of nights); a line opens its card,
// whose time typed and Delete go to `sleepNotedAct` with the view's words;
// « Montrer à un médecin » shows the one sentence, no period, no card, and
// its Close goes back to the diary. Made-up times. Run by tools/qml-test.sh.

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

        property var asks: []
        property var acts: []
        property string answer: ""
        property string status: ""

        signal answered(string key, string answer)
        signal sharedIn(string stores)

        function text(key) {
            return key
        }
        function ask(kind, json) {
            mock.asks = mock.asks.concat([kind + " " + json])
            // Made off the window's thread: its answer comes by `answered`.
            Qt.callLater(() => mock.answered(kind + " " + json, mock.answer))
            return ""
        }
        function askSaid(kind, json) {
            return mock.ask(kind, json)
        }
        function sleepNotedAct(json) {
            mock.acts = mock.acts.concat([JSON.parse(json)])
        }
    }

    readonly property string full: JSON.stringify({
        period: 14,
        periods: [[14, "sleep-period-14"], [28, "sleep-period-28"], [91, "sleep-period-91"]],
        rows: [
            { day: "2026-12-22", label: "lun. 22 déc.", bars: [{ id: "2026-12-22-night", kind: "night", from: 695, to: -1, words: "23:35", down: "23:35", up: "", title: "Nuit du lun. 22 déc." }, { id: "2026-12-22-nap-0", kind: "nap", from: 140, to: 165, words: "14:20 – 14:45 · 25 min au lit", down: "14:20", up: "14:45", title: "Sieste du lun. 22 déc." }] },
            { day: "2026-12-21", label: "dim. 21 déc.", bars: [{ id: "2026-12-21-night", kind: "night", from: 670, to: 1145, words: "23:10 – 07:05 · 7 h 55 au lit", down: "23:10", up: "07:05", title: "Nuit du dim. 21 déc." }] }
        ],
        lines: ["Coucher : vers 23:35, entre 23:10 et 23:35", "Siestes : 1, 25 min en général"],
        title: "sleep-noted-title",
        note: "sleep-doctor-note"
    })
    readonly property string empty: JSON.stringify({ period: 14, periods: [[14, "sleep-period-14"]], rows: [], lines: [], title: "sleep-noted-title", note: "sleep-doctor-note" })

    SleepNoted {
        id: view

        sioul: mock
        theme: testTheme
    }

    TestCase {
        name: "SleepNoted"
        when: windowShown

        function walk(item, test, found) {
            if (!item)
                return found
            if (test(item))
                found.push(item)
            const children = item.children || []
            for (let i = 0; i < children.length; ++i)
                walk(children[i], test, found)
            if (item.contentItem && item.contentItem !== item && children.indexOf(item.contentItem) < 0)
                walk(item.contentItem, test, found)
            return found
        }
        function named(name) {
            return walk(view.contentItem, i => i.objectName === name, [])[0] || null
        }
        function shownTexts() {
            return walk(view.contentItem, i => i.visible && typeof i.text === "string" && i.text !== "", []).map(i => i.text)
        }

        function cleanup() {
            view.close()
            mock.asks = []
            mock.acts = []
        }

        function test_an_empty_period_draws_nothing_and_says_nothing() {
            mock.answer = root.empty
            view.show()
            tryCompare(view, "opened", true)
            compare(mock.asks, ["sleep-noted " + JSON.stringify({ period: 14 })], "asked off the window's thread, with its period")
            tryCompare(view.asked, "text", root.empty)
            compare(view.shown.rows.length, 0)
            const said = shownTexts().filter(t => t !== "sleep-noted-title" && t !== "sleep-show-doctor" && t !== "ui-close" && t !== "sleep-period-14")
            compare(said, [], "nothing said of an empty period")
        }

        // A watch's nights nobody said: offered under the rows, each noted or left with one press; never shown to a doctor.
        function test_a_watch_s_night_is_offered() {
            const offered = JSON.parse(root.full)
            offered.offers = [{ id: "2026-12-20-night", title: "Nuit du sam. 20 déc.", words: "23:30 – 08:40 · 9 h 10, selon votre montre" }]
            mock.answer = JSON.stringify(offered)
            view.show()
            tryCompare(view, "opened", true)
            tryVerify(() => named("sleepNotedTake-2026-12-20-night") !== null, 2000, "its offer comes")
            verify(named("sleepNotedOffers").visible)
            named("sleepNotedTake-2026-12-20-night").clicked()
            named("sleepNotedLeave-2026-12-20-night").clicked()
            compare(mock.acts.map(a => [a.act, a.id]), [["take", "2026-12-20-night"], ["leave", "2026-12-20-night"]])
            view.doctor = true
            tryVerify(() => named("sleepNotedTake-2026-12-20-night") === null, 2000, "nothing offered to a doctor")
            verify(!named("sleepNotedOffers").visible)
            view.doctor = false
        }

        function test_a_line_says_times_and_lengths_and_opens_its_card() {
            mock.answer = root.full
            view.show()
            tryCompare(view, "opened", true)
            tryVerify(() => named("sleepNotedLine-2026-12-21-night") !== null, 2000, "its rows come")
            const line = named("sleepNotedLine-2026-12-21-night")
            verify(line.visible)
            compare(line.text, "23:10 – 07:05 · 7 h 55 au lit")
            // No number but times and lengths: no score, no count of nights, no percentage.
            for (const t of shownTexts())
                verify(!/%|\/10|score|nuits notées|nights noted/i.test(t), t)
            line.clicked()
            tryCompare(view, "editing", view.shown.rows[1].bars[0])
            const up = walk(view.lineCard.contentItem, i => i.objectName === "sleepNotedUp", [])[0]
            verify(up !== undefined)
            compare(up.text, "07:05")
            up.text = "07:30"
            up.editingFinished()
            compare(mock.acts.length, 1)
            compare([mock.acts[0].act, mock.acts[0].id, mock.acts[0].field, mock.acts[0].value, mock.acts[0].view], ["change", "2026-12-21-night", "up", "07:30", JSON.stringify({ period: 14 })])
            const remove = walk(view.lineCard.contentItem, i => i.objectName === "sleepNotedDelete", [])[0]
            remove.clicked()
            compare([mock.acts[1].act, mock.acts[1].id], ["delete", "2026-12-21-night"])
            tryCompare(view, "editing", null)
        }

        function test_the_period_is_a_filter_asked_again() {
            mock.answer = root.full
            view.show()
            tryCompare(view, "opened", true)
            tryVerify(() => view.shown.rows.length === 2)
            mock.asks = []
            view.period = 28
            compare(mock.asks, ["sleep-noted " + JSON.stringify({ period: 28 })])
            view.period = 14
        }

        // A night said, changed or deleted on another device: the rows asked again while open;
        // closed, nothing is asked.
        function test_what_another_device_said_is_asked_again() {
            mock.answer = root.full
            view.show()
            tryCompare(view, "opened", true)
            mock.asks = []
            mock.sharedIn("data/sleep/\nstate/today.toml")
            compare(mock.asks, ["sleep-noted " + JSON.stringify({ period: 14 })])
            mock.sharedIn("data/health-days.toml")
            compare(mock.asks.length, 2, "the days' file it is filled from too")
            mock.sharedIn("data/time/")
            compare(mock.asks.length, 2, "another store: nothing")
            view.close()
            tryCompare(view, "opened", false)
            mock.sharedIn("data/sleep/")
            compare(mock.asks.length, 2, "closed: nothing asked")
        }

        function test_shown_to_a_doctor_read_only_with_its_sentence() {
            mock.answer = root.full
            view.show(true)
            tryCompare(view, "opened", true)
            tryVerify(() => named("sleepNotedLine-2026-12-21-night") !== null, 2000)
            verify(named("sleepNotedNote").visible, "its one sentence")
            compare(named("sleepNotedNote").text, "sleep-doctor-note")
            verify(!named("sleepNotedPeriod").visible && !named("sleepNotedDoctor").visible, "no period, nothing else to press")
            const line = named("sleepNotedLine-2026-12-21-night")
            verify(!line.enabled, "no card from a doctor's view")
            named("sleepNotedDoctorClose").clicked()
            verify(!view.doctor && view.opened, "back to the diary")
        }
    }
}
