// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « The same invoice? » (docs/projects.md, "One list"): two invoices that are
// probably one, each in a sentence, and the two answers. One question at a
// time; the answer is said with Undo.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: ask

    required property var sioul
    required property var theme
    // {one, one_words, other, other_words} (`invoices::filed::questions`), or null.
    property var question: null

    // « same » or « not-same ».
    signal answered(string verb, string one, string other)

    visible: ask.question !== null
    spacing: 2

    Label {
        text: ask.sioul.text("invoice-same-ask")
        textFormat: Text.PlainText
        font.weight: Font.DemiBold
        color: ask.theme.text
    }
    Repeater {
        model: ask.question !== null ? [ask.question.one_words, ask.question.other_words] : []

        delegate: Label {
            required property string modelData

            objectName: "invoiceSameOne"
            Layout.fillWidth: true
            text: modelData
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: ask.theme.text
        }
    }
    Flow {
        Layout.fillWidth: true
        spacing: 6

        Button {
            objectName: "invoiceSameYes"
            text: ask.sioul.text("invoice-same-ask-yes")
            onClicked: ask.answered("same", ask.question.one, ask.question.other)
        }
        Button {
            objectName: "invoiceSameNo"
            text: ask.sioul.text("invoice-same-ask-no")
            onClicked: ask.answered("not-same", ask.question.one, ask.question.other)
        }
    }
}
