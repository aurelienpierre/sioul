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
    // The body scrolled: the title on two lines at most.
    readonly property bool scrolled: (scroll.contentItem as Flickable) !== null && (scroll.contentItem as Flickable).contentY > 2

    signal editAsked
    // Delete pressed on the links toolbar: the kind deletes, with Undo.
    signal deleteAsked

    // Named by its title: the card takes the focus as it opens, and a screen reader said an
    // empty panel (accessibility pass 1).
    Accessible.name: frame.title

    ColumnLayout {
        anchors.fill: parent
        spacing: 8

        // The card you came from, one level deep: a link, reached by Tab and followed by Enter or
        // Space too (it was words a screen reader could not reach; accessibility pass 1). A light
        // card's own actions beside it, at its top.
        RowLayout {
            visible: back.visible || (frame.light && actionsRow.implicitHeight > 0)
            Layout.fillWidth: true
            spacing: 8

            Link {
                id: back

                objectName: "cardBack"
                visible: frame.host.previous !== null && !frame.host.window.compact
                Layout.fillWidth: true
                theme: frame.theme
                text: "‹  " + (frame.host.previous ? frame.host.previous.title || "" : "")
                name: frame.sioul.text("ui-back")
                Accessible.description: frame.host.previous ? frame.host.previous.title || "" : ""
                wrapMode: Text.NoWrap
                elide: Text.ElideRight
                onActivated: frame.host.back()
            }
            // A light card's own actions, at its right, wrapping when they need more than a line.
            Item {
                id: topSlot

                visible: frame.light
                Layout.fillWidth: true
                Layout.preferredHeight: frame.light ? actionsRow.implicitHeight : 0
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
            CardClose {
                Layout.alignment: Qt.AlignTop
                sioul: frame.sioul
                theme: frame.theme
                onClicked: frame.host.close()
            }
        }
        FontMetrics {
            id: titleLines

            font.pixelSize: 20
        }
        CopyText {
            objectName: frame.light ? "" : "cardWhen"
            visible: frame.when !== "" && !frame.light
            Layout.fillWidth: true
            sioul: frame.sioul
            theme: frame.theme
            kind: "date"
            text: frame.when
            wrapMode: TextEdit.Wrap
        }
        CopyText {
            visible: frame.from !== "" && !frame.light
            Layout.fillWidth: true
            sioul: frame.sioul
            theme: frame.theme
            text: frame.from
            wrapMode: TextEdit.Wrap
            color: frame.theme.muted
        }
        CopyText {
            objectName: frame.light ? "" : "cardState"
            visible: frame.stateLine !== "" && !frame.light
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
            objectName: frame.light ? "" : "cardWhy"
            visible: !frame.editable && frame.why !== "" && !frame.light
            Layout.fillWidth: true
            sioul: frame.sioul
            theme: frame.theme
            copyButton: false
            text: frame.why
            wrapMode: TextEdit.Wrap
            color: frame.theme.muted
        }
        ScrollView {
            id: scroll

            objectName: "cardBody"
            Layout.fillWidth: true
            Layout.fillHeight: true
            contentWidth: availableWidth
            clip: true

            ColumnLayout {
                width: scroll.availableWidth
                spacing: 8

                // A light card's when, where it comes from, its state and why nothing changes
                // here: under its title, scrolling with the body.
                CopyText {
                    // Its head's name on a light card, where it shows.
                    objectName: frame.light ? "cardWhen" : ""
                    visible: frame.light && frame.when !== ""
                    Layout.fillWidth: true
                    sioul: frame.sioul
                    theme: frame.theme
                    kind: "date"
                    text: frame.when
                    wrapMode: TextEdit.Wrap
                }
                CopyText {
                    visible: frame.light && frame.from !== ""
                    Layout.fillWidth: true
                    sioul: frame.sioul
                    theme: frame.theme
                    text: frame.from
                    wrapMode: TextEdit.Wrap
                    color: frame.theme.muted
                }
                CopyText {
                    // Its head's name on a light card, where it shows.
                    objectName: frame.light ? "cardState" : ""
                    visible: frame.light && frame.stateLine !== ""
                    Layout.fillWidth: true
                    sioul: frame.sioul
                    theme: frame.theme
                    copyButton: false
                    text: frame.stateLine
                    wrapMode: TextEdit.Wrap
                    color: frame.theme.muted
                }
                CopyText {
                    // Its head's name on a light card, where it shows.
                    objectName: frame.light ? "cardWhy" : ""
                    visible: frame.light && !frame.editable && frame.why !== ""
                    Layout.fillWidth: true
                    sioul: frame.sioul
                    theme: frame.theme
                    copyButton: false
                    text: frame.why
                    wrapMode: TextEdit.Wrap
                    color: frame.theme.muted
                }
                ColumnLayout {
                    id: bodyColumn

                    Layout.fillWidth: true
                    spacing: 8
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
}
