// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The timer with tasks in the background (FocusPanel.qml; docs/tasks.md, "In
// the background"): « En fond » beside Pause and Stop opens its menu, made
// only then; a choice puts the task in hand in the background and closes it;
// one line per task in the background, a touch takes it back in hand; with
// nothing in hand, the lines alone; a task a Start just ended offered to stay
// in the background; what to do meanwhile shown only when asked. On stand-ins
// for Sioul. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml" as App

Item {
    id: root

    width: 412
    height: 900

    QtObject {
        id: mock

        property var calls: []

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function textArgs(key, args) { return key }
        function movementMinutes() { return 0 }
        function focusPause() { mock.calls.push("pause") }
        function focusExtend(minutes) { mock.calls.push("extend:" + minutes) }
        function focusStop(done, note, did) { mock.calls.push("stop:" + done + ":" + note + ":" + did); return "" }
        function setStopped(text) { return "" }
        function focusBackground(uid, minutes, at, line) { mock.calls.push("background:" + uid + ":" + minutes + ":" + at + ":" + line); return "" }
        function focusBack(uid) { mock.calls.push("back:" + uid); return "" }
        function focusMeanwhile(minutes) { mock.calls.push("meanwhile:" + minutes); return JSON.stringify([{ uid: "bin", title: "Empty the bin", line: "Empty the bin, 3 min" }]) }
    }
    App.Theme {
        id: theme
    }

    readonly property real now: Date.now() / 1000
    readonly property var line: ({ task: "sioul", title: "Sioul", line: "In the background: Sioul, back in 11 min", asks: false, back_at: root.now + 11 * 60 })

    App.FocusPanel {
        id: panel

        width: parent.width
        sioul: mock
        theme: theme
        inside: true
    }

    TestCase {
        name: "FocusPanel"
        when: windowShown

        function init() {
            mock.calls = []
            panel.choosing = false
            panel.meanwhile = null
            panel.session = null
        }

        function named(item, name) {
            let found = []
            for (let i = 0; i < item.children.length; i++) {
                const child = item.children[i]
                if (child.objectName === name && child.visible)
                    found.push(child)
                found = found.concat(named(child, name))
            }
            return found
        }

        function test_in_the_background_from_its_menu() {
            panel.session = { task: "shoes", title: "Shine the shoes", start: root.now - 60, planned: 15, paused_at: null, paused: 0, stopped: "", background: [] }
            compare(named(panel, "backIn15").length, 0, "its menu made only when asked")
            waitForRendering(panel)
            const button = named(panel, "backgroundButton")[0]
            verify(button, "« En fond » beside Pause and Stop")
            mouseClick(button)
            waitForRendering(panel)
            const fifteen = named(panel, "backIn15")[0]
            verify(fifteen, "its menu")
            mouseClick(fifteen)
            compare(mock.calls, ["background::15::"])
            verify(!panel.choosing, "closed once chosen")
            waitForRendering(panel)
            mouseClick(named(panel, "backgroundButton")[0])
            waitForRendering(panel)
            mouseClick(named(panel, "backWhenever")[0])
            compare(mock.calls[1], "background::0::", "when I want: no time")
        }

        // 16z: stopping offers what was done in this round and the line to start from next
        // time, each optional and kept apart; both reach the Stop.
        function test_stopping_says_what_was_done_apart_from_where_you_stopped() {
            panel.session = { task: "shoes", title: "Shine the shoes", start: root.now - 60, planned: 15, paused_at: null, paused: 0, stopped: "", background: [] }
            waitForRendering(panel)
            panel.stopping = true
            waitForRendering(panel)
            const did = named(panel, "focusRoundDid")[0]
            verify(did, "what was done, offered at the Stop")
            compare(did.placeholderText, "task-round-did")
            did.text = "the left shoe"
            // Enter in it goes on to the next line, and stops nothing (review 6, R6-6).
            did.accepted()
            compare(mock.calls, [], "Enter in what was done stops nothing")
            verify(named(panel, "focusBreadcrumb")[0].activeFocus || !panel.Window.active, "the line to start from next")
            panel.stop(true)
            compare(mock.calls, ["stop:true::the left shoe"])
            compare(did.text, "", "cleared once said")
            panel.stopping = false
        }

        function test_one_line_per_task_in_the_background_a_touch_takes_it_back() {
            panel.session = { task: "shoes", title: "Shine the shoes", start: root.now - 60, planned: 15, paused_at: null, paused: 0, stopped: "", background: [root.line] }
            waitForRendering(panel)
            const lines = named(panel, "backgroundLine")
            compare(lines.length, 1)
            compare(lines[0].contentItem.text, "In the background: Sioul, back in 11 min")
            mouseClick(lines[0])
            compare(mock.calls, ["back:sioul"])
        }

        function test_nothing_in_hand_the_lines_alone() {
            panel.session = { task: "", title: "", start: 0, planned: 0, paused_at: null, paused: 0, stopped: "", background: [root.line] }
            verify(panel.visible)
            verify(!panel.inHand)
            compare(named(panel, "backgroundButton").length, 0, "no « En fond » without a task in hand")
            compare(named(panel, "backgroundLine").length, 1)
            // What to do meanwhile: only when asked, for the minutes left until the return.
            compare(named(panel, "meanwhileTask").length, 0)
            waitForRendering(panel)
            mouseClick(named(panel, "meanwhile")[0])
            verify(mock.calls[0] === "meanwhile:10" || mock.calls[0] === "meanwhile:11", mock.calls[0])
            compare(named(panel, "meanwhileTask").length, 1)
            compare(named(panel, "meanwhileTask")[0].text, "Empty the bin, 3 min")
        }

        // Its cost at a phone's width (412): the timer in hand with no task in the background is
        // as before but one button (and two empty loaders); the lines' block is made only while a
        // task is in the background; the menu only when asked, then taken away. Said in the run's
        // log for the report (15 December 2026, before this branch: 255 px and 70 objects).
        function count(item) {
            let n = 1
            for (let i = 0; i < item.children.length; i++)
                n += count(item.children[i])
            return n
        }

        function test_its_cost_at_a_phone_s_width() {
            panel.session = { task: "shoes", title: "Shine the shoes", start: root.now - 60, planned: 15, paused_at: null, paused: 0, stopped: "", background: [] }
            waitForRendering(panel)
            const alone = panel.implicitHeight
            const objects = count(panel)
            panel.session = { task: "shoes", title: "Shine the shoes", start: root.now - 60, planned: 15, paused_at: null, paused: 0, stopped: "", background: [root.line] }
            waitForRendering(panel)
            const withLine = panel.implicitHeight
            const objectsWithLine = count(panel)
            mouseClick(named(panel, "backgroundButton")[0])
            waitForRendering(panel)
            const choosing = panel.implicitHeight
            const objectsChoosing = count(panel)
            console.warn("sioul-objects: the timer at 412 points, in hand " + alone + " px and " + objects + " objects; one task in the background " + withLine + " px and " + objectsWithLine + " objects; its menu open " + choosing + " px and " + objectsChoosing + " objects")
            verify(withLine - alone < 120, "one line, and what to do meanwhile: " + (withLine - alone))
            verify(objectsWithLine - objects <= 20, "the lines' block, made only while a task is in the background: " + (objectsWithLine - objects))
            panel.choosing = false
            waitForRendering(panel)
            compare(count(panel), objectsWithLine, "the menu taken away once closed")
        }

        function test_a_task_a_start_ended_is_offered_to_stay_in_the_background() {
            panel.session = { task: "sioul", title: "Sioul", start: root.now - 30, planned: 0, paused_at: null, paused: 0, stopped: "", background: [], ended: { task: "shoes", line: "Shine the shoes stopped, 12 min kept." } }
            waitForRendering(panel)
            const keep = named(panel, "keepInBackground")[0]
            verify(keep)
            mouseClick(keep)
            compare(mock.calls, ["background:shoes:0::"])
        }
    }
}
