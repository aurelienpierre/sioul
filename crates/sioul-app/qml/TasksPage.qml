// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Tasks. "Now" first: the one next step, picked by the plan, with why, and
// the one after it; nothing else unless asked. The day, the list, the board
// and the timeline are one switch away; the day is the Agenda's Day itself
// (AgendaPage.qml, given the Day alone), in its own tab. "New task", first in the page's head,
// opens the full form, its domain and its list at the top, as New ▸ A task and Add ▾ ▸ A task do
// (a task in one typed line went on 30 November 2026: it left its list and its domain unsaid).
// "New task list…" beside it makes a list where you choose. Nothing is overdue: a date asked is time left; a day
// that passed moves the task forward instead (docs/tasks.md).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: page

    required property var sioul
    required property var theme
    required property var window

    // Read while shown: a page out of sight keeps what it showed, and reads
    // again when it comes back; results landing meanwhile cost nothing.
    property string tasksText: ""
    readonly property var shown: page.tasksText ? JSON.parse(page.tasksText) : null
    // The last view this device kept, shown at the start until the fresh lists replace it in
    // place (lastview.rs; docs/android.md, "Starting"). It acts at once: every act names its
    // task by its UID and its writer reads the task's file as it is now, saying so when the
    // task is gone; a card opens from the store.
    readonly property bool kept: page.shown !== null && page.shown.kept === true
    // The acts a row waits for (a step brought back), off the window's thread (ActsOff.qml):
    // one for every row of the page, never one per row (review 98 R98-4).
    readonly property ActsOff taskActs: ActsOff {
        sioul: page.sioul
    }

    function takeShown() {
        if (page.visible)
            nowPlace.keep(() => {
                page.tasksText = page.sioul.tasks
            })
    }

    // Now keeps its place as its tasks change (ListPlace.qml): its rows are read from the
    // page's whole answer, kept around taking it.
    ListPlace {
        id: nowPlace

        view: nowView.item as Item
    }
    // Where Now and the List were scrolled, given back at the next start (KeptScroll.qml).
    KeptScroll {
        sioul: page.sioul
        key: "tasks-now"
        view: nowView.item as Item
    }
    KeptScroll {
        sioul: page.sioul
        key: "tasks-list"
        view: listView.item ? listView.item.rowsView : null
    }

    Connections {
        target: page.sioul

        function onTasksChanged() {
            page.takeShown()
        }
    }
    Component.onCompleted: {
        // The tab this device showed last.
        const kept = typeof page.sioul.viewText === "function" ? page.sioul.viewText("tasks-mode") : ""
        if (kept !== "" && kept !== page.mode && page.keptModes.indexOf(kept) >= 0)
            page.mode = kept
        page.takeShown()
        if (!page.rest)
            page.nowMade = true
    }
    // The task open: the window's one task card, in its card host beside the
    // list (CardHost.qml, the unified agenda, part 3), as it opens from anywhere.
    readonly property var panel: page.window.cardHost ? page.window.cardHost.taskPanel : null
    readonly property bool panelOpen: page.window.cardRef !== null && page.window.cardRef.card === "task"
    // A new task's form open in the card, not made yet.
    readonly property bool making: page.panelOpen && page.window.cardRef.making === true
    // The list keeps its rows on one line beside the card (main.qml's `cardRoom`);
    // the day, what the Agenda's Day keeps.
    readonly property real cardRoom: page.mode === "day" && page.agendaDay && page.agendaDay.visible ? page.agendaDay.cardRoom : page.listLeast
    // The day's tab, « La journée », the page one writes on (DayPage.qml), once made.
    readonly property var dayPage: dayLoader.item
    // Its hours, the Agenda's Day, once shown there (main.qml reads and reloads the agenda shown).
    readonly property var agendaDay: dayLoader.item ? dayLoader.item.agendaDay : null
    property alias routines: routinesDialog
    // "now", "day": the doors, which follow the hours; "list", "board", "timeline": every task,
    // as the head asks (docs/tasks.md, "The head of Tasks").
    property string mode: "now"
    readonly property bool door: page.mode === "now" || page.mode === "day"
    // The views made so far: each the first time it is shown; "now" not
    // while the rest cover hides it.
    property var made: ({ now: true })
    property bool nowMade: false
    onRestChanged: {
        if (!page.rest)
            page.nowMade = true
    }
    onModeChanged: {
        const made = Object.assign({}, page.made)
        made[page.mode] = true
        page.made = made
        // Kept on this device for the next start (`keptModes`).
        if (page.keptModes.indexOf(page.mode) >= 0 && typeof page.sioul.setViewText === "function")
            page.sioul.setViewText("tasks-mode", page.mode)
    }
    // The tabs given back at the start as this device left them (docs/android.md, "Starting").
    // « Routines » the third (chores-routines R5): what comes back, after the doors.
    readonly property var keptModes: ["now", "day", "routines", "list", "board", "timeline"]
    // The task whose card is open: outlined in the views.
    readonly property string opened: page.panelOpen ? page.window.cardRef.owner : ""
    // The card host takes Back (main.qml).
    readonly property bool canGoBack: false
    function back() {
    }
    // "I dread it", "It is boring": two minutes offered for this task, until it changes.
    property string twoOffered: ""
    property bool othersShown: false
    property bool startedShown: false
    property bool doneShown: false
    property bool joyShown: false
    // « Plus tard aujourd'hui », open as shipped (tasks-availability §4.4, choice 7).
    property bool laterShown: true
    // What the head asks of Liste, Tableau and Gantt: the view's kept display (`taskhead`,
    // `viewdisplay`), as last made (`shown.display`), or as just chosen while the job makes
    // the views again (`held`), so that a tick never turns back for a moment.
    readonly property var display: page.held !== null ? page.held : page.whole(page.shown ? page.shown.display : null)
    property var held: null
    property int since: 0
    // « Plus de critères… »: the kind, the days, with a date asked or not.
    readonly property var criteria: page.heldCriteria !== null ? page.heldCriteria : Object.assign({ kind: "", from: "", to: "", dated: "" }, page.shown ? page.shown.criteria || {} : {})
    property var heldCriteria: null
    readonly property var usualStates: ["needs-action", "in-process"]
    // The tab « Routines »'s states (chores-routines §5.1), kept as the view "routines": as the
    // Tasks views were made with them, held here once chosen.
    readonly property var routineStateIds: ["today", "resting", "stopped"]
    readonly property var routineStates: page.heldRoutineStates !== null ? page.heldRoutineStates : (page.shown && page.shown.routine_states && page.shown.routine_states.length > 0 ? page.shown.routine_states : ["today", "resting"])
    property var heldRoutineStates: null
    function chooseRoutineStates(ids) {
        const usual = ids.length === 0 || (ids.length === 2 && ids.indexOf("today") >= 0 && ids.indexOf("resting") >= 0)
        page.heldRoutineStates = usual ? ["today", "resting"] : ids
        page.sioul.setViewDisplay("routines", JSON.stringify({ states: usual ? null : ids }))
    }
    // Every state: what Tableau and Gantt show while État is not said (review-3 T4).
    readonly property var allStates: ["needs-action", "in-process", "completed", "cancelled"]
    // État not said (kept as none): « Liste » shows its usual two; Tableau and Gantt filter no state.
    // Read from what is kept, never from the two it shows (review-4 N10: the usual two ticked on
    // Tableau or Gantt are said, and those views then show them).
    readonly property bool statesUnsaid: page.held !== null ? page.heldUnsaid : !(page.shown && page.shown.display && page.shown.display.states)
    property bool heldUnsaid: true
    readonly property string projectFilter: page.display.project
    property string query: ""
    // The list's selection for batch edits, by UID (BatchBar.qml): ⋮ ▸
    // « Sélectionner », then a click or a tap on each row; Ctrl or Shift with a
    // click, a long press on a touch screen, pick too.
    property var picked: ({})
    property string pickAnchor: ""
    readonly property var pickedList: Object.keys(page.picked).map(k => page.picked[k])
    // Select is on; choosing, either that or something picked another way:
    // each row has its box, a click picks, the bar shows.
    property bool selecting: false
    readonly property bool choosing: page.selecting || page.pickedList.length > 0
    // A narrow screen (a phone): the board's columns one under the other.
    readonly property bool narrow: page.width < 640
    // What the list keeps beside an open card: `listLeast` pixels, where its
    // rows still hold on one line (the day's weather and its three choices, in
    // French); narrower, the card covers its right part (main.qml).
    readonly property real listLeast: 480
    // Asleep: Now behind its cover, unless you ask; the next visit asks again.
    // The other tabs show everything (a full view hides nothing).
    property bool anyway: false
    readonly property bool rest: page.window.moment.sleep === true && !page.anyway

    onVisibleChanged: {
        // As the window closes, its Sioul is already gone: nothing to show or to forget.
        if (!page.sioul)
            return
        page.takeShown()
        // Lists made or removed elsewhere while Sioul runs: asked of their servers (at most every five minutes).
        if (page.visible && typeof page.sioul.refreshLists === "function")
            page.sioul.refreshLists()
        if (!page.visible && page.anyway) {
            page.anyway = false
            page.sioul.showTasksAnyway(false)
        }
        // The tasks made here follow the hours again once you leave (decided 3 November 2026).
        if (!page.visible)
            page.sioul.forgetNewTasks()
    }

    // The views made again: what was just chosen is theirs, or was dropped (a category gone).
    onShownChanged: {
        page.since += 1
        if (page.held !== null && (page.since > 2 || JSON.stringify(page.whole(page.shown ? page.shown.display : null)) === JSON.stringify(page.held)))
            page.held = null
        if (page.heldCriteria !== null && (page.since > 2 || (page.shown && JSON.stringify(Object.assign({ kind: "", from: "", to: "", dated: "" }, page.shown.criteria || {})) === JSON.stringify(page.heldCriteria))))
            page.heldCriteria = null
    }

    // A display with every field said, in one order (`viewdisplay::Display`).
    function whole(display) {
        const d = display || {}
        return { states: d.states || page.usualStates, areas: d.areas || null, hours: d.hours === true, categories: d.categories || [], project: d.project || "", sources_off: d.sources_off || [], own: d.own || "", sort: d.sort || "", reverse: d.reverse === true, passed: d.passed || "" }
    }

    // One choice of the head changed: shown at once, kept, the views made again.
    function choose(changes) {
        const next = Object.assign({}, page.display, changes)
        const same = (a, b) => a.length === b.length && b.every(s => a.indexOf(s) >= 0)
        // État left as it was unless asked; asked, it is "not said" when it is the view's own rest:
        // « Liste »'s usual two, every state on Tableau and Gantt (review-4 N10).
        let unsaid = page.statesUnsaid
        if (changes.states !== undefined)
            unsaid = changes.states === null || same(changes.states, page.mode === "list" ? page.usualStates : page.allStates)
        if (unsaid)
            next.states = page.usualStates
        page.since = 0
        page.heldUnsaid = unsaid
        page.held = next
        page.sioul.setViewDisplay("tasks", JSON.stringify(Object.assign({}, next, { states: unsaid ? null : next.states })))
    }

    function ask(changes) {
        const next = Object.assign({}, page.criteria, changes)
        page.since = 0
        page.heldCriteria = next
        page.sioul.setTaskCriteria(JSON.stringify(next))
    }

    // « Tout montrer »: the page's usual state, its order kept.
    function showAll() {
        page.choose({ states: null, areas: null, hours: false, categories: [], project: "", own: "", passed: "" })
        if (page.mode === "routines")
            page.chooseRoutineStates([])
        page.ask({ kind: "", from: "", to: "", dated: "" })
        const off = page.lists.filter(l => !l.on).map(l => l.id)
        if (off.length > 0)
            page.turnLists(off, true)
    }

    // The lists of tasks, as the one filter of every view has them (several agendas).
    readonly property var lists: page.shown && page.shown.agendas_full ? (page.shown.agendas_full.groups || []).reduce((all, g) => all.concat(g.agendas), []) : []
    function turnLists(ids, on) {
        const problem = page.sioul.turnAgendasByHand(JSON.stringify(ids), on)
        if (problem)
            page.sioul.status = problem
    }

    // A card dragged on the board, and where.
    property var dragging: null
    property point dragPoint: Qt.point(0, 0)

    function open(uid) {
        page.window.openCard({ kind: "task", owner: uid })
    }

    // « Nouveau… » ▸ « Routine », and the tab's « Nouvelle routine » (chores-routines §5.2): the tab
    // « Routines », its offer unfolded, and over it the card of one of your own.
    function startRoutine() {
        page.mode = "routines"
        Qt.callLater(() => {
            const view = routinesLoader.item ? routinesLoader.item.contentChildren[0] : null
            if (view) {
                view.offeredOpen = true
                view.foundFolded = false
            }
        })
        page.leaveForm()
        page.window.cardHost.startNewRoutine()
    }

    // The card closed; a new task's form with a title typed makes the task first.
    function closePanel() {
        if (page.panelOpen)
            page.window.cardHost.close()
    }

    // A new task: the panel's full form, its title first; from `source` (a
    // card's Add ▾ ▸ A task), its title and its tie given. Asleep on Now, Now
    // shows anyway, as its own button does.
    function startNew(source) {
        page.leaveForm()
        if (page.rest && page.mode === "now") {
            page.anyway = true
            page.sioul.showTasksAnyway(true)
        }
        page.window.cardHost.startNewTask(source || null)
    }

    // A new task's form left: a title typed makes the task, as leaving its field does.
    function leaveForm() {
        page.window.cardHost.leaveTask()
    }

    // One project's tasks, from its page.
    function showProject(id, mode) {
        page.choose({ project: id })
        page.mode = mode
    }

    // The words searched, once typing pauses: each question makes the views again.
    function search(words) {
        page.query = words
        typing.restart()
    }

    // Let go after a while unseen (PageKeeper.qml): never while an act asked waits for its answer
    // (asked when the keeper looks: `waiting` changes in place); made again with the words
    // searched (which the tasks' view still holds), the parts unfolded and the selection as they
    // were, held in the keeper's memory (never written); its tab
    // and its scroll are kept as at a start (`tasks-mode`, KeptScroll), the task open is the card
    // host's.
    function keepMade() {
        return Object.keys(page.taskActs.waiting).length > 0
    }
    function keptState() {
        return { mode: page.mode, project: page.projectFilter, query: page.query, others: page.othersShown, started: page.startedShown, done: page.doneShown, joy: page.joyShown, later: page.laterShown, picked: page.picked, anchor: page.pickAnchor, selecting: page.selecting }
    }
    function restoreState(state) {
        if (!state)
            return
        // The view and the project a link chose since go (a project's board); a page just made
        // reads its own first, kept with its other filters.
        if (page.shown !== null && (state.project || "") !== page.projectFilter)
            page.choose({ project: state.project || "" })
        if (state.mode && state.mode !== page.mode)
            page.mode = state.mode
        page.othersShown = state.others === true
        page.startedShown = state.started === true
        page.doneShown = state.done === true
        page.joyShown = state.joy === true
        page.laterShown = state.later !== false
        if ((state.query || "") !== page.query)
            page.search(state.query || "")
        page.picked = state.picked || ({})
        page.pickAnchor = state.anchor || ""
        page.selecting = state.selecting === true
    }
    Timer {
        id: typing

        interval: 250
        onTriggered: page.sioul.searchTasksInView(page.query)
    }

    // Every row the list shows, picked.
    function pickAll() {
        const all = {}
        for (const group of page.shown ? page.shown.list.groups : [])
            for (const row of group.rows)
                all[row.uid] = { thing: "task", key: row.key, uid: row.uid, title: row.title }
        page.picked = all
    }
    readonly property int listed: page.shown ? page.shown.list.groups.reduce((n, g) => n + g.rows.length, 0) : 0

    // The selection emptied and Select off: after an act, or asked.
    function stopChoosing() {
        page.picked = ({})
        page.pickAnchor = ""
        page.selecting = false
    }

    // A row of the list picked or let go; with `range`, every row from the last one picked.
    function pick(uid, range) {
        const rows = page.listRows()
        const at = rows.findIndex(r => r.uid === uid)
        if (at < 0)
            return
        const now = Object.assign({}, page.picked)
        const thing = r => ({ thing: "task", key: r.key, uid: r.uid, title: r.title })
        const from = rows.findIndex(r => r.uid === page.pickAnchor)
        if (range && from >= 0) {
            for (let i = Math.min(from, at); i <= Math.max(from, at); i++)
                now[rows[i].uid] = thing(rows[i])
        } else if (now[uid]) {
            delete now[uid]
        } else {
            now[uid] = thing(rows[at])
        }
        page.pickAnchor = uid
        page.picked = now
    }

    // Shift+Up or Shift+Down on a row: every row from the one the picking began at to the next.
    function pickNext(uid, by) {
        const rows = page.listRows()
        const at = rows.findIndex(r => r.uid === uid)
        const to = rows[at + by]
        if (at < 0 || !to)
            return
        let from = rows.findIndex(r => r.uid === page.pickFrom)
        if (from < 0 || page.picked[uid] === undefined)
            from = at
        page.pickFrom = rows[from].uid
        const now = {}
        for (let i = Math.min(from, at + by); i <= Math.max(from, at + by); i++)
            now[rows[i].uid] = { thing: "task", key: rows[i].key, uid: rows[i].uid, title: rows[i].title }
        page.pickAnchor = to.uid
        page.picked = now
        page.focusTask(to.uid)
    }

    // The full list's rows, its groups one after the other.
    function listRows() {
        return page.shown ? page.shown.list.groups.reduce((all, g) => all.concat(g.rows), []) : []
    }

    // Alt with an arrow on a row of the full list: a step before or after the one beside it,
    // in its task; Right, a step of the task above; Left, a task of its own again. The order
    // of the tasks themselves is the sort's: Up and Down leave it.
    function carryInList(uid, way) {
        const group = (page.shown ? page.shown.list.groups : []).find(g => g.rows.some(r => r.uid === uid))
        if (!group)
            return
        const rows = group.rows
        const at = rows.findIndex(r => r.uid === uid)
        const row = rows[at]
        if (row.read_only)
            return
        // The nearest row of its level that way, under the same task; null for none.
        const beside = by => {
            for (let i = at + by; i >= 0 && i < rows.length && rows[i].depth >= row.depth; i += by)
                if (rows[i].depth === row.depth)
                    return rows[i]
            return null
        }
        if (way === "left" || way === "right") {
            const above = way === "right" ? beside(-1) : null
            if (way === "right" ? above === null : row.depth === 0)
                return
            const read = JSON.parse(page.sioul.makeStepOf(uid, above ? above.uid : "", false) || "{}")
            if (read.error || read.losses) {
                // Refused, or something would be lost in another list: said; its card asks and goes on.
                page.sioul.status = read.error || read.said
                if (read.losses)
                    page.open(uid)
                return
            }
            page.carriedTask(uid)
            return
        }
        const other = row.depth > 0 ? beside(way === "up" ? -1 : 1) : null
        if (other === null)
            return
        let before = other.uid
        if (way === "down") {
            const next = rows.slice(rows.indexOf(other) + 1).find(r => r.depth <= row.depth)
            before = next && next.depth === row.depth ? next.uid : ""
        }
        const problem = page.sioul.moveStep(uid, before)
        if (problem !== "")
            page.sioul.status = problem
        else
            page.carriedTask(uid)
    }

    // Alt+Left or Alt+Right on the board: the card to the next column that way that a hand
    // can fill (what waits is told by what it waits for).
    function carryOnBoard(uid, way) {
        const by = way === "left" ? -1 : way === "right" ? 1 : 0
        const columns = page.shown ? page.shown.board.columns : []
        const from = columns.findIndex(c => c.cards.some(t => t.uid === uid))
        if (by === 0 || from < 0)
            return
        const task = columns[from].cards.find(t => t.uid === uid)
        if (task.read_only || task.folded)
            return
        for (let i = from + by; i >= 0 && i < columns.length; i += by) {
            const status = page.columnStatus[columns[i].id]
            if (status && status !== task.status) {
                page.sioul.setTaskStatus(uid, status)
                page.carriedTask(uid)
                return
            }
        }
    }
    // What a card dropped on a column becomes; the waiting one takes none.
    readonly property var columnStatus: ({ "ready": "needs-action", "doing": "in-process", "done": "completed" })

    // The task carried by a key keeps the keyboard once the list shows it at its new place.
    property string carried: ""
    property double carriedAt: 0
    // Where Shift with an arrow began to pick.
    property string pickFrom: ""

    function carriedTask(uid) {
        page.carried = uid
        page.carriedAt = Date.now()
    }
    function rowsRead() {
        if (page.carried === "")
            return
        // Not found a few seconds later: the keyboard has gone on, and is not taken back.
        if (Date.now() - page.carriedAt > 5000 || page.focusTask(page.carried))
            page.carried = ""
    }

    // The keyboard to a task's row, in the full list or on the board; false when it is not made.
    function focusTask(uid) {
        const seek = item => {
            for (const kid of item.children) {
                if (!kid.visible)
                    continue
                if (kid.task !== undefined && kid.task.uid === uid)
                    return kid
                const found = seek(kid)
                if (found)
                    return found
            }
            return null
        }
        const row = seek(page)
        if (row)
            row.forceActiveFocus(Qt.ShortcutFocusReason)
        return row !== null
    }

    function tick(task) {
        const done = task.status === "completed" || task.status === "cancelled"
        page.sioul.setTaskStatus(task.uid, done ? "needs-action" : "completed")
    }

    function focusOn(uid, minutes) {
        page.sioul.focusStart(uid, minutes)
    }


    // "Done for today": the end of the work day's review first (DayReview.qml,
    // docs/reviews.md); its "Work done" closes the day as this button
    // always did, then `showClosing` says where everything went.
    function stopForToday() {
        page.window.reviewDay("work")
    }

    // The day closed: the screen after it says where everything went.
    function showClosing(closing) {
        if (closing)
            doneDialog.now().show(closing)
    }

    // For the window's tests.
    function grabStop(path) {
        doneDialog.now().grab(path)
    }

    // The page's ⚙, open or closed, and as an image (the window's tests); open at one of
    // its settings ("reminders.waits", from a link by key: SettingDoor.qml).
    function openSettings(open, key) {
        tasksSettings.show(open)
        if (open && key)
            Qt.callLater(() => tasksSettings.scrollTo(key))
    }

    function grabSettings(path) {
        tasksSettings.grab(path)
    }

    // For the window's images: a part of the settings panel by its objectName (the task lists' block).
    function settingsPart(name) {
        return tasksSettings.part(name)
    }

    // For the window's tests: the screen closed.
    function closeStop() {
        doneDialog.now().accept()
    }

    // A task's card with every detail of « + Detail » shown (for captures): a task opens read.
    function openDetails(uid) {
        page.open(uid)
        page.panel.editing = true
        page.panel.moreShown = true
    }

    // « Une ligne sur la journée » (« Nouveau » ▸ « Note »): the page of today, its field ready.
    function startLine() {
        page.mode = "day"
        Qt.callLater(() => {
            if (page.dayPage)
                page.dayPage.startLine()
        })
    }

    // « La journée » at another day (a day's page found in Notes).
    function showDayPage(date) {
        page.mode = "day"
        Qt.callLater(() => {
            if (!page.dayPage)
                return
            page.dayPage.hoursShown = false
            page.dayPage.show(date)
        })
    }

    function openFirst() {
        if (page.shown && page.shown.now.now)
            page.open(page.shown.now.now.uid)
    }

    // "Make it a step of…": the open task's form, once shown, the field to find its bigger task.
    function askStepOf() {
        Qt.callLater(() => {
            if (page.panel)
                page.panel.askStepOf()
        })
    }

    // For the window's pictures: the open task's form, its folded fields shown.
    function showPanelDetails() {
        page.panel.editing = true
        page.panel.moreShown = true
    }

    RowLayout {
        id: columns

        anchors.fill: parent
        anchors.margins: page.theme.gap
        spacing: page.theme.gap

        ColumnLayout {
            Layout.fillHeight: true
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            Layout.preferredWidth: columns.width
            spacing: 10

            // The views' one head (ViewHead.qml): the tabs, « Pas à pas », ⋮ and ⚙; then, on the
            // full views, Chercher, État, Domaine, Catégorie, Projet, Listes, whom, the rarer
            // criteria and the order. The doors have the tabs' line alone.
            ViewHead {
                id: head

                objectName: "tasksHead"
                Layout.fillWidth: true
                sioul: page.sioul
                theme: page.theme
                manual: "tasks#in-short"
                manualAbout: page.sioul.text("ui-tasks")
                tools: !page.door
                searchText: page.query
                filtersSet: [stateDrop, routineStateDrop, areaDrop, categoryDrop, projectDrop, listsDrop, assigneeDrop].filter(f => f.visible && f.isSet).length + (moreDrop.visible ? moreDrop.setCount : 0)
                selectable: page.mode === "list" && page.listed > 0
                selectionCount: page.mode === "list" ? page.pickedList.length : 0
                selectionTotal: page.listed
                onSearched: words => page.search(words)
                onNewAsked: page.window.showNewMenu(head.toolsLine)
                onShowAll: page.showAll()
                onSelectAsked: page.selecting = true
                onLetGo: page.stopChoosing()
                onSelectEverything: page.pickAll()
                tabs: Tabs {
                    objectName: "taskModes"
                    name: page.sioul.text("ui-tasks")
                    theme: page.theme
                    model: page.keptModes.map(m => ({ id: m, text: page.sioul.text("task-mode-" + m) }))
                    current: page.mode
                    onChosen: id => page.mode = id
                }
                // « Pas à pas » left the head and ⋮: the tab « Routines » took its room, its sequences
                // became routines played by ▶, the admin hours' one listed there (chores-routines §4.2, R7).
                settings: SettingsButton {
                    id: tasksSettings

                    sioul: page.sioul
                    theme: page.theme
                    view: "tasks"
                }
                sort: SortDrop {
                    objectName: "taskSort"
                    visible: page.mode === "list"
                    sioul: page.sioul
                    theme: page.theme
                    options: [{ id: "", text: page.sioul.text("task-by-project") }, { id: "list", text: page.sioul.text("task-by-list") }, { id: "due", text: page.sioul.text("task-sort-due") }, { id: "created", text: page.sioul.text("view-sort-created") }, { id: "changed", text: page.sioul.text("view-sort-changed") }]
                    chosen: page.display.sort
                    // Grouped, the plan's order stays.
                    offersReverse: ["due", "created", "changed"].indexOf(page.display.sort) >= 0
                    reverse: page.display.reverse
                    onPicked: id => page.choose({ sort: id, reverse: false })
                    onReversed: on => page.choose({ reverse: on })
                }
                // What changes for every task picked, in one act with Undo.
                selectionActs: BatchBar {
                    objectName: "tasksBatch"
                    inHead: true
                    room: head.actsRoom
                    sioul: page.sioul
                    theme: page.theme
                    things: page.pickedList
                    offers: "tasks"
                    projects: page.shown ? page.shown.projects.map(p => ({ id: p.id, label: p.title })) : []
                    kinds: page.shown ? page.shown.kinds : []
                    categories: page.shown ? page.shown.categories : []
                    lists: page.shown ? page.shown.lists.filter(l => l.tasks).map(l => ({ id: l.id, label: l.name, tasks: true, events: false, kept: l.kept || null })) : []
                    onCleared: page.stopChoosing()
                    onPrepare: uris => page.window.openPrepareSheet(uris)
                }

                // Liste, Tableau and Gantt alike: every Tasks view follows « Liste »'s filters (decided
                // on 22 December 2026, 16o), État too once it departs from the usual two
                // (`taskhead::with_words`); the board keeps its column of what was done lately until then.
                FilterDrop {
                    id: stateDrop

                    visible: page.mode !== "routines"
                    sioul: page.sioul
                    theme: page.theme
                    kind: "state"
                    name: page.sioul.text("view-filter-state")
                    alwaysValue: true
                    options: page.allStates.map(id => ({ id: id, text: page.sioul.text("batch-task-status-" + id) }))
                    // On Tableau and Gantt, État not said shows every state ticked, as they draw them
                    // (`taskhead::with_words`), never the list's usual two (review-3 T4).
                    chosen: page.mode !== "list" && page.statesUnsaid ? page.allStates : page.display.states
                    usual: page.mode !== "list" ? page.allStates : page.usualStates
                    onPicked: ids => page.choose({ states: ids })
                }
                // The tab « Routines »'s own states (chores-routines §5.1): « À faire » and « Au repos »
                // at rest, « Arrêtées » unfolds the stopped ones; kept as the view "routines".
                FilterDrop {
                    id: routineStateDrop

                    objectName: "routineStates"
                    visible: page.mode === "routines"
                    sioul: page.sioul
                    theme: page.theme
                    kind: "state"
                    name: page.sioul.text("view-filter-state")
                    alwaysValue: true
                    options: page.routineStateIds.map(id => ({ id: id, text: page.sioul.text("routine-state-" + id) }))
                    chosen: page.routineStates
                    usual: ["today", "resting"]
                    onPicked: ids => page.chooseRoutineStates(ids)
                }
                // Every domain until fewer are ticked, at any hour (docs/areas.md).
                AreaDrop {
                    id: areaDrop

                    objectName: "taskAreas"
                    sioul: page.sioul
                    theme: page.theme
                    shown: page.display.areas === null ? ({ work: true, admin: true, household: true, leisure: true }) : ({ work: page.display.areas.indexOf("work") >= 0, admin: page.display.areas.indexOf("admin") >= 0, household: page.display.areas.indexOf("household") >= 0, leisure: page.display.areas.indexOf("leisure") >= 0 })
                    hours: page.display.hours
                    onTicked: areas => page.choose({ areas: areas === "work+admin+household+leisure" ? null : areas.split("+").filter(a => a !== "") })
                    onHoursTicked: on => page.choose({ hours: on })
                }
                // Those tasks have, and « Sans catégorie »; one kept shows even when no task has it.
                FilterDrop {
                    id: categoryDrop

                    objectName: "tasksCategoryFilter"
                    // The categories of the tasks in view alone: the lists ticked, the project chosen
                    // (decided 14 December 2026), never those of a list unticked.
                    readonly property var offered: page.shown ? (page.shown.filter_categories || page.shown.categories || []) : []
                    readonly property var ids: categoryDrop.options.map(o => o.id)

                    sioul: page.sioul
                    theme: page.theme
                    kind: "category"
                    name: page.sioul.text("view-filter-category")
                    options: offered.concat(page.display.categories.filter(c => c !== "none" && !offered.some(o => o.toLowerCase() === c.toLowerCase()))).map(c => ({ id: c, text: c })).concat([{ id: "none", text: page.sioul.text("things-no-category") }])
                    usual: categoryDrop.ids
                    chosen: page.display.categories.length === 0 ? categoryDrop.ids : page.display.categories.map(c => categoryDrop.ids.find(o => o.toLowerCase() === c.toLowerCase()) || c)
                    // From every one, a tick taken off keeps the others; none or every one, no filter.
                    onPicked: ids => page.choose({ categories: ids.length === categoryDrop.ids.length ? [] : ids })
                }
                FilterDrop {
                    id: projectDrop

                    readonly property var offered: page.shown ? page.shown.projects : []

                    visible: page.mode !== "routines"
                    sioul: page.sioul
                    theme: page.theme
                    kind: "project"
                    multi: false
                    name: page.sioul.text("view-filter-project")
                    options: [{ id: "", text: page.sioul.text("things-any-project") }, { id: "none", text: page.sioul.text("things-no-project") }].concat(offered.map(p => ({ id: p.id, text: p.title }))).concat(page.display.project !== "" && page.display.project !== "none" && !offered.some(p => p.id === page.display.project) ? [{ id: page.display.project, text: page.display.project }] : [])
                    usual: [""]
                    chosen: [page.display.project]
                    onPicked: ids => page.choose({ project: ids[0] })
                }
                // The lists, the one filter of every view (several agendas); « Gérer… » adds one.
                FilterDrop {
                    id: listsDrop

                    visible: page.lists.length > 1 && page.mode !== "routines"
                    sioul: page.sioul
                    theme: page.theme
                    kind: "lists"
                    name: page.sioul.text("view-filter-lists")
                    options: page.lists.map(l => ({ id: l.id, text: l.name }))
                    usual: page.lists.map(l => l.id)
                    chosen: page.lists.filter(l => l.on).map(l => l.id)
                    manageText: page.sioul.text("view-manage")
                    onManage: page.openSettings(true, "tasks.list")
                    onPicked: ids => {
                        const on = page.lists.filter(l => !l.on && ids.indexOf(l.id) >= 0).map(l => l.id)
                        const off = page.lists.filter(l => l.on && ids.indexOf(l.id) < 0).map(l => l.id)
                        if (on.length > 0)
                            page.turnLists(on, true)
                        if (off.length > 0)
                            page.turnLists(off, false)
                    }
                }
                // Whom they are assigned to (docs/tasks.md, "Assigned to"): « Moi » at rest (yours,
                // and those naming nobody in a list of yours), each other person with a bare
                // count, « Personne » (those that name nobody), « Tout le monde sauf moi », « Tout le
                // monde ». A kept person always shows.
                FilterDrop {
                    id: assigneeDrop

                    readonly property var offered: page.shown && page.shown.assignees ? page.shown.assignees : []
                    readonly property string who: page.display.own

                    visible: page.mode !== "routines" && (offered.length > 0 || assigneeDrop.who !== "" || (page.shown !== null && page.shown.not_yours > 0))
                    sioul: page.sioul
                    theme: page.theme
                    kind: "person"
                    multi: false
                    alwaysValue: true
                    name: page.sioul.text("task-filter-assignee")
                    options: [{ id: "", text: page.sioul.text("task-filter-assignee-me") }].concat(offered.map(a => ({ id: a.id, text: a.name, count: a.count }))).concat(["", "*", "others", "none"].indexOf(assigneeDrop.who) < 0 && !offered.some(a => a.id === assigneeDrop.who) ? [{ id: assigneeDrop.who, text: assigneeDrop.who }] : []).concat([{ id: "none", text: page.sioul.text("task-filter-assignee-nobody") }, { id: "others", text: page.sioul.text("task-filter-assignee-others") }, { id: "*", text: page.sioul.text("task-filter-assignee-any") }])
                    usual: [""]
                    chosen: [assigneeDrop.who]
                    onPicked: ids => page.choose({ own: ids[0] })
                }
                // The rarer criteria: the type, with a date asked or not, the dates gone by (with the
                // rest, hidden or alone: the line has no room for one filter more), between two days.
                MoreCriteria {
                    id: moreDrop

                    objectName: "taskMore"
                    visible: page.mode !== "routines"
                    sioul: page.sioul
                    theme: page.theme
                    setCount: (page.criteria.kind !== "" ? 1 : 0) + (page.criteria.dated !== "" ? 1 : 0) + (page.display.passed !== "" ? 1 : 0) + (page.criteria.from !== "" || page.criteria.to !== "" ? 1 : 0)

                    PlainComboBox {
                        id: kindBox

                        readonly property var offered: page.shown ? page.shown.kinds : []
                        // The kept kind is always among them: the box shows what filters.
                        readonly property var choices: [{ id: "", label: page.sioul.text("things-any-kind") }, { id: "none", label: page.sioul.text("things-no-kind") }].concat(offered).concat(page.criteria.kind !== "" && page.criteria.kind !== "none" && !offered.some(c => c.id === page.criteria.kind) ? [{ id: page.criteria.kind, label: page.criteria.kind }] : [])

                        objectName: "taskKindFilter"
                        Layout.fillWidth: true
                        model: choices.map(c => page.theme.plain(c.label))
                        currentIndex: Math.max(0, choices.findIndex(c => c.id === page.criteria.kind))
                        Accessible.name: page.sioul.text("task-kind")
                        onActivated: index => {
                            page.ask({ kind: choices[index].id })
                            kindBox.currentIndex = Qt.binding(() => Math.max(0, kindBox.choices.findIndex(c => c.id === page.criteria.kind)))
                        }
                    }
                    PlainComboBox {
                        id: datedBox

                        readonly property var ways: ["", "yes", "no"]

                        objectName: "taskDatedFilter"
                        // Its longest words whole.
                        implicitContentWidthPolicy: ComboBox.WidestText
                        Layout.fillWidth: true
                        model: ["any", "yes", "no"].map(w => page.sioul.text("things-due-" + w))
                        currentIndex: Math.max(0, ways.indexOf(page.criteria.dated))
                        Accessible.name: page.sioul.text("task-field-due")
                        onActivated: index => {
                            page.ask({ dated: ways[index] })
                            datedBox.currentIndex = Qt.binding(() => Math.max(0, datedBox.ways.indexOf(page.criteria.dated)))
                        }
                    }
                    PlainComboBox {
                        id: passedBox

                        readonly property var ways: ["", "hidden", "only"]

                        objectName: "taskPassedFilter"
                        implicitContentWidthPolicy: ComboBox.WidestText
                        Layout.fillWidth: true
                        model: ["shown", "hidden", "only"].map(w => page.sioul.text("view-filter-passed-" + w))
                        currentIndex: Math.max(0, ways.indexOf(page.display.passed))
                        Accessible.name: page.sioul.text("view-filter-passed")
                        onActivated: index => {
                            page.choose({ passed: ways[index] })
                            passedBox.currentIndex = Qt.binding(() => Math.max(0, passedBox.ways.indexOf(page.display.passed)))
                        }
                    }
                    Repeater {
                        model: ["from", "to"]

                        delegate: RowLayout {
                            id: end

                            required property string modelData

                            Layout.fillWidth: true

                            Label {
                                Layout.preferredWidth: 30
                                text: page.sioul.text("things-" + end.modelData)
                                color: page.theme.muted
                            }
                            DateField {
                                objectName: "taskDays:" + end.modelData
                                theme: page.theme
                                sioul: page.sioul
                                pickLabel: page.sioul.text("things-" + end.modelData)
                                given: [page.criteria[end.modelData]]
                                onEdited: {
                                    if (settled())
                                        page.ask({ [end.modelData]: /[0-9]/.test(date) ? date : "" })
                                }
                            }
                        }
                    }
                }
            }

            // Where you stopped, when something interrupted you, until it is done.
            StoppedCard {
                Layout.fillWidth: true
                sioul: page.sioul
                theme: page.theme
                window: page.window
            }

            // No list takes tasks yet: one is made here, where you choose (the form of
            // "New task list…", never on this device by itself: decided 27 November 2026).
            Panel {
                objectName: "taskFirstList"
                visible: page.shown !== null && page.shown.no_list
                Layout.fillWidth: true
                Layout.maximumWidth: page.theme.readable
                theme: page.theme

                ColumnLayout {
                    anchors.fill: parent
                    spacing: 8

                    Label {
                        Layout.fillWidth: true
                        text: page.sioul.text("task-first-list")
                        wrapMode: Text.Wrap
                        color: page.theme.text
                    }
                    // Kept loaded, hidden, while its make is asked once a list came: its answer
                    // still writes the person chosen, or says its problem (review 81 R81-N3).
                    Loader {
                        id: firstList

                        // Its form's make asked, said by the form (`asking`): a plain flag, so that
                        // `active` reads no property of the item it makes (review 83 R83-N1).
                        property bool held: false

                        Layout.fillWidth: true
                        active: (page.shown !== null && page.shown.no_list) || firstList.held
                        visible: page.shown !== null && page.shown.no_list

                        Connections {
                            target: firstList.item
                            ignoreUnknownSignals: true

                            function onAskingChanged() {
                                firstList.held = (firstList.item as NewAgendaForm).asking
                            }
                        }
                        sourceComponent: NewAgendaForm {
                            readonly property var setup: JSON.parse(page.sioul.agendasSetup() || "{}")

                            sioul: page.sioul
                            theme: page.theme
                            tasksOnly: true
                            offersCancel: false
                            accounts: setup.accounts || []
                            persons: setup.persons || ({})
                            Component.onCompleted: begin("", page.sioul.text("task-default-list"))
                        }
                    }
                }
            }

            StackLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                currentIndex: page.keptModes.indexOf(page.mode)

                // Now: the next step, why, and the one after it. Made when first shown
                // outside rest: behind the rest cover it waits.
                Loader {
                    id: nowView

                    active: page.nowMade

                    sourceComponent: Component {
                        ScrollView {
                            id: nowScroll

                            contentWidth: availableWidth
                            clip: true

                            // A legible column, centred (PageColumn.qml).
                            PageColumn {
                                theme: page.theme
                                room: nowScroll.availableWidth
                                spacing: 12

                                // Quiet time: the rest of the day, and when work comes back.
                                ColumnLayout {
                                    visible: page.shown !== null && page.shown.quiet
                                    Layout.fillWidth: true
                                    spacing: 2

                                    // Its title says the time and its end (« Le repas, jusqu'à 10:42 »); what now is
                                    // for is the bar's door, never said a second time here, and « Je travaille » is
                                    // in its card (the redesign of « now », choice 22). Free time has no end to watch (GP4).
                                    Label {
                                        id: nowTitle

                                        readonly property string title: page.sioul.text(page.window.moment.reason === "free-time" ? "free-title" : page.window.moment.reason === "time-off" ? "quiet-time-off-title" : page.window.moment.reason === "meal" ? "quiet-meal-title" : page.window.moment.reason === "for-you" ? "capacity-gain-slot" : "quiet-title")

                                        objectName: "tasksNowTitle"
                                        Layout.fillWidth: true
                                        text: (page.window.moment.until || "") !== "" && page.window.moment.reason !== "free-time" ? page.sioul.textArgs("now-title-until", JSON.stringify({ title: nowTitle.title, until: page.window.moment.until })) : nowTitle.title
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        font.pixelSize: 20
                                        color: page.theme.text
                                    }
                                    // A time for you's words open what the person gave them (docs/areas.md,
                                    // "Time for you"): a link, never a start; nothing starts by itself.
                                    Button {
                                        readonly property var forYou: page.window.moment.for_you || null

                                        objectName: "tasksForYouOpen"
                                        visible: forYou !== null && (forYou.open || "") !== ""
                                        flat: true
                                        icon.name: "go-next"
                                        icon.color: page.theme.text
                                        text: forYou === null ? "" : page.theme.plain(forYou.words || page.sioul.text("capacity-gain-slot"))
                                        Accessible.name: forYou === null ? "" : page.sioul.textWith("for-you-open", "words", forYou.words || page.sioul.text("capacity-gain-slot"))
                                        onClicked: page.window.openThing({ uri: forYou.open, kind: forYou.kind || "" })
                                    }
                                }
                                // The day starts with the step the plan had when the day before closed.
                                Panel {
                                    visible: page.shown !== null && page.shown.first_step !== ""
                                    Layout.fillWidth: true
                                    theme: page.theme

                                    RowLayout {
                                        anchors.fill: parent
                                        spacing: 10

                                        Label {
                                            Layout.fillWidth: true
                                            text: page.shown ? page.shown.first_step : ""
                                            textFormat: Text.PlainText
                                            wrapMode: Text.Wrap
                                            font.pixelSize: 17
                                            color: page.theme.text
                                        }
                                        Button {
                                            visible: page.shown !== null && page.shown.first_step_task !== ""
                                            text: page.sioul.text("focus-two")
                                            icon.name: "chronometer-start"
                                            icon.color: page.theme.text
                                            onClicked: {
                                                page.focusOn(page.shown.first_step_task, 2)
                                                page.sioul.clearFirstStep()
                                            }
                                        }
                                        Button {
                                            flat: true
                                            text: page.sioul.text("first-step-clear")
                                            onClicked: page.sioul.clearFirstStep()
                                        }
                                    }
                                }

                                // How today is: chosen, never guessed. Work's question, so not in quiet time.
                                // Narrow (a phone): the question on its own line, the three answers under it.
                                GridLayout {
                                    visible: page.shown !== null && !page.shown.quiet
                                    Layout.fillWidth: true
                                    columns: page.narrow ? 3 : 4
                                    columnSpacing: 6
                                    rowSpacing: 2

                                    Label {
                                        Layout.fillWidth: true
                                        Layout.columnSpan: page.narrow ? 3 : 1
                                        text: page.sioul.text("task-weather")
                                        color: page.theme.muted
                                        horizontalAlignment: page.narrow ? Text.AlignLeft : Text.AlignRight
                                        wrapMode: Text.Wrap
                                    }
                                    Repeater {
                                        model: ["clear", "haze", "fog"]

                                        delegate: Button {
                                            id: weatherButton

                                            required property string modelData

                                            text: page.sioul.text("task-weather-" + weatherButton.modelData)
                                            flat: !checked
                                            checkable: true
                                            checked: page.shown !== null && page.shown.weather === weatherButton.modelData
                                            onClicked: {
                                                const already = page.shown !== null && page.shown.weather === weatherButton.modelData
                                                page.sioul.setWeather(weatherButton.modelData)
                                                // A click on the weather chosen unticks it, and nothing comes
                                                // back to tick it again: its binding does.
                                                if (already)
                                                    weatherButton.checked = Qt.binding(() => page.shown !== null && page.shown.weather === weatherButton.modelData)
                                            }
                                        }
                                    }
                                }
                                // Where the person is, and how it is known.
                                PlaceHere {
                                    Layout.fillWidth: true
                                    sioul: page.sioul
                                    theme: page.theme
                                    place: page.shown && page.shown.now.place ? page.shown.now.place : null
                                }
                                // The day's weather, and what waits for its place to open or for its sky (places §5,
                                // conditions §3), in the one line: no row of its own.
                                Label {
                                    objectName: "tasksNowNotes"
                                    visible: text !== ""
                                    Layout.fillWidth: true
                                    text: page.shown ? [page.shown.now.weather_note, page.shown.now.office_note || "", page.shown.now.place_note || "", page.shown.now.sky_note || ""].filter(n => n !== "").join(" ") : ""
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    color: page.theme.muted
                                }
                                // What cannot wait today comes first (docs/tasks.md, "Not negotiable"), and,
                                // when it took room, that the plan moved other steps: said once, calmly.
                                Label {
                                    objectName: "tasksFirmNote"
                                    visible: page.shown !== null && !!page.shown.now.firm_note
                                    Layout.fillWidth: true
                                    text: page.shown && page.shown.now.firm_note ? page.shown.now.firm_note : ""
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    color: page.theme.muted
                                }
                                // A steady plan (Settings ▸ Tasks, docs/tasks.md): today's order kept as
                                // first planned, or an order set by hand today, said once, and Plan again beside it;
                                // nothing in an adaptive one that no hand ordered.
                                RowLayout {
                                    objectName: "planSteady"
                                    visible: page.shown !== null && (page.shown.steady === true || page.shown.by_hand === true)
                                    Layout.fillWidth: true
                                    spacing: 6

                                    Label {
                                        Layout.fillWidth: true
                                        text: page.sioul.text(page.shown && page.shown.by_hand === true ? "day-order-by-hand" : "task-plan-steady")
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        color: page.theme.muted
                                    }
                                    Button {
                                        objectName: "planAgain"
                                        flat: true
                                        text: page.sioul.text("task-plan-again")
                                        icon.name: "view-refresh"
                                        icon.color: page.theme.text
                                        onClicked: page.sioul.planAgain()
                                    }
                                }
                                // The next date asked within a week: the time it needs, the room there is; not in free time.
                                Label {
                                    visible: page.shown !== null && page.shown.budget !== "" && page.window.moment.reason !== "free-time"
                                    Layout.fillWidth: true
                                    text: page.shown ? page.shown.budget : ""
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    color: page.theme.muted
                                }

                                // Free time (docs/pauses.md): leisure offered, never a list to finish:
                                // no next step, no timer, no count.
                                ColumnLayout {
                                    visible: page.window.moment.reason === "free-time"
                                    Layout.fillWidth: true
                                    spacing: 4

                                    Label {
                                        Layout.fillWidth: true
                                        text: page.sioul.text(page.shown && page.shown.free.length > 0 ? "free-offers" : "free-offers-none")
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        color: page.theme.muted
                                    }
                                    Repeater {
                                        model: page.shown ? page.shown.free : []

                                        delegate: BareButton {
                                            id: offer

                                            required property var modelData

                                            Layout.maximumWidth: parent ? parent.width : implicitWidth
                                            flat: true
                                            text: offer.modelData.title
                                            onClicked: page.open(offer.modelData.uid)

                                            contentItem: Label {
                                                text: offer.text
                                                textFormat: Text.PlainText
                                                wrapMode: Text.Wrap
                                                font.pixelSize: 17
                                                color: page.theme.text
                                            }
                                        }
                                    }
                                }
                                Panel {
                                    visible: page.window.moment.reason !== "free-time"
                                    Layout.fillWidth: true
                                    theme: page.theme
                                    accent: page.shown !== null && page.shown.now.now !== null

                                    ColumnLayout {
                                        anchors.fill: parent
                                        spacing: 8

                                        Label {
                                            visible: page.shown !== null && page.shown.now.now === null
                                            Layout.fillWidth: true
                                            text: page.shown ? page.shown.now.empty : ""
                                            textFormat: Text.PlainText
                                            wrapMode: Text.Wrap
                                            font.pixelSize: 17
                                            color: page.theme.text
                                        }
                                        Label {
                                            visible: page.shown !== null && page.shown.now.now !== null
                                            text: page.sioul.text("task-now-title")
                                            font.pixelSize: 13
                                            color: page.theme.muted
                                        }
                                        Label {
                                            visible: page.shown !== null && page.shown.now.now !== null
                                            Layout.fillWidth: true
                                            text: page.shown && page.shown.now.now ? page.shown.now.now.title : ""
                                            textFormat: Text.PlainText
                                            wrapMode: Text.Wrap
                                            font.pixelSize: 22
                                            color: page.theme.text

                                            TapHandler {
                                                onTapped: page.open(page.shown.now.now.uid)
                                            }
                                        }
                                        // Pinned to a time: a pin, and when (its block, docs/tasks.md), quietly.
                                        RowLayout {
                                            id: nowPinned

                                            readonly property string pinned: page.shown && page.shown.now.now ? page.shown.now.now.pinned || "" : ""

                                            visible: nowPinned.pinned !== ""
                                            Layout.fillWidth: true
                                            spacing: 8

                                            Icon {
                                                iconName: "pin"
                                                size: 16
                                                color: page.theme.accent
                                            }
                                            Label {
                                                Layout.fillWidth: true
                                                text: nowPinned.pinned
                                                textFormat: Text.PlainText
                                                wrapMode: Text.Wrap
                                                color: page.theme.accent
                                            }
                                        }
                                        // The bigger task it is a step of, and its project.
                                        Label {
                                            readonly property var task: page.shown && page.shown.now.now ? page.shown.now.now : null

                                            visible: task !== null && text !== ""
                                            Layout.fillWidth: true
                                            text: task ? [task.parent].concat(task.projects).filter(t => t !== "").join("  ·  ") : ""
                                            textFormat: Text.PlainText
                                            wrapMode: Text.Wrap
                                            color: page.theme.muted
                                        }
                                        Repeater {
                                            model: page.shown && page.shown.now.now ? page.shown.now.why.concat(page.shown.now.picked !== "" ? [page.shown.now.picked] : []) : []

                                            delegate: Label {
                                                required property string modelData

                                                Layout.fillWidth: true
                                                text: modelData
                                                textFormat: Text.PlainText
                                                wrapMode: Text.Wrap
                                                color: page.theme.muted
                                            }
                                        }
                                        Label {
                                            readonly property var task: page.shown && page.shown.now.now ? page.shown.now.now : null

                                            visible: task !== null && text !== ""
                                            Layout.fillWidth: true
                                            text: task ? [task.estimate, task.stopped, task.steps].filter(t => t !== "").join("  ·  ") : ""
                                            textFormat: Text.PlainText
                                            wrapMode: Text.Wrap
                                            color: page.theme.text
                                        }
                                        Flow {
                                            visible: page.shown !== null && page.shown.now.now !== null
                                            Layout.fillWidth: true
                                            spacing: 6

                                            Button {
                                                text: page.sioul.text("task-start")
                                                icon.name: "chronometer-start"
                                                icon.color: page.theme.accentText
                                                highlighted: true
                                                onClicked: nowStart.now().popup()

                                                Later {
                                                    id: nowStart

                                                    sourceComponent: Component {
                                                        SioulMenu {
                                                            id: nowStartForm

                                                            Repeater {
                                                                model: [2, 15, 25, 45, 0]

                                                                delegate: MenuItem {
                                                                    required property int modelData

                                                                    text: page.theme.plain(modelData === 2 ? page.sioul.text("focus-two") : modelData === 0 ? page.sioul.text("focus-open-ended") : page.sioul.textWith("focus-for", "minutes", String(modelData)))
                                                                    onTriggered: page.focusOn(page.shown.now.now.uid, modelData)
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                            Button {
                                                text: page.sioul.text("task-done")
                                                icon.name: "task-complete"
                                                icon.color: page.theme.text
                                                onClicked: page.sioul.setTaskStatus(page.shown.now.now.uid, "completed")
                                            }
                                            // Put off… (the light cards): the same menu as a task's card (PutOffMenu.qml):
                                            // Not now, later today; Not today, tomorrow, absent when it is not
                                            // negotiable; Do at…, its card's time chosen; Give up, with Undo.
                                            Button {
                                                id: nowPutOff

                                                objectName: "nowPutOff"
                                                flat: true
                                                text: page.sioul.text("task-put-off")
                                                onClicked: nowPutOffMenu.now().popup(nowPutOff, 0, nowPutOff.height)

                                                Later {
                                                    id: nowPutOffMenu

                                                    sourceComponent: Component {
                                                        PutOffMenu {
                                                            id: nowMenu

                                                            readonly property var task: page.shown && page.shown.now ? page.shown.now.now : null

                                                            sioul: page.sioul
                                                            theme: page.theme
                                                            firm: nowMenu.task !== null && nowMenu.task.non_negotiable === true
                                                            repeats: nowMenu.task !== null && nowMenu.task.repeats === true
                                                            canGiveUp: nowMenu.task !== null && !nowMenu.task.read_only
                                                            openSteps: nowMenu.task !== null ? nowMenu.task.open_steps || 0 : 0
                                                            // A routine's turn, read as its card reads it (chores-routines §4.5).
                                                            routine: nowMenu.task !== null && nowMenu.task.routine === true
                                                            uid: nowMenu.task !== null ? nowMenu.task.uid : ""
                                                            worked: nowMenu.task !== null && nowMenu.task.worked === true
                                                            tight: nowMenu.task !== null ? nowMenu.task.undone || "" : ""
                                                            limited: nowMenu.task !== null && nowMenu.task.limited === true
                                                            onNotNow: page.sioul.notNow(nowMenu.task.uid)
                                                            // « Après… »: the moment chosen (tasks-availability §6.4).
                                                            canAfter: true
                                                            onAfter: page.askAfter(nowMenu.task.uid, nowPutOff)
                                                            onNotToday: page.sioul.notToday(nowMenu.task.uid)
                                                            // Its card's own "Do at…": the task opened, its time asked there.
                                                            onDoAt: {
                                                                const uid = nowMenu.task.uid
                                                                page.open(uid)
                                                                Qt.callLater(() => {
                                                                    if (page.panel && page.panel.uid === uid)
                                                                        page.panel.askDoAt()
                                                                })
                                                            }
                                                            onGiveUp: page.sioul.setTaskStatus(nowMenu.task.uid, "cancelled")
                                                        }
                                                    }
                                                }
                                            }
                                            // Its details, before saying yes: nothing starts.
                                            Button {
                                                flat: true
                                                text: page.sioul.text("ui-details")
                                                icon.name: "view-list-details"
                                                icon.color: page.theme.text
                                                onClicked: page.open(page.shown.now.now.uid)
                                            }
                                            Button {
                                                width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                                                flat: true
                                                text: page.sioul.text("task-hard")
                                                onClicked: hardMenu.now().popup()

                                                // What makes it hard: one matching help each.
                                                Later {
                                                    id: hardMenu

                                                    sourceComponent: Component {
                                                        SioulMenu {
                                                            id: hardMenuForm

                                                            MenuItem {
                                                                text: page.sioul.text("task-hard-how")
                                                                onTriggered: page.open(page.shown.now.now.uid)
                                                            }
                                                            MenuItem {
                                                                text: page.sioul.text("task-hard-big")
                                                                onTriggered: {
                                                                    page.open(page.shown.now.now.uid)
                                                                    Qt.callLater(() => page.panel.addStep())
                                                                }
                                                            }
                                                            // Two minutes offered below the card; only Start starts the time.
                                                            MenuItem {
                                                                text: page.sioul.text("task-hard-dread")
                                                                onTriggered: page.twoOffered = page.shown.now.now.uid
                                                            }
                                                            MenuItem {
                                                                text: page.sioul.text("task-hard-boring")
                                                                onTriggered: page.twoOffered = page.shown.now.now.uid
                                                            }
                                                            MenuItem {
                                                                text: page.sioul.text("task-hard-energy")
                                                                onTriggered: page.sioul.setWeather("fog")
                                                            }
                                                            // A message to who helps with its project (HandOver.qml).
                                                            MenuItem {
                                                                objectName: "taskHardSomeone"
                                                                text: page.sioul.text("task-hard-someone")
                                                                onTriggered: page.window.askHelp(page.shown.now.now.uid)
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        RowLayout {
                                            visible: page.shown !== null && page.shown.now.now !== null && page.twoOffered === page.shown.now.now.uid
                                            Layout.fillWidth: true
                                            spacing: 8

                                            Label {
                                                Layout.fillWidth: true
                                                // Its own width, not its text's: it wraps beside the button on a phone.
                                                Layout.preferredWidth: 120
                                                text: page.sioul.text("task-hard-two")
                                                wrapMode: Text.Wrap
                                                color: page.theme.muted
                                            }
                                            Button {
                                                text: page.sioul.text("focus-two")
                                                icon.name: "chronometer-start"
                                                icon.color: page.theme.text
                                                onClicked: {
                                                    page.twoOffered = ""
                                                    page.focusOn(page.shown.now.now.uid, 2)
                                                }
                                            }
                                        }
                                    }
                                }

                                // After a heavy step: something that gives back, offered.
                                Label {
                                    visible: page.shown !== null && page.shown.now.rest !== null
                                    text: page.sioul.text("task-rest-offer")
                                    font.pixelSize: 13
                                    color: page.theme.muted
                                    Layout.topMargin: 4
                                }
                                TaskRow {
                                    visible: page.shown !== null && page.shown.now.rest !== null && page.window.moment.reason !== "free-time"
                                    Layout.fillWidth: true
                                    task: page.shown && page.shown.now.rest ? page.shown.now.rest : ({ uid: "", title: "", status: "", due: "", estimate: "", steps: "", waits: "", stopped: "", list: "", done_on: "", read_only: true, has_steps: false })
                                    theme: page.theme
                                    sioul: page.sioul
                                    actsOff: page.taskActs
                                    compact: true
                                    onOpen: uid => page.open(uid)
                                    onMenu: task => taskMenu.now().show(task)
                                    onTick: page.tick(page.shown.now.rest)
                                }

                                // The one after it, in a line; in free time, nothing to finish (docs/pauses.md).
                                Label {
                                    visible: page.shown !== null && page.shown.now.then !== null && page.window.moment.reason !== "free-time"
                                    text: page.sioul.text("task-then")
                                    font.pixelSize: 13
                                    color: page.theme.muted
                                    Layout.topMargin: 4
                                }
                                TaskRow {
                                    visible: page.shown !== null && page.shown.now.then !== null && page.window.moment.reason !== "free-time"
                                    Layout.fillWidth: true
                                    task: page.shown && page.shown.now.then ? page.shown.now.then : ({ uid: "", title: "", status: "", due: "", estimate: "", steps: "", waits: "", stopped: "", list: "", done_on: "", read_only: true, has_steps: false })
                                    theme: page.theme
                                    sioul: page.sioul
                                    actsOff: page.taskActs
                                    compact: true
                                    onOpen: uid => page.open(uid)
                                    onMenu: task => taskMenu.now().show(task)
                                    onTick: page.tick(page.shown.now.then)
                                }

                                // Behind a key: two other choices, what is started, done this week.
                                Repeater {
                                    model: page.window.moment.reason === "free-time" ? [] : [
                                        // What was put back for later today, never out of sight on its day (§4.4).
                                        { key: "later", label: "task-later-today", items: page.shown && page.shown.now.put_back ? page.shown.now.put_back : [] },
                                        { key: "others", label: "task-other-choices", items: page.shown ? page.shown.now.others : [] },
                                        { key: "started", label: "task-started", items: page.shown ? page.shown.now.started : [] },
                                        { key: "joy", label: "task-joy", items: page.shown ? page.shown.now.joy : [] },
                                        { key: "done", label: "task-done-week", items: page.shown ? page.shown.now.done_week : [] }
                                    ]

                                    delegate: ColumnLayout {
                                        id: fold

                                        required property var modelData
                                        readonly property string placeKey: fold.modelData.key
                                        readonly property bool open: fold.modelData.key === "later" ? page.laterShown : fold.modelData.key === "others" ? page.othersShown : fold.modelData.key === "started" ? page.startedShown : fold.modelData.key === "joy" ? page.joyShown : page.doneShown

                                        visible: fold.modelData.items.length > 0
                                        Layout.fillWidth: true
                                        spacing: 2

                                        BareButton {
                                            flat: true
                                            text: (fold.open ? "▾  " : "▸  ") + page.sioul.text(fold.modelData.label)
                                            objectName: "nowFold:" + fold.modelData.key
                                            onClicked: {
                                                if (fold.modelData.key === "later")
                                                    page.laterShown = !page.laterShown
                                                else if (fold.modelData.key === "others")
                                                    page.othersShown = !page.othersShown
                                                else if (fold.modelData.key === "started")
                                                    page.startedShown = !page.startedShown
                                                else if (fold.modelData.key === "joy")
                                                    page.joyShown = !page.joyShown
                                                else
                                                    page.doneShown = !page.doneShown
                                            }
                                        }
                                        Repeater {
                                            model: fold.open ? fold.modelData.items : []

                                            delegate: TaskRow {
                                                required property var modelData
                                                readonly property string placeKey: modelData.uid

                                                Layout.fillWidth: true
                                                task: modelData
                                                theme: page.theme
                                                sioul: page.sioul
                                                actsOff: page.taskActs
                                                compact: true
                                                selected: page.opened === modelData.uid
                                                onOpen: uid => page.open(uid)
                                                // Put back: « Reprendre maintenant » first (§4.4).
                                                onMenu: task => fold.modelData.key === "later" ? resumeMenu.show(task) : taskMenu.now().show(task)
                                                onTick: page.tick(modelData)
                                            }
                                        }
                                    }
                                }
                                Repeater {
                                    model: page.shown ? page.shown.now.loops.concat(page.shown.now.wip !== "" ? [page.shown.now.wip] : []) : []

                                    delegate: Label {
                                        required property string modelData

                                        Layout.fillWidth: true
                                        text: modelData
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        color: page.theme.muted
                                    }
                                }
                                // Out of energy before the list is done: today's tasks
                                // move to their next day, and work rests until it is back.
                                Button {
                                    Layout.fillWidth: true
                                    Layout.maximumWidth: implicitWidth
                                    visible: page.shown !== null && !page.shown.quiet
                                    Layout.topMargin: 12
                                    Layout.alignment: Qt.AlignHCenter
                                    flat: true
                                    text: page.sioul.text("done-button")
                                    icon.name: "task-complete"
                                    icon.color: page.theme.text
                                    ToolTip.visible: hovered
                                    ToolTip.text: page.sioul.text("done-button-help")
                                    ToolTip.delay: 500
                                    onClicked: page.stopForToday()
                                }
                                // The day as a whole: the Day's tab, the Agenda's Day; a link (Link.qml).
                                Link {
                                    objectName: "nowDayInAgenda"
                                    Layout.alignment: Qt.AlignHCenter
                                    theme: page.theme
                                    text: page.sioul.text("task-day-in-agenda")
                                    onActivated: page.mode = "day"
                                }
                            }
                        }
                    }
                }

                // The day: the page one writes on (bullet journal 15o, DayPage.qml), what Sioul
                // places on the day above the lines written; its clock shows the hours in place,
                // the Agenda's Day itself (the unified agenda, part 5). Made the first time it is shown.
                Loader {
                    id: dayLoader

                    active: page.made["day"] === true
                    sourceComponent: Component {
                        DayPage {
                            objectName: "tasksDayPage"
                            sioul: page.sioul
                            theme: page.theme
                            window: page.window
                        }
                    }
                }

                // The routines (chores-routines R5): today's turns, those at rest, those offered.
                // Made the first time it is shown.
                Loader {
                    id: routinesLoader

                    active: page.made["routines"] === true
                    sourceComponent: Component {
                        ScrollView {
                            contentWidth: availableWidth
                            RoutinesView {
                                width: parent.width
                                sioul: page.sioul
                                theme: page.theme
                                model: page.shown && page.shown.routines ? page.shown.routines : ({})
                                stoppedShown: page.routineStates.indexOf("stopped") >= 0
                                words: page.query.trim()
                                onPlayed: routine => page.window.playRoutine(routine)
                                // The admin hours' sequence, made with the tab on the plan's thread (`admin_play`,
                                // review 24 R24-13): never a plan made on the window's thread.
                                onPlayAdmin: {
                                    if (model.admin_play)
                                        page.window.playRoutine(model.admin_play)
                                }
                                onOpened: uid => page.open(uid)
                                onNewAsked: page.startRoutine()
                                onPlanAsked: (uid, title, run) => planRun.now().show(uid, title, run)
                                onFormAsked: which => {
                                    if (which === "collections")
                                        binsForm.now().show()
                                }
                            }
                        }
                    }
                }

                // The list: every open task, a bigger one followed by its steps.
                // Made the first time it is shown.
                Loader {
                    id: listView

                    active: page.made["list"] === true
                    sourceComponent: Component {
                        ColumnLayout {
                            // Its rows' view, for its kept scroll (KeptScroll.qml).
                            readonly property Item rowsView: groups

                            spacing: 8

                            // A task added, changed, done or deleted: the list keeps its place (ListPlace.qml).
                            ListPlace {
                                id: groupsPlace

                                view: groups
                                source: page.shown ? page.shown.list.groups : []
                                key: "title"
                                scope: [page.display, page.criteria, page.query]
                            }
                            // Nothing for what is asked: said; « Tout montrer » is in the head.
                            Label {
                                objectName: "tasksNoneFound"
                                visible: page.shown !== null && page.listed === 0 && (page.query.trim() !== "" || head.filtersSet > 0)
                                Layout.fillWidth: true
                                text: page.sioul.text("things-none-found")
                                wrapMode: Text.Wrap
                                color: page.theme.muted
                            }
                            ListView {
                                id: groups

                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                clip: true
                                spacing: 14
                                model: groupsPlace.rows
                                onModelChanged: Qt.callLater(page.rowsRead)
                                ScrollBar.vertical: ScrollBar {}

                                delegate: ColumnLayout {
                                    id: group

                                    required property var modelData

                                    width: groups.width - 12
                                    spacing: 2

                                    // Its project's or its list's name: wrapped within the list, two
                                    // lines at most, never widening it past a phone's screen.
                                    Label {
                                        visible: group.modelData.title !== ""
                                        Layout.fillWidth: true
                                        Layout.preferredWidth: 0
                                        text: group.modelData.title
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        maximumLineCount: 2
                                        elide: Text.ElideRight
                                        font.weight: Font.DemiBold
                                        font.pixelSize: 16
                                        color: page.theme.text
                                    }
                                    Repeater {
                                        model: group.modelData.rows

                                        delegate: TaskRow {
                                            required property var modelData
                                            required property int index
                                            readonly property string placeKey: modelData.uid

                                            Layout.fillWidth: true
                                            task: modelData
                                            theme: page.theme
                                            sioul: page.sioul
                                            actsOff: page.taskActs
                                            startsGroup: index === 0
                                            depth: modelData.depth
                                            folds: true
                                            selected: page.opened === modelData.uid
                                            pickable: true
                                            picked: page.picked[modelData.uid] !== undefined
                                            // Choosing: a click or a tap picks it, never opens it.
                                            selecting: page.choosing
                                            onPick: (uid, range) => page.pick(uid, range)
                                            onPickNext: (uid, by) => page.pickNext(uid, by)
                                            carries: true
                                            onCarry: (uid, way) => page.carryInList(uid, way)
                                            onOpen: uid => page.open(uid)
                                            onMenu: task => taskMenu.now().show(task)
                                            onTick: page.tick(modelData)
                                            onFold: (uid, open) => page.sioul.foldTask(uid, open)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // The board: free to start, started, waiting, done. Cards move by dragging.
                // Made the first time it is shown.
                Loader {
                    active: page.made["board"] === true
                    sourceComponent: Component {
                        ColumnLayout {
                            id: boardView

                            // A card dropped on a column: started, done, or free again.
                            function dropAt(point, task) {
                                for (let i = 0; i < boardColumns.count; ++i) {
                                    const column = boardColumns.itemAt(i)
                                    const local = column.mapFromItem(null, point.x, point.y)
                                    if (local.x < 0 || local.y < 0 || local.x > column.width || local.y > column.height)
                                        continue
                                    const status = page.columnStatus[page.shown.board.columns[i].id]
                                    if (status && status !== task.status)
                                        page.sioul.setTaskStatus(task.uid, status)
                                }
                            }

                            spacing: 6

                            Label {
                                visible: page.shown !== null && page.shown.board.wip !== ""
                                Layout.fillWidth: true
                                text: page.shown ? page.shown.board.wip : ""
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                color: page.theme.muted
                            }
                            // A card moved, added or done: the board keeps its place on a phone, each
                            // column its own on a computer (ListPlace.qml).
                            ListPlace {
                                id: boardPlace

                                view: board
                                source: page.shown ? page.shown.board.columns : []
                            }
                            // Side by side; on a phone, one under the other, the board scrolled whole.
                            Flickable {
                                id: board

                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                clip: true
                                contentWidth: width
                                contentHeight: page.narrow ? boardGrid.implicitHeight : height
                                interactive: page.narrow && page.dragging === null
                                boundsBehavior: Flickable.StopAtBounds

                                GridLayout {
                                    id: boardGrid

                                    width: board.width
                                    height: page.narrow ? implicitHeight : board.height
                                    columns: page.narrow ? 1 : Math.max(1, boardColumns.count)
                                    columnSpacing: 10
                                    rowSpacing: 10

                                    Repeater {
                                        id: boardColumns

                                        // The columns without their cards: a card changed leaves the columns as
                                        // they are (an array equal to the last is not made anew), each its scroll.
                                        model: boardPlace.rows.map(c => ({ id: c.id, title: c.title }))

                                        delegate: Rectangle {
                                            id: column

                                            required property var modelData
                                            readonly property string columnId: column.modelData.id
                                            readonly property var cardsNow: (boardPlace.rows.find(c => c.id === column.columnId) || { cards: [] }).cards
                                            readonly property bool target: {
                                                if (page.dragging === null || column.columnId === "waiting")
                                                    return false
                                                const local = column.mapFromItem(null, page.dragPoint.x, page.dragPoint.y)
                                                return local.x >= 0 && local.y >= 0 && local.x <= column.width && local.y <= column.height
                                            }

                                            Layout.fillWidth: true
                                            Layout.fillHeight: !page.narrow
                                            Layout.preferredWidth: 1
                                            Layout.preferredHeight: page.narrow ? columnContent.implicitHeight + 16 : -1
                                            radius: page.theme.radius
                                            color: column.target ? page.theme.surface : "transparent"
                                            border.color: column.target ? page.theme.accent : page.theme.line

                                            ColumnLayout {
                                                id: columnContent

                                                anchors.fill: parent
                                                anchors.margins: 8
                                                spacing: 6

                                                Label {
                                                    text: column.modelData.title
                                                    textFormat: Text.PlainText
                                                    font.weight: Font.DemiBold
                                                    color: page.theme.text
                                                }
                                                ListPlace {
                                                    id: cardsPlace

                                                    view: cards
                                                    source: column.cardsNow
                                                    key: "uid"
                                                }
                                                ListView {
                                                    id: cards

                                                    Layout.fillWidth: true
                                                    Layout.fillHeight: !page.narrow
                                                    // On a phone, every card: the board scrolls, not the column.
                                                    Layout.preferredHeight: page.narrow ? cards.contentHeight : -1
                                                    clip: true
                                                    spacing: 4
                                                    // On a phone, with the board's own (its place is the board's).
                                                    model: page.narrow ? column.cardsNow : cardsPlace.rows
                                                    onModelChanged: Qt.callLater(page.rowsRead)
                                                    interactive: !page.narrow && page.dragging === null

                                                    delegate: Item {
                                                        id: holder

                                                        required property var modelData
                                                        readonly property string placeKey: holder.modelData.uid

                                                        width: cards.width
                                                        height: card.implicitHeight

                                                        TaskRow {
                                                            id: card

                                                            width: parent.width
                                                            task: holder.modelData
                                                            theme: page.theme
                                                            sioul: page.sioul
                                                            actsOff: page.taskActs
                                                            compact: true
                                                            folds: true
                                                            selected: page.opened === holder.modelData.uid
                                                            opacity: page.dragging !== null && page.dragging.uid === holder.modelData.uid ? 0.4 : 1
                                                            onOpen: uid => page.open(uid)
                                                            onMenu: task => taskMenu.now().show(task)
                                                            onTick: page.tick(holder.modelData)
                                                            carries: true
                                                            onCarry: (uid, way) => page.carryOnBoard(uid, way)
                                                            onFold: (uid, open) => page.sioul.foldTask(uid, open)
                                                        }
                                                        // With a mouse only: on a touch screen a drag scrolls the board.
                                                        // A folded task stands for its steps: it moves by them, never itself.
                                                        DragHandler {
                                                            id: drag

                                                            target: null
                                                            enabled: !holder.modelData.read_only && !holder.modelData.folded
                                                            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                                                            onActiveChanged: {
                                                                if (drag.active) {
                                                                    page.dragging = holder.modelData
                                                                } else {
                                                                    boardView.dropAt(page.dragPoint, holder.modelData)
                                                                    page.dragging = null
                                                                }
                                                            }
                                                            onCentroidChanged: page.dragPoint = drag.centroid.scenePosition
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // The timeline: each open task on the days the plan gives it.
                // Made the first time it is shown.
                Loader {
                    active: page.made["timeline"] === true
                    sourceComponent: Component {
                        TaskTimeline {
                            sioul: page.sioul
                            theme: page.theme
                            timeline: page.shown ? page.shown.timeline : null
                            today: page.window.today
                            opened: page.opened
                            onOpen: uid => page.open(uid)
                            onMenu: task => taskMenu.now().show(task)
                            onFold: (uid, open) => page.sioul.foldTask(uid, open)
                        }
                    }
                }
            }
        }
    }

    Later {
        id: doneDialog

        sourceComponent: Component {
            DoneDialog {
                id: doneDialogForm

                sioul: page.sioul
                theme: page.theme
                window: page.window
            }
        }
    }

    // Right click on a task: open it, or tie it to something new or something that exists.
    Later {
        id: taskMenu

        sourceComponent: Component {
            SioulMenu {
                id: taskMenuForm

                property var target: null
                readonly property var source: taskMenuForm.target ? { uri: "sioul:task/" + encodeURIComponent(taskMenuForm.target.uid), kind: "task", key: taskMenuForm.target.uid, title: taskMenuForm.target.title } : null

                function show(task) {
                    taskMenuForm.target = task
                    taskMenuForm.popup()
                }

                MenuItem {
                    text: page.sioul.text("ui-details")
                    onTriggered: page.open(taskMenuForm.target.uid)
                }
                // Its timer, from any view, whatever it is for and whatever the hour: time spent
                // on admin and leisure counts as work's does (docs/capacity.md), as on its card.
                SioulMenu {
                    objectName: "taskStartMenu"
                    enabled: taskMenuForm.target !== null && !taskMenuForm.target.read_only && taskMenuForm.target.has_steps !== true && taskMenuForm.target.status !== "completed" && taskMenuForm.target.status !== "cancelled"
                    title: page.sioul.text("task-start")

                    Repeater {
                        model: [2, 15, 25, 45, 0]

                        delegate: MenuItem {
                            required property int modelData

                            objectName: "taskStart:" + modelData
                            text: page.theme.plain(modelData === 2 ? page.sioul.text("focus-two") : modelData === 0 ? page.sioul.text("focus-open-ended") : page.sioul.textWith("focus-for", "minutes", String(modelData)))
                            onTriggered: page.focusOn(taskMenuForm.target.uid, modelData)
                        }
                    }
                }
                // How important it is, in one gesture, with Undo.
                SioulMenu {
                    objectName: "taskImportanceMenu"
                    enabled: taskMenuForm.target !== null && !taskMenuForm.target.read_only && taskMenuForm.target.status !== "completed" && taskMenuForm.target.status !== "cancelled"
                    title: page.sioul.text("task-importance")

                    Repeater {
                        model: ["important", "normal", "can-wait"]

                        delegate: MenuItem {
                            required property string modelData

                            objectName: "taskImportance:" + modelData
                            text: page.sioul.text("task-importance-" + modelData)
                            checkable: true
                            checked: taskMenuForm.target !== null && (taskMenuForm.target.importance || "normal") === modelData
                            onTriggered: page.sayImportance(taskMenuForm.target, modelData)
                        }
                    }
                }
                MenuSeparator {}
                AddMenu {
                    sioul: page.sioul
                    window: page.window
                    source: taskMenuForm.source
                }
                MenuItem {
                    text: page.sioul.text("ui-link-existing")
                    onTriggered: page.window.linkFrom(taskMenuForm.source)
                }
                MenuSeparator {}
                // A step of another, found by its title in its form; a task of its own again (docs/tasks.md, "Composed tasks").
                MenuItem {
                    objectName: "taskMakeStepOf"
                    enabled: taskMenuForm.target !== null && !taskMenuForm.target.read_only
                    text: page.sioul.text("task-make-step-of")
                    onTriggered: {
                        page.open(taskMenuForm.target.uid)
                        page.askStepOf()
                    }
                }
                MenuItem {
                    objectName: "taskMakeOwnMenu"
                    visible: taskMenuForm.target !== null && (taskMenuForm.target.depth || 0) > 0
                    height: visible ? implicitHeight : 0
                    enabled: taskMenuForm.target !== null && !taskMenuForm.target.read_only
                    text: page.sioul.text("task-make-own")
                    onTriggered: {
                        const answer = JSON.parse(page.sioul.makeStepOf(taskMenuForm.target.uid, "", false) || "{}")
                        if (answer.error)
                            page.sioul.status = answer.error
                    }
                }
            }
        }
    }

    // The card being dragged, under the pointer.
    Rectangle {
        visible: page.dragging !== null
        x: page.dragPoint.x - page.mapToItem(null, 0, 0).x + 8
        y: page.dragPoint.y - page.mapToItem(null, 0, 0).y + 8
        width: ghost.implicitWidth + 20
        height: ghost.implicitHeight + 12
        radius: page.theme.radius
        color: page.theme.surface
        border.color: page.theme.accent

        Label {
            id: ghost

            anchors.centerIn: parent
            text: page.dragging ? page.dragging.title : ""
            textFormat: Text.PlainText
            color: page.theme.text
        }
    }

    Later {
        id: routinesDialog

        sourceComponent: Component {
            RoutinesDialog {
                id: routinesDialogForm

                sioul: page.sioul
                theme: page.theme
                window: page.window
                onPlay: routine => page.window.playRoutine(routine)
            }
        }
    }

    // « Prévoir… » of the tab « Routines ».
    Later {
        id: planRun

        sourceComponent: Component {
            PlanRun {
                sioul: page.sioul
                theme: page.theme
            }
        }
    }

    // « Autre jour… », beside Undo once an offered routine is added: the day of its first run.
    Later {
        id: firstRun

        sourceComponent: Component {
            FirstRun {
                sioul: page.sioul
                theme: page.theme
            }
        }
    }
    Connections {
        target: page.sioul
        ignoreUnknownSignals: true

        function onRoutineTaken(uid, title, day, line) {
            if (page.window)
                page.window.undoShow = { line: line, words: page.sioul.text("routine-first-other"), icon: "view-calendar-day", show: () => firstRun.now().show(uid, title, day) }
        }
    }

    // « Collectes », from the offered bins (bins.rs).
    Later {
        id: binsForm

        sourceComponent: Component {
            BinsForm {
                sioul: page.sioul
                theme: page.theme
            }
        }
    }

    // Asleep: over Now alone, one line, and Now's tasks if you ask; the tabs
    // stay in reach, the other tabs show everything, and a thought is noted
    // for later in the line under the tabs, which says so then.
    RestCover {
        objectName: "tasksRest"
        parent: nowView
        z: 1
        visible: page.rest
        sioul: page.sioul
        theme: page.theme
        line: page.window.moment.line
        onShown: {
            page.anyway = true
            page.sioul.showTasksAnyway(true)
        }
    }

    // A task's word from its row's menu: the batch's act on this one alone, off the window's
    // thread, with its Undo; what it leaves out is said with why.
    function sayImportance(task, word) {
        if (task === null || word === (task.importance || "normal"))
            return
        const things = [{ thing: "task", key: task.key || "", uid: task.uid }], asked = { importance: word }
        page.taskActs.act("batch", { things: things, asked: asked }, () => page.sioul.changeThings(JSON.stringify(things), JSON.stringify(asked)), answer => {
            const left = (answer.left || []).map(l => l.line).join(" ")
            if (answer.error || answer.said || left !== "")
                page.sioul.status = answer.error || answer.said || left
        })
    }

    // « Après… » (tasks-availability §6.4): its chooser, made the first time it is asked.
    function askAfter(uid, anchor) {
        if (afterChooser.item === null)
            afterChooser.setSource("AfterChooser.qml", { sioul: page.sioul, theme: page.theme, anchor: anchor })
        else
            afterChooser.item.anchor = anchor
        afterChooser.item.ask(uid)
    }
    Loader {
        id: afterChooser
    }

    // A task put back for later today: offered again now, or opened (tasks-availability §4.4).
    SioulMenu {
        id: resumeMenu

        objectName: "nowResumeMenu"
        property var task: null

        function show(task) {
            resumeMenu.task = task
            resumeMenu.popup()
        }

        MenuItem {
            objectName: "nowResume"
            text: page.sioul.text("task-resume-now")
            onTriggered: page.sioul.resumeNow(resumeMenu.task.uid)
        }
        MenuItem {
            text: page.sioul.text("day-line-open")
            onTriggered: page.open(resumeMenu.task.uid)
        }
    }
}
