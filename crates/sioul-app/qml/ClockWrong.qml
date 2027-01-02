// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Why an hour typed and left is not taken (ClockField.qml's `wrong`), under or beside its
// field, for a form that saves each hour as its field is left. Read out as it comes.

import QtQuick
import QtQuick.Controls.Basic

Label {
    id: said

    // The hours' fields it speaks for: the first whose words do not read.
    required property var fields
    required property var theme

    objectName: "clockWrong"
    visible: said.text !== ""
    text: (said.fields.find(field => field !== null && field.visible && field.wrong !== "") || { wrong: "" }).wrong
    textFormat: Text.PlainText
    wrapMode: Text.Wrap
    color: said.theme.warm
    Accessible.role: Accessible.AlertMessage
    Accessible.name: said.text
}
