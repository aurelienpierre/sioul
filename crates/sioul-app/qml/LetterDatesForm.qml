// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A letter's dates, put right (the unified agenda, part 4; decision 19):
// its date asked and its appointment's day and time, read from its scan,
// while it has neither its task nor its event. Saved through
// `letterDates(id, edit)`: the letters' file under its lock, only the dates
// changed here (`was`: those it opened with), its other fields as they are then. A date read stays as read until you change it here.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: form

    // It keeps the key of its thing from its opening: it stays as the card under it goes on (TypingEnds.qml).
    readonly property bool keepsItsThing: true

    required property var sioul
    required property var theme
    property string letterId: ""
    property string problem: ""
    // The dates it opened with.
    property var was: ({})

    signal saved

    // `item`: {deadline, appointment, time}, each "" for none.
    function edit(id, item) {
        form.letterId = id
        form.problem = ""
        form.was = { deadline: item.deadline || "", appointment: item.appointment || "", time: item.time || "" }
        deadlineField.date = item.deadline || ""
        appointmentField.date = item.appointment || ""
        timeField.text = item.time || ""
        form.open()
        deadlineField.enter()
    }

    function save() {
        const problem = form.sioul.letterDates(form.letterId, JSON.stringify({ deadline: deadlineField.date, appointment: appointmentField.date, time: /[0-9]/.test(timeField.text) ? timeField.said() : "", was: form.was }))
        if (problem !== "") {
            form.problem = problem
            return
        }
        form.close()
        form.saved()
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(440, (parent ? form.roomWidth : 440) - 2 * form.theme.gap)
    title: form.sioul.text("dated-letter-dates")

    header: DialogHead {
        sioul: form.sioul
        theme: form.theme
        title: form.title
        closes: false
    }

    contentItem: ScrollView {
        id: formScroll

        contentWidth: availableWidth
        clip: true

        GridLayout {
            width: formScroll.availableWidth
            columns: 2
            columnSpacing: 12
            rowSpacing: 8

            Label {
                text: form.sioul.text("dated-letter-deadline")
                textFormat: Text.PlainText
                color: form.theme.text
            }
            DateField {
                id: deadlineField

                objectName: "letterDeadline"
                theme: form.theme
                sioul: form.sioul
                locale: Qt.locale(form.sioul.text("qt-locale"))
                pickLabel: form.sioul.text("event-pick-day")
            }
            Label {
                text: form.sioul.text("dated-letter-appointment")
                textFormat: Text.PlainText
                color: form.theme.text
            }
            DateField {
                id: appointmentField

                objectName: "letterAppointment"
                theme: form.theme
                sioul: form.sioul
                locale: Qt.locale(form.sioul.text("qt-locale"))
                pickLabel: form.sioul.text("event-pick-day")
                hourField: timeField
            }
            Label {
                text: form.sioul.text("dated-letter-time")
                textFormat: Text.PlainText
                color: form.theme.text
            }
            ClockField {
                id: timeField

                objectName: "letterTime"
                theme: form.theme
                sioul: form.sioul
                exact: true
                Accessible.name: form.sioul.text("dated-letter-time")
            }
            Label {
                visible: form.problem !== ""
                Layout.columnSpan: 2
                Layout.fillWidth: true
                text: form.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: form.theme.text
            }
        }
    }
    // Saved by its own button: a date that does not read keeps the form open, said.
    footer: DialogFoot {
        sioul: form.sioul
        theme: form.theme
        mainName: "letterDatesSave"
        mainText: form.sioul.text("ui-save")
        onAccepted: form.save()
        onRejected: form.close()
    }
}
