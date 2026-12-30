// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One line of the card « Maintenant » (NowCard.qml): one thing you say. Not
// lit: its name, at its right the end it takes (« déjeuner, jusqu'à 14:13 »,
// « 1 h »); one press says it with that end. Lit, said already: a ✓ and the
// window's look for what is selected, and one rounded button with the word
// that ends it, which a press of the line does too. « ⇕ » opens the other
// ends or choices (→ or the Menu key on the line; ← or Escape closes them).
// Up and Down go from line to line (style/StyleItemDelegate.qml).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

RowLayout {
    id: say

    required property var theme
    // {text, end, lit, back, note, help, choices: [{key, text}]}; null: not offered now. `back`: the
    // word that ends it; `note`: a few words under its name (a phone's end, why it holds).
    required property var line
    // The name of « ⇕ », said to screen readers and in its tip.
    property string others: ""
    // A finger's height.
    property bool tall: false
    readonly property var shown: say.line || ({})
    readonly property bool lit: say.shown.lit === true
    readonly property string text: say.shown.text || ""
    readonly property string end: say.lit ? "" : say.shown.end || ""
    readonly property string note: say.shown.note || ""
    readonly property string back: say.lit ? say.shown.back || "" : ""
    // Compared as words: the moment read again with the same choices leaves an open menu alone.
    readonly property string choicesKept: JSON.stringify(say.shown.choices || [])
    readonly property var choices: JSON.parse(say.choicesKept)
    readonly property alias row: row
    readonly property alias backButton: backButton
    readonly property alias othersButton: othersButton
    readonly property alias menu: menu

    // Said, with the end shown.
    signal said
    // Ended, by its button or a press of the lit line.
    signal ended
    // Another end or choice of « ⇕ ».
    signal chose(string key)

    function press() {
        if (say.lit)
            say.ended()
        else
            say.said()
    }

    // `byKey`: the keyboard on its first line.
    function openChoices(byKey) {
        if (say.choices.length === 0)
            return
        menu.byKey = byKey === true
        menu.popup(othersButton, 0, othersButton.height)
    }

    visible: say.line !== null && say.line !== undefined
    Layout.fillWidth: true
    spacing: 4

    ItemDelegate {
        id: row

        objectName: say.objectName + "-row"
        Layout.fillWidth: true
        Layout.minimumHeight: say.tall ? 44 : 32
        leftPadding: 6
        rightPadding: 6
        topPadding: 5
        bottomPadding: 5
        text: say.text
        checkable: false
        // Its name starts with the words it shows (WCAG 2.5.3).
        Accessible.name: say.theme.plain([say.text, say.end, say.note].filter(words => words !== "").join(", "))
        Accessible.description: say.theme.plain(say.shown.help || "")
        Accessible.checkable: say.lit
        Accessible.checked: say.lit
        ToolTip.visible: row.hovered && (say.shown.help || "") !== "" && !menu.opened
        ToolTip.text: say.theme.plain(say.shown.help || "")
        ToolTip.delay: 600
        onClicked: say.press()
        Keys.onReturnPressed: say.press()
        Keys.onEnterPressed: say.press()
        Keys.onRightPressed: say.openChoices(true)
        Keys.onPressed: event => {
            if (say.choices.length > 0 && say.theme.menuKey(event, row))
                say.openChoices(true)
        }

        contentItem: RowLayout {
            spacing: 8

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 0

                Label {
                    Layout.fillWidth: true
                    text: (say.lit ? "✓ " : "") + say.text
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.weight: say.lit ? Font.DemiBold : Font.Normal
                    color: say.theme.text
                }
                Label {
                    objectName: say.objectName + "-note"
                    visible: say.note !== ""
                    Layout.fillWidth: true
                    text: say.note
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 12
                    color: say.theme.muted
                }
            }
            Label {
                visible: say.end !== ""
                Layout.maximumWidth: Math.round(row.width * 0.55)
                text: say.end
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                horizontalAlignment: Text.AlignRight
                color: say.theme.muted
            }
        }
        background: Rectangle {
            radius: say.theme.radius
            color: say.lit ? say.theme.chosenTint : row.down ? say.theme.pressed : row.hovered ? say.theme.hover : "transparent"
            border.width: row.visualFocus || say.lit ? 2 : 0
            border.color: row.visualFocus ? say.theme.focus : say.theme.accent
        }
    }
    Button {
        id: backButton

        objectName: say.objectName + "-back"
        visible: say.back !== ""
        text: say.theme.plain(say.back)
        Accessible.name: say.theme.plain(say.back + " " + say.text)
        onClicked: say.ended()
    }
    ToolButton {
        id: othersButton

        objectName: say.objectName + "-other"
        visible: say.choices.length > 0
        Layout.minimumWidth: say.tall ? 44 : 0
        Layout.minimumHeight: say.tall ? 44 : 0
        text: "⇕"
        Accessible.name: say.theme.plain(say.others !== "" ? say.others + " " + say.text : say.text)
        ToolTip.visible: othersButton.hovered && say.others !== "" && !menu.opened
        ToolTip.text: say.theme.plain(say.others)
        ToolTip.delay: 600
        onClicked: say.openChoices(othersButton.visualFocus)

        SioulMenu {
            id: menu

            property bool byKey: false

            // The list has the keyboard at once: ← closes it before any line is reached.
            onOpened: {
                menu.contentItem.forceActiveFocus(Qt.PopupFocusReason)
                if (menu.byKey)
                    menu.currentIndex = 0
            }
            onKeyPressed: event => {
                if (event.key === Qt.Key_Left) {
                    event.accepted = true
                    menu.close()
                }
            }

            Repeater {
                model: say.choices

                delegate: MenuItem {
                    required property var modelData

                    objectName: "choice-" + modelData.key
                    text: say.theme.plain(modelData.text)
                    onTriggered: say.chose(modelData.key)
                }
            }
        }
    }
}
