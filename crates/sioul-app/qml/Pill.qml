// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A pill of a card (the task's and the event's, docs/qt-quick.md): what files
// a thing, or its time; its word, faint while nothing is said. Its look says
// what a press does: a frame and an arrow, it edits here; no frame and no
// arrow (`readOnly`), it does not, and takes no press of its own but the
// one that shows its whole value. Its icon, when given, is the one of the
// filter of the same field in the views' heads. Drawn 30 points high, its
// touch area half-way to the next. A pill never takes the focus: the line
// being typed keeps it.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Controls.impl
import QtQuick.Layouts

Button {
    id: pill

    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // Its value in words; faint: nothing said yet.
    property string word: ""
    property bool faint: false
    // Its menu or editor is open under it.
    property bool chosen: false
    // A pill with no arrow (« + »).
    property bool plain: false
    // It does not edit here: no frame, no arrow.
    property bool readOnly: false
    // Its icon's name (the theme's), "" for none.
    property string iconName: ""
    // The widest its words may be before they are cut.
    property real wordsWidth: 400

    implicitHeight: 36
    focusPolicy: Qt.NoFocus
    topInset: 3
    bottomInset: 3
    leftPadding: pill.readOnly ? 4 : 11
    rightPadding: pill.plain || pill.readOnly ? (pill.readOnly ? 4 : 11) : 8
    topPadding: 3
    bottomPadding: 3
    flat: true
    text: pill.word
    font.pixelSize: 14
    Accessible.name: pill.word

    background: Rectangle {
        radius: height / 2
        color: pill.readOnly ? "transparent" : pill.chosen ? pill.theme.chosenTint : pill.down ? pill.theme.pressed : pill.hovered ? pill.theme.hover : pill.theme.surface
        border.color: pill.chosen ? pill.theme.accent : pill.visualFocus ? pill.theme.focusEdge : pill.theme.edge
        border.width: pill.readOnly ? 0 : pill.chosen || pill.visualFocus ? 2 : 1
    }
    contentItem: RowLayout {
        spacing: 4

        IconImage {
            objectName: "pillIcon"
            visible: pill.iconName !== ""
            name: pill.iconName
            color: pill.faint || !pill.enabled ? pill.theme.muted : pill.theme.text
            sourceSize: Qt.size(16, 16)
            Layout.preferredWidth: 16
            Layout.preferredHeight: 16
            Accessible.ignored: true
        }
        Label {
            Layout.maximumWidth: Math.max(60, pill.wordsWidth)
            text: pill.word
            textFormat: Text.PlainText
            elide: Text.ElideRight
            font: pill.font
            color: pill.faint || !pill.enabled ? pill.theme.muted : pill.theme.text
        }
        Caret {
            visible: !pill.plain && !pill.readOnly
            text: "▾"
            font: pill.font
            color: pill.faint || !pill.enabled ? pill.theme.muted : pill.theme.text
        }
    }
}
