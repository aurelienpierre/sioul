// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A button whose words wrap, as WrapCheckBox.qml's do: as wide as its words
// while its place allows, and no wider, the rest on another line, so that a
// wider font (OpenDyslexic) or a larger text on a phone never cuts them short.
// For words alone, no icon nor caret. Give it a width where it sits
// (`Math.min(implicitWidth, parent.width)` in a Flow).

import QtQuick
import QtQuick.Controls.Basic

Button {
    id: button

    // Kept inside the frame drawn: on a touch screen, room is left around it for the finger.
    topPadding: button.topInset + 4
    bottomPadding: button.bottomInset + 4

    contentItem: Text {
        text: button.text
        textFormat: Text.PlainText
        font: button.font
        // The words' colour, as the style gives it (style/StyleButton.qml, `ink`).
        color: button.icon.color
        wrapMode: Text.Wrap
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
    }
}
