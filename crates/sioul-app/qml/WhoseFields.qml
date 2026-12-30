// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Whose an agenda is (docs/client.md, "Several agendas"), asked by the forms
// that make one: Agenda ⚙'s "New agenda…" and "Subscribe to a calendar…",
// Tasks ⚙'s "New task list…", and Settings ▸ Extensions when an extension's
// agenda gets a new calendar. The same one choice as on each agenda's row
// (AgendasSetup.qml): yours, one of your people by name, someone new (the
// caller opens a new person's side card), a contact by name or address, or
// made by a program. A person's relation, set on that person's page, says the
// rest. It keeps nothing: the form holds the choice until it makes the agenda.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: fields

    required property var sioul
    required property var theme
    // Your people, [{id, name}]: `agenda::setup`'s `persons.someone`.
    property var people: []
    // "me", "program", "contact", or a person's address, `sioul:person/<id>`.
    property string owner: "me"
    // The contact, as typed or completed.
    property string contact: ""

    signal ownerChosen(string owner)
    signal contactGiven(string words)
    signal newPersonAsked

    readonly property var choices: ["me"].concat(fields.people.map(p => "sioul:person/" + p.id)).concat(["new", "contact", "program"])
    readonly property var labels: fields.choices.map((c, i) => i > 0 && i <= fields.people.length ? fields.theme.plain(fields.people[i - 1].name) : fields.sioul.text(({ me: "agenda-whose-short-yours", new: "agenda-owner-new-person", contact: "together-contact", program: "agenda-whose-short-shared" })[c]))

    spacing: fields.theme.labelGap

    Label {
        text: fields.sioul.text("agenda-whose")
        color: fields.theme.text
    }
    PlainComboBox {
        id: choice

        objectName: "agendaWhose"
        Layout.fillWidth: true
        model: fields.labels
        currentIndex: Math.max(0, fields.choices.indexOf(fields.owner))
        Accessible.name: fields.sioul.text("agenda-whose")
        onActivated: index => {
            const chosen = fields.choices[index]
            // Someone new: the choice stays until that person is made.
            if (chosen === "new")
                fields.newPersonAsked()
            else if (chosen !== fields.owner)
                fields.ownerChosen(chosen)
            choice.currentIndex = Qt.binding(() => Math.max(0, fields.choices.indexOf(fields.owner)))
        }
    }
    AddressField {
        id: contactField

        objectName: "agendaOwnerContact"
        visible: fields.owner === "contact"
        Layout.fillWidth: true
        sioul: fields.sioul
        theme: fields.theme
        text: fields.contact
        placeholderText: fields.sioul.text("agenda-owner-contact")
        Accessible.name: placeholderText
        onTextChanged: if (text !== fields.contact)
            fields.contactGiven(text)
    }
    // What another person's agenda does, said where it is chosen (review of 3346ff96, 6).
    Label {
        objectName: "agendaWhoseTheirs"
        visible: fields.owner !== "me" && fields.owner !== "program"
        Layout.fillWidth: true
        text: fields.sioul.text("extension-agenda-theirs")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: fields.theme.muted
    }
}
