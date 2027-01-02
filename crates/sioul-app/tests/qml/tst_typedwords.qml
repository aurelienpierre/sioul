// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Words typed belong to the thing they were typed for (docs/qt-quick.md, "Words typed stay with
// their thing"). A card that goes to another thing while a field of it has the keyboard, or a
// pop-up of it is open, writes what was typed to the first and nothing to the second, whatever
// asked for the other: a tap that takes no focus, a key, a notification, a card beside it. A line
// another device adds or takes out while one types leaves the words with their own line; that
// line gone, they stay in sight. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "formwalk.js" as FormWalk

Item {
    id: root

    width: 1000
    height: 800

    Theme {
        id: testTheme
    }
    CardsStandIn {
        id: mock
    }

    // The window's part a card's host reads.
    QtObject {
        id: shell

        property bool compact: false
        readonly property var theme: testTheme
        property var thingShown: null
        readonly property var sioulLocale: Qt.locale("en_GB")
        property var opened: []
        function openThing(item, fromCard) { shell.opened.push(item) }
        function agendaAgain() {}
    }

    Component {
        id: hostMade

        CardHost {
            width: 520
            height: 760
            sioul: mock
            theme: testTheme
            window: shell
        }
    }

    // An event opened by a tap that takes no focus (the agenda's), or by a key.
    Rectangle {
        id: agendaRow

        property var open: () => {}

        x: 600
        width: 100
        height: 40

        TapHandler {
            onTapped: agendaRow.open()
        }
    }
    Shortcut {
        id: openKey

        property var open: () => {}

        sequence: "F7"
        context: Qt.ApplicationShortcut
        onActivated: openKey.open()
    }

    // The lines alone, as their card gives them.
    Component {
        id: needsMade

        NeedLines {
            id: needs

            property var said: []

            width: 380
            sioul: mock
            theme: testTheme
            onEdited: value => {
                needs.said.push(value)
                needs.value = value
            }
        }
    }
    Component {
        id: paysMade

        PayLines {
            id: pays

            property var said: []

            width: 380
            sioul: mock
            theme: testTheme
            onEdited: value => {
                pays.said.push(value)
                pays.value = value
            }
        }
    }

    TestCase {
        id: test

        name: "TypedWords"
        when: windowShown

        readonly property var usual: mock.events

        function sum(amount, words) {
            return { amount: amount, about: false, means: "", words: words, currency: "EUR" }
        }
        // Two events with everything the lines and pop-ups write; `more`: others.
        function event(name, at, more) {
            return Object.assign({ id: "event:" + name, key: "/c/" + name + ".ics", uid: name, start: at, end: at + 3600, all_day: false, summary: name, when: "when", before: 0, after: 0, location: "Place " + name, calendar: "Personal", color: null, recurring: false, cancelled: false, tentative: false, read_only: false, with_others: false, task: "", list: "", notes: "", organizer: "", attendees: [], why: "", needs: ["Need " + name], to_pay: [test.sum(3, "sum " + name)] }, more || {})
        }
        function change(name, more) {
            const events = Object.assign({}, mock.events)
            events["/c/" + name + ".ics"] = Object.assign({}, events["/c/" + name + ".ics"], more)
            mock.events = events
            mock.agendaChanged()
        }

        function init() {
            mock.events = { "/c/a.ics": event("a", 4000000000), "/c/b.ics": event("b", 4000100000) }
            mock.calls = []
            mock.status = ""
            shell.opened = []
            shell.compact = false
        }

        function named(top, name) {
            return FormWalk.shown(top, i => i.objectName === name)[0] || null
        }
        function over(name) {
            return named(root.Overlay.overlay, name)
        }
        function typeIn(field, words) {
            verify(field !== null)
            field.forceActiveFocus()
            field.selectAll()
            for (const letter of words)
                keyClick(letter)
        }
        function show(host, name) {
            return host.show({ kind: "event", srcKey: "/c/" + name + ".ics", srcStart: mock.events["/c/" + name + ".ics"].start })
        }
        function host() {
            const host = createTemporaryObject(hostMade, root)
            verify(show(host, "a"))
            wait(30)
            return host
        }
        // What was written, each as "its thing field: its value".
        function written() {
            return mock.calls.filter(c => c.what.indexOf("change:") === 0 || c.what === "saveTask").map(c => c.key !== undefined ? c.key + " " + c.field + ": " + JSON.stringify(c.value) : c.uid + ": " + JSON.stringify(c.edit))
        }

        // The ways another thing comes in the card's place, none of which takes the keyboard out
        // of the field typed in.
        readonly property var ways: [
            { tag: "a tap that takes no focus", go: host => {
                agendaRow.open = () => test.show(host, "b")
                test.mouseClick(agendaRow)
            } },
            { tag: "a key", go: host => {
                openKey.open = () => test.show(host, "b")
                test.keyClick(Qt.Key_F7)
            } },
            { tag: "a notification", go: host => test.show(host, "b") },
            { tag: "a card beside", go: host => host.follow({ kind: "event", srcKey: "/c/b.ics", srcStart: 4000100000 }) }
        ]

        function test_lines_typed_go_to_their_event_data() {
            const rows = []
            for (const way of ways) {
                rows.push({ tag: "a need, " + way.tag, go: way.go, field: "needLine:0", typed: "Bread", saved: '/c/a.ics needs: ["Bread"]' })
                rows.push({ tag: "a new need, " + way.tag, go: way.go, field: "needAdd", typed: "Bread", saved: '/c/a.ics needs: ["Need a","Bread"]' })
                rows.push({ tag: "a sum, " + way.tag, go: way.go, field: "payLine:0", typed: "9 bus", saved: "/c/a.ics pay: " + JSON.stringify([JSON.parse(mock.payTyped("9 bus"))]) })
            }
            return rows
        }
        function test_lines_typed_go_to_their_event(data) {
            const host = test.host()
            typeIn(named(host, data.field), data.typed)
            data.go(host)
            wait(30)
            compare(host.eventCard.event.key, "/c/b.ics")
            compare(written(), [data.saved])
            compare([named(host, "needLine:0").text, named(host, "payLine:0").text, named(host, "needAdd").text], ["Need b", mock.payText(JSON.stringify(sum(3, "sum b"))), ""])
            elsewhere()
            compare(written().length, 1, "nothing of it in the other")
        }
        function elsewhere() {
            agendaRow.forceActiveFocus()
            wait(0)
        }

        // An event read a moment ago is shown at once, before anything else of the card follows:
        // its lines are its own all the same.
        function test_a_line_of_an_event_shown_again_is_changed_not_added() {
            const host = test.host()
            for (const name of ["b", "a", "b"]) {
                show(host, name)
                wait(10)
            }
            typeIn(named(host, "needLine:0"), "Bread")
            change("b", { when: "another" })
            change("b", { needs: ["Need b", "Salt"] })
            elsewhere()
            compare(written(), ['/c/b.ics needs: ["Bread","Salt"]'])
        }

        // The same event goes on in another agenda's file: what is typed stays.
        function test_words_stay_as_their_event_goes_to_another_agenda() {
            mock.events = { "/c/a.ics": event("a", 4000000000, { needs: [] }), "/w/a.ics": event("a", 4000000000, { key: "/w/a.ics", needs: [] }) }
            const host = test.host()
            host.eventCard.add("needs")
            wait(0)
            typeIn(named(host, "needAdd"), "Bread")
            mock.eventWritten("/c/a.ics", "/w/a.ics", "")
            wait(30)
            compare(host.eventCard.event.key, "/w/a.ics")
            compare(named(host, "needAdd").text, "Bread")
            elsewhere()
            compare(written(), ['/w/a.ics needs: ["Bread"]'])
        }

        function test_a_sum_that_cannot_be_read_is_said_for_its_event_alone() {
            const host = test.host()
            typeIn(named(host, "payAdd"), "abc")
            keyClick(Qt.Key_Return)
            verify(named(host, "payUnread") !== null)
            show(host, "b")
            wait(30)
            compare(named(host, "payUnread"), null)
            compare(named(host, "payAdd").text, "")
            compare(written(), [])
        }

        function test_escape_gives_up_a_new_line_before_the_card_closes_data() {
            return [{ tag: "a need", field: "needAdd" }, { tag: "a sum", field: "payAdd" }]
        }
        function test_escape_gives_up_a_new_line_before_the_card_closes(data) {
            const host = test.host()
            typeIn(named(host, data.field), "9 x")
            keyClick(Qt.Key_Escape)
            compare(named(host, data.field).text, "")
            host.close()
            compare(written(), [])
        }

        function test_a_task_looked_for_before_an_event_is_not_looked_for_before_another() {
            // Both have a task before them already, and were read a moment ago: the section stays.
            const view = name => ({ line: "", before_tasks: [{ uid: "t-" + name, title: "Task " + name, done: false, read_only: false, steps: [] }] })
            mock.appointments = { "/c/a.ics": view("a"), "/c/b.ics": view("b") }
            const host = test.host()
            for (const name of ["b", "a"]) {
                show(host, name)
                wait(30)
            }
            typeIn(named(host, "eventBeforeField"), "Write")
            verify(over("eventBeforeCreate") !== null)
            const field = named(host, "eventBeforeField")
            show(host, "b")
            wait(30)
            mock.appointments = ({})
            compare(named(host, "eventBeforeField").text, "")
            compare(over("eventBeforeCreate"), null)
        }

        // ------------------------------------------------------------ the pop-ups

        function test_a_place_left_open_writes_nothing_data() {
            return ways
        }
        function test_a_place_left_open_writes_nothing(data) {
            const host = test.host()
            named(host, "eventPlacePill").clicked()
            tryVerify(() => over("eventPlace") !== null)
            data.go(host)
            wait(30)
            compare(over("eventPlace"), null, "closed with its event")
            compare(written(), [])
            named(host, "eventPlacePill").clicked()
            tryVerify(() => over("eventPlace") !== null)
            compare(over("eventPlace").text, "Place b")
        }
        function test_a_place_typed_goes_to_its_event() {
            const host = test.host()
            named(host, "eventPlacePill").clicked()
            tryVerify(() => over("eventPlace") !== null)
            typeIn(over("eventPlace"), "Hall")
            show(host, "b")
            wait(30)
            compare(written(), ['/c/a.ics edit: {"location":"Hall","geo":""}'])
        }
        // The place changed on another device while its pop-up is open.
        function test_a_place_changed_elsewhere_stays() {
            const host = test.host()
            named(host, "eventPlacePill").clicked()
            tryVerify(() => over("eventPlace") !== null)
            change("a", { location: "Hall" })
            host.close()
            wait(30)
            compare(written(), [])
        }
        function test_hours_typed_go_to_their_event() {
            const host = test.host()
            named(host, "eventWhen").clicked()
            tryVerify(() => over("eventStartTime") !== null)
            typeIn(over("eventStartTime"), "0715")
            show(host, "b")
            wait(30)
            compare(over("eventStartTime"), null)
            compare(mock.calls.filter(c => c.what === "change:when").map(c => [c.key, c.at, c.start.slice(11)]), [["/c/a.ics", 4000000000, "07:15"]])
        }
        // A question asked of one event is not answered for the next.
        // A repeating event asks which times first: the question stays, and answers for its event.
        function test_hours_of_a_repeating_event_are_asked_of_it() {
            mock.events = { "/c/a.ics": event("a", 4000000000, { recurring: true }), "/c/b.ics": event("b", 4000100000) }
            const host = test.host()
            named(host, "eventWhen").clicked()
            tryVerify(() => over("eventStartTime") !== null)
            typeIn(over("eventStartTime"), "0715")
            show(host, "b")
            wait(30)
            compare(host.eventCard.event.key, "/c/b.ics")
            compare(mock.calls.filter(c => c.what === "change:when"), [])
            verify(over("whichOnlyThis") !== null, "still asked")
            over("whichOnlyThis").clicked()
            wait(30)
            compare(mock.calls.filter(c => c.what === "change:when").map(c => [c.key, c.at, c.start.slice(11), c.only_this]), [["/c/a.ics", 4000000000, "07:15", true]])
        }
        // A phone puts the window away while a new task's place is typed: the task is made with it.
        function test_a_place_typed_for_a_new_task_is_made_with_it() {
            const host = test.host()
            host.startNewTask(null)
            const panel = host.taskPanel
            typeIn(panel.Window.activeFocusItem, "Lamp")
            panel.addDetail("where")
            wait(0)
            if (over("eventPlace") === null)
                named(host, "taskPlaceField").clicked()
            tryVerify(() => over("eventPlace") !== null)
            typeIn(over("eventPlace"), "Hall")
            panel.goneAway()
            wait(30)
            const made = mock.calls.filter(c => c.what === "saveTask")
            compare(made.map(c => c.uid), [""])
            compare(made[0].edit.location, "Hall")
            host.close()
            compare(mock.calls.filter(c => c.what === "saveTask").length, 1)
        }
        function test_a_menu_of_an_event_closes_with_it() {
            const host = test.host()
            host.eventCard.menuOf("way").popup(host)
            tryVerify(() => host.eventCard.wayMenu.visible)
            show(host, "b")
            tryVerify(() => !host.eventCard.wayMenu.visible)
        }

        // ------------------------------------------------------------ a task's card

        function test_a_task_s_lines_go_to_their_task_data() {
            return [
                { tag: "a new need", detail: "needs", field: "needAdd", typed: "Bread", get: e => e.supplies_needed, saved: ["Bread"] },
                { tag: "a new sum", detail: "pay", field: "payAdd", typed: "9 bus", get: e => e.to_pay.map(p => p.words), saved: ["bus"] },
                { tag: "its title", detail: "", field: "taskTitle", typed: "Another", get: e => e.title, saved: "Another" }
            ]
        }
        function test_a_task_s_lines_go_to_their_task(data) {
            for (const other of [host => host.show({ kind: "task", owner: "t2" }), host => host.taskPanel.goTo("t2"), host => show(host, "b"), host => host.close()]) {
                mock.calls = []
                const host = createTemporaryObject(hostMade, root)
                verify(host.show({ kind: "task", owner: "t1" }))
                wait(30)
                if (data.detail !== "")
                    host.taskPanel.addDetail(data.detail)
                else
                    host.taskPanel.editTitle()
                wait(0)
                typeIn(named(host, data.field), data.typed)
                other(host)
                wait(30)
                const saved = mock.calls.filter(c => c.what === "saveTask")
                compare(saved.map(c => [c.uid, data.get(c.edit)]), [["t1", data.saved]])
                host.close()
                compare(mock.calls.filter(c => c.what === "saveTask").length, 1)
            }
        }
        function test_a_step_and_a_round_typed_go_to_their_task() {
            const host = createTemporaryObject(hostMade, root)
            verify(host.show({ kind: "task", owner: "t3" }))
            wait(30)
            typeIn(FormWalk.shown(named(host, "taskStepsDetail"), FormWalk.isField)[0], "Keys")
            host.taskPanel.roundStart = 12
            host.taskPanel.roundOffered = true
            typeIn(named(host, "taskRoundDid"), "the plan")
            host.taskPanel.goTo("t1")
            compare(mock.calls.filter(c => c.what === "addStep").map(c => [c.line, c.parent]), [["Keys", "t3"]])
            compare(mock.calls.filter(c => c.what === "sayRound").map(c => [c.uid, c.start, c.did]), [["t3", 12, "the plan"]])
            host.taskPanel.roundOffered = true
            compare(named(host, "taskRoundDid").text, "")
        }
        function test_a_task_s_pop_ups_close_with_it() {
            const host = createTemporaryObject(hostMade, root)
            verify(host.show({ kind: "task", owner: "t14" }))
            wait(30)
            named(host, "taskPlaceField").clicked()
            tryVerify(() => over("eventPlace") !== null)
            host.show({ kind: "task", owner: "t1" })
            wait(30)
            compare(over("eventPlace"), null)
            host.taskPanel.menu("when").ask(host)
            tryVerify(() => over("taskDueHour") !== null)
            host.show({ kind: "task", owner: "t2" })
            wait(30)
            compare(over("taskDueHour"), null)
            host.taskPanel.askDoAt()
            host.show({ kind: "task", owner: "t1" })
            wait(30)
            compare(Array.from(root.Overlay.overlay.children).filter(c => c.visible).length, 0)
            compare(written(), [])
        }

        // ------------------------------------------------------------ another device's change

        function test_a_line_typed_in_finds_its_own_again_data() {
            const rows = []
            for (const kind of [{ name: "need", made: needsMade, line: "needLine:", add: "needAdd", of: words => words, typed: "New", kept: "New" },
                                { name: "sum", made: paysMade, line: "payLine:", add: "payAdd", of: words => test.sum(3, words), typed: "9 New", kept: JSON.parse(mock.payTyped("9 New")) }]) {
                const add = (tag, before, at, after, saved) => rows.push({ tag: kind.name + ", " + tag, kind: kind, before: before, at: at, after: after, saved: saved })
                add("one above taken out", ["a", "b", "c"], 1, ["b", "c"], ["*", "c"])
                add("one above added", ["a", "b", "c"], 1, ["z", "a", "b", "c"], ["z", "a", "*", "c"])
                add("the others turned over", ["a", "b", "c"], 1, ["c", "b", "a"], ["c", "*", "a"])
                add("one under it added", ["a", "b"], 1, ["a", "b", "c"], ["a", "*", "c"])
                add("its own changed", ["a", "b", "c"], 1, ["a", "bb", "c"], ["a", "*", "c"])
                add("its own taken out", ["a", "b", "c"], 1, ["a", "c"], ["a", "c", "*"])
                add("its own taken out, the last", ["a", "b"], 1, ["a"], ["a", "*"])
                add("its own taken out, alone", ["a"], 0, [], ["*"])
                add("its own taken out, one added at the end", ["a", "b", "c"], 1, ["a", "c", "d"], ["a", "c", "d", "*"])
                add("one above taken out, its own changed", ["a", "b", "c"], 1, ["bb", "c"], ["bb", "c", "*"])
            }
            return rows
        }
        function test_a_line_typed_in_finds_its_own_again(data) {
            const kind = data.kind
            const part = createTemporaryObject(kind.made, root, { value: data.before.map(kind.of) })
            waitForRendering(part)
            typeIn(named(part, kind.line + data.at), kind.typed)
            part.value = data.after.map(kind.of)
            wait(0)
            const shown = FormWalk.shown(part, i => FormWalk.isField(i) && i.text === kind.typed)
            compare(shown.length, 1, "the words in sight, once")
            compare(shown[0].activeFocus, true, "the keyboard still there")
            elsewhere()
            compare(part.said.length, 1)
            compare(JSON.stringify(part.said[0]), JSON.stringify(data.saved.map(w => w === "*" ? kind.kept : kind.of(w))))
            compare(named(part, kind.add).text, "")
        }
        // The card's only line taken out elsewhere: its section stays while it is typed in.
        // Two lines changed, both tidied in the same reading while typing goes on in the second: it
        // stays that line's, and no line is added.
        function test_a_line_typed_on_after_enter_stays_its_own() {
            const lines = createTemporaryObject(needsMade, root)
            lines.value = ["6 eggs", "milk", "rice"]
            waitForRendering(lines)
            typeIn(named(lines, "needLine:0"), "7eggs")
            keyClick(Qt.Key_Return)
            const second = named(lines, "needLine:1")
            typeIn(second, "2milk")
            keyClick(Qt.Key_Return)
            compare(lines.value, ["7eggs", "2milk", "rice"])
            keyClick(Qt.Key_End)
            keyClick(Qt.Key_Space)
            keyClick("a")
            lines.value = ["7 eggs", "2 milk", "rice"]
            wait(30)
            compare(second.text, "2milk a")
            verify(second.activeFocus)
            compare(named(lines, "needAdd").text, "")
            keyClick(Qt.Key_Return)
            compare(lines.value, ["7 eggs", "2milk a", "rice"])
        }

        function test_the_only_line_taken_out_keeps_its_words() {
            const host = test.host()
            typeIn(named(host, "needLine:0"), "Bread")
            change("a", { needs: [] })
            wait(30)
            compare(named(host, "needAdd").text, "Bread")
            show(host, "b")
            compare(written(), ['/c/a.ics needs: ["Bread"]'])
        }
    }
}
