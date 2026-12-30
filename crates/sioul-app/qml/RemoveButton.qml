// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The one button that takes something off where it is shown: a line of a list, a file
// attached, a tag, a tie. Its sign is kept apart from the ✕ that closes (CardClose.qml).
// `what` says what goes, on hover and to screen readers: the sign alone does not.
//
//     RemoveButton {
//         what: card.sioul.text("ui-remove")
//         onClicked: card.takeOff(row.index)
//     }

import QtQuick
import QtQuick.Controls.Basic

ToolButton {
    id: remove

    required property string what

    text: "×"
    Accessible.name: remove.what
    ToolTip.visible: remove.hovered && remove.what !== ""
    // Words drawn as plain text (Theme.qml's `plain`).
    ToolTip.text: remove.what.replace(/</g, "<\u2060")
    ToolTip.delay: 400
}
