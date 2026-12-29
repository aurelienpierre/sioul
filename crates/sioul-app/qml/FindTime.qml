// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Trouver un moment… » (shared availability, design §5 and its amendment):
// three headed parts, « Avec » (the people, as checkboxes; you always in),
// the event's own length, « Moments » (three times at most, each its day,
// its hours and whom it rests on, in its last words). None suits everyone:
// the times with the fewest people busy, naming who cannot come; none at
// all: one sentence and « Élargir ». Choosing a time puts it in the form;
// nothing is saved nor sent. Read off the window's thread (`ask("find-time")`,
// `together::find_view`).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Dialog {
    id: finder

    required property var sioul
    required property var theme

    // The other people with an agenda here, {id, name, colour, on}.
    property var people: []
    // The people asked now, by id.
    property var asking: []
    // The event's length, minutes, and its own UID (never counted against itself).
    property int minutes: 60
    property string ignore: ""
    // The window searched, Unix seconds; 0: from now on, fourteen days.
    property real from: 0
    property real to: 0
    // What the search answered: {people, kept, times: [{start, end, sure, in_work_hours, said}], none, wider}; null while read.
    property var found: null

    // A time chosen: its start and end, Unix seconds.
    signal picked(real start, real end)

    // A work thing (its domain work alone): searched inside work hours first.
    property bool work: false

    function begin(people, minutes, ignore, work) {
        finder.work = work === true
        finder.people = people || []
        finder.asking = finder.people.filter(p => p.on).map(p => p.id)
        finder.minutes = Math.max(5, minutes || 60)
        finder.ignore = ignore || ""
        finder.from = 0
        finder.to = 0
        finder.search()
        finder.open()
    }

    function key() {
        return JSON.stringify({ with: finder.asking, minutes: finder.minutes, from: finder.from, to: finder.to, ignore: finder.ignore, work: finder.work })
    }

    function search() {
        finder.found = null
        const kept = finder.sioul.ask("find-time", finder.key())
        if (kept !== "")
            finder.found = JSON.parse(kept)
    }

    function toggle(id, on) {
        finder.asking = on ? finder.asking.concat([id]) : finder.asking.filter(w => w !== id)
        finder.search()
    }

    // In Sioul's own time zone, as the backend says it (`when`; review 29 R29-16); the system's
    // clock only for an answer that has none.
    function line(time) {
        if (time.when)
            return time.when + "  ·  " + time.said
        const start = new Date(time.start * 1000)
        const end = new Date(time.end * 1000)
        return Qt.formatDate(start, "ddd d") + "  " + Qt.formatTime(start, "HH:mm") + "–" + Qt.formatTime(end, "HH:mm") + "  ·  " + time.said
    }

    objectName: "findTime"
    modal: true
    anchors.centerIn: Overlay.overlay
    width: Math.min(440, (Overlay.overlay ? Overlay.overlay.width : 440) - 24)
    title: finder.sioul.text("together-find")

    header: DialogHead {
        sioul: finder.sioul
        theme: finder.theme
        title: finder.title
        closes: false
    }

    Connections {
        target: finder.sioul

        function onAnswered(key, answer) {
            if (key === "find-time " + finder.key())
                finder.found = JSON.parse(answer)
        }
    }

    contentItem: ScrollView {
        id: finderScroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: finderScroll.availableWidth
            spacing: 6

            Label {
                visible: finder.people.length > 0
                text: finder.sioul.text("together-with")
                font.weight: Font.DemiBold
                color: finder.theme.text
            }
            Repeater {
                model: finder.people

                delegate: CheckBox {
                    id: person

                    required property var modelData

                    objectName: "findWith:" + person.modelData.id
                    Layout.fillWidth: true
                    text: finder.theme.plain(person.modelData.name)
                    checked: finder.asking.indexOf(person.modelData.id) >= 0
                    onToggled: finder.toggle(person.modelData.id, person.checked)
                }
            }
            Label {
                text: finder.sioul.text("together-times")
                font.weight: Font.DemiBold
                color: finder.theme.text
            }
            Repeater {
                model: finder.found ? finder.found.times : []

                delegate: Button {
                    id: time

                    required property var modelData
                    required property int index

                    objectName: "findTime:" + time.index
                    Layout.fillWidth: true
                    text: finder.theme.plain(finder.line(time.modelData))
                    onClicked: {
                        finder.picked(time.modelData.start, time.modelData.end)
                        finder.close()
                    }
                }
            }
            Label {
                objectName: "findTimeNone"
                visible: finder.found !== null && finder.found.none !== ""
                Layout.fillWidth: true
                text: finder.found ? finder.found.none : ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: finder.theme.text
            }
            Button {
                objectName: "findTimeWider"
                // Whenever no time suits everyone, the fewest-busy times shown or none (review 29 R29-9).
                visible: finder.found !== null && !!finder.found.wider
                text: finder.sioul.text("together-wider")
                onClicked: {
                    finder.from = finder.found.wider.from
                    finder.to = finder.found.wider.to
                    finder.search()
                }
            }
        }
    }

    footer: DialogFoot {
        sioul: finder.sioul
        theme: finder.theme
        cancelText: finder.sioul.text("ui-close")
        onRejected: finder.reject()
    }
}
