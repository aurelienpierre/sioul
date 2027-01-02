// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// An external invoice's card, in Budgets ▸ Invoices (docs/projects.md,
// "External invoices"): an invoice issued at a service, which an extension
// brought (Pennylane's, say). Read only: what the service says (its number,
// its days, its lines, its amounts) is the service's, changed there. Where it
// stands in Sioul's calm words (never "late"); what it is tied to, by proof,
// offered, or by your hand, each found tie with its "Not this one"; what is at
// odds, quietly; your note; Open the PDF when its file is kept here.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ScrollView {
    id: card

    required property var sioul
    required property var theme
    // The card's answer (`invoices::external_shown`), or null.
    property var view: null
    property string problem: ""
    readonly property bool compact: card.width < 480
    // What is said beside it, whatever it came by (InvoiceAlso.qml), or null.
    property var about: null

    signal back
    // An act was done: the card read again.
    signal acted
    // The answer to « the same invoice? », by their addresses.
    signal sameAnswered(string verb, string one, string other)

    contentWidth: availableWidth

    // An act of yours on it ({act, value}): what went wrong said under the title.
    function act(what, value) {
        const failed = card.sioul.externalInvoiceAct(card.view.address, JSON.stringify({ act: what, value: value }))
        card.problem = failed
        if (failed === "")
            card.acted()
    }

    // Its PDF, copied where your invoices go, opened in your PDF reader; one for a
    // client marked for health, while such invoices go nowhere, shown from Sioul alone.
    function openFile() {
        const answer = JSON.parse(card.sioul.externalInvoiceFile(card.view.address) || "{}")
        if (answer.error) {
            card.problem = answer.error
            return
        }
        card.problem = ""
        if (!answer.shown)
            card.sioul.status = card.sioul.textWith("invoice-written", "path", answer.pdf)
        if (card.sioul.grabFolder() === "")
            Qt.openUrlExternally(card.theme.fileUrl(answer.pdf))
    }

    // One end of its ties: its label, what is tied, found or offered, each with
    // what may be said of it. Self-contained: what it asks goes up by `asked`.
    component TieRow: ColumnLayout {
        id: row

        required property var sioul
        required property var theme
        required property string label
        // {tie: "hand" | "found" | "offered" | "none", items: [{address, name}]}
        required property var end
        // The word "Not this one" takes for this end.
        required property string notThis
        // What "This one" does to an offered thing: "client" (its id) or "tie" (its address).
        required property string take

        // An act asked: {act, value}.
        signal asked(string what, string value)

        Layout.fillWidth: true
        spacing: 2
        visible: row.end !== null && row.end.tie !== "none"

        Label {
            text: row.label
            textFormat: Text.PlainText
            font.bold: true
            color: row.theme.text
        }
        Repeater {
            model: row.end ? row.end.items : []

            delegate: RowLayout {
                id: tied

                required property var modelData

                Layout.fillWidth: true
                spacing: 6

                Label {
                    Layout.fillWidth: true
                    text: row.end.tie === "offered" && row.take === "client" ? row.sioul.textWith("invoices-external-with", "name", tied.modelData.name) : tied.modelData.name + (row.end.tie === "found" ? "  ·  " + row.sioul.text("invoices-external-found") : "")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: row.end.tie === "offered" ? row.theme.muted : row.theme.text
                }
                Button {
                    objectName: "externalThisOne"
                    visible: row.end.tie === "offered"
                    flat: true
                    text: row.sioul.text("invoices-external-this-one")
                    onClicked: row.asked(row.take, tied.modelData.address)
                }
                Button {
                    objectName: "externalNotThis"
                    visible: row.end.tie === "found" || row.end.tie === "offered"
                    flat: true
                    text: card.theme.plain(row.notThis)
                    onClicked: row.asked("not", row.take === "client" ? "sioul:client/" + tied.modelData.address : tied.modelData.address)
                }
            }
        }
    }

    ColumnLayout {
        width: card.availableWidth
        spacing: 8

        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            BackButton {
                objectName: "externalBack"
                sioul: card.sioul
                theme: card.theme
                compact: card.compact
                onClicked: card.back()
            }
            CopyText {
                objectName: "externalTitle"
                Layout.fillWidth: true
                sioul: card.sioul
                theme: card.theme
                text: card.view ? card.view.title : ""
                wrapMode: TextEdit.Wrap
                font.pixelSize: 19
            }
        }
        // Where it comes from, read only; its customer, its day.
        Label {
            objectName: "externalFrom"
            Layout.fillWidth: true
            text: card.view ? [card.view.from, card.view.customer, card.view.date].filter(t => t !== "").join("  ·  ") : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: card.theme.muted
        }
        CopyText {
            objectName: "externalStatus"
            Layout.fillWidth: true
            sioul: card.sioul
            theme: card.theme
            text: card.view ? [card.view.total, card.view.status_words, card.view.left_words, card.view.due !== "" ? card.sioul.textWith("invoices-due-on", "day", card.view.due) : ""].filter(t => t !== "").join("  ·  ") : ""
            wrapMode: TextEdit.Wrap
            font.pixelSize: 17
        }
        Label {
            visible: card.problem !== ""
            Layout.fillWidth: true
            text: card.problem
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: card.theme.warm
        }
        // What is at odds, each a quiet line.
        Repeater {
            model: card.view ? card.view.conflicts : []

            delegate: Label {
                required property string modelData

                objectName: "externalConflict"
                Layout.fillWidth: true
                text: modelData
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: card.theme.warm
            }
        }
        InvoiceAlso {
            objectName: "externalAlso"
            Layout.fillWidth: true
            sioul: card.sioul
            theme: card.theme
            about: card.about
            onAnswered: (verb, one, other) => card.sameAnswered(verb, one, other)
        }
        Button {
            objectName: "externalOpenFile"
            visible: card.view !== null && card.view.has_file
            text: card.sioul.text("invoices-external-open-pdf")
            icon.name: "document-open"
            icon.color: card.theme.text
            onClicked: card.openFile()
        }
        // Its ties: the client, the project, the appointment; what else your hand tied.
        TieRow {
            objectName: "externalClient"
            sioul: card.sioul
            theme: card.theme
            onAsked: (what, value) => card.act(what, value)
            label: card.sioul.text("invoices-external-client")
            end: card.view ? card.view.client : null
            notThis: card.sioul.text("invoices-external-not-this-client")
            take: "client"
        }
        TieRow {
            objectName: "externalProject"
            sioul: card.sioul
            theme: card.theme
            onAsked: (what, value) => card.act(what, value)
            label: card.sioul.text("invoices-external-project")
            end: card.view ? card.view.project : null
            notThis: card.sioul.text("invoices-external-not-this-project")
            take: "tie"
        }
        TieRow {
            objectName: "externalEvent"
            sioul: card.sioul
            theme: card.theme
            onAsked: (what, value) => card.act(what, value)
            label: card.sioul.text("invoices-external-event")
            end: card.view ? card.view.event : null
            notThis: card.sioul.text("invoices-external-not-this-event")
            take: "tie"
        }
        Label {
            visible: card.view !== null && card.view.others.length > 0
            Layout.fillWidth: true
            text: card.view ? card.sioul.text("invoices-external-also") + " " + card.view.others.map(o => o.name).join(", ") : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: card.theme.muted
        }
        // Your note: yours, never the service's; kept as you leave the field.
        Label {
            text: card.sioul.text("invoices-external-note")
            textFormat: Text.PlainText
            font.bold: true
            color: card.theme.text
        }
        FormArea {
            id: note

            objectName: "externalNote"
            Layout.fillWidth: true
            given: [card.view ? card.view.note : ""]
            whose: card.view ? card.view.address : ""
            wrapMode: TextEdit.Wrap
            placeholderText: card.sioul.text("invoices-external-note-hint")
            Accessible.name: card.sioul.text("invoices-external-note")
            onEditingFinished: {
                if (card.view !== null && note.text !== card.view.note)
                    card.act("note", note.text)
            }
        }
        // Its lines, as the service wrote them.
        Repeater {
            model: card.view ? card.view.lines : []

            delegate: RowLayout {
                id: line

                required property var modelData

                Layout.fillWidth: true
                spacing: 8

                Label {
                    Layout.fillWidth: true
                    text: [line.modelData.label, line.modelData.description].filter(t => t !== "").join("\n")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: card.theme.text
                }
                Label {
                    text: [line.modelData.vat, line.modelData.amount].filter(t => t !== "").join("  ·  ")
                    textFormat: Text.PlainText
                    font.features: { "tnum": 1 }
                    color: card.theme.muted
                }
            }
        }
        Label {
            Layout.fillWidth: true
            text: card.view ? card.view.keeps : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: 12
            color: card.theme.muted
        }
    }
}
