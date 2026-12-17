// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The sign of usurped or unwanted mail, in the picture's place on a row and
// on the open message's sender line (the mail rows' design, accepted 16
// December 2026): the hat and glasses on a filled warm disc for « Usurpé »
// (the sender is not who they claim to be), the junk's envelope on a filled
// grey disc for « Indésirable »: two shapes, two inks, the glyph in the
// page's own ink. The pictures' settings never change it (their colour,
// their opacity); with the pictures hidden a row draws no sign and strikes
// its sender's name or its subject through instead (the owner's word of the same
// day). Decorative: the row and the line say it in words.

import QtQuick
import QtQuick.Controls.impl

Rectangle {
    id: sign

    required property var theme
    // "usurped", "spam"; "" for none.
    property string kind: ""
    // Its side, in pixels.
    property int size: 24

    objectName: "rowSign"
    visible: sign.kind !== ""
    implicitWidth: sign.size
    implicitHeight: sign.size
    width: sign.size
    height: sign.size
    radius: sign.size / 2
    color: sign.kind === "usurped" ? sign.theme.warm : sign.theme.muted
    Accessible.ignored: true

    IconImage {
        anchors.centerIn: parent
        source: sign.kind === "usurped" ? "qrc:/tags/view-private-symbolic.svg" : sign.kind === "spam" ? "qrc:/tags/mail-mark-junk-symbolic.svg" : ""
        sourceSize: Qt.size(Math.round(sign.size * 0.62), Math.round(sign.size * 0.62))
        color: sign.theme.background
    }
}
