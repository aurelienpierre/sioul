// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A person of the household, new or changed, and you (docs/persons.md): the
// same form for everyone, in headed sections. Names: their name, who they
// are to you, how papers write it, the name they go by, their date of birth
// (the ages papers follow), whether they live with you, and for a child's
// other parent, whose. Then their phones, e-mail addresses and places (home,
// work, school or a word of your own), each a line to fill, add or take
// out; "Fill from the card" copies what a linked card says into the form.
// Their signature, a picture drawn on the screen or taken from a scan, its
// paper made transparent (docs/pdf-forms.md): kept with the rest when saved,
// placed on the forms and letters they sign, never a legal electronic signature.
// Your own form ("me") has no relation and nothing required. A new name
// rewrites the papers' texts that named the old one.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts

SafeDialog {
    id: form

    required property var sioul
    required property var theme
    required property var window
    // {id, label}, from persons::household.
    property var relations: []
    // The labels offered, by list: {place: [{id, label}], phone: [...], email: [...]}, from persons::household.
    property var labels: ({ place: [], phone: [], email: [] })
    // The household's children, {id, name}: whose other parent this may be.
    property var children: []
    property string personId: ""
    readonly property bool isMe: form.personId === "me"
    // A card to link at once (a contact's "This is a person in your household…").
    property string card: ""
    // Cards linked to them: "Fill from the card" is offered.
    property bool hasCards: false
    property string problem: ""
    // A new person's tie: the address of what Add… made them from, tied once saved ("" for none).
    property string tie: ""
    property var chosenOf: []
    // Their signature, a picture (a data URL), "" for none; given to Save only when changed here.
    property string signature: ""
    property bool signatureTouched: false
    // PDF forms and signatures (main.qml's PdfForms; a test's stand-in): what makes a drawing or a scan a signature.
    readonly property var forms: form.window && form.window.pdfForms ? form.window.pdfForms : null
    // A scan made a signature off the window's thread (pdfforms.rs): its ticket until it answers (0: none).
    property int scanTicket: 0

    Connections {
        target: form.forms
        ignoreUnknownSignals: true

        function onAnswered(ticket, answer) {
            if (ticket !== form.scanTicket)
                return
            form.scanTicket = 0
            form.signatureMade(answer)
        }
    }

    // Saved: the person's id.
    signal saved(string id)

    // A label typed or chosen, back to its id when it is one of the offered words.
    function labelId(kind, text) {
        const typed = (text || "").trim()
        const known = (form.labels[kind] || []).find(l => l.label.toLowerCase() === typed.toLowerCase() || l.id === typed.toLowerCase())
        return known ? known.id : typed
    }

    function fill(details) {
        phoneModel.clear()
        emailModel.clear()
        placeModel.clear()
        for (const r of (details && details.phones) || [])
            phoneModel.append({ key: r.id || "", label: r.label || "", value: r.value || "" })
        for (const r of (details && details.emails) || [])
            emailModel.append({ key: r.id || "", label: r.label || "", value: r.value || "" })
        for (const p of (details && details.places) || [])
            placeModel.append({ key: p.id || "", label: p.label || "", name: p.name || "", lines: p.lines || "", postcode: p.postcode || "", city: p.city || "", state: p.state || "", country: p.country || "" })
    }

    // A new person, perhaps from a contact's card (its name, its UID), perhaps a child's other parent ("of": the children's ids),
    // perhaps tied to what Add… made them from (`tie`, an address).
    function begin(name, card, relation, of, tie) {
        form.personId = ""
        form.card = card || ""
        form.hasCards = false
        form.tie = tie || ""
        form.problem = ""
        nameField.text = name || ""
        fullField.text = ""
        usualField.text = ""
        relationChoice.currentIndex = Math.max(0, form.relations.findIndex(r => r.id === (relation || "")))
        bornField.date = ""
        livesBox.checked = false
        form.chosenOf = of || []
        form.signature = ""
        form.signatureTouched = false
        form.fill(null)
        form.open()
        nameField.forceActiveFocus()
    }

    // A person's page's record, changed; yours too ("me").
    function edit(person) {
        form.personId = person.id
        form.card = ""
        form.hasCards = (person.cards || []).length > 0
        form.tie = ""
        form.problem = ""
        nameField.text = person.form_name !== undefined ? person.form_name : person.name
        fullField.text = person.full_name || ""
        usualField.text = person.usual_name || ""
        relationChoice.currentIndex = Math.max(0, form.relations.findIndex(r => r.id === person.relation))
        bornField.date = person.born || ""
        livesBox.checked = person.lives_with === true
        form.chosenOf = (person.of || []).map(c => c.id)
        form.signature = (person.details && person.details.signature) || ""
        form.signatureTouched = false
        form.fill(person.details)
        form.open()
        nameField.forceActiveFocus()
    }

    // A signature made or taken out, kept in the form until Save.
    function useSignature(picture) {
        form.signature = picture
        form.signatureTouched = true
    }

    // The backend's answer for a drawing or a scan: the signature, or what went wrong.
    function signatureMade(answer) {
        const got = JSON.parse(answer || "{}")
        if (got.error) {
            form.problem = got.error
            return
        }
        form.problem = ""
        form.useSignature(got.signature || "")
    }

    // Whether a list holds this value already, case aside.
    function holds(model, role, value) {
        for (let i = 0; i < model.count; i++)
            if ((model.get(i)[role] || "").toLowerCase() === (value || "").toLowerCase())
                return true
        return false
    }

    // What a linked card says, added to the form's lines it does not hold yet; nothing saved until Save.
    function fillFromCard() {
        const got = JSON.parse(form.sioul.personCardDetails(form.personId) || "null")
        let added = 0
        for (const r of (got && got.phones) || [])
            if (!form.holds(phoneModel, "value", r.value)) {
                phoneModel.append({ key: "", label: r.label, value: r.value })
                added++
            }
        for (const r of (got && got.emails) || [])
            if (!form.holds(emailModel, "value", r.value)) {
                emailModel.append({ key: "", label: r.label, value: r.value })
                added++
            }
        for (const p of (got && got.places) || [])
            if (!form.holds(placeModel, "lines", p.lines)) {
                placeModel.append({ key: "", label: p.label, name: p.name || "", lines: p.lines, postcode: p.postcode, city: p.city, state: p.state || "", country: p.country })
                added++
            }
        form.problem = added === 0 ? form.sioul.text("person-fill-none") : ""
    }

    // A list's lines as Save gives them.
    function rows(model, place) {
        const out = []
        for (let i = 0; i < model.count; i++) {
            const r = model.get(i)
            out.push(place ? { id: r.key, label: r.label, name: r.name, lines: r.lines, postcode: r.postcode, city: r.city, state: r.state, country: r.country } : { id: r.key, label: r.label, value: r.value })
        }
        return out
    }

    readonly property string relation: form.relations.length > 0 && relationChoice.currentIndex >= 0 ? form.relations[relationChoice.currentIndex].id : ""

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(520, (parent ? form.roomWidth : 520) - 2 * form.theme.gap)
    title: form.sioul.text(form.isMe ? "person-me-title" : form.personId === "" ? "person-new" : "person-change")

    ListModel {
        id: phoneModel
    }
    ListModel {
        id: emailModel
    }
    ListModel {
        id: placeModel
    }

    contentItem: ScrollView {
        id: scroll

        implicitHeight: Math.min(body.implicitHeight, (form.parent ? form.parent.height : 700) - 200)
        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            id: body

            width: scroll.availableWidth
            spacing: 8

            Label {
                visible: form.isMe
                Layout.fillWidth: true
                text: form.sioul.text("person-defaults-help")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: form.theme.muted
            }

            // Names.
            Label {
                text: form.sioul.text("person-section-names")
                font.pixelSize: 15
                font.weight: Font.DemiBold
                color: form.theme.accent
            }
            GridLayout {
                id: grid

                Layout.fillWidth: true
                // On a phone, each label above its field.
                columns: form.width < 480 ? 1 : 2
                columnSpacing: 10
                rowSpacing: 8

                Label {
                    text: form.sioul.text(form.isMe ? "person-my-name" : "person-name")
                    color: form.theme.muted
                }
                TextField {
                    id: nameField

                    objectName: "personName"
                    Layout.fillWidth: true
                    placeholderText: form.sioul.text("person-name-hint")
                }
                Label {
                    visible: !form.isMe
                    text: form.sioul.text("person-relation")
                    color: form.theme.muted
                }
                PlainComboBox {
                    id: relationChoice

                    objectName: "personRelation"
                    visible: !form.isMe
                    Layout.fillWidth: true
                    model: form.relations.map(r => form.theme.plain(r.label))
                }
                Label {
                    visible: !form.isMe && form.relation === "other-parent" && form.children.length > 0
                    Layout.alignment: Qt.AlignTop
                    text: form.sioul.text("person-of")
                    color: form.theme.muted
                }
                Flow {
                    visible: !form.isMe && form.relation === "other-parent" && form.children.length > 0
                    Layout.fillWidth: true
                    spacing: 6

                    Repeater {
                        model: form.children

                        delegate: CheckBox {
                            id: child

                            required property var modelData

                            text: form.theme.plain(child.modelData.name)
                            checked: form.chosenOf.indexOf(child.modelData.id) >= 0
                            onToggled: form.chosenOf = child.checked ? form.chosenOf.concat([child.modelData.id]) : form.chosenOf.filter(id => id !== child.modelData.id)
                        }
                    }
                }
                Label {
                    text: form.sioul.text("person-full-name")
                    color: form.theme.muted
                }
                TextField {
                    id: fullField

                    objectName: "personFullName"
                    Layout.fillWidth: true
                    placeholderText: form.sioul.text("person-full-name-hint")
                }
                Label {
                    text: form.sioul.text("person-usual-name")
                    color: form.theme.muted
                }
                TextField {
                    id: usualField

                    objectName: "personUsualName"
                    Layout.fillWidth: true
                    placeholderText: form.sioul.text("person-usual-name-hint")
                }
                Label {
                    text: form.sioul.text("person-born")
                    color: form.theme.muted
                }
                DateField {
                    id: bornField

                    theme: form.theme
                    sioul: form.sioul
                    locale: form.window && form.window.sioulLocale ? form.window.sioulLocale : Qt.locale()
                    pickLabel: form.sioul.text("event-pick-day")
                }
                Item {
                    visible: !form.isMe && grid.columns > 1
                    implicitWidth: 1
                }
                CheckBox {
                    id: livesBox

                    visible: !form.isMe
                    Layout.fillWidth: true
                    text: form.sioul.text("person-lives-with-label")
                }
            }

            // Phones, then e-mail addresses: a label and a value per line.
            Repeater {
                model: [{ kind: "phone", list: phoneModel, head: "person-section-phones", add: "person-add-phone", fresh: "mobile", hint: "+33 6 00 00 00 00" }, { kind: "email", list: emailModel, head: "person-section-emails", add: "person-add-email", fresh: "personal", hint: "name@example.org" }]

                delegate: ColumnLayout {
                    id: reachList

                    required property var modelData

                    Layout.fillWidth: true
                    spacing: 6

                    Label {
                        Layout.topMargin: 6
                        text: form.sioul.text(reachList.modelData.head)
                        font.pixelSize: 15
                        font.weight: Font.DemiBold
                        color: form.theme.accent
                    }
                    Repeater {
                        model: reachList.modelData.list

                        delegate: RowLayout {
                            id: reachRow

                            required property int index
                            required property string label
                            required property string value

                            objectName: "personReach:" + reachList.modelData.kind
                            Layout.fillWidth: true
                            spacing: 6

                            PlainComboBox {
                                id: reachLabel

                                // Its label written back only once shown as stored: the box's own first choice never overwrites it.
                                property bool ready: false

                                Layout.preferredWidth: 140
                                editable: true
                                model: (form.labels[reachList.modelData.kind] || []).map(l => form.theme.plain(l.label))
                                Accessible.name: form.sioul.text("person-label")
                                Component.onCompleted: {
                                    const at = (form.labels[reachList.modelData.kind] || []).findIndex(l => l.id === reachRow.label)
                                    reachLabel.currentIndex = at
                                    if (at < 0)
                                        reachLabel.editText = reachRow.label
                                    reachLabel.ready = true
                                }
                                onEditTextChanged: {
                                    if (reachLabel.ready)
                                        reachList.modelData.list.setProperty(reachRow.index, "label", form.labelId(reachList.modelData.kind, reachLabel.editText))
                                }
                            }
                            TextField {
                                Layout.fillWidth: true
                                text: reachRow.value
                                placeholderText: reachList.modelData.hint
                                onTextEdited: reachList.modelData.list.setProperty(reachRow.index, "value", text)
                            }
                            ToolButton {
                                icon.name: "list-remove"
                                icon.color: form.theme.text
                                Accessible.name: form.sioul.text("person-row-take-out")
                                ToolTip.visible: hovered
                                ToolTip.text: form.sioul.text("person-row-take-out")
                                ToolTip.delay: 300
                                onClicked: reachList.modelData.list.remove(reachRow.index)
                            }
                        }
                    }
                    Button {
                        objectName: "personAdd:" + reachList.modelData.kind
                        flat: true
                        icon.name: "list-add"
                        icon.color: form.theme.text
                        text: form.sioul.text(reachList.modelData.add)
                        onClicked: reachList.modelData.list.append({ key: "", label: reachList.modelData.fresh, value: "" })
                    }
                }
            }

            // Places: a label, the street on lines, postcode, city, country.
            Label {
                Layout.topMargin: 6
                text: form.sioul.text("person-section-places")
                font.pixelSize: 15
                font.weight: Font.DemiBold
                color: form.theme.accent
            }
            Repeater {
                model: placeModel

                delegate: GridLayout {
                    id: placeRow

                    required property int index
                    required property string label
                    required property string name
                    required property string lines
                    required property string postcode
                    required property string city
                    required property string state
                    required property string country

                    objectName: "personPlace"
                    Layout.fillWidth: true
                    columns: 2
                    columnSpacing: 6
                    rowSpacing: 4

                    PlainComboBox {
                        id: placeLabel

                        property bool ready: false

                        Layout.fillWidth: true
                        editable: true
                        model: (form.labels.place || []).map(l => form.theme.plain(l.label))
                        Accessible.name: form.sioul.text("person-label")
                        Component.onCompleted: {
                            const at = (form.labels.place || []).findIndex(l => l.id === placeRow.label)
                            placeLabel.currentIndex = at
                            if (at < 0)
                                placeLabel.editText = placeRow.label
                            placeLabel.ready = true
                        }
                        onEditTextChanged: {
                            if (placeLabel.ready)
                                placeModel.setProperty(placeRow.index, "label", form.labelId("place", placeLabel.editText))
                        }
                    }
                    ToolButton {
                        icon.name: "list-remove"
                        icon.color: form.theme.text
                        Accessible.name: form.sioul.text("person-row-take-out")
                        ToolTip.visible: hovered
                        ToolTip.text: form.sioul.text("person-row-take-out")
                        ToolTip.delay: 300
                        onClicked: placeModel.remove(placeRow.index)
                    }
                    TextField {
                        objectName: "personPlaceName"
                        Layout.columnSpan: 2
                        Layout.fillWidth: true
                        text: placeRow.name
                        placeholderText: form.sioul.text("person-place-name")
                        onTextEdited: placeModel.setProperty(placeRow.index, "name", text)
                    }
                    TextArea {
                        id: street

                        objectName: "personPlaceStreet"
                        Layout.columnSpan: 2
                        Layout.fillWidth: true
                        text: placeRow.lines
                        placeholderText: form.sioul.text("person-place-street")
                        wrapMode: TextEdit.Wrap
                        onTextChanged: {
                            if (street.activeFocus)
                                placeModel.setProperty(placeRow.index, "lines", street.text)
                        }
                    }
                    RowLayout {
                        Layout.columnSpan: 2
                        Layout.fillWidth: true
                        spacing: 6

                        TextField {
                            objectName: "personPlacePostcode"
                            Layout.preferredWidth: 90
                            text: placeRow.postcode
                            placeholderText: form.sioul.text("person-place-postcode")
                            onTextEdited: placeModel.setProperty(placeRow.index, "postcode", text)
                        }
                        TextField {
                            objectName: "personPlaceCity"
                            Layout.fillWidth: true
                            text: placeRow.city
                            placeholderText: form.sioul.text("person-place-city")
                            onTextEdited: placeModel.setProperty(placeRow.index, "city", text)
                        }
                        TextField {
                            objectName: "personPlaceState"
                            Layout.preferredWidth: 70
                            text: placeRow.state
                            placeholderText: form.sioul.text("person-place-state")
                            onTextEdited: placeModel.setProperty(placeRow.index, "state", text)
                        }
                        TextField {
                            objectName: "personPlaceCountry"
                            Layout.preferredWidth: 110
                            text: placeRow.country
                            placeholderText: form.sioul.text("person-place-country")
                            onTextEdited: placeModel.setProperty(placeRow.index, "country", text)
                        }
                    }
                }
            }
            Button {
                objectName: "personAdd:place"
                flat: true
                icon.name: "list-add"
                icon.color: form.theme.text
                text: form.sioul.text("person-add-place")
                onClicked: placeModel.append({ key: "", label: placeModel.count === 0 ? "home" : "work", name: "", lines: "", postcode: "", city: "", state: "", country: "" })
            }
            // The signature: drawn, or taken from a scan or a photo; never a legal electronic signature.
            Label {
                Layout.topMargin: 6
                text: form.sioul.text("person-section-signature")
                font.pixelSize: 15
                font.weight: Font.DemiBold
                color: form.theme.accent
            }
            Label {
                Layout.fillWidth: true
                text: form.sioul.text("signature-not-legal")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 12
                color: form.theme.muted
            }
            Image {
                objectName: "personSignature"
                visible: form.signature !== ""
                Layout.preferredWidth: 280
                Layout.maximumWidth: 280
                Layout.preferredHeight: 56
                source: form.signature
                fillMode: Image.PreserveAspectFit
                horizontalAlignment: Image.AlignLeft
                Accessible.name: form.sioul.text("person-section-signature")
            }
            Flow {
                Layout.fillWidth: true
                spacing: 6

                Button {
                    objectName: "personSignatureDraw"
                    flat: true
                    enabled: form.forms !== null
                    icon.name: "document-sign"
                    icon.color: form.theme.text
                    text: form.sioul.text("signature-draw")
                    onClicked: signaturePad.begin()
                }
                Button {
                    objectName: "personSignatureScan"
                    flat: true
                    enabled: form.forms !== null
                    icon.name: "document-open"
                    icon.color: form.theme.text
                    text: form.sioul.text("signature-from-scan")
                    onClicked: scanPicker.open()
                }
                Button {
                    objectName: "personSignatureTakeOut"
                    visible: form.signature !== ""
                    flat: true
                    icon.name: "edit-delete"
                    icon.color: form.theme.text
                    text: form.sioul.text("signature-take-out")
                    onClicked: form.useSignature("")
                }
            }

            Button {
                objectName: "personFillFromCard"
                visible: form.hasCards && form.personId !== ""
                flat: true
                icon.name: "contact-new"
                icon.color: form.theme.text
                text: form.sioul.text("person-fill-from-card")
                onClicked: form.fillFromCard()
            }

            Label {
                visible: form.problem !== ""
                Layout.fillWidth: true
                text: form.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: form.theme.warm
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Item {
                    Layout.fillWidth: true
                }
                Button {
                    text: form.sioul.text("ui-cancel")
                    onClicked: form.close()
                }
                Button {
                    objectName: "personSave"
                    highlighted: true
                    text: form.sioul.text("ui-save")
                    onClicked: {
                        const edit = { name: nameField.text, full_name: fullField.text, usual_name: usualField.text, relation: form.relation, born: bornField.date, lives_with: livesBox.checked, of: form.relation === "other-parent" ? form.chosenOf : [], card: form.card, tie: form.personId === "" ? form.tie : "", phones: form.rows(phoneModel, false), emails: form.rows(emailModel, false), places: form.rows(placeModel, true), signature: form.signatureTouched ? form.signature : undefined }
                        const answer = JSON.parse(form.sioul.savePerson(form.personId, JSON.stringify(edit)) || "{}")
                        if (answer.error) {
                            form.problem = answer.error
                            return
                        }
                        form.close()
                        form.saved(answer.id || "")
                    }
                }
            }
        }
    }

    SignaturePad {
        id: signaturePad

        sioul: form.sioul
        theme: form.theme
        onUsed: picture => form.signatureMade(form.forms.signatureFromDrawing(picture))
    }

    FileDialog {
        id: scanPicker

        fileMode: FileDialog.OpenFile
        nameFilters: [form.sioul.text("signature-pictures") + " (*.png *.jpg *.jpeg *.webp *.bmp *.tif *.tiff *.gif)"]
        onAccepted: form.scanTicket = form.forms.signatureFromFile(scanPicker.selectedFile.toString())
    }
}
