// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A journey made from an event's card (journeys design A3, step J2): « + » ▸
// « Trajet » opens this in place, under the card's « + » (a sheet's width on a
// phone): « Y aller » or « En revenir »; lengths to press, which set « Départ »
// and « Arrivée » from the event's start (or its end); the two hours to type
// for a bus or a train; « Aller et retour », on for walk, bike and car unless
// changed. The journey is made as soon as its way is chosen (no « Enregistrer »),
// as an event of its own tied to this one, said with Undo (`save_journey`).
// No letter key: Tab and the arrows walk it.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Popup {
    id: editor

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

    // The way chosen: the journey made at once, with what the editor shows.
    function choose(way) {
        const day = editor.wall(editor.side === "before" ? editor.start : editor.end).slice(0, 10)
        const wanted = ["walk", "bike", "car"].indexOf(way) >= 0
        const both = editor.both === null ? wanted : editor.both === true
        // The return as long as the way there, from the event's end (or, after, before its start).
        const length = editor.minutes * 60
        const back = editor.side === "before" ? [editor.end, editor.end + length] : [editor.start - length, editor.start]
        const asked = { side: editor.side, way: way, start: day + "T" + leave.text.trim(), end: day + "T" + arrive.text.trim(), both: both, return_start: editor.wall(back[0]), return_end: editor.wall(back[1]) }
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
    background: Rectangle {
        color: editor.theme.surface
        radius: editor.theme.radius
        border.color: editor.theme.edge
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
                    text: modelData < 60 ? editor.sioul.textWith("task-minutes-short", "minutes", String(modelData)) : editor.sioul.textWith("task-dry-after-hours", "hours", "1")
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
                Accessible.name: editor.sioul.text("journey-arrive")
            }
        }
        CheckBox {
            objectName: "journeyBoth"
            checked: editor.both === null ? true : editor.both
            text: editor.sioul.text("journey-both")
            onClicked: editor.both = checked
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
