// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The tab « Routines » (RoutinesView.qml, chores-routines R5): with no routine,
// the routines Sioul offers are open and are the whole page; « Ajouter » takes
// one and its row reads « ajoutée »; a tick on today's turn is « Fait » for
// today; ▶ plays a row that has steps; the stopped unfold by the head's
// « Arrêtées »; on a phone of 412 points nothing passes the right edge.
// « Prévoir… » (PlanRun.qml), the first day an offer says and « Autre jour… »
// (FirstRun.qml), « Étaler ». Run by tools/qml-test.sh.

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
        // A day is this many days later for the forms.
        property int later: 0
        function zoneOffset(at) {
            return mock.later * 86400000
        }
        function takeRoutine(id) {
            mock.calls = mock.calls.concat([{ what: "take", id: id }])
        }
        property var flags: ({})
        function viewFlag(name) {
            return mock.flags[name] === true
        }
        function setViewFlag(name, value) {
            const flags = Object.assign({}, mock.flags)
            flags[name] = value
            mock.flags = flags
        }
        function spreadRoutines() {
            mock.calls = mock.calls.concat([{ what: "spread" }])
        }
        function runPreview(uid, by) {
            return JSON.stringify({ limit: by === "" ? "" : "limit:" + by, place: "place:" + uid })
        }
        function setTaskStatus(uid, status) {
            mock.calls = mock.calls.concat([{ what: "status", uid: uid, status: status }])
            return ""
        }
        function setTaskTurn(uid, what, value) {
            mock.calls = mock.calls.concat([value ? { what: "turn", uid: uid, turn: what, value: what === "plan" ? JSON.parse(value) : value } : { what: "turn", uid: uid, turn: what }])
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

    Component {
        id: planning

        PlanRun {
            sioul: mock
            theme: phone
        }
    }

    Component {
        id: choosing

        FirstRun {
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

        function test_a_tick_is_done_for_today() {
            mock.calls = []
            const view = createTemporaryObject(made, root, { model: root.two })
            waitForRendering(view)
            compare(find(view, "routinesToday").text, "Aujourd’hui · environ 30 min")
            verify(find(view, "routineOffered_laundry") === null, "something taken: the offer folded")
            find(find(view, "routineToday_d"), "routineDone").clicked()
            compare(mock.calls[0], { what: "status", uid: "d", status: "completed" })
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

        // At rest, « Prévoir… » and ▶ alone; today, no button but ▶: the grey line under the name plans
        // the run, by a tap or the keyboard, whole; an offer has « Ajouter » alone.
        function test_each_row_plans_a_run_data() {
            return [{ tag: "360", width: 360, scale: 1 }, { tag: "412", width: 412, scale: 1 }, { tag: "360, twice", width: 360, scale: 2 }, { tag: "1200", width: 1200, scale: 1 }, { tag: "1200, twice", width: 1200, scale: 2 }]
        }
        function test_each_row_plans_a_run(data) {
            phone.touch = data.width < 600
            phone.compact = data.width < 600
            const run = { note: "T-shirts", by: "2027-01-03" }
            const limit = "Tout fini pour demain soir, à commencer avant demain 16:20"
            const today = Object.assign({}, root.two.today[0], { title: "Faire la vaisselle · T-shirts", word: limit, run: run })
            const view = createTemporaryObject(made, root, { width: data.width, model: Object.assign({}, root.two, { any: true, today: [today] }) })
            view.offeredOpen = true
            const asked = []
            view.planAsked.connect((uid, title, run) => asked.push([uid, title, run]))
            waitForRendering(view)
            const buttons = row => all(find(view, row), i => i.visible && i.width > 0 && typeof i.clicked === "function" && typeof i.display === "number" && ["", "routineSaid", "routineDone"].indexOf(i.objectName) < 0).map(i => i.objectName)
            compare(buttons("routineToday_d"), [])
            compare(buttons("routineResting_w"), ["routinePlay", "routinePlan"])
            compare(buttons("routineOffered_laundry"), ["routineAdd"])
            const line = find(find(view, "routineToday_d"), "routineSaid")
            const plain = line => line.contentItem.text.replace(/<[^>]*>/g, "")
            verify(line.contentItem.text.endsWith("<font color=\"" + phone.accent + "\">run-plan</font>"), "the word it acts by, as a link")
            line.contentItem.font.pixelSize = Math.round(line.contentItem.font.pixelSize * data.scale)
            waitForRendering(view)
            verify(plain(line).endsWith(limit + " · run-plan") && !line.contentItem.truncated && line.contentItem.contentWidth <= line.contentItem.width + 0.5, "when to begin is never cut")
            verify(line.contentItem.contentHeight <= line.contentItem.height + 0.5)
            verify(line.Accessible.name.endsWith("run-plan-title:" + today.title) && line.Accessible.name.startsWith("environ 30 min · " + limit))
            if (phone.touch)
                verify(line.height >= 48)
            line.clicked()
            line.forceActiveFocus()
            verify(line.activeFocus && (line.focusPolicy & Qt.TabFocus))
            keyClick(Qt.Key_Return)
            keyClick(Qt.Key_Space)
            const plan = all(find(view, "routineResting_w"), i => i.objectName === "routinePlan" && i.visible)[0]
            compare(plan.text, "run-plan")
            if (phone.touch)
                verify(plan.height >= 48 && plan.width >= 48)
            plan.clicked()
            compare(asked, [["d", today.title, run], ["d", today.title, run], ["d", today.title, run], ["w", "Lessive", null]])
            for (const item of all(view, i => i.visible && i.width > 0 && i.objectName !== ""))
                verify(item.mapToItem(view, item.width, 0).x <= data.width + 0.5, item.objectName + " passes the right edge")
            phone.touch = false
            phone.compact = true
        }

        // The offer says its first day in its grey line; another one is chosen once it is added.
        function test_the_first_day_is_said() {
            const offered = [Object.assign({ first: "2027-01-23", first_said: "première fois le 23 janvier" }, root.offered[0]), Object.assign({ first: "", first_said: "" }, root.offered[1])]
            const view = createTemporaryObject(made, root, { model: { today: [], resting: [], stopped: [], offered: offered, today_said: "" } })
            waitForRendering(view)
            compare(find(find(view, "routineOffered_laundry"), "routineOfferSaid").text, "25 min · chaque semaine · première fois le 23 janvier")
            compare(find(find(view, "routineOffered_dishes"), "routineOfferSaid").text, root.offered[1].said, "none when wanted")
        }

        // « Autre jour… »: a day of today or later, read again at each opening.
        function test_the_first_day_is_chosen_once_added() {
            mock.calls = []
            const form = createTemporaryObject(choosing, root, {})
            const day = n => new Date(Date.now() + n * 86400000).toISOString().slice(0, 10)
            form.show("u", "Lessive", day(3))
            tryCompare(form, "opened", true)
            const field = find(form.contentItem, "firstRunDay")
            const main = find(form.footer, "dialogMain")
            compare([form.title, field.date, main.enabled], ["routine-first-title:Lessive", day(3), true])
            for (const wrong of [day(-1), ""]) {
                field.date = wrong
                field.edited()
                verify(!main.enabled, wrong)
            }
            field.date = day(0)
            field.edited()
            mock.later = 1
            main.clicked()
            compare(mock.calls.length, 0, "midnight passed: today is a day past")
            mock.later = 0
            form.show("u", "Lessive", day(5))
            main.clicked()
            compare(mock.calls, [{ what: "turn", uid: "u", turn: "first", value: day(5) }])
            tryCompare(form, "visible", false)
        }

        // « Étaler »: one line, its button, and « Ne plus proposer », which holds.
        function test_the_first_runs_are_spread_when_asked() {
            mock.calls = []
            mock.flags = ({})
            const model = Object.assign({}, root.two, { spread: "15 routines jamais faites tombent le même jour." })
            const view = createTemporaryObject(made, root, { model: root.two })
            waitForRendering(view)
            verify(!find(view, "routinesSpread").visible, "nothing to spread")
            view.model = model
            waitForRendering(view)
            verify(find(view, "routinesSpread").visible)
            find(view, "routinesSpreadDo").clicked()
            compare(mock.calls, [{ what: "spread" }])
            find(view, "routinesSpreadNever").clicked()
            verify(!find(view, "routinesSpread").visible)
            view.model = Object.assign({}, model)
            verify(!find(view, "routinesSpread").visible)
            const again = createTemporaryObject(made, root, { model: model })
            waitForRendering(again)
            verify(!find(again, "routinesSpread").visible, "for good")
        }

        // The panel: two optional things, one button; planned, it is filled in, changed or taken back.
        function test_the_panel_plans_a_run() {
            mock.calls = []
            const form = createTemporaryObject(planning, root, {})
            form.show("w", "Lessive", null)
            tryCompare(form, "opened", true)
            const inside = name => find(form.contentItem, name) || find(form.footer, name)
            compare(inside("planRunPlace").text, "place:w")
            verify(!inside("planRunLimit").visible && !inside("planRunOff").visible)
            inside("planRunNote").text = " T-shirts "
            inside("planRunBy_tomorrow").clicked()
            compare(inside("planRunLimit").text, "limit:" + form.dayAfter(1))
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            compare(mock.calls, [{ what: "turn", uid: "w", turn: "plan", value: { note: "T-shirts", by: form.dayAfter(1) } }])
            tryCompare(form, "visible", false)
            // Planned already.
            form.show("w", "Lessive", { note: "Draps", by: form.dayAfter(5) })
            tryCompare(form, "opened", true)
            compare(inside("planRunNote").text, "Draps")
            verify(inside("planRunBy_day").checked && inside("planRunDay").visible)
            inside("planRunDay").date = form.dayAfter(-1)
            inside("planRunDay").edited()
            verify(!inside("dialogMain").enabled, "no evening past")
            inside("planRunOff").clicked()
            compare(mock.calls[1], { what: "turn", uid: "w", turn: "unplan" })
            tryCompare(form, "visible", false)
            // Kept to the next day: « Ce soir » is that day's.
            const was = form.dayAfter(0)
            form.show("w", "Lessive", null)
            inside("planRunBy_today").clicked()
            form.close()
            mock.later = 1
            form.show("w", "Lessive", null)
            inside("planRunBy_today").clicked()
            verify(form.dayAfter(0) > was)
            compare(inside("planRunLimit").text, "limit:" + form.dayAfter(0))
            mock.later = 2
            inside("dialogMain").clicked()
            compare(mock.calls[2].value.by, form.dayAfter(0), "midnight passed while it was open")
            form.show("w", "Lessive", null)
            inside("planRunBy_tomorrow").clicked()
            const read = form.dayAfter(1)
            mock.later = 3
            inside("dialogMain").clicked()
            compare(mock.calls[3].value.by, read, "« Demain soir », the evening read")
            mock.later = 0
        }

        function test_the_panel_fits_a_phone_data() {
            return [{ tag: "360", width: 360 }, { tag: "412", width: 412 }]
        }
        function test_the_panel_fits_a_phone(data) {
            root.width = data.width
            phone.touch = true
            const form = createTemporaryObject(planning, root, {})
            form.show("w", "Un nom de routine plutôt long pour un téléphone", { note: "T-shirts", by: form.dayAfter(1) })
            tryCompare(form, "opened", true)
            waitForRendering(form.contentItem)
            for (const item of all(form.contentItem, i => i.visible && i.width > 0 && i.objectName !== "").concat(all(form.footer, i => i.visible && i.width > 0 && i.objectName !== "")))
                verify(item.mapToItem(form.contentItem.parent, item.width, 0).x <= form.width + 0.5, item.objectName + " passes the right edge")
            for (const name of ["planRunNote", "planRunBy_none", "planRunBy_day"])
                verify(find(form.contentItem, name).height >= 48, name)
            for (const name of ["planRunOff", "dialogMain", "dialogCancel"])
                verify(find(form.footer, name).height >= 48, name)
            form.close()
            phone.touch = false
            root.width = 412
        }
    }
}
