// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Step by step (« Pas à pas »; RoutinePanel.qml; docs/tasks.md, "Step by
// step") on a stand-in for Sioul, at a computer's width and over a phone's
// pages: steps play one after another, the next one said; a step without
// minutes has no timer at all (no draining bar, no time left, no +5 min, no
// pause), Done moves on; a step with minutes has its timer, and +5 min gives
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
