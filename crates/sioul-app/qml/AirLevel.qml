// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The air's level beside an hour of the weather (WeatherApplet.qml): a ring
// with one dot for good air up to six for extremely poor, as a die counts,
// more specks the more there is in the air. A status, not a control: its band
// in words ("Moderate air") is its tip and what screen readers say
// (docs/weather.md).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic

Item {
    id: level

    required property var theme
    // The band's id: "good", "fair", "moderate", "poor", "very-poor", "extremely-poor"; "" for none.
    property string band: ""
    // The band in words, its tip and name: "Moderate air".
    property string name: ""

    readonly property int dots: ["good", "fair", "moderate", "poor", "very-poor", "extremely-poor"].indexOf(level.band) + 1
    // From moderate on, in the text's colour; below, muted.
    readonly property color colour: level.dots >= 3 ? level.theme.text : level.theme.muted
    // Where each count's dots lie on a three-by-three grid, as a die's faces.
    readonly property var faces: [[], [[1, 1]], [[0, 0], [2, 2]], [[0, 0], [1, 1], [2, 2]], [[0, 0], [2, 0], [0, 2], [2, 2]], [[0, 0], [2, 0], [1, 1], [0, 2], [2, 2]], [[0, 0], [0, 1], [0, 2], [2, 0], [2, 1], [2, 2]]]

    visible: level.dots > 0
    implicitWidth: 16
    implicitHeight: 16

    Accessible.role: Accessible.Graphic
    Accessible.name: level.name
    ToolTip.visible: hover.hovered && level.name !== ""
    ToolTip.text: level.theme.plain(level.name)
    ToolTip.delay: 300

    HoverHandler {
        id: hover
    }

    Rectangle {
        anchors.fill: parent
        radius: width / 2
        color: "transparent"
        border.width: 1
        border.color: level.colour
    }
    Repeater {
        model: level.faces[Math.max(0, level.dots)]

        delegate: Rectangle {
            id: dot

            required property var modelData

            width: 2.6
            height: 2.6
            radius: 1.3
            color: level.colour
            x: level.width / 2 - 4 + 4 * dot.modelData[0] - dot.width / 2
            y: level.height / 2 - 4 + 4 * dot.modelData[1] - dot.height / 2
        }
    }
}
