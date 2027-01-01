// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A PDF form filled in Sioul (docs/pdf-forms.md): its pages beside its
// fields on a computer, its fields alone on a phone. Each field by its
// label and its kind: a text (on lines, in boxes of one letter), a date
// picked, a box to tick, buttons of a choice, a drop-down, a list; a field
// read-only shown, never changed; a required one marked. Then the
// signature: yours (or that of someone whose signature is kept), in a
// signature field of the form, or at a place of a page, dragged on a
// sketch of the page with its fields outlined. Then the copy: saved
// beside the original under a free name ("Form – filled.pdf"), or where
// "Save as…" says, never over the original; flattened on request. An XFA
// form says plainly that it cannot be filled here.
//
// Nothing is read or written on the window's thread (pdfforms.rs): the
// card opens at once, empty, and fills in when the form's answer comes;
// the signature's picture and the copy written come back the same way,
// each by its ticket (PdfForms' `answered`).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
// PdfView, on a phone: its file is in qml/android/, which only the module names.
import com.aurelienpierre.sioul

SafeDialog {
    id: card

    required property var sioul
    required property var theme
    required property var window
    // PDF forms and signatures (main.qml's PdfForms; a test's stand-in).
    property var forms: card.window && card.window.pdfForms ? card.window.pdfForms : null

    // The form's file: a path or a file's address (a dialog's on a phone).
    property string file: ""
    // The form as read (pdfforms.rs, `form_json`).
    property var form: ({ fields: [], pages: [], signers: [] })
    // The values changed here, by field name.
    property var values: ({})
    // What went wrong, said; where the copy went, said, with its address.
    property string problem: ""
    property string saved: ""
    property string savedUrl: ""
    // The signature: whether to sign, whose, and where ("field:<name>" or "place").
    property bool signing: false
    property string signer: "me"
    property string where: ""
    property int signPage: 1
    property real signX: 0
    property real signY: 0
    property real signWidth: 50
    readonly property bool wide: card.width >= 900
    readonly property var signatureFields: card.form.fields.filter(f => f.kind === "signature" && !f.read_only)
    // The signer's kept picture, as its answer came ("" for none, or not signing).
    property string signerPicture: ""
    // The tickets of what was asked of PdfForms and not answered yet (0: none).
    property int formTicket: 0
    property int signerTicket: 0
    property int saveTicket: 0
    // The form asked, not read yet: the card shows nothing of it until it comes.
    readonly property bool reading: card.formTicket !== 0
    // The copy asked, not written yet: Save waits for it.
    readonly property bool saving: card.saveTicket !== 0

    onSigningChanged: card.askSigner()
    onSignerChanged: card.askSigner()

    // Each answer by its ticket (pdfforms.rs): one that no longer waits is dropped.
    Connections {
        target: card.forms
        ignoreUnknownSignals: true

        function onAnswered(ticket, answer) {
            if (ticket === card.formTicket) {
                card.formTicket = 0
                card.took(answer)
            } else if (ticket === card.saveTicket) {
                card.saveTicket = 0
                card.saidSaved(answer)
            } else if (ticket === card.signerTicket) {
                card.signerTicket = 0
                card.signerPicture = answer || ""
            }
        }
    }

    // A form to fill: asked, the card open at once and filled in when it comes; or chosen first when none is given.
    function begin(file) {
        card.problem = ""
        card.saved = ""
        card.savedUrl = ""
        if (!file) {
            picker.open()
            return
        }
        card.file = file
        card.values = {}
        card.signing = false
        card.saveTicket = 0
        card.form = { fields: [], pages: [], signers: [], fillable: false }
        card.formTicket = card.forms ? card.forms.form(file) : 0
        card.open()
    }

    // The form's answer: its fields, its signers, where to sign first.
    function took(answer) {
        const read = JSON.parse(answer || "{}")
        card.form = read.error ? { fields: [], pages: [], signers: [], fillable: false } : read
        card.problem = read.error || ""
        card.signer = (card.form.signers || []).length > 0 ? card.form.signers[0].id : "me"
        card.where = card.signatureFields.length > 0 ? "field:" + card.signatureFields[0].name : "place"
        // At a place: the last page, its bottom right, 50 mm wide.
        const pages = card.form.pages || []
        card.signPage = Math.max(1, pages.length)
        const last = pages.length > 0 ? pages[pages.length - 1] : { width: 210, height: 297 }
        card.signWidth = 50
        card.signX = Math.max(0, last.width - 75)
        card.signY = Math.max(0, last.height - 55)
    }

    // The signer's picture asked again (signing, or whose, changed).
    function askSigner() {
        if (!card.signing || !card.forms) {
            card.signerTicket = 0
            card.signerPicture = ""
            return
        }
        card.signerTicket = card.forms.signatureOf(card.signer)
    }

    // A field's value changed here.
    function set(name, value) {
        const next = Object.assign({}, card.values)
        next[name] = value
        card.values = next
    }

    // The value shown for a field: changed here, else the form's.
    function valueOf(field) {
        return card.values[field.name] !== undefined ? card.values[field.name] : (field.multiple ? field.values : field.value)
    }

    // Where to sign, as the backend takes it; "" when not signing.
    function signature() {
        if (!card.signing)
            return ""
        if (card.where.startsWith("field:"))
            return JSON.stringify({ person: card.signer, field: card.where.slice(6) })
        return JSON.stringify({ person: card.signer, page: card.signPage, x: card.signX, y: card.signY, width: card.signWidth })
    }

    // The copy written: beside the original ("" target), or where Save as said.
    function save(target) {
        if (!card.forms || card.saving || card.reading)
            return
        card.saveTicket = card.forms.fill(card.file, JSON.stringify(card.values), card.signature(), flattenBox.checked, target || "")
    }

    // The copy's answer: where it went, or what went wrong.
    function saidSaved(text) {
        const answer = JSON.parse(text || "{}")
        if (answer.error) {
            card.problem = answer.error
            card.saved = ""
            return
        }
        card.problem = ""
        card.saved = card.sioul.textArgs("pdf-form-saved", JSON.stringify({ name: answer.name || answer.copy || "" }))
        card.savedUrl = answer.url || ""
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(1200, (parent ? card.roomWidth : 1200) - 2 * card.theme.gap)
    height: Math.min(900, (parent ? card.roomHeight : 900) - 2 * card.theme.gap)
    title: card.form.name ? card.sioul.textArgs("pdf-form-title", JSON.stringify({ name: card.theme.plain(card.form.name) })) : card.sioul.text("pdf-form-fill")

    contentItem: GridLayout {
        columns: card.wide ? 2 : 1
        columnSpacing: 12
        rowSpacing: 8

        // The pages, as they are now, on a computer.
        Loader {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredWidth: card.width * 0.48
            visible: card.wide && card.file !== ""
            active: card.wide && card.file !== "" && card.opened
            sourceComponent: PdfView {
                // A file sealed in Sioul's folders (a paper's) shown through a copy in clear, as it opens elsewhere.
                readonly property string address: card.file.indexOf(":") > 1 ? card.file : card.theme.fileUrl(card.file)
                source: typeof card.sioul.openableUrl === "function" ? card.sioul.openableUrl(address) : address
                sioul: card.sioul
                theme: card.theme
                window: card.window
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 8

            ScrollView {
                id: scroll

                Layout.fillWidth: true
                Layout.fillHeight: true
                contentWidth: availableWidth
                clip: true

                ColumnLayout {
                    width: scroll.availableWidth
                    spacing: 8

                    Label {
                        objectName: "pdfFormXfa"
                        visible: (card.form.xfa || "") !== ""
                        Layout.fillWidth: true
                        text: card.form.xfa || ""
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: card.form.fillable === false ? card.theme.warm : card.theme.muted
                    }

                    // The fields, in the order of the pages.
                    Label {
                        visible: (card.form.fields || []).length > 0
                        text: card.sioul.text("pdf-form-section-fields")
                        font.pixelSize: 15
                        font.weight: Font.DemiBold
                        color: card.theme.accent
                    }
                    KeptRows {
                        id: fieldRows

                        keyOf: field => field.name
                        list: (card.form.fields || []).filter(f => f.kind !== "signature" && f.kind !== "button" && f.kind !== "file")

                        delegate: ColumnLayout {
                            id: row

                            required property int rowKey
                            readonly property var modelData: fieldRows.entry(row.rowKey)
                            readonly property var field: modelData
                            readonly property var shown: card.valueOf(modelData)

                            objectName: "pdfField:" + modelData.name
                            Layout.fillWidth: true
                            spacing: 2

                            Label {
                                Layout.fillWidth: true
                                text: row.field.label + (row.field.required ? " *" : "")
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                color: card.theme.text
                                font.weight: Font.DemiBold
                            }
                            Label {
                                Layout.fillWidth: true
                                visible: row.field.label !== row.field.name || row.field.max_len > 0
                                text: row.field.kind_said + (row.field.max_len > 0 ? " · " + card.sioul.textArgs("pdf-form-at-most", JSON.stringify({ count: row.field.max_len })) : "")
                                textFormat: Text.PlainText
                                font.pixelSize: 12
                                color: card.theme.muted
                            }
                            // Read-only: shown as it is.
                            Label {
                                visible: row.field.read_only
                                Layout.fillWidth: true
                                text: (row.field.value || "—") + "  · " + card.sioul.text("pdf-form-read-only-mark")
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                color: card.theme.muted
                            }
                            TextField {
                                objectName: "pdfText:" + row.field.name
                                visible: !row.field.read_only && (row.field.kind === "text" || row.field.kind === "password") && !row.field.multiline
                                Layout.fillWidth: true
                                text: row.shown || ""
                                echoMode: row.field.kind === "password" ? TextInput.Password : TextInput.Normal
                                maximumLength: row.field.max_len > 0 ? row.field.max_len : 32767
                                onTextEdited: card.set(row.field.name, text)
                            }
                            TextArea {
                                objectName: "pdfLines:" + row.field.name
                                visible: !row.field.read_only && row.field.kind === "text" && row.field.multiline
                                Layout.fillWidth: true
                                Layout.preferredHeight: Math.max(implicitHeight, 72)
                                text: row.shown || ""
                                wrapMode: TextEdit.Wrap
                                onTextChanged: {
                                    if (activeFocus)
                                        card.set(row.field.name, text)
                                }
                            }
                            DateField {
                                objectName: "pdfDate:" + row.field.name
                                visible: !row.field.read_only && row.field.kind === "date"
                                theme: card.theme
                                sioul: card.sioul
                                locale: card.window && card.window.sioulLocale ? card.window.sioulLocale : Qt.locale()
                                pickLabel: card.sioul.text("event-pick-day")
                                onDateChanged: {
                                    if (visible && date !== "")
                                        card.set(row.field.name, date)
                                }
                            }
                            CheckBox {
                                objectName: "pdfCheck:" + row.field.name
                                visible: !row.field.read_only && row.field.kind === "check"
                                checked: row.shown === true || (typeof row.shown === "string" && row.shown !== "")
                                text: card.theme.plain(row.field.label)
                                onToggled: card.set(row.field.name, checked)
                            }
                            Repeater {
                                model: !row.field.read_only && (row.field.kind === "radio" || (row.field.kind === "list" && !row.field.multiple)) ? row.field.options : []

                                delegate: RadioButton {
                                    required property var modelData

                                    objectName: "pdfChoice:" + row.field.name + ":" + modelData.value
                                    text: card.theme.plain(modelData.label)
                                    checked: row.shown === modelData.value
                                    onToggled: card.set(row.field.name, modelData.value)
                                }
                            }
                            Repeater {
                                model: !row.field.read_only && row.field.kind === "list" && row.field.multiple ? row.field.options : []

                                delegate: CheckBox {
                                    required property var modelData

                                    objectName: "pdfMany:" + row.field.name + ":" + modelData.value
                                    text: card.theme.plain(modelData.label)
                                    checked: (row.shown || []).indexOf(modelData.value) >= 0
                                    onToggled: {
                                        const now = (row.shown || []).filter(v => v !== modelData.value)
                                        card.set(row.field.name, checked ? now.concat([modelData.value]) : now)
                                    }
                                }
                            }
                            PlainComboBox {
                                id: choice

                                objectName: "pdfDropDown:" + row.field.name
                                visible: !row.field.read_only && row.field.kind === "choice"
                                Layout.fillWidth: true
                                editable: row.field.editable
                                model: [""].concat((row.field.options || []).map(o => card.theme.plain(o.label)))
                                currentIndex: Math.max(0, (row.field.options || []).findIndex(o => o.value === row.shown) + 1)
                                onActivated: index => card.set(row.field.name, index === 0 ? "" : row.field.options[index - 1].value)
                                onAccepted: card.set(row.field.name, editText)
                            }
                        }
                    }

                    // The signature.
                    Label {
                        Layout.topMargin: 6
                        visible: card.form.fillable !== false
                        text: card.sioul.text("pdf-form-section-signature")
                        font.pixelSize: 15
                        font.weight: Font.DemiBold
                        color: card.theme.accent
                    }
                    Label {
                        objectName: "pdfNoSignature"
                        visible: card.form.fillable !== false && (card.form.signers || []).length === 0
                        Layout.fillWidth: true
                        text: card.sioul.text("pdf-form-no-signature-kept")
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: card.theme.muted
                    }
                    CheckBox {
                        id: signBox

                        objectName: "pdfSign"
                        visible: card.form.fillable !== false && (card.form.signers || []).length > 0
                        checked: card.signing
                        text: card.sioul.text("pdf-form-sign")
                        onToggled: card.signing = checked
                    }
                    PlainComboBox {
                        objectName: "pdfSigner"
                        visible: card.signing && (card.form.signers || []).length > 1
                        Layout.fillWidth: true
                        model: (card.form.signers || []).map(s => card.theme.plain(s.name))
                        currentIndex: Math.max(0, (card.form.signers || []).findIndex(s => s.id === card.signer))
                        onActivated: index => card.signer = card.form.signers[index].id
                    }
                    PlainComboBox {
                        objectName: "pdfSignWhere"
                        visible: card.signing
                        Layout.fillWidth: true
                        readonly property var places: card.signatureFields.map(f => "field:" + f.name).concat(["place"])
                        model: card.signatureFields.map(f => card.theme.plain(card.sioul.textArgs("pdf-form-sign-in-field", JSON.stringify({ name: f.label })))).concat([card.sioul.text("pdf-form-sign-at-place")])
                        currentIndex: Math.max(0, places.indexOf(card.where))
                        onActivated: index => card.where = places[index]
                    }
                    // At a place: the page's sketch, its fields outlined, the signature dragged where it goes.
                    RowLayout {
                        visible: card.signing && card.where === "place"
                        spacing: 8

                        Label {
                            text: card.sioul.text("pdf-form-page")
                            color: card.theme.muted
                        }
                        SpinBox {
                            objectName: "pdfSignPage"
                            from: 1
                            to: Math.max(1, (card.form.pages || []).length)
                            value: card.signPage
                            onValueModified: card.signPage = value
                        }
                        Label {
                            text: card.sioul.text("pdf-form-width")
                            color: card.theme.muted
                        }
                        SpinBox {
                            objectName: "pdfSignWidth"
                            from: 15
                            to: 150
                            value: card.signWidth
                            onValueModified: card.signWidth = value
                        }
                    }
                    Rectangle {
                        id: sketch

                        objectName: "pdfSketch"
                        readonly property var page: (card.form.pages || [])[card.signPage - 1] || { width: 210, height: 297 }
                        readonly property real perMm: width / page.width

                        visible: card.signing && card.where === "place"
                        Layout.preferredWidth: Math.min(260, scroll.availableWidth)
                        Layout.preferredHeight: Layout.preferredWidth * page.height / page.width
                        color: "#fbfbf8"
                        border.color: card.theme.muted

                        Repeater {
                            model: (card.form.fields || []).reduce((all, f) => all.concat((f.places || []).filter(p => p.page === card.signPage)), []) // no flatMap: Qt's JavaScript engine has none

                            delegate: Rectangle {
                                required property var modelData

                                x: modelData.x * sketch.perMm
                                y: modelData.y * sketch.perMm
                                width: Math.max(2, modelData.width * sketch.perMm)
                                height: Math.max(2, modelData.height * sketch.perMm)
                                color: "transparent"
                                border.color: "#9aa7c0"
                            }
                        }
                        Image {
                            id: mark

                            objectName: "pdfSignMark"
                            source: card.signerPicture
                            x: card.signX * sketch.perMm
                            y: card.signY * sketch.perMm
                            width: card.signWidth * sketch.perMm
                            height: implicitWidth > 0 ? width * implicitHeight / implicitWidth : width / 3
                            fillMode: Image.PreserveAspectFit

                            Rectangle {
                                anchors.fill: parent
                                color: "transparent"
                                border.color: card.theme.accent
                            }
                            MouseArea {
                                anchors.fill: parent
                                drag.target: mark
                                drag.minimumX: 0
                                drag.minimumY: 0
                                drag.maximumX: sketch.width - mark.width
                                drag.maximumY: sketch.height - mark.height
                                onReleased: {
                                    card.signX = Math.round(mark.x / sketch.perMm)
                                    card.signY = Math.round(mark.y / sketch.perMm)
                                }
                            }
                        }
                    }
                    Label {
                        visible: card.signing
                        Layout.fillWidth: true
                        text: card.sioul.text("signature-not-legal")
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font.pixelSize: 12
                        color: card.theme.muted
                    }

                    // The copy.
                    Label {
                        Layout.topMargin: 6
                        visible: card.form.fillable !== false
                        text: card.sioul.text("pdf-form-section-copy")
                        font.pixelSize: 15
                        font.weight: Font.DemiBold
                        color: card.theme.accent
                    }
                    WrapCheckBox {
                        id: flattenBox

                        objectName: "pdfFlatten"
                        Layout.fillWidth: true
                        visible: card.form.fillable !== false
                        text: card.sioul.text("pdf-form-flatten")
                    }
                    Label {
                        visible: card.form.fillable !== false && card.form.beside === true
                        Layout.fillWidth: true
                        text: card.sioul.textArgs("pdf-form-copy-beside", JSON.stringify({ name: card.form.copy_name || "" }))
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: card.theme.muted
                    }
                }
            }

            Label {
                objectName: "pdfFormProblem"
                visible: card.problem !== ""
                Layout.fillWidth: true
                text: card.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: card.theme.warm
            }
            RowLayout {
                visible: card.saved !== ""
                Layout.fillWidth: true
                spacing: 8

                Label {
                    objectName: "pdfFormSaved"
                    Layout.fillWidth: true
                    text: card.saved
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: card.theme.text
                }
                Button {
                    visible: card.savedUrl !== ""
                    text: card.sioul.text("ui-open")
                    onClicked: card.window.openFile(card.savedUrl)
                }
            }
            DialogFoot {
                objectName: "pdfFormFoot"
                Layout.fillWidth: true
                padding: 0
                sioul: card.sioul
                theme: card.theme
                cancelText: card.sioul.text(card.saved !== "" ? "ui-close" : "ui-cancel")
                mainName: "pdfSave"
                mainText: card.form.fillable !== false && card.form.beside === true ? card.sioul.text("pdf-form-save") : ""
                mainEnabled: !card.saving
                finishes: false
                onAccepted: card.save("")
                onRejected: card.close()

                Button {
                    objectName: "pdfSaveAs"
                    visible: card.form.fillable !== false
                    enabled: !card.saving
                    text: card.sioul.text("pdf-form-save-as")
                    onClicked: saver.open()
                }
            }
        }
    }

    FileDialog {
        id: picker

        fileMode: FileDialog.OpenFile
        nameFilters: ["PDF (*.pdf)"]
        onAccepted: card.begin(picker.selectedFile.toString())
    }

    FileDialog {
        id: saver

        fileMode: FileDialog.SaveFile
        nameFilters: ["PDF (*.pdf)"]
        defaultSuffix: "pdf"
        onAccepted: card.save(saver.selectedFile.toString())
    }
}
