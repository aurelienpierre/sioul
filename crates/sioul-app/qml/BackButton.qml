// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Back from what a page opened in its place to what it showed before: the bundled arrow and
// its words (« Back », the place it goes to, or what going back does), as wide as they are.
// Where the width is short (`compact`) the arrow stands alone, its words said on hover and to
// screen readers. A card's own way back is in its bar (CardBar.qml).
//
//     BackButton {
//         sioul: tab.sioul
//         theme: tab.theme
//         onClicked: tab.back()
//     }

import QtQuick
import QtQuick.Controls.Basic

Button {
    id: back

    required property var sioul
    required property var theme
    property bool compact: false
    property string words: back.sioul.text("ui-back")

    flat: true
    implicitWidth: implicitContentWidth + leftPadding + rightPadding
    text: back.compact ? "" : back.theme.plain(back.words)
    icon.name: "go-previous"
    icon.color: back.theme.text
    Accessible.name: back.words
    ToolTip.visible: back.compact && back.hovered
    ToolTip.text: back.theme.plain(back.words)
    ToolTip.delay: 400
}
