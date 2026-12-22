// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// An optional feature offered on the Porch (docs/features.md, the owner's
// decision 8 of 22 December 2026): a calm card, once per feature on any
// device, a week apart at most, when a feature switched off holds data again.
// « Activer » turns it on as Settings ▸ Features does; « Pas maintenant » or
// the cross only puts the card away: nothing follows, never a task nor a
// count. The backend records the offer the moment it gives it
// (`features::offer`), so the card is this run's alone.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Panel {
    id: card

    required property var sioul
    // The offer the backend gives with the features ({id, line}), null when none.
    readonly property var offer: {
        try {
            const read = JSON.parse(card.sioul.features || "{}")
            return read && read.offer ? read.offer : null
        } catch (e) {
            return null
        }
    }
    // Put away in this run: the feature's id.
    property string putAway: ""

    objectName: "offerCard"
    visible: card.offer !== null && card.offer.id !== card.putAway

    ColumnLayout {
        anchors.fill: parent
        spacing: 6

        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            Label {
                objectName: "offerSaid"
                Layout.fillWidth: true
                text: card.offer === null ? "" : card.offer.line
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: card.theme.text
            }
            CardClose {
                Layout.alignment: Qt.AlignTop
                sioul: card.sioul
                theme: card.theme
                onClicked: card.putAway = card.offer === null ? "" : card.offer.id
            }
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Button {
                objectName: "offerOn"
                text: card.sioul.text("feature-turn-on")
                onClicked: {
                    const id = card.offer.id
                    card.putAway = id
                    card.sioul.setSetting("features." + id, JSON.stringify(true))
                }
            }
            Button {
                objectName: "offerLater"
                flat: true
                text: card.sioul.text("feature-offer-later")
                onClicked: card.putAway = card.offer.id
            }
            Item {
                Layout.fillWidth: true
            }
        }
    }
}
