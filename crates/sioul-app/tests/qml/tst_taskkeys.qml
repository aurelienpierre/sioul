// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The keys on Tasks' rows (TaskRow.qml, TasksPage.qml), on a stand-in for
// Sioul: in the full list, Shift with Up and Down pick from row to row; Alt
// with the arrows carry a step up or down in its task, make a task a step of
// the one above, or a step a task of its own again; on the board, Alt+Left and
// Alt+Right take a card to the next column a hand can fill. The keyboard
// follows what it carried. Fiction only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1300
    height: 800

    Theme {
        id: testTheme
    }

    QtObject {
        id: shell

        property bool compact: false
        property var moment: ({ quiet: false, sleep: false, reason: "work", line: "" })
        property var cardHost: null
        property var cardRef: null
        property string today: "2099-01-05"
        property var opened: []
        function openCard(ref) {}
        function openThing(item) { shell.opened = shell.opened.concat([item]) }
        function openCardOf(uri) {}
    }

    QtObject {
        id: mock

        property string status: ""
        property var calls: []
        // What the next « a step of » answers.
        property string answer: JSON.stringify({ uid: "x" })
        property var home: []
        property var columns: []
        property string tasks: "{}"
        signal linksChanged
        signal porchChanged

        function row(uid, depth, more) {
            return Object.assign({ uid: uid, key: "/t/" + uid + ".ics", title: uid, status: "needs-action", due: "", estimate: "", steps: "", waits: "", stopped: "", list: "", color: null, kind: "", categories: [], folded: false, fold_line: "", comes_back: "", has_steps: false, read_only: false, pinned: false, pinned_time: "", due_soon: false, done_on: "", set_aside: false, depth: depth }, more || {})
        }
        function tell() {
            mock.tasks = JSON.stringify({
                view: {}, display: {}, criteria: {}, kinds: [], categories: [], assignees: [], not_yours: 0, weather: "clear",
                now: { weather: "clear", office_note: "", tied_note: "", weather_note: "", now: null, why: [], picked: "", then: null, others: [], started: [], wip: "", empty: "", loops: [], done_week: [], joy: [], rest: null },
                list: { groups: [{ id: "home", title: "House", rows: mock.home }, { id: "beds", title: "Garden", rows: [mock.row("seeds", 0), mock.row("hedge", 0)] }] },
                board: { columns: mock.columns, wip: "" }, timeline: { rows: [], days: [] },
                lists: [{ id: "dav/home", name: "House", color: null, pending: false, tasks: true }], projects: [],
                no_list: false, quiet: false, first_step: "", first_step_task: "", budget: "", free: [],
                agendas: { chosen: false, groups: [] }, agendas_full: { chosen: false, groups: [] }, steady: false
            })
        }
        function text(key) { return key }
        function textWith(key, name, value) { return key + " " + value }
        function textArgs(key, args) { return key }
        function textCounted(key, n) { return key + " " + n }
        function setViewDisplay(view, text) {}
        function setTaskCriteria(text) {}
        function searchTasksInView(words) {}
        function stopped() { return "null" }
        function forgetNewTasks() {}
        function showTasksAnyway(on) {}
        function foldTask(uid, open) {}
        function refreshLists() {}
        function agendasSetup() { return "{}" }
        function household() { return "{}" }
        function setTaskStatus(uid, status) {
            mock.calls = mock.calls.concat(["status " + uid + " " + status])
            return ""
        }
        function moveStep(uid, before) {
            mock.calls = mock.calls.concat(["move " + uid + " before " + before])
            return ""
        }
        function makeStepOf(uid, bigger, confirmed) {
            mock.calls = mock.calls.concat(["step " + uid + " of " + bigger + (confirmed ? " confirmed" : "")])
            return mock.answer
        }
    }

    Component {
        id: pageComponent

        TasksPage {
            anchors.fill: parent
            sioul: mock
            theme: testTheme
            window: shell
        }
    }

    function rowOf(item, uid) {
        for (const kid of item.children || []) {
            if (!kid.visible)
                continue
            if (kid.task !== undefined && kid.task.uid === uid)
                return kid
            const found = root.rowOf(kid, uid)
            if (found)
                return found
        }
        return null
    }

    TestCase {
        name: "TaskKeys"
        when: windowShown

        function init() {
            mock.calls = []
            mock.status = ""
            mock.answer = JSON.stringify({ uid: "x" })
            mock.home = [mock.row("roof", 0), mock.row("paint", 0, { has_steps: true }), mock.row("buy", 1), mock.row("sand", 1), mock.row("coat", 1), mock.row("keys", 0)]
            mock.columns = [
                { id: "ready", title: "Ready", cards: [mock.row("roof", 0)] },
                { id: "doing", title: "Doing", cards: [mock.row("paint", 0, { status: "in-process" })] },
                { id: "waiting", title: "Waiting", cards: [mock.row("keys", 0)] },
                { id: "done", title: "Done", cards: [] }
            ]
            mock.tell()
        }

        function open(mode) {
            const page = createTemporaryObject(pageComponent, root)
            page.mode = mode
            waitForRendering(page)
            wait(30)
            return page
        }
        function on(page, uid) {
            const row = root.rowOf(page, uid)
            verify(row !== null, uid)
            row.forceActiveFocus()
            verify(row.activeFocus, uid)
        }
        function focused(page) {
            const item = page.Window.activeFocusItem
            return item && item.task ? item.task.uid : ""
        }

        function test_shift_picks_from_row_to_row() {
            const page = open("list")
            on(page, "coat")
            keyClick(Qt.Key_Down, Qt.ShiftModifier)
            compare(Object.keys(page.picked).sort(), ["coat", "keys"])
            compare(focused(page), "keys")
            keyClick(Qt.Key_Down, Qt.ShiftModifier)
            compare(Object.keys(page.picked).sort(), ["coat", "keys", "seeds"], "into the next group")
            keyClick(Qt.Key_Up, Qt.ShiftModifier)
            keyClick(Qt.Key_Up, Qt.ShiftModifier)
            keyClick(Qt.Key_Up, Qt.ShiftModifier)
            compare(Object.keys(page.picked).sort(), ["coat", "sand"], "back past where it began")
            compare(page.picked["sand"].key, "/t/sand.ics")
            on(page, "hedge")
            keyClick(Qt.Key_Down, Qt.ShiftModifier)
            compare(Object.keys(page.picked).sort(), ["coat", "sand"], "nothing after the last row")
        }

        function test_alt_carries_a_step() {
            const page = open("list")
            on(page, "sand")
            keyClick(Qt.Key_Up, Qt.AltModifier)
            compare(mock.calls, ["move sand before buy"])
            // The list read again: the keyboard stays on what moved.
            mock.home = [mock.home[0], mock.home[1], mock.row("sand", 1), mock.row("buy", 1), mock.row("coat", 1), mock.home[5]]
            mock.tell()
            tryVerify(() => focused(page) === "sand")
            keyClick(Qt.Key_Up, Qt.AltModifier)
            compare(mock.calls.length, 1, "the first step stays first")
            keyClick(Qt.Key_Down, Qt.AltModifier)
            compare(mock.calls[1], "move sand before coat")
            on(page, "buy")
            keyClick(Qt.Key_Down, Qt.AltModifier)
            compare(mock.calls[2], "move buy before ", "the last")
            on(page, "roof")
            keyClick(Qt.Key_Down, Qt.AltModifier)
            compare(mock.calls.length, 3, "the tasks' own order is the sort's")
        }

        function test_alt_makes_a_step_and_a_task_again() {
            const page = open("list")
            on(page, "keys")
            keyClick(Qt.Key_Right, Qt.AltModifier)
            compare(mock.calls, ["step keys of paint"], "of the task above, past its steps")
            on(page, "sand")
            keyClick(Qt.Key_Left, Qt.AltModifier)
            compare(mock.calls[1], "step sand of ")
            on(page, "roof")
            keyClick(Qt.Key_Right, Qt.AltModifier)
            keyClick(Qt.Key_Left, Qt.AltModifier)
            compare(mock.calls.length, 2, "nothing above the first, and it is its own already")
            mock.answer = JSON.stringify({ error: "Refused." })
            on(page, "keys")
            keyClick(Qt.Key_Right, Qt.AltModifier)
            compare(mock.status, "Refused.")
        }

        function test_alt_on_the_board() {
            const page = open("board")
            on(page, "roof")
            keyClick(Qt.Key_Right, Qt.AltModifier)
            compare(mock.calls, ["status roof in-process"])
            on(page, "paint")
            keyClick(Qt.Key_Right, Qt.AltModifier)
            compare(mock.calls[1], "status paint completed", "past what waits")
            keyClick(Qt.Key_Left, Qt.AltModifier)
            compare(mock.calls[2], "status paint needs-action")
            keyClick(Qt.Key_Up, Qt.AltModifier)
            compare(mock.calls.length, 3)
        }
    }
}
