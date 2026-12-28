// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Cuisiner… » from a meal's menu (docs/tasks.md, « A cooking and its
// meal »): one line typed, made a task tied « Avant » that meal on its day,
// laid in its time to get ready. One field asked; the rest is the task's
// own, on its card. It writes nothing itself: `sioul.cookFor` makes the
// task off the window's thread and says it on the status line.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafePopup {
    id: popup

    required property var sioul
    required property var theme
    // The meal: its day ("2026-12-28"), its key ("meal:2") and its name.
    property string date: ""
    property string key: ""
    property string name: ""

    // Asked for the meal `key` of `date`, called `name`.
    function ask(date, key, name) {
        popup.date = date
        popup.key = key
        popup.name = name
        what.text = ""
        popup.open()
        what.forceActiveFocus()
    }

    function make() {
        const line = what.text.trim()
        if (line === "")
            return
        popup.close()
        popup.sioul.cookFor(popup.date, popup.key, popup.name, line)
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    focus: true
    width: Math.min(popup.roomWidth - 2 * popup.safeGap, 360)
    padding: 14

    background: Rectangle {
        radius: popup.theme.radius
        color: popup.theme.background
        border.color: popup.theme.line
    }

    contentItem: ColumnLayout {
        spacing: 10

        Label {
            Layout.fillWidth: true
            text: popup.name !== "" ? popup.sioul.text("meal-cook") + " · " + popup.name : popup.sioul.text("meal-cook")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.weight: Font.DemiBold
            color: popup.theme.text
        }
        TextField {
            id: what

            objectName: "cookWhat"
            Layout.fillWidth: true
            placeholderText: popup.sioul.text("meal-cook-what")
            Accessible.name: popup.sioul.text("meal-cook-what")
            onAccepted: popup.make()
        }
        RowLayout {
            Layout.fillWidth: true

            Item {
                Layout.fillWidth: true
            }
            Button {
                flat: true
                text: popup.sioul.text("ui-cancel")
                onClicked: popup.close()
            }
            Button {
                objectName: "cookMake"
                enabled: what.text.trim() !== ""
                text: popup.sioul.text("ui-add")
                onClicked: popup.make()
            }
        }
    }
}
