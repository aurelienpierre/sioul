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

    // A thing being made (creation design §2): the same four, from its first second.
    // « Lier à… » holds its ties (`linkAsked`: the card or the form keeps them until the
    // thing is made), « Liens » counts them (`heldCount`), « Ajouter » waits for a title,
    // « Supprimer » is greyed.
    property bool holding: false
    property int heldCount: 0

    // Delete pressed where it is offered: the card deletes, with Undo.
    signal deleteAsked
    // « Lier à… » pressed on a thing not made yet (`holding`).
    signal linkAsked

    // The thing shown with these buttons: the one Ctrl+G opens the ties of.
    function told() {
        if (actions.visible && actions.source !== null && (actions.source.uri || "") !== "" && actions.window !== null && actions.window.thingShown !== undefined)
            actions.window.thingShown = actions.source
    }

    // Its ties counted again.
    // (From `source` itself: `uri`, bound to it, may not have followed yet when its change is told.)
    function count() {
        if (actions.holding)
            return
        const uri = actions.source !== null ? actions.source.uri || "" : ""
        const read = uri !== "" && typeof actions.sioul.related === "function" ? JSON.parse(actions.sioul.related(uri) || "[]") : []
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
    implicitHeight: actions.theme.cardFoot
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
    // Drawn by the button's own icon and label (no item of its own for them): a
    // card keeps its objects few (tst_cards.qml, the budget).
    component Action: ToolButton {
        id: action

        property string iconName: ""
        property string word: ""
        // Shown faint: it cannot act here (Delete on a thing that cannot be deleted).
        property bool greyed: false
        // A long press held: its word shown, for a moment.
        property bool held: false

        Layout.fillWidth: true
        Layout.fillHeight: true
        Layout.preferredWidth: 1
        flat: true
        // Its word as plain text (a Button guesses rich text).
        text: actions.theme.plain(action.word)
        display: actions.iconsOnly ? AbstractButton.IconOnly : AbstractButton.TextBesideIcon
        icon.name: action.iconName
        icon.width: 22
        icon.height: 22
        icon.color: action.enabled && !action.greyed ? actions.theme.text : actions.theme.muted
        opacity: action.enabled && !action.greyed ? 1 : 0.6
        Accessible.name: action.word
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
            enabled: actions.uri !== "" || actions.holding
            onClicked: {
                if (actions.holding)
                    actions.linkAsked()
                else
                    actions.window.linkFrom(actions.source)
            }
        }
        // Its ties as a chain: what it is tied to, and what those are tied to.
        Action {
            id: tiesButton

            objectName: "thingTies"
            iconName: "view-list-tree"
            word: actions.sioul.text("ui-ties")
            // Its ties, or those held by a thing not made yet.
            readonly property int shown: actions.holding ? actions.heldCount : actions.links
            Accessible.name: tiesButton.word + (tiesButton.shown > 0 ? " (" + tiesButton.shown + ")" : "")
            enabled: actions.uri !== ""
            onClicked: actions.window.openChain(actions.uri)

            // Its ties' number, after its word, or beside its icon where it has no word (a phone);
            // never over either (the real profile's review, 24 December 2026); made only when it
            // has some.
            Loader {
                id: tiesBadge

                readonly property real besides: (tiesButton.width + tiesButton.contentItem.implicitWidth) / 2 + 3

                active: tiesButton.shown > 0
                x: Math.max(0, Math.min(tiesButton.width - (tiesBadge.item ? (tiesBadge.item as Item).width : 18) - 2, tiesBadge.besides))
                y: actions.iconsOnly ? Math.max(2, tiesButton.height / 2 - 20) : (tiesButton.height - 18) / 2

                sourceComponent: Rectangle {
                    objectName: "thingTiesCount"
                    width: Math.max(18, badgeText.implicitWidth + 8)
                    height: 18
                    radius: 9
                    color: actions.theme.accent

                    Label {
                        id: badgeText

                        anchors.centerIn: parent
                        text: String(tiesButton.shown)
                        textFormat: Text.PlainText
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                        color: actions.theme.accentText
                    }
                }
            }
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
            enabled: actions.source !== null || actions.holding
            greyed: !actions.deletable || actions.holding
            Accessible.description: actions.deletable ? "" : actions.why
            ToolTip.text: actions.theme.plain(actions.deletable ? deleteButton.word : actions.why)
            onClicked: {
                if (actions.deletable && !actions.holding)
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
