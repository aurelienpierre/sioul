// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Name and signature » of an address (AccountsPage.qml; signatures.rs;
// docs/client.md, "Your signature"): your name as recipients see it, the
// signature's words, and, folded until one is set, its photo, its logo and
// its links; below, the signature drawn as recipients get it. A picture
// chosen is read and made small off the window's thread, and stays in the
// form until Save: Cancel leaves nothing behind.
//
//     SignatureForm {
//         sioul: page.sioul
//         theme: page.theme
//         room: page.width
//     }
//     …
//     form.edit(account)

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts

SafeDialog {
    id: form

    // Sioul's backend (backend.rs).
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The page's width, which the form stays within.
    property real room: 560

    property string account: ""
    // The name and the words the page gave, shown until what it opens with comes.
    property var given: ({ name: "", signature: "" })
    // Each a picture written in ("data:…"), the name of one not on this device yet, or "".
    property string photo: ""
    property string logo: ""
    property bool inReplies: false
    // What it opens with has come: nothing is saved before. Given back with Save, which writes what differs from it alone.
    property bool ready: false
    property var openedWith: null
    // The tickets waited for: what it opens with, each picture chosen, Save.
    property int opening: 0
    property var choosing: ({ photo: 0, logo: 0 })
    property int saving: 0
    // What went wrong with a picture or Save; and the preview, with a link that leads nowhere.
    property string problem: ""
    property var drawn: ({ html: "", problem: "" })
    readonly property bool pictured: form.photo !== "" || form.logo !== ""

    // The links' lines: { label, address }.
    ListModel {
        id: linkRows
    }

    function edit(account) {
        form.account = account.id
        form.ready = false
        form.openedWith = null
        form.problem = ""
        form.saving = 0
        form.choosing = { photo: 0, logo: 0 }
        form.photo = ""
        form.logo = ""
        form.inReplies = false
        linkRows.clear()
        form.given = { name: account.name, signature: account.signature }
        nameField.text = account.name
        words.show(account.signature || "")
        more.open = false
        form.redraw()
        form.open()
        form.opening = form.sioul.signatureCall("form", account.id)
    }

    // The form as the backend reads it.
    function held() {
        const links = []
        for (let i = 0; i < linkRows.count; ++i)
            links.push({ label: linkRows.get(i).label, address: linkRows.get(i).address })
        return JSON.stringify({ id: form.account, name: nameField.text, signature: words.written(), photo: form.photo, logo: form.logo, links: links, in_replies: form.inReplies })
    }

    function redraw() {
        redrawing.stop()
        form.drawn = JSON.parse(form.sioul.signaturePreview(form.held()))
    }

    function choose(place) {
        picker.place = place
        picker.open()
    }

    // The file chosen for `place`, read off the window's thread; the last one chosen wins.
    function take(place, url) {
        form.problem = ""
        const waited = Object.assign({}, form.choosing)
        waited[place] = form.sioul.signatureCall(place, url)
        form.choosing = waited
    }

    function setPicture(place, picture) {
        const waited = Object.assign({}, form.choosing)
        waited[place] = 0
        form.choosing = waited
        if (place === "photo")
            form.photo = picture
        else
            form.logo = picture
        form.redraw()
    }

    function save() {
        form.problem = ""
        form.saving = form.sioul.signatureCall("save", JSON.stringify(Object.assign(JSON.parse(form.held()), { opened: form.openedWith })))
    }

    function answered(ticket, answer) {
        const got = JSON.parse(answer)
        if (ticket === form.opening) {
            form.opening = 0
            // Not read: nothing here may be saved over what is kept.
            if (got.problem || got.id !== form.account) {
                form.problem = got.problem || ""
                return
            }
            form.openedWith = got
            // The page's list may be older than the settings; what was typed meanwhile stays.
            if (got.name !== undefined && nameField.text === form.given.name)
                nameField.text = got.name
            if (got.signature !== undefined && words.written() === (form.given.signature || ""))
                words.show(got.signature)
            form.photo = got.photo || ""
            form.logo = got.logo || ""
            form.inReplies = got.in_replies === true
            for (const link of got.links || [])
                linkRows.append({ label: link.label, address: link.address })
            more.open = form.pictured || linkRows.count > 0
            form.ready = true
            form.redraw()
        } else if (ticket === form.saving) {
            form.saving = 0
            if (got.problem) {
                form.problem = got.problem
                return
            }
            form.sioul.status = got.line
            form.close()
        } else {
            const place = ["photo", "logo"].find(p => form.choosing[p] === ticket)
            if (place === undefined)
                return
            if (got.problem)
                form.problem = got.problem
            form.setPicture(place, got.picture || (place === "photo" ? form.photo : form.logo))
        }
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(560, Math.min(form.room, form.roomWidth) - 2 * form.theme.gap)
    title: form.theme.plain(form.account)
    // Given up: what is still being read is not waited for.
    onClosed: {
        form.opening = 0
        form.saving = 0
        form.choosing = { photo: 0, logo: 0 }
    }

    Connections {
        target: form.sioul

        function onSignatureAnswered(ticket, answer) {
            if (ticket !== 0)
                form.answered(ticket, answer)
        }
    }

    Timer {
        id: redrawing

        interval: 200
        onTriggered: form.redraw()
    }

    FileDialog {
        id: picker

        property string place: "photo"

        title: form.sioul.text("ui-signature-" + picker.place)
        nameFilters: [form.sioul.text("ui-signature-" + picker.place) + " (*.png *.jpg *.jpeg *.webp *.gif)", form.sioul.text("ui-all-files") + " (*)"]
        onAccepted: form.take(picker.place, picker.selectedFile.toString())
    }

    header: DialogHead {
        sioul: form.sioul
        theme: form.theme
        title: form.title
        closes: false
    }

    contentItem: ScrollView {
        id: scroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: scroll.availableWidth
            spacing: 8

            Label {
                text: form.sioul.text("ui-your-name")
                color: form.theme.muted
            }
            TextField {
                id: nameField

                objectName: "signatureName"
                Layout.fillWidth: true
                Accessible.name: form.sioul.text("ui-your-name")
            }
            Label {
                text: form.sioul.text("ui-signature")
                color: form.theme.muted
            }
            MarkdownBar {
                Layout.fillWidth: true
                sioul: form.sioul
                theme: form.theme
                field: words
            }
            MarkdownField {
                id: words

                objectName: "signatureWords"
                theme: form.theme
                // Ctrl+Enter saves the form.
                finishes: false
                Layout.fillWidth: true
                // Its own width, not its text's: it wraps on a phone.
                Layout.preferredWidth: 120
                Layout.preferredHeight: Math.max(110, words.implicitHeight)
                placeholderText: form.sioul.text("ui-signature-note")
                Accessible.name: form.sioul.text("ui-signature")
                onTextChanged: redrawing.restart()
            }

            Fold {
                id: more

                objectName: "signatureMore"
                Layout.fillWidth: true
                theme: form.theme
                title: form.sioul.text("ui-signature-more")
                enabled: form.ready

                ColumnLayout {
                    spacing: 8

                    Repeater {
                        model: ["photo", "logo"]

                        delegate: ColumnLayout {
                            id: pictureRow

                            required property string modelData
                            readonly property string picture: pictureRow.modelData === "photo" ? form.photo : form.logo

                            Layout.fillWidth: true
                            spacing: 4

                            RowLayout {
                                spacing: 8

                                Label {
                                    Layout.preferredWidth: 60
                                    text: form.sioul.text("ui-signature-" + pictureRow.modelData)
                                }
                                Button {
                                    objectName: "signatureChoose-" + pictureRow.modelData
                                    enabled: form.choosing[pictureRow.modelData] === 0
                                    text: form.sioul.text("ui-choose")
                                    Accessible.name: form.sioul.textArgs("ui-chooser-named", JSON.stringify({ label: form.sioul.text("ui-signature-" + pictureRow.modelData), value: text }))
                                    onClicked: form.choose(pictureRow.modelData)
                                }
                                RemoveButton {
                                    objectName: "signatureRemove-" + pictureRow.modelData
                                    visible: pictureRow.picture !== ""
                                    what: form.sioul.text("ui-signature-remove-" + pictureRow.modelData)
                                    onClicked: form.setPicture(pictureRow.modelData, "")
                                }
                            }
                            // Chosen on another device, its file still to come.
                            Label {
                                visible: pictureRow.picture !== "" && !pictureRow.picture.startsWith("data:")
                                Layout.fillWidth: true
                                text: form.sioul.text("ui-signature-elsewhere")
                                wrapMode: Text.Wrap
                                color: form.theme.muted
                                font.pixelSize: 13
                            }
                        }
                    }
                    WrapCheckBox {
                        objectName: "signatureInReplies"
                        Layout.fillWidth: true
                        visible: form.pictured
                        text: form.sioul.text("ui-signature-in-replies")
                        checked: form.inReplies
                        onToggled: form.inReplies = checked
                    }

                    Label {
                        visible: linkRows.count > 0
                        text: form.sioul.text("ui-signature-links")
                    }
                    Repeater {
                        model: linkRows

                        delegate: RowLayout {
                            id: linkRow

                            required property int index
                            required property string label
                            required property string address

                            Layout.fillWidth: true
                            spacing: 8

                            TextField {
                                Layout.fillWidth: true
                                Layout.preferredWidth: 2
                                Layout.minimumWidth: 60
                                Component.onCompleted: text = linkRow.label
                                placeholderText: form.sioul.text("ui-signature-link-label")
                                Accessible.name: placeholderText
                                onTextEdited: {
                                    linkRows.setProperty(linkRow.index, "label", text)
                                    redrawing.restart()
                                }
                            }
                            TextField {
                                objectName: "signatureLinkAddress-" + linkRow.index
                                Layout.fillWidth: true
                                Layout.preferredWidth: 3
                                Layout.minimumWidth: 80
                                Component.onCompleted: {
                                    text = linkRow.address
                                    cursorPosition = 0
                                }
                                placeholderText: form.sioul.text("ui-signature-link-address")
                                Accessible.name: placeholderText
                                inputMethodHints: Qt.ImhUrlCharactersOnly
                                onTextEdited: {
                                    linkRows.setProperty(linkRow.index, "address", text)
                                    redrawing.restart()
                                }
                            }
                            RemoveButton {
                                what: form.sioul.textWith("ui-signature-remove-link", "label", linkRow.label || linkRow.address)
                                onClicked: {
                                    linkRows.remove(linkRow.index)
                                    form.redraw()
                                }
                            }
                        }
                    }
                    Button {
                        objectName: "signatureAddLink"
                        visible: linkRows.count < 12
                        flat: true
                        text: form.sioul.text("ui-signature-link-add")
                        onClicked: linkRows.append({ label: "", address: "" })
                    }
                }
            }

            Label {
                visible: preview.visible
                text: form.sioul.text("ui-preview")
                color: form.theme.muted
            }
            TextEdit {
                id: preview

                objectName: "signaturePreview"
                visible: form.drawn.html !== ""
                Layout.fillWidth: true
                // Made in Rust as it leaves (mailsign::Block): HTML written in it shows as words;
                // rich on purpose: its pictures are written in, nothing is fetched.
                text: form.drawn.html.replace(/<a href=/g, '<a style="color:' + form.theme.accent + '" href=')
                textFormat: TextEdit.RichText
                readOnly: true
                activeFocusOnPress: false
                wrapMode: TextEdit.Wrap
                color: form.theme.text
                font: nameField.font
                Accessible.role: Accessible.StaticText
                Accessible.name: form.sioul.text("ui-preview")
            }
        }
    }

    footer: DialogFoot {
        sioul: form.sioul
        theme: form.theme
        mainText: form.sioul.text("ui-save")
        mainEnabled: form.ready && form.saving === 0 && form.choosing.photo === 0 && form.choosing.logo === 0
        problem: form.problem !== "" ? form.problem : form.drawn.problem
        onAccepted: form.save()
        onRejected: form.reject()
    }
}
