// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A detail's heading on a card (card-unity, 24 December 2026: the task's and the event's, written
// twice before): semi-bold, in the text's colour, `cardHeadGap` under what precedes it.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Label {
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme

    Layout.fillWidth: true
    Layout.topMargin: theme.cardHeadGap
    textFormat: Text.PlainText
    wrapMode: Text.Wrap
    font.weight: Font.DemiBold
    color: theme.text
}
