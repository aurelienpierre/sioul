// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A time for you moved for one day (its band's "Move today…"; docs/areas.md,
// "Time for you"): from, to, and Move. The usual time stays as it is, in
// Settings ▸ Hours; that day alone changes. What went wrong is said under the
// hours (`forYouDay`'s answer), the form left open.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Popup {
    id: form

    required property var sioul
    required property var theme
    // The band's key ("for-you:<id>") and its day ("2026-12-12").
    property string key: ""
    property string date: ""
    property string problem: ""

    function ask(key, date) {
        form.key = key
        form.date = date
        form.problem = ""
        from.text = ""
        to.text = ""
        form.open()
        from.forceActiveFocus()
    }

    function move() {
        form.problem = from.refusal() || to.refusal()
        if (form.problem !== "")
            return
        const said = form.sioul.forYouDay(JSON.stringify({ key: form.key, date: form.date, action: "move", from: from.clock, to: to.clock }))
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
            text: form.sioul.text("for-you-move-title")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.weight: Font.DemiBold
            color: form.theme.text
        }
        Flow {
            Layout.fillWidth: true
            spacing: 10

            RowLayout {
                spacing: 6

                Label {
                    text: form.sioul.text("for-you-from")
                    textFormat: Text.PlainText
                    color: form.theme.muted
                }
                ClockField {
                    id: from

                    objectName: "forYouMoveFrom"
                    theme: form.theme
                    sioul: form.sioul
                    exact: true
                    placeholderText: "20:00"
                    inputMethodHints: Qt.ImhTime
                    Accessible.name: form.sioul.text("for-you-from")
                }
            }
            RowLayout {
                spacing: 6

                Label {
                    text: form.sioul.text("for-you-to")
                    textFormat: Text.PlainText
                    color: form.theme.muted
                }
                ClockField {
                    id: to

                    objectName: "forYouMoveTo"
                    theme: form.theme
                    sioul: form.sioul
                    exact: true
                    end: true
                    placeholderText: "21:30"
                    inputMethodHints: Qt.ImhTime
                    Accessible.name: form.sioul.text("for-you-to")
                    onAccepted: form.move()
                }
            }
        }
        Label {
            objectName: "forYouMoveProblem"
            visible: form.problem !== ""
            Layout.fillWidth: true
            text: form.problem
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: form.theme.warm
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Item {
                Layout.fillWidth: true
            }
            Button {
                flat: true
                text: form.sioul.text("ui-cancel")
                onClicked: form.close()
            }
            Button {
                objectName: "forYouMoveDo"
                // Half typed, it says so rather than wait in silence.
                enabled: /[0-9]/.test(from.text) && /[0-9]/.test(to.text)
                text: form.sioul.text("need-move")
                onClicked: form.move()
            }
        }
    }
}
