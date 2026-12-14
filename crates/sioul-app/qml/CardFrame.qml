// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Every card's three parts (the unified agenda, part 3): the head, kept in
// view while the card scrolls (its mark, its title as plain text with Edit
// beside it, when, where it comes from, one quiet line of its state, and the
// reason in Edit's place where nothing can be changed here), its ✕ at the
// top right (CardClose.qml); the body, the kind's own; the foot, the kind's
// own actions, gone when none applies, the body taking its room. A card
// opened from another says so at its top, "‹ Doctor", which goes back to it.
// The head's words can be selected and copied (CopyText.qml). A kind that
// edits in place (`editsInPlace`: an appointment's notes) has the switch
// between reading and editing in Edit's place (EditSwitch.qml); the others'
// Edit opens their own form.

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
    // Edit switches the card itself between reading and editing (EditSwitch.qml), and
    // `editing` says which; the kind does the switch (`editSwitched`).
    property bool editsInPlace: false
    property bool editing: false
    property string why: ""
    property string when: ""
    property string from: ""
    property string stateLine: ""
    // The kind's body, under the head; the kind's actions, in the foot.
    default property alias body: bodyColumn.data
    property alias actions: actionsRow.data

    signal editAsked
    // The switch pressed, or Ctrl+Enter: `editing`, what the card should be.
    signal editSwitched(bool editing, bool byKeys)

    // The switch, the body as it scrolls and its column (CardNotes.qml, `keepPlace`).
    readonly property alias editSwitch: editSwitch
    readonly property Item flick: scroll.contentItem
    readonly property alias bodyLayout: bodyColumn

    // Named by its title: the card takes the focus as it opens, and a screen reader said an
    // empty panel (accessibility pass 1).
    Accessible.name: frame.title

    ColumnLayout {
        anchors.fill: parent
        spacing: 8

        // The card you came from, one level deep: a link, reached by Tab and followed by Enter or
        // Space too (it was words a screen reader could not reach; accessibility pass 1).
        Link {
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
            // Edit: the card itself read or edited (`editsInPlace`), else its kind's own form
            // (EditSwitch.qml: "cardEditSwitch", or "cardEdit").
            EditSwitch {
                id: editSwitch

                visible: frame.editable
                Layout.alignment: Qt.AlignTop
                sioul: frame.sioul
                theme: frame.theme
                card: frame
                inPlace: frame.editsInPlace
                editing: frame.editing
                // A phone's draft over the card keeps Ctrl+Enter for its Send.
                covered: frame.host.window !== null && frame.host.window !== undefined && frame.host.window.panelsAside === true
                onSwitched: (editing, byKeys) => frame.editSwitched(editing, byKeys)
                onFormAsked: frame.editAsked()
            }
            CardClose {
                Layout.alignment: Qt.AlignTop
                sioul: frame.sioul
                theme: frame.theme
                onClicked: frame.host.close()
            }
        }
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
            }
        }
        // The kind's actions: none applying, the row has no height and the
        // body reaches the card's bottom. Never hidden itself: a hidden row
        // tells nothing of its actions coming back, and would stay hidden.
        Flow {
            id: actionsRow

            objectName: "cardActions"
            Layout.fillWidth: true
            spacing: 6
        }
    }
}
