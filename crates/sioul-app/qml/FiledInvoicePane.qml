// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A filed invoice's card, in Budgets ▸ Invoices (docs/projects.md, "Filed
// invoices"): an invoice received, or issued elsewhere, kept with its file.
// What was read is shown to be checked, each field with how it was found;
// what is missing and what was not understood are said; « I received it » or
// « I issued it elsewhere »; Save. Then the original, where its payment
// stands, its client and its project, and Remove. Each change has its Undo.
//
// What is typed stays here until Save, whatever is read again meanwhile; the
// card left, it is saved too, without saying the rest checked.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ScrollView {
    id: card

    required property var sioul
    required property var theme
    // The card's answer (`invoices::filed::card`), or null while it is read.
    property var view: null
    property string problem: ""
    readonly property bool compact: card.width < 480
    // What was typed or chosen and is not saved: by field, as the fields write it.
    property var edits: ({})
    readonly property bool unsaved: Object.keys(card.edits).length > 0
    // A save is on its way: what was typed shows until the card is read again.
    property bool saving: false
    readonly property string direction: card.value("direction")
    readonly property var kinds: ["", "invoice", "credit-note", "deposit", "corrected"]

    signal back
    // The card is to be read again.
    signal acted
    // Out of Sioul.
    signal removed

    contentWidth: availableWidth

    readonly property ActsOff acts: ActsOff {
        sioul: card.sioul
    }

    // An act on it (`invoices::filed::act`): what went wrong said on the card; else `then(answer)`.
    function act(verb, args, then) {
        const address = card.view.address
        card.acts.act("filed-invoice", Object.assign({ verb: verb, address: address }, args || {}), () => "{}", answer => {
            card.problem = answer.problem || ""
            if (card.problem !== "")
                return
            if (then)
                then(answer)
            card.acted()
        })
    }

    // A field as the card shows it: what was typed, else what is kept.
    function value(field) {
        if (card.edits[field] !== undefined)
            return card.edits[field]
        return card.view && card.view.fields ? card.view.fields[field].value : ""
    }
    // How it was found; "" once it is typed over.
    function how(field) {
        return card.view && card.view.fields && card.edits[field] === undefined ? card.view.fields[field].words : ""
    }
    function toCheck(field) {
        const way = card.view && card.view.fields && card.edits[field] === undefined ? card.view.fields[field].way : ""
        return way === "text" || way === "picture"
    }
    function edit(field, value) {
        if (!card.view || !card.view.fields)
            return
        const next = Object.assign({}, card.edits)
        if (value === card.view.fields[field].value)
            delete next[field]
        else
            next[field] = value
        card.edits = next
        card.saving = false
    }

    // Save: what was typed; and, `checked`, what was read from a text or a picture is right.
    function save(checked, then) {
        const seen = {}
        if (checked) {
            for (const field in card.view.fields) {
                if (card.toCheck(field))
                    seen[field] = card.view.fields[field].raw
            }
        }
        card.saving = true
        card.act("save", { fields: card.edits, checked: seen }, then)
    }

    // Left: what was typed is saved first. Refused, it stays once, saying why.
    property bool refused: false
    function leave() {
        if (!card.unsaved || card.refused || card.view === null || card.view.fields === undefined) {
            card.forget()
            card.back()
            return
        }
        card.refused = true
        card.save(false, () => {
            card.forget()
            card.back()
        })
    }
    function forget() {
        card.edits = {}
        card.saving = false
        card.refused = false
        card.problem = ""
    }

    // Read again after a save: what is kept shows.
    onViewChanged: {
        if (card.saving && card.problem === "")
            card.edits = {}
        card.saving = false
        card.refused = false
    }

    function openOriginal() {
        card.acts.act("filed-invoice", { verb: "original", address: card.view.address }, () => "{}", answer => {
            card.problem = answer.problem || ""
            if (card.problem === "" && answer.path && card.sioul.grabFolder() === "")
                Qt.openUrlExternally(card.theme.fileUrl(answer.path))
        })
    }

    function remove(confirmed) {
        const address = card.view.address
        const number = card.view.fields.number.value
        card.acts.act("filed-invoice", { verb: "remove", address: address, confirmed: confirmed }, () => "{}", answer => {
            card.problem = answer.problem || ""
            if (answer.ask === true)
                removeAsk.ask(card.sioul.text("invoice-file-remove-title"), card.sioul.textWith("invoice-file-remove-ask", "number", number), card.sioul.text("invoice-file-remove"))
            else if (card.problem === "") {
                card.forget()
                card.removed()
            }
        })
    }

    // Whom it is with in Sioul: the clients read when they are asked for.
    readonly property Asked clientsAsk: Asked {
        sioul: card.sioul
        kind: "clients-choices"
        onArrived: text => clientPicker.others = JSON.parse(text).clients || []
    }
    function pickClient() {
        card.clientsAsk.again()
        clientPicker.begin(card.sioul.text("invoice-file-client-choose"), clientPicker.others)
    }
    function pickProject() {
        projectPicker.now().show({ uri: card.view.address }, "project")
    }

    // One field's name, how it was found beside it, and the field under them.
    component Named: ColumnLayout {
        id: named

        required property var theme
        required property string label
        property string how: ""
        property bool toCheck: false
        default property alias entry: holder.data

        Layout.fillWidth: true
        spacing: 2

        Flow {
            Layout.fillWidth: true
            spacing: 6

            Label {
                text: named.label
                textFormat: Text.PlainText
                color: named.theme.text
            }
            Label {
                objectName: "filedHow"
                visible: named.how !== ""
                text: named.how
                textFormat: Text.PlainText
                font.pixelSize: 12
                topPadding: 2
                color: named.toCheck ? named.theme.warm : named.theme.muted
            }
        }
        ColumnLayout {
            id: holder

            Layout.fillWidth: true
            spacing: 0
        }
    }

    // A field of words.
    component Words: Named {
        id: words

        required property string field
        property int hints: Qt.ImhNone

        how: card.how(words.field)
        toCheck: card.toCheck(words.field)

        FormField {
            objectName: "filed-" + words.field
            Layout.fillWidth: true
            inputMethodHints: words.hints
            given: [card.value(words.field)]
            whose: card.view ? card.view.address : ""
            Accessible.name: words.label
            Accessible.description: words.how
            onTextEdited: card.edit(words.field, text)
            onAccepted: card.save(true)
        }
    }

    // A day.
    component Day: Named {
        id: day

        required property string field

        how: card.how(day.field)
        toCheck: card.toCheck(day.field)

        DateField {
            id: dayField

            objectName: "filed-" + day.field
            Layout.preferredWidth: 220
            theme: card.theme
            sioul: card.sioul
            given: [card.value(day.field)]
            onEdited: {
                if (dayField.settled())
                    card.edit(day.field, /[0-9]/.test(dayField.date) ? dayField.date : "")
            }
        }
    }

    ColumnLayout {
        width: card.availableWidth
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            BackButton {
                objectName: "filedBack"
                sioul: card.sioul
                theme: card.theme
                compact: card.compact
                onClicked: card.leave()
            }
            CopyText {
                objectName: "filedTitle"
                Layout.fillWidth: true
                sioul: card.sioul
                theme: card.theme
                text: card.view ? card.view.title || "" : card.sioul.text("invoice-file-opening")
                wrapMode: TextEdit.Wrap
                font.pixelSize: 19
            }
        }

        ColumnLayout {
            visible: card.view !== null && card.view.fields !== undefined
            Layout.fillWidth: true
            spacing: 10

            CopyText {
                objectName: "filedStatus"
                Layout.fillWidth: true
                sioul: card.sioul
                theme: card.theme
                text: card.view ? [card.view.total, card.view.status_words].concat(card.view.remarks || [], [card.view.paid_on]).filter(t => (t || "") !== "").join("  ·  ") : ""
                wrapMode: TextEdit.Wrap
                font.pixelSize: 17
            }
            Flow {
                Layout.fillWidth: true
                spacing: 6

                Label {
                    objectName: "filedFrom"
                    width: Math.min(implicitWidth, parent.width)
                    text: card.view ? [card.view.file_name, card.view.from, card.view.filed_on].filter(t => (t || "") !== "").join("  ·  ") : ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: card.theme.muted
                }
                Button {
                    objectName: "filedMail"
                    visible: card.view !== null && (card.view.mail || "") !== ""
                    flat: true
                    text: card.sioul.text("invoice-file-show-mail")
                    onClicked: card.Window.window.openThing({ kind: "mail", uri: card.view.mail, key: "" })
                }
            }
            // What is missing, what is wrong with its file, what its file holds besides: said once, first.
            Repeater {
                model: card.view ? [card.view.to_complete, card.view.original_words, card.view.others ? card.sioul.text("invoice-file-others") : ""].filter(t => (t || "") !== "") : []

                delegate: Label {
                    required property string modelData

                    objectName: "filedSaid"
                    Layout.fillWidth: true
                    text: modelData
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: card.theme.warm
                }
            }
            InvoiceAlso {
                objectName: "filedAlso"
                Layout.fillWidth: true
                sioul: card.sioul
                theme: card.theme
                about: card.view ? card.view.about || null : null
                onAnswered: (verb, one, other) => card.act(verb, { one: one, other: other })
            }

            // Which way it goes: said by its file, or by you.
            Named {
                theme: card.theme
                label: card.sioul.text("invoice-file-which")
                how: card.how("direction")
                toCheck: card.toCheck("direction")

                Flow {
                    Layout.fillWidth: true
                    spacing: 6

                    Repeater {
                        model: ["received", "issued"]

                        delegate: RadioButton {
                            id: way

                            required property string modelData

                            objectName: "filed-" + way.modelData
                            autoExclusive: false
                            text: card.sioul.text("invoice-file-" + way.modelData)
                            checked: card.direction === way.modelData
                            onClicked: {
                                card.edit("direction", way.modelData)
                                way.checked = Qt.binding(() => card.direction === way.modelData)
                            }
                        }
                    }
                }
            }
            // A number read, not typed, of an invoice the person issued: theirs or not.
            ColumnLayout {
                objectName: "filedConfirm"
                visible: card.view !== null && (card.view.confirm || "") !== "" && card.edits.number === undefined && card.edits.direction === undefined
                Layout.fillWidth: true
                spacing: 2

                Label {
                    Layout.fillWidth: true
                    text: card.view ? card.sioul.textWith("invoice-file-confirm", "number", card.view.confirm || "") : ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: card.theme.text
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: 6

                    Button {
                        objectName: "filedNumberMine"
                        text: card.sioul.text("invoice-file-confirm-yes")
                        onClicked: card.act("number", { mine: true })
                    }
                    Button {
                        objectName: "filedNumberNot"
                        text: card.sioul.text("invoice-file-confirm-no")
                        onClicked: card.act("number", { mine: false })
                    }
                }
            }

            // Its fields: two beside each other where there is room.
            GridLayout {
                Layout.fillWidth: true
                Layout.maximumWidth: 640
                columns: card.availableWidth >= 560 ? 2 : 1
                uniformCellWidths: true
                columnSpacing: 16
                rowSpacing: 10

                // Who issued it: always asked while the way it goes is not known, or when it is missing.
                Words {
                    visible: card.direction !== "issued" || (card.view !== null && card.view.me === "" && (card.view.missing || []).indexOf("seller") >= 0)
                    theme: card.theme
                    field: "seller"
                    label: card.sioul.text(card.direction === "received" ? "invoice-file-label-supplier" : "invoice-file-label-seller")
                }
                Words {
                    visible: card.direction === "issued"
                    theme: card.theme
                    field: "buyer"
                    label: card.sioul.text("invoice-file-label-client")
                }
                Words {
                    theme: card.theme
                    field: "number"
                    label: card.sioul.text("invoice-file-label-number")
                }
                Day {
                    theme: card.theme
                    field: "day"
                    label: card.sioul.text("invoice-file-label-day")
                }
                Day {
                    theme: card.theme
                    field: "due"
                    label: card.sioul.text("invoice-file-label-due")
                }
                Words {
                    theme: card.theme
                    field: "total"
                    hints: Qt.ImhFormattedNumbersOnly
                    label: card.sioul.text("invoice-file-label-total")
                }
                Words {
                    theme: card.theme
                    field: "currency"
                    hints: Qt.ImhUppercaseOnly
                    label: card.sioul.text("invoice-file-label-currency")
                }
                Named {
                    theme: card.theme
                    label: card.sioul.text("invoice-file-label-kind")
                    how: card.how("kind")
                    toCheck: card.toCheck("kind")

                    PlainComboBox {
                        objectName: "filed-kind"
                        Layout.fillWidth: true
                        model: card.kinds.map(k => card.sioul.text(k === "" ? "invoice-file-kind-unsaid" : "invoice-kind-" + k))
                        currentIndex: Math.max(0, card.kinds.indexOf(card.value("kind")))
                        Accessible.name: card.sioul.text("invoice-file-label-kind")
                        onActivated: index => card.edit("kind", card.kinds[index])
                    }
                }
            }
            // What its text held and was not understood, as it is written there.
            Label {
                objectName: "filedUnread"
                visible: card.view !== null && (card.view.unread || []).length > 0
                Layout.fillWidth: true
                text: card.view ? [card.sioul.text("invoice-file-unread")].concat(card.view.unread || []).join("\n") : ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: card.theme.muted
            }
            Label {
                objectName: "filedProblem"
                visible: card.problem !== ""
                Layout.fillWidth: true
                text: card.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: card.theme.warm
            }
            Flow {
                Layout.fillWidth: true
                spacing: 6

                Button {
                    objectName: "filedSave"
                    highlighted: true
                    enabled: card.unsaved || card.anyToCheck
                    text: card.sioul.text("ui-save")
                    onClicked: card.save(true)
                }
                Button {
                    objectName: "filedOpen"
                    visible: card.view !== null && card.view.original === "kept"
                    text: card.sioul.text("invoice-file-open")
                    icon.name: "document-open"
                    icon.color: card.theme.text
                    onClicked: card.openOriginal()
                }
                Button {
                    objectName: "filedPaid"
                    visible: card.view !== null && card.view.acts !== undefined && card.view.acts.paid
                    text: card.sioul.text("invoices-paid-ask")
                    onClicked: paidForm.now().askWhole(card.view)
                }
                Button {
                    objectName: "filedUnpaid"
                    visible: card.view !== null && card.view.acts !== undefined && card.view.acts.unpaid
                    flat: true
                    text: card.sioul.text("invoice-file-unpaid-ask")
                    onClicked: card.act("unpaid")
                }
                Button {
                    objectName: "filedDispute"
                    visible: card.view !== null && card.view.acts !== undefined && card.view.acts.disputed
                    flat: true
                    text: card.sioul.text(card.view && card.view.disputed ? "invoice-file-undispute-ask" : "invoice-file-dispute-ask")
                    onClicked: card.act("disputed", { on: !card.view.disputed })
                }
                Button {
                    objectName: "filedRemove"
                    flat: true
                    text: card.sioul.text("invoice-file-remove")
                    onClicked: card.remove(false)
                }
            }
            Label {
                objectName: "filedCheckHelp"
                visible: card.anyToCheck
                Layout.fillWidth: true
                text: card.sioul.text("invoice-file-check")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 12
                color: card.theme.muted
            }

            // Its client in Sioul: tied by you, or offered by the name it holds.
            Named {
                visible: card.view !== null && card.view.ties !== undefined && card.view.ties.clients
                theme: card.theme
                label: card.sioul.text("invoice-file-client")

                Repeater {
                    model: card.view && card.view.ties ? card.view.ties.client.items : []

                    delegate: RowLayout {
                        id: client

                        required property var modelData
                        readonly property bool offered: card.view.ties.client.tie === "offered"

                        Layout.fillWidth: true
                        spacing: 6

                        Label {
                            objectName: "filedClient"
                            Layout.fillWidth: true
                            Layout.maximumWidth: implicitWidth
                            text: client.offered ? card.sioul.textWith("invoice-file-client-offered", "name", client.modelData.name) : client.modelData.name
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: client.offered ? card.theme.muted : card.theme.text
                        }
                        Button {
                            objectName: "filedClientTie"
                            flat: true
                            text: card.sioul.text(client.offered ? "invoices-external-this-one" : "invoice-file-untie")
                            onClicked: card.act(client.offered ? "client" : "untie-client", { value: client.modelData.address })
                        }
                        // The answer beside the name, not at the far edge.
                        Item {
                            Layout.fillWidth: true
                        }
                    }
                }
                Button {
                    objectName: "filedClientChoose"
                    visible: card.view !== null && card.view.ties !== undefined && card.view.ties.client.tie !== "hand"
                    flat: true
                    text: card.sioul.text("invoice-file-client-choose")
                    onClicked: card.pickClient()
                }
            }
            Named {
                theme: card.theme
                label: card.sioul.text("invoice-file-project")

                RowLayout {
                    visible: card.view !== null && card.view.ties !== undefined && card.view.ties.project !== null
                    Layout.fillWidth: true
                    spacing: 6

                    Label {
                        objectName: "filedProject"
                        Layout.fillWidth: true
                        Layout.maximumWidth: implicitWidth
                        text: card.view && card.view.ties && card.view.ties.project ? card.view.ties.project.name : ""
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: card.theme.text
                    }
                    Button {
                        objectName: "filedProjectUntie"
                        flat: true
                        text: card.sioul.text("invoice-file-untie")
                        onClicked: card.act("untie-project", { value: card.view.ties.project.address })
                    }
                    Item {
                        Layout.fillWidth: true
                    }
                }
                Button {
                    objectName: "filedProjectChoose"
                    visible: card.view !== null && card.view.ties !== undefined && card.view.ties.project === null
                    flat: true
                    text: card.sioul.text("invoice-file-project-choose")
                    onClicked: card.pickProject()
                }
            }
        }
    }
    readonly property bool anyToCheck: card.view !== null && card.view.fields !== undefined && Object.keys(card.view.fields).some(f => card.toCheck(f))

    ClientPicker {
        id: clientPicker

        sioul: card.sioul
        theme: card.theme
        says: card.clientsAsk.known ? "" : card.sioul.text("download-client-reading")
        empty: card.clientsAsk.known ? card.sioul.text("clients-none") : ""
        onChosen: client => card.act("client", { value: client.id })
    }
    ConfirmDialog {
        id: removeAsk

        objectName: "filedRemoveAsk"
        sioul: card.sioul
        theme: card.theme
        onConfirmed: card.remove(true)
    }
    Later {
        id: projectPicker

        sourceComponent: Component {
            LinkPicker {
                sioul: card.sioul
                theme: card.theme
                chooseOnly: true
                onChosen: item => card.act("project", { value: item.uri })
            }
        }
    }
    Later {
        id: paidForm

        sourceComponent: Component {
            InvoicePaidDialog {
                sioul: card.sioul
                theme: card.theme
                onWholePaid: (day, means) => card.act("paid", { day: day, means: means })
            }
        }
    }
}
