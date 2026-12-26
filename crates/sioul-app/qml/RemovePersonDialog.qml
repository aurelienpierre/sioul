// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// "Remove…" (docs/persons.md): before anything is done, what points at the
// person now (their papers, letters, budgets, sites, agendas and ties, by
// count), what becomes of them (their papers, letters, sites and ties
// yours, or left to no one with the papers keeping the name as written),
// and what stays (budgets for nobody, agendas under their name, cards in
// the address book; their switches for agents go with them). Removed, the
// household says so with Undo. You are never offered here.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: dialog

    required property var sioul
    required property var theme
    // persons::removal: {id, name, papers, letters, budgets, sites, agendas, cards, links, health}.
    property var shown: null
    property string problem: ""
    readonly property var counted: dialog.shown ? ["papers", "letters", "budgets", "sites", "agendas", "links"].filter(k => (dialog.shown[k] || 0) > 0).map(k => dialog.sioul.textCounted("person-remove-" + k, dialog.shown[k])) : []
    // Something to hand over: you choose to whom.
    readonly property bool handed: dialog.shown !== null && (dialog.shown.papers + dialog.shown.letters + dialog.shown.sites + dialog.shown.links) > 0

    // Removed: the line the household says, and its Undo's token.
    signal removed(string id, string line, string undo)

    // What points at them, read off the window's thread (`ask("person-removal")`, review 63
    // R63-10): the dialog opens on its answer for the person asked; a later answer for the
    // person shown (made after a change) takes its place; you or someone gone ("null"): nothing.
    readonly property Asked removalAsk: Asked {
        sioul: dialog.sioul
        kind: "person-removal"
        onArrived: text => dialog.heard(text)
    }
    // The person asked, until their answer opened the dialog.
    property string wanted: ""

    function ask(id) {
        dialog.problem = ""
        toMe.checked = true
        dialog.wanted = id
        dialog.removalAsk.args = JSON.stringify({ id: id })
        dialog.removalAsk.againSaid()
    }
    function heard(text) {
        const read = JSON.parse(text || "null")
        if (!read)
            return
        if (read.id === dialog.wanted) {
            dialog.wanted = ""
            dialog.shown = read
            dialog.open()
        } else if (dialog.opened && dialog.shown !== null && read.id === dialog.shown.id) {
            dialog.shown = read
        }
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(460, (parent ? dialog.roomWidth : 460) - 2 * dialog.theme.gap)
    title: dialog.shown ? dialog.theme.plain(dialog.sioul.textWith("person-remove-title", "name", dialog.shown.name)) : ""

    contentItem: ColumnLayout {
        spacing: 8

        Label {
            objectName: "personRemovePoints"
            Layout.fillWidth: true
            text: dialog.shown ? (dialog.counted.length > 0 ? dialog.sioul.textWith("person-remove-points", "name", dialog.shown.name) + " " + dialog.counted.join(", ") + "." : dialog.sioul.textWith("person-remove-nothing", "name", dialog.shown.name)) : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: dialog.theme.text
        }
        RadioButton {
            id: toMe

            objectName: "personRemoveToMe"
            visible: dialog.handed
            Layout.fillWidth: true
            checked: true
            text: dialog.sioul.text("person-remove-to-me")
        }
        RadioButton {
            id: toNobody

            objectName: "personRemoveToNobody"
            visible: dialog.handed
            Layout.fillWidth: true
            text: dialog.sioul.text("person-remove-to-nobody")
        }
        Label {
            Layout.fillWidth: true
            text: dialog.sioul.text("person-remove-stays")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: 13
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
    footer: DialogButtonBox {
        Button {
            objectName: "personRemoveDo"
            text: dialog.shown ? dialog.theme.plain(dialog.sioul.textWith("person-remove-do", "name", dialog.shown.name)) : ""
            DialogButtonBox.buttonRole: DialogButtonBox.ApplyRole
            onClicked: {
                const done = JSON.parse(dialog.sioul.removePerson(dialog.shown.id, !dialog.handed || toMe.checked) || "{}")
                if (done.error) {
                    dialog.problem = done.error
                    return
                }
                const id = dialog.shown.id
                dialog.close()
                dialog.removed(id, done.line || "", done.undo || "")
            }
        }
        Button {
            text: dialog.sioul.text("ui-cancel")
            highlighted: true
            DialogButtonBox.buttonRole: DialogButtonBox.RejectRole
        }
    }
}
