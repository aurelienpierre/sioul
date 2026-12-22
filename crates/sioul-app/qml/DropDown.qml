// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A button that opens a list to choose a value from, drawn as the window's
// one drop-down (docs/qt-quick.md, "The look of each kind of thing", rule
// 2): a PlainComboBox's closed box, the field's fill and its firmer `edge`
// (2 points of the `focusEdge` with the focus), the value at the left and
// the ⇕ at the right, so that a choice of a value looks the same whether Qt's
// ComboBox or a list of the page's own opens under it (the filter by area,
// by topic). "▾" after words is for a button that opens a menu of actions
// ("New ▾"), never for a value. Its words are plain text, cut with "…" when
// the box is narrower than they are; a screen reader hears a combo box, by
// `Accessible.name`, or by its value, and the keys that open a combo box open
// it (Space, Return, Enter, Down, Alt+Down).
//
// A filter's drop-down carries an icon before its words (`iconName`), the
// same icon for the same filter on every page (FilterIcons.qml), quiet at rest
// and in the text's colour once the filter is set; set (`chosen`), the box
// takes the selected look: the accent's tint, its 2-point frame, strong
// words (docs/qt-quick.md, rule 5).
//
//     DropDown {
//         theme: page.theme
//         text: page.theme.plain(chosen.name)
//         Accessible.name: page.sioul.textWith("topic-filter-name", "topic", chosen.name)
//         onClicked: list.open()
//     }

import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T

T.Button {
    id: control

    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The icon before its words, by name ("" for none).
    property string iconName: ""
    // A filter set away from its page's usual state: the selected look.
    property bool chosen: false
    // Already at the head's one height (Theme.qml's `fitHead` leaves it).
    readonly property bool headSized: true
    // The words' room at least this wide (a sort's widest order): the box keeps its width as its value changes.
    property real wordsWidth: 0

    // Basic's ComboBox's sizes: its words 12 points in, the ⇕ 6 from the edge, nothing kept around it.
    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: control.theme.controlPadding
    leftPadding: control.theme.controlSide
    // The ⇕ as drawn: Basic's picture is 40 wide, its arrow 14 in its middle.
    readonly property int arrowWidth: 14
    rightPadding: padding + arrowWidth + spacing
    spacing: 6
    Accessible.role: Accessible.ComboBox
    // Square: a filter's or a value's drop-down (Theme.qml's `corners`).
    readonly property bool chooses: true
    Accessible.name: control.text
    // As a combo box opens: Space (a button's own), Return, Enter, Down and Alt+Down.
    Keys.onPressed: event => {
        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Down) {
            event.accepted = true
            control.clicked()
        }
    }

    contentItem: Item {
        implicitWidth: (glyph.visible ? glyph.width + control.spacing : 0) + Math.max(words.implicitWidth, control.wordsWidth)
        implicitHeight: Math.max(glyph.visible ? glyph.height : 0, words.implicitHeight)

        Icon {
            id: glyph

            objectName: "dropDownIcon"
            visible: control.iconName !== ""
            iconName: control.iconName
            size: 16
            width: 16
            height: 16
            anchors.verticalCenter: parent.verticalCenter
            // Quiet at rest, the text's colour once set.
            opacity: control.chosen ? 1 : 0.7
        }
        T.Label {
            id: words

            objectName: "dropDownText"

            x: glyph.visible ? glyph.width + control.spacing : 0
            width: parent.width - x
            height: parent.height
            text: control.text
            textFormat: Text.PlainText
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
            font.family: control.font.family
            font.pixelSize: control.font.pixelSize
            font.bold: control.chosen
            color: control.enabled ? control.palette.text : control.theme.muted
        }
    }

    // Basic's ComboBox's own ⇕, in its place and colour.
    ColorImage {
        id: arrows

        x: (control.mirrored ? control.padding + control.arrowWidth / 2 : control.width - control.padding - control.arrowWidth / 2) - width / 2
        y: control.topPadding + (control.availableHeight - height) / 2
        color: control.enabled ? control.palette.dark : control.theme.muted
        defaultColor: "#353637"
        source: "qrc:/qt-project.org/imports/QtQuick/Controls/Basic/images/double-arrow.png"
        opacity: control.enabled ? 1 : 0.6
    }

    background: Rectangle {
        // As wide as its icon and words ask (a combo box's 140 at least folded the longest lines).
        implicitWidth: 64
        // The head's one height (Theme.qml's `controlHeight`): its search, drop-downs and buttons alike.
        implicitHeight: control.theme.controlHeight
        // Square: a filter's or a value's drop-down (Theme.qml's `corners`, its role a combo box's).
        radius: control.theme.corners(control)
        color: control.down ? control.palette.mid : control.chosen ? control.theme.chosenTint : control.theme.field
        border.color: control.activeFocus ? control.theme.focusEdge : control.chosen ? control.theme.accent : control.enabled ? control.theme.edge : Color.blend(control.theme.edge, control.theme.background, 0.6)
        border.width: control.activeFocus || control.chosen ? 2 : 1
    }
}
