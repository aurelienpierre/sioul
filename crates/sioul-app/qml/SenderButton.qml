// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Contact card »: whoever sent what is open, one press away, the same button on a text's
// conversation, a text's card and a paper letter (an e-mail's is the same act in its row of
// actions, Reader.qml; a phone's message in its row's menu, PhoneMessagesSection.qml). It opens
// their card when a contact has their number, their mail address or their name; else
// `window.openSender` asks where to put them (SenderCard.qml).

import QtQuick
import QtQuick.Controls.Basic

Button {
    id: button

    required property var sioul
    required property var theme
    required property var window
    // Who sent it, as `sendercard::call` reads them: {text} a text's address, {letter} a
    // letter's id, {phone} or {email}, with {name}, {tie} and {follow} (SenderCard.qml).
    property var who: null

    objectName: "senderContact"
    visible: button.who !== null
    flat: true
    text: button.sioul.text("sender-contact")
    icon.name: button.theme.kindIcons["contact"]
    icon.color: button.theme.text
    onClicked: button.window.openSender(button.who)
}
