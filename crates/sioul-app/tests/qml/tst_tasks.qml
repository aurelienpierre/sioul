// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Tasks page asleep (TasksPage.qml; docs/areas.md, "Calm views and full
// views"), on a stand-in for Sioul: the rest cover lies over Now alone, the
// tab row above it in reach and enabled; List shows its tasks, nothing over
// it; back on Now, the cover again. Fiction only. Run by tools/qml-test.sh.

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
        // What was said of where the person is, in order.
        property var placesSaid: []
        function sayPlace(place) { mock.placesSaid = mock.placesSaid.concat([place]) }

        readonly property var row: ({ uid: "figures", title: "Quarterly figures", status: "needs-action", due: "", estimate: "", steps: "", waits: "", stopped: "", list: "Work", color: null, kind: "", folded: false, fold_line: "", comes_back: "", has_steps: false, read_only: false, pinned: false, pinned_time: "", due_soon: false, done_on: "", set_aside: false, depth: 0 })
        property string tasks: mock.fresh
        readonly property string fresh: JSON.stringify({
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
            quiet: true,
            first_step: "",
            first_step_task: "",
            budget: "",
            free: [],
            agendas: { chosen: false, groups: [] },
            agendas_full: { chosen: false, groups: [] }
        })

        // How the page was left on this device (`viewText`): its tab, kept between starts.
        property var texts: ({})
        function viewText(name) { return mock.texts[name] || "" }
        function setViewText(name, value) {
            const next = Object.assign({}, mock.texts)
            next[name] = value
            mock.texts = next
        }
        function text(key) { return key }
        function textWith(key, name, value) { return key + ": " + value }
        function textArgs(key, args) { return key }
        function textCounted(key, n) { return key }
        function stopped() { return "null" }
        function forgetNewTasks() {}
        function showTasksAnyway(on) {}
        function showTasks(by, done, query, project) {}
        function foldTask(uid, open) {}
        // What Now's card asks (the light cards' Put off…): recorded.
        property var asked: []
        function setTaskStatus(uid, status) {
            mock.asked = mock.asked.concat(["status " + uid + " " + status])
            return ""
        }
        function notNow(uid) { mock.asked = mock.asked.concat(["notNow " + uid]) }
        function notToday(uid) { mock.asked = mock.asked.concat(["notToday " + uid]) }
        function resumeNow(uid) { mock.asked = mock.asked.concat(["resumeNow " + uid]) }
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
        // Held (`holdActs`): answered by the test with the token kept (`actTokens`).
        property bool holdActs: false
        property var actTokens: []
        function agendaAct(token, act, json) {
            mock.made = mock.made.concat([JSON.parse(json)])
            mock.actTokens = mock.actTokens.concat([token])
            if (mock.holdActs)
                return
            Qt.callLater(() => mock.thingWritten(token, JSON.stringify({ kind: "agenda", act: act, place: "dav/errands", problem: "" })))
        }
        function household() { return "{}" }
    }

    QtObject {
        id: shell

        property var moment: ({ quiet: true, sleep: true, reason: "sleep", line: "Sleep: nothing disturbs until 07:00." })
        property var cardHost: null
        property var cardRef: null
        property string today: "2099-01-05"
        property var opened: []
        function openCard(ref) {}
        function openThing(item) { shell.opened = shell.opened.concat([item]) }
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
        name: "TasksAsleep"
        when: windowShown

        // Each test opens the page as on a first start: no tab kept from the one before.
        function init() {
            mock.texts = {}
        }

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

        // A tab of the row by its name (Tabs.qml: `taskModes:<view>`), shown.
        function tab(page, view) {
            return all(page, i => i.objectName === "taskModes:" + view && i.visible)[0] || null
        }

        // No line types a task (30 November 2026: a task is made in its form, its domain and
        // list first): asleep, the page holds no field above the cover, nor on it; « Nouveau » makes
        // one, never the page's head (18 December 2026).
        // The last view this device kept (lastview.rs: the lists as last shown, marked `kept`)
        // shows at once and acts at once (each act names its task by its UID); the fresh lists replace it.
        function test_the_last_view_kept_acts_at_once() {
            const kept = JSON.parse(mock.fresh)
            kept.kept = true
            mock.tasks = JSON.stringify(kept)
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            verify(page.kept, "the last view kept")
            compare(tab(page, "routines").enabled, true, "it acts")
            mock.tasks = mock.fresh
            waitForRendering(page)
            verify(!page.kept, "the fresh lists")
            compare(tab(page, "routines").enabled, true, "and acts")
        }

        // The tab this device showed last given back at the start, each tab chosen kept.
        function test_the_tab_left_is_given_back() {
            mock.texts = { "tasks-mode": "list" }
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            compare(page.mode, "list", "given back")
            page.mode = "board"
            compare(mock.texts["tasks-mode"], "board", "kept")
            mock.texts = {}
        }

        // Let go after a while unseen (PageKeeper.qml), Tasks made again gives back the
        // selection (the rows picked, Select on) and its parts unfolded; asked then to let the
        // selection go, it does.
        function test_tasks_made_again_give_back_the_selection() {
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            page.selecting = true
            page.picked = { "uid-1": { uid: "uid-1", title: "Call the plumber" } }
            page.doneShown = true
            const state = page.keptState()
            const again = createTemporaryObject(pageComponent, root)
            again.restoreState(JSON.parse(JSON.stringify(state)))
            compare([again.selecting, again.choosing, again.pickedList.length, again.doneShown], [true, true, 1, true])
            compare(again.pickedList[0].uid, "uid-1")
            again.picked = ({})
            again.selecting = false
            verify(!again.choosing, "let go when asked")
        }

        function test_no_line_types_a_task() {
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            compare(all(page, i => i.objectName === "taskCaptureLine").length, 0, "no line")
            const cover = all(page, i => i.objectName === "tasksRest")[0]
            compare(all(cover, i => i.placeholderText !== undefined).length, 0, "the cover holds no field")
            compare(all(page, i => i.objectName === "taskNew").length, 0, "nor « Nouvelle tâche » in the head")
        }

        // A timer on any task, at any hour, from the full views: the row's menu offers Start,
        // here on a leisure task, asleep, in List (time for every area: the owner's word).
        function test_a_row_s_menu_starts_a_timer_at_any_hour() {
            mock.started = []
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            mouseClick(all(page, i => i.objectName === "taskModes:list")[0])
            tryVerify(() => all(page, i => i.task !== undefined && i.task !== null && i.task.uid === "figures" && i.visible).length > 0, 2000)
            const row = all(page, i => i.task !== undefined && i.task !== null && i.task.uid === "figures" && i.visible)[0]
            row.menu(row.task)
            tryVerify(() => all(page.Overlay.overlay, o => o.subMenu !== undefined && o.subMenu !== null && o.subMenu.objectName === "taskStartMenu").length === 1, 2000, "Start in the row's menu")
            const start = all(page.Overlay.overlay, o => o.subMenu !== undefined && o.subMenu !== null && o.subMenu.objectName === "taskStartMenu")[0]
            verify(start.enabled, "offered asleep")
            const twentyFive = start.subMenu.itemAt(2)
            compare(twentyFive.objectName, "taskStart:25")
            twentyFive.triggered()
            compare(mock.started, ["figures 25"])
        }

        // No list at all yet: the Agenda's form for a new agenda in the page, for tasks alone, a
        // server first, nothing to cancel (review m6, item 5; « Listes » ▸ « Gérer… » adds one later).
        function test_the_first_list_is_made_in_the_page() {
            mock.made = []
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            page.tasksText = JSON.stringify(Object.assign(JSON.parse(mock.tasks), { no_list: true }))
            const first = all(page, i => i.objectName === "taskFirstList")[0]
            tryVerify(() => first.visible, 2000, "the first list's form")
            const form = all(first, o => o.tasksOnly !== undefined)[0]
            verify(form.tasksOnly && !all(first, o => o.objectName === "agendaNewKeep")[0].visible)
            compare(all(first, o => o.objectName === "agendaNewAccount")[0].currentText, "you@example.org", "a server first: never this device by itself")
            all(first, o => o.objectName === "agendaNewName")[0].text = "Errands"
            all(first, o => o.objectName === "agendaNewMake")[0].clicked()
            compare(mock.made.length, 1)
            compare([mock.made[0].events, mock.made[0].tasks, mock.made[0].account], [false, true, "dav"])
        }

        // The first list's form asked, then a list came (a sync, the make's own refresh) before
        // its answer: the form is kept, hidden, until the answer, whose problem it still hears;
        // Make and Cancel wait meanwhile (review 81 R81-N3).
        function test_the_first_list_s_answer_is_heard_once_a_list_came() {
            mock.made = []
            mock.actTokens = []
            mock.holdActs = true
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            page.tasksText = JSON.stringify(Object.assign(JSON.parse(mock.tasks), { no_list: true }))
            const first = all(page, i => i.objectName === "taskFirstList")[0]
            tryVerify(() => first.visible, 2000, "the first list's form")
            const form = all(first, o => o.tasksOnly !== undefined)[0]
            all(first, o => o.objectName === "agendaNewName")[0].text = "Errands"
            all(first, o => o.objectName === "agendaNewMake")[0].clicked()
            compare(mock.made.length, 1)
            verify(!all(first, o => o.objectName === "agendaNewMake")[0].enabled, "Make waits")
            page.tasksText = JSON.stringify(Object.assign(JSON.parse(mock.tasks), { no_list: false }))
            wait(20)
            verify(form.asking && form.parent !== null, "kept while its answer is awaited")
            mock.status = ""
            mock.thingWritten(mock.actTokens[0], JSON.stringify({ kind: "agenda", act: "new", place: "", problem: "agenda-new-failed" }))
            compare(mock.status, "agenda-new-failed", "its form hidden: said in the status line (review 83 R83-5)")
            verify(!form.asking)
            mock.holdActs = false
        }

        // Showing the page asks the servers for lists made or removed elsewhere (item 6).
        function test_showing_the_page_asks_for_the_lists_again() {
            mock.refreshed = 0
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            page.visible = false
            page.visible = true
            verify(mock.refreshed >= 1, "asked on showing: " + mock.refreshed)
        }

        // During a meal, Now's quiet panel offers "Work now" (item 7); pressed, asked once.
        // Now's title says the time and its end (« Le repas, jusqu'à 13:00 »), never the moment's line
        // again, and no second « Je travaille »: it is in the bar's card (the redesign of « now », choice 22).
        function test_now_s_title_says_the_time_and_its_end() {
            const was = shell.moment
            shell.moment = { quiet: true, sleep: false, reason: "meal", until: "13:00", line: "Meal until 13:00.", work_now_until: "13:00" }
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            tryVerify(() => all(page, i => i.objectName === "tasksNowTitle" && i.visible).length === 1, 2000, "Now's title")
            const title = all(page, i => i.objectName === "tasksNowTitle" && i.visible)[0]
            compare(title.text, "now-title-until", "the title with its end (the stand-in's words are their keys)")
            verify(all(page, i => i.visible && i.text === "Meal until 13:00.").length === 0, "the line not said again")
            verify(all(page, i => i.objectName === "tasksWorkNow").length === 0, "no second « Je travaille »")
            // Free time has no end to watch.
            shell.moment = { quiet: true, sleep: false, reason: "free-time", until: "22:00", line: "Free time." }
            compare(title.text, "free-title")
            shell.moment = was
        }

        // Not negotiable (docs/tasks.md): Now says once, under the day's weather, that what cannot
        // wait comes first, and that the plan moved other steps to make room; nothing said, no line.
        function test_now_says_what_cannot_wait() {
            const was = shell.moment
            shell.moment = { quiet: false, sleep: false, reason: "work", line: "" }
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            // Now's pane is made once out of rest.
            tryVerify(() => all(page, i => i.objectName === "tasksFirmNote").length === 1, 2000, "Now's pane made")
            const note = all(page, i => i.objectName === "tasksFirmNote")[0]
            verify(!note.visible, "no line while nothing is held today")
            const said = "Before 08:10, what cannot wait comes first. To make room, the plan moved some of today's other steps to later days."
            const shown = JSON.parse(mock.tasks)
            shown.now = Object.assign({}, shown.now, { firm_note: said })
            page.tasksText = JSON.stringify(shown)
            tryVerify(() => note.visible, 2000, "said on Now")
            compare(note.text, said)
            page.tasksText = mock.tasks
            tryVerify(() => !note.visible, 2000, "gone with it")
            shell.moment = was
        }

        // Places §5, conditions §3: what waits for its place to open or for its sky is said in the
        // one line under the day's weather, never a row of its own.
        function test_now_says_what_waits_for_its_place_or_its_sky() {
            const was = shell.moment
            shell.moment = { quiet: false, sleep: false, reason: "work", line: "" }
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            tryVerify(() => all(page, i => i.objectName === "tasksNowNotes").length === 1, 2000, "Now's pane made")
            const notes = all(page, i => i.objectName === "tasksNowNotes")[0]
            verify(!notes.visible, "nothing to say")
            const shown = JSON.parse(mock.tasks)
            shown.now = Object.assign({}, shown.now, { office_note: "Its place is closed: it opens tomorrow at 07:00.", sky_note: "Steps in daylight or dry weather wait for it: today at 16:00." })
            page.tasksText = JSON.stringify(shown)
            tryVerify(() => notes.visible, 2000, "said on Now")
            compare(notes.text, "Its place is closed: it opens tomorrow at 07:00. Steps in daylight or dry weather wait for it: today at 16:00.")
            page.tasksText = mock.tasks
            tryVerify(() => !notes.visible, 2000, "gone with them")
            shell.moment = was
        }

        // Where the person is (docs/tasks.md, "Where a task can be done"): the place and how it is
        // known, said on Now with « I am here… »; another place chosen, or what was said taken back;
        // what waits for another place in the one line of notes; nothing of it without a place.
        function test_now_says_where_the_person_is() {
            const was = shell.moment
            shell.moment = { quiet: false, sleep: false, reason: "work", line: "" }
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            const one = name => all(page, i => i.objectName === name)[0]
            tryVerify(() => one("nowPlace") !== undefined, 2000, "Now's pane made")
            verify(!one("nowPlace").visible, "no place declared")
            const shown = JSON.parse(mock.tasks)
            const choices = [{ id: "me/h", name: "Home" }, { id: "me/w", name: "Workshop" }, { id: "away", name: "None of your places" }]
            const at = (how, place) => {
                shown.now = Object.assign({}, shown.now, { place: { line: "Home: made up.", place: place, how: how, choices: choices }, place_note: "One step waits." })
                page.tasksText = JSON.stringify(shown)
            }
            at("seen", "me/h")
            tryVerify(() => one("nowPlace").visible, 2000)
            compare(one("nowPlaceSaid").text, "Home: made up.")
            compare(one("tasksNowNotes").text, "One step waits.")
            verify(!one("nowPlaceUnsay").visible, "nothing said: nothing to take back")
            mock.placesSaid = []
            one("nowPlaceSay").clicked()
            const item = () => all(page.Overlay.overlay, o => o.objectName === "nowPlaceChoice:me/w")[0]
            tryVerify(() => item() !== undefined, 2000)
            item().triggered()
            compare(mock.placesSaid, ["me/w"])
            at("said", "me/w")
            tryVerify(() => one("nowPlaceUnsay").visible, 2000)
            one("nowPlaceUnsay").clicked()
            compare(mock.placesSaid, ["me/w", ""])
            page.tasksText = mock.tasks
            tryVerify(() => !one("nowPlace").visible, 2000)
            shell.moment = was
        }

        // During a time for you (docs/areas.md, "Time for you"): Now's title says it, the line
        // its words, "Work now" over it; its words a link to what the person gave them, never a start.
        function test_a_time_for_you_on_now() {
            const was = shell.moment
            shell.moment = { quiet: true, sleep: false, reason: "for-you", line: "Time for you: Music.", work_now_until: "19:30", for_you: { words: "Music", open: "sioul:note/music.md", kind: "note" } }
            shell.opened = []
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            tryVerify(() => all(page, i => i.objectName === "tasksForYouOpen" && i.visible).length === 1, 2000, "its words, a link")
            verify(all(page, i => i.visible && i.text === "capacity-gain-slot").length > 0, "titled Time for you")
            const open = all(page, i => i.objectName === "tasksForYouOpen" && i.visible)[0]
            compare(open.text, "Music")
            mouseClick(open)
            compare(JSON.stringify(shell.opened), JSON.stringify([{ uri: "sioul:note/music.md", kind: "note" }]))
            shell.moment = Object.assign({}, shell.moment, { for_you: { words: "Music", open: "", kind: null } })
            verify(all(page, i => i.objectName === "tasksForYouOpen" && i.visible).length === 0, "nothing given: no link")
            shell.moment = was
        }

        // Now's card puts its step off with the same menu as a task's card (PutOffMenu.qml, the
        // light cards): Not now later today, Not today tomorrow (absent when the step is not
        // negotiable), Give up; one button in Not now's place, so the card keeps its height.
        // Tasks-availability T5 (§4.4): what was put back for later today is never out of sight:
        // a fold « Plus tard aujourd'hui », open as shipped, each row with its tick; its menu
        // brings it back now. Nothing put back: no fold.
        function test_now_lists_what_was_put_back() {
            const was = shell.moment
            shell.moment = { quiet: false, sleep: false, reason: "work", line: "" }
            mock.asked = []
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            const shown = JSON.parse(mock.tasks)
            const back = Object.assign({}, mock.row, { uid: "shopping", title: "Zz shopping" })
            shown.now = Object.assign({}, shown.now, { now: mock.row, put_back: [back] })
            page.tasksText = JSON.stringify(shown)
            tryVerify(() => all(page, i => i.objectName === "nowFold:later" && i.visible).length === 1, 2000, "the fold, with what was put back")
            compare(all(page, i => i.objectName === "nowFold:later" && i.visible)[0].text, "▾  task-later-today", "open as shipped")
            verify(page.laterShown)
            tryVerify(() => all(page, i => i.visible && i.text === "Zz shopping").length > 0, 2000, "its row in sight")
            let menu = null
            for (let i = 0; i < page.data.length; ++i)
                if (page.data[i].objectName === "nowResumeMenu")
                    menu = page.data[i]
            verify(menu !== null, "its menu")
            menu.task = back
            compare(menu.itemAt(0).objectName, "nowResume")
            menu.itemAt(0).triggered()
            compare(mock.asked, ["resumeNow shopping"], "« Reprendre maintenant »")
            page.laterShown = false
            tryVerify(() => all(page, i => i.visible && i.text === "Zz shopping").length === 0, 2000, "folded on a press")
            shown.now = Object.assign({}, shown.now, { put_back: [] })
            page.tasksText = JSON.stringify(shown)
            tryVerify(() => all(page, i => i.objectName === "nowFold:later" && i.visible).length === 0, 2000, "nothing put back: no fold")
            page.laterShown = true
            page.tasksText = mock.tasks
            shell.moment = was
        }

        function test_now_puts_its_step_off_as_a_card_does() {
            const was = shell.moment
            shell.moment = { quiet: false, sleep: false, reason: "work", line: "" }
            mock.asked = []
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            const step = Object.assign({}, mock.row, { non_negotiable: false, repeats: false })
            const shown = JSON.parse(mock.tasks)
            shown.now = Object.assign({}, shown.now, { now: step })
            page.tasksText = JSON.stringify(shown)
            tryVerify(() => all(page, i => i.objectName === "nowPutOff" && i.visible).length === 1, 2000, "Put off… on Now's card")
            const button = all(page, i => i.objectName === "nowPutOff" && i.visible)[0]
            compare(button.text, "task-put-off")
            verify(all(page, i => i.visible && i.text === "task-not-now").length === 0, "no separate Not now: the same place, the same height")
            mouseClick(button)
            const later = all(button, i => typeof i.now === "function" && i.item !== undefined)[0]
            const menu = later.item
            tryVerify(() => menu.visible, 2000, "its menu under it")
            const item = name => all(menu.contentItem, i => i.objectName === name)[0]
            compare(item("taskNotNow").means, "task-not-now-said")
            verify(item("taskAfter").visible, "« Après… » on Now (tasks-availability §6.4)")
            verify(item("taskNotToday").visible, "Not today for a step that can wait")
            item("taskNotNow").triggered()
            item("taskNotToday").triggered()
            item("taskGiveUp").triggered()
            compare(mock.asked, ["notNow figures", "notToday figures", "status figures cancelled"])
            menu.close()
            // Not negotiable: no Not today.
            shown.now = Object.assign({}, shown.now, { now: Object.assign({}, step, { non_negotiable: true }) })
            page.tasksText = JSON.stringify(shown)
            tryVerify(() => !item("taskNotToday").visible, 2000, "absent for a step that is not negotiable")
            // A routine's turn with minutes spent (chores-routines §4.5): its words, as on its card.
            shown.now = Object.assign({}, shown.now, { now: Object.assign({}, step, { routine: true, worked: true, undone: "adds" }) })
            page.tasksText = JSON.stringify(shown)
            tryVerify(() => item("taskNotToday").word === "task-enough-today", 2000, "« Assez pour aujourd'hui »")
            compare(item("taskNotToday").means, "task-enough-adds")
            compare(item("taskGiveUp").word, "task-stop-routine")
            // Planned with a limit: it comes back tomorrow whatever the routine does, never ended nor skipped.
            for (const undone of ["adds", "skips"]) {
                shown.now = Object.assign({}, shown.now, { now: Object.assign({}, step, { routine: true, worked: true, undone: undone, limited: true }) })
                page.tasksText = JSON.stringify(shown)
                tryVerify(() => item("taskNotToday").word === "task-not-today", 2000, undone)
                compare(item("taskNotToday").means, "task-not-today-said", undone)
            }
            page.tasksText = mock.tasks
            shell.moment = was
        }

        function test_the_cover_lies_on_now_alone() {
            const page = createTemporaryObject(pageComponent, root)
            waitForRendering(page)
            compare(page.mode, "now")
            const cover = all(page, i => i.objectName === "tasksRest")[0]
            verify(cover !== undefined && cover.visible, "asleep, the cover over Now")
            const list = tab(page, "list")
            verify(list !== null && list.enabled, "the tab row in reach")
            // The cover starts under the tab row: it covers Now's pane alone.
            const coverTop = cover.mapToItem(page, 0, 0).y
            verify(list.mapToItem(page, 0, list.height).y <= coverTop, "the row above the cover: " + list.mapToItem(page, 0, list.height).y + " ≤ " + coverTop)
            verify(cover.height < page.height, "not the whole page")
            // List: its tasks shown, nothing over them.
            mouseClick(list)
            compare(page.mode, "list")
            tryVerify(() => all(page, i => i.text === "Quarterly figures" && i.visible).length > 0, 2000, "List shows its task")
            verify(!cover.visible, "no cover over List")
            // Back on Now, once the list's line of tools is laid: the cover again.
            waitForRendering(page)
            mouseClick(tab(page, "now"))
            compare(page.mode, "now")
            verify(cover.visible)
        }
    }
}
