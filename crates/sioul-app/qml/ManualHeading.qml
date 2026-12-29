// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A heading flat on its page (no frame: Section.qml has one), in the look of
// every section's (17 px, DemiBold, the accent, a heading to screen readers),
// with its « ? » right at its line's end when it has something to explain
// (ManualButton.qml, docs/manual.md): what the window no longer prints under
// it is said there.
//
//     ManualHeading {
//         sioul: page.sioul
//         theme: page.theme
//         text: page.sioul.text("calls-setup-always-title")
//         notes: [{ text: page.sioul.text("calls-setup-always") }]
//     }

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

RowLayout {
    id: heading

    // Sioul's backend (backend.rs): its words in your language.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // Its words, plain.
    property string text: ""
    // Of a part under a section's heading: the words' own size and colour.
    property bool minor: false
    // The guide's section about it, and what is said of it here (ManualButton.qml).
    property string manual: ""
    property var notes: []
    readonly property alias mark: mark

    Layout.fillWidth: true
    spacing: 4

    Label {
        Layout.fillWidth: true
        text: heading.text
        textFormat: Text.PlainText
        font.pixelSize: heading.minor ? 15 : 17
        font.weight: Font.DemiBold
        wrapMode: Text.Wrap
        color: heading.minor ? heading.theme.text : heading.theme.accent
        Accessible.role: Accessible.Heading
        Accessible.name: heading.text
    }
    ManualButton {
        id: mark

        sioul: heading.sioul
        theme: heading.theme
        about: heading.text
        place: heading.manual
        notes: heading.notes
    }
}
