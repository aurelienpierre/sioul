// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Step by step (« Pas à pas »; RoutinePanel.qml; docs/tasks.md, "Step by
// step") on a stand-in for Sioul, at a computer's width and over a phone's
// pages: steps play one after another, the next one said; a step without
// minutes has no timer at all (no draining bar, no time left, no +5 min, no
// pause), Done moves on; a step that is a task is timed when its button is
// pressed, and no further than that step; a step with minutes has its timer, and +5 min gives
// a step without minutes a timer of its own; nothing moves on by itself
// without a timer. Fiction only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 900
    height: 600

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        // The timer, as Sioul says it (`focus_said`); what was asked of it.
        property string focusSession: ""
        property var asked: []
        function focusStart(uid, minutes) {
            mock.asked.push("start " + uid + " " + minutes)
            mock.focusSession = JSON.stringify({ task: uid, start: Math.floor(Date.now() / 1000) - 12 * 60 - 5, planned: 0, paused_at: null, paused: 0 })
            return ""
        }
        function focusPause() {
            mock.asked.push("pause")
            const read = JSON.parse(mock.focusSession)
            read.paused_at = read.paused_at ? null : Math.floor(Date.now() / 1000)
            mock.focusSession = JSON.stringify(read)
        }
        function focusStop(done, note, did) {
            mock.asked.push("stop " + done)
            mock.focusSession = ""
            return ""
        }
    }

    Component {
        id: panelComponent

        RoutinePanel {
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
        return root.all(item, c => c.objectName === name && c.visible)
    }

    // A task's open steps, as its card gives them (TaskPanel.qml's `stepByStep`): no minutes.
    readonly property var task: ({ id: "task:passport", title: "Renew the passport", auto: true, step: [{ title: "Find the photo", minutes: 0, open: "sioul:task/photo" }, { title: "Fill in the form", minutes: 0, open: "sioul:task/form" }] })

    TestCase {
        name: "StepByStep"
        when: windowShown

        function test_steps_without_minutes_have_no_timer_data() {
            return [{ tag: "computer", inside: false }, { tag: "phone", inside: true }]
        }

        function test_steps_without_minutes_have_no_timer(data) {
            const panel = createTemporaryObject(panelComponent, root, { inside: data.inside })
            panel.play(root.task)
            waitForRendering(panel)
            verify(!panel.timed, "no minutes: no timer")
            compare(root.named(panel, "routineDrain").length, 0, "no draining bar")
            compare(root.named(panel, "routineLeft").length, 0, "no time left said")
            compare(root.named(panel, "routineMore").length, 0)
            compare(root.named(panel, "routinePause").length, 0)
            verify(root.all(panel, c => c.visible && c.text === "routine-next:Fill in the form").length === 1, "the next one said")
            // Nothing moves on by itself without a timer, even in a sequence that moves on by itself.
            panel.now = Date.now() + 3600 * 1000
            wait(1100)
            compare(panel.index, 0)
            verify(!panel.over)
            mouseClick(root.named(panel, "routineDone")[0])
            compare(panel.index, 1, "Done moves on")
            verify(root.all(panel, c => c.visible && c.text === "routine-last").length === 1)
            mouseClick(root.named(panel, "routineDone")[0])
            verify(panel.finished)
        }

        // « Chronométrer cette étape »: its time, counting up, from a press and never by itself;
        // Done, Skip, Stop or the window closed end it, its minutes kept, nothing marked done.
        function test_a_step_is_timed_when_asked_data() {
            return [{ tag: "done", by: "routineDone" }, { tag: "skip", by: "routineSkip" }, { tag: "stop", by: "routineStop" }, { tag: "its own button", by: "routineTime" }]
        }

        function test_a_step_is_timed_when_asked(data) {
            mock.asked = []
            mock.focusSession = ""
            const panel = createTemporaryObject(panelComponent, root)
            panel.play(root.task)
            waitForRendering(panel)
            const button = root.named(panel, "routineTime")[0]
            compare(button.text, "task-time-step")
            compare(mock.asked, [], "never by itself")
            mouseClick(button)
            compare(mock.asked, ["start photo 0"])
            compare(button.text, "task-timer-running:12 min")
            compare(button.Accessible.name, "task-timer-running-stop:12 min")
            verify(panel.times(mock.focusSession), "shown here, no other panel then")
            compare(root.named(panel, "routineDrain").length + root.named(panel, "routineLeft").length, 0, "no countdown")
            mouseClick(root.named(panel, data.by)[0])
            compare(mock.asked, ["start photo 0", "stop false"])
            if (data.by === "routineDone" || data.by === "routineSkip") {
                compare(panel.index, 1)
                compare(button.text, "task-time-step", "the next one is not timed")
            }
        }

        // Another task's timer is left alone, and a step that is no task offers none.
        function test_another_timer_is_left_alone() {
            mock.asked = []
            mock.focusSession = JSON.stringify({ task: "letter", start: 1, planned: 25, paused_at: null, paused: 0 })
            const panel = createTemporaryObject(panelComponent, root)
            panel.play({ id: "x", title: "Mixed", auto: false, step: [{ title: "Shoes", minutes: 0 }, { title: "Photo", minutes: 0, open: "sioul:task/photo" }] })
            waitForRendering(panel)
            compare(root.named(panel, "routineTime").length, 0)
            mouseClick(root.named(panel, "routineDone")[0])
            compare(root.named(panel, "routineTime")[0].text, "task-time-step")
            verify(!panel.times(mock.focusSession))
            mouseClick(root.named(panel, "routineDone")[0])
            compare(mock.asked, [])
            mock.focusSession = ""
        }

        // A step with minutes that is a task: Pause holds its countdown and its timer together,
        // Resume takes both up again; a timer paused elsewhere already is left so.
        function test_pause_holds_the_step_s_timer() {
            mock.asked = []
            mock.focusSession = ""
            const panel = createTemporaryObject(panelComponent, root)
            panel.play({ id: "x", title: "Laundry", auto: false, step: [{ title: "Fold", minutes: 10, open: "sioul:task/fold" }] })
            waitForRendering(panel)
            mouseClick(root.named(panel, "routinePause")[0])
            mouseClick(root.named(panel, "routinePause")[0])
            compare(mock.asked, [], "not timed: nothing to hold")
            mouseClick(root.named(panel, "routineTime")[0])
            mouseClick(root.named(panel, "routinePause")[0])
            verify(panel.paused && panel.timer.paused_at > 0)
            mouseClick(root.named(panel, "routinePause")[0])
            verify(!panel.paused && !panel.timer.paused_at)
            compare(mock.asked, ["start fold 0", "pause", "pause"])
            mock.focusPause()
            mouseClick(root.named(panel, "routinePause")[0])
            verify(panel.paused && panel.timer.paused_at > 0, "held already")
            compare(mock.asked.length, 4)
            mock.focusSession = ""
        }

        // A step with minutes keeps its timer.
        function test_a_step_with_minutes_keeps_its_timer() {
            const panel = createTemporaryObject(panelComponent, root)
            panel.play({ id: "out", title: "Going out", auto: false, step: [{ title: "Shoes", minutes: 2 }, { title: "Keys", minutes: 0 }] })
            waitForRendering(panel)
            verify(panel.timed)
            compare(root.named(panel, "routineDrain").length, 1)
            compare(root.named(panel, "routineLeft")[0].text, "routine-left:2")
            compare(root.named(panel, "routinePause").length, 1)
            mouseClick(root.named(panel, "routineDone")[0])
            verify(!panel.timed, "the next one, without minutes: none")
        }
    }
}
