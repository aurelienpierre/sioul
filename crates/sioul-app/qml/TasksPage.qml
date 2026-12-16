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
    readonly property real cardRoom: page.mode === "day" && page.agendaDay ? page.agendaDay.cardRoom : page.listLeast
    // The day's tab: the Agenda's Day, once made (main.qml reads and reloads the agenda shown).
    readonly property var agendaDay: dayLoader.item
    property alias routines: routinesDialog
    // "now", "day", "list", "board", "timeline", "search" (ThingSearch.qml).
    property string mode: "now"
    // The Search tab: its own project, type and category, so the page's three, their fold on a
    // phone are not shown and take no room (20 November 2026).
    readonly property bool searching: page.mode === "search"
    // The Search tab's search, once made (main.qml's pictures).
    readonly property var searchItem: tasksSearchLoader.item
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
        // Kept on this device for the next start (`keptModes`); Search is never given back.
        if (page.keptModes.indexOf(page.mode) >= 0 && typeof page.sioul.setViewText === "function")
            page.sioul.setViewText("tasks-mode", page.mode)
    }
    // The tabs given back at the start as this device left them (docs/android.md, "Starting").
    readonly property var keptModes: ["now", "day", "list", "board", "timeline"]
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
    property string by: "project"
    property bool showDone: false
    property string query: ""
    property string projectFilter: ""
    // The list's selection for batch edits, by UID (BatchBar.qml): its
    // Select button, then a click or a tap on each row; Ctrl or Shift with a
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
    // On a phone, the project, kind and category filters folded behind one Filters button,
    // which says how many are set: the first task comes rows sooner. Unfolded by it.
    property alias filtersShown: head.filtersShown
    readonly property bool filtersFolded: head.filtersFolded
    readonly property int filtersSet: (page.projectFilter !== "" ? 1 : 0) + (page.kindFilter !== "" ? 1 : 0) + (page.categoryFilter !== "" ? 1 : 0) + (page.assigneeFilter !== "" ? 1 : 0)
    // What the list keeps beside an open card: `listLeast` pixels, where its
    // rows still hold on one line (the day's weather and its three choices, in
    // French); narrower, the card covers its right part (main.qml).
    readonly property real listLeast: 480
    readonly property int halfFlow: Math.floor((head.row.width - head.row.spacing) / 2)
    // One kind, one category; "" for all. Kept between sessions, as the choices above.
    readonly property string kindFilter: page.shown && page.shown.view ? page.shown.view.filter.kind : ""
    readonly property string categoryFilter: page.shown && page.shown.view ? page.shown.view.filter.category : ""
    // Whom the tasks shown are assigned to, by address (a card's for someone without one); "" for anyone.
    readonly property string assigneeFilter: page.shown && page.shown.view && page.shown.view.filter.assignee ? page.shown.view.filter.assignee : ""
    property bool restored: false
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

    // The choices as you left them, once, when the page first shows.
    onShownChanged: {
        if (page.restored || page.shown === null || !page.shown.view)
            return
        page.restored = true
        // "case": the grouping's name before the one name, "project".
        page.by = page.shown.view.by === "list" || page.shown.view.by === "deadline" ? page.shown.view.by : "project"
        page.showDone = page.shown.view.done
        page.projectFilter = page.shown.view.project || ""
    }
    // A card dragged on the board, and where.
    property var dragging: null
    property point dragPoint: Qt.point(0, 0)

    function open(uid) {
        page.window.openCard({ kind: "task", owner: uid })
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
        page.projectFilter = id
        page.mode = mode
        page.apply()
    }

    function apply() {
        page.sioul.showTasks(page.by, page.showDone, page.query, page.projectFilter)
    }

    // The selection emptied and Select off: after an act, or asked.
    function stopChoosing() {
        page.picked = ({})
        page.pickAnchor = ""
        page.selecting = false
    }

    // A row of the list picked or let go; with `range`, every row from the last one picked.
    function pick(uid, range) {
        const rows = page.shown ? page.shown.list.groups.reduce((all, g) => all.concat(g.rows), []) : []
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

    function tick(task) {
        const done = task.status === "completed" || task.status === "cancelled"
        page.sioul.setTaskStatus(task.uid, done ? "needs-action" : "completed")
    }

    function focusOn(uid, minutes) {
        page.sioul.focusStart(uid, minutes)
    }


    // "Done for today": the end of the work day's review first (DayReview.qml,
    // docs/reviews.md); its "Work done for today" closes the day as this button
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

            // The page's head (PageHead.qml): the ways to see tasks as tabs across the
            // page; under them Routines, then the filters, and the ⚙ last at the right,
            // never on a line of its own; on a phone, the filters folded behind "Filters".
            PageHead {
                id: head

                Layout.fillWidth: true
                sioul: page.sioul
                theme: page.theme
                foldsFilters: page.window.compact === true
                offersFilters: !page.searching
                filtersSet: page.filtersSet
                filtersName: "taskFilters"
                tabs: Tabs {
                    objectName: "taskModes"
                    name: page.sioul.text("ui-tasks")
                    Layout.fillWidth: true
                    theme: page.theme
                    model: ["now", "day", "list", "board", "timeline", "search"].map(m => ({ id: m, text: page.sioul.text("task-mode-" + m) }))
                    current: page.mode
                    onChosen: id => page.mode = id
                }
                // A new task, its full form; then Routines: steps played one at a time, what they are in its tip.
                navigation: [
                    Button {
                        objectName: "taskNew"
                        text: page.sioul.text("ui-new-task")
                        icon.name: "list-add"
                        icon.color: page.theme.text
                        onClicked: page.startNew(null)
                    },
                    // A list for tasks, where you choose: on a server of yours, or on this device.
                    ToolButton {
                        objectName: "taskNewList"
                        icon.name: "view-list-details"
                        icon.color: page.theme.text
                        display: AbstractButton.IconOnly
                        text: page.sioul.text("task-list-new")
                        Accessible.name: page.sioul.text("task-list-new")
                        ToolTip.visible: hovered
                        ToolTip.delay: 300
                        ToolTip.text: page.theme.plain(page.sioul.text("task-list-new"))
                        onClicked: page.newList()
                    },
                    Button {
                        text: page.sioul.text("routines")
                        icon.name: "media-playback-start"
                        ToolTip.visible: hovered
                        ToolTip.delay: 500
                        ToolTip.text: page.sioul.text("routines-tip")
                        Accessible.description: page.sioul.text("routines-tip")
                        onClicked: routinesDialog.now().show()
                    }
                ]
                settings: SettingsButton {
                    id: tasksSettings

                    sioul: page.sioul
                    theme: page.theme
                    view: "tasks"
                }

                // The board and the timeline: one project, or all.
                PlainComboBox {
                    readonly property var choices: [{ id: "", title: page.sioul.text("task-all-projects") }].concat(page.shown ? page.shown.projects : [])

                    objectName: "taskProjectFilter"
                    visible: !page.filtersFolded && !page.searching
                    // On a phone, two choices a line.
                    width: page.narrow ? page.halfFlow : 200
                    model: choices.map(c => page.theme.plain(c.title))
                    currentIndex: Math.max(0, choices.findIndex(c => c.id === page.projectFilter))
                    onActivated: index => {
                        page.projectFilter = choices[index].id
                        page.apply()
                    }
                }
                // One kind of task at a time: the calls together, the forms together.
                PlainComboBox {
                    id: kindChoice

                    // The kept kind is always among them, so the box shows what filters
                    // (one source of truth: never "all" while a kept value still filters).
                    readonly property var offered: page.shown ? page.shown.kinds : []
                    readonly property var choices: [{ id: "", label: page.sioul.text("task-filter-all") }].concat(offered).concat(page.kindFilter !== "" && !offered.some(c => c.id === page.kindFilter) ? [{ id: page.kindFilter, label: page.kindFilter }] : [])

                    objectName: "taskKindFilter"
                    visible: !page.filtersFolded && !page.searching
                    width: page.narrow ? page.halfFlow : 190
                    model: choices.map(c => page.theme.plain(c.label))
                    currentIndex: Math.max(0, choices.findIndex(c => c.id === page.kindFilter))
                    Accessible.name: page.sioul.text("task-kind")
                    ToolTip.visible: hovered
                    ToolTip.text: page.sioul.text("task-kind-help")
                    ToolTip.delay: 600
                    onActivated: index => page.sioul.filterTasks(choices[index].id, page.categoryFilter)
                }
                PlainComboBox {
                    // The kept category is always among them, even one on no open task, so the
                    // box shows what filters (a kept "any" shown while a category hid every task,
                    // 12 December 2026); shown whenever a category filters.
                    readonly property var offered: page.shown ? page.shown.categories : []
                    readonly property var choices: [""].concat(offered).concat(page.categoryFilter !== "" && !offered.some(c => c.toLowerCase() === page.categoryFilter.toLowerCase()) ? [page.categoryFilter] : [])

                    objectName: "taskCategoryFilter"
                    visible: (choices.length > 1 || page.categoryFilter !== "") && !page.filtersFolded && !page.searching
                    // As wide as its longest choice ("Toutes les catégories" was cut),
                    // within its line: on a phone, the line but the agendas' filter.
                    implicitContentWidthPolicy: ComboBox.WidestText
                    width: Math.min(Math.max(page.narrow ? page.halfFlow : 170, implicitWidth), page.narrow ? head.row.width - (tasksAgendas.visible ? tasksAgendas.width + head.row.spacing : 0) : 280)
                    model: choices.map(c => c === "" ? page.sioul.text("task-filter-any-category") : page.theme.plain(c))
                    currentIndex: Math.max(0, choices.findIndex(c => c.toLowerCase() === page.categoryFilter.toLowerCase()))
                    onActivated: index => page.sioul.filterTasks(page.kindFilter, choices[index])
                }
                // Whom they are assigned to (docs/tasks.md, "Assigned to"), in one or two words
                // when closed: « Me » (the default: yours, and those naming nobody in a list of
                // yours), each other person with a bare count in the menu (« Alex · 20 »),
                // « Everyone but me » (the tasks given to others alone), « Everyone » (every task,
                // chosen, never by itself). The kept person shows even when no open task offers
                // them (as the kind and category boxes do). It carries what the views leave out:
                // no line of its own (16 December 2026, "mind GUI real estate").
                PlainComboBox {
                    id: assigneeBox

                    readonly property var offered: page.shown && page.shown.assignees ? page.shown.assignees : []
                    readonly property var choices: [{ id: "", name: page.sioul.text("task-filter-assignee-me"), count: 0 }].concat(offered).concat(page.assigneeFilter !== "" && page.assigneeFilter !== "*" && page.assigneeFilter !== "others" && !offered.some(c => c.id === page.assigneeFilter) ? [{ id: page.assigneeFilter, name: page.assigneeFilter, count: 0 }] : []).concat([{ id: "others", name: page.sioul.text("task-filter-assignee-others"), count: 0 }, { id: "*", name: page.sioul.text("task-filter-assignee-any"), count: 0 }])

                    objectName: "taskAssigneeFilter"
                    visible: (offered.length > 0 || page.assigneeFilter !== "" || (page.shown && page.shown.not_yours > 0)) && !page.filtersFolded && !page.searching
                    width: page.narrow ? page.halfFlow : 190
                    // The menu: a person with how many open tasks name them; closed, the name alone.
                    model: choices.map(c => page.theme.plain(c.count > 0 ? c.name + " · " + c.count : c.name))
                    // Bound to `choices` itself, never through a property of its own: a new model resets
                    // the index, and only a binding on the choices sets it again (CI of 1fada6311).
                    displayText: page.theme.plain(choices[Math.max(0, choices.findIndex(c => c.id === page.assigneeFilter))].name)
                    currentIndex: Math.max(0, choices.findIndex(c => c.id === page.assigneeFilter))
                    Accessible.name: page.sioul.text("task-filter-assignee")
                    onActivated: index => {
                        page.sioul.filterTasksByAssignee(choices[index].id)
                        // A choice made in the list sets the index by hand: bound again, so that
                        // « Clear » or a kept choice dropped shows « Me » again (16 December 2026:
                        // the box said « Everyone » while yours alone showed).
                        assigneeBox.currentIndex = Qt.binding(() => Math.max(0, assigneeBox.choices.findIndex(c => c.id === page.assigneeFilter)))
                    }
                }
                // « Everyone » or « Everyone but me » chosen: said while the filters are folded,
                // so that others' tasks shown are never a surprise.
                Label {
                    objectName: "taskEveryoneShown"
                    visible: (page.assigneeFilter === "*" || page.assigneeFilter === "others") && page.filtersFolded && !page.searching
                    text: page.sioul.text(page.assigneeFilter === "others" ? "task-filter-assignee-others" : "task-filter-assignee-any")
                    color: page.theme.muted
                }
                // A kind, a category or a person filters: said, and cleared in one press, on a
                // phone too, where the boxes fold behind Filters (a kept category hid every task
                // with no sign of a filter, 12 December 2026).
                Button {
                    objectName: "taskFiltersClear"
                    visible: (page.kindFilter !== "" || page.categoryFilter !== "" || page.assigneeFilter !== "") && !page.searching
                    flat: true
                    text: page.sioul.text("task-filter-clear")
                    Accessible.name: text
                    onClicked: {
                        page.sioul.filterTasks("", "")
                        if (page.assigneeFilter !== "")
                            page.sioul.filterTasksByAssignee("")
                    }
                }
                // Which lists every view shows (several agendas): the agenda's one filter, its lists here;
                // Search follows it too, as a full view.
                AgendaFilter {
                    id: tasksAgendas

                    sioul: page.sioul
                    theme: page.theme
                    // Now follows the hours; the full views show every task whatever the hour.
                    byHand: page.mode !== "now"
                    shown: page.shown && page.shown.agendas ? (tasksAgendas.byHand && page.shown.agendas_full ? page.shown.agendas_full : page.shown.agendas) : ({ chosen: false, groups: [] })
                    narrow: page.narrow
                    // Named, as on the Agenda page, while there is room: List, Board and Gantt show by agenda.
                    iconOnly: page.narrow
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
                    Loader {
                        Layout.fillWidth: true
                        active: page.shown !== null && page.shown.no_list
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
                currentIndex: ["now", "day", "list", "board", "timeline", "search"].indexOf(page.mode)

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
                                Label {
                                    visible: page.shown !== null && page.shown.now.weather_note !== ""
                                    Layout.fillWidth: true
                                    text: page.shown ? page.shown.now.weather_note : ""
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
                                // first planned, said once, and Plan again beside it; nothing in an adaptive one.
                                RowLayout {
                                    objectName: "planSteady"
                                    visible: page.shown !== null && page.shown.steady === true
                                    Layout.fillWidth: true
                                    spacing: 6

                                    Label {
                                        Layout.fillWidth: true
                                        text: page.sioul.text("task-plan-steady")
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
                                                            onNotNow: page.sioul.notNow(nowMenu.task.uid)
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
                                    compact: true
                                    onOpen: uid => page.open(uid)
                                    onMenu: task => taskMenu.now().show(task)
                                    onTick: page.tick(page.shown.now.then)
                                }

                                // Behind a key: two other choices, what is started, done this week.
                                Repeater {
                                    model: page.window.moment.reason === "free-time" ? [] : [
                                        { key: "others", label: "task-other-choices", items: page.shown ? page.shown.now.others : [] },
                                        { key: "started", label: "task-started", items: page.shown ? page.shown.now.started : [] },
                                        { key: "joy", label: "task-joy", items: page.shown ? page.shown.now.joy : [] },
                                        { key: "done", label: "task-done-week", items: page.shown ? page.shown.now.done_week : [] }
                                    ]

                                    delegate: ColumnLayout {
                                        id: fold

                                        required property var modelData
                                        readonly property string placeKey: fold.modelData.key
                                        readonly property bool open: fold.modelData.key === "others" ? page.othersShown : fold.modelData.key === "started" ? page.startedShown : fold.modelData.key === "joy" ? page.joyShown : page.doneShown

                                        visible: fold.modelData.items.length > 0
                                        Layout.fillWidth: true
                                        spacing: 2

                                        BareButton {
                                            flat: true
                                            text: (fold.open ? "▾  " : "▸  ") + page.sioul.text(fold.modelData.label)
                                            onClicked: {
                                                if (fold.modelData.key === "others")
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
                                                compact: true
                                                selected: page.opened === modelData.uid
                                                onOpen: uid => page.open(uid)
                                                onMenu: task => taskMenu.now().show(task)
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

                // The day: the Agenda's Day itself, everything with a time in one place:
                // its timeline, its cards, its drags and its "+" (the unified agenda, part 5).
                // Made the first time it is shown.
                Loader {
                    id: dayLoader

                    active: page.made["day"] === true
                    sourceComponent: Component {
                        AgendaPage {
                            objectName: "tasksDay"
                            sioul: page.sioul
                            theme: page.theme
                            window: page.window
                            modes: ["day"]
                            mode: "day"
                            embedded: true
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

                            // On a phone the search and Select have a line of their own, the order and
                            // Done under it: one row was wider than the screen (468 points).
                            GridLayout {
                                objectName: "taskSearchRow"
                                Layout.fillWidth: true
                                columns: page.narrow ? 2 : 4
                                columnSpacing: 8
                                rowSpacing: 4

                                TextField {
                                    Layout.row: 0
                                    Layout.column: 0
                                    Layout.fillWidth: true
                                    Layout.preferredWidth: 0
                                    placeholderText: page.sioul.text("task-search")
                                    onTextEdited: {
                                        page.query = text
                                        page.apply()
                                    }
                                }
                                // Choosing tasks to change together: a box on each row, the bar at once.
                                Button {
                                    objectName: "tasksSelect"
                                    Layout.row: 0
                                    Layout.column: page.narrow ? 1 : 3
                                    checkable: true
                                    checked: page.choosing
                                    text: page.sioul.text("batch-select")
                                    ToolTip.visible: hovered
                                    ToolTip.delay: 600
                                    ToolTip.text: page.sioul.text("batch-select-tip")
                                    onToggled: {
                                        if (checked)
                                            page.selecting = true
                                        else
                                            page.stopChoosing()
                                        checked = Qt.binding(() => page.choosing)
                                    }
                                }
                                // By project, by list, or only the tasks with a date asked, the nearest first.
                                PlainComboBox {
                                    objectName: "taskListBy"

                                    readonly property var ways: ["project", "list", "deadline"]

                                    Layout.row: page.narrow ? 1 : 0
                                    Layout.column: page.narrow ? 0 : 1
                                    // On a phone it takes the room Done leaves, never more (360 points).
                                    Layout.fillWidth: page.narrow
                                    Layout.preferredWidth: page.narrow ? 0 : -1
                                    model: ways.map(w => page.sioul.text("task-by-" + w))
                                    currentIndex: Math.max(0, ways.indexOf(page.by))
                                    onActivated: index => {
                                        page.by = ways[index]
                                        page.apply()
                                    }
                                }
                                CheckBox {
                                    Layout.row: page.narrow ? 1 : 0
                                    Layout.column: page.narrow ? 1 : 2
                                    text: page.sioul.text("task-show-done")
                                    checked: page.showDone
                                    onToggled: {
                                        page.showDone = checked
                                        page.apply()
                                    }
                                }
                            }
                            // Select on, or several tasks picked: what changes for all of them, in one act with Undo.
                            BatchBar {
                                objectName: "tasksBatch"
                                Layout.fillWidth: true
                                sioul: page.sioul
                                theme: page.theme
                                things: page.pickedList
                                selecting: page.choosing
                                offers: "tasks"
                                projects: page.shown ? page.shown.projects.map(p => ({ id: p.id, label: p.title })) : []
                                kinds: page.shown ? page.shown.kinds : []
                                categories: page.shown ? page.shown.categories : []
                                lists: page.shown ? page.shown.lists.filter(l => l.tasks).map(l => ({ id: l.id, label: l.name, tasks: true, events: false, kept: l.kept || null })) : []
                                onCleared: page.stopChoosing()
                            }
                            // A task added, changed, done or deleted: the list keeps its place (ListPlace.qml).
                            ListPlace {
                                id: groupsPlace

                                view: groups
                                source: page.shown ? page.shown.list.groups : []
                                key: "title"
                                scope: [page.shown ? page.shown.view : null, page.query]
                            }
                            ListView {
                                id: groups

                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                clip: true
                                spacing: 14
                                model: groupsPlace.rows
                                ScrollBar.vertical: ScrollBar {}

                                delegate: ColumnLayout {
                                    id: group

                                    required property var modelData

                                    width: groups.width - 12
                                    spacing: 2

                                    // Its project's or its list's name: wrapped within the list, two
                                    // lines at most, never widening it past a phone's screen.
                                    Label {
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
                                            readonly property string placeKey: modelData.uid

                                            Layout.fillWidth: true
                                            task: modelData
                                            theme: page.theme
                                            sioul: page.sioul
                                            depth: modelData.depth
                                            folds: true
                                            selected: page.opened === modelData.uid
                                            pickable: true
                                            picked: page.picked[modelData.uid] !== undefined
                                            // Choosing: a click or a tap picks it, never opens it.
                                            selecting: page.choosing
                                            onPick: (uid, range) => page.pick(uid, range)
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
                                    const status = ({ "ready": "needs-action", "doing": "in-process", "done": "completed" })[page.shown.board.columns[i].id]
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
                                                            compact: true
                                                            folds: true
                                                            selected: page.opened === holder.modelData.uid
                                                            opacity: page.dragging !== null && page.dragging.uid === holder.modelData.uid ? 0.4 : 1
                                                            onOpen: uid => page.open(uid)
                                                            onMenu: task => taskMenu.now().show(task)
                                                            onTick: page.tick(holder.modelData)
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

                // Search (8 November 2026): tasks by words and filters, whatever the hour,
                // in the lists the page's filter shows. Made the first time it is shown; it
                // starts on the project, type and category of the other tabs.
                Loader {
                    id: tasksSearchLoader

                    objectName: "tasksSearch"
                    active: page.made["search"] === true

                    sourceComponent: Component {
                        ThingSearch {
                            sioul: page.sioul
                            theme: page.theme
                            window: page.window
                            which: "tasks"
                            upstream: ({ project: page.projectFilter, kind: page.kindFilter, category: page.categoryFilter })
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

    // "New task list…": the Agenda's form for a new agenda, for tasks alone; its place chosen there.
    Later {
        id: newListDialog

        sourceComponent: Component {
            SafeDialog {
                id: newListForm

                readonly property var setup: newListForm.opened ? JSON.parse(page.sioul.agendasSetup() || "{}") : ({})

                objectName: "taskNewListDialog"
                parent: Overlay.overlay
                anchors.centerIn: parent
                modal: true
                width: Math.min(480, newListForm.roomWidth - 2 * page.theme.gap)
                title: page.sioul.text("task-list-new-title")
                onOpened: listForm.begin("", "")

                contentItem: NewAgendaForm {
                    id: listForm

                    sioul: page.sioul
                    theme: page.theme
                    tasksOnly: true
                    accounts: newListForm.setup.accounts || []
                    persons: newListForm.setup.persons || ({})
                    // Made: in every list of lists once read again (the Tasks job follows the write).
                    onMade: place => newListForm.close()
                    onKept: newListForm.close()
                }
            }
        }
    }

    // "New task list…" opened (the page's head; the window's tests and pictures).
    function newList() {
        const dialog = newListDialog.now()
        dialog.open()
        return dialog
    }

    Later {
        id: routinesDialog

        sourceComponent: Component {
            RoutinesDialog {
                id: routinesDialogForm

                sioul: page.sioul
                theme: page.theme
                onPlay: routine => page.window.playRoutine(routine)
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
}
