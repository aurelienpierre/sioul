// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Letters ▸ ⚙ ▸ « Your own envelopes » (docs/letters.md, "An envelope of your own"): those
// measured, each a line; and one form, to add one or change it: its name, its paper, its fold,
// the sheet to print that measures its window, and the four numbers read on it. Read and
// written off the window's thread (`actOff` "letter-envelopes", `writing::envelopes`).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: block

    required property var sioul
    required property var theme
    // What it is, in a sentence: the setting's own, said first.
    property string about: ""
    // [{id, line, name, paper, folded, left, top, right, bottom}].
    property var list: []
    property string problem: ""
    // The one in the form; null, the form closed.
    property var form: null

    readonly property ActsOff acts: ActsOff {
        sioul: block.sioul
    }

    function ask(verb, args, then) {
        const asked = Object.assign({ verb: verb }, args)
        block.acts.act("letter-envelopes", asked, () => block.sioul.letterEnvelopes ? block.sioul.letterEnvelopes(JSON.stringify(asked)) : "{}", answer => {
            block.list = answer.list || []
            block.problem = answer.problem || ""
            if (then && block.problem === "")
                then(answer)
        })
    }

    function open(envelope) {
        block.problem = ""
        block.form = Object.assign({ id: "", name: "", paper: "a4", folded: 3, left: 0, top: 0, right: 0, bottom: 0 }, envelope)
        nameField.text = block.form.name
        nameField.forceActiveFocus()
    }

    function set(key, value) {
        const next = Object.assign({}, block.form)
        next[key] = value
        block.form = next
    }

    function save() {
        const typed = Object.assign({}, block.form, { name: nameField.text })
        const envelope = {}
        for (const key of ["name", "paper", "folded", "left", "top", "right", "bottom"])
            envelope[key] = typed[key]
        block.ask("keep", { id: typed.id, envelope: envelope }, () => block.form = null)
    }

    spacing: 6
    Component.onCompleted: block.ask("read", {}, null)

    Label {
        visible: block.about !== ""
        Layout.fillWidth: true
        text: block.about
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: block.theme.muted
    }
    Repeater {
        model: block.form === null ? block.list : []

        delegate: RowLayout {
            id: one

            required property var modelData

            Layout.fillWidth: true
            spacing: 6

            Button {
                objectName: "ownEnvelope:" + one.modelData.id
                Layout.fillWidth: true
                flat: true
                text: block.theme.plain(one.modelData.line)
                contentItem: Label {
                    text: one.modelData.line
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    color: block.theme.text
                }
                onClicked: block.open(one.modelData)
            }
        }
    }
    Button {
        objectName: "ownEnvelopeAdd"
        visible: block.form === null
        text: block.sioul.text("letter-envelope-add")
        onClicked: block.open({})
    }

    ColumnLayout {
        visible: block.form !== null
        Layout.fillWidth: true
        spacing: 6

        TextField {
            id: nameField

            objectName: "ownEnvelopeName"
            Layout.fillWidth: true
            placeholderText: block.sioul.text("letter-envelope-name-hint")
            Accessible.name: block.sioul.text("letter-envelope-name")
        }
        Flow {
            Layout.fillWidth: true
            spacing: 6

            ComboBox {
                id: paperBox

                objectName: "ownEnvelopePaper"
                textRole: "label"
                valueRole: "id"
                model: ["a4", "letter"].map(id => ({ id: id, label: block.sioul.text("letter-envelope-paper-" + id) }))
                currentIndex: block.form !== null && block.form.paper === "letter" ? 1 : 0
                Accessible.name: block.sioul.text("letter-envelope-paper")
                onActivated: block.set("paper", currentValue)
            }
            ComboBox {
                id: foldBox

                objectName: "ownEnvelopeFolded"
                textRole: "label"
                valueRole: "id"
                model: [3, 2, 1].map(n => ({ id: n, label: block.sioul.text("letter-envelope-folded-" + n) }))
                currentIndex: block.form !== null ? Math.max(0, [3, 2, 1].indexOf(block.form.folded)) : 0
                Accessible.name: block.sioul.text("letter-envelope-folded")
                onActivated: block.set("folded", currentValue)
            }
            Button {
                objectName: "ownEnvelopeSheet"
                text: block.sioul.text("letter-envelope-sheet")
                onClicked: block.ask("sheet", { paper: block.form.paper, folded: block.form.folded }, answer => {
                    if ((answer.file || "") !== "")
                        Qt.openUrlExternally(block.theme.fileUrl(answer.file))
                })
            }
        }
        Label {
            Layout.fillWidth: true
            text: block.sioul.text("letter-envelope-sheet-help")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: block.theme.muted
        }
        Label {
            Layout.fillWidth: true
            text: block.sioul.text("letter-envelope-shows")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: block.theme.text
        }
        GridLayout {
            columns: 2
            columnSpacing: 12
            rowSpacing: 6

            Repeater {
                model: ["left", "right", "top", "bottom"]

                delegate: ColumnLayout {
                    id: side

                    required property string modelData

                    spacing: 2

                    Label {
                        text: block.sioul.text("letter-envelope-" + side.modelData)
                        color: block.theme.muted
                    }
                    SpinBox {
                        objectName: "ownEnvelope-" + side.modelData
                        from: 0
                        to: 300
                        editable: true
                        value: block.form !== null ? block.form[side.modelData] : 0
                        Accessible.name: block.sioul.text("letter-envelope-" + side.modelData)
                        onValueModified: block.set(side.modelData, value)
                    }
                }
            }
        }
        Flow {
            Layout.fillWidth: true
            spacing: 6

            Button {
                objectName: "ownEnvelopeSave"
                text: block.sioul.text("ui-save")
                onClicked: block.save()
            }
            Button {
                text: block.sioul.text("ui-cancel")
                onClicked: {
                    block.problem = ""
                    block.form = null
                }
            }
            Button {
                objectName: "ownEnvelopeRemove"
                visible: block.form !== null && block.form.id !== ""
                flat: true
                text: block.sioul.text("letter-envelope-remove")
                onClicked: block.ask("remove", { id: block.form.id }, () => block.form = null)
            }
        }
    }
    Label {
        objectName: "ownEnvelopeProblem"
        visible: block.problem !== ""
        Layout.fillWidth: true
        text: block.problem
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: block.theme.warm
    }
}
