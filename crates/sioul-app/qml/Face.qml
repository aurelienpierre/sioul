// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Who wrote, by their picture beside their row (the mail's lists, an open
// message, Texts: `faces`): the picture kept here, else their initials on a
// soft disc of a colour of their own. Three objects only, for a phone's long
// lists; a ring in the accent says the row waits to be read. Decorative: the
// row says who in words. In black and white (Settings ▸ Display ▸ Rows of
// the lists, `grey`): the initials on the theme's one neutral disc, a picture
// without its colours; how strong it is is the face's `opacity`.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Effects

Rectangle {
    id: face

    // The window's colours (Theme.qml).
    required property var theme
    // The picture's address (a file kept here, or on a sealed profile its bytes as a
    // `data:image/…` URL, never a file in clear); "" for the initials.
    property string source: ""
    // Whose: their initials (two at most) and the disc's colour come from it.
    property string name: ""
    // Its side, in pixels.
    property int size: 32
    // A ring in the accent: the row's dot (waits to be read).
    property bool ring: false
    // In black and white: one neutral disc for every name, a picture's colours taken off.
    property bool grey: false
    // A word's first letter as a whole character, for words that begin with a letter: a phone number has none.
    readonly property string initials: face.name.split(/[\s.@_-]+/).filter(w => w !== "" && (w[0].toLowerCase() !== w[0].toUpperCase() || w.codePointAt(0) >= 0x2E80)).slice(0, 2).map(w => Array.from(w)[0].toUpperCase()).join("")
    // The same name, the same colour: one of the theme's tints.
    readonly property color discColour: {
        let sum = 0
        for (const c of face.name.toLowerCase())
            sum = (sum * 31 + c.codePointAt(0)) % 9973
        return face.grey ? face.theme.tints[face.theme.tints.length - 1] : face.theme.tints[sum % face.theme.tints.length]
    }

    implicitWidth: face.size
    implicitHeight: face.size
    width: face.size
    height: face.size
    // A disc for the initials; a picture keeps its square, its corners barely softened (no shader cuts a disc).
    radius: picture.status === Image.Ready ? 3 : face.size / 2
    color: picture.status === Image.Ready ? "transparent" : face.discColour
    border.width: face.ring ? 2 : 0
    border.color: face.theme.accent
    Accessible.ignored: true

    Label {
        anchors.centerIn: parent
        visible: picture.status !== Image.Ready
        text: face.initials
        textFormat: Text.PlainText
        font.pixelSize: Math.round(face.size * 0.4)
        color: face.theme.text
    }
    // A file kept here or its bytes, never an address on the web: `faces` fetched it already.
    Image {
        id: picture

        anchors.fill: parent
        anchors.margins: face.ring ? 3 : 0
        source: face.source.indexOf("file:") === 0 || face.source.indexOf("data:image/") === 0 ? face.source : ""
        fillMode: Image.PreserveAspectCrop
        sourceSize.width: face.size * 2
        sourceSize.height: face.size * 2
        asynchronous: true
        smooth: true
        visible: status === Image.Ready
        // Its colours off, only while it is grey and drawn: no effect on a row of initials.
        layer.enabled: face.grey && picture.status === Image.Ready
        layer.effect: MultiEffect {
            saturation: -1.0
        }
    }
}
