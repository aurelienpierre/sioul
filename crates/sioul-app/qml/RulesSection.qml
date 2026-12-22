// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A section's head on the Rules page (RulesTab.qml; docs/rules.md, "The page
// in sections"): open or closed (▾ ▸), the section's name, how many rules it
// holds and how many of them are off, nothing else: no count of problems, no
// colour, no switch. One band across the table's whole width, 48 points high
// on a phone, the whole of it a button. A click or a tap opens or closes it;
// Shift with a click opens it alone (the others closed); a right click or a
// long press asks for its menu (Open only this one, Open all, Close all, and
// for a type, Add a rule under it…). The keyboard is the table's
// (RulesTab.qml): Enter or Space, Shift+Enter, Right and Left, the Menu key.
// A screen reader hears "Mail, 28 rules, 1 off, open" and gets the same
// three acts as its own, with no long press needed.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Rectangle {
    id: head

    required property var sioul
    required property var theme
    // The section as the core gives it ({id, name, order, add, type}).
    required property var section
    property bool open: false
    // Its rules, how many of them are off, and while a search narrows the page, how many match.
    property int count: 0
    property int off: 0
    property int matched: -1
    // The keyboard is on it, in the table that has the focus.
    property bool current: false
    property bool narrow: false

    // Pressed: opened or closed; with Shift, opened alone; its menu asked for at a point of it.
    signal toggled
    signal alone
    signal menuAsked(real x, real y)
    // « Activer »: its type's optional feature turned on (Settings ▸ Features' own switch).
    signal turnOn(string feature)

    // "Mail · 28 · 1 off", or "Mail · 3 of 28" while a search narrows the page.
    readonly property string countText: (head.matched >= 0 ? head.sioul.textArgs("rules-head-matched", JSON.stringify({ matched: head.matched, count: head.count })) : String(head.count)) + (head.off > 0 ? "  ·  " + head.sioul.textCounted("rules-head-off", head.off) : "")

    objectName: "rulesSection:" + head.section.id
    Layout.fillWidth: true
    implicitHeight: Math.max(head.narrow ? 48 : 36, headRow.implicitHeight + 2 * head.theme.labelGap)
    radius: head.theme.radius
    color: head.current ? head.theme.chosenTint : hover.hovered ? head.theme.hover : "transparent"
    border.width: head.current ? 1 : 0
    border.color: head.theme.focusEdge
    Accessible.role: Accessible.Button
    Accessible.name: [head.section.name, head.sioul.textCounted("rules-head-rules", head.count)].concat(head.off > 0 ? [head.sioul.textCounted("rules-head-off", head.off)] : []).concat([head.sioul.text(head.open ? "rules-head-open" : "rules-head-closed")]).join(", ")
    Accessible.onPressAction: head.toggled()
    Accessible.onToggleAction: head.toggled()

    HoverHandler {
        id: hover

        cursorShape: Qt.PointingHandCursor
    }
    TapHandler {
        acceptedModifiers: Qt.NoModifier
        onTapped: head.toggled()
        onLongPressed: head.menuAsked(point.position.x, point.position.y)
    }
    // Shift with a click: this one alone open.
    TapHandler {
        acceptedModifiers: Qt.ShiftModifier
        onTapped: head.alone()
    }
    TapHandler {
        acceptedButtons: Qt.RightButton
        onTapped: (point, button) => head.menuAsked(point.position.x, point.position.y)
    }
    // A line under the band, as between rows.
    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: 1
        color: head.theme.line
    }

    RowLayout {
        id: headRow

        anchors.left: parent.left
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        anchors.leftMargin: 4
        anchors.rightMargin: 4
        spacing: head.theme.labelGap

        Caret {
            text: head.open ? "▾" : "▸"
            color: head.theme.muted
            font.weight: Font.DemiBold
        }
        ColumnLayout {
            Layout.fillWidth: true
            Layout.preferredWidth: 0
            spacing: 0

            Label {
                objectName: "rulesSectionName"
                Layout.fillWidth: true
                text: head.section.name
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.weight: Font.DemiBold
                color: head.theme.text
                Accessible.ignored: true
            }
            // Its type's optional feature is off (docs/features.md): its rules do nothing, said
            // here once, with « Activer » beside (the owner's decision 6 of 22 December 2026).
            Label {
                objectName: "rulesSectionOff"
                visible: text !== ""
                Layout.fillWidth: true
                text: head.section.off_said || ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: head.theme.muted
            }
        }
        Button {
            objectName: "rulesSectionTurnOn"
            visible: (head.section.feature_off || "") !== ""
            text: head.sioul.text("feature-turn-on")
            onClicked: head.turnOn(head.section.feature_off)
        }
        Label {
            objectName: "rulesSectionCount"
            text: head.countText
            textFormat: Text.PlainText
            color: head.theme.muted
            Accessible.ignored: true
        }
    }
}
