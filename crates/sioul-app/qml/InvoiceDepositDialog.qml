// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// "Deposit invoice…" (docs/projects.md, "Invoices in the window"): a
// deposit invoice of an amount, or of a share of a draft's total (excluding
// VAT), for that draft's client and project; opened in the editor. The
// final invoice deducts it once it is issued (its "Deposits" in the editor).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: dialog

    required property var sioul
    required property var theme
    // It keeps the key of what it was opened for: TypingEnds.qml leaves it open.
    readonly property bool keepsItsThing: true
    // The draft it is taken from ("" for none: an amount alone, from New).
    property string of: ""
    // By a share of the draft's total rather than an amount.
    property bool byShare: true
    property string problem: ""
    // The draft this opening asked of the forms' thread (`makeInvoiceDraft`), until its answer.
    property string asked: ""
    // Every draft asked and not yet answered, this opening's and those of an earlier one (the
    // dialog closed, or opened again, before the answer): each answer is heard and said, and
    // Save waits for them all, so that one press makes one deposit (review 69 R69-4).
    property var pending: []

    // The deposit's draft made: its id, for the editor.
    signal made(string id)

    // What the amount (or the share) typed reads as, by the window's
    // language (the review of phase 3, F8): {ok, value, words}.
    property var reading: ({ ok: false, value: 0, words: "" })

    function read() {
        const text = dialog.byShare ? share.text.replace("%", "") : amount.text
        dialog.reading = JSON.parse(dialog.sioul.readAmount(text, "") || "{}")
        // A share is no amount of money: what it reads as is not said.
        if (dialog.byShare && dialog.reading.ok)
            dialog.reading = Object.assign({}, dialog.reading, { words: "" })
    }

    function number(text) {
        dialog.read()
        return dialog.reading.ok ? dialog.reading.value : NaN
    }

    function ask(of) {
        dialog.of = of || ""
        dialog.byShare = dialog.of !== ""
        dialog.problem = ""
        share.text = "30"
        amount.text = ""
        dialog.reading = { ok: false, value: 0, words: "" }
        description.text = ""
        dialog.asked = ""
        dialog.open()
    }

    function save() {
        const value = dialog.number(dialog.byShare ? share.text : amount.text)
        if (isNaN(value) || value <= 0) {
            dialog.problem = dialog.sioul.text("invoices-deposit-no-amount")
            return
        }
        if (dialog.pending.length > 0)
            return
        const making = { kind: "deposit", of: dialog.of, description: description.text, amount: dialog.byShare ? 0 : value, share: dialog.byShare ? value : 0 }
        dialog.problem = ""
        dialog.asked = "invoice-deposit " + dialog.of + " " + Date.now()
        dialog.pending = dialog.pending.concat([dialog.asked])
        dialog.sioul.makeInvoiceDraft(dialog.asked, JSON.stringify(making))
    }

    // Its draft made by the forms' thread: opened, whatever the dialog shows. Its error said in
    // the dialog while this opening's dialog is open, else in the status line; another asker's
    // answer is not this dialog's.
    function heard(token, text) {
        if (token === "" || dialog.pending.indexOf(token) < 0)
            return
        dialog.pending = dialog.pending.filter(t => t !== token)
        const here = token === dialog.asked && dialog.opened
        if (token === dialog.asked)
            dialog.asked = ""
        const answer = JSON.parse(text || "{}")
        if (answer.error) {
            if (here)
                dialog.problem = answer.error
            else
                dialog.sioul.status = answer.error
            return
        }
        if (here)
            dialog.close()
        dialog.made(answer.draft)
    }

    readonly property Connections drafts: Connections {
        target: dialog.sioul
        ignoreUnknownSignals: true

        function onInvoiceDraftMade(token, answer) {
            dialog.heard(token, answer)
        }
    }

    objectName: "invoiceDepositDialog"
    parent: Overlay.overlay
    anchors.centerIn: parent
    width: Math.min(420, (parent ? dialog.roomWidth : 420) - 2 * dialog.theme.gap)
    modal: true
    title: dialog.sioul.text("invoices-deposit-title")

    header: DialogHead {
        sioul: dialog.sioul
        theme: dialog.theme
        title: dialog.title
        closes: false
    }

    contentItem: ScrollView {
        id: scroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: scroll.availableWidth
            spacing: 6

            WrapRadioButton {
                Layout.fillWidth: true
                visible: dialog.of !== ""
                text: dialog.sioul.text("invoices-deposit-share")
                checked: dialog.byShare
                onToggled: dialog.byShare = checked
            }
            TextField {
                id: share

                objectName: "invoiceDepositShare"
                visible: dialog.byShare
                Layout.fillWidth: true
                inputMethodHints: Qt.ImhFormattedNumbersOnly
                placeholderText: "30 %"
                onTextEdited: dialog.read()
            }
            WrapRadioButton {
                Layout.fillWidth: true
                visible: dialog.of !== ""
                text: dialog.sioul.text("invoices-deposit-amount")
                checked: !dialog.byShare
                onToggled: dialog.byShare = !checked
            }
            TextField {
                id: amount

                objectName: "invoiceDepositAmount"
                visible: !dialog.byShare
                Layout.fillWidth: true
                inputMethodHints: Qt.ImhFormattedNumbersOnly
                placeholderText: dialog.sioul.text("invoices-deposit-amount-hint")
                onTextEdited: dialog.read()
            }
            Label {
                objectName: "invoiceDepositReading"
                visible: dialog.reading.words !== ""
                Layout.fillWidth: true
                text: dialog.reading.words
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 12
                color: dialog.reading.ok ? dialog.theme.muted : dialog.theme.warm
            }
            TextField {
                id: description

                Layout.fillWidth: true
                placeholderText: dialog.sioul.text("invoices-deposit-what")
            }
            Label {
                Layout.fillWidth: true
                text: dialog.sioul.text("invoices-deposit-about")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 12
                color: dialog.theme.muted
            }
            Label {
                visible: dialog.problem !== ""
                Layout.fillWidth: true
                text: dialog.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: dialog.theme.warm
            }
        }
    }

    footer: DialogFoot {
        sioul: dialog.sioul
        theme: dialog.theme
        mainName: "invoiceDepositSave"
        cancelName: "invoiceDepositCancel"
        mainEnabled: dialog.pending.length === 0
        // What it does cannot be undone: pressed, never by Ctrl+Enter.
        finishes: false
        mainText: dialog.sioul.text("invoices-deposit-make")
        onAccepted: dialog.save()
        onRejected: dialog.close()
    }
}
