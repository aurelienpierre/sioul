// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Where messages go: every account with its folders, one button each, the
// folder they are in left out. Another account's folder takes a copy, and the
// original leaves its own once the copy is there. It opens with the keyboard
// on the folder last moved to (`window.movedTo`), else on the first: Up and
// Down choose another, Enter moves.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: dialog

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The account and folder the messages are in, left out of the choices.
    property string fromAccount: ""
    // The folder the messages are in, on `fromAccount`.
    property string fromFolder: ""
    // The window (main.qml), which holds the folder last moved to ({account, folder}); null in a test without one.
    property var window: null
    // Every account with its folders, as the Mail page has them: where messages may
    // go.
    property var accounts: []

    // A folder chosen: the account's id and the folder's name on its server.
    signal chosen(string account, string folder)

    function choose(account, folder) {
        if (dialog.window && dialog.window.movedTo !== undefined)
            dialog.window.movedTo = { account: account, folder: folder }
        dialog.close()
        dialog.chosen(account, folder)
    }

    // The keyboard on the folder last moved to, brought into view; on the first where it is not offered.
    function land() {
        const last = dialog.window && dialog.window.movedTo ? dialog.window.movedTo : null
        let first = null
        for (let i = 0; i < blocks.count; ++i) {
            const block = blocks.itemAt(i)
            for (let j = 0; block && j < block.rows.count; ++j) {
                const row = block.rows.itemAt(j)
                first = first || row
                if (last !== null && block.modelData.id === last.account && row.modelData.name === last.folder) {
                    first = row
                    break
                }
            }
        }
        if (!first)
            return
        first.forceActiveFocus(dialog.theme.touch ? Qt.OtherFocusReason : Qt.ShortcutFocusReason)
        const at = first.mapToItem(scroll.contentItem.contentItem, 0, 0).y
        const flick = scroll.contentItem
        if (at + first.height > flick.contentY + flick.height)
            flick.contentY = Math.min(flick.contentHeight - flick.height, at - (flick.height - first.height) / 2)
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(460, (parent ? dialog.roomWidth : 460) - 2 * dialog.theme.gap)
    height: Math.min(implicitHeight, (parent ? dialog.roomHeight : 600) - 2 * dialog.theme.gap)
    title: dialog.sioul.text("ui-move-title")
    onAboutToShow: dialog.accounts = dialog.sioul.mailAccounts ? JSON.parse(dialog.sioul.mailAccounts) : []
    onOpened: dialog.land()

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
            spacing: 4

            Repeater {
                id: blocks

                model: dialog.accounts

                delegate: ColumnLayout {
                    id: block

                    required property var modelData
                    readonly property alias rows: folderRows

                    Layout.fillWidth: true
                    spacing: 2

                    Label {
                        Layout.fillWidth: true
                        Layout.topMargin: 6
                        text: block.modelData.title
                        textFormat: Text.PlainText
                        font.weight: Font.DemiBold
                        elide: Text.ElideRight
                        color: dialog.theme.text
                    }
                    Repeater {
                        id: folderRows

                        model: block.modelData.folders.concat(block.modelData.more).filter(f => block.modelData.id !== dialog.fromAccount || f.name !== dialog.fromFolder)

                        delegate: ItemDelegate {
                            id: choice

                            required property var modelData

                            Layout.fillWidth: true
                            leftPadding: 16
                            Accessible.name: choice.modelData.title
                            onClicked: dialog.choose(block.modelData.id, choice.modelData.name)
                            Keys.onReturnPressed: choice.clicked()
                            Keys.onEnterPressed: choice.clicked()

                            background: Rectangle {
                                color: choice.hovered || choice.visualFocus ? dialog.theme.hover : "transparent"
                                radius: dialog.theme.radius
                                border.color: choice.visualFocus ? dialog.theme.focus : "transparent"
                                border.width: 2
                            }

                            contentItem: RowLayout {
                                spacing: 8

                                Icon {
                                    iconName: choice.modelData.icon
                                    size: 16
                                }
                                // A folder's name, from the server: plain text.
                                Label {
                                    Layout.fillWidth: true
                                    text: choice.modelData.title
                                    textFormat: Text.PlainText
                                    elide: Text.ElideRight
                                    color: dialog.theme.text
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Sioul's own button, in your language: Qt's standard ones are not translated.
    footer: DialogFoot {
        sioul: dialog.sioul
        theme: dialog.theme
        onRejected: dialog.reject()
    }
}
