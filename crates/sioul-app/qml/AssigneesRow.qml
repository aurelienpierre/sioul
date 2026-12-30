// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Whom a task is assigned to (TaskPanel.qml, docs/tasks.md "Assigned to"):
// each person's name, selected and copied as a message's people are
// (PersonText.qml: a right click or a long press gives the name, the
// address, or both), taken off with ×; one more typed in a field that
// completes from the contacts (AddressField.qml). The people go back as
// [{name, address, contact}]; the card of an address is found when saved.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic

Flow {
    id: row

    required property var sioul
    required property var theme
    // [{name, address, contact}], as the task has them.
    property var people: []
    // Whether they may be changed here.
    property bool editable: false
    // The row's words before the people (a task's « Assignée à », a journey's « Qui conduit »).
    property string title: row.sioul.text("task-assigned-to")

    // The guests of the event the task is before, by address: « Les invités de l'événement »
    // completes the field and assigns them all in one press (shared supplies §4.7).
    property var guests: []

    // The whole list after a change.
    signal changed(var people)

    // "Name <address>, other@example.org" as people, each address once,
    // none already in `people`; words with no address are left out.
    function parse(words) {
        const out = []
        for (const part of words.split(/[,;]/)) {
            const pair = part.match(/^\s*"?([^"<]*?)"?\s*<([^>]+)>\s*$/)
            const name = pair ? pair[1].trim() : ""
            const address = (pair ? pair[2] : part).trim().replace(/^mailto:/i, "").toLowerCase()
            const known = row.people.concat(out)
            if (address.indexOf("@") > 0 && !known.some(p => (p.address || "").toLowerCase() === address))
                out.push({ name: name, address: address, contact: "" })
        }
        return out
    }

    // What the field holds, added; the field emptied.
    function addTyped() {
        const more = row.parse(field.text)
        field.text = ""
        if (more.length > 0)
            row.changed(row.people.concat(more))
    }

    function remove(index) {
        row.changed(row.people.filter((p, i) => i !== index))
    }

    visible: row.editable || row.people.length > 0
    spacing: 6

    Label {
        objectName: "assignedTitle"
        height: field.visible ? field.implicitHeight : implicitHeight
        verticalAlignment: Text.AlignVCenter
        text: row.title
        textFormat: Text.PlainText
        color: row.theme.muted
    }
    Repeater {
        model: row.people

        delegate: Row {
            id: one

            required property var modelData
            required property int index

            // As high as the field: the words of the row on one line, whatever their button.
            height: field.visible ? field.implicitHeight : implicitHeight
            spacing: 2

            PersonText {
                objectName: "assignedPerson"
                anchors.verticalCenter: parent.verticalCenter
                sioul: row.sioul
                theme: row.theme
                name: one.modelData.name || ""
                address: one.modelData.address || ""
                // A name where there is one; its address in its menu.
                text: one.modelData.name || one.modelData.address || ""
                widest: 220
            }
            Button {
                objectName: "assignedRemove"
                anchors.verticalCenter: parent.verticalCenter
                visible: row.editable
                flat: true
                text: "×"
                Accessible.name: row.sioul.textWith("task-assigned-remove", "name", one.modelData.name || one.modelData.address || "")
                onClicked: row.remove(one.index)
            }
        }
    }
    AddressField {
        id: field

        objectName: "assignedAdd"
        visible: row.editable
        width: 220
        sioul: row.sioul
        theme: row.theme
        placeholderText: "+ " + row.sioul.text("task-assigned-add")
        Accessible.name: row.sioul.text("task-assigned-add")
        lead: row.guests.some(g => !row.people.some(p => (p.address || "").toLowerCase() === g)) ? row.sioul.text("prepare-guests") : ""
        onPicked: row.addTyped()
        onAccepted: row.addTyped()
        onLeadPicked: row.changed(row.people.concat(row.guests.filter(g => !row.people.some(p => (p.address || "").toLowerCase() === g)).map(g => ({ name: "", address: g, contact: "" }))))
    }
}
