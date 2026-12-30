// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A place whose hours neither the directory nor the map gave
// (OpeningHoursLookup.qml, PlaceSearchDialog.qml): « See it on Google Maps »
// opens Google's own page in the system's browser, with the words of the two
// fields above, said under it. A link alone, by Google's documented address
// (developers.google.com/maps/documentation/urls): Sioul asks Google nothing
// and reads nothing back; the hours seen there are typed on the card.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: elsewhere

    required property var sioul
    required property var theme
    // What is looked for, and where, as the fields hold them.
    property string what: ""
    property string where: ""
    readonly property string words: [elsewhere.what, elsewhere.where].map(text => text.trim().replace(/\s*\n\s*/g, ", ")).filter(text => text !== "").join(", ")
    readonly property string url: elsewhere.words === "" ? "" : "https://www.google.com/maps/search/?api=1&query=" + encodeURIComponent(elsewhere.words)

    spacing: 2

    Button {
        objectName: "mapsElsewhereOpen"
        enabled: elsewhere.url !== ""
        flat: true
        text: elsewhere.sioul.text("maps-elsewhere-open")
        icon.name: "internet-services"
        icon.color: elsewhere.theme.text
        Accessible.description: help.text
        onClicked: Qt.openUrlExternally(elsewhere.url)
    }
    Label {
        id: help

        objectName: "mapsElsewhereSends"
        Layout.fillWidth: true
        text: elsewhere.sioul.textWith("maps-elsewhere-sends", "words", elsewhere.words)
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.pixelSize: 12
        color: elsewhere.theme.muted
    }
}
