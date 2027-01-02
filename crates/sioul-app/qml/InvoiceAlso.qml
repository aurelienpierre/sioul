// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What is said beside an invoice, whatever it came by (docs/projects.md, "One
// list"): « also from … », each taken apart when it is another invoice; what
// differs, and what another says of its payment; « the same invoice? »; and
// those said to be others, taken back. Nothing there: nothing shown.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: also

    required property var sioul
    required property var theme
    // {address, also, said, questions, parted} (`invoices::filed::about`), or null.
    property var about: null
    readonly property var carriers: (also.about && also.about.also) || []
    readonly property var said: (also.about && also.about.said) || []
    readonly property var questions: (also.about && also.about.questions) || []
    readonly property var parted: (also.about && also.about.parted) || []

    // « same » or « not-same », of two invoices by their addresses.
    signal answered(string verb, string one, string other)

    visible: also.carriers.length + also.said.length + also.questions.length + also.parted.length > 0
    spacing: 4

    // A sentence, and the one act that goes against it.
    component SaidRow: RowLayout {
        id: row

        required property var theme
        required property string words
        required property string action
        property string actionName: ""

        signal asked

        Layout.fillWidth: true
        spacing: 6

        Label {
            Layout.fillWidth: true
            Layout.maximumWidth: implicitWidth
            text: row.words
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: row.theme.muted
        }
        Button {
            objectName: row.actionName
            flat: true
            text: row.theme.plain(row.action)
            Accessible.description: row.words
            onClicked: row.asked()
        }
        // The act beside the sentence, not at the far edge.
        Item {
            Layout.fillWidth: true
        }
    }

    Repeater {
        model: also.carriers

        delegate: SaidRow {
            required property var modelData

            theme: also.theme
            words: modelData.words
            action: also.sioul.text("invoice-same-apart")
            actionName: "invoiceApart"
            onAsked: also.answered("not-same", also.about.address, modelData.address)
        }
    }
    Repeater {
        model: also.said

        delegate: Label {
            required property string modelData

            objectName: "invoiceBeside"
            Layout.fillWidth: true
            text: modelData
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: also.theme.warm
        }
    }
    InvoiceSameAsk {
        objectName: "invoiceSameHere"
        Layout.fillWidth: true
        sioul: also.sioul
        theme: also.theme
        question: also.questions.length > 0 ? also.questions[0] : null
        onAnswered: (verb, one, other) => also.answered(verb, one, other)
    }
    Repeater {
        model: also.parted

        delegate: SaidRow {
            required property var modelData

            theme: also.theme
            words: also.sioul.textWith("invoice-same-parted", "other", modelData.words)
            action: also.sioul.text("invoice-same-after-all")
            actionName: "invoiceAfterAll"
            onAsked: also.answered("same", also.about.address, modelData.address)
        }
    }
}
