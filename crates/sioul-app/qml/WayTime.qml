// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// How long a way takes you (docs/tasks.md, "Trips"): opened from the menu of
// a band « On the way », or of an errand of the plan. The minutes, kept for
// both directions, on every device (`sayWayTime`); once said, the rough time
// can be taken again. What went wrong is said under the minutes, the form
// left open.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Popup {
    id: form

    required property var sioul
    required property var theme
    // The way as the plan keeps it (`timeline::WayKept`): its pair, its minutes with no wind, what the
    // wind of that day changes in them (`wind`), how one goes.
    property var way: ({})
    // What is known of it (`wayKnown`): the minutes you said, and those of the journeys you planned.
    property var known: ({})
    property string problem: ""
    readonly property int typed: parseInt(minutes.text) || 0

    function ask(way) {
        form.way = way
        form.known = JSON.parse(form.sioul.wayKnown(JSON.stringify({ pair: way.pair, by: way.by || "" })) || "{}")
        form.problem = ""
        minutes.text = String(form.known.own || way.minutes || "")
        form.open()
        minutes.forceActiveFocus()
        minutes.selectAll()
    }

    function keep(value) {
        const said = form.sioul.sayWayTime(JSON.stringify({ pair: form.way.pair, by: form.way.by || "", minutes: value }))
        form.problem = said
        if (said === "")
            form.close()
    }

    modal: true
    focus: true
    anchors.centerIn: Overlay.overlay
    width: Math.min(420, (parent ? parent.width : 420) - 24)
    padding: form.theme.cardPadding

    background: PopupGround {
        theme: form.theme
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 8

        Label {
            Layout.fillWidth: true
            text: form.sioul.text("way-time-title")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.weight: Font.DemiBold
            color: form.theme.text
        }
        RowLayout {
            spacing: 6

            TextField {
                id: minutes

                objectName: "wayTimeMinutes"
                Layout.preferredWidth: 72
                inputMethodHints: Qt.ImhDigitsOnly
                validator: IntValidator {
                    bottom: 1
                    top: 1440
                }
                Accessible.name: form.sioul.text("way-time-title")
                onAccepted: form.keep(form.typed)
            }
            Label {
                text: form.sioul.text("way-time-minutes")
                textFormat: Text.PlainText
                color: form.theme.muted
            }
        }
        Label {
            Layout.fillWidth: true
            text: form.sioul.text("way-time-help")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: form.theme.muted
        }
        Label {
            // What the plan adds or takes off that day: never part of the time kept here.
            readonly property int wind: form.way.wind || 0

            objectName: "wayTimeWind"
            visible: wind !== 0
            Layout.fillWidth: true
            text: form.sioul.textWith("travel-wind-that-day", "wind", form.sioul.textWith(wind > 0 ? "travel-wind-head" : "travel-wind-back", "minutes", String(Math.abs(wind))))
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: form.theme.muted
        }
        Label {
            objectName: "wayTimePlanned"
            visible: (form.known.planned || 0) > 0
            Layout.fillWidth: true
            text: form.sioul.textWith("way-time-planned", "minutes", String(form.known.planned || 0))
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: form.theme.muted
        }
        Label {
            objectName: "wayTimeProblem"
            visible: form.problem !== ""
            Layout.fillWidth: true
            text: form.problem
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: form.theme.warm
        }
        Flow {
            Layout.fillWidth: true
            layoutDirection: Qt.RightToLeft
            spacing: 8

            Button {
                objectName: "wayTimeKeep"
                enabled: form.typed > 0
                text: form.sioul.text("ui-save")
                onClicked: form.keep(form.typed)
            }
            Button {
                flat: true
                text: form.sioul.text("ui-cancel")
                onClicked: form.close()
            }
            Button {
                objectName: "wayTimeBack"
                visible: (form.known.own || 0) > 0
                flat: true
                text: form.sioul.text("way-time-forget")
                onClicked: form.keep(null)
            }
        }
    }
}
