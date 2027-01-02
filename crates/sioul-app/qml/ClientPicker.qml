// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One client chosen among those given, found by a part of their name: the
// other one of « Same client as… » (ClientsPage.qml), whose file a download
// goes in (DownloadCard.qml). Choosing only: what follows is its caller's.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: dialog

    required property var sioul
    required property var theme

    // What is asked, and what an empty list says: nothing found by the words typed, or nobody at all.
    property string heading: ""
    property string nobody: dialog.sioul.text("clients-join-none")
    property string empty: dialog.nobody
    // Something the list does not say: still being read, a client that does not open.
    property string says: ""
    // Those to choose among: {id, name, line}.
    property var others: []
    // At most this many shown: the words typed find the rest.
    readonly property int most: 30
    readonly property var matches: {
        const typed = dialog.folded(query.text.trim())
        return dialog.others.filter(c => typed === "" || dialog.folded(c.name).indexOf(typed) >= 0).slice(0, dialog.most)
    }

    // Capitals and accents aside.
    function folded(words) {
        return words.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "")
    }

    // One chosen; the picker is closed already.
    signal chosen(var client)

    function begin(heading, others) {
        dialog.heading = heading
        dialog.others = others
        query.text = ""
        dialog.open()
        Qt.callLater(() => query.forceActiveFocus())
    }
    function choose(other) {
        dialog.close()
        dialog.chosen(other)
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    closePolicy: Popup.CloseOnEscape
    width: Math.min(440, (parent ? dialog.roomWidth : 440) - 2 * dialog.theme.gap)
    title: dialog.theme.plain(dialog.heading)

    header: DialogHead {
        sioul: dialog.sioul
        theme: dialog.theme
        title: dialog.title
        closes: false
    }

    contentItem: ScrollView {
        id: scroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: scroll.availableWidth
            spacing: 2

            TextField {
                id: query

                objectName: "clientPickQuery"
                Layout.fillWidth: true
                placeholderText: dialog.sioul.text("clients-join-find")
                Accessible.name: dialog.sioul.text("clients-join-find")
                // Enter takes the only one left.
                onAccepted: {
                    if (dialog.matches.length === 1)
                        dialog.choose(dialog.matches[0])
                }
            }
            Label {
                objectName: "clientPickSays"
                visible: dialog.says !== ""
                Layout.fillWidth: true
                text: dialog.says
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: dialog.theme.muted
            }
            Label {
                objectName: "clientPickNone"
                visible: dialog.matches.length === 0 && text !== ""
                Layout.fillWidth: true
                text: dialog.others.length === 0 ? dialog.empty : dialog.nobody
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: dialog.theme.muted
            }
            Repeater {
                model: dialog.matches

                delegate: ItemDelegate {
                    id: other

                    required property var modelData

                    objectName: "clientPick"
                    Layout.fillWidth: true
                    Accessible.name: [other.modelData.name, other.modelData.line || ""].filter(t => t !== "").join(", ")
                    contentItem: ColumnLayout {
                        spacing: 0

                        Label {
                            Layout.fillWidth: true
                            text: other.modelData.name
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: dialog.theme.text
                        }
                        Label {
                            visible: text !== ""
                            Layout.fillWidth: true
                            text: other.modelData.line || ""
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            font.pixelSize: 12
                            color: dialog.theme.muted
                        }
                    }
                    onClicked: dialog.choose(other.modelData)
                    Keys.onReturnPressed: dialog.choose(other.modelData)
                    Keys.onEnterPressed: dialog.choose(other.modelData)
                }
            }
        }
    }

    footer: DialogFoot {
        sioul: dialog.sioul
        theme: dialog.theme
        mainText: ""
        onRejected: dialog.reject()
    }
}
