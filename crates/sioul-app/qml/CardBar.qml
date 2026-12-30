// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The bar of every card (the cards' one frame, 16 December 2026; event card,
// part 4): « ‹ » back to the card it was opened from, only then; else the
// type's mark, its icon and its word (« Tâche », « Événement »); the kind's
// own actions, with their words; and ✕ last, at the same place on every
// card, which closes this card and nothing else. On a phone the type's word
// goes and its icon stays; the back's word goes before its arrow.
//
//     CardBar {
//         sioul: card.sioul
//         theme: card.theme
//         typeKind: "task"
//         onCloseAsked: card.close()
//         Button { text: "Fait" }
//     }

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

RowLayout {
    id: bar

    // Sioul's backend (backend.rs): its words in your language.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The type (`chain-kind-<kind>`), "" for no mark; its icon, when not the type's own.
    property string typeKind: ""
    // The type's word when the card says more than the type (« Nouvel événement »); "" for the type's own.
    property string typeWord: ""
    property string iconName: ""
    // « ‹ » and its words: the card it was opened from.
    property bool backShown: false
    property string backText: ""
    property bool closeShown: true
    // Its « ? » after the type's mark: the guide's section about its kind, and what is said of it here.
    property string manual: ""
    property var notes: []
    // Its ✕'s name, where a card's tests know it by its own (the note's « noteClose »).
    property string closeName: "cardClose"
    // A phone's width: the type's icon alone.
    property bool compact: false
    // The kind's actions take the room left (a light card's, which wrap).
    property bool actionsFill: false
    // The kind's actions, between the mark and ✕.
    default property alias actions: slot.data
    // Their place, for a kind that moves its actions in (CardFrame's light cards).
    readonly property Item actionsSlot: slot
    // The type's mark and ✕, for a kind that counts the room its actions have (the message's).
    readonly property Item typeItem: typeMark
    readonly property Item closeItem: closeButton
    // What the bar's own actions need at their full width: their laid width, unless the card says
    // a width that does not change as they give way (the task's words, TaskPanel.qml's `acts`).
    property real actionsNeed: slot.childrenRect.width
    // What the bar keeps whatever its actions: « ‹ » at the width it gives way to (its arrow alone),
    // or the type's icon, ✕, and their spaces. « ‹ » with a long title gives way before the
    // actions do (review 41 R41-3): they keep this room as their minimum.
    readonly property real keptWidth: bar.partsWidth + (ask.visible ? ask.implicitWidth + bar.spacing : 0)
    readonly property real partsWidth: (closeButton.visible ? closeButton.implicitWidth + bar.spacing : 0) + (back.visible ? back.Layout.minimumWidth + bar.spacing : 0) + (typeMark.visible ? 16 + 2 * bar.spacing : 0)
    // Actions that wrap whatever the mark says (a light card's, wider than the whole bar): the
    // word and the « ? » would spare them no line, so both stay while the widest action fits
    // beside them (`actionsWidest`; 0: the actions never wrap).
    property real actionsWidest: 0
    readonly property real actionsLeast: bar.actionsWidest > 0 && bar.width - bar.partsWidth < bar.actionsNeed ? bar.actionsWidest : bar.actionsNeed
    // The « ? » only where the actions keep the room they need beside it.
    readonly property bool askRoom: bar.width <= 0 || bar.width - bar.partsWidth - ask.implicitWidth - bar.spacing >= bar.actionsLeast
    // The type's word only where the actions keep the room they need beside it.
    readonly property bool wordRoom: bar.width <= 0 || bar.width - bar.keptWidth - typeWordWidth.advanceWidth - 6 >= bar.actionsLeast
    // The room the actions have, the type's mark and ✕ kept at their places (review 40 R40-6:
    // the task's Start, Done and Put off pushed ✕ past a side card's edge).
    readonly property real actionsRoom: bar.width - bar.keptWidth - (typeWordLabel.visible ? typeWordLabel.implicitWidth + 6 : 0)

    signal backAsked
    signal closeAsked

    objectName: "cardBar"
    spacing: 6

    ToolButton {
        id: back

        objectName: "barBack"
        visible: bar.backShown
        Layout.fillWidth: true
        Layout.minimumWidth: 36
        flat: true
        text: bar.backText
        Accessible.name: bar.sioul.text("ui-back") + ": " + bar.backText
        onClicked: bar.backAsked()

        contentItem: RowLayout {
            spacing: 4

            Label {
                text: "‹"
                font.pixelSize: 20
                color: bar.theme.text
            }
            Label {
                objectName: "barBackWord"
                // Its words go first where the width is short; the arrow stays.
                visible: back.availableWidth >= 60
                Layout.fillWidth: true
                text: back.text
                textFormat: Text.PlainText
                elide: Text.ElideRight
                font.pixelSize: 16
                color: bar.theme.text
            }
        }
        background: Rectangle {
            radius: bar.theme.radius
            color: back.down ? bar.theme.pressed : back.hovered ? bar.theme.hover : "transparent"
            border.color: back.visualFocus ? bar.theme.focus : "transparent"
        }
    }
    // The type's mark, where no « ‹ » stands.
    RowLayout {
        id: typeMark

        objectName: "cardType"
        visible: bar.typeKind !== "" && !bar.backShown
        spacing: 6
        Accessible.role: Accessible.StaticText
        Accessible.name: bar.typeWord !== "" ? bar.typeWord : bar.typeKind !== "" ? bar.sioul.text("chain-kind-" + bar.typeKind) : ""

        Icon {
            objectName: "cardTypeIcon"
            iconName: bar.iconName || bar.theme.kindIcons[bar.typeKind] || "view-calendar"
            size: 16
            opacity: 0.7
        }
        Label {
            id: typeWordLabel

            objectName: "cardTypeWord"
            visible: !bar.compact && bar.wordRoom
            text: bar.typeWord !== "" ? bar.typeWord : bar.typeKind !== "" ? bar.sioul.text("chain-kind-" + bar.typeKind) : ""
            textFormat: Text.PlainText
            font.pixelSize: 13
            color: bar.theme.muted
        }
        TextMetrics {
            id: typeWordWidth

            font.pixelSize: 13
            text: bar.typeWord !== "" ? bar.typeWord : bar.typeKind !== "" ? bar.sioul.text("chain-kind-" + bar.typeKind) : ""
        }
    }
    // The card's « ? » (ManualButton.qml): the guide's section about its kind, at the end of
    // the type's mark. Never where the actions need its room, beside « ‹ », nor on a phone, whose
    // window's bar holds it (main.qml).
    ManualButton {
        id: ask

        visible: ask.explains && !bar.compact && !bar.backShown && bar.askRoom
        Layout.alignment: Qt.AlignVCenter
        sioul: bar.sioul
        theme: bar.theme
        about: typeMark.Accessible.name
        place: bar.manual
        notes: bar.notes
    }
    Item {
        visible: !bar.backShown && !bar.actionsFill
        Layout.fillWidth: true
    }
    // The actions take what is left: never more than they hold, and less when the bar is short,
    // so that ✕ (and a card's ⋮, its last action) stays at the bar's right edge on every card.
    // Their minimum is the room `actionsRoom` promises them: Qt shrinks every part that fills in
    // proportion, so with a minimum of 0 a long « ‹ previous title » took their room and cut ⋮,
    // Put off and Done (review 41 R41-3); now « ‹ » gives way first, its title elided.
    Item {
        id: slot

        objectName: "cardBarActions"
        Layout.fillWidth: true
        Layout.minimumWidth: bar.actionsFill ? 0 : Math.min(slot.childrenRect.width, Math.max(0, bar.actionsRoom))
        Layout.maximumWidth: bar.actionsFill ? Number.POSITIVE_INFINITY : slot.childrenRect.width
        Layout.preferredWidth: bar.actionsFill ? -1 : slot.childrenRect.width
        Layout.preferredHeight: slot.childrenRect.height
        Layout.alignment: Qt.AlignVCenter
        clip: !bar.actionsFill && slot.childrenRect.width > slot.width + 1
    }
    // ✕ last, at the same place on every card: it closes this one.
    CardClose {
        id: closeButton

        objectName: bar.closeName
        visible: bar.closeShown
        Layout.alignment: Qt.AlignVCenter
        sioul: bar.sioul
        theme: bar.theme
        onClicked: bar.closeAsked()
    }
}
