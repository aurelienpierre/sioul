// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A journey made from an event's card (journeys design A3, step J2): « + » ▸
// « Trajet » opens this in place, under the card's « + » (a sheet's width on a
// phone): « Y aller » or « En revenir »; lengths to press, which set « Départ »
// and « Arrivée » from the event's start (or its end); the two hours to type
// for a bus or a train; « Aller et retour », half-ticked (on for walk, bike and
// car) until the person ticks or unticks it, for any way. The journey is made as soon as its way is chosen (no « Enregistrer »),
// as an event of its own tied to this one, said with Undo (`save_journey`).
// No letter key: Tab and the arrows walk it.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Popup {
    id: editor

    // It keeps the key of its thing from its opening: it stays as the card under it goes on (TypingEnds.qml).
    readonly property bool keepsItsThing: true

    required property var sioul
    required property var theme
    // The event's file key, its start and end (Unix seconds), shown in the person's zone.
    property string key: ""
    property int start: 0
    property int end: 0
    property string side: "before"
    property int minutes: 20
    // « Aller et retour » as the person set it; null: as the way says (on for walk, bike, car).
    property var both: null
    property string problem: ""

    readonly property var ways: ["walk", "bike", "car", "bus", "train", "other"]
    readonly property var lengths: [10, 15, 20, 30, 45, 60]

    signal made

    // The editor opened under `pill` for the event `key`, from `start` to `end`.
    function ask(pill, key, start, end) {
        editor.key = key
        editor.start = start
        editor.end = end
        editor.side = "before"
        editor.both = null
        bothBox.checkState = Qt.PartiallyChecked
        editor.problem = ""
        editor.setLength(20)
        editor.parent = pill
        editor.y = pill.height
        editor.open()
    }

    function two(n) {
        return (n < 10 ? "0" : "") + n
    }

    // An instant (Unix seconds) as the person's wall time, "2026-12-24T13:10".
    function wall(seconds) {
        const shown = seconds * 1000
        const at = new Date(shown + (typeof editor.sioul.zoneOffset === "function" ? editor.sioul.zoneOffset(seconds) + new Date(shown).getTimezoneOffset() * 60000 : 0))
        return at.getFullYear() + "-" + editor.two(at.getMonth() + 1) + "-" + editor.two(at.getDate()) + "T" + editor.two(at.getHours()) + ":" + editor.two(at.getMinutes())
    }

    // A length pressed: « Départ » and « Arrivée » from the event's start (before) or end (after).
    function setLength(minutes) {
        editor.minutes = minutes
        const from = editor.side === "before" ? editor.start - minutes * 60 : editor.end
        leave.text = editor.wall(from).slice(11)
        arrive.text = editor.wall(from + minutes * 60).slice(11)
    }

    // The day after `day` ("2026-12-24" → "2026-12-25").
    function nextDay(day) {
        const at = new Date(Number(day.slice(0, 4)), Number(day.slice(5, 7)) - 1, Number(day.slice(8, 10)) + 1)
        return at.getFullYear() + "-" + editor.two(at.getMonth() + 1) + "-" + editor.two(at.getDate())
    }

    // The way chosen: the journey made at once, with what the editor shows. Its departure's day
    // is the day of the length's departure (the evening before for an appointment at 00:10);
    // an arrival earlier than the departure is the next day (review 21, R21-12).
    function choose(way) {
        const from = editor.side === "before" ? editor.start - editor.minutes * 60 : editor.end
        const day = editor.wall(from).slice(0, 10)
        const leaves = leave.text.trim()
        const arrives = arrive.text.trim()
        const arrival = arrives < leaves ? editor.nextDay(day) : day
        const wanted = ["walk", "bike", "car"].indexOf(way) >= 0
        const both = editor.both === null ? wanted : editor.both === true
        // The return as long as the way there, from the event's end (or, after, before its start).
        const length = editor.minutes * 60
        const back = editor.side === "before" ? [editor.end, editor.end + length] : [editor.start - length, editor.start]
        const asked = { side: editor.side, way: way, start: day + "T" + leaves, end: arrival + "T" + arrives, both: both, return_start: editor.wall(back[0]), return_end: editor.wall(back[1]) }
        const said = editor.sioul.saveJourney(editor.key, JSON.stringify(asked))
        if (said !== "") {
            editor.problem = said
            return
        }
        editor.made()
        editor.close()
    }

    objectName: "journeyEditor"
    padding: 10
    background: PopupGround {
        theme: editor.theme
    }

    ColumnLayout {
        width: parent.width
        spacing: 8

        RowLayout {
            spacing: 12

            RadioButton {
                objectName: "journeyGo"
                checked: editor.side === "before"
                text: editor.sioul.text("journey-go")
                onClicked: {
                    editor.side = "before"
                    editor.setLength(editor.minutes)
                }
            }
            RadioButton {
                objectName: "journeyBack"
                checked: editor.side === "after"
                text: editor.sioul.text("journey-back")
                onClicked: {
                    editor.side = "after"
                    editor.setLength(editor.minutes)
                }
            }
        }
        Flow {
            Layout.fillWidth: true
            spacing: 6

            Repeater {
                model: editor.lengths

                delegate: Button {
                    required property int modelData

                    objectName: "journeyLength" + modelData
                    checkable: true
                    checked: editor.minutes === modelData
                    text: editor.theme.plain(modelData < 60 ? editor.sioul.textWith("task-minutes-short", "minutes", String(modelData)) : editor.sioul.text("journey-length-hour"))
                    onClicked: editor.setLength(modelData)
                }
            }
        }
        GridLayout {
            columns: 2
            columnSpacing: 8

            Label {
                text: editor.sioul.text("journey-leave")
                color: editor.theme.muted
            }
            TextField {
                id: leave

                objectName: "journeyLeave"
                inputMask: "99:99"
                // The number keys, as ClockField: a phone's keyboard of letters loses digits in a mask.
                inputMethodHints: Qt.ImhPreferNumbers
                Accessible.name: editor.sioul.text("journey-leave")
            }
            Label {
                text: editor.sioul.text("journey-arrive")
                color: editor.theme.muted
            }
            TextField {
                id: arrive

                objectName: "journeyArrive"
                inputMask: "99:99"
                // The number keys, as ClockField: a phone's keyboard of letters loses digits in a mask.
                inputMethodHints: Qt.ImhPreferNumbers
                Accessible.name: editor.sioul.text("journey-arrive")
            }
        }
        // Half-ticked until the person says: then the way decides (on for walk, bike and car);
        // ticked, the return is made for any way, a bus or a train too (review 21, R21-12).
        CheckBox {
            id: bothBox

            objectName: "journeyBoth"
            checkState: Qt.PartiallyChecked
            nextCheckState: function () {
                return editor.both === true ? Qt.Unchecked : Qt.Checked
            }
            text: editor.sioul.text("journey-both")
            onClicked: editor.both = bothBox.checkState === Qt.Checked
        }
        // The ways: choosing one makes the journey.
        Flow {
            Layout.fillWidth: true
            spacing: 6

            Repeater {
                model: editor.ways

                delegate: Button {
                    required property string modelData

                    objectName: "journeyWay:" + modelData
                    text: editor.sioul.text("journey-way-" + modelData)
                    onClicked: editor.choose(modelData)
                }
            }
        }
        Label {
            visible: editor.problem !== ""
            Layout.fillWidth: true
            text: editor.problem
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: editor.theme.warm
        }
    }
}
