// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// An event's time, under its pill (the event card's design, part 3): its
// start, its end, whole days or not, how it repeats and how that ends, its
// reminder. One editor, as a task's date holds its repeat. The repeat and
// the reminder are asked as they change; the times once, as the editor
// closes or at Enter, so that half a time typed writes nothing. Where the
// time is not yours to change (`writable` false), the whole value, your
// reminder, and last one line of why. « Plus » opens the form, for what is
// rare: another time zone, pauses, reminders of your own.
//
//     when.now().ask(pill)

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Popup {
    id: editor

    // Sioul's backend (backend.rs): its words in your language.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The event as its card reads it, and its form's fields (`event_card_whole`).
    required property var event
    required property var form
    // The reminder's choices, and the one it has; none where it cannot be chosen.
    property var reminds: []
    property string remind: ""
    property bool remindFree: false
    // Its time is yours to change; else why not, in one line.
    property bool writable: true
    property string why: ""
    // You in two places, or too close to another: one sentence each, first (EventCard's time pill).
    property var conflicts: []
    // Its repeat too (never a task's block).
    property bool repeatable: true
    property bool formOffered: true
    // Its times changed in its form alone (a meeting you organize: its guests are told there):
    // the form offered though its times cannot be changed here (review 39 R39-4).
    property bool formOnly: false
    // « Trouver un moment… » (shared availability §5): the other people with an agenda here;
    // none, no line. An action: a rounded button under the hours.
    property var findPeople: []
    // A work thing: searched inside work hours first (`together::Request::work`).
    property bool findForWork: false

    readonly property var repeats: ["", "daily", "weekly", "monthly", "yearly"]
    readonly property var endings: ["", "until", "count"]
    // The times as they were when it opened, and whose they were: what is typed is for that one alone.
    property string was: ""
    property var whose: undefined
    property var askedOf: undefined

    // The times changed: {start, end, all_day}, "2026-10-05T09:00", or "2026-10-05" for whole days.
    signal timesChanged(var times)
    // Fields of its repeat changed: {repeat, every, ends, until, count}.
    signal repeatChanged(var fields)
    signal remindChosen(string value)
    signal formAsked

    // A moment on the time zone Sioul shows, as a Date whose fields are that clock's.
    function wall(seconds) {
        const ms = seconds * 1000
        return new Date(ms + (typeof editor.sioul.zoneOffset === "function" ? editor.sioul.zoneOffset(seconds) + new Date(ms).getTimezoneOffset() * 60000 : 0))
    }

    // A moment as the form writes it: "2026-10-05T09:00" on the clock Sioul shows.
    function clockOf(seconds) {
        const d = editor.wall(seconds)
        return d.getFullYear() + "-" + editor.two(d.getMonth() + 1) + "-" + editor.two(d.getDate()) + "T" + editor.two(d.getHours()) + ":" + editor.two(d.getMinutes())
    }

    function two(n) {
        return (n < 10 ? "0" : "") + n
    }

    function dayOf(d) {
        return d.getFullYear() + "-" + editor.two(d.getMonth() + 1) + "-" + editor.two(d.getDate())
    }

    function ask(pill) {
        editor.parent = pill
        editor.y = pill.height
        const whole = editor.event.all_day === true
        const from = editor.wall(editor.event.start)
        const to = editor.wall(whole ? Math.max(editor.event.start, editor.event.end - 1) : editor.event.end)
        allDay.checked = whole
        startDay.date = editor.dayOf(from)
        endDay.date = editor.dayOf(to)
        startTime.text = whole ? "09:00" : editor.two(from.getHours()) + ":" + editor.two(from.getMinutes())
        endTime.text = whole ? "10:00" : editor.two(to.getHours()) + ":" + editor.two(to.getMinutes())
        editor.was = JSON.stringify(editor.times())
        editor.askedOf = editor.whose
        editor.follow()
        editor.open()
    }

    // The start and end as the fields say them; null while one is half typed.
    function times() {
        const whole = allDay.checked
        // Read from the text: an edit is said before the properties that follow it.
        const starts = startTime.readClock(startTime.text)
        const ends = endTime.readClock(endTime.text)
        const day = text => /^\d{4}-\d{2}-\d{2}$/.test(text)
        if (!day(startDay.date) || !day(endDay.date) || (!whole && (starts === "" || ends === "")))
            return null
        return whole ? { start: startDay.date, end: endDay.date, all_day: true } : { start: startDay.date + "T" + starts, end: endDay.date + "T" + ends, all_day: false }
    }

    // Its length in minutes as last read: the end follows the start. NaN once an end is given beside a
    // start that does not read: that end stays as typed when the start is corrected.
    property real length: 0

    function minutes(day, clock) {
        return Date.UTC(Number(day.slice(0, 4)), Number(day.slice(5, 7)) - 1, Number(day.slice(8, 10)), Number(clock.slice(0, 2)), Number(clock.slice(3, 5))) / 60000
    }

    function follow() {
        const now = editor.times()
        if (now === null)
            editor.length = NaN
        else
            editor.length = editor.minutes(endDay.date, now.all_day ? "00:00" : now.end.slice(11)) - editor.minutes(startDay.date, now.all_day ? "00:00" : now.start.slice(11))
    }

    function startMoved() {
        const now = editor.times()
        if (now === null)
            return
        // No length known, or an end typed before the start: the end stays, its day following a later one.
        if (!(editor.length >= 0)) {
            if (endDay.date < startDay.date)
                endDay.date = startDay.date
            return
        }
        const end = new Date((editor.minutes(startDay.date, now.all_day ? "00:00" : now.start.slice(11)) + editor.length) * 60000)
        endDay.date = end.toISOString().slice(0, 10)
        if (!now.all_day)
            endTime.text = end.toISOString().slice(11, 16)
    }

    // What was typed, asked once; a time that ends before it starts is not, and an hour that does not
    // read is refused in words.
    function commit() {
        if (editor.writable && !allDay.checked) {
            startTime.refuse()
            endTime.refuse()
            if (editor.askedOf === editor.whose && !startTime.refusal() && !endTime.refusal() && [startTime, endTime].some(one => !/[0-9]/.test(one.text)))
                editor.sioul.status = editor.sioul.text("dose-time-wrong")
        }
        const now = editor.writable && editor.askedOf === editor.whose ? editor.times() : null
        if (now === null || JSON.stringify(now) === editor.was)
            return
        if (now.end < now.start || (!now.all_day && now.end === now.start)) {
            editor.sioul.status = editor.sioul.text("event-end-before-start")
            return
        }
        editor.was = JSON.stringify(now)
        editor.timesChanged(now)
    }

    objectName: "eventWhenEditor"
    padding: 10
    margins: editor.theme.cardPadding
    onClosed: editor.commit()
    background: PopupGround {
        theme: editor.theme
    }

    component Head: Label {
        Layout.maximumWidth: 110
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: editor.theme.muted
    }

    GridLayout {
        width: parent.width
        columns: 2
        columnSpacing: 10
        rowSpacing: 6

        Repeater {
            model: editor.conflicts

            delegate: Label {
                required property string modelData

                objectName: "eventConflict"
                Layout.columnSpan: 2
                Layout.fillWidth: true
                Layout.preferredWidth: 0
                text: modelData
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: editor.theme.text
            }
        }
        Label {
            visible: !editor.writable
            Layout.columnSpan: 2
            Layout.fillWidth: true
            objectName: "eventWhenWhole"
            text: editor.event ? editor.event.when : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: editor.theme.text
        }
        Head {
            visible: editor.writable
            text: editor.sioul.text("event-starts")
        }
        Flow {
            visible: editor.writable
            Layout.fillWidth: true
            Layout.preferredWidth: 0
            spacing: 6

            DateField {
                id: startDay

                objectName: "eventStartDay"
                theme: editor.theme
                sioul: editor.sioul
                locale: editor.locale
                pickLabel: editor.sioul.text("event-pick-day")
                hourField: allDay.checked ? null : startTime
                onEdited: editor.startMoved()
            }
            ClockField {
                id: startTime

                height: startDay.height

                objectName: "eventStartTime"
                visible: !allDay.checked
                theme: editor.theme
                sioul: editor.sioul
                Accessible.name: editor.sioul.text("event-starts")
                onTextEdited: editor.startMoved()
                // Read whole: the length its end gives it, from here on.
                onEditingFinished: {
                    if (isNaN(editor.length) && editor.times() !== null)
                        editor.follow()
                }
                onAccepted: editor.close()
            }
            ClockWrong {
                width: Math.min(implicitWidth, parent.width)
                fields: [startTime]
                theme: editor.theme
            }
        }
        Head {
            visible: editor.writable
            text: editor.sioul.text("event-ends")
        }
        Flow {
            visible: editor.writable
            Layout.fillWidth: true
            Layout.preferredWidth: 0
            spacing: 6

            DateField {
                id: endDay

                objectName: "eventEndDay"
                theme: editor.theme
                sioul: editor.sioul
                locale: editor.locale
                pickLabel: editor.sioul.text("event-pick-day")
                hourField: allDay.checked ? null : endTime
                onEdited: editor.follow()
            }
            ClockField {
                id: endTime

                height: endDay.height

                objectName: "eventEndTime"
                visible: !allDay.checked
                end: true
                midnight: false
                theme: editor.theme
                sioul: editor.sioul
                Accessible.name: editor.sioul.text("event-ends")
                onTextEdited: editor.follow()
                onAccepted: editor.close()
            }
            ClockWrong {
                width: Math.min(implicitWidth, parent.width)
                fields: [endTime]
                theme: editor.theme
            }
        }
        Item {
            visible: editor.writable
            implicitWidth: 1
            implicitHeight: 1
        }
        CheckBox {
            id: allDay

            objectName: "eventAllDay"
            visible: editor.writable
            text: editor.sioul.text("agenda-all-day")
            onToggled: editor.follow()
        }
        Item {
            visible: findButton.visible
            implicitWidth: 1
            implicitHeight: 1
        }
        Button {
            id: findButton

            objectName: "eventFindTime"
            // Only when the event names someone with an agenda here (review 29 R29-7).
            visible: editor.writable && !allDay.checked && editor.findPeople.some(p => p.on)
            text: editor.sioul.text("together-find")
            onClicked: {
                const times = editor.times()
                const length = times && times.start && times.end ? Math.round((new Date(times.end) - new Date(times.start)) / 60000) : 60
                finder.begin(editor.findPeople, length > 0 ? length : 60, editor.event ? editor.event.uid || "" : "", editor.findForWork)
            }
        }
        Head {
            visible: repeatBox.visible
            text: editor.sioul.text("event-repeat")
        }
        ColumnLayout {
            id: repeatBox

            readonly property var said: editor.form && editor.form.edit ? editor.form.edit : ({})
            readonly property string unit: repeatBox.said.repeat || ""

            visible: editor.writable && editor.repeatable
            Layout.fillWidth: true
            spacing: 6

            PlainComboBox {
                objectName: "eventRepeat"
                Layout.fillWidth: true
                model: editor.repeats.map(r => editor.sioul.text("repeat-" + (r || "none")))
                currentIndex: Math.max(0, editor.repeats.indexOf(repeatBox.unit))
                Accessible.name: editor.sioul.text("event-repeat")
                onActivated: index => editor.repeatChanged({ repeat: editor.repeats[index] })
            }
            // Every how many of them, and how it ends: only once it repeats.
            Loader {
                active: repeatBox.unit !== ""
                visible: active
                Layout.fillWidth: true

                sourceComponent: Component {
                    Flow {
                        spacing: 6

                        Label {
                            height: every.height
                            verticalAlignment: Text.AlignVCenter
                            text: editor.sioul.textArgs("event-repeat-every", JSON.stringify({ unit: repeatBox.unit }))
                            textFormat: Text.PlainText
                            color: editor.theme.muted
                        }
                        SpinBox {
                            id: every

                            objectName: "eventEvery"
                            from: 1
                            to: 99
                            editable: true
                            value: Math.max(1, repeatBox.said.every || 1)
                            Accessible.name: editor.sioul.textArgs("event-repeat-every", JSON.stringify({ unit: repeatBox.unit }))
                            onValueModified: editor.repeatChanged({ every: every.value })
                        }
                        Label {
                            height: every.height
                            verticalAlignment: Text.AlignVCenter
                            text: editor.sioul.textArgs("event-repeat-unit", JSON.stringify({ unit: repeatBox.unit, n: every.value }))
                            textFormat: Text.PlainText
                            color: editor.theme.muted
                        }
                        Label {
                            height: every.height
                            verticalAlignment: Text.AlignVCenter
                            text: editor.sioul.text("event-repeat-ends")
                            color: editor.theme.muted
                        }
                        PlainComboBox {
                            id: ends

                            objectName: "eventRepeatEnds"
                            width: 210
                            model: editor.endings.map(e => editor.sioul.text("event-repeat-ends-" + (e || "never")))
                            currentIndex: Math.max(0, editor.endings.indexOf(repeatBox.said.ends || ""))
                            Accessible.name: editor.sioul.text("event-repeat-ends")
                            onActivated: index => editor.repeatChanged({ ends: editor.endings[index], until: repeatBox.said.until || startDay.date, count: Math.max(1, repeatBox.said.count || 10) })
                        }
                        DateField {
                            objectName: "eventRepeatUntil"
                            visible: ends.currentIndex === 1
                            theme: editor.theme
                            sioul: editor.sioul
                            locale: editor.locale
                            given: [repeatBox.said.until || ""]
                            onEdited: {
                                if (/^\d{4}-\d{2}-\d{2}$/.test(date))
                                    editor.repeatChanged({ ends: "until", until: date })
                            }
                        }
                        SpinBox {
                            id: count

                            objectName: "eventRepeatCount"
                            visible: ends.currentIndex === 2
                            from: 1
                            to: 99999
                            editable: true
                            value: Math.max(1, repeatBox.said.count || 10)
                            Accessible.name: editor.sioul.text("event-repeat-ends")
                            onValueModified: editor.repeatChanged({ ends: "count", count: count.value })
                        }
                    }
                }
            }
        }
        Head {
            visible: remindBox.visible
            text: editor.sioul.text("event-remind")
        }
        PlainComboBox {
            id: remindBox

            objectName: "eventCardRemind"
            visible: editor.reminds.length > 0
            Layout.fillWidth: true
            textRole: "label"
            model: editor.reminds.map(c => ({ value: c.value, label: editor.theme.plain(c.value === "" && editor.remindFree && (c.free || "") !== "" ? c.free : c.label) }))
            currentIndex: Math.max(0, editor.reminds.findIndex(c => c.value === editor.remind))
            Accessible.name: editor.sioul.text("event-remind")
            onActivated: index => editor.remindChosen(editor.reminds[index].value)
        }
        Label {
            visible: !editor.writable && editor.why !== ""
            objectName: "eventWhenWhy"
            Layout.columnSpan: 2
            Layout.fillWidth: true
            text: editor.why
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: 13
            color: editor.theme.muted
        }
        Link {
            visible: editor.formOffered && (editor.writable || editor.formOnly)
            objectName: "eventWhenForm"
            Layout.columnSpan: 2
            Layout.alignment: Qt.AlignRight
            theme: editor.theme
            text: editor.sioul.text("ui-more-details")
            onActivated: {
                editor.close()
                editor.formAsked()
            }
        }
    }

    // « Trouver un moment… »'s card: a time chosen goes into the hours, saved as they are.
    FindTime {
        id: finder

        sioul: editor.sioul
        theme: editor.theme
        onPicked: (start, end) => editor.timesChanged({ start: editor.clockOf(start), end: editor.clockOf(end), all_day: false })
    }
}
