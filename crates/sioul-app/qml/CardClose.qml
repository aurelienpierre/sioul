// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The ✕ of an object's card (docs/qt-quick.md, rule 16): at the top right of
// every card that shows one thing (a message, a note, a task, an appointment,
// a contact, a supply, a bookmark…), where cards close by convention. The
// foot of a card keeps the thing's own actions only, and is gone when it has
// none: its body takes the room a row of Close took (a phone's message lost a
// whole row to it). Its name, "Close", is said on hover and to screen
// readers; Escape and a phone's Back still close the card, each by its page.
//
//     CardClose {
//         sioul: card.sioul
//         theme: card.theme
//         onClicked: card.close()
//     }

import QtQuick
import QtQuick.Controls.Basic

ToolButton {
    id: close

    // Sioul's backend (backend.rs): its words in your language.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme

    objectName: "cardClose"
    // The words stay for screen readers and the tests; the sign alone shows.
    text: close.sioul.text("ui-close")
    display: AbstractButton.IconOnly
    icon.name: "window-close"
    icon.color: close.theme.text
    // A finger's room on a touch screen, as the window's bar gives its buttons.
    implicitWidth: Math.max(close.theme.touch ? 44 : 0, close.implicitContentWidth + close.leftPadding + close.rightPadding)
    implicitHeight: Math.max(close.theme.touch ? 44 : 0, close.implicitContentHeight + close.topPadding + close.bottomPadding)
    Accessible.name: close.text
    ToolTip.visible: close.hovered
    ToolTip.text: close.theme.plain(close.text)
    ToolTip.delay: 400
}
