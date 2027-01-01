// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Après… » (tasks-availability §6.4, T7): the moment a task put back waits
// for, chosen in one press: what is still to come today in time order (each
// event, meal and nap with its end, `laterChoices`, read from what the plan
// holds in memory), then « À partir de » with an hour. A pop-up on a
// computer, a sheet on a phone (LinePopup.qml). `notNowUntil` writes it off
// the window's thread, said with « Annuler ».
//
// Keys, none a letter (BÉPO): Tab goes from one choice to the next, Enter
// in the hour's field keeps it, Escape leaves.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

LinePopup {
    id: chooser

    required property var sioul
    // The task the moment is for.
    property string uid: ""
    // What is still to come today: [{after, after_start, from, title}].
    property var choices: []

    objectName: "afterChooser"
    wanted: 340

    function ask(uid) {
        chooser.uid = uid
        const read = chooser.sioul.laterChoices()
        chooser.choices = read ? JSON.parse(read) : []
        hourField.text = ""
        chooser.open()
    }

    function choose(choice) {
        if (chooser.uid === "")
            return
        chooser.sioul.notNowUntil(chooser.uid, JSON.stringify(choice))
        chooser.close()
    }

    // « 16:00 », « 16h », « 9h30 » today, never one half typed (« 20:4 »): the instant, or 0 when it does not read.
    function hourToday(text) {
        const m = /^\s*(\d{1,2})\s*(?:[hH]|[:hH]\s*(\d{2}))\s*$/.exec(text)
        if (!m)
            return 0
        const h = Number(m[1])
        const min = Number(m[2] || 0)
        if (h > 23 || min > 59)
            return 0
        const at = new Date()
        at.setHours(h, min, 0, 0)
        return Math.floor(at.getTime() / 1000)
    }

    Repeater {
        model: chooser.choices

        delegate: ItemDelegate {
            id: choiceRow

            required property var modelData
            required property int index

            objectName: "afterChoice:" + choiceRow.index
            Layout.fillWidth: true
            // An event's title is outside words: drawn as plain text, never guessed rich.
            text: chooser.theme.plain(chooser.sioul.textWith("task-back-after-row", "title", choiceRow.modelData.title) + " · " + Qt.formatTime(new Date(choiceRow.modelData.from * 1000), "HH:mm"))
            onClicked: chooser.choose(choiceRow.modelData)
        }
    }
    RowLayout {
        spacing: 8

        Label {
            text: chooser.sioul.text("later-from-hour")
            textFormat: Text.PlainText
        }
        TextField {
            id: hourField

            objectName: "afterHour"
            Layout.preferredWidth: 90
            placeholderText: "16:00"
            inputMethodHints: Qt.ImhPreferNumbers
            onAccepted: {
                const from = chooser.hourToday(hourField.text)
                if (from > Date.now() / 1000)
                    chooser.choose({ after: "", after_start: 0, from: from, title: "" })
            }
            Keys.onEscapePressed: chooser.close()
        }
    }
}
