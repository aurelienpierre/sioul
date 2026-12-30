// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A tag as every list and card shows it (docs/looks.md): its icon before its
// name, when it has one; its colour tinting the edge, the icon and the name,
// when one was chosen; else the text's colour (monochrome by default). One
// chip for every type's tags: a mail's topic, a task's or an event's
// category, a note's tag. × takes it off, where the card lets it.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Controls.impl

Rectangle {
    id: chip

    // The window's colours, sizes and fonts (Theme.qml), with the tags' looks.
    required property var theme
    // Its type's tags, each type its own set (sioul_core::looks::KINDS): "topic",
    // "category", "note", "bookmark", "group" (a contact's), "supply", "paper", "letter".
    property string kind: ""
    // The name shown.
    property string name: ""
    // What its look is kept under: a topic's id; the name for any other tag.
    property string key: chip.name
    // Words before the name ("#" for a task's category, as before).
    property string prefix: ""
    // Its edge: a chip in a card has one; a tag within a line of words, none.
    property bool framed: true
    // Quieter, within a line of other quiet words (a row's place and topic).
    property bool quiet: false
    property int pixelSize: 13
    // A heading's weight (a group of supplies under its category).
    property bool strong: false
    // Its colour without a look: the text's, the muted one when quiet, or a heading's own.
    property color plain: chip.quiet ? chip.theme.muted : chip.theme.text
    // × shown, with what it says to a screen reader.
    property bool removable: false
    property string removeName: ""
    // The most it may take across, where a long name could pass a narrow page's edge: its name then
    // ends in "…". 0: as wide as its words.
    property real room: 0

    signal removeAsked()

    readonly property var look: chip.theme.tagLook(chip.kind, chip.key)
    readonly property bool coloured: chip.look !== null && chip.look.colour !== ""
    readonly property color tint: chip.coloured ? chip.theme.tagColour(chip.look.colour) : chip.plain
    readonly property string iconName: chip.look !== null ? chip.look.icon : ""

    objectName: "tagChip"
    implicitWidth: row.implicitWidth + (chip.framed ? 12 : 0)
    implicitHeight: row.implicitHeight + (chip.framed ? 4 : 0)
    radius: height / 2
    color: "transparent"
    border.width: chip.framed ? 1 : 0
    border.color: chip.coloured ? chip.tint : chip.theme.line
    Accessible.role: Accessible.StaticText
    Accessible.name: chip.prefix + chip.name

    Row {
        id: row

        anchors.centerIn: parent
        spacing: 4

        // Breeze's icon, bundled (qrc:/tags/, tools/bundle-tag-icons.py): one drawn
        // in one colour takes the tag's; one in colours of its own is drawn as it is.
        IconImage {
            objectName: "tagIcon"
            visible: chip.iconName !== ""
            anchors.verticalCenter: parent.verticalCenter
            source: chip.iconName !== "" ? "qrc:/tags/" + chip.iconName + ".svg" : ""
            sourceSize: Qt.size(chip.pixelSize + 3, chip.pixelSize + 3)
            color: chip.look !== null && chip.look.coloured ? "transparent" : chip.tint
            asynchronous: true
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            width: chip.room > 0 ? Math.min(implicitWidth, Math.max(30, chip.room - (chip.framed ? 12 : 0) - (chip.iconName !== "" ? chip.pixelSize + 7 : 0) - (chip.removable ? 26 : 0))) : implicitWidth
            elide: Text.ElideRight
            text: chip.prefix + chip.name
            textFormat: Text.PlainText
            font.pixelSize: chip.pixelSize
            font.weight: chip.strong ? Font.DemiBold : Font.Normal
            color: chip.tint
        }
        RemoveButton {
            visible: chip.removable
            anchors.verticalCenter: parent.verticalCenter
            implicitWidth: 22
            implicitHeight: 22
            what: chip.removeName
            onClicked: chip.removeAsked()
        }
    }
}
