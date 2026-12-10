// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Remove… (RemovalCard.qml, 9 December 2026) on a stand-in for Sioul, at a
// computer's and a phone's width: what a list holds, by kind; its items moved
// first into the place chosen, or removed with it; a list of an account no
// longer set up removed from this device alone; meetings with others on a
// server: said, and no button to remove; nothing to move into: said; the
// copy set aside named; a refusal said in the card, which stays open; nothing
// passes the edge. Made-up lists. Run by tools/qml-test.sh.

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

    QtObject {
        id: mock

        property var calls: []
        // What `removeAgendaAs` answers ("" done).
        property string answer: ""

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function agendaRemoval(id) {
            mock.calls = mock.calls.concat([["removal", id]])
            return JSON.stringify(root.removals[id] || {})
        }
        function removeAgendaAs(id, how) { mock.calls = mock.calls.concat([["remove", id, how]]); return mock.answer }
    }

    readonly property var removals: ({
        "cloud/family": { act: "remove", sentence: "“Family” holds 30 events and 4 tasks.", note: "cloud.example.org keeps it in its trash bin.", held: { events: 30, tasks: 4, meetings: 0 }, into: [{ id: "cloud/home", label: "Home — cloud.example.org" }, { id: "local/here", label: "Here — this computer" }], blocked: "", copy: "A copy of every item is set aside first, as family.ics in the folder of removed copies.", devices: "" },
        "cloud/club": { act: "remove", sentence: "“Club” holds 8 events.", note: "", held: { events: 8, tasks: 0, meetings: 2 }, into: [{ id: "cloud/home", label: "Home" }], blocked: "2 meetings with guests would be cancelled for them: move or cancel them first.", copy: "A copy is set aside first.", devices: "" },
        "local/old": { act: "remove", sentence: "“Old” holds 3 tasks.", note: "", held: { events: 0, tasks: 3, meetings: 0 }, into: [], blocked: "", copy: "A copy is set aside first.", devices: "Your other devices remove it too at their next exchange." },
        "gone/list": { act: "forget", sentence: "“Synced tasks” holds 2 tasks.", note: "Its account is no longer set up: it is removed from this device alone.", held: { events: 0, tasks: 2, meetings: 0 }, into: [{ id: "local/here", label: "Here" }], blocked: "", copy: "A copy is set aside first.", devices: "" },
        "cloud/assigned": { act: "remove", sentence: "“Assigned to you” holds no task.", note: "", held: { events: 0, tasks: 0, meetings: 0 }, into: [], blocked: "", copy: "", devices: "", fed: "The extension “GitHub” puts its set “Assigned to you” into it. Once it is removed, those sets are brought nowhere." }
    })

    Component {
        id: cardComponent

        RemovalCard {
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

        name: "RemovalCard"
        when: windowShown

        function init() {
            mock.calls = []
            mock.answer = ""
        }

        function open(place, name, width) {
            root.width = width
            const card = test.createTemporaryObject(cardComponent, root)
            card.parent = root
            card.show(place, name)
            tryCompare(card, "opened", true)
            test.waitForRendering(card.contentItem)
            return card
        }

        function shown(card, name) {
            return root.named(card.contentItem, name).filter(c => c.visible)
        }

        function main(card) {
            return root.named(card.footer, "dialogMain")[0]
        }

        // Nothing drawn past the card's edge, nor the card past the window's.
        function fits(card) {
            verify(card.width <= root.width, "the card within the window")
            const wide = root.all(card.contentItem, c => c.visible && c.width > 0 && c.mapToItem(card.contentItem, 0, 0).x + c.width > card.contentItem.width + 1)
            compare(wide.length, 0, "nothing past the card's edge")
        }

        function test_moved_first_into_the_place_chosen_data() {
            return [{ tag: "computer", width: 1344 }, { tag: "phone", width: 412 }]
        }

        // Its items moved first, into the second place chosen; the copy named.
        function test_moved_first_into_the_place_chosen(data) {
            const card = open("cloud/family", "Family", data.width)
            compare(JSON.stringify(mock.calls), JSON.stringify([["removal", "cloud/family"]]))
            compare(shown(card, "removalSentence")[0].text, "“Family” holds 30 events and 4 tasks.")
            verify(shown(card, "removalMove")[0].checked)
            compare(shown(card, "removalCopy")[0].text, "A copy of every item is set aside first, as family.ics in the folder of removed copies.")
            compare(shown(card, "removalNote")[0].text, "cloud.example.org keeps it in its trash bin.")
            shown(card, "removalInto")[0].currentIndex = 1
            compare(main(card).text, "agenda-remove-move-confirm")
            fits(card)
            mouseClick(main(card))
            compare(JSON.stringify(mock.calls[1]), JSON.stringify(["remove", "cloud/family", "move:local/here"]))
            tryCompare(card, "visible", false)
        }

        // Meetings with guests on a server: said, and no button but Keep.
        function test_meetings_on_a_server_keep_it() {
            const card = open("cloud/club", "Club", 412)
            compare(shown(card, "removalBlocked")[0].text, "2 meetings with guests would be cancelled for them: move or cancel them first.")
            verify(!main(card).visible, "no button to remove")
            compare(shown(card, "removalMove").length, 0)
            compare(shown(card, "removalCopy").length, 0, "no copy promised for what is not removed")
            fits(card)
        }

        // Nothing to move into: said; removed with its tasks; your other devices said.
        function test_nothing_to_move_into() {
            const card = open("local/old", "Old", 412)
            compare(shown(card, "removalNoTarget").length, 1)
            compare(shown(card, "removalMove").length, 0)
            compare(shown(card, "removalDevices")[0].text, "Your other devices remove it too at their next exchange.")
            compare(main(card).text, "agenda-remove-confirm")
            mouseClick(main(card))
            compare(JSON.stringify(mock.calls[1]), JSON.stringify(["remove", "local/old", ""]))
        }

        // An account no longer set up: removed from this device alone, its button saying so,
        // its items going with it unless moved by your choice (review S8).
        function test_an_account_no_longer_set_up() {
            const card = open("gone/list", "Synced tasks", 1344)
            verify(shown(card, "removalWithIt")[0].checked, "with it, by default")
            compare(main(card).text, "agenda-forget-confirm")
            mouseClick(main(card))
            compare(JSON.stringify(mock.calls[1]), JSON.stringify(["remove", "gone/list", ""]))
        }

        function test_an_account_no_longer_set_up_says_so() {
            const card = open("gone/list", "Synced tasks", 1344)
            mouseClick(shown(card, "removalMove")[0])
            compare(main(card).text, "agenda-remove-move-confirm")
            mouseClick(shown(card, "removalWithIt")[0])
            compare(main(card).text, "agenda-forget-confirm")
            compare(shown(card, "removalNote")[0].text, "Its account is no longer set up: it is removed from this device alone.")
        }

        // A list an extension's sets go into: which, and what becomes of them, said before it goes
        // (10 December 2026); a list no extension fills says nothing of it.
        function test_an_extension_s_list_says_so() {
            const card = open("cloud/assigned", "Assigned to you", 412)
            compare(shown(card, "removalFed")[0].text, "The extension “GitHub” puts its set “Assigned to you” into it. Once it is removed, those sets are brought nowhere.")
            compare(main(card).text, "agenda-remove-confirm")
            fits(card)
            card.close()
            const other = open("gone/list", "Synced tasks", 412)
            compare(shown(other, "removalFed").length, 0)
        }

        // A refusal: said in the card, which stays open; nothing else done.
        function test_a_refusal_is_said_in_the_card() {
            mock.answer = "The list it was to move into is gone."
            const card = open("cloud/family", "Family", 1344)
            mouseClick(main(card))
            compare(shown(card, "removalProblem")[0].text, "The list it was to move into is gone.")
            verify(card.opened, "stays open")
            card.close()
        }
    }
}
