// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The health mark of a note or a record of a client's file, in its form: a
// box; where its folder, its kind or a field filled makes it health already,
// the sentence that says so in its place, and nothing to take off.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: mark

    required property var sioul
    required property var theme
    property bool on: false
    // "Health, by its folder"; "" none.
    property string by: ""

    signal marked(bool on)

    spacing: 0

    WrapCheckBox {
        objectName: "healthBox"
        visible: mark.by === ""
        Layout.fillWidth: true
        text: mark.sioul.text("clients-health")
        checked: mark.on
        onToggled: mark.marked(checked)
    }
    Label {
        objectName: "healthBy"
        visible: mark.by !== ""
        Layout.fillWidth: true
        text: mark.by
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: mark.theme.muted
    }
}
