// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Tasks ⚙ ▸ Task lists (TaskListsSetup.qml), on a stand-in for Sioul that
// gives the agendas as Agenda ⚙ reads them: only what takes tasks alone is
// listed, on an agenda's row with the columns that apply (its tasks in your
// plan, no busy time nor when it reaches you), whose it is chosen there;
// renamed and removed in its card, Details…, through RemovalCard.qml (the
// copy set aside is checked by the Rust test
// `a_list_of_tasks_alone_is_removed_as_an_agenda_is`); a refused removal said
// there; a new list made on an account chosen, under the name typed; at a
// phone's 412 points nothing passes the edge.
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
        signal personsChanged
        signal agendaShared(string id, string answer)
        signal thingMade(string token, string answer)

        property var calls: []

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function textArgs(key, args) { return key + ":" + args }
        function readAgendaSharing(id) {}
        function completions(text) { return "[]" }
        function setAgendaField(id, field, value) { mock.calls = mock.calls.concat([["field", id, field, value]]); return "" }
        function setAgendaOwner(place, owner) { mock.calls = mock.calls.concat([["owner", place, owner]]) }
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

    readonly property var row: ({ list: true, events: false, tasks: true, in_plan: true, whose: "yours", owner: "", owner_from: "server", card: null, person: "", person_id: "", area: "admin+leisure", reaches: "all-day", access: "write", server_read_only: false, kept_hidden: false, origin: [], busy_time: { counts: false, from: "default", server: false, pending: false, changeable: false, line: "" }, synced: "Synced at 09:12", synced_warn: false, shared_with: null })
    readonly property var view: ({
        pairs: [],
        persons: { child: [], partner: [], parent: [], someone: [{ id: "p-sam", name: "Sam" }] },
        children: { kinds: [], yours: [], follow_ups: true, any: false },
        agendas: [
            Object.assign({}, root.row, { list: false, id: "cloud/home", name: "Home", place: "cloud.example.org", colour: "#4c6b5c", events: true, tasks: true, server: { server: "caldav", server_name: "cloud.example.org", own: true } }),
            Object.assign({}, root.row, { id: "cloud/chores", name: "Chores", place: "cloud.example.org", colour: "#7a5c99", events: false, tasks: true, origin: ["On your account you@cloud.example.org, kept by the server cloud.example.org.", "The extension “GitHub” puts its set “Assigned to you” into it."], server: { server: "caldav", server_name: "cloud.example.org", own: true } }),
            Object.assign({}, root.row, { id: "cloud/sams-chores", name: "Sam’s chores", place: "cloud.example.org", colour: "#4c6b5c", events: false, tasks: true, server: { server: "caldav", server_name: "cloud.example.org", own: false, refused: "" } }),
            Object.assign({}, root.row, { id: "cloud/archive", name: "Archive", place: "cloud.example.org", colour: "#4c6b5c", events: false, tasks: true, server: { server: "caldav", server_name: "cloud.example.org", own: true, refused: "cloud.example.org refused to remove it (403): it stays as it was." } }),
            Object.assign({}, root.row, { list: false, id: "cloud/busy", name: "Busy times", place: "cloud.example.org", events: true, tasks: false, mirror: true, server: { server: "caldav", server_name: "cloud.example.org", own: true } })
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
            root.width = 412
        }

        function make() {
            const lists = test.createTemporaryObject(listsComponent, root)
            test.waitForRendering(lists)
            return lists
        }

        // Each list's row, by its order.
        function line(lists, index) {
            return root.named(lists, "agendaSetup")[index]
        }

        function shownIn(item, name) {
            return root.named(item, name).filter(c => c.visible)
        }

        // A list's card, opened: what it holds.
        function card(lists, id) {
            lists.openCard(id)
            const dialog = lists.card()
            tryCompare(dialog, "opened", true)
            test.waitForRendering(dialog.contentItem)
            return dialog.contentItem
        }

        function closeCard(lists) {
            lists.card().close()
            tryCompare(lists.card(), "visible", false)
        }

        function test_only_the_lists_of_tasks_alone_data() {
            return [{ tag: "computer", width: 1344 }, { tag: "phone", width: 412 }]
        }

        // A row per list of tasks alone, with what applies to it: whose it is, who sees it, what
        // you may do, its tasks in your plan, what it is for; never a busy time nor when it reaches you.
        function test_only_the_lists_of_tasks_alone(data) {
            root.width = data.width
            const lists = make()
            compare(root.named(lists, "agendaSetup").length, 3, "a calendar that takes events too, and a calendar of busy times, are Your agendas'")
            compare(lists.columns, ["name", "whose", "sharing", "access", "plan", "for", "synced", "details"])
            const chores = line(lists, 0)
            compare(root.named(chores, "agendaLineLabel")[0].text, "Chores")
            compare(shownIn(chores, "agendaRowWhose")[0].text, "agenda-whose-short-yours")
            verify(shownIn(chores, "agendaRowAccess").length === 1 && shownIn(chores, "agendaRowFor").length === 1)
            compare(shownIn(chores, "agendaBusy").length + shownIn(chores, "agendaBusyLine").length + shownIn(chores, "agendaRowReaches").length, 0)
            verify(shownIn(lists, "agendaSubscribe").length === 0, "a calendar's address is Agenda ⚙'s")
            compare(shownIn(lists, "agendaNew")[0].text, "task-list-new")
            const wide = root.all(lists, c => c.visible && c.width > 0 && !(c instanceof Repeater) && c.mapToItem(lists, 0, 0).x + c.width > lists.width + 1)
            if (!lists.wide)
                compare(wide.length, 0, "nothing wider than a phone's 412 points")
        }

        // Changed on its row: whose it is, and its tasks in your plan or kept out of it.
        function test_changed_on_its_row() {
            const lists = make()
            const chores = line(lists, 0)
            const whose = root.named(chores, "agendaRowWhose")[0]
            whose.choose(whose.choices.indexOf("sioul:person/p-sam"))
            const plan = shownIn(chores, "listInPlan")[0]
            verify(plan.checked, "in the plan unless said")
            plan.toggle()
            plan.toggled()
            verify(plan.checked, "it says what Sioul answers, read again")
            compare(JSON.stringify(mock.calls), JSON.stringify([["owner", "cloud/chores", "sioul:person/p-sam"], ["field", "cloud/chores", "plan", "no"]]))
        }

        // Its card: where it comes from, its name; nothing its row holds already.
        function test_yours_renamed_in_its_card() {
            const lists = make()
            const chores = card(lists, "cloud/chores")
            compare(shownIn(chores, "agendaOrigin")[1].text, "The extension “GitHub” puts its set “Assigned to you” into it.")
            compare(shownIn(chores, "agendaInPlan").length, 0, "its plan is on its row")
            const field = shownIn(chores, "agendaRename")[0]
            field.text = "House chores"
            field.editingFinished()
            compare(JSON.stringify(mock.calls), JSON.stringify([["rename", "cloud/chores", "House chores"]]))
            compare(shownIn(card(lists, "cloud/sams-chores"), "agendaRename").length, 0, "someone else's: not renamed")
            closeCard(lists)
        }

        // Removed though it holds tasks: its card first, its tasks moved into another list unless
        // said, removed on its button alone (the copy set aside is Rust's to check).
        function test_yours_removed_though_it_holds_tasks() {
            const lists = make()
            const remove = shownIn(card(lists, "cloud/chores"), "agendaRemove")[0]
            compare(remove.text, "agenda-remove")
            mouseClick(remove)
            const removal = lists.removalOpen()
            tryCompare(removal, "opened", true)
            compare(JSON.stringify(mock.calls), JSON.stringify([["removal", "cloud/chores"]]), "asked first, nothing removed")
            compare(root.named(removal.contentItem, "removalSentence")[0].text, "“Chores” holds 12 tasks.")
            const withIt = root.named(removal.contentItem, "removalWithIt")[0]
            verify(withIt.visible && !withIt.checked, "moved first unless said")
            test.waitForRendering(removal.contentItem)
            mouseClick(withIt)
            verify(withIt.checked)
            const main = root.named(removal.footer, "dialogMain")[0]
            compare(main.text, "agenda-remove-confirm")
            test.waitForRendering(removal.contentItem)
            mouseClick(main)
            compare(JSON.stringify(mock.calls[1]), JSON.stringify(["remove", "cloud/chores", ""]), "removed with its tasks, as said")
            tryCompare(removal, "visible", false)
        }

        // Someone else's: Stop showing, its card the same; Keep closes it, nothing removed.
        function test_someone_elses_stopped_showing() {
            const lists = make()
            const leave = shownIn(card(lists, "cloud/sams-chores"), "agendaRemove")[0]
            compare(leave.text, "agenda-stop-showing")
            mouseClick(leave)
            const removal = lists.removalOpen()
            tryCompare(removal, "opened", true)
            compare(root.named(removal.footer, "dialogMain")[0].text, "agenda-leave-confirm")
            verify(!root.named(removal.contentItem, "removalMove")[0].visible, "not yours: nothing to move")
            test.waitForRendering(removal.contentItem)
            mouseClick(root.named(removal.footer, "dialogCancel")[0])
            tryCompare(removal, "visible", false)
            compare(mock.calls.filter(c => c[0] === "remove").length, 0)
        }

        // Its server refused to remove it: said in its card, it stays.
        function test_a_refused_removal_is_said() {
            const lists = make()
            compare(shownIn(card(lists, "cloud/archive"), "agendaRefused")[0].text, "cloud.example.org refused to remove it (403): it stays as it was.")
            closeCard(lists)
            compare(shownIn(card(lists, "cloud/chores"), "agendaRefused").length, 0)
            closeCard(lists)
        }

        // A new list: on the account chosen, under the name typed, tasks alone.
        function test_a_new_list_is_made_under_the_name_typed() {
            const lists = make()
            const button = root.named(lists, "agendaNew")[0]
            verify(button.visible)
            mouseClick(button)
            const form = root.all(lists, c => c instanceof NewAgendaForm)[0]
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
