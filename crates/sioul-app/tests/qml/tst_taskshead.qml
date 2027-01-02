// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The head of Tasks (TasksPage.qml on ViewHead.qml; docs/tasks.md, "The
// head of Tasks"): five tabs, no « Chercher »; « Liste » searches, filters,
// sorts and selects on one line; the doors have the tabs alone; what is
// chosen is the view's one display, shown at once; a kept choice always
// shows. Fiction only, in French, the words read from fr/sioul.ftl. Run by
// tools/qml-test.sh; its pictures, set `pictures` below to a folder (a
// change of your own, not to commit).

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    // Where the pictures go; none when empty.
    readonly property string pictures: ""
    property bool compact: false

    // Sioul's window, with the theme's palette (SioulWindow.qml): the cards stand in it.
    ApplicationWindow {
        id: win

        readonly property var theme: testTheme

        width: 520
        height: 800
        visible: true
        color: testTheme.background
        palette.window: testTheme.background
        palette.windowText: testTheme.text
        palette.base: testTheme.field
        palette.text: testTheme.text
        palette.button: testTheme.button
        palette.buttonText: testTheme.text
        palette.brightText: testTheme.accentText
        palette.dark: testTheme.accent
        palette.mid: testTheme.pressed
        palette.light: testTheme.hover
        palette.midlight: testTheme.line
        palette.highlight: testTheme.selection
        palette.highlightedText: testTheme.text
        palette.placeholderText: testTheme.muted
    }

    Theme {
        id: testTheme

        dark: true
        compact: root.compact
    }

    QtObject {
        id: shell

        property bool compact: root.compact
        property var moment: ({ quiet: false, sleep: false, reason: "work", line: "" })
        property var cardHost: null
        property var cardRef: null
        property string today: "2026-12-18"
        property var asked: []
        function openCard(ref) { shell.asked.push(ref) }
        function showNewMenu(item) { shell.asked.push("new") }
        property var undoShow: null
    }

    QtObject {
        id: mock

        property var words: ({})
        property string status: ""
        property var calls: []
        property var display: ({})
        property var criteria: ({})
        property var lists: [{ id: "dav/home", name: "Maison", on: true, usual: true }, { id: "dav/work", name: "Atelier", on: true, usual: true }]
        property var assignees: [{ id: "alex@example.org", name: "Alex", count: 20 }]
        // The categories in view (`filter_categories`); undefined: an answer without the field.
        property var inView: undefined
        property bool slow: false
        property string tasks: "{}"
        signal linksChanged
        signal porchChanged
        signal routineTaken(string uid, string title, string day, string line)

        function setTaskTurn(uid, what, day) { mock.calls.push({ what: "turn", uid: uid, turn: what, day: day }) }
        function text(key) { return mock.words[key] || key }
        function fill(text, args) {
            let out = text
            for (const name in args)
                out = out.replace(new RegExp("\\{ ?\\$" + name + " ?\\}", "g"), args[name])
            return out
        }
        function textWith(key, name, value) { return mock.fill(mock.text(key), { [name]: value }) }
        function textArgs(key, args) { return mock.fill(mock.text(key), JSON.parse(args)) }
        function textCounted(key, n) {
            if (key === "ui-filters")
                return n > 0 ? "Filtres (" + n + ")" : "Filtres"
            return key === "ui-selected" ? n + " sélectionnés" : mock.fill(mock.text(key), { n: n })
        }

        function row(uid, title, category, due) {
            return { uid: uid, key: "/t/" + uid + ".ics", title: title, status: "needs-action", due: due || "", estimate: "", steps: "", waits: "", stopped: "", list: "", color: null, kind: "", categories: category ? [category] : [], folded: false, fold_line: "", comes_back: "", has_steps: false, read_only: false, pinned: false, pinned_time: "", due_soon: false, done_on: "", set_aside: false, depth: 0 }
        }
        readonly property var groups: [
            { id: "home", title: "Maison", rows: [mock.row("plumber", "Appeler le plombier", "Logement", "Pour ven. 18 déc."), mock.row("lease", "Relire le contrat de location", "Logement", "Pour lun. 21 déc."), mock.row("dump", "Passer à la déchetterie", "", "")] },
            { id: "beds", title: "Association des jardins", rows: [mock.row("site", "Mettre à jour le site de l’association", "Site", ""), mock.row("meeting", "Préparer l’assemblée générale", "Réunions", "Pour sam. 9 janv.")] }
        ]
        function tell() {
            mock.tasks = JSON.stringify({
                view: {}, display: mock.display, criteria: mock.criteria,
                kinds: [{ id: "call", label: "Appel" }, { id: "form", label: "Formulaire" }], categories: ["Logement", "Réunions", "Site"], filter_categories: mock.inView, assignees: mock.assignees, not_yours: 20, weather: "clear",
                now: { weather: "clear", office_note: "", tied_note: "", weather_note: "", now: null, why: [], picked: "", then: null, others: [], started: [], wip: "", empty: "", loops: [], done_week: [], joy: [], rest: null },
                list: { groups: mock.display.categories && mock.display.categories.indexOf("Disparue") >= 0 ? [] : mock.groups },
                board: { columns: [], wip: "" }, timeline: { rows: [], days: [] },
                lists: [{ id: "dav/home", name: "Maison", color: null, pending: false, tasks: true }],
                projects: [{ id: "home", title: "Maison" }, { id: "beds", title: "Association des jardins" }],
                no_list: false, quiet: false, first_step: "", first_step_task: "", budget: "", free: [],
                agendas: { chosen: false, groups: [] }, agendas_full: { chosen: false, groups: [{ key: "yours:", title: "Les vôtres", agendas: mock.lists }] }, steady: false
            })
        }
        function setViewDisplay(view, text) {
            mock.calls.push({ what: "display", view: view, display: JSON.parse(text) })
            if (view !== "tasks")
                return
            mock.display = JSON.parse(text)
            if (!mock.slow)
                mock.tell()
        }
        function setTaskCriteria(text) {
            mock.calls.push({ what: "criteria", criteria: JSON.parse(text) })
            mock.criteria = JSON.parse(text)
            if (!mock.slow)
                mock.tell()
        }
        function searchTasksInView(words) { mock.calls.push({ what: "search", words: words }) }
        function turnAgendasByHand(ids, on) {
            mock.calls.push({ what: "lists", ids: JSON.parse(ids), on: on })
            mock.lists = mock.lists.map(l => JSON.parse(ids).indexOf(l.id) >= 0 ? Object.assign({}, l, { on: on }) : l)
            mock.tell()
            return ""
        }
        function changeThings(things, change) {
            mock.calls.push({ what: "batch", things: JSON.parse(things).map(t => t.uid), change: JSON.parse(change) })
            return JSON.stringify({ said: "Fait.", left: [{ line: "Relire le contrat : en lecture seule" }] })
        }
        function stopped() { return "null" }
        function forgetNewTasks() {}
        function showTasksAnyway(on) {}
        function foldTask(uid, open) {}
        function setTaskStatus(uid, status) { return "" }
        function refreshLists() {}
        function agendasSetup() { return "{}" }
        function household() { return "{}" }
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

    function all(item, test, into) {
        const found = into || []
        if (!item)
            return found
        if (test(item) && found.indexOf(item) < 0)
            found.push(item)
        for (const kid of item.children || [])
            root.all(kid, test, found)
        return found
    }

    TestCase {
        name: "TasksHead"
        when: windowShown

        function initTestCase() {
            const file = new XMLHttpRequest()
            file.open("GET", Qt.resolvedUrl("../../../sioul-core/locales/fr/sioul.ftl"), false)
            file.send()
            const words = {}
            for (const line of file.responseText.split("\n")) {
                const said = /^([a-z][a-z0-9-]*) = (.+)$/.exec(line)
                if (said)
                    words[said[1]] = said[2]
            }
            verify(Object.keys(words).length > 1000, "the French words read")
            words["qt-locale"] = "fr_FR"
            mock.words = words
        }

        function init() {
            mock.calls = []
            mock.display = {}
            mock.criteria = {}
            mock.inView = undefined
            mock.lists = [{ id: "dav/home", name: "Maison", on: true, usual: true }, { id: "dav/work", name: "Atelier", on: true, usual: true }]
            mock.slow = false
            mock.status = ""
            mock.tell()
            shell.asked = []
            root.compact = false
            win.width = 1384
            win.height = 640
        }

        function open(mode) {
            const page = createTemporaryObject(pageComponent, win.contentItem)
            page.mode = mode
            waitForRendering(page)
            wait(30)
            return page
        }
        function named(item, name) { return root.all(item, i => i.objectName === name && i.visible)[0] || null }
        // A part of the popup now open.
        function popup(name) { return root.all(win.Overlay.overlay, i => i.objectName === name)[0] || null }
        function last(what) { return mock.calls.filter(c => c.what === what).pop() }
        function save(name) {
            if (root.pictures === "")
                return
            wait(150)
            grabImage(win.contentItem.parent).save(root.pictures + "/" + name + ".png")
        }

        // Six tabs, « Routines » the third (chores-routines R5), none to search; the doors have
        // their tabs' line alone, « Pas à pas » in ⋮ until its sequences become routines (R7).
        function test_six_tabs_and_the_doors() {
            const page = open("now")
            const tabs = named(page, "taskModes")
            compare(tabs.model.map(t => t.text), ["Maintenant", "La journée", "Routines", "Liste", "Tableau", "Gantt"])
            verify(!named(page, "viewHeadToolsLine"), "a door: no line of tools")
            verify(named(page, "taskRoutines") === null, "« Pas à pas » left the head")
            compare(root.all(page, i => ["taskNew", "taskNewList", "tasksSelect", "agendaFilter"].indexOf(i.objectName) >= 0).length, 0, "« Nouvelle tâche » and its neighbours are gone")
            save("tasks-now")
        }

        // The tab « Routines » (chores-routines R5): the search, its own État (« À faire » and « Au
        // repos » at rest, kept as the view "routines"), « Liste »'s Domaine and Catégorie; none of
        // the other filters; « Tout montrer » takes its states back to the usual two.
        // Back after a link (LinkTrail.qml): the tab and the project as they were left.
        function test_back_gives_the_tab_again() {
            const page = open("now")
            page.mode = "day"
            const left = page.keptState()
            page.showProject("home", "board")
            tryCompare(page, "projectFilter", "home")
            page.restoreState(left)
            tryCompare(page, "projectFilter", "")
            compare(page.mode, "day")
            // A page just made, its filters not read yet: none is written over.
            mock.calls = []
            page.tasksText = ""
            page.restoreState(Object.assign({}, left, { project: "home" }))
            verify(!mock.calls.some(c => c.what === "display"))
        }

        function test_the_routines_line() {
            const page = open("routines")
            verify(named(page, "viewSearch") !== null, "the search")
            const states = named(page, "routineStates")
            verify(states !== null)
            compare(states.said, ["routine-state-today", "routine-state-resting"].map(k => mock.text(k)).join(" · "))
            verify(named(page, "filter:areas") !== null && named(page, "filter:category") !== null, "« Liste »'s domain and category")
            for (const kind of ["project", "lists", "person"])
                verify(named(page, "filter:" + kind) === null, kind + " is « Liste »'s alone")
            verify(named(page, "taskMore") === null && named(page, "sort") === null)
            compare(root.all(page, i => i.objectName === "filter:state" && i.visible).length, 1, "one État, the routines' own")
            page.chooseRoutineStates(["today", "stopped"])
            compare(last("display").view, "routines")
            compare(last("display").display.states, ["today", "stopped"])
            compare(page.routineStates, ["today", "stopped"])
            verify(page.filtersSet > 0 || named(page, "tasksHead").filtersSet > 0, "a departure from the usual: « Tout montrer »")
            page.showAll()
            compare(last("display").view, "routines")
            compare(last("display").display.states, null, "the usual two: not said")
            compare(page.routineStates, ["today", "resting"])
            save("tasks-routines")
        }

        // « Nouvelle routine », by a finger on a phone, the suggestions in sight or not, and
        // « Nouveau » ▸ « Routine »: the card of one of your own opens each time.
        function test_a_new_routine_opens_its_card_data() {
            return [{ tag: "the suggestions in sight", resting: [] }, { tag: "folded", resting: [{ uid: "w", title: "Lessive", word: "quand je veux", play: null }] }]
        }
        function test_a_new_routine_opens_its_card(data) {
            root.compact = true
            win.width = 412
            win.height = 800
            let started = 0
            shell.cardHost = { open: false, leaveTask: () => {}, startNewRoutine: () => { started += 1; return "" } }
            const tasks = JSON.parse(mock.tasks)
            tasks.routines = { today: [], resting: data.resting, stopped: [], today_said: "", offered: [{ id: "laundry", title: "Lessive", group: "Linge", said: "25 min" }] }
            mock.tasks = JSON.stringify(tasks)
            const page = open("routines")
            const button = named(page, "routinesNew")
            const touch = touchEvent(button)
            touch.press(0, button, button.width / 2, button.height / 2).commit()
            touch.release(0, button, button.width / 2, button.height / 2).commit()
            tryVerify(() => started === 1, 1000, "its card")
            tryVerify(() => named(page, "routineOffered_laundry") !== null, 1000, "the suggestions behind it")
            page.mode = "now"
            page.startRoutine()
            compare(page.mode, "routines")
            compare(started, 2, "from « Nouveau » too")
            shell.cardHost = null
        }

        // A suggested routine added: « Autre jour… » waits beside Undo, opens its first day, and sends the day chosen.
        function test_a_routine_added_offers_another_first_day() {
            open("routines")
            const line = "« Changer les draps » ajoutée, première fois samedi 9 janvier."
            mock.routineTaken("sheets", "Changer les draps", "2099-01-09", line)
            compare([shell.undoShow.line, shell.undoShow.words], [line, mock.text("routine-first-other")])
            shell.undoShow.show()
            tryVerify(() => popup("firstRunDay") !== null && popup("firstRunDay").visible)
            const field = popup("firstRunDay")
            const choose = popup("dialogMain")
            compare([field.date, choose.enabled], ["2099-01-09", true])
            field.date = "2020-01-01"
            field.edited()
            verify(!choose.enabled, "a day past is not chosen")
            field.date = "2099-01-12"
            field.edited()
            verify(choose.enabled)
            choose.clicked()
            compare(last("turn"), { what: "turn", uid: "sheets", turn: "first", day: "2099-01-12" })
            shell.undoShow = null
        }

        // A routine taken, the offer is folded: the head's search brings what it finds into sight.
        function test_the_search_unfolds_what_is_offered() {
            root.compact = true
            win.width = 412
            win.height = 800
            const tasks = JSON.parse(mock.tasks)
            tasks.routines = { today: [], resting: [{ uid: "w", title: "Arroser", word: "quand je veux", play: null }], stopped: [], today_said: "", offered: [{ id: "hand-laundry", title: "Lessive à la main", group: "Linge", said: "25 min" }] }
            mock.tasks = JSON.stringify(tasks)
            const page = open("routines")
            verify(named(page, "routineOffered_hand-laundry") === null, "folded")
            page.search("main")
            tryVerify(() => named(page, "routineOffered_hand-laundry") !== null, 1000, "in sight")
        }

        // Review 23 R23-9: « Ménage » unticked holds (three domains kept), the four ticked are the
        // usual state (nothing kept).
        function test_household_unticked_holds() {
            const page = open("list")
            const drop = root.all(page, i => i.objectName === "taskAreas")[0]
            drop.ticked("work+admin+leisure")
            compare(last("display").display.areas, ["work", "admin", "leisure"], "« Ménage » left out, kept so")
            drop.ticked("work+admin+household+leisure")
            compare(last("display").display.areas, null, "every domain: the usual state")
        }

        // One line of tools, in the paradigm's order, the list at 148 points under the page's top.
        function test_the_list_s_line() {
            const page = open("list")
            const kinds = ["state", "areas", "category", "project", "lists", "person", "more"]
            const drops = kinds.map(k => named(page, "filter:" + k))
            verify(!named(page, "tasksHead").folded, "every filter in sight at a computer's width, none behind « Filtres »")
            verify(drops.every(d => d !== null), kinds.filter((k, i) => drops[i] === null).join())
            const search = named(page, "viewSearch"), sort = named(page, "sort")
            const xs = [search].concat(drops).concat([sort]).map(i => i.mapToItem(page, 0, 0).x)
            for (let i = 1; i < xs.length; ++i)
                verify(xs[i] > xs[i - 1], "in order: " + xs)
            const ys = [search].concat(drops).concat([sort]).map(i => Math.round(i.mapToItem(page, 0, i.height / 2).y))
            verify(ys.every(y => y === ys[0]), "on one line: " + ys)
            compare(drops.map(d => d.text), ["À faire · Commencée", "Domaine", "Catégorie", "Projet", "Listes", "Moi", "Plus de critères…"])
            compare(sort.text, "Par projet")
            for (const item of [search].concat(drops).concat([sort]))
                verify(item.mapToItem(page, item.width, 0).x <= page.width, "within the page: " + item.objectName)
            verify(named(page, "viewMore") && !named(page, "viewShowAll"))
            save("tasks-list")
            page.mode = "board"
            wait(30)
            verify(!named(page, "sort"), "the board has its own order")
            verify(named(page, "filter:areas"))
            save("tasks-board")
        }

        // Every Tasks view follows « Liste »'s filters (decided on 22 December 2026, 16o):
        // Tableau and Gantt show État too, the same display as « Liste », and a state ticked
        // there is the one they ask; the doors have none of it.
        function test_the_board_and_the_gantt_follow_the_list_s_filters() {
            const page = open("list")
            page.choose({ states: ["completed"], categories: ["Logement"] })
            for (const mode of ["board", "timeline"]) {
                page.mode = mode
                wait(30)
                const state = named(page, "filter:state")
                verify(state !== null, mode + ": État in its head")
                compare(state.text, mock.text("batch-task-status-completed"), mode + ": the state ticked in « Liste »")
                compare(named(page, "filter:category").text, "Logement", mode)
                verify(named(page, "viewShowAll") !== null || named(page, "viewFilters") !== null, mode + ": « Tout montrer » offered")
            }
            compare(last("display").display.states, ["completed"], "one display for the three")
            // Review-3 T4: État not said, Tableau and Gantt draw every state, and say so; « Liste » its usual two.
            page.mode = "list"
            wait(30)
            page.choose({ states: ["needs-action", "in-process"], categories: [] })
            compare(last("display").display.states, null, "the list's usual two: not said")
            for (const mode of ["board", "timeline"]) {
                page.mode = mode
                wait(30)
                compare(named(page, "filter:state").text, mock.text("view-filter-all"), mode + ": every state, as drawn")
            }
            page.mode = "list"
            wait(30)
            compare(named(page, "filter:state").text, [mock.text("batch-task-status-needs-action"), mock.text("batch-task-status-in-process")].join(" · "), "« Liste »: its usual two")
            // Review-4 N10: the usual two ticked on Tableau are said, and Tableau shows them; every
            // state ticked there is its rest again.
            page.mode = "board"
            wait(30)
            page.choose({ states: ["in-process", "needs-action"] })
            compare(last("display").display.states, ["in-process", "needs-action"], "said on the board")
            wait(30)
            compare(named(page, "filter:state").text, [mock.text("batch-task-status-needs-action"), mock.text("batch-task-status-in-process")].join(" · "), "the board: the two ticked")
            page.choose({ states: page.allStates })
            compare(last("display").display.states, null, "every state on the board: not said")
            wait(30)
            compare(named(page, "filter:state").text, mock.text("view-filter-all"), "the board: every state")
            page.mode = "now"
            wait(30)
            verify(!named(page, "filter:state") && !named(page, "viewHeadToolsLine"), "a door follows none of it")
        }

        // Each choice is the view's one display, shown at once, whatever the views still say.
        function test_a_choice_shows_at_once_and_is_kept() {
            const page = open("list")
            mock.slow = true
            named(page, "filter:state").clicked()
            wait(20)
            save("tasks-state")
            const done = popup("filter:state:completed")
            done.checked = true
            done.toggled()
            compare(last("display").view, "tasks")
            compare(last("display").display.states, ["needs-action", "in-process", "completed"])
            compare(page.display.states.length, 3, "before the views are made again")
            mock.tell()
            compare(page.held, null, "then theirs")
            popup("filter:state:completed").checked = false
            popup("filter:state:completed").toggled()
            compare(last("display").display.states, null, "the usual states are not kept as a choice")
            mock.slow = false
            mock.tell()
            page.choose({ areas: ["work"] })
            compare(named(page, "filter:areas").text, "Travail")
            compare(page.display.areas, ["work"])
            page.choose({ categories: ["Logement", "none"], sort: "due" })
            compare(named(page, "filter:category").text, "Logement · Sans catégorie")
            compare(named(page, "sort").text, "Par date demandée")
            verify(named(page, "viewShowAll") !== null || named(page, "viewFilters") !== null)
            page.showAll()
            compare([page.display.areas, page.display.categories.length, page.display.sort], [null, 0, "due"], "the order stays: it hides nothing")
        }

        // A kept category no task has any more, a kept person: shown, never « Catégorie » while it filters.
        // The category filter offers the categories of the tasks in view alone (decided 14 December
        // 2026): a list someone shares, unticked, takes its categories out of the choices; a task's
        // card and the batch bar keep every list's (`categories`).
        function test_the_category_filter_offers_what_is_in_view() {
            mock.inView = ["Logement"]
            mock.tell()
            const page = open("list")
            const drop = named(page, "tasksCategoryFilter")
            verify(drop !== null)
            compare(JSON.stringify(drop.options.map(o => o.id)), JSON.stringify(["Logement", "none"]))
            mock.inView = undefined
            mock.tell()
            tryVerify(() => drop.options.length === 4, 1000, "without the field, every list's (an older answer)")
        }

        function test_a_kept_choice_always_shows() {
            mock.display = { categories: ["Disparue"], own: "sam@example.org" }
            mock.tell()
            const page = open("list")
            compare(named(page, "filter:category").text, "Disparue")
            compare(named(page, "filter:person").text, "sam@example.org")
            verify(named(page, "tasksNoneFound") !== null, "nothing for it: said")
            page.showAll()
            tryVerify(() => named(page, "tasksNoneFound") === null)
            compare(named(page, "filter:person").text, "Moi")
        }

        // The lists are the one filter of every view; the others' count is in the menu alone.
        function test_the_lists_and_the_people() {
            const page = open("list")
            named(page, "filter:lists").clicked()
            wait(20)
            const work = popup("filter:lists:dav/work")
            work.checked = false
            work.toggled()
            compare(last("lists"), { what: "lists", ids: ["dav/work"], on: false })
            tryCompare(named(page, "filter:lists"), "text", "Maison")
            verify(popup("filter:lists:manage") !== null, "« Gérer… » adds one")
            win.Overlay.overlay.forceActiveFocus()
            named(page, "filter:person").clicked()
            wait(20)
            compare(popup("filter:person:alex@example.org").text, "Alex · 20")
            popup("filter:person:alex@example.org").clicked()
            compare(last("display").display.own, "alex@example.org")
            compare(named(page, "filter:person").text, "Alex")
        }

        // « Personne » (TODO 16h): the tasks that name nobody, one value of the same drop-down,
        // between the people and « Tout le monde sauf moi »; kept, it says itself.
        function test_the_tasks_of_nobody() {
            const page = open("list")
            named(page, "filter:person").clicked()
            wait(20)
            const nobody = popup("filter:person:none")
            verify(nobody !== null, "offered")
            compare(nobody.text, "Personne")
            verify(popup("filter:person:alex@example.org").y < nobody.y && nobody.y < popup("filter:person:others").y, "after the people, before the others")
            nobody.clicked()
            compare(last("display").display.own, "none")
            compare(named(page, "filter:person").text, "Personne")
            page.showAll()
            tryCompare(named(page, "filter:person"), "text", "Moi")
        }

        // « Sans catégorie » and « Sans projet » (TODO 16h), each one value of its drop-down.
        function test_the_tasks_of_no_category_and_no_project() {
            const page = open("list")
            named(page, "filter:category").clicked()
            wait(20)
            compare(popup("filter:category:none").text, "Sans catégorie")
            win.Overlay.overlay.forceActiveFocus()
            page.choose({ categories: ["none"] })
            compare(named(page, "filter:category").text, "Sans catégorie")
            named(page, "filter:project").clicked()
            wait(20)
            compare(popup("filter:project:none").text, "Sans projet")
            popup("filter:project:none").clicked()
            compare(last("display").display.project, "none")
            compare(named(page, "filter:project").text, "Sans projet")
        }

        // 16t/16v (the owner's rule of 22 December 2026): a filter's drop-down holds boxes to
        // tick, radio buttons where its values exclude each other, never a menu of buttons;
        // categories never exclude each other: two ticked ask for both, and the list keeps every
        // task that has either (`taskview::Filter::wants`, its test `the_head_s_filters`).
        function test_a_filter_holds_boxes_and_two_categories_show_both() {
            const page = open("list")
            const lines = (kind, type) => {
                named(page, "filter:" + kind).clicked()
                wait(20)
                const found = root.all(win.Overlay.overlay, i => i.visible && i.objectName.startsWith("filter:" + kind + ":") && i.objectName !== "filter:" + kind + ":all" && i.objectName !== "filter:" + kind + ":manage")
                verify(found.length > 1, kind + ": its values listed")
                for (const line of found)
                    verify(line instanceof type, kind + ": " + line.objectName + " is a " + (type === CheckBox ? "box to tick" : "radio button"))
                // Pressed again: closed.
                named(page, "filter:" + kind).clicked()
                return found
            }
            lines("state", CheckBox)
            lines("category", CheckBox)
            lines("project", RadioButton)
            lines("person", RadioButton)
            // Two categories ticked: both asked, never one in place of the other.
            page.choose({ categories: ["Logement"] })
            // Closed a moment ago: a new press opens it past 300 ms.
            wait(320)
            named(page, "filter:category").clicked()
            wait(20)
            mouseClick(popup("filter:category:Réunions"))
            compare(last("display").display.categories, ["Logement", "Réunions"], "the two, together")
            verify(popup("filter:category:Logement").checked && popup("filter:category:Réunions").checked)
            win.Overlay.overlay.forceActiveFocus()
        }

        // The rarer criteria, counted on their button; half a day typed asks nothing.
        function test_the_rarer_criteria() {
            const page = open("list")
            named(page, "filter:more").clicked()
            wait(20)
            save("tasks-more")
            const kind = popup("taskKindFilter")
            compare(kind.model, ["Tous les types", "Sans type", "Appel", "Formulaire"])
            kind.activated(2)
            compare(last("criteria").criteria.kind, "call")
            const from = popup("taskDays:from")
            from.date = "2026-12-1_"
            from.edited()
            compare(mock.calls.filter(c => c.what === "criteria").length, 1)
            from.date = "2026-12-18"
            from.edited()
            compare([last("criteria").criteria.kind, last("criteria").criteria.from], ["call", "2026-12-18"])
            verify(named(page, "filter:more").text.indexOf("(2)") > 0, named(page, "filter:more").text)
            // « Date passée » (15ed): kept with the view's display, given back by « Tout montrer ».
            const passed = popup("taskPassedFilter")
            compare(passed.model, ["shown", "hidden", "only"].map(w => mock.text("view-filter-passed-" + w)))
            passed.activated(2)
            compare(last("display").display.passed, "only")
            compare(passed.currentIndex, 2)
            verify(named(page, "filter:more").text.indexOf("(3)") > 0, named(page, "filter:more").text)
            page.showAll()
            compare(last("display").display.passed, "")
        }

        // Words ask once typing pauses.
        function test_words_ask_after_a_pause() {
            const page = open("list")
            const field = named(page, "viewSearch")
            for (const typed of ["p", "pl", "plo"]) {
                field.text = typed
                field.textEdited()
            }
            compare(mock.calls.length, 0)
            tryVerify(() => mock.calls.length === 1)
            compare(mock.calls[0], { what: "search", words: "plo" })
        }

        // ⋮ ▸ « Sélectionner », then the acts in the tools' place, at the same height.
        function test_the_selection_takes_the_tools_place() {
            const page = open("list")
            const tools = named(page, "viewHeadToolsLine")
            const before = tools.mapToItem(page, 0, tools.height).y
            page.selecting = true
            page.pick("plumber", false)
            page.pick("lease", false)
            wait(30)
            verify(named(page, "viewSelectionBar") !== null && named(page, "viewSearch") === null)
            compare(tools.mapToItem(page, 0, tools.height).y, before, "the list does not move")
            const bar = named(page, "viewSelectionBar")
            for (const act of ["batchStatus", "batchProject", "batchCategory", "batchDone", "batchDelete"]) {
                const button = named(page, act)
                verify(button !== null && button.mapToItem(bar, button.width, 0).x <= bar.width + 0.5, act)
            }
            verify(named(page, "batchArea") !== null, "« Domaine » for every task picked (M3)")
            save("tasks-selection")
            named(page, "batchDone").clicked()
            compare(last("batch"), { what: "batch", things: ["plumber", "lease"], change: { status: "completed" } })
            compare(page.pickedList.length, 0, "let go")
            verify(mock.status.indexOf("en lecture seule") > 0, "what was left out is said: " + mock.status)
        }

        // A task's word in one gesture from its row's menu (a right click, a long press): the batch's
        // act on it alone, so with its Undo; the word it has already writes nothing.
        function test_a_row_s_menu_says_how_important_it_is() {
            const page = open("list")
            const choose = (rowName, word) => {
                const row = root.all(page, i => i.task !== undefined && i.task !== null && i.task.uid === rowName && typeof i.menu === "function" && i.visible)[0]
                verify(row !== undefined, "its row")
                row.menu(row.task)
                tryVerify(() => popup("taskImportanceMenu") !== null || root.all(win.Overlay.overlay, i => i.subMenu && i.subMenu.objectName === "taskImportanceMenu").length > 0)
                const line = root.all(win.Overlay.overlay, i => i.subMenu && i.subMenu.objectName === "taskImportanceMenu")[0]
                compare(line.text, "Importance")
                line.subMenu.open()
                tryVerify(() => popup("taskImportance:" + word) !== null)
                const items = ["important", "normal", "can-wait"].map(w => popup("taskImportance:" + w))
                compare(items.map(i => i.text), ["Importante", "Normale", "Peut attendre"])
                const ticked = items.filter(i => i.checked).map(i => i.text)
                popup("taskImportance:" + word).triggered()
                line.subMenu.close()
                line.menu.close()
                wait(20)
                return ticked
            }
            compare(choose("plumber", "can-wait"), ["Normale"])
            compare(last("batch"), { what: "batch", things: ["plumber"], change: { importance: "can-wait" } })
            mock.calls = []
            choose("plumber", "normal")
            compare(last("batch"), undefined, "its own word again: nothing written")
        }

        // Several picked: one word for them all.
        function test_a_word_for_every_task_picked() {
            const page = open("list")
            page.selecting = true
            page.pick("plumber", false)
            page.pick("lease", false)
            wait(30)
            verify(named(page, "batchImportance") === null, "in ⋮ alone: the others keep their words")
            named(page, "batchMore").clicked()
            tryVerify(() => popup("more:batchImportance") !== null)
            const line = popup("more:batchImportance")
            verify(line.visible && line.enabled)
            verify(line.text.indexOf("Importance") === 0, line.text)
            line.triggered()
            tryVerify(() => popup("batchImportance:important") !== null)
            popup("batchImportance:important").triggered()
            compare(last("batch"), { what: "batch", things: ["plumber", "lease"], change: { importance: "important" } })
        }

        // A row's mark: a shape and its word, for « Importante » and « Peut attendre » alone.
        function test_a_row_s_mark_has_a_word() {
            const rows = mock.groups[0].rows, before = rows.map(r => Object.assign({}, r))
            try {
                Object.assign(rows[0], { importance: "important", importance_said: "Importante" })
                Object.assign(rows[1], { importance: "can-wait", importance_said: "Peut attendre" })
                Object.assign(rows[2], { importance: "important", importance_said: "" })
                mock.tell()
                const page = open("list")
                const marks = root.all(page, i => i.objectName === "taskRowImportance" && i.visible)
                compare(marks.map(m => [m.iconName, m.tip]), [["mail-flag", "Importante"], ["list-remove", "Peut attendre"]])
                const said = root.all(page, i => i.task !== undefined && i.task !== null && i.Accessible.description === "Peut attendre").map(i => i.task.uid)
                verify(said.indexOf("lease") >= 0, "screen readers have the word")
            } finally {
                rows.forEach((r, i) => { r.importance = before[i].importance || "normal"; r.importance_said = "" })
            }
        }

        // A phone: the search, « Filtres », + and ⋮; nothing wider than the screen, and the
        // selection's acts that do not fit in words behind ⋮.
        function test_on_a_phone() {
            root.compact = true
            win.width = 412
            win.height = 891
            mock.display = { areas: ["work"] }
            mock.tell()
            const page = open("list")
            const button = named(page, "viewFilters")
            compare(button.text, "Filtres (1)")
            for (const name of ["viewSearch", "viewFilters", "viewNew", "viewMore"]) {
                const item = named(page, name)
                verify(item !== null && item.mapToItem(page, item.width, 0).x <= 412.5, name)
            }
            verify(named(page, "taskRoutines") === null, "in ⋮: the tabs take the line")
            const tabs = named(page, "taskModes")
            verify(tabs.width > 300, "the tabs: " + tabs.width)
            save("tasks-phone")
            button.clicked()
            wait(60)
            verify(popup("filter:state") !== null && popup("filter:state").visible)
            save("tasks-phone-filters")
            page.pick("plumber", false)
            wait(30)
            const more = named(page, "batchMore")
            verify(more !== null && named(page, "batchDone") !== null && named(page, "batchDelete") === null)
            verify(more.mapToItem(page, more.width, 0).x <= 412.5, "within the screen")
        }

        // A project's page opens its tasks: the one display again.
        function test_one_project_s_tasks() {
            const page = open("now")
            page.showProject("beds", "list")
            compare([page.mode, page.projectFilter, last("display").display.project], ["list", "beds", "beds"])
            compare(named(page, "filter:project").text, "Association des jardins")
        }
    }
}
