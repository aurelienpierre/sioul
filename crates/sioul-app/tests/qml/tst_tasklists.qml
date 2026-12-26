// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Tasks ⚙ ▸ Task lists (TaskListsSetup.qml, 24 November 2026), on a stand-in
// for Sioul that gives the agendas as Your agendas reads them: only the
// lists that hold only tasks are listed; yours renamed (`renameAgenda`) and
// removed through its card (RemovalCard.qml: `agendaRemoval`, then
// `removeAgendaAs`, its tasks moved first or removed with it; the copy set
// aside is checked by the Rust test `a_list_of_tasks_alone_is_removed_as_an_agenda_is`);
// someone else's stopped showing the same way; Keep closes the card; a new
// list made on an account chosen, under the name typed; a refused removal
// said on its line; at a phone's 412 points nothing passes the edge.
// Made-up lists. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 900

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        signal agendasChanged

        property var calls: []

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function agendasSetup() { return JSON.stringify(root.view) }
        function renameAgenda(id, name) { mock.calls = mock.calls.concat([["rename", id, name]]); return "" }
        function agendaRemoval(id) {
            mock.calls = mock.calls.concat([["removal", id]])
            return JSON.stringify(id === "cloud/chores"
                ? { act: "remove", sentence: "“Chores” holds 12 tasks.", note: "Nextcloud keeps it in its trash bin.", held: { events: 0, tasks: 12, meetings: 0 }, into: [{ id: "cloud/home", label: "Home" }], blocked: "", copy: "A copy is set aside first.", devices: "" }
                : { act: "leave", sentence: "Stop showing “Sam’s chores”?", note: "", held: { events: 0, tasks: 3, meetings: 0 }, into: [], blocked: "", copy: "", devices: "" })
        }
        function removeAgendaAs(id, how) { mock.calls = mock.calls.concat([["remove", id, how]]); return "" }
        // An agenda made or subscribed to by the forms' thread (`agendaAct`), told a moment later
        // by `thingWritten` with its token, as `agenda_act` answers.
        signal thingWritten(string token, string answer)
        function agendaAct(token, act, json) {
            mock.calls = mock.calls.concat([["new", JSON.parse(json)]])
            Qt.callLater(() => mock.thingWritten(token, JSON.stringify({ kind: "agenda", act: act, place: "cloud/errands", problem: "" })))
        }
    }

    readonly property var view: ({
        agendas: [
            { id: "cloud/home", name: "Home", place: "cloud.example.org", colour: "#4c6b5c", events: true, tasks: true, server: { server: "caldav", server_name: "cloud.example.org", own: true } },
            { id: "cloud/chores", name: "Chores", place: "cloud.example.org", colour: "#7a5c99", events: false, tasks: true, origin: ["On your account you@cloud.example.org, kept by the server cloud.example.org.", "The extension “GitHub” puts its set “Assigned to you” into it."], server: { server: "caldav", server_name: "cloud.example.org", own: true } },
            { id: "cloud/sams-chores", name: "Sam’s chores", place: "cloud.example.org", colour: "#4c6b5c", events: false, tasks: true, server: { server: "caldav", server_name: "cloud.example.org", own: false, refused: "" } },
            { id: "cloud/archive", name: "Archive", place: "cloud.example.org", colour: "#4c6b5c", events: false, tasks: true, server: { server: "caldav", server_name: "cloud.example.org", own: true, refused: "cloud.example.org refused to remove it (403): it stays as it was." } },
            { id: "cloud/busy", name: "Busy times", place: "cloud.example.org", events: true, tasks: false, mirror: true, server: { server: "caldav", server_name: "cloud.example.org", own: true } }
        ],
        accounts: [{ id: "cloud", name: "you@cloud.example.org", google: false }, { id: "local", name: "this computer", google: false }]
    })

    Component {
        id: listsComponent

        TaskListsSetup {
            width: root.width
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

        name: "TaskLists"
        when: windowShown

        function init() {
            mock.calls = []
        }

        function make() {
            const lists = test.createTemporaryObject(listsComponent, root)
            test.waitForRendering(lists)
            return lists
        }

        function test_only_the_lists_of_tasks_alone() {
            const lists = make()
            const lines = root.named(lists, "taskListLine")
            compare(lines.length, 3, "a calendar that takes events too, and a calendar of busy times, are Your agendas'")
            compare(root.named(lines[0], "taskListRename")[0].text, "Chores")
            verify(root.named(lines[0], "taskListRename")[0].visible, "yours: its name to change")
            verify(!root.named(lines[1], "taskListRename")[0].visible && root.named(lines[1], "taskListName")[0].visible, "someone else's: its name said")
            // Where each comes from, in words (10 December 2026): its account and server, the extension that fills it.
            const origin = root.named(lines[0], "taskListOrigin").filter(o => o.visible)
            compare(origin.length, 2)
            compare(origin[1].text, "The extension “GitHub” puts its set “Assigned to you” into it.")
            compare(root.named(lines[1], "taskListOrigin").length, 0, "none given: nothing drawn")
        }

        function test_yours_renamed() {
            const lists = make()
            const field = root.named(root.named(lists, "taskListLine")[0], "taskListRename")[0]
            field.text = "House chores"
            field.editingFinished()
            compare(JSON.stringify(mock.calls), JSON.stringify([["rename", "cloud/chores", "House chores"]]))
        }

        // Removed though it holds tasks: its card first, its tasks moved into another list unless
        // said, removed on its button alone (the copy set aside is Rust's to check).
        function test_yours_removed_though_it_holds_tasks() {
            const lists = make()
            const chores = root.named(lists, "taskListLine")[0]
            const remove = root.named(chores, "taskListRemove")[0]
            compare(remove.text, "agenda-remove")
            mouseClick(remove)
            const card = lists.card()
            tryCompare(card, "opened", true)
            compare(JSON.stringify(mock.calls), JSON.stringify([["removal", "cloud/chores"]]), "asked first, nothing removed")
            compare(root.named(card.contentItem, "removalSentence")[0].text, "“Chores” holds 12 tasks.")
            const withIt = root.named(card.contentItem, "removalWithIt")[0]
            verify(withIt.visible && !withIt.checked, "moved first unless said")
            test.waitForRendering(card.contentItem)
            mouseClick(withIt)
            verify(withIt.checked)
            const main = root.named(card.footer, "dialogMain")[0]
            compare(main.text, "agenda-remove-confirm")
            test.waitForRendering(card.contentItem)
            mouseClick(main)
            compare(JSON.stringify(mock.calls[1]), JSON.stringify(["remove", "cloud/chores", ""]), "removed with its tasks, as said")
            tryCompare(card, "visible", false)
            const wide = root.all(lists, c => c.visible && c.width > 0 && c.mapToItem(lists, 0, 0).x + c.width > lists.width + 1)
            compare(wide.length, 0, "nothing wider than a phone's 412 points")
        }

        // Someone else's: Stop showing, its card the same; Keep closes it, nothing removed.
        function test_someone_elses_stopped_showing() {
            const lists = make()
            const sams = root.named(lists, "taskListLine")[1]
            const leave = root.named(sams, "taskListRemove")[0]
            compare(leave.text, "agenda-stop-showing")
            mouseClick(leave)
            const card = lists.card()
            tryCompare(card, "opened", true)
            compare(root.named(card.footer, "dialogMain")[0].text, "agenda-leave-confirm")
            verify(!root.named(card.contentItem, "removalMove")[0].visible, "not yours: nothing to move")
            test.waitForRendering(card.contentItem)
            mouseClick(root.named(card.footer, "dialogCancel")[0])
            tryCompare(card, "visible", false)
            compare(mock.calls.filter(c => c[0] === "remove").length, 0)
        }

        // Its server refused to remove it: said on its line, it stays.
        function test_a_refused_removal_is_said() {
            const lists = make()
            const archive = root.named(lists, "taskListLine")[2]
            const refused = root.named(archive, "taskListRefused")[0]
            verify(refused.visible)
            compare(refused.text, "cloud.example.org refused to remove it (403): it stays as it was.")
            verify(!root.named(root.named(lists, "taskListLine")[0], "taskListRefused")[0].visible)
        }

        // A new list: on the account chosen, under the name typed, tasks alone.
        function test_a_new_list_is_made_under_the_name_typed() {
            const lists = make()
            const button = root.named(lists, "taskListNew")[0]
            verify(button.visible)
            mouseClick(button)
            const form = root.named(lists, "taskListNewForm")[0]
            tryCompare(form, "visible", true)
            verify(!button.visible)
            root.named(form, "agendaNewName")[0].text = "Errands"
            test.waitForRendering(lists)
            mouseClick(root.all(form, c => c.visible && c.objectName === "agendaNewMake")[0])
            const made = mock.calls.filter(c => c[0] === "new")
            compare(made.length, 1)
            compare(made[0][1].name, "Errands")
            compare(made[0][1].account, "cloud")
            verify(made[0][1].tasks === true && made[0][1].events === false, "a list of tasks alone")
            tryCompare(form, "visible", false)
        }
    }
}
