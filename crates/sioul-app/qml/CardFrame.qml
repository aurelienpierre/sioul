// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Every card's three parts (the unified agenda, part 3): the head, kept in
// view while the card scrolls (its mark, its title as plain text with Edit
// beside it, when, where it comes from, one quiet line of its state, and the
// reason in Edit's place where nothing can be changed here), its ✕ at the
// top right (CardClose.qml); the body, the kind's own; the foot, the kind's
// own actions, gone when none applies, the body taking its room. A card
// opened from another says so at its top, "‹ Doctor", which goes back to it.
// The head's words can be selected and copied (CopyText.qml).
//
// A card made light (`light`, the light cards of 15 December 2026: an
// appointment's, a date asked's, a call's) keeps only its title in the head,
// whole at the top and two lines at most once its body scrolls; its own
// actions go to its top, beside "‹ Doctor"; when, where it comes from and its
// state scroll with the body; and the links toolbar (ThingActions.qml: Add,
// Link to…, Links, Delete) stays fixed at its bottom (`toolSource`).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Panel {
    id: frame

    required property var sioul
    required property var host

    // The kind's mark: an icon's name, or a colour dot when there is none.
    property string iconName: ""
    // The type's word on the bar (`chain-kind-<kind>`: « Événement », « Appel », « SMS »…), the
    // cards' one frame (16 December 2026): what tells two open cards apart. "" for none.
    property string typeKind: ""
    property color dot: "transparent"
    property string title: ""
    property bool struck: false
    // Edit offered (its kind's own form); else `why` says why not, in its place.
    property bool editable: false
    property string why: ""
    property string when: ""
    property string from: ""
    property string stateLine: ""
    // The kind's body, under the head; the kind's actions, in the foot (at the top, `light`).
    default property alias body: bodyColumn.data
    property alias actions: actionsRow.data
    // The light cards: the title alone fixed, the actions at the top, the toolbar at the bottom.
    property bool light: false
    // The thing the links toolbar acts on ({uri, kind, key, title}); null: no toolbar.
    property var toolSource: null
    // Delete offered on the toolbar; else greyed, `deleteWhy` saying why.
    property bool deletable: false
    property string deleteWhy: ""
    // "‹ Doctor": the card it was opened from, on a computer.
    readonly property bool backShown: frame.host.previous !== null && !frame.host.window.compact
    // The body scrolled: the title on two lines at most.
    readonly property bool scrolled: (scroll.contentItem as Flickable) !== null && (scroll.contentItem as Flickable).contentY > 2

    signal editAsked
    // Delete pressed on the links toolbar: the kind deletes, with Undo.
    signal deleteAsked

    // Named by its title: the card takes the focus as it opens, and a screen reader said an
    // empty panel (accessibility pass 1).
    Accessible.name: frame.title
    // No surface, no border, no rounded corner (the cards' design, 16 December 2026): the card
    // stands on the window's ground, which the card's place draws with its line (CardHost.qml).
    background: Item {}

    ColumnLayout {
        anchors.fill: parent
        spacing: 8

        // The card you came from, one level deep: a link, reached by Tab and followed by Enter or
        // Space too (it was words a screen reader could not reach; accessibility pass 1). A light
        // card's own actions beside it, at its top.
        // The bar (the cards' one frame, 16 December 2026): « ‹ » back to the card it came from,
        // the type's mark, a light card's actions, and ✕ last, at the same place on every card.
        RowLayout {
            objectName: "cardBar"
            Layout.fillWidth: true
            spacing: 8

            Link {
                id: back

                objectName: "cardBack"
                visible: frame.backShown
                Layout.fillWidth: true
                theme: frame.theme
                text: "‹  " + (frame.host.previous ? frame.host.previous.title || "" : "")
                name: frame.sioul.text("ui-back")
                Accessible.description: frame.host.previous ? frame.host.previous.title || "" : ""
                wrapMode: Text.NoWrap
                elide: Text.ElideRight
                onActivated: frame.host.back()
            }
            RowLayout {
                objectName: "cardType"
                visible: frame.typeKind !== "" && !frame.backShown
                spacing: 6
                Accessible.role: Accessible.StaticText
                Accessible.name: frame.typeKind !== "" ? frame.sioul.text("chain-kind-" + frame.typeKind) : ""

                Icon {
                    iconName: frame.theme.kindIcons[frame.typeKind] || frame.iconName || "view-calendar"
                    size: 16
                    opacity: 0.7
                }
                Label {
                    objectName: "cardTypeWord"
                    visible: !frame.host.window.compact
                    text: frame.typeKind !== "" ? frame.sioul.text("chain-kind-" + frame.typeKind) : ""
                    textFormat: Text.PlainText
                    font.pixelSize: 13
                    color: frame.theme.muted
                }
            }
            Item {
                visible: !frame.backShown && !frame.light
                Layout.fillWidth: true
            }
            // A light card's own actions, at its right, wrapping when they need more than a line.
            Item {
                id: topSlot

                visible: frame.light
                Layout.fillWidth: true
                Layout.preferredHeight: frame.light ? actionsRow.implicitHeight : 0
            }
            CardClose {
                Layout.alignment: Qt.AlignTop
                sioul: frame.sioul
                theme: frame.theme
                onClicked: frame.host.close()
            }
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Icon {
                visible: frame.iconName !== ""
                Layout.alignment: Qt.AlignTop
                iconName: frame.iconName || "view-calendar"
                size: 18
            }
            Rectangle {
                visible: frame.iconName === ""
                Layout.alignment: Qt.AlignTop
                Layout.topMargin: 6
                Layout.preferredWidth: 10
                Layout.preferredHeight: 10
                radius: 5
                color: frame.dot
            }
            // Selectable and copied, as every value of a card (CopyText.qml).
            CopyText {
                objectName: "cardTitle"
                Layout.fillWidth: true
                // Whole at the top; two lines at most once the body scrolls (a light card).
                Layout.maximumHeight: frame.light && frame.scrolled ? 2 * titleLines.lineSpacing + 4 : -1
                clip: frame.light && frame.scrolled
                sioul: frame.sioul
                theme: frame.theme
                // The card's heading for a screen reader, which can go from heading to heading.
                Accessible.role: Accessible.Heading
                Accessible.name: frame.title
                text: frame.title
                font.pixelSize: 20
                font.strikeout: frame.struck
                wrapMode: TextEdit.Wrap
            }
            Button {
                objectName: "cardEdit"
                visible: frame.editable
                Layout.alignment: Qt.AlignTop
                text: frame.sioul.text("ui-edit")
                icon.name: "document-edit"
                icon.color: frame.theme.text
                onClicked: frame.editAsked()
            }
        }
        FontMetrics {
            id: titleLines

            font.pixelSize: 20
        }
        // When, where it comes from, its state, and why nothing can be changed here (in Edit's
        // place): in the head; on a light card, under its title in the body (`lightLines`).
        // Made in one place only: a card keeps its objects few.
        Loader {
            active: !frame.light
            visible: active
            Layout.fillWidth: true
            sourceComponent: lines
        }
        ScrollView {
            id: scroll

            objectName: "cardBody"
            Layout.fillWidth: true
            Layout.fillHeight: true
            contentWidth: availableWidth
            clip: true

            ColumnLayout {
                id: bodyColumn

                width: scroll.availableWidth
                spacing: 8

                // A light card's when, where it comes from, its state and why nothing changes
                // here: under its title, scrolling with the body, before the kind's own body.
                Loader {
                    active: frame.light
                    visible: active
                    Layout.fillWidth: true
                    sourceComponent: lines
                }
            }
        }
        // The kind's actions' place in the foot: no height when none applies, or on a light card.
        Item {
            id: footSlot

            Layout.fillWidth: true
            Layout.preferredHeight: frame.light ? 0 : actionsRow.implicitHeight
        }
        // The links toolbar, fixed at the bottom: Add, Link to…, Links, Delete. Made only on a
        // light card that has a thing to tie: the other cards keep their objects few.
        Loader {
            id: toolbar

            objectName: "cardToolbar"
            active: frame.light && frame.toolSource !== null
            visible: active
            Layout.fillWidth: true

            sourceComponent: Component {
                ThingActions {
                    sioul: frame.sioul
                    theme: frame.theme
                    window: frame.host.window
                    source: frame.toolSource
                    deletable: frame.deletable
                    deleteWhy: frame.deleteWhy
                    onDeleteAsked: frame.deleteAsked()
                }
            }
        }
    }

    // The kind's actions: none applying, the row has no height and the
    // body reaches the card's bottom. Never hidden itself: a hidden row
    // tells nothing of its actions coming back, and would stay hidden.
    // A light card shows them at its top (`topSlot`).
    Flow {
        id: actionsRow

        objectName: "cardActions"
        // In the foot, or at the top of a light card (its foot then empty).
        parent: frame.light ? topSlot : footSlot
        width: parent ? parent.width : 0
        spacing: 6
        layoutDirection: frame.light ? Qt.RightToLeft : Qt.LeftToRight
    }

    // The lines under the title (`when`, `from`, `stateLine`, `why`), each shown when it says something.
    Component {
        id: lines

        ColumnLayout {
            spacing: 8

                CopyText {
                    objectName: "cardWhen"
                    visible: frame.when !== ""
                    Layout.fillWidth: true
                    sioul: frame.sioul
                    theme: frame.theme
                    kind: "date"
                    text: frame.when
                    wrapMode: TextEdit.Wrap
                }
                CopyText {
                    visible: frame.from !== ""
                    Layout.fillWidth: true
                    sioul: frame.sioul
                    theme: frame.theme
                    text: frame.from
                    wrapMode: TextEdit.Wrap
                    color: frame.theme.muted
                }
                CopyText {
                    objectName: "cardState"
                    visible: frame.stateLine !== ""
                    Layout.fillWidth: true
                    sioul: frame.sioul
                    theme: frame.theme
                    copyButton: false
                    text: frame.stateLine
                    wrapMode: TextEdit.Wrap
                    color: frame.theme.muted
                }
                // Where nothing can be changed here, why, in Edit's place.
                CopyText {
                    objectName: "cardWhy"
                    visible: !frame.editable && frame.why !== ""
                    Layout.fillWidth: true
                    sioul: frame.sioul
                    theme: frame.theme
                    copyButton: false
                    text: frame.why
                    wrapMode: TextEdit.Wrap
                    color: frame.theme.muted
                }
        }
    }
}
