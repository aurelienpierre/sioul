// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Tasks ▸ « La journée », the page one writes on (bullet journal 15o;
// docs/days.md; the guide's tasks page). At the top, what Sioul places on the
// day: its appointments at their hour, the plan's tasks in the day's order,
// then those due or starting that day the plan did not lay (`placed`). Below,
// what the person writes: plain lines, kept as typed. The earlier written days
// come above, by scrolling up; a day nobody wrote on has no page and shows
// nothing. Nothing invites, asks or counts.
//
// - The field at the bottom writes a line on the day shown (Enter: a line, or
//   a task as Tasks ⚙ « Entrée sur la page de la journée » says). Above it,
//   once words are typed, two buttons say beforehand what they would make:
//   « Tâche jeudi », « Rendez-vous jeudi, 14:00 » (`ask("day-offer")`).
// - A line pressed: its menu (make it a task or an appointment, take it up
//   today, strike out, change, take out); a line tied to a task or an
//   appointment opens its card, its menu by a right click or a long press.
// - The clock at the top shows the hours in place (the Agenda's Day, as this
//   tab showed before), and back; this device keeps the last choice.
// - The first line ever asks once where to keep the days' pages, proposing
//   Obsidian's daily notes' folder when it finds one, else « Journées ».
//
// Everything is read and written off the window's thread: `ask("day-page")`
// reads, `dayWrite` writes (under the file's lock, with Undo), and its answer
// `answered("day-written …")` reads the page again.
//
// Keys, none a letter (BÉPO): Enter writes; Tab reaches the two buttons.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: page

    // Sioul's backend (backend.rs): its words and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The main window (main.qml): it opens cards.
    required property var window

    // The day shown, "YYYY-MM-DD"; "" for today.
    property string date: ""
    // How many earlier written days are asked with it; more as one scrolls up.
    property int earlier: 7
    // The page as last read (`daypage::view`); null before the first answer.
    property var shown: null
    // The hours shown in place of the page (the Agenda's Day), as this device last left it.
    property bool hoursShown: false
    // The Agenda's Day of the hours, once made: what TasksPage gives the window as `agendaDay`.
    readonly property var agendaDay: hoursLoader.item
    // What the two buttons would make of the words typed: {words, task, event}.
    property var offer: null
    // The line being changed in place: its date and its line in the file; "" none.
    property string changing: ""
    // A write waits for the folder to be said: {action, at, was, words, date}.
    property var held: null
    // The folder said at the first line, sent with every ask and write until the settings hold it (review 28 R28-14).
    property string toldFolder: ""
    // Each write's token, so that the page reads itself again after its own.
    property int written: 0
    // Where the list stood before more earlier days came: kept from its end.
    property real fromEnd: -1

    readonly property string today: page.shown ? (page.shown.today ? page.shown.date : "") : ""
    readonly property string day: page.shown ? page.shown.date : page.date
    // The rows of the list: each earlier day's head and lines, then the day's own
    // head, what Sioul places on it, and its lines.
    readonly property var rows: {
        const out = []
        if (!page.shown)
            return out
        for (const earlier of page.shown.earlier || []) {
            out.push({ type: "head", title: earlier.title, date: earlier.date })
            for (const line of earlier.lines)
                out.push(Object.assign({ type: "line", date: earlier.date }, line))
        }
        out.push({ type: "head", title: page.shown.title, date: page.shown.date, shown: true })
        for (const placed of page.shown.placed || [])
            out.push(Object.assign({ type: "placed" }, placed))
        for (const line of page.shown.lines || [])
            out.push(Object.assign({ type: "line", date: page.shown.date }, line))
        return out
    }

    // Read the page again: the day asked, with the earlier days asked.
    function load() {
        const asked = JSON.stringify({ date: page.date, earlier: page.earlier, folder: page.toldFolder })
        const kept = page.sioul.ask("day-page", asked)
        if (kept !== "")
            page.take(kept)
    }

    function take(text) {
        const was = page.shown
        page.shown = JSON.parse(text)
        if (page.shown.folder_kept)
            page.toldFolder = ""
        if (page.fromEnd >= 0) {
            const keep = page.fromEnd
            page.fromEnd = -1
            Qt.callLater(() => list.contentY = Math.max(0, list.contentHeight - keep))
        } else if (!was || was.date !== page.shown.date)
            Qt.callLater(() => list.positionViewAtEnd())
    }

    // « Une ligne sur la journée » from « Nouveau »: today's page, the hours put away, the field ready.
    function startLine() {
        page.hoursShown = false
        if (page.date !== "")
            page.show("")
        Qt.callLater(() => field.forceActiveFocus())
    }

    // Another day: ◂ ▸ and « Aller à un jour… ».
    function show(date) {
        page.date = date === page.today ? "" : date
        page.earlier = 7
        page.changing = ""
        page.load()
        if (page.hoursShown && page.agendaDay)
            page.agendaDay.showDay(page.day)
    }

    function shift(days) {
        const at = new Date(page.day + "T12:00:00")
        at.setDate(at.getDate() + days)
        page.show(Qt.formatDate(at, "yyyy-MM-dd"))
    }

    // A write asked: the folder first, the very first time.
    function write(action, line, words) {
        const order = { action: action, at: line ? line.at : -1, was: line ? line.was : "", words: words, date: line && line.date ? line.date : page.day }
        if (page.shown && !page.shown.folder_said && page.held === null) {
            page.held = order
            folderField.text = page.shown.proposed || ""
            folderDialog.open()
            return
        }
        page.send(order, "")
    }

    function send(order, folder) {
        page.written += 1
        page.sioul.dayWrite(JSON.stringify(Object.assign({ token: String(page.written), folder: folder || page.toldFolder }, order)))
    }

    // The field's words written: as a line, a task or an appointment.
    function writeField(action) {
        const words = field.text.trim()
        if (words === "")
            return
        page.write(action, null, words)
        field.text = ""
        page.offer = null
    }

    function openRow(row) {
        if (row.kind === "event" || row.kind === "task")
            page.window.openThing({ kind: row.kind, uri: row.link || row.uri, key: row.key, start: row.start, title: row.words || row.title })
    }

    // An appointment's hour on the page; "" for a whole day and for a task.
    function hourOf(row) {
        if (row.kind !== "event" || row.all_day || !row.start)
            return ""
        return Qt.formatTime(new Date(row.start * 1000), "HH:mm")
    }

    function menuFor(row, item) {
        lineMenu.row = row
        lineMenu.popup(item)
    }

    onHoursShownChanged: {
        if (typeof page.sioul.setViewText === "function")
            page.sioul.setViewText("day-hours", page.hoursShown ? "1" : "")
    }
    Component.onCompleted: {
        if (typeof page.sioul.viewText === "function")
            page.hoursShown = page.sioul.viewText("day-hours") === "1"
        page.load()
    }

    Connections {
        target: page.sioul

        function onAnswered(key, answer) {
            if (key === "day-page " + JSON.stringify({ date: page.date, earlier: page.earlier }))
                page.take(answer)
            else if (key.startsWith("day-written "))
                page.load()
            else if (key.startsWith("day-offer ") && field.text.trim() !== "") {
                const offer = JSON.parse(answer || "{}")
                if (offer.words === field.text.trim())
                    page.offer = offer
            }
        }
        // A task done, renamed, made: its line and what is placed follow.
        function onTasksChanged() {
            page.load()
        }
    }

    // Asks what the two buttons would make, a moment after typing stops.
    Timer {
        id: offerTimer

        interval: 250
        onTriggered: {
            const words = field.text.trim()
            if (words === "") {
                page.offer = null
                return
            }
            const kept = page.sioul.ask("day-offer", JSON.stringify({ date: page.day, words: words }))
            if (kept !== "") {
                const offer = JSON.parse(kept)
                if (offer.words === words)
                    page.offer = offer
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 8

        // The day, ‹ ›, back to today, the hours, ⋮.
        RowLayout {
            Layout.fillWidth: true
            spacing: 4

            ToolButton {
                objectName: "dayBefore"
                text: "◂"
                Accessible.name: page.sioul.text("agenda-earlier")
                onClicked: page.shift(-1)
            }
            Label {
                objectName: "dayTitle"
                Layout.fillWidth: true
                text: page.shown ? page.shown.title : ""
                textFormat: Text.PlainText
                elide: Text.ElideRight
                font.bold: true
                horizontalAlignment: Text.AlignHCenter
            }
            ToolButton {
                objectName: "dayAfter"
                text: "▸"
                Accessible.name: page.sioul.text("agenda-later")
                onClicked: page.shift(1)
            }
            Button {
                objectName: "dayToday"
                visible: page.shown !== null && !page.shown.today
                text: page.sioul.text("day-back-today")
                onClicked: page.show("")
            }
            // What is shown: the page or the hours, a filter (square), kept on this device.
            Button {
                objectName: "dayHours"
                readonly property bool chooses: true

                checkable: true
                checked: page.hoursShown
                icon.name: "chronometer"
                display: AbstractButton.IconOnly
                Accessible.name: page.sioul.text("day-hours")
                ToolTip.visible: hovered
                ToolTip.text: page.sioul.text(page.hoursShown ? "day-page" : "day-hours")
                ToolTip.delay: 300
                onClicked: page.hoursShown = !page.hoursShown
            }
            Button {
                objectName: "dayMore"
                text: "⋮"
                Accessible.name: page.sioul.text("ui-more")
                onClicked: moreMenu.popup(this)
            }
        }

        // The hours: the Agenda's Day itself, made the first time it is asked.
        Loader {
            id: hoursLoader

            Layout.fillWidth: true
            Layout.fillHeight: true
            visible: page.hoursShown
            active: page.hoursShown || hoursLoader.item !== null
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
            onLoaded: {
                if (page.date !== "")
                    hoursLoader.item.showDay(page.day)
            }
        }

        ListView {
            id: list

            objectName: "dayLines"
            visible: !page.hoursShown
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: 0
            model: page.rows
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            // At the top with more written days before: seven more, the place kept.
            onAtYBeginningChanged: {
                if (list.atYBeginning && list.moving && page.shown && page.shown.more) {
                    page.fromEnd = list.contentHeight - list.contentY
                    page.earlier += 7
                    page.load()
                }
            }

            delegate: Loader {
                id: rowLoader

                required property var modelData
                required property int index

                width: ListView.view.width
                sourceComponent: rowLoader.modelData.type === "head" ? headRow : rowLoader.modelData.type === "placed" ? placedRow : lineRow

                Component {
                    id: headRow

                    Label {
                        objectName: "dayHead:" + rowLoader.modelData.date
                        topPadding: rowLoader.index === 0 ? 0 : page.theme.gap
                        bottomPadding: 4
                        // The day shown has its head at the top of the page already.
                        visible: rowLoader.modelData.shown !== true
                        height: visible ? implicitHeight : 0
                        text: rowLoader.modelData.title
                        textFormat: Text.PlainText
                        color: page.theme.muted
                        font.bold: true
                    }
                }

                // An appointment at its hour, a task of the day: its card on a press.
                Component {
                    id: placedRow

                    ItemDelegate {
                        id: placedItem

                        objectName: "dayPlaced:" + rowLoader.modelData.key
                        readonly property var row: rowLoader.modelData
                        readonly property bool event: placedItem.row.kind === "event"

                        height: Math.max(44, implicitHeight)
                        onClicked: page.window.openThing({ kind: placedItem.row.kind, uri: placedItem.row.uri, key: placedItem.row.key, start: placedItem.row.start, title: placedItem.row.title })
                        contentItem: RowLayout {
                            spacing: 8

                            Label {
                                Layout.preferredWidth: 48
                                text: page.hourOf(placedItem.row)
                                textFormat: Text.PlainText
                                color: page.theme.muted
                            }
                            Rectangle {
                                // A bar for an appointment, a circle for a task, filled once done.
                                Layout.preferredWidth: placedItem.event ? 4 : 12
                                Layout.preferredHeight: placedItem.event ? 20 : 12
                                radius: placedItem.event ? 2 : 6
                                color: placedItem.event ? page.theme.accent : (placedItem.row.done ? page.theme.muted : "transparent")
                                border.color: page.theme.edge
                                border.width: placedItem.event ? 0 : 1
                            }
                            Label {
                                Layout.fillWidth: true
                                text: placedItem.row.title
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                font.strikeout: placedItem.row.done
                                color: placedItem.row.done ? page.theme.muted : page.theme.text
                            }
                        }
                    }
                }

                // A written line: a dash, or a task's circle, or an appointment's bar.
                Component {
                    id: lineRow

                    ItemDelegate {
                        id: lineItem

                        objectName: "dayLine:" + rowLoader.modelData.date + ":" + rowLoader.modelData.at
                        readonly property var row: rowLoader.modelData
                        readonly property bool editing: page.changing === lineItem.row.date + ":" + lineItem.row.at

                        height: Math.max(44, implicitHeight)
                        onClicked: {
                            if (lineItem.row.kind === "line")
                                page.menuFor(lineItem.row, lineItem)
                            else
                                page.openRow(lineItem.row)
                        }
                        onPressAndHold: page.menuFor(lineItem.row, lineItem)
                        TapHandler {
                            acceptedButtons: Qt.RightButton
                            onTapped: page.menuFor(lineItem.row, lineItem)
                        }
                        contentItem: RowLayout {
                            spacing: 8

                            Label {
                                Layout.preferredWidth: 12
                                horizontalAlignment: Text.AlignHCenter
                                text: lineItem.row.kind === "task" ? (lineItem.row.done ? "●" : "○") : lineItem.row.kind === "event" ? "▏" : "–"
                                color: lineItem.row.kind === "event" ? page.theme.accent : page.theme.muted
                            }
                            Label {
                                visible: !lineItem.editing
                                Layout.fillWidth: true
                                text: lineItem.row.words
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                font.strikeout: lineItem.row.struck || lineItem.row.done
                                color: lineItem.row.struck ? page.theme.muted : page.theme.text
                            }
                            TextField {
                                id: changeField

                                objectName: "dayChange"
                                visible: lineItem.editing
                                Layout.fillWidth: true
                                text: lineItem.row.words
                                onVisibleChanged: {
                                    if (visible)
                                        changeField.forceActiveFocus()
                                }
                                onAccepted: {
                                    page.changing = ""
                                    if (changeField.text.trim() !== "" && changeField.text.trim() !== lineItem.row.words)
                                        page.write("change", lineItem.row, changeField.text.trim())
                                }
                                Keys.onEscapePressed: page.changing = ""
                            }
                        }
                    }
                }
            }
        }

        // Once words are typed: what the two buttons would make of them, said beforehand.
        RowLayout {
            Layout.fillWidth: true
            visible: !page.hoursShown && field.text.trim() !== ""
            spacing: 8

            Button {
                objectName: "dayMakeTask"
                text: page.offer ? page.offer.task : page.sioul.text("day-offer-task")
                onClicked: page.writeField("task")
            }
            Button {
                objectName: "dayMakeEvent"
                text: page.offer ? page.offer.event : page.sioul.text("day-offer-event")
                onClicked: page.writeField("event")
            }
            Item {
                Layout.fillWidth: true
            }
        }

        TextField {
            id: field

            objectName: "dayField"
            visible: !page.hoursShown
            Layout.fillWidth: true
            placeholderText: page.shown && !page.shown.today ? page.sioul.textWith("day-write-for", "day", page.shown.title) : page.sioul.text("day-write")
            onTextChanged: offerTimer.restart()
            onAccepted: page.writeField(page.shown && page.shown.enter === "task" ? "task" : "add")
        }
    }

    SioulMenu {
        id: lineMenu

        // The line the menu is for.
        property var row: null
        readonly property bool plain: lineMenu.row !== null && lineMenu.row.kind === "line"
        readonly property bool past: lineMenu.row !== null && page.today !== "" && lineMenu.row.date < page.today

        MenuItem {
            objectName: "dayOpen"
            visible: lineMenu.row !== null && !lineMenu.plain
            height: visible ? implicitHeight : 0
            text: page.sioul.text("day-line-open")
            onTriggered: page.openRow(lineMenu.row)
        }
        MenuItem {
            objectName: "dayToTask"
            visible: lineMenu.plain
            height: visible ? implicitHeight : 0
            text: page.sioul.text("day-line-task")
            onTriggered: page.write("task", lineMenu.row, lineMenu.row.words)
        }
        MenuItem {
            objectName: "dayToEvent"
            visible: lineMenu.plain
            height: visible ? implicitHeight : 0
            text: page.sioul.text("day-line-event")
            onTriggered: page.write("event", lineMenu.row, lineMenu.row.words)
        }
        // A plain line of a past day written again on today's page; the old one stays.
        MenuItem {
            objectName: "dayAgain"
            visible: lineMenu.plain && lineMenu.past
            height: visible ? implicitHeight : 0
            text: page.sioul.text("day-line-again")
            onTriggered: page.write("again", lineMenu.row, lineMenu.row.words)
        }
        MenuItem {
            objectName: "dayStrike"
            text: page.sioul.text(lineMenu.row && lineMenu.row.struck ? "day-line-unstrike" : "day-line-strike")
            onTriggered: page.write(lineMenu.row.struck ? "unstrike" : "strike", lineMenu.row, "")
        }
        MenuItem {
            objectName: "dayChangeLine"
            visible: lineMenu.plain
            height: visible ? implicitHeight : 0
            text: page.sioul.text("day-line-change")
            onTriggered: page.changing = lineMenu.row.date + ":" + lineMenu.row.at
        }
        MenuItem {
            objectName: "dayRemove"
            text: page.sioul.text("day-line-remove")
            onTriggered: page.write("remove", lineMenu.row, "")
        }
    }

    SioulMenu {
        id: moreMenu

        MenuItem {
            objectName: "dayGoTo"
            text: page.sioul.text("day-go-to")
            onTriggered: {
                goField.date = page.day
                goDialog.open()
            }
        }
    }

    // « Aller à un jour… ».
    Dialog {
        id: goDialog

        objectName: "dayGoDialog"
        modal: true
        anchors.centerIn: parent
        title: page.sioul.text("day-go-to")
        standardButtons: Dialog.Ok | Dialog.Cancel
        onAccepted: {
            if (/^\d{4}-\d{2}-\d{2}$/.test(goField.date))
                page.show(goField.date)
        }

        DateField {
            id: goField

            theme: page.theme
            sioul: page.sioul
        }
    }

    // Asked once, at the first line: where the days' pages go.
    Dialog {
        id: folderDialog

        objectName: "dayFolderDialog"
        modal: true
        anchors.centerIn: parent
        title: page.sioul.text("day-folder-title")
        // Cancelled: the words typed go back into the field, never lost (review 28 R28-9).
        onRejected: {
            if (page.held && page.held.at === -1 && field.text === "")
                field.text = page.held.words
            page.held = null
        }

        TextField {
            id: folderField

            objectName: "dayFolder"
            width: Math.min(360, page.width - 48)
            onAccepted: folderDialog.accept()
        }

        footer: DialogButtonBox {
            Button {
                objectName: "dayFolderKeep"
                text: page.sioul.text("day-folder-keep")
                highlighted: true
                DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole
            }
        }
        onAccepted: {
            const folder = folderField.text.trim() || (page.shown ? page.shown.proposed : "")
            page.sioul.setSetting("days_folder", JSON.stringify(folder))
            page.toldFolder = folder
            const order = page.held
            page.held = null
            if (page.shown)
                page.shown = Object.assign({}, page.shown, { folder_said: true })
            if (order)
                page.send(order, folder)
        }
    }
}
