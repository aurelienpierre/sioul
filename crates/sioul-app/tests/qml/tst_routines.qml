// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The tab « Routines » (RoutinesView.qml, chores-routines R5): with no routine,
// the routines Sioul offers are open and are the whole page; « Ajouter » takes
// one and its row reads « ajoutée »; a tick on today's turn is « Fait » for
// today; a routine at rest is called for today by its arrows; on a phone of
// 412 points nothing passes the right edge. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 800

    Theme {
        id: phone

        compact: true
        readonly property string chosen: ""
    }

    // Sioul's backend stands in: its words by their names, the tab's sections, the acts recorded.
    QtObject {
        id: mock

        property var calls: []
        property string view: "{}"

        function text(id) {
            return id
        }
        function textWith(id, name, value) {
            return id + ":" + value
        }
        function routinesView() {
            return mock.view
        }
        function takeRoutine(id) {
            mock.calls = mock.calls.concat([{ what: "take", id: id }])
        }
        function setTaskStatus(uid, status) {
            mock.calls = mock.calls.concat([{ what: "status", uid: uid, status: status }])
            return ""
        }
        function setTaskTurn(uid, what, value) {
            mock.calls = mock.calls.concat([{ what: "turn", uid: uid, turn: what }])
        }
    }

    readonly property var offered: [{ id: "laundry", title: "Lessive", group: "Linge", said: "25 min · chaque semaine" }, { id: "dishes", title: "Faire la vaisselle", group: "Maison", said: "10 ou 20 min · chaque jour · s'ajoute" }]

    Component {
        id: made

        RoutinesView {
            width: 412
            sioul: mock
            theme: phone
        }
    }

    TestCase {
        name: "Routines"
        when: windowShown

        function find(item, name) {
            if (item.objectName === name)
                return item
            for (let i = 0; i < item.children.length; ++i) {
                const found = find(item.children[i], name)
                if (found)
                    return found
            }
            return null
        }
        function all(item, test) {
            let out = test(item) ? [item] : []
            for (let i = 0; i < item.children.length; ++i)
                out = out.concat(all(item.children[i], test))
            return out
        }

        function test_with_no_routine_the_offer_is_the_page() {
            mock.calls = []
            mock.view = JSON.stringify({ today: [], resting: [], stopped: [], offered: root.offered, today_said: "" })
            const view = createTemporaryObject(made, root)
            waitForRendering(view)
            verify(find(view, "routineOffered_laundry") !== null && find(view, "routineOffered_laundry").visible, "open by itself")
            const add = find(find(view, "routineOffered_laundry"), "routineAdd")
            add.clicked()
            compare(mock.calls[0], { what: "take", id: "laundry" })
            verify(!add.visible, "its row reads « ajoutée »")
            for (const item of all(view, i => i.visible && i.width > 0 && i.objectName !== ""))
                verify(item.mapToItem(view, item.width, 0).x <= 412.5, item.objectName + " passes the right edge")
        }

        function test_a_tick_is_done_for_today_and_the_arrows_call_one_at_rest() {
            mock.calls = []
            mock.view = JSON.stringify({ today: [{ uid: "d", title: "Faire la vaisselle", length: "environ 30 min", minutes: 30, word: "chaque jour", steps: false }], today_said: "Aujourd’hui · environ 30 min", resting: [{ uid: "w", title: "Lessive", length: "", minutes: 0, word: "quand je veux", steps: true }], stopped: [], offered: root.offered })
            const view = createTemporaryObject(made, root)
            waitForRendering(view)
            compare(find(view, "routinesToday").text, "Aujourd’hui · environ 30 min")
            verify(find(view, "routineOffered_laundry") === null, "something taken: the offer folded")
            find(find(view, "routineToday_d"), "routineDone").clicked()
            compare(mock.calls[0], { what: "status", uid: "d", status: "completed" })
            find(find(view, "routineResting_w"), "routineToday").clicked()
            compare(mock.calls[1], { what: "turn", uid: "w", turn: "call" })
            find(view, "routinesOffered").clicked()
            waitForRendering(view)
            verify(find(view, "routineOffered_dishes") !== null, "unfolded by its heading")
        }
    }
}
