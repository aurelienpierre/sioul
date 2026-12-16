// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Tasks page's kept filters (TasksPage.qml): a kept category that no open
// task offers is shown in its box, never "any" while it filters, a kept person
// too; a filter
// that hides every task says so and clears in one press, on a computer and
// with the filters folded on a phone; the person filter says whom, each other
// person with a bare count, and no line of its own. Fiction only.
// Run by tools/qml-test.sh.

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

        // What the page's file keeps (`WorkState::filter`): a category on no open task.
        property string kept_kind: ""
        property string kept_category: "garden"
        property string kept_assignee: ""
        property var filtered: []
        function filterTasks(kind, category) {
            mock.filtered = mock.filtered.concat([[kind, category]])
            mock.kept_kind = kind
            mock.kept_category = category
        }
        property var assignees_asked: []
        function filterTasksByAssignee(who) {
            mock.assignees_asked = mock.assignees_asked.concat([who])
            mock.kept_assignee = who
        }
        // How many open tasks name Alex (`work::AssigneeChoice::count`).
        property int alex_count: 20
        signal linksChanged
        signal porchChanged
        property string status: ""

        readonly property var row: ({ uid: "figures", title: "Quarterly figures", status: "needs-action", due: "", estimate: "", steps: "", waits: "", stopped: "", list: "Work", color: null, kind: "", folded: false, fold_line: "", comes_back: "", has_steps: false, read_only: false, pinned: false, pinned_time: "", due_soon: false, done_on: "", set_aside: false, depth: 0 })
        readonly property string tasks: JSON.stringify({
            view: { by: "project", done: false, project: "", filter: { kind: mock.kept_kind, category: mock.kept_category, assignee: mock.kept_assignee } },
            kinds: [],
            categories: ["Home"],
            assignees: [{ id: "alex@example.org", name: "Alex", count: mock.alex_count }],
            not_yours: mock.alex_count,
            weather: "clear",
            now: { weather: "clear", office_note: "", tied_note: "", weather_note: "", now: null, why: [], picked: "", then: null, others: [], started: [], wip: "", empty: "", loops: [], done_week: [], joy: [], rest: null },
            list: { groups: mock.kept_category === "" && mock.kept_assignee === "" ? [{ title: "Studio Lumen", rows: [mock.row] }] : [] },
            board: { columns: [] },
            timeline: { rows: [], days: [] },
            lists: [{ id: "local/work", name: "Work", color: null, pending: false, tasks: true }],
            projects: [],
            no_list: false,
            quiet: true,
            first_step: "",
            first_step_task: "",
            budget: "",
            free: [],
            agendas: { chosen: false, groups: [] },
            agendas_full: { chosen: false, groups: [] }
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
        function newAgenda(text) {
            mock.made = mock.made.concat([JSON.parse(text)])
            return JSON.stringify({ place: "dav/errands", problem: "" })
        }
        function household() { return "{}" }
    }

    QtObject {
        id: shell

        property var moment: ({ quiet: true, sleep: true, reason: "sleep", line: "Sleep: nothing disturbs until 07:00." })
        property var cardHost: null
        property var cardRef: null
        property string today: "2099-01-05"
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
        name: "TasksKeptFilter"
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

        function named(page, name) {
            return all(page, i => i.objectName === name)[0] || null
        }

        function init() {
            mock.kept_kind = ""
            mock.kept_category = "garden"
            mock.kept_assignee = ""
            mock.filtered = []
            mock.assignees_asked = []
            mock.alex_count = 20
        }

        // A kept category no open task offers (it was taken off every task): its box shows it,
        // never "any" while it still filters, and stays shown even with no other choice.
        function test_a_kept_filter_on_a_category_gone_shows_every_task() {
            const page = createTemporaryObject(pageComponent, root)
            verify(page !== null)
            const box = named(page, "taskCategoryFilter")
            verify(box !== null)
            compare(page.categoryFilter, "garden")
            verify(box.visible, "the box shows while a category filters")
            compare(box.currentText, "garden", "the box shows what filters, never \"any\"")
            compare(page.filtersSet, 1, "the phone's Filters button counts it")
        }

        // A filter that hides every task: said by the clear button, cleared in one press.
        function test_a_filter_that_hides_everything_says_so_and_clears_in_one_press() {
            const page = createTemporaryObject(pageComponent, root)
            verify(page !== null)
            const clear = named(page, "taskFiltersClear")
            verify(clear !== null && clear.visible, "a filter on: its clear button shows")
            mouseClick(clear)
            compare(mock.filtered.length, 1, "one press")
            compare(mock.filtered[0][0], "")
            compare(mock.filtered[0][1], "")
            tryCompare(page, "categoryFilter", "")
            tryVerify(() => !clear.visible, 2000, "no filter: no clear button")
            compare(named(page, "taskCategoryFilter").currentText, "task-filter-any-category")
        }

        // A kept person no open task offers: their box shows them, never "anyone" while they
        // still filter; the clear button shows and clears them with the rest in one press.
        function test_a_kept_person_filters_shows_and_clears_with_the_rest() {
            mock.kept_category = ""
            mock.kept_assignee = "sam@example.org"
            const page = createTemporaryObject(pageComponent, root)
            verify(page !== null)
            const box = named(page, "taskAssigneeFilter")
            verify(box !== null && box.visible, "the box shows while a person filters")
            compare(box.currentText, "sam@example.org", "the box shows who filters, never \"anyone\"")
            const clear = named(page, "taskFiltersClear")
            verify(clear.visible, "a person filters: the clear button shows")
            mouseClick(clear)
            compare(mock.filtered.length, 1)
            compare(mock.assignees_asked, [""], "the person cleared in the same press")
            tryCompare(page, "assigneeFilter", "")
            tryVerify(() => !clear.visible, 2000, "no filter: no clear button")
        }

        // Tasks assigned to others (16 December 2026, "mind GUI real estate"): no line of their
        // own on the page; the person filter carries them: « Me » closed by default, then each
        // other person with a bare count, « Everyone but me », « Everyone »; a choice made, then
        // cleared, says « Me » again (the box said « Everyone » while yours alone showed).
        function test_the_person_filter_carries_the_others_with_counts_and_no_row() {
            mock.kept_category = ""
            const page = createTemporaryObject(pageComponent, root)
            verify(page !== null)
            for (const mode of ["list", "board", "timeline", "now"]) {
                page.mode = mode
                compare(all(page, i => typeof i.objectName === "string" && i.objectName.indexOf("taskOthers") === 0).length, 0, "no others' row in " + mode)
            }
            page.mode = "list"
            const box = named(page, "taskAssigneeFilter")
            verify(box !== null && box.visible)
            compare(box.model, ["task-filter-assignee-me", "Alex · 20", "task-filter-assignee-others", "task-filter-assignee-any"])
            compare(box.displayText, "task-filter-assignee-me", "« Me » by default, in one word")
            box.currentIndex = 3
            box.activated(3)
            compare(mock.assignees_asked, ["*"])
            tryCompare(box, "displayText", "task-filter-assignee-any")
            mouseClick(named(page, "taskFiltersClear"))
            tryCompare(page, "assigneeFilter", "")
            tryCompare(box, "currentIndex", 0)
            compare(box.displayText, "task-filter-assignee-me", "cleared: « Me » again")
            box.currentIndex = 2
            box.activated(2)
            compare(mock.assignees_asked, ["*", "", "others"], "everyone but me")
            tryCompare(box, "displayText", "task-filter-assignee-others")
            box.currentIndex = 1
            box.activated(1)
            tryCompare(box, "displayText", "Alex", 2000, "closed, the name alone")
        }

        // A view's filters show what they apply after a reload: the kept value read again
        // (start, another device's change) is the box's, a kind too.
        function test_a_view_s_filters_show_what_they_apply_after_a_reload() {
            const page = createTemporaryObject(pageComponent, root)
            verify(page !== null)
            mock.kept_category = "Home"
            mock.kept_kind = "fax"
            tryCompare(page, "categoryFilter", "Home")
            compare(named(page, "taskCategoryFilter").currentText, "Home")
            compare(page.kindFilter, "fax")
            compare(named(page, "taskKindFilter").currentText, "fax", "a kind no longer offered still shows while it filters")
            verify(named(page, "taskFiltersClear").visible)
        }
    }
}
