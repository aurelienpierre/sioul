// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Self-care or chore (« Corvée ou soin de soi »), the one pill every card shows for it
// (card-unity, 24 December 2026: the task's, and the event's since step 7): « Corvée »,
// « Soin de soi », faint « Corvée ou soin de soi » while unsaid; its menu the three, « Ne pas
// le dire » last, each checked as it is said. It writes nothing: the card keeps its own write
// (`said`). Its menu's lines are named after the card's name for it ("taskMeaning:care",
// "taskMeaning:unsaid").

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic

Pill {
    id: pill

    // Sioul's backend (backend.rs): its words in your language.
    required property var sioul
    // The card's name for it ("taskMeaning", "eventMeaning"), its menu's lines named after it.
    property string name: "meaning"
    // What is said: "chore", "care", "" unsaid.
    property string meaning: ""
    // Its menu, made at its first press (`now()`).
    readonly property Later menu: meaningMenu

    // A line of its menu chosen: "chore", "care", "" unsaid.
    signal said(string word)

    objectName: pill.name
    iconName: "emblem-favorite"
    word: pill.meaning === "" ? pill.sioul.text("task-pill-meaning-empty") : pill.sioul.text("task-meaning-" + pill.meaning)
    faint: pill.meaning === ""
    Accessible.name: pill.sioul.textWith("task-pill-meaning", "name", pill.word)
    chosen: meaningMenu.item !== null && meaningMenu.item.visible
    onClicked: meaningMenu.now().popup(pill, 0, pill.height)

    Later {
        id: meaningMenu

        sourceComponent: Component {
            SioulMenu {
                objectName: pill.name + "Menu"

                Repeater {
                    model: ["chore", "care", ""]

                    delegate: MenuItem {
                        required property string modelData

                        objectName: pill.name + ":" + (modelData === "" ? "unsaid" : modelData)
                        text: pill.sioul.text(modelData === "" ? "task-meaning-unsaid" : "task-meaning-" + modelData)
                        checkable: true
                        checked: pill.meaning === modelData
                        onTriggered: pill.said(modelData)
                    }
                }
            }
        }
    }
}
