// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One client's page (ClientsPage.qml; `clients::view::Whole`): what can be
// done now (bill, write today's session), who they are (their cards, what
// invoices print, folded), what is tied to them, their file (your own words,
// the records by kind, the notes and the attachments by folder; one inviting
// line until something is kept) and their history, folded. A record and a
// note open their form (ClientRowDialog.qml, ClientNoteDialog.qml).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: view

    // The page it stands on (ClientsPage.qml): its acts and its forms.
    required property var page
    required property var sioul
    required property var theme
    required property var window
    property var file: ({})

    // The description being written, over the one read then.
    property bool writing: false
    property string writtenFor: ""
    property string generation: ""
    // The descriptions left half written for another client's page, by client: `{text, generation}`.
    property var drafts: ({})
    readonly property bool unsaved: view.writing || Object.keys(view.drafts).length > 0
    readonly property bool holds: !view.file.elsewhere && view.file.id !== undefined
    readonly property var kinds: (view.file.databases || []).filter(d => d.adds)
    readonly property var records: (view.file.databases || []).filter(d => (d.rows || []).length > 0)
    readonly property var folders: (view.file.folders || []).filter(f => (f.notes || []).length > 0 || (f.files || []).length > 0)

    function write() {
        view.edit(view.file.description || "", view.file.description_generation || "")
        words.forceActiveFocus()
    }
    function edit(text, generation) {
        view.writtenFor = view.file.id
        view.generation = generation
        words.show(text)
        view.writing = true
    }
    // The draft of client `id`, null none: kept until it is saved or let go.
    function keepDraft(id, draft) {
        const drafts = Object.assign({}, view.drafts)
        delete drafts[id]
        if (draft !== null)
            drafts[id] = draft
        view.drafts = drafts
    }
    // Kept only once Rust says so: refused (changed elsewhere meanwhile), what was typed stays.
    function saveWords() {
        const client = view.writtenFor
        view.page.act("description", { client: client, text: words.written(), generation: view.generation }, answer => {
            if (answer.problem !== "")
                return
            view.keepDraft(client, null)
            if (view.writtenFor === client)
                view.writing = false
        })
    }
    onFileChanged: {
        const id = view.file.id
        if (id === undefined)
            return
        // Another client's page: what was being written of the last one waits for its page to come back.
        if (view.writing && id !== view.writtenFor) {
            view.keepDraft(view.writtenFor, { text: words.written(), generation: view.generation })
            view.writing = false
        }
        const draft = view.drafts[id]
        if (!view.writing && draft !== undefined) {
            view.keepDraft(id, null)
            view.edit(draft.text, draft.generation)
        }
    }

    spacing: 6

    // What is said under a thing, « Health » after it when it is marked.
    function said(line, health) {
        return [line, health === true ? view.sioul.text("clients-health") : ""].filter(t => (t || "") !== "").join("  ·  ")
    }

    // A thing one press opens: its title, and what is said of it under it.
    component ThingLine: ItemDelegate {
        id: line

        property string title: ""
        property string says: ""

        Layout.fillWidth: true
        padding: 6
        Accessible.name: [line.title, line.says].filter(t => t !== "").join(", ")
        background: Rectangle {
            color: line.hovered ? view.theme.surface : "transparent"
            radius: view.theme.radius
            border.color: line.visualFocus ? view.theme.focus : "transparent"
        }
        contentItem: ColumnLayout {
            spacing: 0

            Label {
                Layout.fillWidth: true
                text: line.title
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: view.theme.text
            }
            Label {
                visible: line.says !== ""
                Layout.fillWidth: true
                text: line.says
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 12
                color: view.theme.muted
            }
        }
    }

    // What can be done now.
    Flow {
        Layout.fillWidth: true
        spacing: 8

        Button {
            objectName: "clientSession"
            visible: view.holds && !!view.file.session && ((view.file.session_kind || "") !== "" || (view.file.session.row || "") !== "")
            highlighted: true
            text: view.file.session && (view.file.session.row || "") !== "" ? view.sioul.text("clients-session-open") : view.sioul.text("clients-session-write")
            onClicked: view.page.openSession(view.file.session)
        }
        Button {
            objectName: "clientBill"
            text: view.sioul.text("clients-bill")
            onClicked: view.window.makeInvoiceDraft({ client: view.file.uri })
        }
        // What a file holding a health mark asks once: the question in this page's ⚙, or the day they agreed, on their card.
        Button {
            objectName: "clientHealthAsks"
            visible: (view.file.asks || "") !== ""
            flat: true
            text: view.sioul.text(view.file.asks === "agreed" ? "clients-agreed-note" : "clients-health-profession")
            onClicked: view.file.asks === "agreed" ? view.window.openCard({ kind: "client", itemId: view.file.id, title: view.file.name || "" }) : view.page.act("health-asked", { client: view.file.id }, answer => {
                if (answer.problem === "")
                    view.page.openSettings(true, "clients.protect.health_profession")
            })
        }
    }
    Label {
        objectName: "clientDamaged"
        visible: (view.file.damaged || 0) > 0
        Layout.fillWidth: true
        text: view.sioul.text("clients-error-damaged")
        wrapMode: Text.Wrap
        color: view.theme.warm
    }

    // It stands again after an erase of the client it was joined into: what of its file is missing, until it is read.
    RowLayout {
        visible: (view.file.freed || "") !== ""
        Layout.fillWidth: true
        spacing: 8

        Label {
            objectName: "clientFreed"
            Layout.fillWidth: true
            text: view.file.freed || ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: view.theme.warm
        }
        Button {
            objectName: "clientFreedRead"
            flat: true
            text: view.sioul.text("clients-freed-read")
            onClicked: view.page.act("freed-read", { client: view.file.id })
        }
    }

    // What two devices changed at once: the other version, whole, until something is said of it.
    ColumnLayout {
        objectName: "clientOthers"
        visible: (view.file.others || []).length > 0
        Layout.fillWidth: true
        spacing: 6

        DetailHead {
            theme: view.theme
            text: view.sioul.text("clients-others")
        }
        Label {
            Layout.fillWidth: true
            text: view.sioul.text("clients-others-about")
            wrapMode: Text.Wrap
            color: view.theme.muted
        }
        Repeater {
            model: view.file.others || []

            delegate: ColumnLayout {
                id: other

                required property var modelData

                function settle(choice) {
                    view.page.act("other", { client: view.file.id, path: other.modelData.path, choice: choice })
                }

                objectName: "clientOther"
                Layout.fillWidth: true
                Layout.topMargin: 6
                spacing: 4

                Label {
                    Layout.fillWidth: true
                    text: other.modelData.what
                    textFormat: Text.PlainText
                    font.weight: Font.DemiBold
                    wrapMode: Text.Wrap
                    color: view.theme.text
                }
                Label {
                    Layout.fillWidth: true
                    text: [other.modelData.when, other.modelData.gone ? view.sioul.text("clients-others-gone") : ""].filter(t => t !== "").join("  ·  ")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: view.theme.muted
                }
                Label {
                    objectName: "clientOtherText"
                    Layout.fillWidth: true
                    text: other.modelData.text
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: view.theme.text
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: 8

                    Button {
                        objectName: "clientOtherBoth"
                        visible: other.modelData.part === "note" && !other.modelData.gone
                        text: view.sioul.text("clients-other-both")
                        onClicked: other.settle("both")
                    }
                    Button {
                        objectName: "clientOtherUse"
                        text: view.sioul.text(other.modelData.gone ? "clients-other-put-back" : "clients-other-use")
                        onClicked: other.settle("use")
                    }
                    Button {
                        objectName: "clientOtherLeave"
                        flat: true
                        text: view.sioul.text("clients-other-leave")
                        onClicked: other.settle("leave")
                    }
                }
            }
        }
    }

    // Who they are.
    Repeater {
        model: view.file.cards || []

        delegate: ThingLine {
            required property var modelData

            objectName: "clientCard"
            title: modelData.name
            says: modelData.line
            onClicked: view.window.openContact(modelData.key)
        }
    }
    Fold {
        visible: (view.file.billing || []).length > 0
        Layout.fillWidth: true
        theme: view.theme
        title: view.sioul.text("clients-billing")

        Label {
            text: (view.file.billing || []).join("\n")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: view.theme.text
        }
    }

    // What is tied to them.
    DetailHead {
        visible: (view.file.tied || []).length > 0
        theme: view.theme
        text: view.sioul.text("clients-tied")
    }
    Repeater {
        model: view.file.tied || []

        delegate: RowLayout {
            id: tied

            required property var modelData
            // An appointment's times that are over: what a session is written on, or the one written.
            readonly property var past: (view.file.past || {})[tied.modelData.uri] || []
            readonly property bool written: tied.past.length === 1 && (tied.past[0].row || "") !== ""

            Layout.fillWidth: true
            spacing: 0

            ThingLine {
                objectName: "clientTied"
                title: tied.modelData.title
                says: [tied.modelData.date, tied.modelData.detail, tied.written ? view.sioul.text("clients-session-written") : ""].filter(t => (t || "") !== "").join("  ·  ")
                onClicked: view.window.openThing({ uri: tied.modelData.uri, kind: tied.modelData.kind, key: tied.modelData.key, title: tied.modelData.title, start: tied.modelData.when })
            }
            ToolButton {
                id: tiedMore

                objectName: "clientTiedMenu"
                visible: tied.past.length > 0
                icon.name: "overflow-menu"
                icon.color: view.theme.text
                Accessible.name: view.sioul.text("ui-more")
                onClicked: {
                    pastMenu.past = tied.past
                    pastMenu.popup(tiedMore, 0, tiedMore.height)
                }
            }
        }
    }
    // The session of each time that is over, one line each, the latest first.
    SioulMenu {
        id: pastMenu

        property var past: []

        Instantiator {
            model: pastMenu.past

            delegate: MenuItem {
                id: time

                required property var modelData
                readonly property string does: (time.modelData.row || "") !== "" ? "clients-session-open" : "clients-session-write"

                objectName: "clientPastSession"
                text: pastMenu.past.length === 1 ? view.sioul.text(time.does) : view.theme.plain(view.sioul.textWith(time.does + "-of", "day", time.modelData.day))
                onTriggered: view.page.openSession(time.modelData)
            }
            onObjectAdded: (index, object) => pastMenu.insertItem(index, object)
            onObjectRemoved: (index, object) => pastMenu.removeItem(object)
        }
    }

    // Their file.
    DetailHead {
        theme: view.theme
        text: view.sioul.text("clients-file")
    }
    Label {
        objectName: "clientElsewhere"
        visible: view.file.elsewhere === true
        Layout.fillWidth: true
        text: view.sioul.text("clients-error-not-here")
        wrapMode: Text.Wrap
        color: view.theme.muted
    }
    // Nothing kept yet: one inviting line, which starts their description.
    Button {
        objectName: "clientInvite"
        Layout.fillWidth: true
        Layout.maximumWidth: implicitWidth
        visible: view.holds && view.file.used !== true && !view.writing
        flat: true
        text: view.sioul.text("clients-file-invite")
        onClicked: view.write()
    }
    Description {
        objectName: "clientWords"
        visible: view.holds && !view.writing && (view.file.description || "") !== ""
        Layout.fillWidth: true
        sioul: view.sioul
        theme: view.theme
        window: view.window
        markdown: view.file.description || ""
    }
    MarkdownBar {
        visible: view.writing
        Layout.fillWidth: true
        sioul: view.sioul
        theme: view.theme
        field: words
    }
    MarkdownField {
        id: words

        objectName: "clientWordsField"
        visible: view.writing
        Layout.fillWidth: true
        Layout.minimumHeight: 120
        theme: view.theme
        placeholderText: view.sioul.text("clients-description-hint")
        Accessible.name: view.sioul.text("clients-description")
        onFinished: view.saveWords()
    }
    Flow {
        visible: view.writing
        Layout.fillWidth: true
        spacing: 8

        Button {
            objectName: "clientWordsSave"
            highlighted: true
            text: view.sioul.text("ui-save")
            onClicked: view.saveWords()
        }
        Button {
            flat: true
            text: view.sioul.text("ui-cancel")
            onClicked: view.writing = false
        }
    }
    // What can be added to it.
    Flow {
        visible: view.holds && !view.writing
        Layout.fillWidth: true
        spacing: 4

        Button {
            objectName: "clientDescribe"
            visible: view.file.used === true
            flat: true
            icon.name: "document-edit"
            icon.color: view.theme.text
            text: view.sioul.text("clients-description")
            onClicked: view.write()
        }
        Repeater {
            model: view.kinds

            delegate: Button {
                required property var modelData

                objectName: "clientAddRow"
                flat: true
                icon.name: "list-add"
                icon.color: view.theme.text
                text: view.theme.plain(modelData.name)
                Accessible.name: view.sioul.textWith("clients-add-record", "kind", modelData.name)
                onClicked: view.page.openRow(view.file.id, modelData.id, "", null)
            }
        }
        Button {
            objectName: "clientAddNote"
            flat: true
            icon.name: "list-add"
            icon.color: view.theme.text
            text: view.sioul.text("clients-note")
            onClicked: view.page.openNote(view.file.id, "", "")
        }
        Button {
            objectName: "clientAttach"
            flat: true
            icon.name: "mail-attachment"
            icon.color: view.theme.text
            text: view.sioul.text("ui-attach")
            onClicked: view.page.attach()
        }
        Button {
            objectName: "clientTemplates"
            flat: true
            text: view.sioul.text("clients-templates")
            onClicked: view.page.openTemplates()
        }
    }
    // The records, a fold a kind, the newest first.
    Repeater {
        model: view.records

        delegate: Fold {
            id: database

            required property var modelData

            objectName: "clientDatabase"
            Layout.fillWidth: true
            theme: view.theme
            title: database.modelData.name
            open: true

            ColumnLayout {
                spacing: 0

                Repeater {
                    model: database.modelData.rows

                    delegate: ThingLine {
                        required property var modelData

                        objectName: "clientRecord"
                        title: modelData.day
                        says: view.said(modelData.line, modelData.health)
                        onClicked: view.page.openRow(view.file.id, modelData.kind, modelData.id, null)
                    }
                }
            }
        }
    }
    // The folders with something in them; what is in none first, under no name.
    Repeater {
        model: view.folders

        delegate: Fold {
            id: folder

            required property var modelData
            readonly property bool pointed: view.page.pointed !== "" && folder.modelData.files.some(f => f.id === view.page.pointed)

            onPointedChanged: if (folder.pointed) folder.open = true
            objectName: "clientFolder"
            Layout.fillWidth: true
            theme: view.theme
            title: [folder.modelData.name !== "" ? folder.modelData.name : view.sioul.text("clients-no-folder"), folder.modelData.says].filter(t => (t || "") !== "").join("  ·  ")
            open: true

            ColumnLayout {
                spacing: 0

                Repeater {
                    model: folder.modelData.notes

                    delegate: ThingLine {
                        required property var modelData

                        objectName: "clientNote"
                        title: modelData.title
                        says: view.said(modelData.day, modelData.health)
                        onClicked: view.page.openNote(view.file.id, modelData.id, folder.modelData.id)
                    }
                }
                Repeater {
                    model: folder.modelData.files

                    delegate: RowLayout {
                        id: attached

                        required property var modelData

                        Layout.fillWidth: true
                        spacing: 0

                        ThingLine {
                            id: attachedLine

                            // Asked by its address: in sight, with the keyboard on it.
                            readonly property bool pointed: view.page.pointed === attached.modelData.id

                            function point() {
                                if (!attachedLine.pointed)
                                    return
                                view.page.pointed = ""
                                view.page.bringInSight(attachedLine)
                                attachedLine.forceActiveFocus(Qt.TabFocusReason)
                            }
                            onPointedChanged: Qt.callLater(attachedLine.point)
                            Component.onCompleted: Qt.callLater(attachedLine.point)

                            objectName: "clientAttachment"
                            title: attached.modelData.name
                            says: view.said(attached.modelData.line, attached.modelData.health)
                            onClicked: view.page.openFile(attached.modelData.id)
                        }
                        ToolButton {
                            id: attachedMore

                            objectName: "clientAttachmentMenu"
                            icon.name: "overflow-menu"
                            icon.color: view.theme.text
                            Accessible.name: view.sioul.text("ui-more")
                            onClicked: {
                                fileMenu.asked = attached.modelData
                                fileMenu.inFolder = folder.modelData.id
                                fileMenu.popup(attachedMore, 0, attachedMore.height)
                            }
                        }
                    }
                }
            }
        }
    }
    SioulMenu {
        id: fileMenu

        property var asked: ({})
        property string inFolder: ""

        MenuItem {
            text: view.sioul.text("ui-save-as")
            onTriggered: view.page.saveFile(fileMenu.asked.id, fileMenu.asked.name)
        }
        // Its health mark; its folder's is said, and not taken off here.
        MenuItem {
            objectName: "clientAttachmentHealth"
            enabled: (fileMenu.asked.health_by || "") === ""
            text: !enabled ? view.theme.plain(fileMenu.asked.health_by) : view.sioul.text(fileMenu.asked.marked === true ? "clients-health-unmark" : "clients-health-mark")
            onTriggered: view.page.act("health", { client: view.file.id, id: fileMenu.asked.id, on: fileMenu.asked.marked !== true, generation: fileMenu.asked.read || "" })
        }
        // The other folders of the file, one line each: « Move to: Consents ».
        Instantiator {
            model: (view.file.folders || []).filter(f => f.id !== fileMenu.inFolder)

            delegate: MenuItem {
                id: elsewhere

                required property var modelData

                objectName: "clientAttachmentMove"
                text: elsewhere.modelData.id === "" ? view.sioul.text("clients-move-out") : view.theme.plain(view.sioul.textWith("clients-move-to", "folder", elsewhere.modelData.name).replace(/&/g, "&&"))
                onTriggered: view.page.act("move", { client: view.file.id, id: fileMenu.asked.id, folder: elsewhere.modelData.id })
            }
            onObjectAdded: (index, object) => fileMenu.insertItem(2 + index, object)
            onObjectRemoved: (index, object) => fileMenu.removeItem(object)
        }
        MenuItem {
            text: view.sioul.text("ui-remove")
            onTriggered: view.page.act("remove", { what: "file", client: view.file.id, id: fileMenu.asked.id })
        }
    }

    // What happened, on one line of time.
    Fold {
        objectName: "clientHistory"
        visible: (view.file.history || []).length > 0
        Layout.fillWidth: true
        theme: view.theme
        title: view.sioul.text("clients-history")

        ColumnLayout {
            spacing: 0

            Repeater {
                model: view.file.history || []

                delegate: ThingLine {
                    required property var modelData

                    objectName: "clientMoment"
                    title: modelData.title
                    says: [modelData.date, modelData.detail].filter(t => (t || "") !== "").join("  ·  ")
                    onClicked: {
                        const at = (modelData.key || "").split("/")
                        if (modelData.kind === "row" && at.length === 2)
                            view.page.openRow(view.file.id, at[0], at[1], null)
                        else if (modelData.kind === "client-note")
                            view.page.openNote(view.file.id, modelData.key, "")
                        else
                            view.window.openThing({ uri: modelData.uri, kind: modelData.kind, key: modelData.key, title: modelData.title, start: modelData.when })
                    }
                }
            }
        }
    }
}
