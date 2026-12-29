// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What a thing is for, the one pill every card shows for it (card-unity, 24 December 2026: the
// task's and the event's, written twice before): its word the domains said, its mark their disc
// in their colours (`domains`, AreaMark.qml), the grey icon while none is said; its menu the four
// domains, each ticked or not, never excluding each other, with what the kind adds: a line above
// them saying where a preset came from (`head`, a new task's), a last line giving it back to its
// agenda's (`backWord`, an event's). It writes nothing: the card keeps its own write (`areaToggled`,
// `backAsked`). Its menu's lines are named after the card's name for it ("taskArea:work").

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic

Pill {
    id: pill

    // Sioul's backend (backend.rs): its words in your language.
    required property var sioul
    // The card's name for it ("taskArea", "eventArea"), its menu's lines named after it.
    property string name: "area"
    // A line above the domains, not chosen: where a preset came from; "" for none.
    property string head: ""
    // A last line, apart: back to what its agenda says; "" for none, `backOn` while it applies.
    property string backWord: ""
    property bool backOn: false
    // Its menu, made at its first press (`now()`).
    readonly property Later menu: areaMenu

    // A domain ticked or not in its menu (a button's own `toggled` is another signal).
    signal areaToggled(string id, bool on)
    // Its last line pressed.
    signal backAsked

    objectName: pill.name
    iconName: "sioul-areas"
    chosen: !pill.readOnly && areaMenu.item !== null && areaMenu.item.visible
    onClicked: {
        if (!pill.readOnly)
            areaMenu.now().popup(pill, 0, pill.height)
    }

    Later {
        id: areaMenu

        sourceComponent: Component {
            SioulMenu {
                objectName: pill.name + "Menu"

                MenuItem {
                    visible: pill.head !== ""
                    height: visible ? implicitHeight : 0
                    enabled: false
                    text: pill.theme.plain(pill.head)
                }
                Repeater {
                    model: pill.theme.areaIds

                    delegate: MenuItem {
                        required property string modelData

                        objectName: pill.name + ":" + modelData
                        text: pill.sioul.text("area-" + modelData)
                        checkable: true
                        checked: (pill.domains || []).indexOf(modelData) >= 0
                        onTriggered: pill.areaToggled(modelData, checked)
                    }
                }
                MenuSeparator {
                    visible: pill.backWord !== ""
                    height: visible ? implicitHeight : 0
                }
                MenuItem {
                    // Named only where it is offered: a task's menu lists the four domains alone.
                    objectName: pill.backWord !== "" ? pill.name + ":agenda" : ""
                    visible: pill.backWord !== ""
                    height: visible ? implicitHeight : 0
                    enabled: pill.backOn
                    text: pill.theme.plain(pill.backWord)
                    onTriggered: pill.backAsked()
                }
            }
        }
    }
}
