// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Agenda's « Liste » (22 December 2026; docs/agenda.md, "Liste"): every
// event as a list, built as Tasks ▸ Liste is, on the views' one head
// (ViewHead.qml): the Agenda's tabs with ⋮ and ⚙ at their right, then one
// line: Chercher, « État » (Confirmé · À confirmer; Annulé unticked as
// usual), « Domaine », « Catégorie » (with « Sans catégorie »), « Projet »,
// « Agendas », « Plus de critères… » (two days, with or without guests),
// and the order (« Par date », « Par catégorie »). What comes first, the past
// under its quiet heading, what has no date last.
//
// The state, the domains, the categories, the project and the order are the
// view's one display (`viewdisplay`, view "agenda", which MCP's `view_display`
// reads and sets): the grids (Jour, Semaine, Mois) draw what it keeps, « Ce
// qui vient » never follows it. The words and the criteria belong to this
// visit. The events are found off the window's thread (`ask("agenda-list")`,
// `thingsearch::agenda_list`); a kept category no event holds any more is
// cleared. ⋮ ▸ « Sélectionner » picks rows for one act on all (BatchBar.qml).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: list

    required property var sioul
    required property var theme
    property var window: null
    // The page's tabs, as the Agenda's other views show them (Tabs.qml's model), and the one shown.
    property var tabs: []
    property string current: "list"
    // The views' tabs ride in the window's bar (a phone): none drawn here.
    property bool tabsInBar: false
    // A new event from here where « Nouveau » is out of sight (AgendaPage.qml's `newEvent`).
    property bool offersNewEvent: false

    // A tab chosen; « Nouvel événement » asked.
    signal chosen(string id)
    signal newEventAsked

    readonly property var usualStates: ["confirmed", "tentative"]
    // The view's display: as just chosen (`held`, until the answer comes), else as this device
    // keeps it (`keptDisplay`, read again whenever a display changes). Never an answer's: one
    // kept for other words (Asked.qml) was made with an older display (review-1 A2).
    property var held: null
    property var answered: null
    property var keptDisplay: list.kept()
    readonly property var display: list.held !== null ? list.held : list.complete(list.keptDisplay)
    // This visit's words and rarer criteria: two days, guests ("", "yes", "no").
    property string words: ""
    property string from: ""
    property string to: ""
    property string guests: ""
    // Every agenda, whatever the page's filter ("Show them all"): until the tab is left.
    property bool everyAgenda: false

    // What Rust answered ({projects, categories, lists, found, left_out, agendas, display, gone}).
    readonly property var shown: list.answered || ({ projects: [], kinds: [], categories: [], lists: [], found: [], left_out: 0, agendas: { chosen: false, groups: [] } })
    readonly property var found: list.shown.found || []
    readonly property int leftOut: list.shown.left_out || 0
    readonly property var agendas: list.shown.agendas || ({ chosen: false, groups: [] })
    readonly property var agendasListed: (list.agendas.groups || []).reduce((all, g) => all.concat(g.agendas), [])
    // The rows as the list draws them: their part's heading, by date or by category.
    readonly property var rows: list.found.map(f => Object.assign({}, f, { part: list.display.sort === "category" ? ((f.categories || [])[0] || list.sioul.text("things-no-category")) : list.sioul.text("things-" + f.when) }))
    readonly property int criteriaSet: (list.from !== "" || list.to !== "" ? 1 : 0) + (list.guests !== "" ? 1 : 0)

    // The selection, by file: ⋮ ▸ « Sélectionner », then a click or a tap on each row; Ctrl or
    // Shift with a click, a long press on a touch screen, pick too.
    property var picked: ({})
    property int anchor: -1
    readonly property var pickedList: Object.keys(list.picked).map(k => list.picked[k])
    property bool selecting: false
    readonly property bool choosing: list.selecting || list.pickedList.length > 0

    // For the window's tests and pictures.
    readonly property alias head: head
    readonly property alias results: results

    // A display with every field said, in one order (`viewdisplay::Display`).
    function complete(display) {
        const d = display || {}
        return { states: d.states && d.states.length > 0 ? d.states : list.usualStates, areas: d.areas || null, hours: false, categories: d.categories || [], project: d.project || "", sources_off: d.sources_off || [], own: d.own || "", sort: d.sort || "", reverse: d.reverse === true }
    }

    // The display this device keeps, before the first answer.
    function kept() {
        return typeof list.sioul.viewDisplay === "function" ? JSON.parse(list.sioul.viewDisplay("agenda") || "{}") : {}
    }

    // Whether two displays say the same, every field said (`complete`).
    function same(a, b) {
        return JSON.stringify(list.complete(a)) === JSON.stringify(list.complete(b))
    }

    // One choice of the head changed: shown at once, kept, the list and the grids made again.
    // No state ticked is no filter, as the usual two (review-1 A1): kept as none.
    function choose(changes) {
        const next = Object.assign({}, list.display, changes)
        if (next.states.length === 0)
            next.states = list.usualStates
        list.held = next
        const usual = next.states.length === list.usualStates.length && list.usualStates.every(s => next.states.indexOf(s) >= 0)
        if (typeof list.sioul.setViewDisplay === "function")
            list.sioul.setViewDisplay("agenda", JSON.stringify(Object.assign({}, next, { states: usual ? null : next.states })))
        list.run()
    }

    // « Tout montrer »: the usual state, the order kept; every agenda ticked again.
    function showAll() {
        list.from = ""
        list.to = ""
        list.guests = ""
        list.choose({ states: list.usualStates, areas: null, categories: [], project: "" })
        const off = list.agendasListed.filter(a => !a.on).map(a => a.id)
        if (off.length > 0)
            list.turnAgendas(off, true)
    }

    function turnAgendas(ids, on) {
        const problem = list.sioul.turnAgendasByHand(JSON.stringify(ids), on)
        if (problem)
            list.sioul.status = problem
    }

    // "Show them all" (true) or "Back to the agendas ticked" (false), for this visit of the tab.
    function showEveryAgenda(on) {
        list.everyAgenda = on
        list.run()
    }

    // What is asked of Rust besides the view's display.
    function query() {
        return { words: list.words, from: list.from, to: list.to, guests: list.guests === "yes" ? true : list.guests === "no" ? false : null, every_agenda: list.everyAgenda }
    }

    // Asked again: an answer made off the window's thread, kept until the next.
    function run() {
        if (!list.visible || !list.whole)
            return
        listAsked.args = JSON.stringify(list.query())
        listAsked.again()
    }

    function take(text) {
        const answer = JSON.parse(text || "null")
        if (!answer)
            return
        list.answered = answer
        list.keptDisplay = list.kept()
        list.held = null
        // A kept category no event holds any more (renamed, or gone): cleared, the view never left
        // empty by it; only from an answer made with the display kept now.
        const gone = answer.display === undefined || list.same(answer.display, list.keptDisplay) ? answer.gone || [] : []
        if (gone.length > 0) {
            const lower = gone.map(c => c.toLowerCase())
            list.choose({ categories: list.display.categories.filter(c => lower.indexOf(c.toLowerCase()) < 0) })
            return
        }
        // What is picked and still found stays picked, as it now is.
        const keep = {}
        for (const thing of list.found)
            if (list.picked[thing.key])
                keep[thing.key] = thing
        list.picked = keep
        list.anchor = -1
    }

    function open(thing) {
        if (list.window)
            list.window.openCard({ kind: "event", srcKey: thing.key, srcStart: thing.at || 0, title: thing.title })
    }

    // A row picked or let go; with `range`, every row from the last one picked.
    function pick(index, range) {
        const now = Object.assign({}, list.picked)
        const thing = list.found[index]
        if (!thing)
            return
        if (range && list.anchor >= 0) {
            for (let i = Math.min(list.anchor, index); i <= Math.max(list.anchor, index); i++)
                now[list.found[i].key] = list.found[i]
        } else if (now[thing.key]) {
            delete now[thing.key]
        } else {
            now[thing.key] = thing
        }
        list.anchor = index
        list.picked = now
    }

    function pickAll() {
        const all = {}
        for (const thing of list.found)
            all[thing.key] = thing
        list.picked = all
    }

    // The selection emptied and Select off: after an act, or asked.
    function stopChoosing() {
        list.picked = ({})
        list.anchor = -1
        list.selecting = false
    }

    // A row's line: its time, its projects, its place, and its status when it says something.
    function line(thing) {
        const status = thing.status === "confirmed" ? "" : list.sioul.text("things-status-" + thing.status)
        return [thing.date, (thing.projects || []).join(", "), thing.place, status].filter(t => t !== "" && t !== undefined).join("  ·  ")
    }

    // Made, its bindings set: its handlers act from here on.
    property bool whole: false
    onVisibleChanged: {
        if (!list.whole)
            return
        if (!list.visible)
            list.everyAgenda = false
        list.run()
    }
    Component.onCompleted: {
        list.whole = true
        list.run()
    }

    Asked {
        id: listAsked

        sioul: list.sioul
        kind: "agenda-list"
        onArrived: text => list.take(text)
    }

    // What changed elsewhere shows here too: an event, the agenda filter, the view's
    // display set by an agent.
    Connections {
        target: list.sioul
        ignoreUnknownSignals: true

        function onAgendaChanged() {
            list.run()
        }

        function onViewDisplaysChanged() {
            list.keptDisplay = list.kept()
            if (list.held === null)
                list.run()
        }
    }

    Timer {
        id: typing

        interval: 250
        onTriggered: list.run()
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 8

        // The views' one head (ViewHead.qml): the Agenda's tabs, ⋮ and ⚙; then the list's line.
        ViewHead {
            id: head

            objectName: "agendaListHead"
            Layout.fillWidth: true
            sioul: list.sioul
            theme: list.theme
            manual: "agenda#in-short"
            manualAbout: list.sioul.text("ui-agenda")
            searchText: list.words
            filtersSet: [stateDrop, areaDrop, categoryDrop, projectDrop, agendasDrop].filter(f => f.visible && f.isSet).length + moreDrop.setCount
            selectable: list.found.length > 0
            selectionCount: list.pickedList.length
            selectionTotal: list.found.length
            onSearched: words => {
                list.words = words
                typing.restart()
            }
            onNewAsked: {
                if (list.window && typeof list.window.showNewMenu === "function")
                    list.window.showNewMenu(head.toolsLine)
            }
            onShowAll: list.showAll()
            onSelectAsked: list.selecting = true
            onLetGo: list.stopChoosing()
            onSelectEverything: list.pickAll()
            tabs: Tabs {
                objectName: "agendaModes"
                // A phone's ride in the window's bar (AgendaPage's `barTabs`).
                visible: !list.tabsInBar
                name: list.sioul.text("ui-agenda")
                theme: list.theme
                model: list.tabs
                current: list.current
                onChosen: id => list.chosen(id)
            }
            // Where « Nouveau » is out of sight (the places folded into ☰) on a wide window: a new event from here.
            actions: Button {
                objectName: "agendaListNewEvent"
                visible: list.offersNewEvent && !list.theme.compact
                text: list.sioul.text("ui-new-event")
                icon.name: "appointment-new"
                onClicked: list.newEventAsked()
            }
            settings: SettingsButton {
                id: listSettings

                sioul: list.sioul
                theme: list.theme
                view: "agenda"
            }
            sort: SortDrop {
                objectName: "agendaListSort"
                sioul: list.sioul
                theme: list.theme
                options: [{ id: "", text: list.sioul.text("view-sort-date") }, { id: "category", text: list.sioul.text("view-sort-category") }]
                chosen: list.display.sort
                offersReverse: list.display.sort === ""
                reverse: list.display.reverse
                onPicked: id => list.choose({ sort: id, reverse: false })
                onReversed: on => list.choose({ reverse: on })
            }
            // What changes for every event picked, in one act with Undo.
            selectionActs: BatchBar {
                objectName: "agendaListBatch"
                inHead: true
                room: head.toolsLine.width - 260
                sioul: list.sioul
                theme: list.theme
                things: list.pickedList
                offers: "events"
                // Nothing put into a closed or archived project: the current ones alone.
                projects: (list.shown.projects || []).filter(p => p.stale !== true)
                kinds: []
                categories: list.shown.categories || []
                lists: list.shown.lists || []
                onCleared: list.stopChoosing()
                onPrepare: uris => {
                    if (list.window)
                        list.window.openPrepareSheet(uris)
                }
            }

            FilterDrop {
                id: stateDrop

                objectName: "agendaListState"
                sioul: list.sioul
                theme: list.theme
                kind: "state"
                name: list.sioul.text("view-filter-state")
                alwaysValue: true
                options: ["confirmed", "tentative", "cancelled"].map(id => ({ id: id, text: list.sioul.text("things-status-" + id) }))
                chosen: list.display.states
                usual: list.usualStates
                onPicked: ids => list.choose({ states: ids })
            }
            // Every domain until fewer are ticked: an event's is its agenda's (docs/areas.md).
            AreaDrop {
                id: areaDrop

                objectName: "agendaListAreas"
                sioul: list.sioul
                theme: list.theme
                shown: list.display.areas === null ? ({ work: true, admin: true, household: true, leisure: true }) : ({ work: list.display.areas.indexOf("work") >= 0, admin: list.display.areas.indexOf("admin") >= 0, household: list.display.areas.indexOf("household") >= 0, leisure: list.display.areas.indexOf("leisure") >= 0 })
                // The hours shape « Ce qui vient » alone: a full list never follows them.
                extras: []
                extraShown: ""
                onTicked: areas => list.choose({ areas: areas === "work+admin+household+leisure" ? null : areas.split("+").filter(a => a !== "") })
            }
            // The events' categories and « Sans catégorie »; one kept shows even when no event has it.
            FilterDrop {
                id: categoryDrop

                readonly property var offered: list.shown.categories || []
                readonly property var ids: categoryDrop.options.map(o => o.id)

                objectName: "agendaListCategory"
                sioul: list.sioul
                theme: list.theme
                kind: "category"
                name: list.sioul.text("view-filter-category")
                options: offered.concat(list.display.categories.filter(c => c !== "none" && !offered.some(o => o.toLowerCase() === c.toLowerCase()))).map(c => ({ id: c, text: c })).concat([{ id: "none", text: list.sioul.text("things-no-category") }])
                usual: categoryDrop.ids
                chosen: list.display.categories.length === 0 ? categoryDrop.ids : list.display.categories.map(c => categoryDrop.ids.find(o => o.toLowerCase() === c.toLowerCase()) || c)
                // From every one, a tick taken off keeps the others; none or every one, no filter.
                onPicked: ids => list.choose({ categories: ids.length === categoryDrop.ids.length ? [] : ids })
            }
            FilterDrop {
                id: projectDrop

                readonly property var offered: list.shown.projects || []

                objectName: "agendaListProject"
                sioul: list.sioul
                theme: list.theme
                kind: "project"
                multi: false
                name: list.sioul.text("view-filter-project")
                options: [{ id: "", text: list.sioul.text("things-any-project") }, { id: "none", text: list.sioul.text("things-no-project") }].concat(offered.map(p => ({ id: p.id, text: p.label }))).concat(list.display.project !== "" && list.display.project !== "none" && !offered.some(p => p.id === list.display.project) ? [{ id: list.display.project, text: list.display.project }] : [])
                usual: [""]
                chosen: [list.display.project]
                onPicked: ids => list.choose({ project: ids[0] })
            }
            // The agendas, the one filter of every view (several agendas); « Gérer… » in ⚙.
            FilterDrop {
                id: agendasDrop

                objectName: "agendaListAgendas"
                visible: list.agendasListed.length > 1
                sioul: list.sioul
                theme: list.theme
                kind: "agendas"
                name: list.sioul.text("view-filter-agendas")
                options: list.agendasListed.map(a => ({ id: a.id, text: a.name }))
                usual: list.agendasListed.map(a => a.id)
                chosen: list.agendasListed.filter(a => a.on).map(a => a.id)
                manageText: list.sioul.text("view-manage")
                onManage: listSettings.show(true)
                onPicked: ids => {
                    const on = list.agendasListed.filter(a => !a.on && ids.indexOf(a.id) >= 0).map(a => a.id)
                    const off = list.agendasListed.filter(a => a.on && ids.indexOf(a.id) < 0).map(a => a.id)
                    if (on.length > 0)
                        list.turnAgendas(on, true)
                    if (off.length > 0)
                        list.turnAgendas(off, false)
                }
            }
            // The rarer criteria: between two days, with or without guests.
            MoreCriteria {
                id: moreDrop

                objectName: "agendaListMore"
                sioul: list.sioul
                theme: list.theme
                setCount: list.criteriaSet

                PlainComboBox {
                    id: guestsBox

                    readonly property var ways: ["", "yes", "no"]

                    objectName: "agendaListGuests"
                    implicitContentWidthPolicy: ComboBox.WidestText
                    Layout.fillWidth: true
                    model: ["any", "yes", "no"].map(w => list.sioul.text("things-guests-" + w))
                    currentIndex: Math.max(0, ways.indexOf(list.guests))
                    Accessible.name: list.sioul.text("things-guests-any")
                    onActivated: index => {
                        list.guests = ways[index]
                        list.run()
                        guestsBox.currentIndex = Qt.binding(() => Math.max(0, guestsBox.ways.indexOf(list.guests)))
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
                            text: list.sioul.text("things-" + end.modelData)
                            color: list.theme.muted
                        }
                        DateField {
                            objectName: "agendaList-" + end.modelData
                            Layout.fillWidth: true
                            theme: list.theme
                            sioul: list.sioul
                            pickLabel: list.sioul.text("things-" + end.modelData)
                            given: [end.modelData === "from" ? list.from : list.to]
                            onEdited: {
                                if (end.modelData === "from")
                                    list.from = date
                                else
                                    list.to = date
                                list.run()
                            }
                        }
                    }
                }
            }
        }

        Label {
            objectName: "agendaListNone"
            visible: list.answered !== null && list.found.length === 0
            Layout.fillWidth: true
            // Nothing in the agendas ticked, something elsewhere: said so, the line under it says how much.
            text: list.leftOut > 0 && !list.everyAgenda ? list.sioul.text("things-none-found-filtered") : list.sioul.text("things-none-found")
            wrapMode: Text.Wrap
            color: list.theme.muted
        }

        // Found again whenever events change: the list keeps its place (ListPlace.qml); other
        // words or filters, a list from its top.
        ListPlace {
            id: resultsPlace

            view: results
            source: list.rows
            scope: [list.query(), list.display]
        }
        ListView {
            id: results

            objectName: "agendaListFound"
            Layout.fillWidth: true
            Layout.fillHeight: true
            // Its rows' width, never a heading's own: nothing scrolls sideways.
            contentWidth: results.width
            clip: true
            spacing: 2
            model: resultsPlace.rows
            section.property: "part"
            section.delegate: Label {
                required property string section

                topPadding: 8
                text: section
                textFormat: Text.PlainText
                font.weight: Font.DemiBold
                color: list.theme.text
            }
            ScrollBar.vertical: ScrollBar {}

            // Under the results, one quiet line: what the page's agenda filter leaves out and
            // the list would have shown, with a link that shows it all; or that every agenda
            // shows, with the link back.
            footer: Flow {
                objectName: "agendaListLeftOut"
                visible: list.leftOut > 0 || list.everyAgenda
                width: results.width - 12
                height: visible ? implicitHeight : 0
                topPadding: 8
                spacing: 8

                Label {
                    width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                    text: list.everyAgenda ? list.sioul.text("things-every-agenda") : list.sioul.textCounted("things-left-out", list.leftOut)
                    wrapMode: Text.Wrap
                    color: list.theme.muted
                }
                // A link: no frame, its words alone.
                Button {
                    id: showEvery
                    width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)

                    objectName: "agendaListShowEvery"
                    text: list.everyAgenda ? list.sioul.text("things-agendas-shown") : list.sioul.text("things-show-all")
                    Accessible.name: showEvery.text
                    background: null
                    padding: 0
                    contentItem: Label {
                        text: showEvery.text
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: list.theme.accent
                        font.underline: true
                        font.bold: showEvery.visualFocus
                    }
                    onClicked: list.showEveryAgenda(!list.everyAgenda)
                }
            }

            delegate: ItemDelegate {
                id: row

                required property var modelData
                required property int index

                readonly property bool picked: list.picked[row.modelData.key] !== undefined
                // Pressed with Ctrl ("one") or Shift ("range"): the click that follows picks.
                property string modified: ""

                objectName: "agendaListRow"
                width: results.width - 12
                highlighted: row.picked
                onClicked: {
                    if (row.modified !== "") {
                        list.pick(row.index, row.modified === "range")
                        row.modified = ""
                        return
                    }
                    if (list.choosing)
                        list.pick(row.index, false)
                    else
                        list.open(row.modelData)
                }
                onPressAndHold: list.pick(row.index, false)
                Accessible.name: row.modelData.title

                TapHandler {
                    acceptedModifiers: Qt.ControlModifier
                    onPressedChanged: if (pressed) row.modified = "one"
                }
                TapHandler {
                    acceptedModifiers: Qt.ShiftModifier
                    onPressedChanged: if (pressed) row.modified = "range"
                }

                background: Rectangle {
                    color: row.picked || row.hovered ? list.theme.surface : "transparent"
                    radius: list.theme.radius
                    border.color: row.visualFocus ? list.theme.focus : row.picked ? list.theme.accent : "transparent"
                }
                contentItem: RowLayout {
                    spacing: 10

                    // Choosing: its box, ticked while it is picked. Made only then.
                    Loader {
                        active: list.choosing
                        visible: active
                        Layout.alignment: Qt.AlignTop
                        sourceComponent: CheckBox {
                            objectName: "agendaListPick"
                            checkable: false
                            checked: row.picked
                            padding: 0
                            Accessible.name: row.modelData.title
                            onClicked: list.pick(row.index, false)
                        }
                    }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 0

                        Label {
                            Layout.fillWidth: true
                            text: row.modelData.title
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            font.strikeout: row.modelData.status === "cancelled"
                            color: list.theme.text
                        }
                        Label {
                            readonly property string said: list.line(row.modelData)

                            visible: said !== ""
                            Layout.fillWidth: true
                            text: said
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            font.pixelSize: 13
                            color: list.theme.muted
                        }
                    }
                }
            }
        }
    }
}
