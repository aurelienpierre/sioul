// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The folder tree where its column does not fit (docs/qt-quick.md, "The
// folder tree"): one drop-down that says where you are and opens the tree,
// under it on a computer, as a sheet from the bottom on a phone (`sheet`:
// « Dossiers » and ✕ at its top). The one tree of the page (`tree`,
// FolderTree.qml) is laid in its column, or in here while `folded`; a line chosen
// closes it. On a phone the window's bar draws its button (main.qml, the page's
// `barTree`; gui-redesign mockup 18): the page sets `ownButton` false and the tree
// is here all the same.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: drop

    // Sioul's backend (backend.rs): its words.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The page's tree. The page lays it: in `room` while this is folded, else in its column.
    required property var tree
    readonly property alias room: room
    // The column does not fit: the tree is in here.
    property bool folded: false
    // As a sheet from the bottom (a phone).
    property bool sheet: drop.theme.compact
    // The most room its words take.
    property real most: 180
    // Its own button drawn where the page lays it; false where the window's bar draws it (a phone).
    property bool ownButton: true

    readonly property alias opened: popup.opened

    function unfold() {
        if (!popup.sheetLaid && button.item) {
            const at = button.mapToItem(popup.parent, 0, button.height)
            popup.x = Math.max(popup.leftMargin, Math.min(at.x, popup.parent.width - popup.width - popup.rightMargin))
            popup.askedY = at.y + 2
            popup.y = popup.askedY
        }
        popup.open()
    }
    function fold() {
        popup.close()
    }
    // A press on a button that opens it: open, or closed when it is (a press outside closed it just now: kept closed).
    function toggle() {
        if (popup.opened)
            popup.close()
        else if (Date.now() - popup.closedAt > 300)
            drop.unfold()
    }

    visible: drop.folded && drop.ownButton
    implicitWidth: drop.folded ? Math.min(drop.most, button.implicitWidth) : 0
    implicitHeight: button.implicitHeight

    Connections {
        target: drop.tree

        function onChosen() {
            popup.close()
        }
    }
    onFoldedChanged: popup.close()

    // Made only while it shows.
    Loader {
        id: button

        anchors.fill: parent
        active: drop.folded && drop.ownButton
        sourceComponent: Component {
            DropDown {
                objectName: "treeDrop"
                theme: drop.theme
                iconName: drop.tree.chosenRow.icon || "folder-symbolic"
                text: drop.theme.plain(drop.tree.chosenRow.title)
                Accessible.name: drop.tree.where
                onClicked: drop.toggle()
            }
        }
    }

    SafePopup {
        id: popup

        property real closedAt: 0
        // Where it was asked to open, under its button: its height reads this, never its `y`,
        // which Qt moves to keep it within the window (that moved its height again: a binding loop).
        property real askedY: 0
        readonly property bool sheetLaid: drop.sheet
        // The sheet goes to the window's edges; its own padding keeps what it holds in the safe area.
        readonly property real below: popup.sheetLaid && popup.safeArea ? popup.safeArea.bottom : 0
        readonly property real wanted: drop.tree.wholeHeight + head.height + popup.topPadding + popup.bottomPadding

        objectName: "treeSheet"
        parent: Overlay.overlay
        modal: popup.sheetLaid
        focus: true
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        // The sheet at the window's own edges; on a computer, inside them (SafePopup.qml).
        leftMargin: popup.sheetLaid ? 0 : popup.safeGap
        rightMargin: popup.sheetLaid ? 0 : popup.safeGap
        bottomMargin: popup.sheetLaid ? 0 : popup.safeGap
        padding: 8
        bottomPadding: 8 + popup.below
        width: popup.sheetLaid ? (popup.parent ? popup.parent.width : 412) : 280
        height: Math.min(popup.wanted, popup.sheetLaid ? (popup.parent ? popup.parent.height : 891) * 0.8 : popup.roomHeight - popup.askedY - popup.safeGap)
        onClosed: popup.closedAt = Date.now()

        Binding {
            when: popup.sheetLaid
            target: popup
            property: "y"
            value: (popup.parent ? popup.parent.height : 891) - popup.height
        }
        Binding {
            when: popup.sheetLaid
            target: popup
            property: "x"
            value: 0
        }

        background: Rectangle {
            color: drop.theme.surface
            radius: popup.sheetLaid ? 12 : drop.theme.radius
            border.color: drop.theme.line
        }

        contentItem: Item {
            RowLayout {
                id: head

                visible: popup.sheetLaid
                width: parent.width
                height: popup.sheetLaid ? 48 : 0
                spacing: 8

                Icon {
                    Layout.leftMargin: 8
                    iconName: "view-list-tree"
                }
                Label {
                    Layout.fillWidth: true
                    text: drop.sioul.text("tree-folders")
                    textFormat: Text.PlainText
                    font.pixelSize: 18
                    color: drop.theme.text
                }
                CardClose {
                    objectName: "treeSheetClose"
                    sioul: drop.sioul
                    theme: drop.theme
                    onClicked: popup.close()
                }
            }
            Item {
                id: room

                anchors.fill: parent
                anchors.topMargin: head.height
            }
        }
    }
}
