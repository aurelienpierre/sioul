// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Where the person is, on Now (docs/tasks.md, "Where a task can be done"): the place in words,
// how it is known and since when; « I am here… » says another of their places, or none of them;
// what they said is taken back beside it. Shown only once one of their places counts for
// something (`taskview::here_view`).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Flow {
    id: line

    required property var sioul
    required property var theme
    // taskview::HereView: {line, place, how, choices: [{id, name}]}; null for nothing to say.
    property var place: null

    objectName: "nowPlace"
    visible: line.place !== null
    spacing: 6

    Label {
        objectName: "nowPlaceSaid"
        width: Math.min(implicitWidth, line.width)
        height: Math.max(implicitHeight, hereButton.height)
        verticalAlignment: Text.AlignVCenter
        text: line.place !== null ? line.place.line : ""
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: line.theme.muted
    }
    Button {
        id: hereButton

        objectName: "nowPlaceSay"
        flat: true
        icon.name: "mark-location"
        icon.color: line.theme.text
        text: line.sioul.text("where-here")
        Accessible.description: line.sioul.text("where-here-help")
        onClicked: placeMenu.now().popup(hereButton, 0, hereButton.height)
        ToolTip.visible: hereButton.hovered
        ToolTip.text: line.sioul.text("where-here-help")
        ToolTip.delay: 300
    }
    Button {
        objectName: "nowPlaceUnsay"
        visible: line.place !== null && line.place.how === "said"
        flat: true
        text: line.sioul.text("where-unsay")
        onClicked: line.sioul.sayPlace("")
    }

    Later {
        id: placeMenu

        sourceComponent: Component {
            SioulMenu {
                Repeater {
                    model: line.place !== null ? line.place.choices : []

                    delegate: MenuItem {
                        required property var modelData

                        objectName: "nowPlaceChoice:" + modelData.id
                        text: line.theme.plain(modelData.name)
                        checkable: true
                        checked: line.place !== null && line.place.how === "said" && line.place.place === modelData.id
                        onTriggered: line.sioul.sayPlace(modelData.id)
                    }
                }
            }
        }
    }
}
