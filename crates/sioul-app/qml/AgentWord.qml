// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A word of Settings ▸ AI agents (AgentsTab.qml): one permission, in a
// rounded frame, pressed to change it. Its tint repeats what its heading
// says, never says it alone: read and changed, read only, kept; none for a
// word that holds its own answer (« Codes hidden »). Its words wrap rather
// than pass the page's edge. Drawn 30 points high, its touch area past its
// frame; the keyboard reaches each, with a ring.

import QtQuick
import QtQuick.Controls.Basic

AbstractButton {
    id: word

    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // "write", "read", "off", or "" for a word with no tint.
    property string reach: ""
    // What a screen reader hears after the word: the choice it has now.
    property string said: ""

    readonly property int air: word.theme.touch ? 3 : 1

    topInset: word.air
    bottomInset: word.air
    topPadding: word.air + 6
    bottomPadding: word.air + 6
    leftPadding: 13
    rightPadding: 13
    hoverEnabled: true
    focusPolicy: Qt.StrongFocus
    Accessible.role: Accessible.Button
    Accessible.name: word.said === "" ? word.text : word.text + ", " + word.said
    Keys.onReturnPressed: word.clicked()
    Keys.onEnterPressed: word.clicked()

    background: Rectangle {
        radius: Math.min(height / 2, 16)
        color: word.down ? word.theme.pressed : word.hovered ? word.theme.hover : word.reach === "write" ? word.theme.tints[1] : word.reach === "read" ? word.theme.tints[0] : word.reach === "off" ? word.theme.background : word.theme.surface
        border.width: word.visualFocus ? 2 : 1
        border.color: word.visualFocus ? word.theme.focus : word.reach === "write" ? Qt.alpha(word.theme.accents[1], 0.6) : word.reach === "read" ? Qt.alpha(word.theme.accents[0], 0.6) : word.theme.pressed
    }
    contentItem: Text {
        text: word.text
        textFormat: Text.PlainText
        font: word.font
        wrapMode: Text.Wrap
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        color: word.reach === "off" && !word.hovered && !word.down ? word.theme.muted : word.theme.text
    }
}
