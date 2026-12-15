// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The links toolbar at the bottom of every card being read (the light cards,
// 15 December 2026): Add (something new tied to it), Link to… (a tie to
// something that exists), Links (its ties as a chain, ChainPage.qml; Ctrl+G)
// with their number, and Delete, set apart at the end. Links between things
// are what Sioul is for: the four stay in plain sight, fixed under the card,
// each in its place on every card, never scrolled, never wrapped. On a phone
// (`theme.compact`) each is its icon alone, its word kept for a screen reader
// and shown at a long press; where the width allows, its icon and its word.
// Delete is never red and its card offers Undo; a thing that cannot be
// deleted keeps the place, greyed, and a press says why (`deleteWhy`) on the
// status line. Right click in a list offers the same.
//
//     ThingActions {
//         sioul: card.sioul
//         theme: card.theme
//         window: card.window
//         source: { uri: "sioul:task/…", kind: "task", key: uid, title: title }
//         deletable: true
//         onDeleteAsked: card.remove()
//     }

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Rectangle {
    id: actions

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The main window (main.qml), which opens what is asked of it. Its "Link to…"
    // chooser ties the thing open to another.
    required property var window
    // The thing open: {uri, kind, key, title, start, name, address}.
    property var source: null
    // Delete offered here; else greyed, a press saying why (`deleteWhy`).
    property bool deletable: false
    property string deleteWhy: ""
    // Delete's word, when the thing's own says more (a message in the Trash: "Delete for good").
    property string deleteWord: actions.sioul.text("ui-delete")
    // Icons alone on a phone, and wherever the four words would not fit side
    // by side (the Notes page's column beside a note); else each icon with its word.
    property bool iconsOnly: actions.theme.compact === true || actions.width < 440
    // Its ties, counted on the Links button (`related`, read again as ties change).
    property int links: 0
    readonly property string uri: actions.source !== null ? actions.source.uri || "" : ""
    readonly property string why: actions.deleteWhy !== "" ? actions.deleteWhy : actions.sioul.text("ui-actions-cannot-delete")

    // Delete pressed where it is offered: the card deletes, with Undo.
    signal deleteAsked

    // The thing shown with these buttons: the one Ctrl+G opens the ties of.
    function told() {
        if (actions.visible && actions.uri !== "" && actions.window !== null && actions.window.thingShown !== undefined)
            actions.window.thingShown = actions.source
    }

    // Its ties counted again.
    function count() {
        const read = actions.uri !== "" && typeof actions.sioul.related === "function" ? JSON.parse(actions.sioul.related(actions.uri) || "[]") : []
        actions.links = read.length
    }

    // For the window's tests and pictures: each button by its name ("add", "link", "ties", "delete").
    function button(name) {
        return { add: addButton, link: linkButton, ties: tiesButton, delete: deleteButton }[name] || null
    }

    onSourceChanged: {
        actions.told()
        actions.count()
    }
    onVisibleChanged: actions.told()
    Component.onCompleted: actions.count()

    objectName: "thingActions"
    Layout.fillWidth: true
    implicitHeight: 52
    implicitWidth: 4 * 56
    color: actions.theme.surface
    Accessible.role: Accessible.ToolBar

    Connections {
        target: actions.sioul
        ignoreUnknownSignals: true

        function onLinksChanged() {
            actions.count()
        }
        function onTiesRead() {
            actions.count()
        }
    }

    // Its edge with the card above.
    Rectangle {
        width: parent.width
        height: 1
        color: actions.theme.edge
    }

    // One action: its icon, its word beside it where the width allows; on a
    // phone its word shown at a long press, and always said to a screen reader.
    component Action: ToolButton {
        id: action

        property string iconName: ""
        property string word: ""
        // A number over its icon's corner (Links); 0 for none.
        property int badge: 0
        // Shown faint: it cannot act here (Delete on a thing that cannot be deleted).
        property bool greyed: false
        // A long press held: its word shown, for a moment.
        property bool held: false

        Layout.fillWidth: true
        Layout.fillHeight: true
        Layout.preferredWidth: 1
        flat: true
        text: action.word
        display: actions.iconsOnly ? AbstractButton.IconOnly : AbstractButton.TextBesideIcon
        Accessible.name: action.word + (action.badge > 0 ? " (" + action.badge + ")" : "")
        ToolTip.text: actions.theme.plain(action.word)
        ToolTip.visible: (action.hovered && !actions.iconsOnly && action.greyed) || action.held
        ToolTip.delay: action.held ? 0 : 600
        onPressAndHold: {
            action.held = true
            heldEnd.restart()
        }

        Timer {
            id: heldEnd

            interval: 1500
            onTriggered: action.held = false
        }

        background: Rectangle {
            color: action.down ? actions.theme.pressed : action.hovered ? actions.theme.hover : "transparent"
            border.color: action.visualFocus ? actions.theme.focus : "transparent"
        }

        contentItem: Item {
            implicitWidth: row.implicitWidth
            implicitHeight: row.implicitHeight

            RowLayout {
                id: row

                anchors.centerIn: parent
                width: Math.min(implicitWidth, parent.width)
                spacing: 6

                Item {
                    Layout.preferredWidth: 22
                    Layout.preferredHeight: 22

                    Icon {
                        anchors.centerIn: parent
                        iconName: action.iconName
                        size: 22
                        color: action.enabled && !action.greyed ? actions.theme.text : actions.theme.muted
                        opacity: action.enabled && !action.greyed ? 1 : 0.45
                    }
                    // Its ties' number, over the icon's corner; none at 0.
                    Rectangle {
                        objectName: "thingTiesCount"
                        visible: action.badge > 0
                        x: 12
                        y: -8
                        width: Math.max(18, badgeText.implicitWidth + 8)
                        height: 18
                        radius: 9
                        color: actions.theme.accent

                        Label {
                            id: badgeText

                            anchors.centerIn: parent
                            text: String(action.badge)
                            textFormat: Text.PlainText
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                            color: actions.theme.accentText
                        }
                    }
                }
                Label {
                    visible: !actions.iconsOnly
                    Layout.fillWidth: true
                    text: action.word
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    color: action.enabled && !action.greyed ? actions.theme.text : actions.theme.muted
                }
            }
        }
    }

    RowLayout {
        anchors.fill: parent
        anchors.topMargin: 1
        anchors.leftMargin: 4
        anchors.rightMargin: 4
        spacing: 0

        Action {
            id: addButton

            objectName: "thingAdd"
            iconName: "list-add"
            word: actions.sioul.text("ui-add-new")
            enabled: actions.source !== null
            // Its menu above it: the toolbar is the card's bottom.
            onClicked: {
                const menu = addMenu.now()
                menu.popup(addButton, 0, -menu.implicitHeight)
            }
        }
        Action {
            id: linkButton

            objectName: "thingLink"
            iconName: "insert-link"
            word: actions.sioul.text("ui-link-existing")
            enabled: actions.uri !== ""
            onClicked: actions.window.linkFrom(actions.source)
        }
        // Its ties as a chain: what it is tied to, and what those are tied to.
        Action {
            id: tiesButton

            objectName: "thingTies"
            iconName: "view-list-tree"
            word: actions.sioul.text("ui-ties")
            badge: actions.links
            enabled: actions.uri !== ""
            onClicked: actions.window.openChain(actions.uri)
        }
        // Delete, set apart: never red (docs/client.md, rule 6).
        Rectangle {
            Layout.preferredWidth: 1
            Layout.fillHeight: true
            Layout.topMargin: 10
            Layout.bottomMargin: 10
            color: actions.theme.line
        }
        // Where it cannot be deleted, greyed in its place; a press says why.
        Action {
            id: deleteButton

            objectName: "thingDelete"
            iconName: "edit-delete"
            word: actions.deleteWord
            enabled: actions.source !== null
            greyed: !actions.deletable
            Accessible.description: actions.deletable ? "" : actions.why
            ToolTip.text: actions.theme.plain(actions.deletable ? deleteButton.word : actions.why)
            onClicked: {
                if (actions.deletable)
                    actions.deleteAsked()
                else
                    actions.sioul.status = actions.why
            }
        }
    }

    Later {
        id: addMenu

        sourceComponent: Component {
            AddMenu {
                id: addMenuForm

                sioul: actions.sioul
                window: actions.window
                kindIcons: actions.theme.kindIcons
                source: actions.source
            }
        }
    }
}
