// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// An event's people, under their pill (the event card's design, part 3): the
// organizer first, then each guest with their answer, by their contact's
// name when a card holds the address, which a tap opens; « Son invitation »
// while its message is in the mail; « Inviter… » where the guests are yours
// to choose; else last one line of why.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Popup {
    id: guests

    // Sioul's backend (backend.rs): its words in your language.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // [{name, address, answer, organizer, optional, contact, you}].
    property var people: []
    property bool invited: false
    property bool writable: false
    property string why: ""

    signal contactAsked(string key)
    signal invitationAsked
    signal inviteAsked

    function ask(pill) {
        guests.parent = pill
        guests.y = pill.height
        guests.open()
    }

    objectName: "eventGuests"
    padding: 10
    margins: guests.theme.cardPadding
    background: Rectangle {
        color: guests.theme.surface
        radius: guests.theme.radius
        border.color: guests.theme.edge
    }

    ColumnLayout {
        width: parent.width
        spacing: 4

        // Twenty at most: a long list is counted.
        Repeater {
            model: guests.people.slice(0, 20)

            // Each copied by its menu: the name, the address, or both (CopyText.qml).
            delegate: RowLayout {
                id: guest

                required property var modelData
                readonly property string role: guest.modelData.organizer ? guests.sioul.text("event-organizer-role") : guest.modelData.optional ? guests.sioul.text("event-optional") : ""
                readonly property string answer: !guest.modelData.organizer && guest.modelData.answer !== "" ? guests.sioul.text("answer-" + guest.modelData.answer) : ""

                Layout.fillWidth: true
                spacing: 10

                CopyText {
                    id: who

                    objectName: "eventCardPerson"
                    Layout.fillWidth: true
                    sioul: guests.sioul
                    theme: guests.theme
                    kind: "person"
                    name: guest.modelData.name !== guest.modelData.address ? guest.modelData.name || "" : ""
                    address: guest.modelData.address || ""
                    value: guest.modelData.address || guest.modelData.name || ""
                    selectByMouse: guest.modelData.contact === ""
                    text: guest.modelData.name
                    wrapMode: TextEdit.WrapAtWordBoundaryOrAnywhere
                    color: guest.modelData.contact !== "" ? guests.theme.accent : guests.theme.text
                    Accessible.role: guest.modelData.contact !== "" ? Accessible.Link : Accessible.StaticText
                    Accessible.name: [guest.modelData.name, guest.role, guest.answer].filter(t => t !== "").join(", ") + (guest.modelData.name !== guest.modelData.address ? ", " + guest.modelData.address : "")

                    TapHandler {
                        enabled: guest.modelData.contact !== ""
                        cursorShape: Qt.PointingHandCursor
                        onTapped: guests.contactAsked(guest.modelData.contact)
                    }
                }
                Label {
                    objectName: "eventCardPersonSaid"
                    text: [guest.role, guest.answer].filter(t => t !== "").join(", ")
                    textFormat: Text.PlainText
                    font.pixelSize: 13
                    color: guests.theme.muted
                }
            }
        }
        Label {
            visible: guests.people.length > 20
            text: guests.sioul.textArgs("appointment-more", JSON.stringify({ n: guests.people.length - 20 }))
            textFormat: Text.PlainText
            color: guests.theme.muted
        }
        Link {
            objectName: "eventGuestsInvitation"
            visible: guests.invited
            theme: guests.theme
            text: guests.sioul.text("event-its-invitation")
            onActivated: {
                guests.close()
                guests.invitationAsked()
            }
        }
        Link {
            objectName: "eventGuestsInvite"
            visible: guests.writable
            theme: guests.theme
            text: guests.sioul.text("invite-field")
            onActivated: {
                guests.close()
                guests.inviteAsked()
            }
        }
        Label {
            objectName: "eventGuestsWhy"
            visible: guests.why !== ""
            Layout.fillWidth: true
            Layout.topMargin: 6
            text: guests.why
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: 13
            color: guests.theme.muted
        }
    }
}
