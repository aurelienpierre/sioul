// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A message is legitimate, usurped or spam (docs/porch.md, "Spam, usurped or
// legitimate"): three exclusive states of one property, shown by one quiet
// control at the end of the card's topic line, on a phone as on a computer.
// It shows the state as an icon and a word; pressed, a menu of the three,
// the one shown ticked, who set it, and what choosing the state shown does
// while the message does not lie where it says. The Reader does the act
// Rust names for the choice (`standing::act`): Spam, Not spam, "It is
// forged" or "It is genuine", each with its word, its move and its Undo.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic

Button {
    id: control

    required property var sioul
    required property var theme
    // The message's state (`view::StandingView`), null until it is read.
    property var standing: null
    readonly property string now: control.standing !== null && control.standing.now ? control.standing.now : ""
    readonly property var choices: ["legitimate", "usurped", "spam"]

    // A state chosen in the menu: the Reader does its act.
    signal chosen(string state)

    // Its icon: usurped has its own, the shield every list shows forged senders with, never spam's.
    function iconOf(state) {
        return state === "usurped" ? "security-low" : state === "spam" ? "mail-mark-junk" : "mail-mark-notjunk"
    }

    function wordOf(state) {
        return control.sioul.text("standing-" + state)
    }

    objectName: "readerStanding"
    visible: control.now !== ""
    flat: true
    padding: 2
    leftPadding: 4
    rightPadding: 6
    implicitHeight: control.theme.touch ? 36 : 22
    implicitWidth: control.implicitContentWidth + control.leftPadding + control.rightPadding
    display: AbstractButton.TextBesideIcon
    font.pixelSize: 13
    icon.name: control.iconOf(control.now)
    icon.width: 16
    icon.height: 16
    icon.color: control.now === "legitimate" ? control.theme.muted : control.theme.warm
    palette.buttonText: control.now === "legitimate" ? control.theme.muted : control.theme.warm
    text: control.theme.plain(control.wordOf(control.now))
    ToolTip.visible: control.hovered
    ToolTip.text: control.sioul.text("standing-tip")
    ToolTip.delay: 400
    Accessible.name: control.text
    Accessible.description: control.sioul.text("standing-tip")
    onClicked: menu.popup(control, 0, control.height)

    SioulMenu {
        id: menu

        objectName: "standingMenu"

        Repeater {
            model: control.choices

            delegate: MenuItem {
                required property string modelData

                objectName: "standing:" + modelData
                text: control.theme.plain(control.wordOf(modelData))
                icon.name: control.iconOf(modelData)
                checkable: true
                checked: control.now === modelData
                onTriggered: {
                    // The tick follows the message as read, not the press.
                    checked = Qt.binding(() => control.now === modelData)
                    control.chosen(modelData)
                }
            }
        }
        MenuSeparator {
            visible: note.text !== ""
            height: visible ? implicitHeight : 0
        }
        // Who set it; and while it does not lie where it says, what choosing it does.
        // As wide as a menu, its words wrapped, never the whole sentence on one line.
        Item {
            visible: note.text !== ""
            implicitWidth: 260
            implicitHeight: visible ? note.implicitHeight : 0

            Label {
                id: note

                objectName: "standingNote"
                width: parent.width
                leftPadding: 12
                rightPadding: 12
                topPadding: 4
                bottomPadding: 6
                text: {
                    if (control.standing === null)
                        return ""
                    const by = control.standing.by && control.standing.by !== "nobody" ? control.sioul.text("standing-by-" + control.standing.by) : ""
                    return [by, control.standing.note || ""].filter(t => t !== "").join(" ")
                }
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: control.theme.muted
            }
        }
    }
}
