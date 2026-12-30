// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Same client as… » (ClientsPage.qml): who the client open is too, found
// among the others by a part of their name. A press on one asks first
// (ConfirmDialog.qml), both names said; joined, the two are one client for
// good (`clients::keep::same_as`).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: dialog

    // The page it stands on (ClientsPage.qml).
    required property var page
    required property var sioul
    required property var theme

    property string client: ""
    property string clientName: ""
    // The others: {id, name, line}.
    property var others: []
    // At most this many shown: the words typed find the rest.
    readonly property int most: 30
    readonly property var matches: {
        const typed = query.text.trim().toLowerCase()
        return dialog.others.filter(c => typed === "" || c.name.toLowerCase().indexOf(typed) >= 0).slice(0, dialog.most)
    }

    function begin(client, name, others) {
        dialog.client = client
        dialog.clientName = name
        dialog.others = others
        query.text = ""
        dialog.open()
        Qt.callLater(() => query.forceActiveFocus())
    }
    function choose(other) {
        dialog.close()
        dialog.page.askJoin(dialog.client, dialog.clientName, other)
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    closePolicy: Popup.CloseOnEscape
    width: Math.min(440, (parent ? dialog.roomWidth : 440) - 2 * dialog.theme.gap)
    title: dialog.theme.plain(dialog.sioul.textWith("clients-join-who", "name", dialog.clientName))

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

                objectName: "clientJoinQuery"
                Layout.fillWidth: true
                placeholderText: dialog.sioul.text("clients-join-find")
                Accessible.name: dialog.sioul.text("clients-join-find")
            }
            Label {
                objectName: "clientJoinNone"
                visible: dialog.matches.length === 0
                Layout.fillWidth: true
                text: dialog.sioul.text("clients-join-none")
                wrapMode: Text.Wrap
                color: dialog.theme.muted
            }
            Repeater {
                model: dialog.matches

                delegate: ItemDelegate {
                    id: other

                    required property var modelData

                    objectName: "clientJoinOther"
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
