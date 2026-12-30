// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A problem's every field, or a report of them all, in plain text
// (IssuesTab.qml; docs/issues.md): read only, to select with a mouse, the
// keyboard or a finger, with Copy. What is copied is what is shown.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: card

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // What is shown and copied.
    property string text: ""
    // A sentence over it, "" for none.
    property string about: ""

    function show(title, about, text) {
        card.title = card.theme.plain(title)
        card.about = about
        card.text = text
        card.open()
    }

    objectName: "issueText"
    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(720, card.roomWidth - 2 * card.theme.gap)
    height: Math.min(640, card.roomHeight - 2 * card.theme.gap)

    header: DialogHead {
        sioul: card.sioul
        theme: card.theme
        title: card.title
        closes: false
    }

    contentItem: ColumnLayout {
        spacing: 8

        Label {
            objectName: "issueTextAbout"
            Layout.fillWidth: true
            visible: card.about !== ""
            text: card.about
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: card.theme.text
        }
        ScrollView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

            TextArea {
                id: shown

                objectName: "issueTextWords"
                readOnly: true
                selectByMouse: true
                persistentSelection: true
                wrapMode: TextEdit.WrapAtWordBoundaryOrAnywhere
                textFormat: TextEdit.PlainText
                text: card.text
                font.family: card.theme.mono
                font.pixelSize: 13
                color: card.theme.text
                Accessible.name: card.title
            }
        }
    }

    footer: DialogFoot {
        sioul: card.sioul
        theme: card.theme
        mainName: "issueTextClose"
        mainText: card.sioul.text("ui-close")
        cancels: false
        onAccepted: card.reject()

        Button {
            objectName: "issueTextCopy"
            enabled: card.text !== ""
            icon.name: "edit-copy"
            text: card.sioul.text(copied.running ? "ui-copied" : "ui-copy")
            // On the clipboard; where the system refuses it, the text selected, to copy by hand.
            onClicked: {
                if (card.sioul.copyText(card.text)) {
                    copied.restart()
                } else {
                    shown.forceActiveFocus()
                    shown.selectAll()
                }
            }
        }
    }

    // "Copied." said on the button for two seconds.
    Timer {
        id: copied

        interval: 2000
    }
}
