// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What did not reach its server (RefusedLog.qml, RefusedCard.qml, 10
// December 2026) on a stand-in for Sioul, at a computer's and a phone's
// width: the log lists its lines, an empty one says so; a line opens its
// card, which says what happened, the cause and the ways out that apply,
// each with its sentence; a way taken asks the backend and closes the
// card; Move sends the place chosen; a refusal is said in the card, which
// stays open; nothing passes the edge. Made-up items. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1344
    height: 900

    Theme {
        id: testTheme
    }

    readonly property var task: ({
        key: "calendars/cloud/plan/a.ics",
        title: "Laundry",
        what: "Task",
        place: "Plan · cloud.example.org",
        tried: "Sioul tried to send it as a new item.",
        cause: "server-error-new",
        cause_line: "The server answered with an error of its own.",
        small: "PUT https://cloud.example.org/cal/plan/a.ics: 500",
        when: "First refused yesterday at 09:12, last tried at 16:57: 37 tries.",
        wait: "Refused the same way 37 times: Sioul now tries it again less often, next at 04:57.",
        held: false,
        held_line: "",
        ways: [
            { way: "retry", label: "Try again now", about: "It is sent again at once." },
            { way: "as-new", label: "Send it as a new item", about: "It goes under a fresh address and a fresh identity." },
            { way: "move", label: "Move it", about: "It goes into the list chosen here." },
            { way: "keep-here", label: "Keep it on this device only", about: "Sioul stops sending it." },
            { way: "open", label: "Open it", about: "Its card." },
            { way: "remove-here", label: "Remove it here", about: "This device only." }
        ],
        into: [{ id: "cloud/home", label: "Home · cloud.example.org" }, { id: "local/here", label: "Here · this computer" }],
        open: { kind: "task", uri: "sioul:task/u-1", key: "", title: "Laundry" }
    })

    readonly property var contact: ({
        key: "contacts/cloud/book/b.vcf",
        title: "Ada",
        what: "Contact",
        place: "Contacts · cloud.example.org",
        tried: "Sioul tried to send a change made on this device.",
        cause: "other-version",
        cause_line: "Its server holds another version of it.",
        small: "PUT https://cloud.example.org/card/book/b.vcf: 409",
        when: "First refused at 10:00, last tried at 10:00: one try.",
        wait: "",
        held: true,
        held_line: "Kept on this device only.",
        ways: [
            { way: "retry", label: "Try again now", about: "It is sent again at once." },
            { way: "take-theirs", label: "Take the server's version", about: "Set aside, never lost." },
            { way: "keep-mine", label: "Keep mine and send it again", about: "Over the server's." }
        ],
        into: [],
        open: null
    })

    QtObject {
        id: mock

        property var calls: []
        property var lines: [root.task, root.contact]
        // What `refusedAct` answers ("" done).
        property string answer: ""

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function refusedLog(filter) {
            mock.calls = mock.calls.concat([["log", filter]])
            return JSON.stringify(filter === "cloud/plan" ? [root.task] : mock.lines)
        }
        function refusedEntry(key) { return JSON.stringify(mock.lines.find(l => l.key === key) || {}) }
        function refusedAct(key, way, arg) { mock.calls = mock.calls.concat([["act", key, way, arg]]); return mock.answer }
    }

    Component {
        id: logComponent

        RefusedLog {
            sioul: mock
            theme: testTheme
        }
    }

    Component {
        id: cardComponent

        RefusedCard {
            sioul: mock
            theme: testTheme
        }
    }

    function all(item, test, out) {
        out = out || []
        for (let i = 0; i < item.children.length; i++) {
            const child = item.children[i]
            if (test(child))
                out.push(child)
            root.all(child, test, out)
        }
        return out
    }

    function named(item, name) {
        return root.all(item, c => c.objectName === name)
    }

    TestCase {
        id: test

        name: "Refused"
        when: windowShown

        function init() {
            mock.calls = []
            mock.answer = ""
            mock.lines = [root.task, root.contact]
        }

        function shown(dialog, name) {
            return root.named(dialog.contentItem, name).filter(c => c.visible)
        }

        // Nothing drawn past the dialog's edge, nor the dialog past the window's.
        function fits(dialog) {
            verify(dialog.width <= root.width, "within the window")
            const wide = root.all(dialog.contentItem, c => c.visible && c.width > 0 && c.mapToItem(dialog.contentItem, 0, 0).x + c.width > dialog.contentItem.width + 1)
            compare(wide.length, 0, "nothing past the edge")
        }

        function openLog(filter, width) {
            root.width = width
            const log = test.createTemporaryObject(logComponent, root)
            log.parent = root
            log.show(filter)
            tryCompare(log, "opened", true)
            test.waitForRendering(log.contentItem)
            return log
        }

        function openCard(key, width) {
            root.width = width
            const card = test.createTemporaryObject(cardComponent, root)
            card.parent = root
            card.show(key)
            tryCompare(card, "opened", true)
            test.waitForRendering(card.contentItem)
            return card
        }

        function ways(card) {
            return root.all(card.contentItem, c => c.visible && (c.objectName || "").startsWith("refusedWay:")).map(c => c.objectName.slice("refusedWay:".length))
        }

        function test_the_log_lists_its_lines_data() {
            return [{ tag: "computer", width: 1344 }, { tag: "phone", width: 412 }]
        }

        // Every line, the last tried first as given; a list's own alone; empty, said.
        function test_the_log_lists_its_lines(data) {
            const log = openLog("", data.width)
            compare(JSON.stringify(mock.calls[0]), JSON.stringify(["log", ""]))
            compare(shown(log, "refusedLine").length, 2)
            compare(shown(log, "refusedEmpty").length, 0)
            fits(log)
            log.close()
            const one = openLog("cloud/plan", data.width)
            compare(shown(one, "refusedLine").length, 1)
            one.close()
            mock.lines = []
            const none = openLog("", data.width)
            compare(shown(none, "refusedLine").length, 0)
            compare(shown(none, "refusedEmpty").length, 1)
        }

        // A line opens its card.
        function test_a_line_opens_its_card() {
            const log = openLog("", 1344)
            mouseClick(shown(log, "refusedLine")[0])
            tryCompare(log.card, "opened", true)
            compare(log.card.entry.key, "calendars/cloud/plan/a.ics")
            compare(log.card.title, "refused-card-title:Laundry")
        }

        function test_the_card_shows_the_ways_out_that_apply_data() {
            return [{ tag: "computer", width: 1344 }, { tag: "phone", width: 412 }]
        }

        // What happened, the cause, the small print, the wait, and the ways out that apply, each with its sentence.
        function test_the_card_shows_the_ways_out_that_apply(data) {
            const card = openCard("calendars/cloud/plan/a.ics", data.width)
            compare(shown(card, "refusedWhere")[0].text, "Task  ·  Plan · cloud.example.org")
            compare(shown(card, "refusedCause")[0].text, "The server answered with an error of its own.")
            compare(shown(card, "refusedSmall")[0].text, "PUT https://cloud.example.org/cal/plan/a.ics: 500")
            compare(shown(card, "refusedWait")[0].text, root.task.wait)
            compare(shown(card, "refusedHeld").length, 0)
            compare(JSON.stringify(ways(card)), JSON.stringify(["retry", "as-new", "move", "keep-here", "open", "remove-here"]))
            compare(shown(card, "refusedAbout:as-new")[0].text, "It goes under a fresh address and a fresh identity.")
            compare(shown(card, "refusedInto").length, 1)
            fits(card)
            card.close()
            // A change refused for another version: the server's, or mine; no move, nothing to open.
            const other = openCard("contacts/cloud/book/b.vcf", data.width)
            compare(JSON.stringify(ways(other)), JSON.stringify(["retry", "take-theirs", "keep-mine"]))
            compare(shown(other, "refusedHeld")[0].text, "Kept on this device only.")
            compare(shown(other, "refusedInto").length, 0)
            fits(other)
        }

        // A way taken asks the backend and closes the card; Move sends the place chosen.
        function test_a_way_taken_is_asked_and_the_card_closes() {
            const card = openCard("calendars/cloud/plan/a.ics", 1344)
            let acted = 0
            card.acted.connect(() => acted++)
            shown(card, "refusedInto")[0].currentIndex = 1
            mouseClick(shown(card, "refusedWay:move")[0])
            compare(JSON.stringify(mock.calls[0]), JSON.stringify(["act", "calendars/cloud/plan/a.ics", "move", "local/here"]))
            tryCompare(card, "visible", false)
            compare(acted, 1)
            const again = openCard("calendars/cloud/plan/a.ics", 1344)
            mouseClick(shown(again, "refusedWay:keep-here")[0])
            compare(JSON.stringify(mock.calls[1]), JSON.stringify(["act", "calendars/cloud/plan/a.ics", "keep-here", ""]))
        }

        // A refusal: said in the card, which stays open.
        function test_a_refusal_is_said_in_the_card() {
            mock.answer = "A sync of this account is under way: try again in a moment."
            const card = openCard("calendars/cloud/plan/a.ics", 1344)
            mouseClick(shown(card, "refusedWay:retry")[0])
            compare(shown(card, "refusedProblem")[0].text, "A sync of this account is under way: try again in a moment.")
            verify(card.opened, "stays open")
            card.close()
        }
    }
}
