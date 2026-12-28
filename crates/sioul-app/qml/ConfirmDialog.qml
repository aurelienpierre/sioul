// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Asked once, before something that cannot be undone: what happens, in a
// sentence, and the action named by what it does. "Cancel" is the default.

import QtQuick
import QtQuick.Controls.Basic

SafeDialog {
    id: dialog

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // What happens, in a sentence.
    property string sentence: ""
    // The button that does it, named by what it does ("Delete for good").
    property string action: ""
    // The sentence holds commands in backticks, Sioul's own (how to install
    // an antivirus): each shown to copy (CommandText.qml). Off unless asked:
    // a name from a message is never taken for a command.
    property bool commands: false

    // The action was chosen.
    signal confirmed

    // Asks, then calls `confirmed` if the action is chosen. The heading and the
    // sentence may name what came in a message (an attachment): plain text.
    function ask(heading, sentence, action, commands) {
        dialog.title = dialog.theme.plain(heading)
        dialog.sentence = sentence
        dialog.action = action
        dialog.commands = commands === true
        dialog.open()
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(440, (parent ? dialog.roomWidth : 440) - 2 * dialog.theme.gap)

    header: DialogHead {
        sioul: dialog.sioul
        theme: dialog.theme
        title: dialog.title
        closes: false
        visible: dialog.title !== ""
    }

    // A command in the sentence (how to install an antivirus) to copy.
    contentItem: ScrollView {
        id: scroll

        contentWidth: availableWidth
        clip: true

        CommandText {
            width: scroll.availableWidth
            sioul: dialog.sioul
            theme: dialog.theme
            text: dialog.sentence
            commands: dialog.commands
        }
    }

    // Cancel is the default: the accent on it, the act named by what it does.
    footer: DialogFoot {
        sioul: dialog.sioul
        theme: dialog.theme
        mainText: dialog.action
        cautious: true
        onAccepted: dialog.accept()
        onRejected: dialog.reject()
    }

    onAccepted: dialog.confirmed()
}
