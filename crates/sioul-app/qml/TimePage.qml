// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Time spent: a week, a month or a year, as bars stacked by project, the
// hours of each project and what is left to bill, then each stretch of time,
// newest first. « Nouveau » notes time; a click changes any stretch not
// billed (its start, its end, what, its task), its menu takes it out. The
// views' one head (ViewHead.qml), its tabs and its tools on one line when
// they fit: the period, Projet, and the Projects page's Domaine (AreaDrop.qml,
// its ticks shared): time on a project not ticked folds; one project chosen
// shows whatever the ticks (docs/areas.md, "A page's filter by area").

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: page

    required property var sioul
    required property var theme
    required property var window

    // "week", "month", "year".
    property string period: "week"
    property date anchor: page.wall(Date.now())
    property string project: ""
    // Let go after a while unseen (PageKeeper.qml): made again at the period and the project it
    // showed, and at its days unless they were today's.
    function keptState() {
        const today = page.iso(page.anchor) === page.iso(page.wall(Date.now()))
        return { period: page.period, at: today ? 0 : page.anchor.getTime(), project: page.project, scroll: timeScroll.place() }
    }
    function restoreState(state) {
        if (!state)
            return
        // Its days and project first, then its period: a period changed reads them once
        // (`onPeriodChanged`), the same period is read here, never twice.
        page.anchor = state.at ? new Date(state.at) : page.wall(Date.now())
        page.project = state.project || ""
        const period = state.period || "week"
        if (period !== page.period)
            page.period = period
        else
            page.reload()
        timeScroll.restore(state.scroll)
    }
    // Its place in the page, given back as above (in memory only).
    KeptScroll {
        id: timeScroll

        sioul: page.sioul
        writes: false
        view: scroll
    }
    property var shown: null
    property var projects: []
    property string problem: ""
    readonly property var periods: ["week", "month", "year"]
    // A narrow screen (a phone): the title and the choices under the arrows,
    // each stretch of time on two lines.
    readonly property bool narrow: page.width < 600

    // For the window's pictures: the first stretch, on its side card.
    function changeFirst() {
        if (page.shown && page.shown.entries.length > 0)
            page.change(page.shown.entries[0])
    }

    // A stretch on its side card beside the page, by its key (`things`' time); billed, it stays.
    function change(entry) {
        if (entry && entry.invoice === "")
            page.window.openCard({ kind: "time", itemId: entry.key, title: entry.title || "" })
    }

    // An instant (ms) as a date whose own clock reads the time zone Sioul shows
    // (`zone::current`, Settings ▸ Hours ▸ Time zone; `zoneOffset`, JavaScript's own offset back).
    function wall(ms) {
        return new Date(ms + (typeof page.sioul.zoneOffset === "function" ? page.sioul.zoneOffset(ms / 1000) + new Date(ms).getTimezoneOffset() * 60000 : 0))
    }

    function iso(d) {
        const pad = n => n < 10 ? "0" + n : String(n)
        return d.getFullYear() + "-" + pad(d.getMonth() + 1) + "-" + pad(d.getDate())
    }

    // Every area ticked, whatever the hour (the window's pictures): what the
    // projects' filter keeps until the hours change, as a tick of yours.
    function showAll() {
        page.sioul.tickProjectAreas("work+admin+household+leisure")
        page.reload()
    }

    // Time spent, noted by hand; from Add… (`fill`, `work::add_fill`), on its task, in its project.
    function startNew(fill) {
        page.window.openCard({ kind: "time", making: true, fill: fill ? { project: fill.project || "", task: fill.task || "" } : { project: page.project } })
    }

    // The period asked: made off the window's thread, shown when it comes (`timeView`).
    function reload() {
        // Archived projects are put away: out of its choices, unless the one chosen.
        page.projects = JSON.parse(page.sioul.projectRows() || "[]").filter(p => p.state !== "archived" || p.id === page.project)
        page.sioul.showTimePage(page.period, page.iso(page.anchor), page.project)
    }

    function move(steps) {
        let d = new Date(page.anchor)
        if (page.period === "week") {
            d.setDate(d.getDate() + 7 * steps)
        } else {
            // A month or a year away, on the same day or that month's last:
            // from 31 October, back is 30 September, never 1 October again.
            const months = page.period === "year" ? 12 * steps : steps
            const last = new Date(d.getFullYear(), d.getMonth() + months + 1, 0).getDate()
            d = new Date(d.getFullYear(), d.getMonth() + months, Math.min(d.getDate(), last))
        }
        page.anchor = d
        page.reload()
    }

    function colour(index) {
        return page.theme.chartColors[index % page.theme.chartColors.length]
    }

    // A bar's day (or month, over a year) in your language, and its length as
    // the core writes lengths: "45 min", "2 h", "2 h 05" (timereport::duration).
    function barTip(bar) {
        const day = new Date(bar.date + "T12:00:00").toLocaleDateString(page.window.sioulLocale, page.period === "year" ? "MMMM yyyy" : "dddd d MMMM")
        const hours = Math.floor(bar.minutes / 60)
        const minutes = bar.minutes % 60
        const length = hours === 0 ? minutes + " min" : minutes === 0 ? hours + " h" : hours + " h " + String(minutes).padStart(2, "0")
        return day + "  ·  " + length
    }

    onVisibleChanged: {
        if (page.visible)
            page.reload()
    }
    onPeriodChanged: page.reload()
    Component.onCompleted: page.reload()

    Connections {
        target: page.sioul

        // The view asked, made: a stretch of time noted, changed or deleted, the page keeps its
        // place (ListPlace.qml).
        function onTimeViewChanged() {
            timePlace.keep(() => {
                page.shown = JSON.parse(page.sioul.timeView || "null")
            })
        }
        function onLinksChanged() {
            page.reload()
        }
        // The projects time is noted for.
        function onProjectsChanged() {
            if (page.visible)
                page.reload()
        }
        // An invoice issued, paid or changed, here or elsewhere: the time billed and to bill.
        function onInvoicesChanged() {
            if (page.visible)
                page.reload()
        }
        // Time noted on another device, come through the sharing.
        function onSharedIn(stores) {
            if (page.visible && stores.indexOf("data/time/") >= 0)
                page.reload()
        }
        // A stretch noted, changed or taken out on its side card.
        function onThingWritten(token, answer) {
            if (page.visible && JSON.parse(answer || "{}").kind === "time")
                page.reload()
        }
        function onThingMade(token, answer) {
            if (page.visible && JSON.parse(answer || "{}").kind === "time")
                page.reload()
        }
    }
    // The day turned (the window's clock): today's bar is the new day's.
    Connections {
        target: page.window

        function onTodayChanged() {
            if (page.visible)
                page.reload()
        }
        // The time changed (work's hours over, a meal, the night): the filter's ticks follow.
        function onMomentChanged() {
            if (page.visible)
                page.reload()
        }
    }

    // The one head (ViewHead.qml), on one line when it fits: the tabs Semaine, Mois, Année;
    // Aujourd'hui ◂ ▸ and the period; Projet, Domaine; then « Exporter… », the page's one
    // action in words. No « new » button (« Nouveau » notes time). On a phone the tools fold
    // to the period's arrows and « Filtres ».
    ViewHead {
        id: head

        objectName: "timeHead"
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: page.theme.gap
        sioul: page.sioul
        theme: page.theme
        manual: "time#the-time-page"
        manualAbout: page.sioul.text("ui-time")
        joinable: true
        searchable: false
        filtersSet: (page.project !== "" ? 1 : 0) + (areaDrop.visible && areaDrop.isSet ? 1 : 0)
        onNewAsked: page.window.showNewMenu(head.toolsLine)
        onShowAll: {
            page.project = ""
            page.showAll()
        }

        tabs: Tabs {
            id: periods

            objectName: "timePeriods"
            theme: page.theme
            name: page.sioul.text("ui-time")
            model: page.periods.map(p => ({ id: p, text: page.sioul.text("time-period-" + p) }))
            current: page.period
            onChosen: id => page.period = id
        }
        // A project's billable time, as a spreadsheet.
        actions: Button {
            objectName: "timeExport"
            text: page.sioul.text("view-export")
            ToolTip.visible: hovered
            ToolTip.text: page.sioul.text("time-export")
            ToolTip.delay: 400
            onClicked: timeExport.now().begin(page.project)
        }
        navigation: [
            Button {
                objectName: "timeToday"
                visible: !page.narrow
                text: page.sioul.text("agenda-today")
                onClicked: {
                    page.anchor = page.wall(Date.now())
                    page.reload()
                }
            },
            Button {
                implicitWidth: 40
                text: "◂"
                Accessible.name: page.sioul.text("agenda-earlier")
                onClicked: page.move(-1)
            },
            Button {
                implicitWidth: 40
                text: "▸"
                Accessible.name: page.sioul.text("agenda-later")
                onClicked: page.move(1)
            },
            Label {
                objectName: "timeTitle"
                height: 40
                verticalAlignment: Text.AlignVCenter
                text: page.shown ? page.shown.title : ""
                textFormat: Text.PlainText
                font.bold: true
                color: page.theme.text
            }
        ]

        FilterDrop {
            objectName: "timeProject"
            sioul: page.sioul
            theme: page.theme
            kind: "project"
            name: page.sioul.text("view-filter-project")
            multi: false
            options: [{ id: "", text: page.sioul.text("time-all-projects") }].concat(page.projects.map(p => ({ id: p.id, text: p.title })))
            chosen: [page.project]
            usual: [""]
            onPicked: ids => {
                page.project = ids[0]
                page.reload()
            }
        }
        // What shows: the time on work's, admin's, leisure's projects, every area until you
        // tick others (docs/areas.md). Hidden while one project is chosen.
        AreaDrop {
            id: areaDrop

            objectName: "timeAreas"
            view: "projects"
            visible: page.project === "" && page.shown !== null && !!page.shown.filter
            sioul: page.sioul
            theme: page.theme
            shown: page.shown ? page.shown.filter || null : null
            onTicked: picked => {
                page.sioul.tickProjectAreas(picked)
                page.reload()
            }
            onHoursKept: {
                page.sioul.projectAreasAsHours()
                page.reload()
            }
        }
    }

    // Another period, day or project: from its top.
    ListPlace {
        id: timePlace

        view: scroll
        scope: [page.period, page.anchor.getTime(), page.project]
    }
    ScrollView {
        id: scroll

        anchors.fill: parent
        anchors.margins: page.theme.gap
        anchors.topMargin: head.y + head.height + 12
        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: scroll.availableWidth
            spacing: 12

            Label {
                Layout.fillWidth: true
                objectName: "timeTotal"
                // The period's total, with the whole beside it when the filter folds some ("12 h shown, 31 h in all").
                text: page.shown ? page.shown.total_line || page.sioul.textWith("time-total", "time", page.shown.total) : ""
                textFormat: Text.PlainText
                font.pixelSize: 16
                wrapMode: Text.Wrap
                color: page.theme.text
            }
            Label {
                visible: page.problem !== ""
                Layout.fillWidth: true
                text: page.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: page.theme.warm
            }

            // A bar a day, or a month: stacked by project, the tallest the most worked.
            Item {
                visible: page.shown !== null && page.shown.most > 0
                Layout.fillWidth: true
                Layout.preferredHeight: 180

                Row {
                    id: bars

                    // A day's label every so many bars, so that the labels never overlap (31 days on
                    // a phone's 392 points: the real profile's review of 24 December 2026); today's always.
                    readonly property int labelEvery: {
                        const count = page.shown ? page.shown.bars.length : 0
                        if (count === 0)
                            return 1
                        const each = (bars.width - bars.spacing * (count - 1)) / count
                        return Math.max(1, Math.ceil((labelSize.advanceWidth + 6) / Math.max(1, each + bars.spacing)))
                    }

                    // Today's bar: its label always shown, its neighbours within `labelEvery` given way to it.
                    readonly property int todayAt: page.shown ? page.shown.bars.findIndex(b => b.today) : -1

                    anchors.fill: parent
                    spacing: 4

                    // The widest a day's label reads, for `labelEvery`.
                    TextMetrics {
                        id: labelSize

                        font.pixelSize: 11
                        text: page.shown ? page.shown.bars.reduce((wide, b) => String(b.label).length > wide.length ? String(b.label) : wide, "") : ""
                    }

                    Repeater {
                        model: page.shown ? page.shown.bars : []

                        delegate: Item {
                            id: bar

                            required property var modelData
                            required property int index

                            width: Math.max(4, (bars.width - bars.spacing * ((page.shown ? page.shown.bars.length : 1) - 1)) / Math.max(1, page.shown ? page.shown.bars.length : 1))
                            height: bars.height
                            ToolTip.visible: hover.hovered && bar.modelData.minutes > 0
                            ToolTip.text: page.theme.plain(page.barTip(bar.modelData))
                            ToolTip.delay: 200

                            HoverHandler {
                                id: hover
                            }

                            Column {
                                anchors.bottom: dayLabel.top
                                anchors.bottomMargin: 4
                                width: parent.width

                                Repeater {
                                    // The largest part at the bottom: drawn last.
                                    model: bar.modelData.parts.map((m, i) => ({ minutes: m, index: i })).filter(p => p.minutes > 0).reverse()

                                    delegate: Rectangle {
                                        required property var modelData

                                        width: bar.width
                                        height: (bars.height - 24) * modelData.minutes / page.shown.most
                                        color: page.colour(modelData.index)
                                    }
                                }
                            }
                            Label {
                                id: dayLabel

                                objectName: "timeDayLabel"
                                anchors.bottom: parent.bottom
                                anchors.horizontalCenter: parent.horizontalCenter
                                // Its place kept (the bars stand on it); shown one in `labelEvery`, and today.
                                opacity: bar.modelData.today || (bar.index % bars.labelEvery === 0 && (bars.todayAt < 0 || Math.abs(bar.index - bars.todayAt) >= bars.labelEvery)) ? 1 : 0
                                text: bar.modelData.label
                                textFormat: Text.PlainText
                                font.pixelSize: 11
                                font.weight: bar.modelData.today ? Font.Bold : Font.Normal
                                color: bar.modelData.today ? page.theme.accent : page.theme.muted
                            }
                        }
                    }
                }
            }

            // Where estimates are off, by area: the tasks done in the period, time spent beside
            // the first estimate (`timereport::estimates_by_area`); five lines at most (the four domains and « Sans domaine »).
            GridLayout {
                objectName: "timeByArea"
                visible: page.shown !== null && (page.shown.by_area || []).length > 0
                Layout.fillWidth: true
                // Narrow enough on a wide window that each number stays beside its area.
                Layout.maximumWidth: 520
                Layout.topMargin: 12
                Layout.bottomMargin: 12
                columns: 3
                columnSpacing: 16
                rowSpacing: 2

                Label {
                    objectName: "timeByAreaTitle"
                    Layout.fillWidth: true
                    // It wraps in its own column, never under the column heads beside it (a phone).
                    Layout.preferredWidth: 0
                    text: page.sioul.text("time-by-area")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.weight: Font.DemiBold
                    color: page.theme.text
                }
                Label {
                    Layout.alignment: Qt.AlignRight
                    text: page.sioul.text("time-by-area-spent")
                    textFormat: Text.PlainText
                    font.pixelSize: 12
                    color: page.theme.muted
                }
                Label {
                    Layout.alignment: Qt.AlignRight
                    text: page.sioul.text("time-by-area-estimated")
                    textFormat: Text.PlainText
                    font.pixelSize: 12
                    color: page.theme.muted
                }
                Repeater {
                    model: page.shown ? (page.shown.by_area || []).reduce((cells, a) => cells.concat([{ text: page.sioul.text("area-filter-" + a.area), strong: false }, { text: a.spent, strong: true }, { text: a.estimated, strong: false }]), []) : []

                    delegate: Label {
                        required property var modelData
                        required property int index

                        Layout.fillWidth: index % 3 === 0
                        Layout.alignment: index % 3 === 0 ? Qt.AlignLeft : Qt.AlignRight
                        text: modelData.text
                        textFormat: Text.PlainText
                        font.weight: modelData.strong ? Font.DemiBold : Font.Normal
                        color: page.theme.text
                    }
                }
                // No help sentence under the table: the guide says what its columns are (decided in
                // the owner's place on 24 December 2026; the real profile's review).
            }

            // The routines' time by domain, « Ménage » first, a line a routine under it, what was
            // ticked without a timer said apart (chores-routines §5.5, R8). Quiet: no comparison.
            ColumnLayout {
                objectName: "timeRoutines"
                visible: page.shown !== null && (page.shown.routines || []).length > 0
                Layout.fillWidth: true
                Layout.maximumWidth: 520
                Layout.bottomMargin: 12
                spacing: 2

                Label {
                    text: page.sioul.text("task-mode-routines")
                    textFormat: Text.PlainText
                    font.weight: Font.DemiBold
                    color: page.theme.text
                }
                Repeater {
                    model: page.shown ? (page.shown.routines || []).reduce((rows, d) => rows.concat([{ text: page.sioul.text(d.area === "none" ? "area-filter-routines-none" : "area-filter-" + d.area), said: d.said, under: false }]).concat(d.routines.map(r => ({ text: r.title, said: r.said, under: true }))), []) : []

                    delegate: RowLayout {
                        id: routineLine

                        required property var modelData

                        objectName: "timeRoutineLine"
                        Layout.fillWidth: true

                        Label {
                            Layout.fillWidth: true
                            leftPadding: routineLine.modelData.under ? 16 : 0
                            text: routineLine.modelData.text
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            font.weight: routineLine.modelData.under ? Font.Normal : Font.DemiBold
                            color: page.theme.text
                        }
                        Label {
                            text: routineLine.modelData.said
                            textFormat: Text.PlainText
                            color: routineLine.modelData.under ? page.theme.muted : page.theme.text
                        }
                    }
                }
            }

            // Each project: its time, and what is left to bill (under the
            // title on a phone).
            Repeater {
                model: page.shown ? page.shown.projects : []

                delegate: GridLayout {
                    id: line

                    required property var modelData

                    Layout.fillWidth: true
                    columnSpacing: 10
                    rowSpacing: 2

                    Rectangle {
                        Layout.row: 0
                        Layout.column: 0
                        Layout.preferredWidth: 12
                        Layout.preferredHeight: 12
                        radius: 3
                        color: page.colour(line.modelData.index)
                    }
                    Label {
                        Layout.row: 0
                        Layout.column: 1
                        Layout.fillWidth: true
                        text: line.modelData.title
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        color: page.theme.text
                    }
                    Label {
                        Layout.row: 0
                        Layout.column: 2
                        text: line.modelData.minutes > 0 ? line.modelData.time : ""
                        textFormat: Text.PlainText
                        color: page.theme.text
                    }
                    RowLayout {
                        visible: line.modelData.unbilled !== ""
                        Layout.row: page.narrow ? 1 : 0
                        Layout.column: page.narrow ? 1 : 3
                        Layout.columnSpan: page.narrow ? 2 : 1
                        Layout.fillWidth: page.narrow
                        spacing: 10

                        Label {
                            Layout.fillWidth: page.narrow
                            text: page.sioul.textWith("project-to-bill", "time", line.modelData.unbilled) + (line.modelData.unbilled_amount !== "" ? " (" + line.modelData.unbilled_amount + ")" : "")
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: page.theme.warm
                        }
                        Button {
                            visible: line.modelData.billable
                            flat: true
                            text: page.sioul.text("invoice-make")
                            onClicked: {
                                page.window.openProject(line.modelData.id)
                            }
                        }
                    }
                }
            }

            // Each stretch of time, newest first.
            Repeater {
                model: page.shown ? page.shown.entries : []

                delegate: ItemDelegate {
                    id: entry

                    required property var modelData
                    readonly property string placeKey: entry.modelData.key

                    Layout.fillWidth: true
                    padding: 4

                    background: Rectangle {
                        color: entry.hovered ? page.theme.surface : "transparent"
                        radius: page.theme.radius
                    }

                    // Any stretch not billed: changed with a click (its start, its end, what,
                    // its task), or taken out from its menu.
                    onClicked: page.change(entry.modelData)
                    // The Menu key: its menu, by the row.
                    Keys.onPressed: event => {
                        if (entry.modelData.invoice === "" && page.theme.menuKey(event, entry)) {
                            entryMenu.key = entry.modelData.key
                            entryMenu.entry = entry.modelData
                            entryMenu.popup()
                        }
                    }
                    // On a touch screen, the menu comes at a long press; letting go then opens nothing.
                    onPressAndHold: {
                        entry.Window.window.menuAt = entry.mapToItem(null, entry.pressX, entry.pressY)
                        if (entry.modelData.invoice !== "")
                            return
                        entryMenu.key = entry.modelData.key
                        entryMenu.entry = entry.modelData
                        entryMenu.popup()
                    }
                    TapHandler {
                        acceptedButtons: Qt.RightButton
                        // A touch has no buttons: on a touch screen, the row's long press.
                        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                        enabled: entry.modelData.invoice === ""
                        onTapped: {
                            entryMenu.key = entry.modelData.key
                            entryMenu.entry = entry.modelData
                            entryMenu.popup()
                        }
                    }

                    contentItem: GridLayout {
                        columnSpacing: 10
                        rowSpacing: 2

                        Label {
                            Layout.row: 0
                            Layout.column: 0
                            Layout.preferredWidth: page.narrow ? -1 : 150
                            Layout.fillWidth: page.narrow
                            text: entry.modelData.date
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            font.pixelSize: 13
                            color: page.theme.muted
                        }
                        Label {
                            Layout.row: 0
                            Layout.column: 1
                            Layout.preferredWidth: 60
                            text: entry.modelData.time
                            textFormat: Text.PlainText
                            color: page.theme.text
                        }
                        ColumnLayout {
                            Layout.row: page.narrow ? 1 : 0
                            Layout.column: page.narrow ? 0 : 2
                            Layout.columnSpan: page.narrow ? 2 : 1
                            Layout.fillWidth: true
                            spacing: 0

                            Label {
                                Layout.fillWidth: true
                                text: entry.modelData.title
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                color: page.theme.text
                            }
                            // Its project, its note, how its minutes were known (timed, noted by hand,
                            // timed then corrected; quietly, docs/capacity.md), its invoice.
                            Label {
                                Layout.fillWidth: true
                                text: [entry.modelData.project_title, entry.modelData.note, entry.modelData.kind_said || "", entry.modelData.invoice !== "" ? page.sioul.textWith("time-on-invoice", "number", entry.modelData.invoice) : ""].filter(t => t !== "").join("  ·  ")
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                font.pixelSize: 12
                                color: page.theme.muted
                            }
                        }
                    }
                }
            }
        }
    }

    // The project shown: beside the title, or under it on a phone.
    SioulMenu {
        id: entryMenu

        property string key: ""
        property var entry: null

        MenuItem {
            text: page.sioul.text("time-change")
            onTriggered: page.change(entryMenu.entry)
        }
        MenuItem {
            text: page.sioul.text("time-remove")
            // Taken out by the cards' own thread, with « Annuler » (`removeThing`).
            onTriggered: page.sioul.removeThing("time-" + Date.now(), "time", entryMenu.key)
        }
    }

    Later {
        id: timeExport

        sourceComponent: Component {
            TimeExport {
                id: timeExportForm

                sioul: page.sioul
                theme: page.theme
                window: page.window
                projects: page.projects
            }
        }
    }
}
