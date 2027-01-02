// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The tab « Routines » (RoutinesView.qml, chores-routines R5): with no routine,
// the routines Sioul offers are open and are the whole page; « Ajouter » takes
// one and its row reads « ajoutée »; a tick on today's turn is « Fait » for
// today; a routine at rest is called for today by its arrows; ▶ plays a row
// that has steps; the stopped unfold by the head's « Arrêtées »; on a phone of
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

        function text(id) {
            return id
        }
        function textWith(id, name, value) {
            return id + ":" + value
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

    readonly property var play: ({ id: "task:w", title: "Lessive", auto: false, step: [{ title: "Trier", minutes: 10, open: "" }] })
    readonly property var two: ({ today: [{ uid: "d", title: "Faire la vaisselle", length: "environ 30 min", minutes: 30, word: "chaque jour", steps: false, play: null }], today_said: "Aujourd’hui · environ 30 min", resting: [{ uid: "w", title: "Lessive", length: "", minutes: 0, word: "quand je veux", steps: true, play: root.play }], stopped: [{ uid: "p", title: "Piano", length: "", minutes: 0, word: "chaque jour", steps: false, play: null }], offered: root.offered })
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
            const view = createTemporaryObject(made, root, { model: { today: [], resting: [], stopped: [], offered: root.offered, today_said: "" } })
            waitForRendering(view)
            verify(find(view, "routineOffered_laundry") !== null && find(view, "routineOffered_laundry").visible, "open by itself")
            const add = find(find(view, "routineOffered_laundry"), "routineAdd")
            add.clicked()
            compare(mock.calls[0], { what: "take", id: "laundry" })
            verify(!add.visible, "its row reads « ajoutée »")
            // Taken back by Undo: the tab made again offers it again (review 23 R23-12).
            view.model = { today: [], resting: [], stopped: [], offered: root.offered, today_said: "" }
            verify(find(find(view, "routineOffered_laundry"), "routineAdd").visible, "offered again")
            for (const item of all(view, i => i.visible && i.width > 0 && i.objectName !== ""))
                verify(item.mapToItem(view, item.width, 0).x <= 412.5, item.objectName + " passes the right edge")
        }

        function test_a_tick_is_done_for_today_and_the_arrows_call_one_at_rest() {
            mock.calls = []
            const view = createTemporaryObject(made, root, { model: root.two })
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

        // The groups are headings, each once, in the list's order, whole on a phone's width.
        function test_the_groups_are_headings() {
            const row = (id, title, group) => ({ id: id, title: title, group: group, said: "20 ou 40 min · tous les 14 jours depuis la dernière fois" })
            const offered = [row("laundry", "Lessive à la machine", "Linge"), row("hand-laundry", "Lessive à la main", "Linge"), row("daily-clean", "Passer l’aspirateur ou le balai", "Ménage de tous les jours"), row("wash-floors", "Laver le sol", "Grand ménage, de temps en temps"), row("bathroom-sink", "Nettoyer la salle de bain (lavabo, miroir)", "Grand ménage, de temps en temps"), row("water-plants", "Arroser les plantes", "Maison")]
            const view = createTemporaryObject(made, root, { model: { today: [], resting: [], stopped: [], offered: offered, today_said: "" } })
            waitForRendering(view)
            const headings = all(view, i => i.objectName === "routineGroup" && i.visible)
            compare(headings.map(h => h.text), ["Linge", "Ménage de tous les jours", "Grand ménage, de temps en temps", "Maison"])
            for (const heading of headings) {
                verify(heading.font.bold, heading.text + " reads as a heading")
                compare(heading.lineCount, 1, heading.text + " on one line")
                verify(heading.contentWidth <= heading.width && heading.mapToItem(view, heading.width, 0).x <= 412.5, heading.text + " fits")
            }
        }

        // Something taken, the offer is folded: a search unfolds it, its heading folds it again until
        // other words, and the person's own fold is back once the words are cleared.
        function test_a_search_unfolds_the_offer() {
            const view = createTemporaryObject(made, root, { model: root.two })
            const shown = () => {
                waitForRendering(view)
                return find(view, "routineOffered_laundry") !== null
            }
            verify(!shown(), "folded")
            view.words = "main"
            verify(shown(), "what the words find is in sight")
            // As the answer comes back: nothing taken holds the words.
            view.model = Object.assign({}, root.two, { today: [], resting: [], stopped: [] })
            verify(shown())
            find(view, "routinesOffered").clicked()
            verify(!shown(), "folded by hand")
            view.words = "balai"
            verify(shown(), "other words")
            view.words = ""
            view.model = root.two
            verify(!shown(), "cleared: folded, as it was left")
            // A domain ticked leaves every routine out: something is taken all the same.
            view.model = Object.assign({}, root.two, { any: true, today: [], resting: [], stopped: [] })
            verify(!shown(), "still folded")
        }

        // The bins go through « Collectes »: their « Ajouter » asks the form, never takes them alone.
        function test_the_bins_open_their_form() {
            mock.calls = []
            const offered = root.offered.concat([{ id: "bins", title: "Sortir et rentrer les bacs", group: "Maison", said: "5 min · avant et après chaque collecte · saute", form: "collections" }])
            const view = createTemporaryObject(made, root, { model: { today: [], resting: [], stopped: [], offered: offered, today_said: "" } })
            let asked = ""
            view.formAsked.connect(f => asked = f)
            waitForRendering(view)
            find(find(view, "routineOffered_bins"), "routineAdd").clicked()
            compare(asked, "collections")
            compare(mock.calls.length, 0, "nothing taken")
        }

        // R7: « Le créneau des démarches » under « Vos démarches », ▶ alone; absent when the head leaves it out.
        function test_the_admin_hours_sequence_is_played_from_the_tab() {
            const view = createTemporaryObject(made, root, { model: Object.assign({}, root.two, { admin: true }) })
            let asked = 0
            view.playAdmin.connect(() => asked += 1)
            waitForRendering(view)
            verify(find(view, "routineAdmin").visible)
            find(view, "routinePlayAdmin").clicked()
            compare(asked, 1)
            view.model = root.two
            waitForRendering(view)
            verify(!find(view, "routineAdmin").visible, "left out by the head")
        }

        // ▶ on a row that has something open to play, none on one that has not; the stopped
        // folded under their count, unfolded by « Arrêtées » in the head's État.
        function test_a_row_plays_its_steps_and_the_stopped_unfold() {
            const view = createTemporaryObject(made, root, { model: root.two })
            let played = null
            view.played.connect(r => played = r)
            waitForRendering(view)
            verify(!find(find(view, "routineToday_d"), "routinePlay").visible, "nothing to play: no ▶")
            const play = find(find(view, "routineResting_w"), "routinePlay")
            verify(play.visible)
            play.clicked()
            compare(played, root.play)
            verify(find(view, "routinesStopped").visible, "the stopped, folded under their count")
            verify(all(view, i => i.visible && i.text === "Piano").length === 0)
            view.stoppedShown = true
            waitForRendering(view)
            verify(all(view, i => i.visible && i.text === "Piano").length > 0, "« Arrêtées » ticked: unfolded")
        }
    }
}
