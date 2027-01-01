// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The clients' templates (ClientsPage.qml; `clients::template`): the folders
// and the kinds of records every client's file offers. « Partir de… » a trade
// first, while there is none; then each folder and each kind, renamed, taken
// out or brought back, and a kind's own fields. Taking one out hides it for
// what comes next: nothing a file holds is lost. Each change is made at once,
// with « Annuler ».

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: dialog

    // The page it stands on (ClientsPage.qml): its acts.
    required property var page
    required property var sioul
    required property var theme

    property var shown: ({ folders: [], kinds: [], starts: [], types: [] })
    property string problem: ""
    readonly property bool blank: dialog.shown.folders.length === 0 && dialog.shown.kinds.length === 0

    readonly property Asked templatesAsk: Asked {
        sioul: dialog.sioul
        kind: "clients-templates"
        onArrived: text => dialog.shown = JSON.parse(text)
    }

    function begin() {
        dialog.problem = ""
        dialog.templatesAsk.again()
        dialog.open()
    }
    function act(name, asked) {
        dialog.problem = ""
        dialog.page.act(name, asked, answer => {
            dialog.problem = answer.problem
            dialog.templatesAsk.again()
        })
    }
    function evolve(what, does, more) {
        dialog.act("template", Object.assign({ what: what, does: does }, more))
    }

    Connections {
        target: dialog.sioul
        ignoreUnknownSignals: true

        function onClientsChanged() {
            if (dialog.visible)
                dialog.templatesAsk.again()
        }
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(620, (parent ? dialog.roomWidth : 620) - 2 * dialog.theme.gap)
    title: dialog.sioul.text("clients-templates")

    header: DialogHead {
        sioul: dialog.sioul
        theme: dialog.theme
        title: dialog.title
        closes: false
    }

    // One of them: its name, changed in place, and « Retirer » or « Remettre ».
    component NameLine: RowLayout {
        id: line

        property string name: ""
        property string says: ""
        property bool removed: false

        signal renamed(string name)
        signal removeAsked
        signal backAsked

        Layout.fillWidth: true
        spacing: 4

        FormField {
            id: nameField

            objectName: "templateName"
            Layout.fillWidth: true
            enabled: !line.removed
            given: [line.name]
            Accessible.name: line.name
            onEditingFinished: {
                const typed = nameField.text.trim()
                if (typed !== "" && typed !== line.name)
                    line.renamed(typed)
                else
                    nameField.kept.show()
            }
        }
        Label {
            visible: line.says !== ""
            text: line.says
            textFormat: Text.PlainText
            color: dialog.theme.muted
        }
        Button {
            objectName: "templateRemove"
            flat: true
            text: line.removed ? dialog.sioul.text("clients-template-back") : dialog.sioul.text("ui-remove")
            Accessible.name: text + ": " + line.name
            onClicked: line.removed ? line.backAsked() : line.removeAsked()
        }
    }
    // A new one, by its name.
    component AddLine: RowLayout {
        id: adding

        property string hint: ""
        // The types a field can be; none, no choice.
        property var types: []

        signal added(string name, string type)

        function add() {
            const typed = nameNew.text.trim()
            if (typed === "")
                return
            adding.added(typed, adding.types.length > 0 ? adding.types[typeNew.currentIndex].id : "")
            nameNew.text = ""
        }

        Layout.fillWidth: true
        spacing: 4

        TextField {
            id: nameNew

            objectName: "templateNew"
            Layout.fillWidth: true
            placeholderText: dialog.theme.plain(adding.hint)
            Accessible.name: adding.hint
            onAccepted: adding.add()
        }
        PlainComboBox {
            id: typeNew

            objectName: "templateNewType"
            visible: adding.types.length > 0
            model: adding.types.map(t => dialog.theme.plain(t.name))
            Accessible.name: dialog.sioul.text("clients-field-type")
        }
        Button {
            objectName: "templateAdd"
            enabled: nameNew.text.trim() !== ""
            text: dialog.sioul.text("ui-add")
            onClicked: adding.add()
        }
    }

    contentItem: ScrollView {
        id: scroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: scroll.availableWidth
            spacing: 6

            // A trade's folders and records, to begin with.
            Fold {
                objectName: "templateStarts"
                Layout.fillWidth: true
                theme: dialog.theme
                title: dialog.sioul.text("clients-start-from")
                folds: !dialog.blank

                Flow {
                    spacing: 8

                    Repeater {
                        model: dialog.shown.starts

                        delegate: Button {
                            required property var modelData

                            objectName: "templateStart"
                            text: dialog.theme.plain(modelData.name)
                            ToolTip.visible: hovered && (modelData.about || "") !== ""
                            ToolTip.text: dialog.theme.plain(modelData.about || "")
                            Accessible.description: modelData.about || ""
                            onClicked: dialog.act("start", { trade: modelData.id })
                        }
                    }
                }
            }
            DetailHead {
                theme: dialog.theme
                text: dialog.sioul.text("clients-records")
            }
            KeptRows {
                id: kindRows

                keyOf: kind => kind.id
                list: dialog.shown.kinds

                delegate: ColumnLayout {
                    id: kind

                    required property int rowKey
                    readonly property var modelData: kindRows.entry(kind.rowKey)

                    objectName: "templateKind"
                    Layout.fillWidth: true
                    spacing: 2

                    NameLine {
                        name: kind.modelData.name
                        removed: kind.modelData.removed
                        onRenamed: name => dialog.evolve("kind", "rename", { id: kind.modelData.id, name: name })
                        onRemoveAsked: dialog.evolve("kind", "remove", { id: kind.modelData.id })
                        onBackAsked: dialog.evolve("kind", "back", { id: kind.modelData.id })
                    }
                    Fold {
                        objectName: "templateFields"
                        visible: !kind.modelData.removed
                        Layout.fillWidth: true
                        Layout.leftMargin: dialog.theme.indent
                        theme: dialog.theme
                        title: dialog.sioul.text("clients-fields")
                        name: dialog.sioul.text("clients-fields") + ": " + kind.modelData.name

                        ColumnLayout {
                            spacing: 2

                            WrapCheckBox {
                                objectName: "templateAppointments"
                                Layout.fillWidth: true
                                text: dialog.sioul.text("clients-kind-appointments")
                                checked: kind.modelData.appointments === true
                                onToggled: dialog.evolve("kind", "appointments", { id: kind.modelData.id, on: checked })
                            }
                            KeptRows {
                                id: fieldRows

                                keyOf: field => field.id
                                list: kind.modelData.fields

                                delegate: ColumnLayout {
                                    id: field

                                    required property int rowKey
                                    readonly property var modelData: fieldRows.entry(field.rowKey)

                                    Layout.fillWidth: true
                                    spacing: 2

                                    NameLine {
                                        name: field.modelData.name
                                        says: field.modelData.type_words
                                        removed: field.modelData.removed
                                        onRenamed: name => dialog.evolve("field", "rename", { "in": kind.modelData.id, id: field.modelData.id, name: name })
                                        onRemoveAsked: dialog.evolve("field", "remove", { "in": kind.modelData.id, id: field.modelData.id })
                                        onBackAsked: dialog.evolve("field", "back", { "in": kind.modelData.id, id: field.modelData.id })
                                    }
                                    Label {
                                        visible: (field.modelData.choices || []).length > 0
                                        Layout.fillWidth: true
                                        Layout.leftMargin: dialog.theme.indent
                                        text: (field.modelData.choices || []).join(", ")
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        color: dialog.theme.muted
                                    }
                                    AddLine {
                                        visible: !field.modelData.removed && (field.modelData.type === "choice" || field.modelData.type === "choices")
                                        Layout.leftMargin: dialog.theme.indent
                                        hint: dialog.sioul.text("clients-choice-new")
                                        onAdded: name => dialog.evolve("choice", "add", { "in": kind.modelData.id, id: field.modelData.id, name: name })
                                    }
                                }
                            }
                            AddLine {
                                objectName: "templateFieldAdd"
                                hint: dialog.sioul.text("clients-field-new")
                                types: dialog.shown.types
                                onAdded: (name, type) => dialog.evolve("field", "add", { "in": kind.modelData.id, name: name, type: type })
                            }
                        }
                    }
                }
            }
            AddLine {
                objectName: "templateKindAdd"
                hint: dialog.sioul.text("clients-record-new")
                onAdded: name => dialog.evolve("kind", "add", { name: name })
            }
            DetailHead {
                theme: dialog.theme
                text: dialog.sioul.text("clients-folders")
            }
            KeptRows {
                id: folderRows

                list: dialog.shown.folders
                keyOf: folder => folder.id

                delegate: NameLine {
                    required property int rowKey
                    readonly property var modelData: folderRows.entry(rowKey)

                    objectName: "templateFolder"
                    name: modelData.name
                    removed: modelData.removed
                    onRenamed: name => dialog.evolve("folder", "rename", { id: modelData.id, name: name })
                    onRemoveAsked: dialog.evolve("folder", "remove", { id: modelData.id })
                    onBackAsked: dialog.evolve("folder", "back", { id: modelData.id })
                }
            }
            AddLine {
                objectName: "templateFolderAdd"
                hint: dialog.sioul.text("clients-folder-new")
                onAdded: name => dialog.evolve("folder", "add", { name: name })
            }
        }
    }

    footer: DialogFoot {
        sioul: dialog.sioul
        theme: dialog.theme
        mainText: dialog.sioul.text("ui-close")
        cancels: false
        problem: dialog.problem
        onAccepted: dialog.close()
        onRejected: dialog.close()
    }
}
