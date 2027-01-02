// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Tasks ▸ « La journée », the page one writes on (bullet journal 15o;
// docs/days.md; the guide's tasks page). At the top, one list by time
// (tasks-availability §6.1): the day's appointments and its tasks at the hour
// the day lays them, each task ticked from its circle, a task dated today with
// its diamond and « avant 19:00 », the written lines that start with an hour
// among them; then the tasks the hours do not hold (`placed`); then, today,
// « D'avant », what was asked before today and is still open (`before`), which
// the filter « Date passée » shows, hides or keeps alone. Below, what the
// person writes: plain lines, kept as typed. The earlier written days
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
// - Today's tasks change place by hand (docs/tasks.md, "The day's order by
//   hand"): a task's grip dragged, Alt+↑ and Alt+↓ on its row, « Plus tôt » and
//   « Plus tard » in its menu (`moveInDay`); the hours follow, nothing is
//   pinned. « Refaire le plan » in ⋮ forgets that order.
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
    // A wide window (tasks-availability T10): the page and the hours side by side, the clock
    // showing or hiding the hours beside the page rather than in its place.
    readonly property bool wide: page.width >= 1100
    readonly property bool sideBySide: page.wide && page.hoursShown
    // The page's list and its field show: alone, or beside the hours on a wide window.
    readonly property bool pageShown: !page.hoursShown || page.sideBySide
    // The Agenda's Day of the hours, once made: what TasksPage gives the window as `agendaDay`.
    readonly property var agendaDay: hoursLoader.item
    // « Date passée »: "" with the rest, "hidden", "only"; kept on this device (`viewdisplay`, "day").
    property string passed: ""
    // Something of today was asked before it, or the filter is set: the filter shows.
    readonly property bool passedOffered: page.shown !== null && page.shown.today && (page.passed !== "" || (page.shown.before || []).length > 0 || (page.shown.placed || []).some(p => (p.asked || "") !== ""))
    // What the two buttons would make of the words typed: {words, task, event}.
    property var offer: null
    // The line being changed in place, by what it was (`nameOf`): never by its place, where another
    // device's line above would put its own; "" none.
    property string changing: ""
    // What is typed in it; null while nothing is.
    property var typedChange: null
    // Words sent to be written, by their token: in sight again when they are refused.
    property var sent: ({})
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
    // The day shown, from its midnight to the next, in seconds: an appointment over several
    // days is placed on each of them (`days::placed`), and its hours are said against these.
    readonly property var bounds: {
        if (page.day === "")
            return { start: 0, end: 0 }
        const start = new Date(page.day + "T00:00:00")
        const end = new Date(start)
        end.setDate(end.getDate() + 1)
        return { start: start.getTime() / 1000, end: end.getTime() / 1000 }
    }
    // The rows of the list: each earlier day's head and lines, then the day's own
    // head and one list by time (tasks-availability §6.1): whole days, then the
    // appointments, the tasks the day lays and the written lines that start with
    // an hour (« 15:00 appeler la banque »), by their time; then the tasks the
    // hours do not hold; then the other lines written, as built; today, « D'avant » last.
    readonly property var rows: {
        const out = []
        if (!page.shown)
            return out
        // Of two lines written the same on a day, which one (`nth`).
        const seen = {}
        const named = line => {
            const name = line.date + "\n" + line.was
            seen[name] = (seen[name] || 0) + 1
            line.nth = seen[name]
            return line
        }
        for (const earlier of page.shown.earlier || []) {
            out.push({ type: "head", title: earlier.title, date: earlier.date })
            for (const line of earlier.lines)
                out.push(named(Object.assign({ type: "line", date: earlier.date }, line)))
        }
        out.push({ type: "head", title: page.shown.title, date: page.shown.date, shown: true })
        const timed = []
        // The filter narrows today alone: another day has nothing from before.
        const only = page.shown.today && page.passed === "only"
        const hidden = page.shown.today && page.passed === "hidden"
        for (const placed of page.shown.placed || []) {
            if ((placed.asked || "") !== "" ? hidden : only)
                continue
            // An appointment begun on an earlier day comes first, at no hour of its own; one
            // that also goes on past the day holds the whole of it, as a whole day does.
            const before = page.beganBefore(placed)
            const rank = placed.all_day || (before && page.endsAfter(placed)) ? 0 : placed.start > 0 ? 1 : 2
            timed.push(Object.assign({ type: "placed", rank: rank, time: before ? page.bounds.start : placed.start }, placed))
        }
        for (const line of only ? [] : page.shown.lines || [])
            if (line.hour > 0)
                timed.push(named(Object.assign({ type: "line", date: page.shown.date, rank: 1, time: line.hour }, line)))
        // By rank then time; the order read kept within (an index breaks ties: a sort need not be stable).
        timed.forEach((row, i) => row.index = i)
        timed.sort((a, b) => a.rank - b.rank || (a.rank === 1 ? a.time - b.time : 0) || a.index - b.index)
        for (const row of timed)
            out.push(row)
        for (const line of only ? [] : page.shown.lines || [])
            if (!(line.hour > 0))
                out.push(named(Object.assign({ type: "line", date: page.shown.date }, line)))
        const before = hidden ? [] : page.shown.before || []
        if (before.length > 0)
            out.push({ type: "head", title: page.sioul.text("day-from-before"), date: "before" })
        for (const placed of before)
            out.push(Object.assign({ type: "placed" }, placed))
        return out
    }
    // Where the list opens on today: the first row of the day still to come (its end, or its
    // time, from now on), else the first at no time; what is over is above, by scrolling up.
    readonly property int nowIndex: {
        const rows = page.rows
        let head = -1
        for (let i = 0; i < rows.length; ++i) {
            if (rows[i].type === "head" && rows[i].shown === true) {
                head = i
                continue
            }
            if (head < 0 || rows[i].rank === undefined)
                continue
            const now = Date.now() / 1000
            if (rows[i].rank === 2 || (rows[i].rank === 1 && Math.max(rows[i].end || 0, rows[i].time) >= now))
                return i
        }
        return head
    }

    // What a written line is known by: its day, its words as written, and which of those written the same.
    function nameOf(line) {
        return [line.date, line.was, line.nth].join("\n")
    }
    // The line being changed is shown no more (another device changed it or took it out): what was
    // typed goes in the field below, in sight, and is written nowhere by itself.
    onRowsChanged: {
        if (page.changing === "" || page.rows.some(row => row.type === "line" && page.nameOf(row) === page.changing))
            return
        const typed = page.typedChange
        page.leaveChange()
        if (typed !== null && typed.trim() !== "") {
            page.keepInSight(typed)
            page.sioul.status = page.sioul.text("day-line-gone")
        }
    }
    function leaveChange(): void {
        page.changing = ""
        page.typedChange = null
    }
    // Words not written, in the field below after what is typed there.
    function keepInSight(words: string): void {
        field.text = (field.text.trim() === "" ? "" : field.text.trim() + " ") + words
        if (page.visible && page.pageShown)
            field.forceActiveFocus()
    }
    // What is typed in the line being changed, written on it; nothing when nothing changed.
    function endChange(): void {
        Qt.inputMethod.commit()
        const line = page.rows.find(row => row.type === "line" && page.nameOf(row) === page.changing)
        const words = (page.typedChange || "").trim()
        page.leaveChange()
        if (line && words !== "" && words !== line.words)
            page.write("change", line, words)
    }

    // What the page asks of Sioul: the day, the earlier days, the folder told. One place
    // makes it, so that the answer's key (`onAnswered`) is always the question asked:
    // R28-14 added the folder to the question and not to the key, and every answer
    // that came later than the ask was dropped, the page left blank (25 December).
    function asked() {
        return JSON.stringify({ date: page.date, earlier: page.earlier, folder: page.toldFolder })
    }

    // Read the page again: the day asked, with the earlier days asked.
    function load() {
        const kept = page.sioul.ask("day-page", page.asked())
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
            Qt.callLater(() => {
                // Today opens at now (tasks-availability §6.1); another day at its end, as built.
                if (page.shown.today && page.nowIndex >= 0)
                    list.positionViewAtIndex(page.nowIndex, ListView.Beginning)
                else
                    list.positionViewAtEnd()
            })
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
        page.endChange()
        page.date = date === page.today ? "" : date
        page.earlier = 7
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
        if (["add", "change", "task", "event"].indexOf(order.action) >= 0 && (order.action === "change" || order.at === -1))
            page.sent[String(page.written)] = order.words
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

    // A row's hour on the page: an appointment's start, where the day lays a task (or
    // when it was done); « – » for a task at no time; "" for a whole day.
    function hourOf(row) {
        if (row.all_day || page.beganBefore(row))
            return ""
        if (!row.start)
            return row.kind === "task" ? "–" : ""
        return Qt.formatTime(new Date(row.start * 1000), "HH:mm")
    }

    function clock(seconds) {
        return Qt.formatTime(new Date(seconds * 1000), "HH:mm")
    }

    // An appointment at hours that began before the day shown, or ends after it.
    function beganBefore(row) {
        return row.kind === "event" && !row.all_day && row.start > 0 && row.start < page.bounds.start
    }
    function endsAfter(row) {
        return row.kind === "event" && !row.all_day && row.end > page.bounds.end
    }

    // The few muted words on a row's right (§6.1): an appointment « jusqu'à 14:45 », its
    // day said when it ends on another (« jusqu'à dimanche 27, 17:00 »: 25 December, a
    // stay of three days read as ending at 17:00 the same day); a
    // task dated today « avant 18:15 » (its diamond drawn beside), its length, « plus
    // tard aujourd'hui » once put back; a task done, its minutes.
    function wordsOf(row) {
        if (row.kind === "event") {
            if (row.all_day || !row.end)
                return ""
            if (page.endsAfter(row))
                return page.sioul.textArgs("day-row-until-day", JSON.stringify({
                    day: new Date(row.end * 1000).toLocaleDateString(Qt.locale(page.sioul.text("qt-locale")), "dddd d"),
                    hour: page.clock(row.end) }))
            return page.sioul.textWith("day-row-until", "hour", page.clock(row.end))
        }
        const words = []
        if (!row.done && (row.asked_said || "") !== "")
            words.push(row.asked_said)
        if (!row.done && row.dated && row.by > 0)
            words.push(page.sioul.textWith(row.start > 0 && row.end > row.by ? "day-row-past" : "day-row-by", "hour", page.clock(row.by)))
        if (row.minutes > 0)
            words.push(page.sioul.textWith("day-row-minutes", "minutes", String(row.minutes)))
        if (!row.done && row.put_back)
            words.push(row.put_back_said ? row.put_back_said : page.sioul.text("day-row-later"))
        return words.join(" · ")
    }

    // A task's circle pressed: done, without opening its card.
    function tick(row) {
        if (row.kind === "task" && !row.done)
            page.sioul.setTaskStatus(row.key, "completed")
    }

    // Whether `row` is one of today's tasks the day places: what its order is made of.
    function ordered(row): bool {
        return page.shown !== null && page.shown.today && row !== null && row.kind === "task" && !row.done && row.rank !== undefined
    }
    // A task put elsewhere in today's order; Sioul says its new hour, or why it stays.
    function reorder(row, to) {
        if (page.ordered(row))
            page.sioul.moveInDay(row.key, to)
    }
    // Alt+↑ and Alt+↓ on a task's row: whether the key was one of them.
    function orderKey(event, row): bool {
        const up = event.key === Qt.Key_Up
        if (!(event.modifiers & Qt.AltModifier) || (!up && event.key !== Qt.Key_Down))
            return false
        page.reorder(row, up ? "earlier" : "later")
        event.accepted = true
        return true
    }

    // A task's grip dragged: its row's key, and where it would go: {index, after}, null for nowhere.
    property string dragKey: ""
    property var dropAt: null
    // The pointer's height in the list's view, while it drags.
    property real dragY: 0

    // Where a task let go at `dragY` goes: by the middle of the row there, over those the day places only.
    function aim() {
        const y = list.contentY + page.dragY
        let last = -1
        page.dropAt = null
        for (let i = 0; i < page.rows.length; ++i) {
            const row = page.rows[i]
            if (row.type !== "placed" || (row.rank !== 1 && row.rank !== 2) || row.done)
                continue
            // What is over holds no place: above it is before the first thing still to come.
            if (row.kind === "event" && row.end > 0 && row.end <= Date.now() / 1000)
                continue
            const item = list.itemAtIndex(i)
            if (item) {
                if (y < item.y + item.height / 2) {
                    page.dropAt = { index: i, after: false }
                    return
                }
                last = i
            }
        }
        if (last >= 0)
            page.dropAt = { index: last, after: true }
    }
    function endDrag(dropped: bool): void {
        const key = page.dragKey
        const at = page.dropAt
        page.dragKey = ""
        page.dropAt = null
        if (!dropped || key === "" || at === null || at.index >= page.rows.length)
            return
        const moved = page.rows.find(row => row.type === "placed" && row.rank !== undefined && row.key === key)
        const row = page.rows[at.index]
        if (moved && row.key !== key)
            page.reorder(moved, (at.after ? "after " : "before ") + row.key)
    }
    // Near the list's top or bottom, a drag scrolls it.
    Timer {
        interval: 16
        repeat: true
        running: page.dragKey !== ""
        onTriggered: {
            const room = 40
            const most = Math.max(0, list.contentHeight - list.height)
            const step = page.dragY < room ? Math.max(-12, (page.dragY - room) / 4) : page.dragY > list.height - room ? Math.min(12, (page.dragY - list.height + room) / 4) : 0
            const next = Math.max(list.originY, Math.min(list.originY + most, list.contentY + step))
            if (step !== 0 && next !== list.contentY) {
                list.contentY = next
                page.aim()
            }
        }
    }

    function taskMenuFor(row, item) {
        taskMenu.row = row
        taskMenu.popup(item)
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
        page.askDisplay()
        page.readDisplay()
        page.load()
    }
    // Shown again: an agent may have set the filter meanwhile.
    onVisibleChanged: {
        if (page.visible)
            page.askDisplay()
    }

    // The filter as this device kept it: read off the window's thread, then told (`readDisplay`).
    function askDisplay() {
        if (typeof page.sioul.reloadViewDisplays === "function")
            page.sioul.reloadViewDisplays()
    }

    // « Date passée » as this device kept it, set here or by an agent.
    function readDisplay() {
        if (typeof page.sioul.viewDisplay === "function")
            page.passed = JSON.parse(page.sioul.viewDisplay("day") || "{}").passed || ""
    }

    Connections {
        target: page.sioul

        function onAnswered(key, answer) {
            if (key === "day-page " + page.asked())
                page.take(answer)
            else if (key.startsWith("day-written ")) {
                const token = key.slice("day-written ".length)
                const words = page.sent[token]
                delete page.sent[token]
                // Refused: why is said already (daypage.rs).
                if (words !== undefined && (JSON.parse(answer || "{}").problem || "") !== "")
                    page.keepInSight(words)
                page.load()
            }
            else if (key.startsWith("day-offer ") && field.text.trim() !== "") {
                const offer = JSON.parse(answer || "{}")
                if (offer.words === field.text.trim())
                    page.offer = offer
            }
        }
        function onViewDisplaysChanged() {
            page.readDisplay()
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

        // Today, with a task dated today with an hour: whether it fits, in one line (§4.6).
        Label {
            objectName: "dayByHour"
            visible: page.pageShown && page.shown !== null && (page.shown.by_hour || "") !== ""
            Layout.fillWidth: true
            text: page.shown ? page.shown.by_hour || "" : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: page.theme.muted
        }

        // What was asked before today: with the rest, hidden, or alone; only where it changes something.
        PassedDrop {
            objectName: "dayPassed"
            visible: page.pageShown && page.passedOffered
            sioul: page.sioul
            theme: page.theme
            passed: page.passed
            onAsked: passed => {
                page.passed = passed
                page.sioul.setViewDisplay("day", JSON.stringify({ passed: passed }))
            }
        }

        // The page, and the hours in its place; on a wide window side by side (T10).
        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: page.theme.gap

            // A line stays while the day is read again: the words being changed in it with it.
            RowKeeper {
                id: lines

                list: page.rows
                view: list
                keyOf: row => row.type === "line" ? page.nameOf(row) : [row.type, row.date || "", row.key || ""].join("|")
            }
            ListView {
                id: list

                objectName: "dayLines"
                visible: page.pageShown
                Layout.fillWidth: true
                Layout.fillHeight: true
                // Beside the hours: a share of the width, the hours taking the rest.
                Layout.preferredWidth: page.sideBySide ? page.width * 0.45 : -1
                clip: true
                spacing: 0
                model: lines.model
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

                    required property int rowKey
                    readonly property var modelData: lines.entry(rowLoader.rowKey)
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

                    // An appointment at its hour, a task of the day at the hour the day lays it: its
                    // card on a press; a task's circle is its tick; a right click or a long press
                    // opens a task's menu. On a phone the words go under the title.
                    Component {
                        id: placedRow

                        ItemDelegate {
                            id: placedItem

                            objectName: "dayPlaced:" + rowLoader.modelData.key
                            readonly property var row: rowLoader.modelData
                            readonly property bool event: placedItem.row.kind === "event"
                            readonly property bool narrow: page.width < 600
                            readonly property string words: page.wordsOf(placedItem.row)

                            height: Math.max(placedItem.narrow && placedItem.words !== "" ? 56 : 44, implicitHeight)
                            onClicked: page.window.openThing({ kind: placedItem.row.kind, uri: placedItem.row.uri, key: placedItem.row.key, start: placedItem.row.start, title: placedItem.row.title })
                            opacity: page.dragKey !== "" && page.dragKey === placedItem.row.key ? 0.5 : 1
                            // The Menu key: its menu, by the row; Alt+↑ and Alt+↓: its place in the day.
                            Keys.onPressed: event => {
                                if (page.orderKey(event, placedItem.row))
                                    return
                                if (!placedItem.event && page.theme.menuKey(event, placedItem))
                                    page.taskMenuFor(placedItem.row, placedItem)
                            }
                            onPressAndHold: {
                                if (!placedItem.event)
                                    page.taskMenuFor(placedItem.row, placedItem)
                            }
                            TapHandler {
                                acceptedButtons: Qt.RightButton
                                onTapped: {
                                    if (!placedItem.event)
                                        page.taskMenuFor(placedItem.row, placedItem)
                                }
                            }
                            // Where the task dragged would go.
                            Rectangle {
                                readonly property var at: page.dropAt !== null && page.dropAt.index === rowLoader.index ? page.dropAt : null

                                objectName: "dayDropLine"
                                visible: at !== null
                                width: parent.width
                                height: 2
                                y: at !== null && at.after ? parent.height - 2 : 0
                                color: page.theme.accent
                                z: 1
                            }
                            contentItem: RowLayout {
                                spacing: 8

                                Label {
                                    objectName: "dayPlacedHour"
                                    Layout.preferredWidth: 48
                                    text: page.hourOf(placedItem.row)
                                    textFormat: Text.PlainText
                                    color: page.theme.muted
                                }
                                // A bar for an appointment.
                                Rectangle {
                                    visible: placedItem.event
                                    Layout.preferredWidth: 4
                                    Layout.preferredHeight: 20
                                    radius: 2
                                    color: page.theme.accent
                                }
                                // A task's circle: its tick, filled once done.
                                AbstractButton {
                                    id: tickButton

                                    objectName: "dayTick:" + placedItem.row.key
                                    visible: !placedItem.event
                                    Layout.preferredWidth: 24
                                    Layout.preferredHeight: 24
                                    focusPolicy: Qt.TabFocus
                                    Accessible.role: Accessible.CheckBox
                                    Accessible.name: page.sioul.textWith("day-row-tick", "title", placedItem.row.title)
                                    Accessible.checked: placedItem.row.done
                                    onClicked: page.tick(placedItem.row)
                                    Keys.onReturnPressed: page.tick(placedItem.row)
                                    Keys.onEnterPressed: page.tick(placedItem.row)
                                    contentItem: Item {
                                        Rectangle {
                                            anchors.centerIn: parent
                                            width: 14
                                            height: 14
                                            radius: 7
                                            color: placedItem.row.done ? page.theme.muted : "transparent"
                                            border.color: tickButton.activeFocus ? page.theme.accent : page.theme.edge
                                            border.width: tickButton.activeFocus ? 2 : 1
                                        }
                                    }
                                    background: Item {}
                                }
                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 0

                                    Label {
                                        Layout.fillWidth: true
                                        text: placedItem.row.title
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        font.strikeout: placedItem.row.done
                                        color: placedItem.row.done ? page.theme.muted : page.theme.text
                                    }
                                    Label {
                                        objectName: "dayPlacedWordsUnder"
                                        visible: placedItem.narrow && placedItem.words !== ""
                                        Layout.fillWidth: true
                                        text: placedItem.words
                                        textFormat: Text.PlainText
                                        elide: Text.ElideRight
                                        color: page.theme.muted
                                    }
                                }
                                // The diamond of a date asked, on a task dated today (the Agenda's mark).
                                Label {
                                    objectName: "dayPlacedDiamond"
                                    visible: !placedItem.event && placedItem.row.dated === true && !placedItem.row.done
                                    text: "◆"
                                    color: page.theme.accent
                                }
                                Label {
                                    objectName: "dayPlacedWords"
                                    visible: !placedItem.narrow && placedItem.words !== ""
                                    text: placedItem.words
                                    textFormat: Text.PlainText
                                    color: page.theme.muted
                                }
                                // Its grip: three lines, dragged to change its place in the day; the list holds still.
                                MouseArea {
                                    id: grip

                                    objectName: "dayGrip:" + placedItem.row.key
                                    visible: page.ordered(placedItem.row)
                                    Layout.preferredWidth: page.theme.compact ? 44 : 28
                                    Layout.fillHeight: true
                                    Layout.minimumHeight: 28
                                    preventStealing: true
                                    cursorShape: grip.pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                                    Accessible.role: Accessible.Grip
                                    Accessible.name: page.sioul.textWith("day-order-grip", "title", placedItem.row.title)
                                    ToolTip.visible: gripHover.hovered && !grip.pressed
                                    ToolTip.delay: 600
                                    ToolTip.text: page.theme.plain(Accessible.name)
                                    property real from: 0

                                    onPressed: mouse => grip.from = mouse.y
                                    onPositionChanged: mouse => {
                                        if (!grip.pressed || (page.dragKey === "" && Math.abs(mouse.y - grip.from) < 8))
                                            return
                                        page.dragKey = placedItem.row.key
                                        page.dragY = grip.mapToItem(list, 0, mouse.y).y
                                        page.aim()
                                    }
                                    onReleased: page.endDrag(true)
                                    onCanceled: page.endDrag(false)

                                    HoverHandler {
                                        id: gripHover
                                    }

                                    Column {
                                        anchors.centerIn: parent
                                        spacing: 3

                                        Repeater {
                                            model: 3

                                            Rectangle {
                                                width: 12
                                                height: 2
                                                radius: 1
                                                color: page.theme.muted
                                            }
                                        }
                                    }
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
                            readonly property bool editing: page.changing !== "" && page.changing === page.nameOf(lineItem.row)

                            height: Math.max(44, implicitHeight)
                            onClicked: {
                                if (lineItem.row.kind === "line")
                                    page.menuFor(lineItem.row, lineItem)
                                else
                                    page.openRow(lineItem.row)
                            }
                            // The Menu key: its menu, by the row.
                            Keys.onPressed: event => {
                                if (page.theme.menuKey(event, lineItem))
                                    page.menuFor(lineItem.row, lineItem)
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
                                FormField {
                                    id: changeField

                                    objectName: "dayChange"
                                    visible: lineItem.editing
                                    Layout.fillWidth: true
                                    given: [lineItem.row.words || ""]
                                    onVisibleChanged: {
                                        if (visible)
                                            changeField.forceActiveFocus()
                                        else
                                            changeField.kept.giveUp()
                                    }
                                    // Its row made again while it is changed (the list scrolled away and back).
                                    Component.onCompleted: {
                                        if (lineItem.editing && page.typedChange !== null)
                                            changeField.text = page.typedChange
                                    }
                                    onTextEdited: page.typedChange = changeField.text
                                    onAccepted: {
                                        page.typedChange = changeField.text
                                        page.endChange()
                                    }
                                    // This Escape is the field's, before the card's or the page's beside it.
                                    Keys.onShortcutOverride: event => {
                                        if (event.key === Qt.Key_Escape)
                                            event.accepted = true
                                    }
                                    Keys.onEscapePressed: page.leaveChange()
                                }
                            }
                        }
                    }
                }
            }
            // The hours: the Agenda's Day itself, made the first time it is asked.
            Loader {
                id: hoursLoader

                // What it holds, once made.
                readonly property var made: hoursLoader.item

                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredWidth: page.sideBySide ? page.width * 0.55 : -1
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
                        hoursLoader.made.showDay(page.day)
                }
            }
        }

        // Once words are typed: what the two buttons would make of them, said beforehand.
        RowLayout {
            Layout.fillWidth: true
            visible: page.pageShown && field.text.trim() !== ""
            spacing: 8

            Button {
                objectName: "dayMakeTask"
                text: page.theme.plain(page.offer ? page.offer.task : page.sioul.text("day-offer-task"))
                onClicked: page.writeField("task")
            }
            Button {
                objectName: "dayMakeEvent"
                text: page.theme.plain(page.offer ? page.offer.event : page.sioul.text("day-offer-event"))
                onClicked: page.writeField("event")
            }
            Item {
                Layout.fillWidth: true
            }
        }

        TextField {
            id: field

            objectName: "dayField"
            visible: page.pageShown
            Layout.fillWidth: true
            placeholderText: page.theme.plain(page.shown && !page.shown.today ? page.sioul.textWith("day-write-for", "day", page.shown.title) : page.sioul.text("day-write"))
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
            onTriggered: {
                page.endChange()
                page.changing = page.nameOf(lineMenu.row)
            }
        }
        MenuItem {
            objectName: "dayRemove"
            text: page.sioul.text("day-line-remove")
            onTriggered: page.write("remove", lineMenu.row, "")
        }
    }

    // A task's menu on its row (§6.1): open it, done, then « Pas maintenant » and « Pas aujourd'hui ».
    SioulMenu {
        id: taskMenu

        property var row: null
        // Its timer running, or a step's, a whole minute in: worked on, as PutOffMenu.qml reads it.
        property real nowMs: Date.now()
        readonly property var timer: typeof page.sioul.focusSession === "string" && page.sioul.focusSession !== "" ? JSON.parse(page.sioul.focusSession) : null
        readonly property bool timed: taskMenu.timer !== null && taskMenu.row !== null && (taskMenu.timer.of || [taskMenu.timer.task]).includes(taskMenu.row.key)
                                      && (taskMenu.timer.paused_at ? taskMenu.timer.paused_at : taskMenu.nowMs / 1000) - taskMenu.timer.start - (taskMenu.timer.paused || 0) >= 60
        property Timer clock: Timer {
            running: taskMenu.visible && taskMenu.timer !== null
            interval: 1000
            repeat: true
            triggeredOnStart: true
            onTriggered: taskMenu.nowMs = Date.now()
        }

        MenuItem {
            objectName: "dayTaskOpen"
            text: page.sioul.text("day-line-open")
            onTriggered: page.window.openThing({ kind: "task", uri: taskMenu.row.uri, key: taskMenu.row.key, start: 0, title: taskMenu.row.title })
        }
        MenuItem {
            objectName: "dayTaskDone"
            visible: taskMenu.row !== null && !taskMenu.row.done
            height: visible ? implicitHeight : 0
            text: page.sioul.text("task-done")
            onTriggered: page.tick(taskMenu.row)
        }
        // Its place among today's tasks: the hours follow.
        MenuItem {
            objectName: "dayTaskEarlier"
            visible: page.ordered(taskMenu.row)
            height: visible ? implicitHeight : 0
            text: page.sioul.text("day-order-earlier")
            onTriggered: page.reorder(taskMenu.row, "earlier")
        }
        MenuItem {
            objectName: "dayTaskLater"
            visible: page.ordered(taskMenu.row)
            height: visible ? implicitHeight : 0
            text: page.sioul.text("day-order-later")
            onTriggered: page.reorder(taskMenu.row, "later")
        }
        MenuItem {
            objectName: "dayTaskNotNow"
            visible: taskMenu.row !== null && !taskMenu.row.done && page.shown !== null && page.shown.today
            height: visible ? implicitHeight : 0
            text: page.sioul.text("task-not-now")
            onTriggered: page.sioul.notNow(taskMenu.row.key)
        }
        MenuItem {
            objectName: "dayTaskNotToday"
            // Never on a task « Non négociable », as Now's menu (review 32 R32-13).
            visible: taskMenu.row !== null && !taskMenu.row.done && taskMenu.row.firm !== true && page.shown !== null && page.shown.today
            height: visible ? implicitHeight : 0
            // A routine that skips, worked on: this press ends its turn done, and the line says so.
            text: page.sioul.text(taskMenu.row !== null && taskMenu.row.skips === true && (taskMenu.row.worked === true || taskMenu.timed) ? "task-enough-today" : "task-not-today")
            onTriggered: page.sioul.notToday(taskMenu.row.key)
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
        // Today's order is one set by hand: forgotten, the plan makes its own.
        MenuItem {
            objectName: "dayPlanAgain"
            visible: page.shown !== null && page.shown.today && page.shown.by_hand === true
            height: visible ? implicitHeight : 0
            text: page.sioul.text("task-plan-again")
            onTriggered: page.sioul.planAgain()
        }
    }

    // « Aller à un jour… ».
    Dialog {
        id: goDialog

        objectName: "dayGoDialog"
        modal: true
        anchors.centerIn: parent
        title: page.sioul.text("day-go-to").replace("…", "")

        header: DialogHead {
            sioul: page.sioul
            theme: page.theme
            title: goDialog.title
            closes: false
        }

        footer: DialogFoot {
            sioul: page.sioul
            theme: page.theme
            mainText: page.sioul.text("day-go-to").replace("…", "")
            onAccepted: goDialog.accept()
            onRejected: goDialog.reject()
        }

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

        header: DialogHead {
            sioul: page.sioul
            theme: page.theme
            title: folderDialog.title
            closes: false
        }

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

        footer: DialogFoot {
            sioul: page.sioul
            theme: page.theme
            mainName: "dayFolderKeep"
            mainText: page.sioul.text("day-folder-keep")
            cancels: false
            onAccepted: folderDialog.accept()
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
