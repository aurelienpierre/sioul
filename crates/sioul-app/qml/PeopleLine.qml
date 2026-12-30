// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The people a message's header names on one line (To, Cc: Reader.qml):
// the first ones, each selectable and copied as PersonText.qml copies, then
// "+N" for the others, which opens them all in a list, each copied the same
// way. A long list never stretches the header, and nobody is hidden.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Row {
    id: line

    required property var sioul
    required property var theme
    // The people, [{name, address}], in the header's order.
    property var people: []
    // How many show on the line before "+N".
    property int shown: 1
    // The words before them ("To", "Cc"), muted; "" for none.
    property string title: ""
    // Smaller words, as the header's right side says them.
    property int pixelSize: 14
    // The widest the line may be: each person's words are cut past their share of it.
    property real maxWidth: 400

    readonly property int others: Math.max(0, line.people.length - line.shown)
    // The room left for the people's words, beside the title and "+N".
    // Never the line's own width, which its words make: a width following them back would never settle.
    readonly property real room: Math.max(60, line.maxWidth - (titleLabel.visible ? titleLabel.implicitWidth + line.spacing : 0) - (more.visible ? more.implicitWidth + line.spacing : 0))

    spacing: 4

    Label {
        id: titleLabel

        anchors.verticalCenter: parent.verticalCenter
        visible: line.title !== ""
        text: line.title
        textFormat: Text.PlainText
        color: line.theme.muted
        font.pixelSize: line.pixelSize
    }
    Repeater {
        model: line.people.slice(0, line.shown)

        delegate: Row {
            id: shownOne

            required property var modelData
            required property int index

            anchors.verticalCenter: parent ? parent.verticalCenter : undefined
            PersonText {
                objectName: "personText"
                sioul: line.sioul
                theme: line.theme
                name: shownOne.modelData.name || ""
                address: shownOne.modelData.address || ""
                // A name where there is one; its address in its menu, and in the list.
                text: shownOne.modelData.name || shownOne.modelData.address || ""
                widest: line.room / Math.max(1, Math.min(line.shown, line.people.length))
                font.pixelSize: line.pixelSize
            }
            // Apart from the words, so that a selection copies the person alone.
            Label {
                visible: shownOne.index < Math.min(line.shown, line.people.length) - 1
                text: ","
                color: line.theme.text
                font.pixelSize: line.pixelSize
            }
        }
    }
    Button {
        id: more

        objectName: "peopleMore"
        anchors.verticalCenter: parent.verticalCenter
        visible: line.others > 0
        flat: true
        padding: 2
        leftPadding: 6
        rightPadding: 6
        font.pixelSize: line.pixelSize
        text: line.theme.plain("+" + line.others)
        Accessible.name: line.sioul.textCounted("people-more", line.others)
        ToolTip.visible: more.hovered
        ToolTip.text: line.sioul.textCounted("people-more", line.others)
        ToolTip.delay: 400
        onClicked: everyone.now().open()
    }

    Later {
        id: everyone

        sourceComponent: Component {
            SafePopup {
                id: list

                parent: more
                y: more.height
                width: Math.min(460, list.roomWidth - 2 * list.safeGap)
                height: Math.min(listColumn.implicitHeight + list.topPadding + list.bottomPadding, list.roomHeight - 2 * list.safeGap)
                padding: 10

                background: PopupGround {
                    theme: line.theme
                }

                ScrollView {
                    id: listScroll

                    anchors.fill: parent
                    contentWidth: availableWidth

                    ColumnLayout {
                        id: listColumn

                        width: listScroll.availableWidth
                        spacing: 6

                        Repeater {
                            model: list.visible ? line.people : []

                            delegate: ColumnLayout {
                                id: one

                                required property var modelData

                                Layout.fillWidth: true
                                spacing: 0

                                PersonText {
                                    sioul: line.sioul
                                    theme: line.theme
                                    name: one.modelData.name || ""
                                    address: one.modelData.address || ""
                                    text: one.modelData.name || one.modelData.address || ""
                                    widest: listColumn.width
                                }
                                PersonText {
                                    visible: (one.modelData.name || "") !== "" && (one.modelData.address || "") !== ""
                                    sioul: line.sioul
                                    theme: line.theme
                                    name: one.modelData.name || ""
                                    address: one.modelData.address || ""
                                    text: one.modelData.address || ""
                                    widest: listColumn.width
                                    color: line.theme.muted
                                    font.pixelSize: 13
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
