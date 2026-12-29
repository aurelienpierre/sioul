// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The head of an object's card shown as a dialog (a bookmark's, a supply's,
// how someone reaches you): its title, and the card's ✕ at the top right
// (CardClose.qml), so that its foot holds the thing's own actions only, and
// none at all when it has none. Escape and a phone's Back close the dialog
// as before (SafeDialog.qml).
//
//     header: DialogHead {
//         sioul: card.sioul
//         theme: card.theme
//         title: card.title
//         onCloseAsked: card.close()
//     }

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

RowLayout {
    id: head

    // Sioul's backend (backend.rs): its words in your language.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The dialog's title, as plain text.
    property string title: ""
    // The ✕ shown: a card not yet made (a new supply's form) keeps Cancel in its foot instead.
    property bool closes: true

    // Its « ? » before the ✕ (ManualButton.qml): the guide's section about it, and what is said of it here.
    property string manual: ""
    property var notes: []

    // The ✕ pressed.
    signal closeAsked

    spacing: 0

    Label {
        objectName: "dialogTitle"
        Layout.fillWidth: true
        Layout.alignment: Qt.AlignVCenter
        text: head.title
        textFormat: Text.PlainText
        // A long title goes on to a next line, never cut (a phone's width).
        wrapMode: Text.Wrap
        font.bold: true
        padding: 12
        color: head.theme.text
    }
    ManualButton {
        Layout.alignment: Qt.AlignTop
        Layout.topMargin: 4
        sioul: head.sioul
        theme: head.theme
        about: head.title
        place: head.manual
        notes: head.notes
    }
    CardClose {
        visible: head.closes
        Layout.alignment: Qt.AlignTop
        Layout.margins: 4
        sioul: head.sioul
        theme: head.theme
        onClicked: head.closeAsked()
    }
}
