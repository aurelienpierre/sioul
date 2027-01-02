// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A steady plan on Tasks ▸ Now (TasksPage.qml; docs/tasks.md, "A steady
// plan"), on a stand-in for Sioul, on a computer's width and a phone's: one
// calm line says today's order stays as it was first planned, with Plan again
// beside it, one press asking Rust; an adaptive plan says nothing. Fiction
// only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1000
    height: 760

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        signal linksChanged
        signal porchChanged
        property string status: ""

        readonly property var row: ({ uid: "figures", title: "Quarterly figures", status: "needs-action", due: "", estimate: "", steps: "", waits: "", stopped: "", list: "Work", color: null, kind: "", folded: false, fold_line: "", comes_back: "", has_steps: false, read_only: false, pinned: false, pinned_time: "", due_soon: false, done_on: "", set_aside: false, depth: 0 })
        property bool steady: true
        property bool byHand: false
        property int planned: 0
        function planAgain() { mock.planned += 1 }
        readonly property string tasks: JSON.stringify({
            view: { by: "project", done: false, project: "", filter: { kind: "", category: "" } },
            kinds: [],
            categories: [],
            weather: "clear",
            now: { weather: "clear", office_note: "", tied_note: "", weather_note: "", now: null, why: [], picked: "", then: null, others: [], started: [], wip: "", empty: "", loops: [], done_week: [], joy: [], rest: null },
            list: { groups: [{ title: "Studio Lumen", rows: [mock.row] }] },
            board: { columns: [] },
            timeline: { rows: [], days: [] },
            lists: [{ id: "local/work", name: "Work", color: null, pending: false, tasks: true }],
            projects: [],
            no_list: false,
            quiet: false,
            first_step: "",
            first_step_task: "",
            budget: "",
            free: [],
            agendas: { chosen: false, groups: [] },
            agendas_full: { chosen: false, groups: [] },
            steady: mock.steady,
            by_hand: mock.byHand
        })

        function text(key) { return key }
        function textWith(key, name, value) { return key + ": " + value }
        function textArgs(key, args) { return key }
        function textCounted(key, n) { return key }
        function stopped() { return "null" }
        function forgetNewTasks() {}
        function showTasksAnyway(on) {}
        function showTasks(by, done, query, project) {}
        function foldTask(uid, open) {}
        function setTaskStatus(uid, status) { return "" }
        property var started: []
        function focusStart(uid, minutes) { mock.started = mock.started.concat([uid + " " + minutes]) }
        // "Work now", the lists asked again on showing, and the agendas' form (review m6).
        property int worked: 0
        function workNow() { mock.worked += 1 }
        property int refreshed: 0
        function refreshLists() { mock.refreshed += 1 }
        function agendasSetup() { return JSON.stringify({ agendas: [], accounts: [{ id: "dav", name: "you@example.org", google: false, kept: null }, { id: "local", name: "This device", google: false, kept: null }], persons: {} }) }
        property var made: []
        // An agenda made or subscribed to by the forms' thread (`agendaAct`), told a moment later
        // by `thingWritten` with its token, as `agenda_act` answers.
        signal thingWritten(string token, string answer)
        function agendaAct(token, act, json) {
            mock.made = mock.made.concat([JSON.parse(json)])
            Qt.callLater(() => mock.thingWritten(token, JSON.stringify({ kind: "agenda", act: act, place: "dav/errands", problem: "" })))
        }
        function household() { return "{}" }
    }

    QtObject {
        id: shell

        property var moment: ({ quiet: false, sleep: false, reason: "work", line: "" })
        property var cardHost: null
        property var cardRef: null
        property string today: "2099-01-05"
        property bool compact: false
        function openCard(ref) {}
    }

    Component {
        id: pageComponent

        TasksPage {
            width: root.width
            height: root.height
            sioul: mock
            theme: testTheme
            window: shell
        }
    }

    TestCase {
        name: "PlanSteady"
        when: windowShown

        function all(item, test, into) {
            const found = into || []
            if (!item)
                return found
            if (test(item))
                found.push(item)
            for (let i = 0; i < (item.children || []).length; ++i)
                all(item.children[i], test, found)
            return found
        }

        function named(item, name) {
            return all(item, i => i.objectName === name)[0] || null
        }

        function test_a_steady_plan_says_so_and_plans_again() {
            for (const width of [1000, 412]) {
                root.width = width
                shell.compact = width < 600
                mock.steady = true
                mock.planned = 0
                const page = createTemporaryObject(pageComponent, root)
                waitForRendering(page)
                const line = named(page, "planSteady")
                tryVerify(() => line !== null && line.visible, 2000, "said on Now at " + width)
                verify(all(line, i => i.text === "task-plan-steady").length === 1)
                tryVerify(() => line.width > 0 && line.width <= page.width, 2000, "within the page at " + width)
                const again = named(page, "planAgain")
                verify(again.visible)
                mouseClick(again)
                compare(mock.planned, 1, "one press, Rust asked")
            }
        }

        // An order set by hand today is said in any plan, with Plan again to forget it.
        function test_an_order_by_hand_says_so_and_plans_again() {
            root.width = 1000
            mock.steady = false
            mock.byHand = true
            mock.planned = 0
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            const line = named(page, "planSteady")
            tryVerify(() => line.visible)
            verify(all(line, i => i.text === "day-order-by-hand").length === 1)
            mouseClick(named(page, "planAgain"))
            compare(mock.planned, 1)
            mock.byHand = false
        }

        function test_an_adaptive_plan_says_nothing() {
            root.width = 1000
            mock.steady = false
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            verify(!named(page, "planSteady").visible)
        }
    }
}
