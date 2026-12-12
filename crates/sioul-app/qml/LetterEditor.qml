// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The letters' editor (docs/letters.md, "The editor in the window"): a
// written letter's header as a form in four headed sections (To, From,
// Letter, Page) or as the text it is, and its body as Markdown; beside it
// on a computer, under a "Page" tab on a phone, the page rendered shortly
// after the typing stops, and the remarks, one line each. The page is
// rendered into the cache (writing.rs, `preview`): nothing is written in the
// letters' folder until the editor leaves the letter, exports it, or marks
// it as sent. A sent letter shows read-only: it stays as it left.
//
// Nothing asks to confirm or review; a remark is a line of text, with no
// count and no badge. No letter or digit key is a shortcut.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: editor

    // Sioul's backend (backend.rs), or a test's stand-in.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The window (main.qml), for the PDF viewer's links.
    property var window: null

    // The letter: its id ("" until a new one is first saved), its source as it stands.
    property string letterId: ""
    property string source: ""
    property string letterState: "draft"
    property string pdf: ""
    // The folder of the person's own a new letter is made in ("" for none).
    property string folder: ""
    // What the form shows, and the body.
    property var fields: ({})
    property string body: ""
    // The header shown as the text it is, rather than as the form.
    property bool textMode: false
    // What went wrong last (a header that does not read, a save refused), said in one line.
    property string problem: ""
    property var remarks: []
    // The page rendered last, in the cache.
    property string preview: ""
    property bool dirty: false
    // On a phone: the page shown rather than the form.
    property bool showPage: false
    // The cards found for the recipient's field.
    property var found: []
    property var usual: ({ openings: [], closings: [], envelopes: [] })

    readonly property bool wide: editor.width >= 860
    readonly property bool frozen: editor.letterState !== "draft"
    readonly property string pageShown: editor.frozen ? editor.pdf : editor.preview
    // The "Mark as sent" card, for a test to fill.
    readonly property alias sentForm: sentDialog

    // Said when a letter was saved, so that the page lists it.
    signal saved(string id)

    parent: Overlay.overlay
    modal: true
    width: editor.roomWidth - 2 * editor.safeGap
    height: editor.roomHeight - 2 * editor.safeGap
    padding: editor.theme.gap
    closePolicy: Popup.CloseOnEscape
    title: editor.fields.to_name ? editor.sioul.textWith("letter-editor-title", "to", editor.fields.to_name) : editor.sioul.text("letter-editor-title-new")

    // A letter of the list opened: its source read, its page rendered.
    function openLetter(id) {
        const shown = JSON.parse(editor.sioul.letterOpen(id))
        editor.letterId = id
        editor.letterState = shown.state || "draft"
        editor.pdf = shown.pdf || ""
        editor.problem = shown.error || ""
        editor.load(shown.source || "")
        editor.dirty = false
        editor.open()
    }

    // A new letter, its fields given or none, its body given or empty.
    function newLetter(given, folder, body) {
        editor.letterId = ""
        editor.letterState = "draft"
        editor.pdf = ""
        editor.folder = folder || ""
        editor.problem = ""
        editor.load(editor.sioul.letterCompose("", JSON.stringify(given || {}), body || ""))
        editor.dirty = true
        editor.open()
    }

    // "Write again from this one": a new draft with the same header and body; this one kept as it is.
    function copyLetter() {
        if (!editor.save())
            return
        const fields = Object.assign({}, editor.fields)
        delete fields.id
        delete fields.date
        editor.saved(editor.letterId)
        editor.newLetter(fields, "", editor.body)
    }

    function load(text) {
        editor.source = text
        const read = JSON.parse(editor.sioul.letterFields(text))
        if (read.error !== "") {
            editor.problem = editor.sioul.textWith("letter-editor-unread", "line", String(read.line)) + " " + read.error
            editor.textMode = true
        } else {
            editor.fields = read.fields
            editor.body = read.body
            editor.textMode = false
        }
        editor.usual = JSON.parse(editor.sioul.letterUsual(editor.fields.format || ""))
        editor.render()
    }

    // One field of the form changed: the source written again over itself.
    function setField(key, value) {
        if (editor.frozen)
            return
        const changed = Object.assign({}, editor.fields)
        changed[key] = value
        editor.fields = changed
        editor.source = editor.sioul.letterCompose(editor.source, JSON.stringify(changed), editor.body)
        editor.dirty = true
        if (key === "format")
            editor.usual = JSON.parse(editor.sioul.letterUsual(value))
        renderTimer.restart()
    }

    function setBody(text) {
        if (editor.frozen || text === editor.body)
            return
        editor.body = text
        editor.source = editor.sioul.letterCompose(editor.source, JSON.stringify(editor.fields), text)
        editor.dirty = true
        renderTimer.restart()
    }

    // The whole source typed as text.
    function setSource(text) {
        if (editor.frozen || text === editor.source)
            return
        editor.source = text
        editor.dirty = true
        renderTimer.restart()
    }

    // Back to the form from the text: only when the header reads.
    function showForm() {
        const read = JSON.parse(editor.sioul.letterFields(editor.source))
        if (read.error !== "") {
            editor.problem = editor.sioul.textWith("letter-editor-unread", "line", String(read.line)) + " " + read.error
            return false
        }
        editor.fields = read.fields
        editor.body = read.body
        editor.problem = ""
        editor.textMode = false
        return true
    }

    function render() {
        if (editor.frozen) {
            editor.remarks = []
            return
        }
        const made = JSON.parse(editor.sioul.letterPreview(editor.source))
        editor.preview = made.pdf || ""
        editor.remarks = made.remarks || []
        if (made.error !== "")
            editor.problem = made.error
        else if (!editor.textMode)
            editor.problem = ""
    }

    // The draft written: its source and its PDF in the letters' folder.
    function save() {
        if (editor.frozen || !editor.dirty)
            return true
        const done = JSON.parse(editor.sioul.letterSave(editor.letterId, editor.source, editor.folder))
        if (done.error !== "") {
            editor.problem = done.error
            return false
        }
        editor.letterId = done.id
        editor.pdf = done.pdf
        editor.dirty = false
        editor.saved(done.id)
        return true
    }

    // Export: saved, then the PDF opened in the system's reader, to print it or keep a copy.
    function exportPdf() {
        if (!editor.save() || editor.pdf === "")
            return
        Qt.openUrlExternally(editor.theme.fileUrl(editor.pdf))
    }

    function openFolder() {
        if (editor.pdf !== "")
            Qt.openUrlExternally(editor.theme.fileUrl(editor.pdf.replace(/[\\/][^\\/]*$/, "")))
    }

    // La Poste's page for an online registered letter, and the PDF's folder to drop it from.
    function sendOnline() {
        if (!editor.save())
            return
        Qt.openUrlExternally(editor.sioul.letterLaPoste())
        editor.openFolder()
    }

    function backToDraft() {
        const wrong = editor.sioul.letterBackToDraft(editor.letterId)
        if (wrong !== "") {
            editor.problem = wrong
            return
        }
        editor.saved(editor.letterId)
        editor.openLetter(editor.letterId)
    }

    // A card picked for the recipient: its name and address written out in the letter.
    function pick(card) {
        const changed = Object.assign({}, editor.fields, { to_name: card.name, to_address: card.address, to_contact: card.contact })
        editor.fields = changed
        editor.source = editor.sioul.letterCompose(editor.source, JSON.stringify(changed), editor.body)
        editor.found = []
        editor.dirty = true
        renderTimer.restart()
    }

    onClosed: editor.save()

    Timer {
        id: renderTimer

        interval: 300
        onTriggered: editor.render()
    }

    // One field of the form: its label, then a line or several. Given the
    // editor (`host`): an inline component does not see this file's ids.
    component Field: ColumnLayout {
        id: field

        required property var host
        required property string key
        required property string label
        property bool several: false
        property string hint: ""

        Layout.fillWidth: true
        spacing: field.host.theme.labelGap

        Label {
            Layout.fillWidth: true
            text: field.label
            color: field.host.theme.muted
            wrapMode: Text.Wrap
        }
        TextField {
            visible: !field.several
            objectName: "letterField_" + field.key
            Layout.fillWidth: true
            enabled: !field.host.frozen
            placeholderText: field.hint
            text: field.host.fields[field.key] !== undefined ? String(field.host.fields[field.key]) : ""
            onTextEdited: field.host.setField(field.key, text)
        }
        TextArea {
            visible: field.several
            objectName: "letterArea_" + field.key
            Layout.fillWidth: true
            Layout.preferredHeight: Math.max(implicitHeight, 3 * font.pixelSize * 1.6)
            enabled: !field.host.frozen
            wrapMode: TextEdit.Wrap
            placeholderText: field.hint
            text: field.host.fields[field.key] !== undefined ? String(field.host.fields[field.key]) : ""
            onTextChanged: if (activeFocus)
                field.host.setField(field.key, text)
        }
    }

    // A section's heading, as a modal card's.
    component Heading: Label {
        required property var host

        Layout.fillWidth: true
        Layout.topMargin: host.theme.sectionGap
        font.bold: true
        wrapMode: Text.Wrap
    }

    // Its title, then its actions on as many lines as the width takes (a phone's narrow screen).
    header: Pane {
        padding: editor.theme.gap

        ColumnLayout {
            anchors.left: parent.left
            anchors.right: parent.right
            spacing: editor.theme.rowGap

            Label {
                Layout.fillWidth: true
                text: editor.title
                font.bold: true
                elide: Text.ElideRight
            }
            Flow {
                objectName: "letterActions"
                Layout.fillWidth: true
                spacing: editor.theme.rowGap

                Button {
                    objectName: "letterExport"
                    text: editor.sioul.text("letter-editor-export")
                    onClicked: editor.frozen ? Qt.openUrlExternally(editor.theme.fileUrl(editor.pdf)) : editor.exportPdf()
                }
                Button {
                    objectName: "letterMarkSent"
                    visible: !editor.frozen
                    text: editor.sioul.text("letter-editor-mark-sent")
                    onClicked: {
                        if (editor.save())
                            sentDialog.open()
                    }
                }
                Button {
                    objectName: "letterBackToDraft"
                    visible: editor.frozen
                    flat: true
                    text: editor.sioul.text("letter-editor-back-to-draft")
                    onClicked: editor.backToDraft()
                }
                Button {
                    id: moreButton

                    objectName: "letterMore"
                    flat: true
                    text: editor.sioul.text("letter-editor-more")
                    onClicked: moreMenu.open()

                    Menu {
                        id: moreMenu

                        y: moreButton.height

                        MenuItem {
                            text: editor.sioul.text("letter-editor-la-poste")
                            onTriggered: editor.sendOnline()
                        }
                        MenuItem {
                            enabled: editor.pdf !== ""
                            text: editor.sioul.text("letter-editor-open-folder")
                            onTriggered: editor.openFolder()
                        }
                        MenuItem {
                            objectName: "letterCopy"
                            text: editor.sioul.text("letter-editor-copy")
                            onTriggered: editor.copyLetter()
                        }
                    }
                }
                Button {
                    objectName: "letterClose"
                    flat: true
                    text: editor.sioul.text("letter-editor-close")
                    onClicked: editor.close()
                }
            }
        }
    }

    contentItem: ColumnLayout {
        spacing: editor.theme.rowGap

        // A phone: the form or the page, one at a time.
        TabBar {
            objectName: "letterTabs"
            visible: !editor.wide
            Layout.fillWidth: true
            currentIndex: editor.showPage ? 1 : 0
            onCurrentIndexChanged: editor.showPage = currentIndex === 1

            TabButton {
                text: editor.sioul.text("letter-editor-write")
            }
            TabButton {
                text: editor.sioul.text("letter-editor-page")
            }
        }

        Label {
            objectName: "letterProblem"
            visible: editor.problem !== ""
            Layout.fillWidth: true
            text: editor.problem
            color: editor.theme.warm
            wrapMode: Text.Wrap
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: editor.theme.gap

            // The letter: the header as a form or as text, then the body.
            ScrollView {
                id: writePane

                objectName: "letterWrite"
                visible: editor.wide || !editor.showPage
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredWidth: editor.wide ? editor.width * 0.48 : editor.width
                contentWidth: availableWidth

                ColumnLayout {
                    width: writePane.availableWidth
                    spacing: editor.theme.rowGap

                    Label {
                        visible: editor.frozen
                        Layout.fillWidth: true
                        text: editor.sioul.text("letter-editor-frozen")
                        color: editor.theme.muted
                        wrapMode: Text.Wrap
                    }
                    Switch {
                        objectName: "letterAsText"
                        text: editor.sioul.text("letter-editor-as-text")
                        checked: editor.textMode
                        onToggled: {
                            if (checked)
                                editor.textMode = true
                            else if (!editor.showForm())
                                checked = true
                        }
                    }

                    // The whole source, header and body, as text.
                    TextArea {
                        objectName: "letterSource"
                        visible: editor.textMode
                        Layout.fillWidth: true
                        enabled: !editor.frozen
                        wrapMode: TextEdit.Wrap
                        font.family: "monospace"
                        text: editor.source
                        onTextChanged: if (activeFocus)
                            editor.setSource(text)
                    }

                    ColumnLayout {
                        visible: !editor.textMode
                        Layout.fillWidth: true
                        spacing: editor.theme.rowGap

                        Heading {

                            host: editor
                            text: editor.sioul.text("letter-editor-to")
                        }
                        TextField {
                            objectName: "letterSearch"
                            visible: !editor.frozen
                            Layout.fillWidth: true
                            placeholderText: editor.sioul.text("letter-editor-search")
                            onTextEdited: editor.found = JSON.parse(editor.sioul.letterRecipients(text))
                        }
                        Repeater {
                            model: editor.found

                            delegate: Button {
                                required property var modelData

                                Layout.fillWidth: true
                                flat: true
                                text: editor.theme.plain(modelData.label)
                                onClicked: editor.pick(modelData)
                            }
                        }
                        Field {
                            host: editor
                            key: "to_name"
                            label: editor.sioul.text("letter-editor-name")
                        }
                        Field {
                            host: editor
                            key: "to_attention"
                            label: editor.sioul.text("letter-editor-attention")
                        }
                        Field {
                            host: editor
                            key: "to_address"
                            label: editor.sioul.text("letter-editor-address")
                            several: true
                        }

                        Heading {

                            host: editor
                            text: editor.sioul.text("letter-editor-from")
                        }
                        Label {
                            Layout.fillWidth: true
                            text: editor.sioul.text("letter-editor-from-help")
                            color: editor.theme.muted
                            wrapMode: Text.Wrap
                        }
                        Field {
                            host: editor
                            key: "from_name"
                            label: editor.sioul.text("letter-editor-name")
                        }
                        Field {
                            host: editor
                            key: "from_address"
                            label: editor.sioul.text("letter-editor-address")
                            several: true
                        }

                        Heading {

                            host: editor
                            text: editor.sioul.text("letter-editor-letter")
                        }
                        Field {
                            host: editor
                            key: "subject"
                            label: editor.sioul.text("letter-editor-subject")
                        }
                        Field {
                            host: editor
                            key: "place"
                            label: editor.sioul.text("letter-editor-place")
                        }
                        Field {
                            host: editor
                            key: "date"
                            label: editor.sioul.text("letter-editor-date")
                            hint: editor.sioul.text("letter-editor-date-hint")
                        }
                        Field {
                            host: editor
                            key: "our_ref"
                            label: editor.sioul.text("letter-editor-our-ref")
                        }
                        Field {
                            host: editor
                            key: "your_ref"
                            label: editor.sioul.text("letter-editor-your-ref")
                        }
                        Label {
                            Layout.fillWidth: true
                            text: editor.sioul.text("letter-editor-opening")
                            color: editor.theme.muted
                        }
                        ComboBox {
                            objectName: "letterOpening"
                            Layout.fillWidth: true
                            enabled: !editor.frozen
                            editable: true
                            model: editor.usual.openings
                            editText: editor.fields.opening || ""
                            onActivated: editor.setField("opening", currentText)
                            onAccepted: editor.setField("opening", editText)
                        }
                        Label {
                            Layout.fillWidth: true
                            text: editor.sioul.text("letter-editor-closing")
                            color: editor.theme.muted
                        }
                        ComboBox {
                            objectName: "letterClosing"
                            Layout.fillWidth: true
                            enabled: !editor.frozen
                            editable: true
                            model: editor.usual.closings
                            editText: editor.fields.closing || ""
                            onActivated: editor.setField("closing", currentText)
                            onAccepted: editor.setField("closing", editText)
                        }
                        Field {
                            host: editor
                            key: "signature"
                            label: editor.sioul.text("letter-editor-signature")
                            several: true
                        }
                        CheckBox {
                            objectName: "letterRegistered"
                            enabled: !editor.frozen
                            text: editor.sioul.text("letter-editor-registered")
                            checked: editor.fields.registered === true
                            onToggled: editor.setField("registered", checked)
                        }
                        Field {
                            host: editor
                            key: "enclosures"
                            label: editor.sioul.text("letter-editor-enclosures")
                            several: true
                        }
                        Field {
                            host: editor
                            key: "cc"
                            label: editor.sioul.text("letter-editor-cc")
                            several: true
                        }
                        Field {
                            host: editor
                            key: "ps"
                            label: editor.sioul.text("letter-editor-ps")
                            several: true
                        }

                        Heading {

                            host: editor
                            text: editor.sioul.text("letter-editor-page-section")
                        }
                        Label {
                            Layout.fillWidth: true
                            text: editor.sioul.text("letter-editor-format")
                            color: editor.theme.muted
                        }
                        ComboBox {
                            objectName: "letterFormat"
                            Layout.fillWidth: true
                            enabled: !editor.frozen
                            textRole: "label"
                            valueRole: "id"
                            model: [{ id: "", label: editor.sioul.text("letter-editor-default") }, { id: "fr", label: editor.sioul.text("letter-editor-format-fr") }, { id: "us", label: editor.sioul.text("letter-editor-format-us") }]
                            currentIndex: Math.max(0, ["", "fr", "us"].indexOf(editor.fields.format || ""))
                            onActivated: editor.setField("format", currentValue)
                        }
                        Label {
                            Layout.fillWidth: true
                            text: editor.sioul.text("letter-editor-envelope")
                            color: editor.theme.muted
                        }
                        ComboBox {
                            id: envelopeBox

                            readonly property var choices: [{ id: "", name: editor.sioul.text("letter-editor-default") }].concat(editor.usual.envelopes || []).concat([{ id: "none", name: editor.sioul.text("letter-editor-envelope-none") }])

                            objectName: "letterEnvelope"
                            Layout.fillWidth: true
                            enabled: !editor.frozen
                            textRole: "name"
                            valueRole: "id"
                            model: envelopeBox.choices
                            currentIndex: Math.max(0, envelopeBox.choices.findIndex(e => e.id === (editor.fields.envelope || "")))
                            onActivated: editor.setField("envelope", currentValue)
                        }
                        Label {
                            Layout.fillWidth: true
                            text: editor.sioul.text("letter-editor-size")
                            color: editor.theme.muted
                        }
                        SpinBox {
                            objectName: "letterSize"
                            enabled: !editor.frozen
                            from: 8
                            to: 12
                            value: editor.fields.font_size >= 8 ? editor.fields.font_size : 11
                            onValueModified: editor.setField("font_size", value)
                        }

                        Heading {

                            host: editor
                            text: editor.sioul.text("letter-editor-body")
                        }
                        TextArea {
                            objectName: "letterBody"
                            Layout.fillWidth: true
                            Layout.preferredHeight: Math.max(implicitHeight, 12 * font.pixelSize * 1.6)
                            enabled: !editor.frozen
                            wrapMode: TextEdit.Wrap
                            placeholderText: editor.sioul.text("letter-editor-body-hint")
                            text: editor.body
                            onTextChanged: if (activeFocus)
                                editor.setBody(text)
                        }
                    }
                }
            }

            // The page, and the remarks under it.
            ColumnLayout {
                objectName: "letterPage"
                visible: editor.wide || editor.showPage
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredWidth: editor.wide ? editor.width * 0.48 : editor.width
                spacing: editor.theme.rowGap

                Loader {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    active: editor.pageShown !== ""
                    sourceComponent: PdfView {
                        source: editor.theme.fileUrl(editor.pageShown)
                        sioul: editor.sioul
                        theme: editor.theme
                        window: editor.window
                    }
                }
                Button {
                    objectName: "letterOpenPdf"
                    visible: editor.pageShown !== ""
                    flat: true
                    text: editor.sioul.text("letter-editor-open-pdf")
                    onClicked: Qt.openUrlExternally(editor.theme.fileUrl(editor.pageShown))
                }
                Repeater {
                    model: editor.remarks

                    delegate: Label {
                        required property string modelData

                        Layout.fillWidth: true
                        text: modelData
                        wrapMode: Text.Wrap
                    }
                }
            }
        }
    }

    // "Mark as sent": the day, how it went, a tracking number; then it stays as it left.
    SafeDialog {
        id: sentDialog

        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true
        width: Math.min(440, (parent ? sentDialog.roomWidth : 440) - 2 * editor.theme.gap)
        title: editor.sioul.text("letter-editor-mark-sent")

        contentItem: ColumnLayout {
            spacing: editor.theme.rowGap

            Label {
                text: editor.sioul.text("letter-editor-sent-day")
            }
            TextField {
                id: sentDay

                objectName: "letterSentDay"
                Layout.fillWidth: true
                text: Qt.formatDate(new Date(), "yyyy-MM-dd")
            }
            Label {
                text: editor.sioul.text("letter-editor-sent-how")
            }
            ComboBox {
                id: sentHow

                objectName: "letterSentHow"
                Layout.fillWidth: true
                textRole: "label"
                valueRole: "id"
                model: ["post", "registered", "hand", "email", "online"].map(h => ({ id: h, label: editor.sioul.text("letter-how-" + h) }))
            }
            Label {
                text: editor.sioul.text("letter-editor-sent-tracking")
            }
            TextField {
                id: sentTracking

                objectName: "letterSentTracking"
                Layout.fillWidth: true
            }
            Label {
                id: sentProblem

                visible: text !== ""
                Layout.fillWidth: true
                color: editor.theme.warm
                wrapMode: Text.Wrap
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: editor.theme.rowGap

                Button {
                    text: editor.sioul.text("ui-cancel")
                    onClicked: sentDialog.close()
                }
                Button {
                    objectName: "letterSentConfirm"
                    text: editor.sioul.text("letter-editor-mark-sent-save")
                    highlighted: true
                    onClicked: sentDialog.confirm()
                }
            }
        }

        function confirm() {
            const wrong = editor.sioul.letterMarkSent(editor.letterId, sentDay.text, sentHow.currentValue, sentTracking.text)
            if (wrong !== "") {
                sentProblem.text = wrong
                return
            }
            sentProblem.text = ""
            sentDialog.close()
            editor.saved(editor.letterId)
            editor.openLetter(editor.letterId)
        }
    }
}
