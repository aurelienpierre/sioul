// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A pill of a card (the task's and the event's, docs/qt-quick.md): what files
// a thing, or its time; its word, faint while nothing is said. Its look says
// what a press does: a frame and an arrow, it edits here; no frame and no
// arrow (`readOnly`), it does not, and takes no press of its own but the
// one that shows its whole value. Its icon, when given, is the one of the
// filter of the same field in the views' heads; a list's or an agenda's
// colour dot stands in its place. A category with a colour of its own tints
// the frame, the icon and the word (`tint`). Drawn 30 points high, its
// touch area half-way to the next. A pill never takes the focus: the line
// being typed keeps it.

pragma ComponentBehavior: Bound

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
    // A tag's own icon (qrc:/tags/<name>.svg, docs/looks.md) in the theme icon's place; drawn in
    // its own colours when `iconOwnColours`.
    property string tagIcon: ""
    property bool iconOwnColours: false
    // A small icon after its word (a reminder other than the usual), "" for none.
    property string endIcon: ""
    // A colour dot in its icon's place (a list's, an agenda's); transparent for none.
    property color dot: "transparent"
    // A domain's pill: the domains it says, by their ids; its icon becomes their disc, a part each
    // in its domain's colour (AreaMark.qml), drawn only when one is known. [] for none.
    property var domains: []
    readonly property bool marked: (pill.domains || []).some(a => pill.theme.areaIds.indexOf(a) >= 0)
    // A colour of its own (a category's look): its frame, icon and word take it.
    property color tint: "transparent"
    readonly property bool tinted: pill.tint.a > 0 && !pill.faint && pill.enabled
    readonly property color ink: pill.faint || !pill.enabled ? pill.theme.muted : pill.tinted ? pill.tint : pill.theme.text
    // The widest its words may be before they are cut.
    property real wordsWidth: 400

    implicitHeight: 36
    focusPolicy: Qt.NoFocus
    topInset: 3
    bottomInset: 3
    // As wide read only as with its frame: nothing moves when a field becomes read only.
    leftPadding: 11
    rightPadding: pill.plain || pill.readOnly ? 11 : 8
    topPadding: 3
    bottomPadding: 3
    flat: true
    text: pill.word
    font.pixelSize: 14
    Accessible.name: pill.word

    background: Rectangle {
        radius: height / 2
        color: pill.readOnly && !pill.chosen ? "transparent" : pill.chosen ? pill.theme.chosenTint : pill.down ? pill.theme.pressed : pill.hovered ? pill.theme.hover : pill.theme.surface
        border.color: pill.chosen ? pill.theme.accent : pill.visualFocus ? pill.theme.focusEdge : pill.tinted ? pill.tint : pill.theme.edge
        border.width: pill.readOnly && !pill.chosen ? 0 : pill.chosen || pill.visualFocus ? 2 : 1
    }
    contentItem: RowLayout {
        spacing: 4

        Rectangle {
            objectName: "pillDot"
            visible: pill.dot.a > 0 && pill.iconName === "" && pill.tagIcon === ""
            Layout.preferredWidth: 10
            Layout.preferredHeight: 10
            Layout.rightMargin: 2
            radius: 5
            color: pill.dot
            Accessible.ignored: true
        }
        IconImage {
            objectName: "pillIcon"
            visible: (pill.iconName !== "" || pill.tagIcon !== "") && !pill.marked
            name: pill.tagIcon === "" ? pill.iconName : ""
            source: pill.tagIcon !== "" ? "qrc:/tags/" + pill.tagIcon + ".svg" : ""
            color: pill.iconOwnColours ? "transparent" : pill.ink
            sourceSize: Qt.size(16, 16)
            Layout.preferredWidth: 16
            Layout.preferredHeight: 16
            Accessible.ignored: true
        }
        // The domains' disc in their colours, in the icon's place; made only on a pill that says one.
        Loader {
            objectName: "pillMark"
            active: pill.marked
            visible: active
            Layout.preferredWidth: 16
            Layout.preferredHeight: 16
            opacity: pill.faint || !pill.enabled ? 0.55 : 1

            sourceComponent: Component {
                AreaMark {
                    theme: pill.theme
                    domains: pill.domains
                }
            }
        }
        Label {
            Layout.maximumWidth: Math.max(60, pill.wordsWidth)
            text: pill.word
            textFormat: Text.PlainText
            objectName: "pillWord"
            elide: Text.ElideRight
            font: pill.font
            color: pill.ink
        }
        IconImage {
            objectName: "pillEndIcon"
            visible: pill.endIcon !== ""
            name: pill.endIcon
            color: pill.theme.muted
            sourceSize: Qt.size(14, 14)
            Layout.preferredWidth: 14
            Layout.preferredHeight: 14
            Accessible.ignored: true
        }
        Caret {
            visible: !pill.plain && !pill.readOnly
            text: "▾"
            font: pill.font
            color: pill.ink
        }
    }
}
