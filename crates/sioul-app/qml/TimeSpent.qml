// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Temps passé » (tasks-availability §4.5, §6.5): opened from the minutes
// « Fait » says on the status line (« environ 20 min »). « − 5 », the minutes,
// « + 5 »; the line « Ce qui a été fait » (16z's line, the same field);
// « Garder ». A pop-up on a computer, a sheet on a phone (LinePopup.qml).
// Nothing is written until « Garder »: then `correctDone`, off the window's
// thread, writes one stretch noted by hand, or the timer's corrected. Minutes
// measured and left as they were are not sent (0): what was done alone is.
// A task done once: the time of that day alone. A routine's: of its turn.
//
// Keys, none a letter (BÉPO): Enter keeps, Escape leaves, Tab goes from one
// control to the next.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

LinePopup {
    id: spent

    required property var sioul
    // The task, and the minutes « Fait » said of it.
    property string uid: ""
    property int minutes: 0
    // The minutes as they stand in the pop-up.
    property int shown: 0
    // Measured or noted, not about its estimate; and of a routine's turn, not of that day.
    property bool measured: false
    property bool turn: false

    objectName: "timeSpent"
    wanted: 320

    // Opened for `uid` with the minutes said; the line empty.
    function ask(uid, minutes, measured, turn) {
        spent.uid = uid
        spent.minutes = minutes
        spent.measured = measured === true && minutes > 0
        spent.turn = turn === true
        spent.shown = spent.measured ? minutes : Math.max(5, minutes)
        didField.text = ""
        spent.open()
        // Not with a finger: a phone's keyboard would rise over the minutes.
        if (!spent.theme.touch)
            didField.forceActiveFocus()
    }

    function keep() {
        if (spent.uid === "")
            return
        spent.sioul.correctDone(spent.uid, spent.measured && spent.shown === spent.minutes ? 0 : spent.shown, didField.text.trim())
        spent.close()
    }

    Label {
        text: spent.sioul.text(spent.turn ? "done-time-title" : "done-day-title")
        textFormat: Text.PlainText
        font.bold: true
    }
    RowLayout {
        spacing: 8

        Button {
            objectName: "timeSpentLess"
            text: "− 5"
            Accessible.name: "− 5"
            enabled: spent.shown > 5
            onClicked: spent.shown = Math.max(5, spent.shown - 5)
        }
        Label {
            objectName: "timeSpentMinutes"
            Layout.minimumWidth: 64
            horizontalAlignment: Text.AlignHCenter
            text: spent.sioul.textWith("done-minutes-measured", "minutes", String(spent.shown))
            textFormat: Text.PlainText
        }
        Button {
            objectName: "timeSpentMore"
            text: "+ 5"
            Accessible.name: "+ 5"
            enabled: spent.shown < 1440
            onClicked: spent.shown = Math.min(1440, spent.shown + 5)
        }
    }
    TextField {
        id: didField

        objectName: "timeSpentDid"
        Layout.fillWidth: true
        placeholderText: spent.sioul.text("thing-time-did")
        onAccepted: spent.keep()
        Keys.onEscapePressed: spent.close()
    }
    Button {
        objectName: "timeSpentKeep"
        Layout.alignment: Qt.AlignRight
        text: spent.sioul.text("focus-keep")
        highlighted: true
        onClicked: spent.keep()
    }
}
