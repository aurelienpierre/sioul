// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// "Paid…" on an invoice, "Paid back…" on a credit note (docs/projects.md,
// "Invoices in the window"): the day (today), the means (a transfer), the
// amount (what is left, as the window's language writes it); a part of it
// is a partial payment, the payments adding up. The amount is read by the
// window's language, what it reads as said beside it as it is typed (the
// review of phase 3, F8). Said in the status line with Undo. On an invoice in
// another currency than the books', what the payment came to in theirs is asked
// too, or left for later: `askReached` opens it on that alone, for a payment
// already said. Sioul converts nothing at a rate of its own. On an invoice filed
// from a file (`askWhole`), paid is paid whole: its day and its means alone.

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
    // The invoice, as its pane gives it ({number, kind, title, left, currency}).
    property var invoice: null
    property string problem: ""
    // The payment whose amount in the books' currency is asked alone ({id, words, reached_text}); null for a new payment.
    property var payment: null
    // A filed invoice, paid whole: the day and the means asked alone.
    property bool whole: false
    readonly property string booksCurrency: dialog.invoice && !dialog.whole ? dialog.invoice.books_currency || "" : ""
    readonly property var means: ["transfer", "card", "cash", "cheque", "direct-debit", "other"]

    // A payment written: the list reads again.
    signal paid
    // A filed invoice said paid whole, that day, by that means.
    signal wholePaid(string day, string means)

    // Today, as 2026-10-05.
    function today() {
        const d = new Date()
        const pad = n => n < 10 ? "0" + n : String(n)
        return d.getFullYear() + "-" + pad(d.getMonth() + 1) + "-" + pad(d.getDate())
    }

    // What the amount typed reads as: {ok, value, words}.
    property var reading: ({ ok: false, value: 0, words: "" })

    property var reachedReading: ({ ok: false, value: 0, words: "" })

    function read() {
        dialog.reading = JSON.parse(dialog.sioul.readAmount(amount.text, dialog.invoice ? dialog.invoice.currency : "") || "{}")
        dialog.reachedReading = JSON.parse(dialog.sioul.readAmount(reached.text, dialog.booksCurrency) || "{}")
    }

    function askWhole(invoice) {
        dialog.whole = true
        dialog.invoice = invoice
        dialog.payment = null
        dialog.problem = ""
        day.date = dialog.today()
        meansChoice.currentIndex = 0
        dialog.open()
        meansChoice.forceActiveFocus()
    }

    function ask(invoice) {
        dialog.whole = false
        dialog.invoice = invoice
        dialog.payment = null
        dialog.problem = ""
        reached.text = ""
        day.date = dialog.today()
        meansChoice.currentIndex = 0
        amount.text = invoice.left_text || ""
        dialog.read()
        dialog.open()
        amount.forceActiveFocus()
    }

    // What a payment already said came to in the books' currency, alone.
    function askReached(invoice, payment) {
        dialog.whole = false
        dialog.invoice = invoice
        dialog.payment = payment
        dialog.problem = ""
        reached.text = payment.reached_text || ""
        dialog.read()
        dialog.open()
        reached.forceActiveFocus()
    }

    // The amount in the books' currency: 0 left empty, NaN when it does not read.
    function reachedValue() {
        if (dialog.booksCurrency === "" || reached.text.trim() === "")
            return 0
        return dialog.reachedReading.ok && dialog.reachedReading.value > 0 ? dialog.reachedReading.value : NaN
    }

    function saveReached() {
        const value = dialog.reachedValue()
        if (!(value > 0)) {
            dialog.problem = dialog.sioul.text("invoices-pay-no-amount")
            return
        }
        const said = dialog.sioul.paymentReached(dialog.invoice.number, dialog.payment.id, value)
        if (said !== "") {
            dialog.problem = said
            return
        }
        dialog.close()
        dialog.paid()
    }

    function save() {
        if (dialog.whole) {
            if (!day.isDay(day.date)) {
                dialog.problem = dialog.sioul.text("invoice-file-no-day")
                return
            }
            dialog.close()
            dialog.wholePaid(day.date, dialog.means[meansChoice.currentIndex])
            return
        }
        dialog.read()
        if (dialog.payment !== null) {
            dialog.saveReached()
            return
        }
        const value = dialog.reading.ok ? dialog.reading.value : NaN
        if (isNaN(value) || value <= 0) {
            dialog.problem = dialog.sioul.text("invoices-pay-no-amount")
            return
        }
        const came = dialog.reachedValue()
        if (isNaN(came)) {
            dialog.problem = dialog.sioul.text("invoices-pay-no-amount")
            return
        }
        const paying = { day: day.date, means: dialog.means[meansChoice.currentIndex], amount: value }
        if (came > 0)
            paying.reached = came
        const said = dialog.sioul.payInvoice(dialog.invoice.number, JSON.stringify(paying))
        if (said !== "") {
            dialog.problem = said
            return
        }
        dialog.close()
        dialog.paid()
    }

    objectName: "invoicePaidDialog"
    parent: Overlay.overlay
    anchors.centerIn: parent
    width: Math.min(420, (parent ? dialog.roomWidth : 420) - 2 * dialog.theme.gap)
    modal: true
    title: dialog.payment !== null ? dialog.theme.plain(dialog.sioul.textWith("invoices-reached", "currency", dialog.booksCurrency)) : dialog.whole && dialog.invoice ? dialog.theme.plain(dialog.sioul.textWith("invoice-file-paid-title", "title", dialog.invoice.title)) : dialog.invoice ? dialog.theme.plain(dialog.sioul.textWith(dialog.invoice.kind === "credit-note" ? "invoices-paid-back-title" : "invoices-paid-title", "title", dialog.invoice.title)) : ""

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
            spacing: 8

            // The payment asked about, as its invoice says it.
            Label {
                objectName: "invoicePaidWhich"
                visible: dialog.payment !== null
                Layout.fillWidth: true
                text: dialog.payment ? dialog.theme.plain(dialog.payment.words) : ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: dialog.theme.text
            }
            Label {
                visible: dialog.payment === null
                text: dialog.sioul.text("invoices-pay-day")
                color: dialog.theme.text
            }
            DateField {
                id: day

                visible: dialog.payment === null
                Layout.preferredWidth: 220
                theme: dialog.theme
                sioul: dialog.sioul
            }
            Label {
                visible: dialog.payment === null
                text: dialog.sioul.text("invoices-pay-means")
                color: dialog.theme.text
            }
            PlainComboBox {
                id: meansChoice

                visible: dialog.payment === null
                Layout.fillWidth: true
                model: dialog.means.map(m => dialog.sioul.text("books-means-" + m))
            }
            Label {
                visible: dialog.payment === null && !dialog.whole
                text: dialog.sioul.text("invoices-pay-amount")
                color: dialog.theme.text
            }
            TextField {
                id: amount

                objectName: "invoicePaidAmount"
                visible: dialog.payment === null && !dialog.whole
                Layout.fillWidth: true
                inputMethodHints: Qt.ImhFormattedNumbersOnly
                onTextEdited: dialog.read()
                onAccepted: dialog.save()
            }
            Label {
                objectName: "invoicePaidReading"
                visible: dialog.payment === null && !dialog.whole && dialog.reading.words !== ""
                Layout.fillWidth: true
                text: dialog.reading.words
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 12
                color: dialog.reading.ok ? dialog.theme.muted : dialog.theme.warm
            }
            Label {
                visible: dialog.payment === null && !dialog.whole
                Layout.fillWidth: true
                text: dialog.sioul.text("invoices-pay-partly")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 12
                color: dialog.theme.muted
            }
            // Billed in another currency than the books': what came to them, for the books to count it.
            Label {
                visible: dialog.booksCurrency !== ""
                Layout.fillWidth: true
                text: dialog.sioul.textWith("invoices-reached", "currency", dialog.booksCurrency)
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: dialog.theme.text
            }
            TextField {
                id: reached

                objectName: "invoicePaidReached"
                visible: dialog.booksCurrency !== ""
                Layout.fillWidth: true
                inputMethodHints: Qt.ImhFormattedNumbersOnly
                Accessible.name: dialog.sioul.textWith("invoices-reached", "currency", dialog.booksCurrency)
                onTextEdited: dialog.read()
                onAccepted: dialog.save()
            }
            Label {
                objectName: "invoicePaidReachedReading"
                visible: dialog.booksCurrency !== "" && dialog.reachedReading.words !== ""
                Layout.fillWidth: true
                text: dialog.reachedReading.words
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 12
                color: dialog.reachedReading.ok ? dialog.theme.muted : dialog.theme.warm
            }
            Label {
                visible: dialog.booksCurrency !== ""
                Layout.fillWidth: true
                text: dialog.sioul.text("invoices-reached-help")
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
        mainName: "invoicePaidSave"
        mainText: dialog.payment !== null ? dialog.sioul.text("ui-save") : dialog.sioul.text(dialog.invoice && dialog.invoice.kind === "credit-note" ? "invoices-paid-back-save" : "invoices-paid-save")
        onAccepted: dialog.save()
        onRejected: dialog.close()
    }
}
